//! Process and process-group identities for conservative recovery.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::process::{Child, Command, ExitStatus};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

use crate::cancel::Token;
use crate::os::{self, ClockRead, Look, Member, ProcRead, Wake, read_stat};
use crate::text::Text;

#[cfg(target_os = "linux")]
pub use crate::os::pidfd_exited;

/// How often a stopped group's members are checked once its leader is gone,
/// since they have nothing to wait on. Backs off to the max.
const SETTLE_POLL: Duration = Duration::from_millis(20);
const SETTLE_POLL_MAX: Duration = Duration::from_millis(250);
/// How long cleanup after a failure waits for a killed group, so a process
/// stuck in uninterruptible sleep can't hang the caller.
pub const CLEANUP_BOUND: Duration = Duration::from_secs(10);
/// How often a stop looks around when it has nothing to block on.
const FALLBACK_POLL: Duration = Duration::from_millis(20);
/// How many times a kill reads its group again for members born after the
/// read before, so one that keeps forking can't hold the kill forever.
const RESWEEPS: usize = 5;

/// The smallest pid space a sweep after a leader's signal trusts: a group
/// that reused the leader's number inside the sweep's short window would
/// need the kernel to hand out this many pids first. It's Linux's default
/// `pid_max` on the smallest systems.
const MIN_PID_MAX: u64 = 32_768;

/// The looks a kill takes around its leader's signal: `clock` just before
/// and just after it, `pid_max` for how far pids go before they're reused,
/// and `sent`, told right after whether the signal went out. A seam, so
/// tests can order and time them.
struct AroundLeader<C, P, S> {
    clock: C,
    pid_max: P,
    sent: S,
}

/// The real looks.
fn around_leader()
-> AroundLeader<impl Fn(Look) -> Option<ClockRead>, impl Fn() -> Option<u64>, impl Fn(bool)> {
    AroundLeader {
        clock: os::start_clock_now,
        pid_max: os::pid_max,
        sent: |_| {},
    }
}

/// Telling a recorded process group apart from one that reused its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupOwnership {
    /// The recorded leader is still present in the recorded process group.
    Owned,
    /// The original group is gone, or the machine has rebooted since it ran.
    Gone,
    /// Its identity cannot be proven, so it must stay protected.
    Unknown,
}

/// This boot's id. A process recorded under another one is long gone.
pub fn boot_id() -> Option<String> {
    read_boot_id().ok()
}

pub(crate) fn read_boot_id() -> io::Result<String> {
    os::boot_id()
}

/// Whether this process ignores SIGINT. Children inherit an ignored SIGINT,
/// and then Legendary never gets the interrupt a cancel sends it. A status
/// that can't be read counts as not ignored.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn sigint_ignored() -> bool {
    std::fs::read_to_string("/proc/self/status").is_ok_and(|status| sigint_ignored_in(&status))
}

/// Whether the `SigIgn` mask in a `/proc/<pid>/status` says SIGINT is ignored.
/// The mask holds signal N at bit N - 1, so SIGINT is bit 1.
#[cfg(test)]
fn sigint_ignored_in(status: &str) -> bool {
    const SIGINT_BIT: u64 = 1 << 1;
    status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .and_then(|mask| u64::from_str_radix(mask.trim(), 16).ok())
        .is_some_and(|mask| mask & SIGINT_BIT != 0)
}

/// When a process started: in clock ticks since boot on Linux, as
/// `/proc/<pid>/stat` records it, and in microseconds since the epoch on
/// macOS. Only ever compared on the machine that recorded it. None once it
/// is gone or unreadable.
pub fn start_time(pid: u32) -> Option<u64> {
    match read_stat(pid) {
        ProcRead::Found(stat) => Some(stat.start_time),
        ProcRead::Gone | ProcRead::Unknown => None,
    }
}

/// Lowers a freshly spawned child's soft core size limit to exactly 1 byte, so
/// the Wine processes it starts inherit it. Canceling tears Wine down with
/// SIGQUIT, and one caught before it installs its handler would dump core and
/// raise a desktop notification.
///
/// It is 1 and not 0 on purpose: when `core_pattern` pipes to a handler such as
/// systemd-coredump, the kernel ignores a 0 limit and still runs the handler,
/// but a limit of exactly 1 is a special case that skips it entirely. The hard
/// limit is left alone. Only for children wineo can cancel; programs the user
/// plays keep the normal limit so real crashes stay debuggable.
///
/// This runs after `spawn` since the crate forbids unsafe code, so a process
/// that crashes in its first instants can still dump. A failure is ignored: the
/// operation matters more than a quiet crash.
pub fn quiet_core_dumps(child: &Child) {
    let _ = os::quiet_core_dumps(child.id());
}

/// A process group as it was when it started: its number, the boot it ran
/// in, and when its leader started, so a later group that reuses the number
/// is never mistaken for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub group: u32,
    pub boot_id: String,
    pub leader_start: u64,
}

