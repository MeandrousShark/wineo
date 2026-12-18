//! Test-only helpers that write executable files and make sure the processes
//! tests start don't outlive them. Shared by every test target through
//! `#[path]`, so there is one copy.

#![allow(dead_code)]

#[cfg(target_os = "linux")]
use std::fs;
use std::io::{self, Write};
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread;
#[cfg(target_os = "linux")]
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process_group};
// Pidfds are Linux-only.
#[cfg(target_os = "linux")]
use rustix::process::{PidfdFlags, pidfd_open, pidfd_send_signal};

/// Writes an executable script with mode 0o755; see [`write_executable`].
pub fn write_script(path: impl AsRef<Path>, body: impl AsRef<[u8]>) {
    write_executable(path, body, 0o755);
}

/// Writes `body` to `path` and sets `mode`, using a child process for both.
///
/// Tests run on parallel threads, and any thread that forks hands every open
/// descriptor to its child until that child execs. If this process held the
/// file open for writing at that moment, running the file would fail with
/// ETXTBSY ("Text file busy"). Writing from a child keeps the writable
/// descriptor out of the test process, so use this instead of `fs::write`
/// followed by `set_permissions` for anything a test goes on to execute.
pub fn write_executable(path: impl AsRef<Path>, body: impl AsRef<[u8]>, mode: u32) {
    let path = path.as_ref();
    // `--` keeps a file name starting with `-` from reading as an option. It
    // goes before the mode, since BSD chmod stops reading options there.
    let mut child = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod -- \"$2\" \"$1\"", "sh"])
        .arg(path)
        .arg(format!("{mode:o}"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("writing {}: {error}", path.display()));
    // Close stdin and reap the child before reporting a failed write, so a
    // failure never leaves a zombie behind.
    let written = {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(body.as_ref())
    };
    let status = child.wait();
    match (written, status) {
        (Ok(()), Ok(status)) if status.success() => {}
        (written, status) => panic!(
            "writing {}: write {written:?}, exit {status:?}",
            path.display()
        ),
    }
}

/// A spawned process that is killed and reaped when the guard drops, so a
/// failed assertion can't leave it running after the test.
///
/// It wraps the few `Child` calls tests need instead of exposing the child,
/// so it always knows whether the leader has been reaped. Once it has, the
/// group number is no longer reserved and may belong to an unrelated group by
/// now, so the drop never signals it.
pub struct KillOnDrop {
    child: Option<Child>,
    group: bool,
    reaped: bool,
}

impl KillOnDrop {
    /// Guards `child` alone.
    pub fn new(child: Child) -> Self {
        Self {
            child: Some(child),
            group: false,
            reaped: false,
        }
    }

    /// Guards `child` and its whole process group, for a child spawned with
    /// `process_group(0)` that starts processes of its own, like wineo
    /// running a fake winetricks. Killing only the child would leave those.
    pub fn group(child: Child) -> Self {
        Self {
            child: Some(child),
            group: true,
            reaped: false,
        }
    }

    pub fn id(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// The child, for code that only looks at it. Reaping takes `&mut`, so
    /// this can't hide a reap from the guard.
    pub fn child(&self) -> &Child {
        self.child.as_ref().unwrap()
    }

    /// Kills the child alone, without reaping it.
    pub fn kill(&mut self) -> io::Result<()> {
        self.child.as_mut().unwrap().kill()
    }

    /// Waits for the child to exit. Anything it left in its group is no
    /// longer killed on drop.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        let status = self.child.as_mut().unwrap().wait()?;
        self.reaped = true;
        Ok(status)
    }

