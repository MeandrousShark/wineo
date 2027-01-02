//! macOS: process details from sysctl's `kinfo_proc`, signals by a pid
//! re-checked just before each one, waits by polling, and file identities
//! from `fstat`.

use std::io;
use std::path::Path;
use std::process::Child;
use std::time::Duration;

use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;
use rustix::process::{Pid, Signal};

use super::kinfo::{self, Kinfo, Lookup};
use super::{Birth, ClockRead, Look, ProcRead, ProcStat};
use crate::cancel::Token;
use crate::text::text;

/// A boot's id. A process recorded under another one is long gone.
pub(crate) fn boot_id() -> io::Result<String> {
    use sysctl::Sysctl;
    let id = sysctl::Ctl::new("kern.bootsessionuuid")
        .and_then(|ctl| ctl.value_string())
        .map_err(io::Error::other)?;
    let id = id.trim();
    if id.is_empty() {
        return Err(io::Error::other(text!("core-process-no-boot-id")));
    }
    Ok(id.to_owned())
}

/// The whole process table from sysctl `kern.proc.all`, read by name: the
/// sysctl crate's numeric reads first ask the kernel for the entry's format,
/// which `kern.proc.pid.<n>` and `kern.proc.pgrp.<n>` don't have. Copying
/// every process's record costs a few hundred KB per read, which is fine for
/// the handful of reads a stop's checks and polls make. Each check reads the
/// table once and answers from that copy.
fn table_bytes() -> io::Result<Vec<u8>> {
    use sysctl::{CtlType, CtlValue, Sysctl, SysctlError};
    kinfo::read_retrying(|| {
        match sysctl::Ctl::new_with_type("kern.proc.all", CtlType::Node, "")
            .and_then(|ctl| ctl.value())
        {
            Ok(CtlValue::Node(bytes) | CtlValue::Struct(bytes)) => Ok(bytes),
            Ok(other) => Err(io::Error::other(format!(
                "sysctl kern.proc.all gave a {other:?}"
            ))),
            // Kept whole so `read_retrying` sees the errno.
            Err(SysctlError::IoError(err)) => Err(err),
            Err(err) => Err(io::Error::other(err)),
        }
    })
}

/// Answers `read` from one fresh copy of the process table, or None when the
/// table can't be read or doesn't check out.
fn with_table<T>(read: impl FnOnce(&kinfo::Table) -> Option<T>) -> Option<T> {
    let bytes = table_bytes().ok()?;
    read(&kinfo::Table::new(&bytes, std::process::id())?)
}

/// One process's details, a zombie's too, which libproc's `proc_pidinfo`
/// doesn't give.
fn read_kinfo(pid: u32) -> Read {
    match with_table(|table| table.process(pid)) {
        Some(Lookup::Found(info)) => Read::Found(info),
        Some(Lookup::Gone) => Read::Gone,
        None => Read::Unknown,
    }
}

enum Read {
    Found(Kinfo),
    Gone,
    Unknown,
}

/// A process's start time in microseconds since the epoch, and its group.
pub(crate) fn read_stat(pid: u32) -> ProcRead {
    match read_kinfo(pid) {
        Read::Found(info) => ProcRead::Found(ProcStat {
            start_time: info.start_time,
            group: info.group,
        }),
        Read::Gone => ProcRead::Gone,
        Read::Unknown => ProcRead::Unknown,
    }
}

/// Now, in the units `read_stat` gives start times in: `p_starttime` is the
/// wall clock at fork, in microseconds since the epoch. None when the clock
/// reads before the epoch.
pub(crate) fn start_time_now() -> Option<u64> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    u64::try_from(now.as_micros()).ok()
}

/// The most microseconds the clock may move between the reads just before
/// and just after a leader's signal. More means the kill was stalled or
/// stopped there, or the clock jumped, and the cutoff would let in more
/// than it's sound for.
const SIGNAL_GAP_MICROS: u64 = 5_000;