impl Identity {
    /// The group `leader` leads, read now. None once either part is unreadable.
    pub fn of(leader: u32) -> Option<Self> {
        Some(Self {
            group: leader,
            boot_id: boot_id()?,
            leader_start: start_time(leader)?,
        })
    }

    /// A recorded identity, which is no identity at all with a part missing.
    pub fn recorded(
        group: Option<u32>,
        boot_id: Option<&str>,
        leader_start: Option<u64>,
    ) -> Option<Self> {
        Some(Self {
            group: group?,
            boot_id: boot_id?.to_owned(),
            leader_start: leader_start?,
        })
    }

    /// Checks whether the recorded leader still identifies the recorded group.
    pub fn ownership(&self) -> GroupOwnership {
        let Some(current_boot) = boot_id() else {
            return GroupOwnership::Unknown;
        };
        classify_group(
            Some(&self.boot_id),
            Some(&current_boot),
            Some(self.leader_start),
            read_stat(self.group),
            group_exists(self.group),
            self.group,
        )
    }

    /// Signals each verified member through its `Member` handle. The caller never signals a
    /// process by a group number alone, which could be reused between checking
    /// and killing.
    pub fn signal_if_owned(&self, signal: Signal) -> io::Result<GroupOwnership> {
        self.signal_if_owned_by(signal, &read_stat)
    }

    /// `signal_if_owned`, also telling whether any signal was sent. One that
    /// loses its proof partway answers `Unknown`, or an error, with some
    /// members already signaled.
    pub(crate) fn signal_if_owned_noting(
        &self,
        signal: Signal,
    ) -> (io::Result<GroupOwnership>, bool) {
        let mut signaled = false;
        let ownership = self.signal_if_owned_telling(
            signal,
            &read_stat,
            &open_group_members,
            &around_leader(),
            &mut signaled,
        );
        (ownership, signaled)
    }

    /// `signal_if_owned`, re-checking each member just before its signal
    /// with `read`.
    fn signal_if_owned_by(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
    ) -> io::Result<GroupOwnership> {
        self.signal_if_owned_with(signal, read, &open_group_members)
    }

    /// `signal_if_owned_by`, with the group's members listed by `list`.
    fn signal_if_owned_with(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
        list: &impl Fn(u32) -> Result<Vec<(u32, u64, Member)>, ()>,
    ) -> io::Result<GroupOwnership> {
        self.signal_if_owned_clocked(signal, read, list, &around_leader())
    }

    /// `signal_if_owned_with`, with the looks around the leader's signal
    /// taken through `around`.
    fn signal_if_owned_clocked(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
        list: &impl Fn(u32) -> Result<Vec<(u32, u64, Member)>, ()>,
        around: &AroundLeader<
            impl Fn(Look) -> Option<ClockRead>,
            impl Fn() -> Option<u64>,
            impl Fn(bool),
        >,
    ) -> io::Result<GroupOwnership> {
        self.signal_if_owned_telling(signal, read, list, around, &mut false)
    }