    /// Checks whether the child has exited, with the same effect on the
    /// group as [`wait`](Self::wait) once it has.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.as_mut().unwrap().try_wait()?;
        self.reaped |= status.is_some();
        Ok(status)
    }

    /// Waits for the child and collects its output. The guard is spent, so
    /// this is only for a child that is expected to end by itself: reading
    /// its piped output doesn't finish until everything holding it has
    /// exited.
    pub fn wait_with_output(mut self) -> io::Result<Output> {
        self.child.take().unwrap().wait_with_output()
    }
}

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        // Only while the leader is still unreaped, which keeps its id from
        // being handed to anything else.
        if self.group
            && !self.reaped
            && let Some(pid) = Pid::from_raw(child.id() as i32)
        {
            let _ = kill_process_group(pid, Signal::KILL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Kills the fake programs the fake wine and umu scripts left running under
/// `root`, found through the `fake-pids` files they write into their prefix.
///
/// For a fixture whose environment config is already gone, which a stop by
/// name can no longer reach. A process is only killed when it still has that
/// prefix as its `WINEPREFIX`, which the fakes and their `sleep` inherit, so a
/// pid the system has handed to something else is left alone.
pub fn kill_fake_programs(root: &Path) {
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file()
                && matches!(
                    entry.file_name().to_str(),
                    Some("fake-pids" | "forest-pids")
                )
            {
                kill_recorded(root, &folder, &entry.path());
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn kill_recorded(_root: &Path, prefix: &Path, pids: &Path) {
    let Ok(text) = fs::read_to_string(pids) else {
        return;
    };
    // Each process gets one wait, however often it's recorded.
    let mut recorded: Vec<i32> = Vec::new();
    for pid in text.split_whitespace().filter_map(|pid| pid.parse().ok()) {
        if !recorded.contains(&pid) {
            recorded.push(pid);
        }
    }
    for pid in recorded {
        let Some(pid) = Pid::from_raw(pid) else {
            continue;
        };
        // The descriptor pins this process, so the checks and the signal
        // can't land on something that took over its number meanwhile.
        let Ok(pidfd) = pidfd_open(pid, PidfdFlags::empty()) else {
            continue;
        };
        if runs_in_prefix(pid.as_raw_nonzero().get(), prefix) {
            let _ = pidfd_send_signal(&pidfd, Signal::KILL);
        }
    }
}

/// The environment of a process, or None once there is nothing left to kill.
///
/// A process partway through exec reads as having an empty environment, and
/// one a fake has only just started often is. A fake that gets its
/// `WINEPREFIX` from an `env` of its own also passes through an image whose
/// environment holds only what its shell exported, and a read can catch an
/// environment cut off mid-copy or be refused outright, since a process
/// being exec'd isn't readable for a moment even to its own user. Taking any
/// of those for a stranger would leave the fake running, so this waits until
/// a whole environment names a `WINEPREFIX`, which a process of another
/// prefix has from its start. One that still names none after the wait is a
/// stranger, since it has had every chance to become the fake. The caller's
/// pidfd pins the number, so a process that took it over meanwhile can't be
/// signaled.
#[cfg(target_os = "linux")]
fn environment_of(pid: i32) -> Option<Vec<u8>> {
    let mut seen = Vec::new();
    for attempt in 0..500 {
        match fs::read(format!("/proc/{pid}/environ")) {
            Ok(environment) if names_a_prefix(&environment) => return Some(environment),
            Ok(environment) => seen = environment,
            Err(error) if vanished(&error) => return None,
            // Another user's process never reads, and never will be ours.
            Err(_) if owned_by_another_user(pid) => return None,
            Err(_) => seen.clear(),
        }
        if matches!(process_state(pid as u32), None | Some('Z' | 'X')) {
            return None;
        }
        if attempt < 499 {
            thread::sleep(Duration::from_millis(10));
        }
    }
    if is_whole(&seen) {
        return Some(seen);
    }
    // Skipping it could leave a fake running. A second panic during an
    // unwind would abort the binary and cut off the rest of the cleanup.
    if thread::panicking() {
        eprintln!("recorded process {pid} still shows no environment; left alone");
        return None;
    }
    panic!(
        "recorded process {pid} still shows no environment, so it can't be told from a stranger"
    );
}

/// Whether `/proc/PID/status`, which anyone can read, says the process runs
/// as another user. A process that has gone reads as this user's, so the
/// caller keeps looking until its state says it's gone.
#[cfg(target_os = "linux")]
fn owned_by_another_user(pid: i32) -> bool {
    let Ok(status) = fs::read_to_string(format!("/proc/{pid}/status")) else {
        return false;
    };
    let real = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|ids| ids.split_whitespace().next())
        .and_then(|id| id.parse::<u32>().ok());
    real.is_some_and(|real| real != rustix::process::getuid().as_raw())
}

/// Whether a read of `/proc/PID/environ` is a whole environment: not empty,
/// and ending in the NUL the kernel puts after every entry, which a read cut
/// off mid-copy lacks.
#[cfg(target_os = "linux")]
fn is_whole(environment: &[u8]) -> bool {
    environment.last() == Some(&0)
}

/// Whether a whole environment holds a `WINEPREFIX` entry.
#[cfg(target_os = "linux")]
fn names_a_prefix(environment: &[u8]) -> bool {
    is_whole(environment)
        && environment
            .split(|byte| *byte == 0)
            .any(|var| var.starts_with(b"WINEPREFIX="))
}

#[cfg(target_os = "linux")]
fn runs_in_prefix(pid: i32, prefix: &Path) -> bool {
    let Some(environment) = environment_of(pid) else {
        return false;
    };
    let prefix = fs::canonicalize(prefix).unwrap_or_else(|_| prefix.to_owned());
    // wineo canonicalizes the prefix it hands to Wine, so the fixture root
    // may reach the same folder through a symlink.
    environment
        .split(|byte| *byte == 0)
        .filter_map(|var| var.strip_prefix(b"WINEPREFIX="))
        .any(|value| {
            let mut value = PathBuf::from(std::ffi::OsStr::from_bytes(value));
            // A relative prefix means the process's own folder's, not the
            // test's.
            if value.is_relative() {
                let Ok(cwd) = fs::read_link(format!("/proc/{pid}/cwd")) else {
                    return false;
                };
                value = cwd.join(value);
            }
            fs::canonicalize(&value).unwrap_or(value) == prefix
        })
}

/// macOS shows no process's environment while SIP is on, so each recorded
/// process is looked at for evidence a stranger can't have, right before its
/// signal; see [`look`] and [`kill_recorded_with`].
#[cfg(not(target_os = "linux"))]
fn kill_recorded(root: &Path, _prefix: &Path, pids: &Path) {
    let Ok(text) = std::fs::read_to_string(pids) else {
        return;
    };
    let pids: Vec<u32> = text
        .split_whitespace()
        .filter_map(|pid| pid.parse().ok())
        .collect();
    let roots = spellings(root);
    kill_recorded_with(
        &pids,
        own_group(),
        |pid| look(&roots, pid),
        |pid, still| kill_if(pid, still),
    );
}

/// Kills `pid` if a look shows it's the fixture's under `root`, and the
/// same process at a second look right before the signal. For cleanup that
/// holds a pid read from a file the test's own process wrote.
pub fn kill_owned(root: &Path, pid: u32) {
    let roots = spellings(root);
    kill_recorded_with(
        &[pid],
        own_group(),
        |pid| look(&roots, pid),
        |pid, still| kill_if(pid, still),
    );
}

/// The test process's own group, which every test's children share, so
/// sharing it proves nothing.
pub fn own_group() -> u32 {
    rustix::process::getpgrp().as_raw_nonzero().get() as u32
}

/// What a look at one process found, for deciding whether a fixture owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// Gone, or a zombie.
    Gone,
    /// Another user's, which a test's never is.
    OtherUser,
    /// Running as this user in `group` since `start`. `ours` when its own
    /// program is under the fixture's folder or it works at or under that
    /// folder.
    Seen {
        group: u32,
        start: String,
        ours: bool,
    },
    /// It couldn't be told, and why.
    Unknown(String),
}

/// Kills each of `pids` that `look` shows is the fixture's: by its own
/// evidence, or by sharing a process group with a recorded process that has
/// it, since only a group's own members can put a process in it. The test's
/// own group, `own_group`, is never that proof, since every test's children
/// share it. Every process is judged before any is killed, since killing
/// the one that proves a group would take the proof with it. `kill` gets a
/// check to make right before its signal: a second look showing the same
/// group and start time, so a number handed to another process since isn't
/// signalled. What can't be told panics, except while the thread is already
/// panicking, as in a fixture's `Drop` after a failed assertion: a second
/// panic would abort the test binary, so it's left alone and said on
/// stderr.
pub fn kill_recorded_with(
    pids: &[u32],
    own_group: u32,
    look: impl Fn(u32) -> Look,
    mut kill: impl FnMut(u32, &mut dyn FnMut() -> bool),
) {
    let unknown = |pid: u32, why: &str| {
        if thread::panicking() {
            eprintln!("recorded process {pid} left alone, since it can't be told: {why}");
        } else {
            panic!("recorded process {pid} can't be told from a stranger: {why}");
        }
    };
    let looks: Vec<(u32, Look)> = pids.iter().map(|&pid| (pid, look(pid))).collect();
    let proven: Vec<u32> = looks
        .iter()
        .filter_map(|(_, seen)| match seen {
            Look::Seen {
                group, ours: true, ..
            } if *group != own_group => Some(*group),
            _ => None,
        })
        .collect();
    let unproven = looks
        .iter()
        .any(|(_, seen)| matches!(seen, Look::Unknown(_)));
    for (pid, seen) in &looks {
        // `by_group` when only its group makes it the fixture's.
        let (pid, group, start, by_group) = match seen {
            Look::Gone | Look::OtherUser => continue,
            Look::Unknown(why) => {
                unknown(*pid, why);
                continue;
            }
            Look::Seen {
                group,
                start,
                ours: true,
            } => (*pid, *group, start, false),
            Look::Seen {
                group,
                start,
                ours: false,
            } if proven.contains(group) => (*pid, *group, start, true),
            Look::Seen { .. } if unproven => {
                unknown(
                    *pid,
                    "a recorded process that might prove its group can't be told",
                );
                continue;
            }
            Look::Seen { .. } => continue,
        };
        // The same process, and still the fixture's by the same evidence.
        kill(pid, &mut || match look(pid) {
            Look::Seen {
                group: now,
                start: since,
                ours,
            } => now == group && since == *start && (ours || by_group),
            Look::Unknown(why) => {
                unknown(pid, &why);
                false
            }
            _ => false,
        });
    }
}

/// One look at `pid` for the fixture whose folder is spelled `roots`. Asks
/// `ps` for its user, group, start, state, and command line, and for its
/// working folder only when it's this user's and its program isn't under
/// the folder; then `ps` again, so the folder and the rest are known to be
/// the same process's. Never panics.
pub fn look(roots: &[std::path::PathBuf], pid: u32) -> Look {
    let row = match read_row(pid) {
        Ok(Some(row)) => row,
        Ok(None) => return Look::Gone,
        Err(why) => return Look::Unknown(why),
    };
    if row.uid != rustix::process::getuid().as_raw() {
        return Look::OtherUser;
    }
    if roots.iter().any(|root| runs_program_under(&row.args, root)) {
        return Look::Seen {
            group: row.group,
            start: row.start,
            ours: true,
        };
    }
    let cwd = match retried_cwd(pid) {
        Ok(Some(cwd)) => cwd,
        Ok(None) => return Look::Gone,
        Err(why) => return Look::Unknown(why),
    };
    match read_row(pid) {
        Ok(Some(again)) if again.start != row.start => Look::Gone,
        Ok(Some(again)) if again.uid != row.uid || again.group != row.group => {
            Look::Unknown(format!("process {pid} changed while it was looked at"))
        }
        Ok(Some(_)) => Look::Seen {
            group: row.group,
            start: row.start,
            ours: roots.iter().any(|root| inside(&cwd, root)),
        },
        Ok(None) => Look::Gone,
        Err(why) => Look::Unknown(why),
    }
}

/// What `ps` shows of a running process for [`look`].
struct Row {
    uid: u32,
    group: u32,
    start: String,
    args: String,
}

/// `pid`'s row, or None once it's gone or a zombie.
fn read_row(pid: u32) -> Result<Option<Row>, String> {
    let Some(row) = ps::try_one(pid, &["-ww", "-o", "uid=,pgid=,stat=,lstart=,args="])? else {
        return Ok(None);
    };
    let mut rest = row.as_str();
    let mut word = || {
        let text = rest.trim_start();
        let end = text.find(' ').unwrap_or(text.len());
        rest = &text[end..];
        &text[..end]
    };
    let (uid, group, stat) = (word(), word(), word());
    // The start is five words in the C locale: "Tue Dec 15 13:18:30 2026".
    let start: Vec<&str> = (0..5).map(|_| word()).collect();
    let args = rest.trim_start().to_owned();
    let (Ok(uid), Ok(group), Some(state)) = (
        uid.parse::<u32>(),
        group.parse::<u32>(),
        ps::state_letter(stat),
    ) else {
        return Err(format!("ps gave an unreadable row {row:?}"));
    };
    if start.iter().any(|word| word.is_empty()) {
        return Err(format!("ps gave an unreadable row {row:?}"));
    }
    if state == 'Z' {
        return Ok(None);
    }
    Ok(Some(Row {
        uid,
        group,
        start: start.join(" "),
        args,
    }))
}

/// A running process's working folder, or None once it's gone or a zombie.
/// A process still being created or already exiting may have no folder
/// for a moment, so it's asked twice before it counts as unclear.
fn retried_cwd(pid: u32) -> Result<Option<std::path::PathBuf>, String> {
    for attempt in 0..2 {
        match try_cwd(pid)? {
            Some(cwd) => return Ok(Some(cwd)),
            None if attempt == 0 => thread::sleep(std::time::Duration::from_millis(50)),
            None => {}
        }
    }
    match ps::try_one(pid, &["-o", "stat="])? {
        None => Ok(None),
        Some(stat) if ps::state_letter(&stat) == Some('Z') => Ok(None),
        Some(_) => Err(format!("no working folder shows for running process {pid}")),
    }
}

/// Whether `path` is `folder` or under it, a `..` never counting, since it
/// could climb back out.
pub fn inside(path: &Path, folder: &Path) -> bool {
    !path
        .components()
        .any(|part| part == std::path::Component::ParentDir)
        && path.starts_with(folder)
}

/// `path` as given and, when it resolves, canonical, since macOS reaches
/// temp folders through the `/var` link.
pub fn spellings(path: &Path) -> Vec<std::path::PathBuf> {
    let mut paths = vec![path.to_owned()];
    if let Ok(canonical) = std::fs::canonicalize(path)
        && canonical != path
    {
        paths.push(canonical);
    }
    paths
}

/// Whether a command line, its words joined with spaces, runs a program
/// inside `folder`: its first word is one, or its first word is a shell
/// and the next one is its script. A program that merely names a file
/// there, as `less` or `tail` would, doesn't count.
pub fn runs_program_under(line: &str, folder: &Path) -> bool {
    let prefix = format!("{}/", folder.display());
    // A `..` anywhere after the folder could climb back out of it.
    let under = |text: &str| {
        text.strip_prefix(&prefix)
            .is_some_and(|tail| !tail.split(['/', ' ']).any(|part| part == ".."))
    };
    if under(line) {
        return true;
    }
    let Some((first, rest)) = line.split_once(' ') else {
        return false;
    };
    let shell = matches!(
        first.rsplit('/').next(),
        Some("sh" | "bash" | "dash" | "zsh" | "ksh")
    );
    shell && under(rest)
}

/// A process's state letter, as `/proc` and `ps` both spell it (`Z` for a
/// zombie, `T` when stopped), or None once it's gone.
///
/// Fixtures decide liveness here rather than through wineo's own process
/// code, which is what they check. On macOS this asks `ps`, and panics when
/// it can't tell rather than answering "gone".
#[cfg(target_os = "linux")]
pub fn process_state(pid: u32) -> Option<char> {
    let stat = match fs::read(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if vanished(&error) => return None,
        Err(error) => panic!("reading /proc/{pid}/stat: {error}"),
    };
    let state = stat_fields(&stat).and_then(|fields| proc_state(fields.first()?));
    Some(state.unwrap_or_else(|| {
        panic!(
            "unexpected /proc/{pid}/stat: {:?}",
            String::from_utf8_lossy(&stat)
        )
    }))
}

/// Whether reading a `/proc` entry failed because its process exited.
#[cfg(target_os = "linux")]
fn vanished(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
        || error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error())
}

/// The fields of a `/proc/PID/stat` after the name, starting with the state.
/// The name may hold spaces, parentheses, and a character the kernel cut
/// short, so they start after the last `)`.
#[cfg(target_os = "linux")]
fn stat_fields(stat: &[u8]) -> Option<Vec<&str>> {
    let close = stat.iter().rposition(|byte| *byte == b')')?;
    let fields = std::str::from_utf8(&stat[close + 1..]).ok()?;
    Some(fields.split_whitespace().collect())
}

/// A `/proc` state field, which is one letter procps documents.
#[cfg(target_os = "linux")]
fn proc_state(field: &str) -> Option<char> {
    let mut chars = field.chars();
    let letter = chars.next()?;
    (chars.next().is_none() && "DIRSTtWXZ".contains(letter)).then_some(letter)
}

#[cfg(not(target_os = "linux"))]
pub fn process_state(pid: u32) -> Option<char> {
    ps::state(pid)
}

/// Whether `pid` still exists, a zombie included.
#[cfg(target_os = "linux")]
pub fn process_exists(pid: u32) -> bool {
    Path::new("/proc").join(pid.to_string()).exists()
}

#[cfg(not(target_os = "linux"))]
pub fn process_exists(pid: u32) -> bool {
    ps::state(pid).is_some()
}

/// Whether `pid` still runs. A zombie can't, so it counts as gone.
pub fn process_running(pid: u32) -> bool {
    process_state(pid).is_some_and(|state| state != 'Z')
}

/// Running processes whose environment holds every one of `entries`, each a
/// whole `NAME=value` entry. Linux only: macOS shows no process's
/// environment while SIP is on, so its fixtures go by working folder and
/// command line instead.
#[cfg(target_os = "linux")]
pub fn processes_with_environment(entries: &[&str]) -> Vec<u32> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
        .filter(|&pid| {
            let environ = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
            let found: Vec<&[u8]> = environ.split(|byte| *byte == 0).collect();
            process_running(pid)
                && entries
                    .iter()
                    .all(|entry| found.contains(&entry.as_bytes()))
        })
        .collect()
}

