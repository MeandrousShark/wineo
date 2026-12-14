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
#[cfg(target_os = "linux")]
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
                kill_recorded(&folder, &entry.path());
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn kill_recorded(prefix: &Path, pids: &Path) {
    let Ok(text) = fs::read_to_string(pids) else {
        return;
    };
    for pid in text.split_whitespace().filter_map(|pid| pid.parse().ok()) {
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
/// one a fake has only just started often is. Taking that for a stranger would
/// leave it running, so this waits it out. The caller's pidfd pins the number,
/// so a process that took it over meanwhile can't be signaled.
#[cfg(target_os = "linux")]
fn environment_of(pid: i32) -> Option<Vec<u8>> {
    for _ in 0..500 {
        let environment = fs::read(format!("/proc/{pid}/environ")).ok()?;
        if !environment.is_empty() {
            return Some(environment);
        }
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The state follows the name, which may hold spaces and parentheses.
        let state = stat.rsplit(')').next()?.split_whitespace().next()?;
        if matches!(state, "Z" | "X") {
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
    None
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
            let value = PathBuf::from(std::ffi::OsStr::from_bytes(value));
            fs::canonicalize(&value).unwrap_or(value) == prefix
        })
}

/// Without pidfds nothing pins the number, so the environment is checked right
/// before the signal to keep the window for a reused pid small.
#[cfg(not(target_os = "linux"))]
fn kill_recorded(prefix: &Path, pids: &Path) {
    let Ok(text) = std::fs::read_to_string(pids) else {
        return;
    };
    // wineo canonicalizes the prefix it hands to Wine, so the fixture root
    // may name the same folder another way.
    let mut entries = vec![format!("WINEPREFIX={}", prefix.display())];
    if let Ok(canonical) = std::fs::canonicalize(prefix) {
        entries.push(format!("WINEPREFIX={}", canonical.display()));
    }
    for pid in text.split_whitespace().filter_map(|pid| pid.parse().ok()) {
        if darwin::runs_with_any(pid, &entries)
            && let Some(pid) = Pid::from_raw(pid as i32)
        {
            let _ = rustix::process::kill_process(pid, Signal::KILL);
        }
    }
}

/// A process's state letter, as `/proc` and `ps` both spell it (`Z` for a
/// zombie, `T` when stopped), or None once it's gone.
///
/// Fixtures decide liveness here rather than through wineo's own process
/// code, which is what they check. On macOS this asks `ps`, and panics when
/// it can't tell rather than answering "gone".
#[cfg(target_os = "linux")]
pub fn process_state(pid: u32) -> Option<char> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The state follows the name, which may hold spaces and parentheses.
    let (_, fields) = stat.rsplit_once(") ")?;
    fields.chars().next()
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
/// whole `NAME=value` entry.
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

/// `ps -E` prints the environment after the arguments, joined with spaces,
/// so a value holding a space can't be told from the next entry. An entry
/// counts as found when it appears whole between spaces.
#[cfg(not(target_os = "linux"))]
pub fn processes_with_environment(entries: &[&str]) -> Vec<u32> {
    ps::running_with(&darwin::listing(None), entries)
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
    !word.is_empty()
        && text.match_indices(word).any(|(at, _)| {
            let before = &text[..at];
            let after = &text[at + word.len()..];
            (before.is_empty() || before.ends_with(' '))
                && (after.is_empty() || after.starts_with(' '))
        })
}

/// A process's working folder, or None once it's gone.
#[cfg(target_os = "linux")]
pub fn process_cwd(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// Asks `lsof`. Only a well-formed answer counts; when there is none, the
/// process has to be gone by `ps`'s account, or this panics.
#[cfg(not(target_os = "linux"))]
pub fn process_cwd(pid: u32) -> Option<std::path::PathBuf> {
    let output = Command::new("lsof")
        .args(["-a", "-d", "cwd", "-Fn", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|error| panic!("running lsof: {error}"));
    let text = String::from_utf8_lossy(&output.stdout);
    let names: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix('n'))
        .collect();
    if output.status.success()
        && output.stderr.is_empty()
        && let [name] = names[..]
        && name.starts_with('/')
    {
        return Some(std::path::PathBuf::from(name));
    }
    // A zombie has no folder either.
    if !process_running(pid) {
        return None;
    }
    panic!(
        "lsof can't read the working folder of running process {pid}: {}: {text:?} {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Whether any process in `group` still runs, a zombie not counting. The
/// leader may be long gone while a member it started lives on. Panics when
/// it can't tell.
#[cfg(target_os = "linux")]
pub fn group_running(group: u32) -> bool {
    let entries = fs::read_dir("/proc").unwrap_or_else(|error| panic!("reading /proc: {error}"));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("reading /proc: {error}"));
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let stat = match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => stat,
            // Exited since the folder was listed.
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error()) =>
            {
                continue;
            }
            Err(error) => panic!("reading /proc/{pid}/stat: {error}"),
        };
        // The state follows the name, which may hold spaces and parentheses,
        // then the parent and the group.
        let fields: Vec<&str> = stat
            .rsplit_once(") ")
            .map(|(_, fields)| fields.split_whitespace().take(3).collect())
            .unwrap_or_default();
        let [state, _, member_group] = fields[..] else {
            panic!("unexpected /proc/{pid}/stat: {stat:?}");
        };
        let member_group: u32 = member_group
            .parse()
            .unwrap_or_else(|_| panic!("unexpected /proc/{pid}/stat: {stat:?}"));
        if member_group == group && !matches!(state, "Z" | "X") {
            return true;
        }
    }
    false
}

#[cfg(not(target_os = "linux"))]
pub fn group_running(group: u32) -> bool {
    ps::group_running(group)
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

    pub fn run(args: &[&str]) -> Output {
        Command::new("ps")
            .args(args)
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
        if none(output) {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !output.status.success() || !output.stderr.is_empty() || text.is_empty() {
            fail(args, output, "gave no clear answer");
        }
        if text.lines().count() != 1 {
            fail(args, output, "listed more than one process");
        }
        Some(text)
    }

    pub fn one(pid: u32, columns: &[&str]) -> Option<String> {
        let pid = pid.to_string();
        let mut args = columns.to_vec();
        args.extend(["-p", &pid]);
        let output = run(&args);
        judge_one(&args, &output)
    }

    /// The letter a `stat` column starts with, after checking it's one `ps`
    /// documents and the rest are flags.
    pub fn state_letter(stat: &str) -> Option<char> {
        let mut chars = stat.chars();
        let letter = chars.next()?;
        (STATES.contains(&letter)
            && chars.all(|flag| flag.is_ascii_alphabetic() || "+<>.".contains(flag)))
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
            None if rows.is_empty() => fail(args, output, "listed nothing"),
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

    /// The processes among `rows` whose rest holds every one of `entries`
    /// whole, zombies left out.
    pub fn running_with(rows: &[Row], entries: &[&str]) -> Vec<u32> {
        rows.iter()
            .filter(|row| {
                entries
                    .iter()
                    .all(|entry| super::has_word(&row.rest, entry))
            })
            .filter(|row| row.state() != 'Z')
            .map(|row| row.pid)
            .collect()
    }
}

/// macOS has no `/proc`, so its process probes ask `ps`.
#[cfg(not(target_os = "linux"))]
mod darwin {
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::ps::{self, Row};
    use super::{KillOnDrop, has_word};

    /// Every process `ps` lists with its environment, or just `pid`. A row's
    /// `rest` is the arguments, then the environment entries, joined with
    /// spaces.
    pub fn listing(pid: Option<u32>) -> Vec<Row> {
        environment_readable();
        read_listing(pid)
    }

    fn read_listing(pid: Option<u32>) -> Vec<Row> {
        let pid_text = pid.map(|pid| pid.to_string());
        let mut args = vec!["-E", "-ww", "-o", "pid=,stat=,command="];
        match &pid_text {
            Some(pid) => args.extend(["-p", pid]),
            None => args.push("-A"),
        }
        let output = ps::run(&args);
        let rows = ps::judge_listing(&args, &output, pid, 0, true);
        if pid.is_none() {
            ps::assert_lists_self(&args, &rows);
        }
        rows
    }

    /// Whether `pid` runs with one of `entries` in its environment.
    ///
    /// A process caught partway through exec may not show its environment
    /// yet, so one with no `WINEPREFIX` at all is asked again for a while
    /// before it counts as a stranger.
    pub fn runs_with_any(pid: u32, entries: &[String]) -> bool {
        for _ in 0..500 {
            let Some(row) = listing(Some(pid)).into_iter().next() else {
                return false;
            };
            if row.state() == 'Z' {
                return false;
            }
            if entries.iter().any(|entry| has_word(&row.rest, entry)) {
                return true;
            }
            if row.rest.starts_with("WINEPREFIX=") || row.rest.contains(" WINEPREFIX=") {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// `ps -E` leaves out what it isn't allowed to read instead of failing,
    /// which would read as "no such process". So before trusting it, check
    /// once that it shows a child's environment.
    fn environment_readable() {
        static READABLE: OnceLock<()> = OnceLock::new();
        READABLE.get_or_init(|| {
            let marker = format!("WINEO_TEST_PROBE={}", std::process::id());
            let child = KillOnDrop::new(
                Command::new("sleep")
                    .arg("30")
                    .env("WINEO_TEST_PROBE", std::process::id().to_string())
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .spawn()
                    .unwrap_or_else(|error| panic!("starting sleep: {error}")),
            );
            let deadline = Instant::now() + Duration::from_secs(5);
            while !read_listing(Some(child.id()))
                .iter()
                .any(|row| has_word(&row.rest, &marker))
            {
                assert!(
                    Instant::now() < deadline,
                    "ps -E doesn't show a child's environment, so fixtures can't find \
                     processes by it"
                );
                thread::sleep(Duration::from_millis(20));
            }
        });
    }
}