    /// `signal_if_owned_clocked`, setting `signaled` once any signal is
    /// sent, whatever the answer.
    fn signal_if_owned_telling(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
        list: &impl Fn(u32) -> Result<Vec<(u32, u64, Member)>, ()>,
        around: &AroundLeader<
            impl Fn(Look) -> Option<ClockRead>,
            impl Fn() -> Option<u64>,
            impl Fn(bool),
        >,
        signaled: &mut bool,
    ) -> io::Result<GroupOwnership> {
        let group = self.group;
        match self.ownership() {
            GroupOwnership::Owned => {}
            other => return Ok(other),
        }

        let members = match list(group) {
            Ok(members) => members,
            Err(()) => return Ok(GroupOwnership::Unknown),
        };
        match group_has_live_members(group) {
            Some(false) => return Ok(GroupOwnership::Owned),
            Some(true) => {}
            None => return Ok(GroupOwnership::Unknown),
        }
        let Some((_, _, leader_handle)) = members
            .iter()
            .find(|(pid, start, _)| *pid == group && *start == self.leader_start)
        else {
            return Ok(GroupOwnership::Unknown);
        };
        if !self.leader_is_recorded() || leader_handle.exited().unwrap_or(true) {
            return Ok(match self.ownership() {
                GroupOwnership::Gone => GroupOwnership::Gone,
                GroupOwnership::Owned | GroupOwnership::Unknown => GroupOwnership::Unknown,
            });
        }

        let mut seen = BTreeSet::new();
        let mut leader = None;
        for (pid, start_time, member) in members {
            if pid == group {
                leader = Some((start_time, member));
                continue;
            }
            if !self.leader_is_recorded() {
                return Ok(GroupOwnership::Unknown);
            }
            // A member that can't be checked is never signalled, and then
            // nothing here may count as proof.
            match member_is_recorded_by(read, pid, group, start_time) {
                Some(true) => {}
                Some(false) => continue,
                None => return Ok(GroupOwnership::Unknown),
            }
            if !member.exited()? {
                *signaled |= member.signal(signal)?;
            }
            seen.insert((pid, start_time));
        }
        // A member can fork while the others are signalled, and its child
        // was never read. The live leader proves the group for these reads.
        *signaled |= self.resweep(signal, read, list, &mut seen, None, &|| {
            self.leader_is_recorded()
        });
        let Some((start_time, member)) = leader else {
            return Ok(GroupOwnership::Unknown);
        };
        // Like a member's, a leader read that can't tell leaves it unsignalled,
        // and then the kills already sent prove nothing.
        let Some(leader_seen) = self.leader_recorded_by(read) else {
            return Ok(GroupOwnership::Unknown);
        };
        // The clock is read right before the leader's signal and right
        // after, so the gap between the reads covers only the signal.
        let mut window = None;
        if leader_seen && start_time == self.leader_start && !member.exited()? {
            let before = if signal == Signal::KILL {
                (around.clock)(Look::Before)
            } else {
                None
            };
            let sent = member.signal(signal)?;
            (around.sent)(sent);
            let after = before.and_then(|_| (around.clock)(Look::After));
            *signaled |= sent;
            if sent {
                window = before.zip(after);
            }
        }
        // The leader can fork right up to its signal, which leaves nothing to
        // prove the group by, so members are judged by when they were born,
        // and only after a signal this kill sent the leader. The cutoff comes
        // from the clock read after the signal, plus slack for a fork in
        // flight as the SIGKILL landed, so what the leader forked before it
        // died is below it. A group that reused the number would need it
        // freed and handed out again between the read before the signal and
        // the cutoff: at most the allowed gap between the reads plus the
        // slack (four ticks on Linux, ten milliseconds on macOS), and a full
        // wrap of the pid space within it, at least `MIN_PID_MAX` forks. When
        // the reads are further apart than that, or the pid space is
        // smaller, nothing is swept and the settlement wait takes over. Each
        // read also checks who holds the leader's number. Only a KILL sweeps
        // after the leader.
        if let Some((before, after)) = window
            && (around.pid_max)().is_some_and(|max| max >= MIN_PID_MAX)
            && let Some(cutoff) = os::cutoff_after(before, after)
        {
            *signaled |= self.resweep(signal, read, list, &mut seen, Some(cutoff), &|| true);
        }

        if *signaled {
            Ok(GroupOwnership::Owned)
        } else {
            Ok(self.ownership())
        }
    }

    /// Signals members of a group whose ownership was established while its
    /// leader was live and whose caller still holds the active operation lock.
    /// This can continue a cleanup after that leader has exited, since an
    /// extant group with a dead leader still needs settling.
    pub fn signal_if_live(&self, signal: Signal) -> io::Result<GroupOwnership> {
        self.signal_if_live_by(signal, &read_stat)
    }

    /// `signal_if_live`, re-checking each member just before its signal with
    /// `read`.
    fn signal_if_live_by(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
    ) -> io::Result<GroupOwnership> {
        self.signal_if_live_with(signal, read, &open_group_members)
    }

    /// `signal_if_live_by`, with the group's members listed by `list`.
    fn signal_if_live_with(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
        list: &impl Fn(u32) -> Result<Vec<(u32, u64, Member)>, ()>,
    ) -> io::Result<GroupOwnership> {
        let ownership = self.ownership();
        if ownership != GroupOwnership::Owned {
            return Ok(ownership);
        }
        let members = match list(self.group) {
            Ok(members) => members,
            Err(()) => return Ok(GroupOwnership::Unknown),
        };
        if self.ownership() != GroupOwnership::Owned {
            return Ok(GroupOwnership::Unknown);
        }
        let mut seen = BTreeSet::new();
        let mut signaled = false;
        for (pid, start_time, member) in members {
            if self.ownership() != GroupOwnership::Owned {
                return Ok(GroupOwnership::Unknown);
            }
            match member_is_recorded_by(read, pid, self.group, start_time) {
                Some(true) => {}
                Some(false) => continue,
                None => return Ok(GroupOwnership::Unknown),
            }
            if !member.exited()? {
                signaled |= member.signal(signal)?;
            }
            seen.insert((pid, start_time));
        }
        // Members born while the others were signalled. The leader, live or
        // an unreaped zombie, still proves the group before each signal.
        signaled |= self.resweep(signal, read, list, &mut seen, None, &|| {
            self.ownership() == GroupOwnership::Owned
        });
        if signaled {
            Ok(GroupOwnership::Owned)
        } else {
            Ok(self.ownership())
        }
    }

