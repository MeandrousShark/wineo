//! Linux: process details from `/proc`, signals through pidfds, wakeups
//! through pidfds and an eventfd, and file identities from `statx`.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Child;
use std::sync::Arc;
use std::time::Duration;

use rustix::event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll};
use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{AtFlags, Mode, OFlags, StatxFlags};
use rustix::io::Errno;
use rustix::process::{
    Pid, PidfdFlags, Resource, Rlimit, Signal, getrlimit, pidfd_open, pidfd_send_signal, prlimit,
};

use super::{Birth, ClockRead, Look, ProcRead, ProcStat};
use crate::cancel::{Subscription, Token};

pub(crate) fn boot_id() -> io::Result<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/random/boot_id")?
        .trim()
        .to_owned())
}

/// A process's start time in clock ticks since boot, and its group.
pub(crate) fn read_stat(pid: u32) -> ProcRead {
    parse_stat_read(read_proc_stat(pid))
}

/// Now, in the units `read_stat` gives start times in: the kernel records a
/// process's start on `CLOCK_BOOTTIME` and `/proc` shows it in whole
/// `CLK_TCK` ticks, rounded down. A process started before this call has a
/// start time at or below what it returns, so only an earlier tick proves a
/// process older than now. None when the tick doesn't divide a second.
#[cfg(test)]
pub(crate) fn start_time_now() -> Option<u64> {
    Some(boot_nanos()? / tick_nanos()?)
}

/// `CLOCK_BOOTTIME` in nanoseconds.
fn boot_nanos() -> Option<u64> {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Boottime);
    u64::try_from(now.tv_sec)
        .ok()?
        .checked_mul(1_000_000_000)?
        .checked_add(u64::try_from(now.tv_nsec).ok()?)
}

/// How long a start-time tick is, in nanoseconds.
fn tick_nanos() -> Option<u64> {
    let ticks = rustix::param::clock_ticks_per_second();
    (ticks != 0 && 1_000_000_000 % ticks == 0).then(|| 1_000_000_000 / ticks)
}

/// The most ticks the clock may move between the reads just before and
/// just after a leader's signal. More means the kill was stalled, suspended,
/// or stopped there, and the cutoff would let in more than it's sound for.
const SIGNAL_GAP_TICKS: u64 = 2;

/// Ticks past the read after a leader's signal that still count as before
/// it. SIGKILL lands asynchronously, so a fork in flight when it was sent can
/// be stamped a tick after that read.
const FORK_SLACK_TICKS: u64 = 1;

/// The clocks a kill's cutoff comes from. `CLOCK_BOOTTIME` nanoseconds
/// serve both: it only moves forward, counts through suspend, and is what
/// start times are stamped from.
pub(crate) fn start_clock_now(_look: Look) -> Option<ClockRead> {
    let now = boot_nanos()?;
    Some(ClockRead {
        elapsed: now,
        start: now,
    })
}

/// The start time a kill's members must be below to count as born before
/// its leader's signal, from `start_clock_now` read just before the signal
/// (`before`) and just after it (`after`). None, so nothing is swept, when
/// the reads are further apart than `SIGNAL_GAP_TICKS` or out of order.
pub(crate) fn cutoff_after(before: ClockRead, after: ClockRead) -> Option<u64> {
    cutoff_for_tick(before, after, tick_nanos()?)
}

/// `cutoff_after` with a tick of `tick` nanoseconds.
pub(crate) fn cutoff_for_tick(before: ClockRead, after: ClockRead, tick: u64) -> Option<u64> {
    let gap = after.elapsed.checked_sub(before.elapsed)?;
    if gap > SIGNAL_GAP_TICKS.checked_mul(tick)? {
        return None;
    }
    after
        .start
        .checked_div(tick)?
        .checked_add(FORK_SLACK_TICKS + 1)
}