/// A process's arguments, or None once it's gone.
#[cfg(target_os = "linux")]
pub fn process_arguments(pid: u32) -> Option<Vec<String>> {
    let command_line = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    Some(
        command_line
            .split(|byte| *byte == 0)
            .map(|arg| String::from_utf8_lossy(arg).into_owned())
            .collect(),
    )
}

/// `ps` joins the arguments with spaces, so one holding a space reads as
/// two here. [`process_command_line`] doesn't split them.
#[cfg(not(target_os = "linux"))]
pub fn process_arguments(pid: u32) -> Option<Vec<String>> {
    let text = ps::one(pid, &["-ww", "-o", "args="])?;
    Some(text.split_whitespace().map(str::to_owned).collect())
}

/// A process's arguments joined with spaces, as `ps` prints them, or None
/// once it's gone. Look for one with [`has_word`].
#[cfg(target_os = "linux")]
pub fn process_command_line(pid: u32) -> Option<String> {
    let command_line = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let command_line = command_line.strip_suffix(b"\0").unwrap_or(&command_line);
    Some(
        command_line
            .split(|byte| *byte == 0)
            .map(String::from_utf8_lossy)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(not(target_os = "linux"))]
pub fn process_command_line(pid: u32) -> Option<String> {
    ps::one(pid, &["-ww", "-o", "args="])
}

/// Whether `word` appears in `text` with a space or an end of the text on
/// each side, so a whole argument or `NAME=value` entry matches even when it
/// holds spaces itself, and a longer one sharing its start doesn't.
pub fn has_word(text: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    // Matches may overlap, and one failing its boundaries can hide a later
    // one that passes, so every start is tried.
    let mut from = 0;
    while let Some(found) = text[from..].find(word) {
        let at = from + found;
        let before = &text[..at];
        let after = &text[at + word.len()..];
        if (before.is_empty() || before.ends_with(' '))
            && (after.is_empty() || after.starts_with(' '))
        {
            return true;
        }
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// A process's working folder, or None once it's gone.
#[cfg(target_os = "linux")]
pub fn process_cwd(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// None for another user's process, which `lsof` isn't asked about, as
/// for one that's gone. Otherwise asks `lsof` as [`look`] does, and panics
/// when it can't tell, except while the thread is already panicking, when
/// it says so and gives None.
#[cfg(not(target_os = "linux"))]
pub fn process_cwd(pid: u32) -> Option<std::path::PathBuf> {
    let folder = (|| {
        let Some(row) = ps::try_one(pid, &["-o", "uid=,stat="])? else {
            return Ok(None);
        };
        let mut words = row.split_whitespace();
        let (Some(Ok(uid)), Some(Some(state))) = (
            words.next().map(str::parse::<u32>),
            words.next().map(ps::state_letter),
        ) else {
            return Err(format!("ps gave an unreadable row {row:?}"));
        };
        if state == 'Z' || uid != rustix::process::getuid().as_raw() {
            return Ok(None);
        }
        retried_cwd(pid)
    })();
    folder.unwrap_or_else(|why| {
        if !thread::panicking() {
            panic!("{why}");
        }
        eprintln!("process {pid}'s working folder can't be told: {why}");
        None
    })
}

/// `lsof`'s arguments for a process's working folder, the pid last.
pub const LSOF_CWD: &[&str] = &["-a", "-d", "cwd", "-Fn", "-p"];

/// The working folder `lsof` printed for `pid`: a `p` record for that
/// process, its `cwd` file, then one absolute name. None only when it
/// exited 1 printing nothing at all; anything else panics.
pub fn judge_cwd(pid: u32, output: &Output) -> Option<std::path::PathBuf> {
    try_judge_cwd(pid, output).unwrap_or_else(|why| panic!("{why}"))
}

/// `judge_cwd`, saying why instead of panicking.
pub fn try_judge_cwd(pid: u32, output: &Output) -> Result<Option<std::path::PathBuf>, String> {
    let text = String::from_utf8_lossy(&output.stdout);
    let fail = || {
        Err(format!(
            "lsof {LSOF_CWD:?} {pid} gave no clear answer: {}: {text:?} {:?}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ))
    };
    if !output.stderr.is_empty() {
        return fail();
    }
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(None);
    }
    let expected = format!("p{pid}");
    let lines: Vec<&str> = text
        .strip_suffix('\n')
        .map_or_else(Vec::new, |text| text.split('\n').collect());
    if output.status.success()
        && let [process, "fcwd", name] = lines[..]
        && process == expected
        && let Some(name) = name.strip_prefix('n')
        && name.starts_with('/')
    {
        return Ok(Some(std::path::PathBuf::from(name)));
    }
    fail()
}

/// One look at `pid`'s working folder, without panicking.
#[cfg(target_os = "linux")]
fn try_cwd(pid: u32) -> Result<Option<std::path::PathBuf>, String> {
    match fs::read_link(format!("/proc/{pid}/cwd")) {
        Ok(cwd) => Ok(Some(cwd)),
        Err(error) if vanished(&error) => Ok(None),
        Err(error) => Err(format!("reading process {pid}'s working folder: {error}")),
    }
}

/// One `lsof` look at `pid`'s working folder, without panicking.
#[cfg(not(target_os = "linux"))]
fn try_cwd(pid: u32) -> Result<Option<std::path::PathBuf>, String> {
    let output = Command::new("lsof")
        .args(LSOF_CWD)
        .arg(pid.to_string())
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("running lsof: {error}"))?;
    try_judge_cwd(pid, &output)
}

/// This user's running processes that work at or under `folder`, and the
/// running members of their process groups, zombies left out. The test's
/// own group is never one of them.
///
/// For finding what a test started when nothing else names it: a folder
/// only that test uses survives `exec`, unlike a command line, and macOS
/// shows it while SIP is on, unlike an environment. A member that moved
/// elsewhere is still found through its group, which only the group's own
/// members can put a process in.
pub fn processes_in(folder: &Path) -> Vec<u32> {
    processes_in_explained(folder)
        .into_iter()
        .map(|(pid, _)| pid)
        .collect()
}

/// [`processes_in`], each with how it was found, for a failure to show.
pub fn processes_in_explained(folder: &Path) -> Vec<(u32, String)> {
    let folders = spellings(folder);
    let args = ["-A", "-o", "pid=,stat=,pgid=,uid="];
    let output = ps::run(&args);
    let rows = ps::judge_listing(&args, &output, None, 2, false);
    ps::assert_lists_self(&args, &rows);
    let uid = rustix::process::getuid().as_raw().to_string();
    let rows: Vec<&ps::Row> = rows
        .iter()
        .filter(|row| row.columns[1] == uid && row.state() != 'Z')
        .collect();
    let cwds = working_folders(&rows);
    let inside: Vec<(&ps::Row, &std::path::PathBuf)> = rows
        .iter()
        .filter_map(|row| {
            let (_, cwd) = cwds.iter().find(|(pid, cwd)| {
                *pid == row.pid && folders.iter().any(|folder| inside(cwd, folder))
            })?;
            Some((*row, cwd))
        })
        .collect();
    // The test's own group would take in everything it started.
    let own_group = own_group().to_string();
    rows.iter()
        .filter_map(|row| {
            if let Some((_, cwd)) = inside.iter().find(|(found, _)| found.pid == row.pid) {
                return Some((row.pid, format!("works in {}", cwd.display())));
            }
            let (found, cwd) = inside.iter().find(|(found, _)| {
                found.columns[0] == row.columns[0] && row.columns[0] != own_group
            })?;
            Some((
                row.pid,
                format!(
                    "in group {} of {}, which works in {}",
                    row.columns[0],
                    found.pid,
                    cwd.display()
                ),
            ))
        })
        .collect()
}

/// `pid`'s `ps` row with its group, parent, state, start, and command line,
/// for a failure to show. Never panics.
pub fn describe(pid: u32) -> String {
    match ps::try_one(
        pid,
        &["-ww", "-o", "pid=,pgid=,ppid=,stat=,lstart=,command="],
    ) {
        Ok(Some(row)) => row,
        Ok(None) => format!("{pid} is gone"),
        Err(why) => format!("{pid}: {why}"),
    }
}

#[cfg(target_os = "linux")]
fn working_folders(rows: &[&ps::Row]) -> Vec<(u32, std::path::PathBuf)> {
    rows.iter()
        .filter_map(|row| Some((row.pid, process_cwd(row.pid)?)))
        .collect()
}

/// One `lsof` for every process of this user.
#[cfg(not(target_os = "linux"))]
fn working_folders(_rows: &[&ps::Row]) -> Vec<(u32, std::path::PathBuf)> {
    let uid = rustix::process::getuid().as_raw().to_string();
    let mut args = LSOF_CWDS.to_vec();
    args.push(&uid);
    let output = Command::new("lsof")
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|error| panic!("running lsof: {error}"));
    judge_cwds(&output)
        .into_iter()
        .filter_map(|(pid, cwd)| Some((pid, cwd?)))
        .collect()
}

/// `lsof`'s arguments for the working folder of every process of a user,
/// the user id last.
pub const LSOF_CWDS: &[&str] = &["-a", "-d", "cwd", "-Fn", "-u"];

/// Each process and its working folder from `lsof` listing them all for
/// this user, read field by field: `p` starts a process, `f` names its
/// file, and `n` its path, which counts only right after an `fcwd` and
/// which a folder since deleted may not have, so that process gets None. Panics unless it exited cleanly, said nothing
/// on stderr, and gave this test an absolute folder, since a listing
/// missing what it can't read would pass for "no such process". Only the
/// status and stderr go into the panic, never other processes' folders.
pub fn judge_cwds(output: &Output) -> Vec<(u32, Option<std::path::PathBuf>)> {
    let fail = |why: &str| -> ! {
        panic!(
            "lsof {LSOF_CWDS:?} {why}: {}: {:?}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )
    };
    if !output.status.success() || !output.stderr.is_empty() {
        fail("failed");
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut found: Vec<(u32, Option<std::path::PathBuf>)> = Vec::new();
    // Whether the current process's last file was its working folder; a
    // name counts only after one.
    let mut at_cwd = false;
    for line in text.lines() {
        if let Some(pid) = line.strip_prefix('p') {
            let pid = pid
                .parse()
                .unwrap_or_else(|_| fail("gave an unreadable process"));
            found.push((pid, None));
            at_cwd = false;
        } else if let Some(file) = line.strip_prefix('f') {
            if found.is_empty() {
                fail("gave a file before any process");
            }
            at_cwd = file == "cwd";
        } else if let Some(name) = line.strip_prefix('n') {
            let Some((_, cwd)) = found.last_mut() else {
                fail("gave a name before any process");
            };
            *cwd = (at_cwd && name.starts_with('/')).then(|| std::path::PathBuf::from(name));
            at_cwd = false;
        } else {
            fail("gave an unexpected field");
        }
    }
    let own = std::process::id();
    if !found.iter().any(|(pid, cwd)| *pid == own && cwd.is_some()) {
        fail("gave no folder for this test");
    }
    found
}

/// Kills `pid` if `still_ours`, asked right before the signal, says it's
/// still the process the caller means. Linux pins it with a pidfd first, so
/// the answer can't go stale; elsewhere the window is as small as it gets.
#[cfg(target_os = "linux")]
pub fn kill_if(pid: u32, still_ours: impl FnOnce() -> bool) {
    let Some(pid) = Pid::from_raw(pid as i32) else {
        return;
    };
    let Ok(pidfd) = pidfd_open(pid, PidfdFlags::empty()) else {
        return;
    };
    if still_ours() {
        let _ = pidfd_send_signal(&pidfd, Signal::KILL);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn kill_if(pid: u32, still_ours: impl FnOnce() -> bool) {
    if still_ours()
        && let Some(pid) = Pid::from_raw(pid as i32)
    {
        let _ = rustix::process::kill_process(pid, Signal::KILL);
    }
}

/// Whether any process in `group` still runs, a zombie not counting. The
/// leader may be long gone while a member it started lives on. Panics when
/// it can't tell.
#[cfg(target_os = "linux")]
pub fn group_running(group: u32) -> bool {
    assert_group(group);
    let entries = fs::read_dir("/proc").unwrap_or_else(|error| panic!("reading /proc: {error}"));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("reading /proc: {error}"));
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let stat = match fs::read(format!("/proc/{pid}/stat")) {
            Ok(stat) => Ok(stat),
            Err(error) if vanished(&error) => continue,
            Err(error) => Err(error.to_string()),
        };
        // The state, the parent, then the group.
        let fields = stat.as_deref().ok().and_then(stat_fields);
        let member_group = fields
            .as_ref()
            .and_then(|fields| fields.get(2)?.parse::<u32>().ok());
        let state = fields
            .as_ref()
            .and_then(|fields| proc_state(fields.first()?));
        let why = || match &stat {
            Ok(stat) => format!(
                "unexpected /proc/{pid}/stat: {:?}",
                String::from_utf8_lossy(stat)
            ),
            Err(error) => format!("reading /proc/{pid}/stat: {error}"),
        };
        let member_group = match member_group {
            Some(member_group) => member_group,
            // Only the kernel knows the group of a row that can't be read.
            None => match in_group(pid, group) {
                Some(false) => continue,
                Some(true) | None => panic!("{}", why()),
            },
        };
        if member_group != group {
            continue;
        }
        match state {
            Some('Z' | 'X') => {}
            Some(_) => return true,
            None => panic!("{}", why()),
        }
    }
    false
}

/// Whether `pid` is in `group` by the kernel's account, or None when it
/// can't say. A process that exited meanwhile is in no group.
#[cfg(target_os = "linux")]
fn in_group(pid: u32, group: u32) -> Option<bool> {
    let pid = Pid::from_raw(i32::try_from(pid).ok()?)?;
    match rustix::process::getpgid(Some(pid)) {
        Ok(member_group) => Some(member_group.as_raw_nonzero().get() as u32 == group),
        Err(rustix::io::Errno::SRCH) => Some(false),
        Err(_) => None,
    }
}

#[cfg(not(target_os = "linux"))]
pub fn group_running(group: u32) -> bool {
    ps::group_running(group)
}

/// Panics unless `group` is a number a process group can have, so a bad
/// recorded one can't read as a group that's gone.
fn assert_group(group: u32) {
    assert!(
        group > 0 && i32::try_from(group).is_ok(),
        "{group} can't be a process group"
    );
}

/// A temporary folder named by its canonical path, removed on drop.
///
/// macOS reaches its temporary folder through the `/var` symlink, and wineo
/// reports canonical paths, so a test comparing the two needs this. On Linux
/// the temporary folder is already canonical.
pub struct TempRoot {
    _dir: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl TempRoot {
    fn new(dir: tempfile::TempDir) -> Self {
        let path = std::fs::canonicalize(dir.path())
            .unwrap_or_else(|error| panic!("canonicalizing {}: {error}", dir.path().display()));
        Self { _dir: dir, path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for TempRoot {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

/// A new [`TempRoot`] in the system's temporary folder.
pub fn tempdir() -> TempRoot {
    TempRoot::new(tempfile::tempdir().unwrap())
}

/// A new [`TempRoot`] inside `parent`.
pub fn tempdir_in(parent: impl AsRef<Path>) -> TempRoot {
    TempRoot::new(tempfile::tempdir_in(parent).unwrap())
}

/// Whether the filesystem holding `dir` ignores case, as APFS does by
/// default.
pub fn case_insensitive(dir: &Path) -> bool {
    let probe = tempfile::Builder::new()
        .prefix("case-probe-")
        .tempfile_in(dir)
        .unwrap();
    let name = probe.path().file_name().unwrap().to_str().unwrap();
    dir.join(name.to_uppercase()).exists()
}

/// Asserts that `actual` names `expected`. With `case_insensitive`, any
/// casing of the part that exists is as good, so that part only has to be
/// the same file (same device and inode), and the rest has to match exactly.
#[track_caller]
pub fn assert_names(actual: &Path, expected: &Path, case_insensitive: bool) {
    if !case_insensitive {
        assert_eq!(actual, expected);
        return;
    }
    let (actual_found, actual_rest) = existing_part(actual);
    let (expected_found, expected_rest) = existing_part(expected);
    assert_eq!(actual_rest, expected_rest, "{actual:?} vs {expected:?}");
    let identity = |path: &Path| {
        use std::os::unix::fs::MetadataExt;
        let metadata = std::fs::metadata(path)
            .unwrap_or_else(|error| panic!("reading {}: {error}", path.display()));
        (metadata.dev(), metadata.ino())
    };
    assert_eq!(
        identity(actual_found),
        identity(expected_found),
        "{actual:?} vs {expected:?}"
    );
}

/// The longest leading part of `path` that exists, and the rest.
fn existing_part(path: &Path) -> (&Path, Vec<std::ffi::OsString>) {
    let mut found = path;
    let mut rest = Vec::new();
    while !found.exists() {
        rest.insert(0, found.file_name().unwrap().to_owned());
        found = found.parent().unwrap();
    }
    (found, rest)
}

/// The `true` program, which is `/usr/bin/true` on macOS.
pub fn true_program() -> &'static Path {
    ["/bin/true", "/usr/bin/true"]
        .into_iter()
        .map(Path::new)
        .find(|path| path.is_file())
        .expect("no true program in /bin or /usr/bin")
}

/// Process probes through `ps`, which is all macOS has. Linux uses `/proc`,
/// but builds these too so its own `ps` can check them against `/proc`.
///
/// `ps` only counts as saying "gone" or "none" when its exit status, an
/// empty stderr, and well-formed output all agree. Anything else panics
/// with what it printed.
pub mod ps {
    use std::process::{Command, Output, Stdio};

    /// The state letters BSD `ps` documents, plus `?`, which macOS prints
    /// for a process still being created (SIDL, mid-fork): alive and not a
    /// zombie. procps never prints it.
    #[cfg(not(target_os = "linux"))]
    pub const STATES: &[char] = &['D', 'I', 'R', 'S', 'T', 'U', 'Z', '?'];
    /// The ones procps documents, and macOS's `?` so both read the same.
    #[cfg(target_os = "linux")]
    pub const STATES: &[char] = &['D', 'I', 'R', 'S', 'T', 't', 'W', 'X', 'Z', '?'];
    /// The characters BSD `ps` documents after the state letter.
    #[cfg(not(target_os = "linux"))]
    pub const MODIFIERS: &str = "+<>AEHLNSUVWXs";
    /// The ones procps documents.
    #[cfg(target_os = "linux")]
    pub const MODIFIERS: &str = "sl+<NL";

    /// One line of a listing: the process, its `stat` column, the other
    /// leading columns asked for, and whatever follows them.
    pub struct Row {
        pub pid: u32,
        pub stat: String,
        pub columns: Vec<String>,
        pub rest: String,
    }

    impl Row {
        /// The state letter. Only checked for rows a probe is about, since a
        /// listing of every process may catch an unrelated one in an odd
        /// state; one that matters and can't be read panics.
        pub fn state(&self) -> char {
            state_letter(&self.stat).unwrap_or_else(|| {
                panic!("ps gave an unknown state {:?} for {}", self.stat, self.pid)
            })
        }
    }

    /// In the C locale and UTC, so a date column like `lstart` reads the
    /// same on every machine and never falls in a daylight saving overlap.
    pub fn run(args: &[&str]) -> Output {
        run_over(args, &[])
    }

    /// `run` from an environment that also has `inherited`, for a test
    /// that checks the locale and zone `run` sets win over whatever it got.
    pub fn run_over(args: &[&str], inherited: &[(&str, &str)]) -> Output {
        Command::new("ps")
            .args(args)
            .envs(inherited.iter().copied())
            .env("LC_ALL", "C")
            .env("TZ", "UTC")
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|error| panic!("running ps: {error}"))
    }

    #[track_caller]
    fn fail(args: &[&str], output: &Output, why: &str) -> ! {
        panic!(
            "ps {args:?} {why}: {}: {:?} {:?}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    /// Whether `ps` said there is no such process: status 1, nothing on
    /// either stream.
    fn none(output: &Output) -> bool {
        output.status.code() == Some(1) && output.stdout.is_empty() && output.stderr.is_empty()
    }

    /// One process's columns as `ps` printed them for `args`, or None when
    /// it said there's no such process.
    pub fn judge_one(args: &[&str], output: &Output) -> Option<String> {
        try_judge_one(args, output).unwrap_or_else(|why| panic!("{why}"))
    }

    /// `judge_one`, saying why instead of panicking, for cleanup that may
    /// run while a test is already failing.
    pub fn try_judge_one(args: &[&str], output: &Output) -> Result<Option<String>, String> {
        if none(output) {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let why = |why: &str| {
            format!(
                "ps {args:?} {why}: {}: {:?} {:?}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        };
        if !output.status.success() || !output.stderr.is_empty() || text.is_empty() {
            return Err(why("gave no clear answer"));
        }
        if text.lines().count() != 1 {
            return Err(why("listed more than one process"));
        }
        Ok(Some(text))
    }

    /// `one` without panicking, even when `ps` can't be run.
    pub fn try_one(pid: u32, columns: &[&str]) -> Result<Option<String>, String> {
        let pid = pid.to_string();
        let mut args = columns.to_vec();
        args.extend(["-p", &pid]);
        let output = Command::new("ps")
            .args(&args)
            .env("LC_ALL", "C")
            .env("TZ", "UTC")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("running ps: {error}"))?;
        try_judge_one(&args, &output)
    }

    pub fn one(pid: u32, columns: &[&str]) -> Option<String> {
        one_over(pid, columns, &[])
    }

    /// `one`, through `run_over`.
    pub fn one_over(pid: u32, columns: &[&str], inherited: &[(&str, &str)]) -> Option<String> {
        let pid = pid.to_string();
        let mut args = columns.to_vec();
        args.extend(["-p", &pid]);
        let output = run_over(&args, inherited);
        judge_one(&args, &output)
    }

    /// The letter a `stat` column starts with, after checking it's one `ps`
    /// documents and everything after it is a documented modifier.
    pub fn state_letter(stat: &str) -> Option<char> {
        let mut chars = stat.chars();
        let letter = chars.next()?;
        (STATES.contains(&letter) && chars.all(|modifier| MODIFIERS.contains(modifier)))
            .then_some(letter)
    }

    pub fn state(pid: u32) -> Option<char> {
        let stat = one(pid, &["-o", "stat="])?;
        Some(state_letter(&stat).unwrap_or_else(|| panic!("ps gave an unknown state {stat:?}")))
    }

    /// The rows of a listing whose columns are `pid=`, `stat=`, then
    /// `columns` more single-word ones, then with `rest`, one that runs to
    /// the end of the line. `pid` says whether only that process was asked
    /// for; otherwise every process was, so an empty listing can't be right.
    pub fn judge_listing(
        args: &[&str],
        output: &Output,
        pid: Option<u32>,
        columns: usize,
        rest: bool,
    ) -> Vec<Row> {
        if pid.is_some() && none(output) {
            return Vec::new();
        }
        if !output.status.success() || !output.stderr.is_empty() {
            fail(args, output, "failed");
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let rows: Vec<Row> = text
            .lines()
            .map(|line| {
                parse_row(line, columns, rest)
                    .unwrap_or_else(|| fail(args, output, &format!("printed {line:?}")))
            })
            .collect();
        match pid {
            // Only an exit of 1 with nothing printed says "gone".
            _ if rows.is_empty() => fail(args, output, "listed nothing"),
            Some(pid) if rows.iter().any(|row| row.pid != pid) => {
                fail(args, output, "listed another process")
            }
            Some(_) => {
                // Every row is the one asked about.
                rows.iter().for_each(|row| {
                    row.state();
                });
                rows
            }
            None => rows,
        }
    }

    /// Panics unless a listing of every process holds this one.
    pub fn assert_lists_self(args: &[&str], rows: &[Row]) {
        let own = std::process::id();
        if !rows.iter().any(|row| row.pid == own) {
            panic!("ps {args:?} left out this test, pid {own}");
        }
    }

    fn parse_row(line: &str, columns: usize, rest: bool) -> Option<Row> {
        let mut left = line;
        let mut words = Vec::new();
        for _ in 0..columns + 2 {
            left = left.trim_start_matches(' ');
            let end = left.find(' ').unwrap_or(left.len());
            if end == 0 {
                return None;
            }
            words.push(&left[..end]);
            left = &left[end..];
        }
        let left = left.trim_start_matches(' ');
        if rest == left.is_empty() {
            return None;
        }
        Some(Row {
            pid: words[0].parse().ok()?,
            stat: words[1].to_owned(),
            columns: words[2..].iter().map(|word| (*word).to_owned()).collect(),
            rest: left.to_owned(),
        })
    }

    /// Whether any process in `group` still runs, a zombie not counting.
    pub fn group_running(group: u32) -> bool {
        super::assert_group(group);
        let args = ["-A", "-o", "pid=,stat=,pgid="];
        let output = run(&args);
        let rows = judge_listing(&args, &output, None, 1, false);
        assert_lists_self(&args, &rows);
        group_in(&rows, group)
    }

    /// Whether any of `rows`, listed as `pid=,stat=,pgid=`, is a member of
    /// `group` that isn't a zombie.
    pub fn group_in(rows: &[Row], group: u32) -> bool {
        rows.iter()
            .filter(|row| {
                let member_group: u32 = row.columns[0]
                    .parse()
                    .unwrap_or_else(|_| panic!("ps gave a bad group for {}", row.pid));
                member_group == group
            })
            .any(|row| row.state() != 'Z')
    }
}