    /// Reads the group again, up to `RESWEEPS` times, signalling each
    /// member not in `seen` that passes the checks the first read's members
    /// did, until a read finds nothing new. `proves` must hold just before
    /// each signal. `seen` gains a member once it's signalled or found
    /// exited, so one skipped as not yet in the group is looked at again.
    /// Whether any signal was sent. Only a SIGKILL sweeps: a program asked
    /// to close with anything else may fork helpers to shut down, and those
    /// are its own to finish; the KILL that follows a stop sweeps them.
    ///
    /// With `born_before`, a member that started at or after it is left
    /// alone and doesn't count as new.
    ///
    /// Anything that can't be read or checked, or `proves` failing, only
    /// ends the sweeping: what the first read's signals proved stands, and
    /// the caller's settlement wait decides the rest.
    fn resweep(
        &self,
        signal: Signal,
        read: &impl Fn(u32) -> ProcRead,
        list: &impl Fn(u32) -> Result<Vec<(u32, u64, Member)>, ()>,
        seen: &mut BTreeSet<(u32, u64)>,
        born_before: Option<u64>,
        proves: &impl Fn() -> bool,
    ) -> bool {
        if signal != Signal::KILL {
            return false;
        }
        let mut signaled = false;
        for _ in 0..RESWEEPS {
            let Ok(members) = list(self.group) else {
                break;
            };
            // Another process holding the leader's number means the group is
            // gone; checked before any of this read is signalled, as members
            // come in pid order and one can sort before it. Read directly
            // too, since the list leaves out a zombie holding it.
            if members
                .iter()
                .any(|(pid, start, _)| *pid == self.group && *start != self.leader_start)
            {
                break;
            }
            match read(self.group) {
                ProcRead::Found(stat)
                    if stat.start_time != self.leader_start || stat.group != self.group =>
                {
                    break;
                }
                ProcRead::Unknown => break,
                ProcRead::Found(_) | ProcRead::Gone => {}
            }
            let mut found = false;
            for (pid, start_time, member) in members {
                // The leader is signalled on its own.
                if pid == self.group
                    || seen.contains(&(pid, start_time))
                    || born_before.is_some_and(|cutoff| start_time >= cutoff)
                {
                    continue;
                }
                found = true;
                if !proves() {
                    return signaled;
                }
                match member_is_recorded_by(read, pid, self.group, start_time) {
                    Some(true) => {}
                    Some(false) => continue,
                    None => return signaled,
                }
                match member.exited() {
                    Ok(true) => {}
                    Ok(false) => match member.signal(signal) {
                        Ok(sent) => signaled |= sent,
                        Err(_) => return signaled,
                    },
                    Err(_) => return signaled,
                }
                seen.insert((pid, start_time));
            }
            if !found {
                break;
            }
        }
        signaled
    }

    /// Kills the group if its leader still proves it, or, failing that, if it
    /// is still the live group the caller established.
    pub fn kill_now(&self) -> io::Result<GroupOwnership> {
        let ownership = self.signal_if_owned(Signal::KILL)?;
        if ownership != GroupOwnership::Unknown {
            return Ok(ownership);
        }
        self.signal_if_live(Signal::KILL)
    }

    fn leader_is_recorded(&self) -> bool {
        self.leader_recorded_by(&read_stat) == Some(true)
    }

    /// Whether the recorded leader still leads the group, read with `read`.
    /// None when the boot or the leader can't be read.
    fn leader_recorded_by(&self, read: &impl Fn(u32) -> ProcRead) -> Option<bool> {
        if boot_id()? != self.boot_id {
            return Some(false);
        }
        member_is_recorded_by(read, self.group, self.group, self.leader_start)
    }
}

/// How a group stop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The leader exited without a stop being requested.
    Exited,
    /// Stopped, with nothing in the group left running.
    Stopped,
    /// Stopped and killed, but the group couldn't be inspected to confirm it.
    Unconfirmed,
}

/// What a stop does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Ask programs to close.
    Ask,
    /// Kill what is left, the first time.
    Kill,
    /// Kill again, for a kill that can miss a program still starting.
    Rekill,
}

/// How far a stop has gone: the first request asks programs to close, and a
/// forced or repeated one, or the end of `grace`, kills them.
#[derive(Debug)]
pub struct Escalation {
    grace: Duration,
    retry: Option<Duration>,
    asked: bool,
    killed: Option<Instant>,
    due: Option<Instant>,
    /// The token level already acted on.
    seen: u8,
}

impl Escalation {
    pub fn new(grace: Duration, retry: Option<Duration>) -> Self {
        Self {
            grace,
            retry,
            asked: false,
            killed: None,
            due: None,
            seen: 0,
        }
    }

    pub fn request(&mut self, forced: bool, now: Instant) -> Option<Step> {
        if forced || self.stopping() {
            let step = if self.killed.is_some() {
                Step::Rekill
            } else {
                Step::Kill
            };
            self.killed.get_or_insert(now);
            self.due = self.retry.map(|retry| now + retry);
            return Some(step);
        }
        self.asked = true;
        self.due = Some(now + self.grace);
        Some(Step::Ask)
    }

    /// The kill that falls due at the end of the grace period or a retry.
    pub fn poll(&mut self, now: Instant) -> Option<Step> {
        let due = self.due.is_some_and(|due| due <= now);
        due.then(|| self.request(true, now)).flatten()
    }

    /// A request for each new token level, or else `poll`.
    pub fn follow(&mut self, token: &Token, now: Instant) -> Option<Step> {
        let level = u8::from(token.is_canceled()) + u8::from(token.is_forced());
        if level <= self.seen {
            return self.poll(now);
        }
        self.seen = level;
        self.request(level == 2, now)
    }