/// The highest pid the kernel hands out, from `kernel.pid_max`.
pub(crate) fn pid_max() -> Option<u64> {
    fs::read_to_string("/proc/sys/kernel/pid_max")
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Sets a child's soft core size limit to 1 byte, keeping its hard limit.
pub(crate) fn quiet_core_dumps(pid: u32) -> io::Result<()> {
    let pid = i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .ok_or(Errno::INVAL)?;
    // The child inherited our hard limit and prlimit sets both, so pass ours
    // back to leave it as it was. A hard limit of 0 can't hold a soft limit of 1.
    let hard = getrlimit(Resource::Core).maximum;
    if hard == Some(0) {
        return Ok(());
    }
    prlimit(
        Some(pid),
        Resource::Core,
        Rlimit {
            current: Some(1),
            maximum: hard,
        },
    )?;
    Ok(())
}

pub(crate) fn group_exists(group: u32) -> Option<bool> {
    let pid = i32::try_from(group).ok().and_then(Pid::from_raw)?;
    match rustix::process::test_kill_process_group(pid) {
        Ok(()) | Err(Errno::PERM) => Some(true),
        Err(Errno::SRCH) => Some(false),
        Err(_) => None,
    }
}

/// Whether a group has a process that can still run or fork.
pub(crate) fn group_has_live_members(group: u32) -> Option<bool> {
    group_live_settled(&proc_pids, &Probe::REAL, group)
}

/// How long a group signal refused with `EPERM` waits for its members to
/// read as zombies. None here: Linux never refuses a group for its zombies.
pub(crate) const ZOMBIE_SETTLE: Duration = Duration::ZERO;

/// Linux signals a group of only zombies without complaint, so a group
/// signal refused with `EPERM` there means a live member refused it.
pub(crate) fn refused_for_zombies(_group: u32) -> bool {
    false
}

/// Processes that may be in `group`, which the caller narrows by reading each
/// one's stat. Linux can't list a group, so this is every process.
pub(crate) fn pids_maybe_in(group: u32) -> Option<Vec<u32>> {
    let _ = group;
    proc_pids()
}

/// How processes are looked at, so tests can stand in for `/proc`.
pub(crate) struct Probe<'a> {
    pub(crate) read: &'a dyn Fn(u32) -> io::Result<String>,
    pub(crate) group_of: &'a dyn Fn(u32) -> io::Result<u32>,
}

impl Probe<'static> {
    const REAL: Self = Self {
        read: &read_proc_stat,
        group_of: &group_of,
    };
}

impl Probe<'_> {
    /// Whether a process whose stat is denied is in `group`. With `/proc`
    /// mounted `hidepid`, that's another user's process, or one of ours
    /// that made itself undumpable, so it's asked of the kernel instead,
    /// which needs no `/proc`. Its state and parents stay unknown, so one in
    /// the group has to count as live. `None` for an unexpected answer.
    fn denied_in(&self, pid: u32, group: u32) -> Option<bool> {
        match (self.group_of)(pid) {
            Ok(member) => Some(member == group),
            Err(err) if err.raw_os_error() == Some(Errno::SRCH.raw_os_error()) => Some(false),
            Err(_) => None,
        }
    }
}

fn group_of(pid: u32) -> io::Result<u32> {
    let pid = i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .ok_or_else(|| io::Error::from_raw_os_error(Errno::SRCH.raw_os_error()))?;
    let group = rustix::process::getpgid(Some(pid))?;
    Ok(group.as_raw_nonzero().get() as u32)
}

/// `group_live_in` over a fresh list from `list`, where an empty answer is
/// only believed after a second scan agrees. A scan lists the pids and then
/// reads each one, so a last live member can fork a child after the list is
/// taken and exit before its read: the child is in no list and the member
/// reads as gone, a false empty. The second list is taken after every read
/// of the first, so it holds that child, and only a whole new fork-and-exit
/// inside the second window could hide it again. Only an empty result costs
/// the extra scan, as a live member ends the first one.
pub(crate) fn group_live_settled(
    list: &dyn Fn() -> Option<Vec<u32>>,
    probe: &Probe<'_>,
    group: u32,
) -> Option<bool> {
    match group_live_in(&list()?, probe, group)? {
        false => group_live_in(&list()?, probe, group),
        live => Some(live),
    }
}