/// Microseconds past the read after a leader's signal that still count as
/// before it. SIGKILL lands asynchronously, so a fork in flight when it was
/// sent can be stamped just after that read.
const FORK_SLACK_MICROS: u64 = 5_000;

/// The clocks a kill's cutoff comes from, in microseconds: start times are
/// stamped from the wall clock, which can be stepped, so how long passed
/// is measured on `CLOCK_MONOTONIC`, which only moves forward and, on
/// macOS, keeps counting while the system sleeps.
pub(crate) fn start_clock_now(look: Look) -> Option<ClockRead> {
    super::read_clocks(look, monotonic_micros, start_time_now)
}

/// `CLOCK_MONOTONIC` in microseconds.
fn monotonic_micros() -> Option<u64> {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    u64::try_from(now.tv_sec)
        .ok()?
        .checked_mul(1_000_000)?
        .checked_add(u64::try_from(now.tv_nsec).ok()? / 1_000)
}

/// The start time a kill's members must be below to count as born before
/// its leader's signal, from `start_clock_now` read just before the signal
/// (`before`) and just after it (`after`). A birth stamped at the end of
/// the slack still counts. None, so nothing is swept, when more than
/// `SIGNAL_GAP_MICROS` passed between the reads, or the wall clock stepped
/// back between them.
pub(crate) fn cutoff_after(before: ClockRead, after: ClockRead) -> Option<u64> {
    let gap = after.elapsed.checked_sub(before.elapsed)?;
    if gap > SIGNAL_GAP_MICROS {
        return None;
    }
    after.start.checked_sub(before.start)?;
    after.start.checked_add(FORK_SLACK_MICROS + 1)
}

/// The highest pid macOS hands out: XNU's `PID_MAX`, which isn't tunable.
pub(crate) fn pid_max() -> Option<u64> {
    Some(99_999)
}

/// macOS doesn't write core files by default, and lowering a child's limit
/// would need `prlimit`, which it lacks.
pub(crate) fn quiet_core_dumps(_pid: u32) -> io::Result<()> {
    Ok(())
}

/// Every process in `group`, zombies included.
fn group_members(group: u32) -> Option<Vec<Kinfo>> {
    with_table(|table| table.group(group))
}

/// Whether anything, a zombie included, is in `group`. Not `kill(-group,
/// 0)`, which says `EPERM` for a group of zombies, the very state a
/// supervisor keeps its leader in.
pub(crate) fn group_exists(group: u32) -> Option<bool> {
    Some(!group_members(group)?.is_empty())
}

/// Whether a group has a process that can still run or fork, which a
/// zombie can't.
pub(crate) fn group_has_live_members(group: u32) -> Option<bool> {
    Some(group_members(group)?.iter().any(|member| !member.zombie))
}

/// The processes in `group`, which the caller still checks one by one.
pub(crate) fn pids_maybe_in(group: u32) -> Option<Vec<u32>> {
    Some(
        group_members(group)?
            .into_iter()
            .map(|member| member.pid)
            .collect(),
    )
}

/// How long a group signal refused with `EPERM` waits for its members to
/// read as zombies. A member still exiting when the signal was refused can
/// read as live for a moment after, and a table read can fail under a fork
/// burst.
pub(crate) const ZOMBIE_SETTLE: Duration = Duration::from_millis(50);

/// Whether a group signal refused with `EPERM` found only zombies, which
/// macOS refuses to signal where Linux quietly succeeds.
pub(crate) fn refused_for_zombies(group: u32) -> bool {
    group_has_live_members(group) == Some(false)
}

/// A group member, signalled by its pid. Nothing pins the number without a
/// pidfd, so the member's start time and group are read again just before
/// each signal, which leaves only the moment between that read and the
/// signal for the number to be reused.
pub(crate) struct Member {
    pid: Pid,
    start_time: u64,
    group: u32,
}