    pub fn stopping(&self) -> bool {
        self.asked || self.killed.is_some()
    }

    pub fn killed_at(&self) -> Option<Instant> {
        self.killed
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }
}

/// Signals the group `leader` leads. Only for an unreaped child: even as a
/// zombie it keeps the group number from being reused, so this needs no
/// `/proc` check and still works when processes can't be inspected. A group
/// left with only zombies has nothing to signal, which macOS reports as
/// `EPERM`; that's a cancel racing the leader's exit, not a failure.
pub fn signal_led_group(leader: &Child, signal: Signal) -> io::Result<()> {
    signal_led_group_with(
        leader.id(),
        signal,
        kill_process_group,
        os::refused_for_zombies,
        os::ZOMBIE_SETTLE,
        Instant::now,
        std::thread::sleep,
    )
}

/// `signal_led_group` for the group `leader` leads, signalled by `kill`.
/// A refusal counts as a group of zombies once `only_zombies` says so,
/// asked again until `settle` has passed on `now`, sleeping with `sleep`
/// between, and never after it.
fn signal_led_group_with(
    leader: u32,
    signal: Signal,
    kill: impl Fn(Pid, Signal) -> Result<(), Errno>,
    only_zombies: impl Fn(u32) -> bool,
    settle: Duration,
    now: impl Fn() -> Instant,
    sleep: impl Fn(Duration),
) -> io::Result<()> {
    let group = i32::try_from(leader)
        .ok()
        .and_then(Pid::from_raw)
        .ok_or(Errno::INVAL)?;
    match kill(group, signal) {
        Ok(()) | Err(Errno::SRCH) => Ok(()),
        Err(Errno::PERM) => {
            let deadline = now() + settle;
            loop {
                if now() > deadline {
                    return Err(Errno::PERM.into());
                }
                if only_zombies(leader) {
                    return Ok(());
                }
                let left = deadline.saturating_duration_since(now());
                if left.is_zero() {
                    return Err(Errno::PERM.into());
                }
                sleep(left.min(Duration::from_millis(5)));
            }
        }
        Err(err) => Err(err.into()),
    }
}

/// Signals `pid` if `still_meant`, asked once the process is pinned, says
/// it's still the one the caller means, so a number reused by another
/// process in between is never signalled. False when it was gone or not
/// meant any more.
pub(crate) fn signal_pinned(
    pid: u32,
    signal: Signal,
    still_meant: impl FnOnce() -> crate::error::Result<bool>,
) -> crate::error::Result<bool> {
    let failed = |err: io::Error| crate::error::Error::Io {
        context: Text::plain(format!("failed to signal process {pid}")),
        source: err,
    };
    let Some(member) = Member::pin(pid).map_err(failed)? else {
        return Ok(false);
    };
    if !still_meant()? {
        return Ok(false);
    }
    member.signal(signal).map_err(failed)
}