pub(crate) fn group_live_in(pids: &[u32], probe: &Probe<'_>, group: u32) -> Option<bool> {
    for &pid in pids {
        match (probe.read)(pid) {
            Err(err) if denied(&err) => {
                if probe.denied_in(pid, group)? {
                    return Some(true);
                }
            }
            stat => match parse_stat_live(stat) {
                (ProcRead::Found(stat), true) if stat.group == group => return Some(true),
                (ProcRead::Found(_) | ProcRead::Gone, _) => {}
                (ProcRead::Unknown, _) => return None,
            },
        }
    }
    Some(false)
}

fn proc_pids() -> Option<Vec<u32>> {
    let mut pids = Vec::new();
    for entry in fs::read_dir("/proc").ok()? {
        if let Some(pid) = entry
            .ok()?
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        {
            pids.push(pid);
        }
    }
    Some(pids)
}

/// A process names itself with arbitrary bytes, and the kernel cuts names at
/// 15 bytes, even mid-character, so the name in stat need not be UTF-8. The
/// fields after it always are, so a lossy read keeps them intact.
fn read_proc_stat(pid: u32) -> io::Result<String> {
    reread_reaped(|| {
        let bytes = fs::read(format!("/proc/{pid}/stat"))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })
}

/// How many times a stat that caught its process being reaped is read again.
const REAPED_REREADS: usize = 3;

/// `read`'s stat, read again while it shows a process being reaped: a dead
/// state, or the group -1 beside the state it had just before, often `Z` or
/// `R`. The kernel detaches a process from its number before it clears the
/// signal handlers, and it prints -1 once those are cleared, so the read
/// after a -1 finds no process, or whichever one holds the number now. That
/// one can be the same program, when a thread other than the first called
/// exec, so one read alone can't say the process is gone. A stat that never
/// settles is returned as it is: a dead state still parses as gone, and any
/// other with the group -1 as unknown.
pub(crate) fn reread_reaped(read: impl Fn() -> io::Result<String>) -> io::Result<String> {
    let mut stat = read()?;
    for _ in 0..REAPED_REREADS {
        if !being_reaped(&stat) {
            break;
        }
        stat = read()?;
    }
    Ok(stat)
}

/// Whether a stat shows a dead task (`X` or `x`), or the group -1, which the
/// kernel prints only for a process already detached from its number.
fn being_reaped(stat: &str) -> bool {
    let Some((_, fields)) = stat.rsplit_once(')') else {
        return false;
    };
    let mut fields = fields.split_whitespace();
    matches!(fields.next(), Some("X" | "x")) || fields.nth(1) == Some("-1")
}

fn denied(err: &io::Error) -> bool {
    matches!(
        err.raw_os_error(),
        Some(code) if code == Errno::ACCESS.raw_os_error() || code == Errno::PERM.raw_os_error()
    )
}

pub(crate) fn parse_stat_read(read: io::Result<String>) -> ProcRead {
    parse_stat_live(read).0
}

/// `parse_stat_read`, and whether a process it found can still run or fork,
/// which a zombie (`Z`) or dead task (`X` or `x`) can't.
pub(crate) fn parse_stat_live(read: io::Result<String>) -> (ProcRead, bool) {
    let text = match read {
        Ok(text) => text,
        Err(err)
            if err.kind() == io::ErrorKind::NotFound
                || err.raw_os_error() == Some(Errno::SRCH.raw_os_error()) =>
        {
            return (ProcRead::Gone, false);
        }
        Err(_) => return (ProcRead::Unknown, false),
    };
    let Some(fields) = text
        .rsplit_once(')')
        .map(|(_, fields)| fields.split_whitespace())
    else {
        return (ProcRead::Unknown, false);
    };
    let fields: Vec<_> = fields.collect();
    let state = fields.first().and_then(|field| field.chars().next());
    let start_time = fields.get(19).and_then(|field| field.parse::<u64>().ok());
    // A dead task can remain in /proc briefly with no process group.
    if matches!(state, Some('X' | 'x'))
        && fields
            .get(2)
            .and_then(|field| field.parse::<i32>().ok())
            .is_some()
        && start_time.is_some()
    {
        return (ProcRead::Gone, false);
    }
    let parsed = state
        .zip(fields.get(2).and_then(|field| field.parse::<u32>().ok()))
        .zip(start_time);
    match parsed {
        Some(((state, group), start_time)) => (
            ProcRead::Found(ProcStat { group, start_time }),
            !matches!(state, 'Z' | 'X' | 'x'),
        ),
        None => (ProcRead::Unknown, false),
    }
}