impl Member {
    /// None when the process is already gone, or the number now belongs to
    /// another process.
    pub(crate) fn open(pid: u32, start_time: u64, group: u32) -> io::Result<Option<Self>> {
        let raw = i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .ok_or(Errno::INVAL)?;
        let member = Self {
            pid: raw,
            start_time,
            group,
        };
        Ok(member.current()?.map(|_| member))
    }

    /// The process `pid` names now, None when there is none (or only a
    /// zombie, which can't take a signal).
    pub(crate) fn pin(pid: u32) -> io::Result<Option<Self>> {
        let Some(raw) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
            return Ok(None);
        };
        // Built from this read rather than `open`, which would read the
        // table again for the same answer.
        match read_kinfo(pid) {
            Read::Found(info) if !info.zombie => Ok(Some(Self {
                pid: raw,
                start_time: info.start_time,
                group: info.group,
            })),
            Read::Found(_) | Read::Gone => Ok(None),
            Read::Unknown => Err(io::Error::other(text!("core-process-unreadable"))),
        }
    }

    /// The member's details, None once it's gone or its number was reused.
    fn current(&self) -> io::Result<Option<Kinfo>> {
        match read_kinfo(self.pid.as_raw_nonzero().get() as u32) {
            Read::Found(info) if info.start_time == self.start_time && info.group == self.group => {
                Ok(Some(info))
            }
            Read::Found(_) | Read::Gone => Ok(None),
            Read::Unknown => Err(io::Error::other(text!("core-process-unreadable"))),
        }
    }

    /// True once it has exited, as a zombie or gone, as a pidfd reads on
    /// Linux.
    pub(crate) fn exited(&self) -> io::Result<bool> {
        Ok(self.current()?.is_none_or(|info| info.zombie))
    }

    /// False when the process was already gone.
    pub(crate) fn signal(&self, signal: Signal) -> io::Result<bool> {
        match self.current()? {
            Some(info) if !info.zombie => {}
            _ => return Ok(false),
        }
        match rustix::process::kill_process(self.pid, signal) {
            Ok(()) => Ok(true),
            Err(Errno::SRCH) => Ok(false),
            // A process that became a zombie since the check refuses signals.
            Err(Errno::PERM) if self.exited()? => Ok(false),
            Err(err) => Err(err.into()),
        }
    }
}

/// Nothing wakes a stop on macOS without `unsafe` (rustix's `kevent` is),
/// so it polls instead.
pub(crate) struct Wake(std::convert::Infallible);

impl Wake {
    pub(crate) fn open(_leader: &Child, _token: &Token) -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "macOS has no wake source, so a stop polls",
        ))
    }

    pub(crate) fn wait(&self, _watch_exit: bool, _timeout: Option<Duration>) -> io::Result<()> {
        match self.0 {}
    }
}

/// `O_EVTONLY`, which rustix doesn't name: an open for watching only, which
/// needs no read permission and doesn't keep the volume from unmounting.
const EVTONLY: OFlags = OFlags::from_bits_retain(0x8000);

/// Opens `path` only to read what it is, which needs no read permission and
/// can't block on a FIFO. With `follow` false, a final symlink is opened
/// itself.
pub(crate) fn open_identity(path: &Path, follow: bool) -> rustix::io::Result<OwnedFd> {
    let mut flags = EVTONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    if !follow {
        flags |= OFlags::SYMLINK;
    }
    rustix::fs::open(path, flags, Mode::empty())
}

/// macOS has no bind mounts, so each mount has its own device, which stands
/// in for the mount ID.
pub(crate) fn mount_and_birth(
    _fd: impl AsFd,
    stat: &rustix::fs::Stat,
) -> io::Result<(Option<u64>, Option<Birth>)> {
    Ok((Some(device(stat)), birth_of(stat)))
}

pub(crate) fn birth(_fd: impl AsFd, stat: &rustix::fs::Stat) -> io::Result<Option<Birth>> {
    Ok(birth_of(stat))
}