/// Whether a child has exited, leaving it unreaped. A reaped one is an error.
pub fn leader_exited(leader: &Child) -> io::Result<bool> {
    let pid = Pid::from_raw(leader.id() as i32).ok_or(Errno::INVAL)?;
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    // Unlike std's `try_wait`, rustix doesn't retry after a signal handler.
    loop {
        match waitid(WaitId::Pid(pid), options) {
            Ok(status) => return Ok(status.is_some()),
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// Waits for `leader`, an unreaped child leading its own group, stopping the
/// group as `token` and `escalation` say: `ask` first, then SIGKILL. `on`
/// hears `None` each time round and each step once it is signaled; an error
/// from it kills the group, and comes back with how the group ended. Returns
/// once the leader exits and, after a stop, nothing in the group is left
/// running or that can't be inspected after a kill. The leader stays unreaped
/// for the caller. The outer error is the helper's own, the inner one `on`'s.
///
/// It sleeps until the leader exits, the token rises, or a stop deadline
/// passes. `tick` adds a wakeup for a caller with work of its own, such as
/// reading output.
pub fn stop_group<E>(
    leader: &Child,
    ask: Signal,
    escalation: &mut Escalation,
    token: &Token,
    tick: Option<Duration>,
    on: impl FnMut(Option<Step>) -> Result<(), E>,
) -> io::Result<Result<Ended, (E, Ended)>> {
    stop_group_probed(
        leader,
        ask,
        escalation,
        token,
        tick,
        on,
        group_has_live_members,
    )
}

pub(crate) fn stop_group_probed<E>(
    leader: &Child,
    ask: Signal,
    escalation: &mut Escalation,
    token: &Token,
    tick: Option<Duration>,
    on: impl FnMut(Option<Step>) -> Result<(), E>,
    members: impl Fn(u32) -> Option<bool>,
) -> io::Result<Result<Ended, (E, Ended)>> {
    let wake = Wake::open(leader, token);
    stop_group_with(leader, ask, escalation, token, tick, on, members, wake)
}

/// `stop_group_probed` with its wake source given. Without one it polls,
/// so a spawned leader is never left behind over a missing wake source.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stop_group_with<E>(
    leader: &Child,
    ask: Signal,
    escalation: &mut Escalation,
    token: &Token,
    tick: Option<Duration>,
    mut on: impl FnMut(Option<Step>) -> Result<(), E>,
    members: impl Fn(u32) -> Option<bool>,
    wake: io::Result<Wake>,
) -> io::Result<Result<Ended, (E, Ended)>> {
    let wake = wake.ok();
    let mut settle_poll = SETTLE_POLL;
    loop {
        if let Err(err) = on(None) {
            return abandon(leader, &members, err, CLEANUP_BOUND);
        }
        // Checked before signaling, so a reaped leader is an error, not a
        // signal to whatever reused its number.
        let exited = leader_exited(leader)?;
        let now = Instant::now();
        let mut next = escalation.follow(token, now);
        while let Some(step) = next {
            // Signaled before `on` runs, so a failing cleanup there can never
            // keep the group alive.
            signal_led_group(leader, if step == Step::Ask { ask } else { Signal::KILL })?;
            if let Err(err) = on(Some(step)) {
                return abandon(leader, &members, err, CLEANUP_BOUND);
            }
            // A zero grace period kills along with the ask.
            next = (step == Step::Ask).then(|| escalation.poll(now)).flatten();
        }
        let mut timeout = tick;
        let mut shorten = |by: Duration| timeout = Some(timeout.map_or(by, |t| t.min(by)));
        if exited {
            if !escalation.stopping() {
                return Ok(Ok(Ended::Exited));
            }
            match members(leader.id()) {
                Some(false) => return Ok(Ok(Ended::Stopped)),
                // A delivered SIGKILL doesn't prove a member in uninterruptible
                // sleep is gone, so the caller decides what that means.
                None if escalation.killed_at().is_some() => return Ok(Ok(Ended::Unconfirmed)),
                // A group kill can miss a member that joins after it, such as
                // one macOS was still forking, so a kill goes on until none is
                // left. What the next read finds decides the end, not this.
                Some(true) if escalation.killed_at().is_some() => {
                    let _ = signal_led_group(leader, Signal::KILL);
                }
                _ => {}
            }
            shorten(settle_poll);
            settle_poll = (settle_poll * 2).min(SETTLE_POLL_MAX);
        }
        if let Some(due) = escalation.deadline() {
            shorten(due.saturating_duration_since(now));
        }
        match &wake {
            Some(wake) => wake.wait(!exited, timeout)?,
            None => token.wait_timeout(timeout.map_or(FALLBACK_POLL, |t| t.min(FALLBACK_POLL))),
        }
    }
}

/// Ends a stop whose caller failed: kills the whole group and waits, up to
/// `bound`, until nothing in it is left running, killing it again each time
/// round for a member that joined after a kill. Returns the error with how
/// the group ended, `Unconfirmed` if that couldn't be seen in time, since a
/// process in uninterruptible sleep can outlast SIGKILL. The leader stays
/// unreaped.
fn abandon<E>(
    leader: &Child,
    members: &impl Fn(u32) -> Option<bool>,
    err: E,
    bound: Duration,
) -> io::Result<Result<Ended, (E, Ended)>> {
    signal_led_group(leader, Signal::KILL)?;
    let deadline = Instant::now() + bound;
    let mut poll = SETTLE_POLL;
    loop {
        if leader_exited(leader)? {
            match members(leader.id()) {
                Some(false) => return Ok(Err((err, Ended::Stopped))),
                None => return Ok(Err((err, Ended::Unconfirmed))),
                Some(true) => {}
            }
        }
        // The first kill landed, so a failed repeat only means the next read
        // decides, the same as when nothing joined.
        let _ = signal_led_group(leader, Signal::KILL);
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(Err((err, Ended::Unconfirmed)));
        }
        std::thread::sleep(poll.min(left));
        poll = (poll * 2).min(SETTLE_POLL_MAX);
    }
}

/// Kills the group `leader` leads and reaps the leader, for a caller giving
/// up on a run. Only for a child nothing has reaped yet. Gives up after
/// `CLEANUP_BOUND`, leaving a leader stuck in uninterruptible sleep unreaped
/// rather than hanging; false then, and true once the leader is reaped.
pub fn kill_and_reap(leader: &mut Child) -> bool {
    kill_and_reap_with(leader, CLEANUP_BOUND, group_has_live_members)
}

/// [`kill_and_reap`] for a caller whose stop already killed the group until
/// none was left or its bound ran out, as [`abandon`] does: one more kill and
/// the leader's reap, without waiting on the members a second time, so a
/// member stuck in uninterruptible sleep costs one bound, not two.
pub fn kill_once_and_reap(leader: &mut Child) -> bool {
    let _ = signal_led_group(leader, Signal::KILL);
    reap_within(leader, CLEANUP_BOUND, |leader| {
        leader.try_wait().map(|status| status.is_some())
    })
}

/// [`kill_and_reap`] with the group's members read by `members`. A group
/// kill can miss a member that joins after it, such as one macOS was still
/// forking, so once the leader has exited it kills again while a member is
/// left, as [`abandon`] does, and only then reaps: the unreaped leader keeps
/// the group number from being reused meanwhile. Members it can't read end
/// the wait, as there. The bound counts from before the first kill, and no
/// read starts after it.
pub(crate) fn kill_and_reap_with(
    leader: &mut Child,
    bound: Duration,
    members: impl Fn(u32) -> Option<bool>,
) -> bool {
    kill_and_reap_inner(leader, bound, members, false).reaped
}

/// What [`kill_and_reap_report`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cleaned {
    /// The leader was reaped, as [`kill_and_reap`] returns.
    pub reaped: bool,
    /// The bound ran out and the group still had a member alive.
    pub member_left: bool,
}