/// A group member that can be signalled without hitting a process that
/// reused its number: a pidfd, opened before the caller re-reads the
/// member's details, so the details it confirms belong to this process.
pub(crate) struct Member(OwnedFd);

impl Member {
    /// None when the process is already gone. A pidfd pins the process
    /// itself, so the recorded start time and group aren't needed here.
    pub(crate) fn open(pid: u32, _start_time: u64, _group: u32) -> io::Result<Option<Self>> {
        let pid = i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .ok_or(Errno::INVAL)?;
        match pidfd_open(pid, PidfdFlags::empty()) {
            Ok(pidfd) => Ok(Some(Self(pidfd))),
            Err(Errno::SRCH) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// The process `pid` names now, None when there is none.
    pub(crate) fn pin(pid: u32) -> io::Result<Option<Self>> {
        if i32::try_from(pid).ok().and_then(Pid::from_raw).is_none() {
            return Ok(None);
        }
        Self::open(pid, 0, 0)
    }

    pub(crate) fn exited(&self) -> io::Result<bool> {
        pidfd_exited(&self.0)
    }

    /// False when the process was already gone.
    pub(crate) fn signal(&self, signal: Signal) -> io::Result<bool> {
        match pidfd_send_signal(&self.0, signal) {
            Ok(()) => Ok(true),
            Err(Errno::SRCH) => Ok(false),
            Err(err) => Err(err.into()),
        }
    }
}

/// A pidfd can watch a process wineo did not spawn; waitid cannot.
pub fn pidfd_exited(pidfd: &OwnedFd) -> io::Result<bool> {
    let mut descriptors = [PollFd::new(pidfd, PollFlags::IN)];
    // poll is never restarted after a signal handler runs, even with a zero
    // timeout, so a Ctrl+C mid-scan would otherwise surface as an error.
    loop {
        match poll(&mut descriptors, Some(&Timespec::default())) {
            Ok(_) => return Ok(!descriptors[0].revents().is_empty()),
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// What wakes a waiting stop: the leader's pidfd, and an eventfd the token
/// writes to when it rises.
pub(crate) struct Wake {
    exit: OwnedFd,
    raised: Arc<OwnedFd>,
    _subscription: Subscription,
}

impl Wake {
    pub(crate) fn open(leader: &Child, token: &Token) -> io::Result<Self> {
        let pid = Pid::from_raw(leader.id() as i32).ok_or(Errno::INVAL)?;
        let exit = pidfd_open(pid, PidfdFlags::empty())?;
        let raised = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?);
        // Subscribed before the first look at the token, so no rise is missed.
        let subscription = {
            let raised = raised.clone();
            token.subscribe(move || {
                let _ = rustix::io::write(&*raised, &1u64.to_ne_bytes());
            })
        };
        Ok(Self {
            exit,
            raised,
            _subscription: subscription,
        })
    }

    /// Sleeps until the token rises, the leader exits (when `watch_exit`), or
    /// `timeout` passes. An exited leader's pidfd stays readable, so the
    /// caller stops watching it once it has seen the exit.
    pub(crate) fn wait(&self, watch_exit: bool, timeout: Option<Duration>) -> io::Result<()> {
        let timeout =
            timeout.map(|timeout| Timespec::try_from(timeout).unwrap_or(Timespec::default()));
        let mut descriptors = vec![PollFd::new(&*self.raised, PollFlags::IN)];
        if watch_exit {
            descriptors.push(PollFd::new(&self.exit, PollFlags::IN));
        }
        match poll(&mut descriptors, timeout.as_ref()) {
            // A signal handler only cuts the wait short; the caller looks again.
            Ok(_) | Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
        let mut count = [0u8; 8];
        match rustix::io::read(&*self.raised, &mut count) {
            Ok(_) | Err(Errno::AGAIN) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

/// Opens `path` only to read what it is, which needs no read permission and
/// can't block on a FIFO. With `follow` false, a final symlink is opened
/// itself.
pub(crate) fn open_identity(path: &Path, follow: bool) -> rustix::io::Result<OwnedFd> {
    let flags = if follow {
        OFlags::PATH | OFlags::CLOEXEC
    } else {
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC
    };
    rustix::fs::open(path, flags, Mode::empty())
}

/// The mount ID and birth time of the object behind `fd`, each None when the
/// kernel or filesystem doesn't report it. `stat` is that same object's
/// `fstat`.
pub(crate) fn mount_and_birth(
    fd: impl AsFd,
    _stat: &rustix::fs::Stat,
) -> io::Result<(Option<u64>, Option<Birth>)> {
    match rustix::fs::statx(
        fd,
        "",
        AtFlags::EMPTY_PATH,
        StatxFlags::MNT_ID | StatxFlags::BTIME,
    ) {
        Ok(found) => Ok((
            (found.stx_mask & StatxFlags::MNT_ID.bits() != 0).then_some(found.stx_mnt_id),
            (found.stx_mask & StatxFlags::BTIME.bits() != 0)
                .then_some((found.stx_btime.tv_sec, found.stx_btime.tv_nsec)),
        )),
        Err(Errno::NOSYS) => Ok((None, None)),
        Err(err) => Err(err.into()),
    }
}

/// The birth time of the object behind `fd`, None when the kernel or
/// filesystem doesn't report one. `stat` is that same object's `fstat`.
pub(crate) fn birth(fd: impl AsFd, _stat: &rustix::fs::Stat) -> io::Result<Option<Birth>> {
    match rustix::fs::statx(fd, "", AtFlags::EMPTY_PATH, StatxFlags::BTIME) {
        Ok(found) => Ok((found.stx_mask & StatxFlags::BTIME.bits() != 0)
            .then_some((found.stx_btime.tv_sec, found.stx_btime.tv_nsec))),
        Err(Errno::NOSYS) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// Only a Mac's disks are told apart by format.
pub(crate) fn is_apfs(_fd: impl AsFd) -> io::Result<bool> {
    Ok(false)
}

/// Makes `output` share `input`'s data. A filesystem without reflinks says
/// so with `OPNOTSUPP`, `NOTTY`, `XDEV`, `INVAL`, or `NOSYS`, which callers
/// take as "copy instead".
pub(crate) fn reflink(output: impl AsFd, input: impl AsFd) -> rustix::io::Result<()> {
    rustix::fs::ioctl_ficlone(output, input)
}

/// Flushes every file on the filesystem holding `fd`, opened from `path`, to
/// disk, through `syncfs`.
pub(crate) fn sync_filesystem(_path: &Path, fd: impl AsFd) -> rustix::io::Result<()> {
    rustix::fs::syncfs(fd)
}

/// The type in a `stat`'s mode, whose width differs between systems.
pub(crate) fn file_type(stat: &rustix::fs::Stat) -> rustix::fs::FileType {
    rustix::fs::FileType::from_raw_mode(stat.st_mode)
}

/// A `stat`'s device number, whose type differs between systems.
pub(crate) fn device(stat: &rustix::fs::Stat) -> u64 {
    stat.st_dev
}

/// Permission bits as a `Mode`, whose raw width differs between systems.
pub(crate) fn mode(bits: u32) -> rustix::fs::Mode {
    rustix::fs::Mode::from_raw_mode(bits)
}