/// Filesystems without creation times (FAT, NFS, SMB) report zero, which
/// would match any other file's zero, so it counts as no birth time, as a
/// missing btime does on Linux.
fn birth_of(stat: &rustix::fs::Stat) -> Option<Birth> {
    let birth = (stat.st_birthtime, stat.st_birthtime_nsec as u32);
    (birth != (0, 0)).then_some(birth)
}

/// Whether an open file or folder is on an APFS disk.
pub(crate) fn is_apfs(fd: impl AsFd) -> io::Result<bool> {
    let name = rustix::fs::fstatfs(fd)?.f_fstypename;
    Ok(name
        .iter()
        .map(|&byte| byte as u8)
        .take_while(|&byte| byte != 0)
        .eq(*b"apfs"))
}

/// Reflinks (`clonefile`) aren't used yet. `OPNOTSUPP` is what callers take
/// as "copy instead".
pub(crate) fn reflink(_output: impl AsFd, _input: impl AsFd) -> rustix::io::Result<()> {
    Err(Errno::OPNOTSUPP)
}

/// macOS has no `syncfs`, and `F_FULLFSYNC` covers only its own descriptor,
/// so whatever wrote under `path` has already flushed each file and folder
/// (`sync_written`). This flushes `path` and every ancestor it can open,
/// which hold the rename that published it and any folders made for it,
/// skipping one it can't (EACCES or EPERM), then the drive's cache once for
/// all of it.
pub(crate) fn sync_filesystem(path: &Path, fd: impl AsFd) -> rustix::io::Result<()> {
    rustix::fs::fsync(&fd)?;
    for ancestor in path.ancestors().skip(1) {
        let ancestor = if ancestor.as_os_str().is_empty() {
            Path::new(".")
        } else {
            ancestor
        };
        let dir = match rustix::fs::open(
            ancestor,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(dir) => dir,
            // A folder wineo can write in but not read can't be opened to
            // flush. The copy is already published by now, so failing would
            // report an error for a copy that's in place; it's skipped.
            Err(Errno::ACCESS | Errno::PERM) => continue,
            Err(err) => return Err(err),
        };
        rustix::fs::fsync(&dir)?;
    }
    rustix::fs::fcntl_fullfsync(fd)
}

/// Flushes a file or folder wineo just wrote under something it will pass to
/// `sync_filesystem`, which can't reach the files inside on macOS. A plain
/// `fsync`: the drive's cache is flushed once, at the end.
pub(crate) fn sync_written(path: &Path) -> io::Result<()> {
    let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
    rustix::fs::fsync(&fd)?;
    Ok(())
}

/// The type in a `stat`'s mode, whose width differs between systems.
pub(crate) fn file_type(stat: &rustix::fs::Stat) -> rustix::fs::FileType {
    rustix::fs::FileType::from_raw_mode(stat.st_mode)
}

/// A `stat`'s device number, which is signed on macOS. Sign-extended as
/// std's `MetadataExt::dev()` does, since callers compare the two.
pub(crate) fn device(stat: &rustix::fs::Stat) -> u64 {
    stat.st_dev as u64
}