/// [`kill_and_reap_with`], also saying whether a member outlived the bound.
/// Only a wait that ran out of time reads once more to tell, since the last
/// read may be older than the kill that followed it, so this is the one
/// variant that reads after the bound. Members that can't be read don't count
/// as left, and the leader is still unreaped for that read, so the group
/// number is still its own.
pub(crate) fn kill_and_reap_report(
    leader: &mut Child,
    bound: Duration,
    members: impl Fn(u32) -> Option<bool>,
) -> Cleaned {
    kill_and_reap_inner(leader, bound, members, true)
}

/// The wait both variants share; only `report` reads at the bound.
fn kill_and_reap_inner(
    leader: &mut Child,
    bound: Duration,
    members: impl Fn(u32) -> Option<bool>,
    report: bool,
) -> Cleaned {
    let deadline = Instant::now() + bound;
    let _ = signal_led_group(leader, Signal::KILL);
    let mut poll = SETTLE_POLL;
    let mut out_of_time = false;
    loop {
        match leader_exited(leader) {
            // Reaping decides, as before.
            Err(_) => break,
            // The kill is on its way; a repeat would add nothing yet.
            Ok(false) => {}
            Ok(true) => {
                if Instant::now() >= deadline {
                    out_of_time = true;
                    break;
                }
                if members(leader.id()) != Some(true) {
                    break;
                }
                // Like the first kill, a failed repeat only means the next
                // read decides.
                let _ = signal_led_group(leader, Signal::KILL);
            }
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            out_of_time = true;
            break;
        }
        std::thread::sleep(poll.min(left));
        poll = (poll * 2).min(SETTLE_POLL_MAX);
    }
    let member_left = report && out_of_time && members(leader.id()) == Some(true);
    let reaped = reap_within(
        leader,
        deadline.saturating_duration_since(Instant::now()),
        |leader| leader.try_wait().map(|status| status.is_some()),
    );
    Cleaned {
        reaped,
        member_left,
    }
}

/// A child run on one thread that another can end at any moment, for work
/// that must not outlive whoever asked for it. Clones share the child.
#[derive(Clone, Default)]
pub(crate) struct TrackedChild(Arc<Mutex<Tracked>>);

#[derive(Default)]
struct Tracked {
    closed: bool,
    child: Option<Child>,
}

impl TrackedChild {
    fn lock(&self) -> MutexGuard<'_, Tracked> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `act` unless this is closed. `close` waits for it to finish.
    pub(crate) fn unless_closed<T>(&self, act: impl FnOnce() -> T) -> Option<T> {
        let tracked = self.lock();
        (!tracked.closed).then(act)
    }

    /// Spawns `command`, which must lead its own group, and waits for it.
    /// None when `close` got there first, before the spawn or during the wait.
    pub(crate) fn run(&self, command: &mut Command) -> io::Result<Option<ExitStatus>> {
        let pid = {
            // Spawning under the lock leaves `close` no gap: it either stops
            // this spawn or finds the child.
            let mut tracked = self.lock();
            if tracked.closed {
                return Ok(None);
            }
            let child = command.spawn()?;
            let pid = Pid::from_raw(child.id() as i32).ok_or(Errno::INVAL)?;
            tracked.child = Some(child);
            pid
        };
        // NOWAIT keeps it a zombie, so `close` can't signal a reused number.
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
        let waited = loop {
            match waitid(WaitId::Pid(pid), options) {
                Err(Errno::INTR) => {}
                other => break other,
            }
        };
        let mut tracked = self.lock();
        let Some(mut child) = tracked.child.take() else {
            return Ok(None);
        };
        match waited {
            Ok(_) => child.wait().map(Some),
            Err(err) => {
                kill_and_reap(&mut child);
                Err(err.into())
            }
        }
    }

    /// Ends and reaps a running child, and refuses anything later. False if
    /// the child couldn't be reaped within `CLEANUP_BOUND`. A child that already
    /// exited finished its work, so what it left in its group stays, just as if
    /// `run` had got to it first.
    pub(crate) fn close(&self) -> bool {
        let child = {
            let mut tracked = self.lock();
            tracked.closed = true;
            tracked.child.take()
        };
        child.is_none_or(|mut child| {
            matches!(child.try_wait(), Ok(Some(_))) || kill_and_reap(&mut child)
        })
    }
}

/// A failed stop's error, saying `unconfirmed` too unless its group was seen
/// to stop and its leader reaped.
pub(crate) fn failed_stop(
    err: crate::error::Error,
    settled: bool,
    unconfirmed: &str,
) -> crate::error::Error {
    if settled {
        return err;
    }
    crate::error::Error::Unsettled(
        Text::plain(format!(
            "{unconfirmed} after: {}",
            crate::error::chain(&err)
        ))
        .into(),
    )
}

/// Reaps `leader` through `reap` once it can be, for up to `bound`.
fn reap_within(
    leader: &mut Child,
    bound: Duration,
    mut reap: impl FnMut(&mut Child) -> io::Result<bool>,
) -> bool {
    let deadline = Instant::now() + bound;
    let mut poll = SETTLE_POLL;
    loop {
        if reap(leader).unwrap_or(false) {
            return true;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        std::thread::sleep(poll.min(left));
        poll = (poll * 2).min(SETTLE_POLL_MAX);
    }
}

/// The ownership of a recorded identity. Missing identity is always unknown,
/// even if the numeric group is absent.
pub fn group_ownership(identity: Option<&Identity>) -> GroupOwnership {
    identity.map_or(GroupOwnership::Unknown, Identity::ownership)
}

fn classify_group(
    recorded_boot: Option<&str>,
    current_boot: Option<&str>,
    leader_start: Option<u64>,
    leader: ProcRead,
    group_exists: Option<bool>,
    group: u32,
) -> GroupOwnership {
    let (Some(recorded_boot), Some(current_boot), Some(leader_start)) =
        (recorded_boot, current_boot, leader_start)
    else {
        return GroupOwnership::Unknown;
    };
    if recorded_boot != current_boot {
        return GroupOwnership::Gone;
    }
    match leader {
        ProcRead::Found(stat) if stat.start_time != leader_start => GroupOwnership::Gone,
        ProcRead::Found(stat) if stat.group != group => GroupOwnership::Unknown,
        ProcRead::Found(_) => match group_exists {
            Some(true) => GroupOwnership::Owned,
            Some(false) => GroupOwnership::Gone,
            None => GroupOwnership::Unknown,
        },
        ProcRead::Gone => match group_exists {
            Some(true) => GroupOwnership::Unknown,
            Some(false) => GroupOwnership::Gone,
            None => GroupOwnership::Unknown,
        },
        ProcRead::Unknown => GroupOwnership::Unknown,
    }
}

/// Whether `pid` is still the member recorded with `start_time` in `group`,
/// as `read` reads it. None when it can't be read.
fn member_is_recorded_by(
    read: &impl Fn(u32) -> ProcRead,
    pid: u32,
    group: u32,
    start_time: u64,
) -> Option<bool> {
    match read(pid) {
        ProcRead::Found(stat) => Some(stat.start_time == start_time && stat.group == group),
        ProcRead::Gone => Some(false),
        ProcRead::Unknown => None,
    }
}

/// Whether a group whose leader has exited has nothing left that can run.
/// Killing a group can reap its leader before the rest, and a group number
/// is not reused while any member, zombie or not, remains. `None` means the
/// leader is not gone or the group could not be inspected.
pub fn leaderless_group_settled(group: u32) -> Option<bool> {
    if !matches!(read_stat(group), ProcRead::Gone) {
        return None;
    }
    match group_exists(group)? {
        false => Some(true),
        true => group_has_live_members(group).map(|live| !live),
    }
}

/// Returns whether a group has a process that can still run or fork.
pub fn group_has_live_members(group: u32) -> Option<bool> {
    os::group_has_live_members(group)
}

fn open_group_members(group: u32) -> Result<Vec<(u32, u64, Member)>, ()> {
    let mut members = BTreeMap::new();
    for pid in os::pids_maybe_in(group).ok_or(())? {
        let stat = match read_stat(pid) {
            ProcRead::Found(stat) => stat,
            ProcRead::Gone => continue,
            ProcRead::Unknown => return Err(()),
        };
        if stat.group != group {
            continue;
        }
        let member = match Member::open(pid, stat.start_time, group) {
            Ok(Some(member)) => member,
            Ok(None) => continue,
            Err(_) => return Err(()),
        };
        match member_is_recorded_by(&read_stat, pid, group, stat.start_time) {
            Some(true) => {
                if member.exited().map_err(|_| ())? {
                    continue;
                }
                members.insert(pid, (stat.start_time, member));
            }
            Some(false) => {}
            None => return Err(()),
        }
    }
    Ok(members
        .into_iter()
        .map(|(pid, (start_time, member))| (pid, start_time, member))
        .collect())
}

pub(crate) fn group_exists(group: u32) -> Option<bool> {
    os::group_exists(group)
}

#[cfg(test)]
mod tests;