/// Permission bits as a `Mode`. The raw mode is 16 bits on macOS, which
/// holds every permission bit.
pub(crate) fn mode(bits: u32) -> rustix::fs::Mode {
    rustix::fs::Mode::from_raw_mode(bits as rustix::fs::RawMode)
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Instant;

    use super::*;
    use crate::test_script::{KillOnDrop, ps};

    #[test]
    fn only_an_apfs_disk_reads_as_one() {
        for (path, apfs) in [("/", true), ("/dev", false)] {
            let fd = open_identity(Path::new(path), false).unwrap();
            assert_eq!(is_apfs(&fd).unwrap(), apfs, "{path}");
        }
    }

    /// A locale whose dates don't parse as the C locale's, and a zone that
    /// is never a whole number of hours from UTC, for `ps` to override.
    const FOREIGN: &[(&str, &str)] = &[
        ("LANG", "fr_FR.UTF-8"),
        ("LC_ALL", "fr_FR.UTF-8"),
        ("LC_TIME", "fr_FR.UTF-8"),
        ("TZ", "Pacific/Chatham"),
    ];

    /// `ps`'s pid, state letter, group, and start time (to the second) for
    /// `pid`, with `lstart` in the C locale and UTC, as `ps::run` asks.
    /// Run from a foreign locale and zone, so dropping either setting fails
    /// the offset test even where the runner's own are C and UTC.
    fn from_ps(pid: u32) -> (u32, char, u32, i64) {
        let line =
            ps::one_over(pid, &["-o", "pid=,stat=,pgid=,lstart="], FOREIGN).expect("ps lists it");
        let words: Vec<&str> = line.split_whitespace().collect();
        let [pid, stat, pgid, _weekday, month, day, time, year] = words[..] else {
            panic!("unexpected ps line {line:?}");
        };
        let month = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .iter()
        .position(|name| *name == month)
        .unwrap_or_else(|| panic!("unexpected month in {line:?}"))
            + 1;
        let started: jiff::civil::DateTime = format!("{year}-{month:02}-{day:0>2}T{time}")
            .parse()
            .unwrap_or_else(|err| panic!("unexpected lstart in {line:?}: {err}"));
        let started = started
            .to_zoned(jiff::tz::TimeZone::UTC)
            .unwrap()
            .timestamp()
            .as_second();
        (
            pid.parse().unwrap(),
            ps::state_letter(stat).unwrap_or_else(|| panic!("unexpected state in {line:?}")),
            pgid.parse().unwrap(),
            started,
        )
    }

    fn assert_agrees(pid: u32, zombie: bool) {
        let Read::Found(info) = read_kinfo(pid) else {
            panic!("kinfo_proc for {pid} wasn't read");
        };
        let (ps_pid, state, group, started) = from_ps(pid);
        assert_eq!(info.pid, ps_pid);
        assert_eq!(info.group, group, "group of {pid}");
        assert_eq!(info.zombie, state == 'Z', "state {state} of {pid}");
        assert_eq!(info.zombie, zombie, "state {state} of {pid}");
        assert_eq!(
            (info.start_time / 1_000_000) as i64,
            started,
            "start of {pid}"
        );
    }

    #[test]
    fn kinfo_proc_offsets_agree_with_ps_for_a_live_and_a_zombie_process() {
        assert_agrees(std::process::id(), false);

        let child = KillOnDrop::group(
            Command::new("sh")
                .args(["-c", "exit 0"])
                .process_group(0)
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while !crate::process::leader_exited(child.child()).unwrap() {
            assert!(Instant::now() < deadline, "the child never exited");
            thread::sleep(Duration::from_millis(10));
        }
        assert_agrees(child.id(), true);
        assert_eq!(
            group_members(child.id()).map(|members| members.len()),
            Some(1)
        );
    }

    #[test]
    fn a_member_is_only_the_process_it_was_opened_for() {
        let mut child = KillOnDrop::new(
            Command::new("sleep")
                .arg("30")
                .process_group(0)
                .spawn()
                .unwrap(),
        );
        let pid = child.id();
        let ProcRead::Found(stat) = read_stat(pid) else {
            panic!("no details for {pid}");
        };
        assert!(
            Member::open(pid, stat.start_time + 1, stat.group)
                .unwrap()
                .is_none()
        );
        assert!(
            Member::open(pid, stat.start_time, stat.group + 1)
                .unwrap()
                .is_none()
        );
        let member = Member::open(pid, stat.start_time, stat.group)
            .unwrap()
            .expect("the process it was opened for");
        assert!(!member.exited().unwrap());
        assert!(member.signal(Signal::KILL).unwrap());
        child.wait().unwrap();
        assert!(member.exited().unwrap());
        assert!(!member.signal(Signal::KILL).unwrap());
    }

    #[test]
    fn a_pid_with_no_process_reads_as_gone() {
        assert!(matches!(read_kinfo(i32::MAX as u32), Read::Gone));
        assert_eq!(group_members(i32::MAX as u32).map(|m| m.len()), Some(0));
    }
}
