use rustix::process::{WaitId, WaitIdOptions, waitid};
#[cfg(target_os = "linux")]
use std::fs;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::*;
use crate::os::ProcStat;
use crate::test_script::KillOnDrop;
// The /proc parsers and their fake only exist on Linux.
#[cfg(target_os = "linux")]
use crate::os::{
    Probe, group_live_in, group_live_settled, parse_stat_live, parse_stat_read, reread_reaped,
};

/// A process's state, parent, and group, or how reading its stat fails.
#[cfg(target_os = "linux")]
type FakeStat = Result<(char, u32, u32), Errno>;

/// A stand-in for `/proc` and `getpgid`. A denied entry's group is
/// given separately, as only the kernel would know it.
#[cfg(target_os = "linux")]
struct FakeProc {
    pids: Vec<u32>,
    read: Box<dyn Fn(u32) -> io::Result<String>>,
    group_of: Box<dyn Fn(u32) -> io::Result<u32>>,
}

#[cfg(target_os = "linux")]
impl FakeProc {
    fn new(entries: Vec<(u32, FakeStat)>, groups: Vec<(u32, Result<u32, Errno>)>) -> Self {
        let error = |errno: Errno| io::Error::from_raw_os_error(errno.raw_os_error());
        Self {
            pids: entries.iter().map(|(pid, _)| *pid).collect(),
            read: Box::new(move |pid| {
                match entries
                    .iter()
                    .find(|(entry, _)| *entry == pid)
                    .map(|(_, stat)| *stat)
                {
                    Some(Ok((state, parent, group))) => Ok(format!(
                        "{pid} (fake) {state} {parent} {group} 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 42 0\n"
                    )),
                    Some(Err(errno)) => Err(error(errno)),
                    None => Err(error(Errno::NOENT)),
                }
            }),
            group_of: Box::new(
                move |pid| match groups.iter().find(|(entry, _)| *entry == pid) {
                    Some((_, Ok(group))) => Ok(*group),
                    Some((_, Err(errno))) => Err(error(*errno)),
                    None => Err(error(Errno::SRCH)),
                },
            ),
        }
    }

    fn probe(&self) -> Probe<'_> {
        Probe {
            read: &*self.read,
            group_of: &*self.group_of,
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn group_scans_skip_vanished_entries_and_others_groups() {
    bounded(
        Duration::from_secs(5),
        None,
        group_scans_skip_vanished_entries,
    );
}

#[cfg(target_os = "linux")]
fn group_scans_skip_vanished_entries() {
    let fake = FakeProc::new(
        vec![
            (10, Err(Errno::ACCESS)),
            (11, Err(Errno::PERM)),
            (12, Err(Errno::NOENT)),
            (13, Err(Errno::SRCH)),
            (14, Ok(('Z', 1, 55))),
            (15, Ok(('S', 1, 66))),
            (18, Err(Errno::PERM)),
        ],
        // 10 is in another group, and 11 and 18 have exited meanwhile.
        vec![(10, Ok(66)), (11, Err(Errno::SRCH))],
    );
    assert_eq!(group_live_in(&fake.pids, &fake.probe(), 55), Some(false));
    let fake = FakeProc::new(
        vec![(10, Err(Errno::ACCESS)), (16, Ok(('S', 1, 55)))],
        vec![(10, Ok(66))],
    );
    assert_eq!(group_live_in(&fake.pids, &fake.probe(), 55), Some(true));
    let fake = FakeProc::new(vec![(17, Err(Errno::IO))], vec![]);
    assert_eq!(group_live_in(&fake.pids, &fake.probe(), 55), None);
}

/// Scans `group` 55 over `lists`, one per call to the lister, with every
/// pid in `gone` reading as vanished and any other as a live member of 55.
/// Returns the answer and how many lists were taken.
#[cfg(target_os = "linux")]
fn settled_scan(lists: Vec<Vec<u32>>, gone: &[u32]) -> (Option<bool>, usize) {
    let taken = std::cell::Cell::new(0);
    let list = || {
        let list = lists.get(taken.get()).cloned();
        taken.set(taken.get() + 1);
        list
    };
    let read = |pid: u32| {
        if gone.contains(&pid) {
            Err(io::Error::from_raw_os_error(Errno::NOENT.raw_os_error()))
        } else {
            Ok(format!(
                "{pid} (fake) S 1 55 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 42 0\n"
            ))
        }
    };
    let group_of = |_| Err(io::Error::from_raw_os_error(Errno::SRCH.raw_os_error()));
    let probe = Probe {
        read: &read,
        group_of: &group_of,
    };
    let found = group_live_settled(&list, &probe, 55);
    (found, taken.get())
}

#[cfg(target_os = "linux")]
#[test]
fn a_member_that_forks_and_exits_between_list_and_read_is_not_a_false_empty() {
    // The first list holds the last live member 10, which forks 11 after the
    // list and exits before its read. Only a later list has 11.
    assert_eq!(
        settled_scan(vec![vec![10], vec![11]], &[10]),
        (Some(true), 2)
    );
    // At the latest, 11 shows only once 10's read found it gone, so a second
    // list taken before the first scan's reads still holds only 10.
    let read_10 = std::cell::Cell::new(false);
    let taken = std::cell::Cell::new(0);
    let list = || {
        taken.set(taken.get() + 1);
        Some(match (taken.get(), read_10.get()) {
            (1, _) | (_, false) => vec![10],
            _ => vec![11],
        })
    };
    let read = |pid: u32| {
        if pid == 10 {
            read_10.set(true);
            Err(io::Error::from_raw_os_error(Errno::NOENT.raw_os_error()))
        } else {
            Ok(format!(
                "{pid} (fake) S 1 55 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 42 0\n"
            ))
        }
    };
    let group_of = |_| Err(io::Error::from_raw_os_error(Errno::SRCH.raw_os_error()));
    let probe = Probe {
        read: &read,
        group_of: &group_of,
    };
    assert_eq!(group_live_settled(&list, &probe, 55), Some(true));
}

#[cfg(target_os = "linux")]
#[test]
fn an_empty_group_needs_two_agreeing_scans_and_a_live_one_needs_one() {
    assert_eq!(
        settled_scan(vec![vec![10], vec![10]], &[10]),
        (Some(false), 2)
    );
    assert_eq!(
        settled_scan(vec![vec![10], vec![]], &[10]),
        (Some(false), 2)
    );
    assert_eq!(settled_scan(vec![vec![11]], &[]), (Some(true), 1));
    // A list that can't be taken, first or second, is unknown.
    assert_eq!(settled_scan(vec![], &[]), (None, 1));
    assert_eq!(settled_scan(vec![vec![10]], &[10]), (None, 2));
}

#[cfg(target_os = "linux")]
#[test]
fn a_denied_entry_in_the_group_counts_as_live() {
    // One of ours that made itself undumpable, under `hidepid`.
    let fake = FakeProc::new(vec![(10, Err(Errno::PERM))], vec![(10, Ok(55))]);
    assert_eq!(group_live_in(&fake.pids, &fake.probe(), 55), Some(true));
    let fake = FakeProc::new(vec![(10, Err(Errno::PERM))], vec![(10, Err(Errno::IO))]);
    assert_eq!(group_live_in(&fake.pids, &fake.probe(), 55), None);
}

#[cfg(target_os = "linux")]
#[test]
fn vanished_proc_stat_is_gone_but_unreadable_or_malformed_stat_is_unknown() {
    for errno in [Errno::NOENT, Errno::SRCH] {
        assert!(matches!(
            parse_stat_read(Err(io::Error::from_raw_os_error(errno.raw_os_error()))),
            ProcRead::Gone
        ));
    }
    assert!(matches!(
        parse_stat_read(Err(io::Error::from_raw_os_error(
            Errno::ACCESS.raw_os_error()
        ))),
        ProcRead::Unknown
    ));
    assert!(matches!(
        parse_stat_read(Ok("incomplete stat".to_owned())),
        ProcRead::Unknown
    ));
}

#[cfg(target_os = "linux")]
#[test]
fn dead_proc_stat_without_a_group_is_gone_but_a_zombie_keeps_its_identity() {
    let dead = "55 (wineo) X 0 -1 -1 0 -1 4228108 869 488 0 0 0 0 0 0 20 0 0 0 13843914 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 17 7 0 0 0 0 0 0 0 0 0 0 0 0 9\n";
    assert!(matches!(
        parse_stat_read(Ok(dead.to_owned())),
        ProcRead::Gone
    ));
    assert!(matches!(
        parse_stat_read(Ok(dead.replacen(") X ", ") x ", 1))),
        ProcRead::Gone
    ));
    let zombie = dead.replacen(") X 0 -1", ") Z 0 55", 1);
    assert!(matches!(
        parse_stat_live(Ok(zombie.clone())),
        (
            ProcRead::Found(ProcStat {
                group: 55,
                start_time: 13843914,
            }),
            false
        )
    ));
    assert!(matches!(
        parse_stat_live(Ok(zombie.replacen(") Z ", ") S ", 1))),
        (ProcRead::Found(_), true)
    ));
    assert!(matches!(
        parse_stat_read(Ok("55 (wineo) X 0 -1".to_owned())),
        ProcRead::Unknown
    ));
}

/// Reads `stats` in turn through `reread_reaped`, the last one for good, and
/// tells what came of it and how many reads it took.
#[cfg(target_os = "linux")]
fn reread(stats: &[Result<&str, Errno>]) -> (ProcRead, usize) {
    let reads = AtomicUsize::new(0);
    let read = reread_reaped(|| {
        let turn = reads.fetch_add(1, Ordering::SeqCst);
        stats[turn.min(stats.len() - 1)]
            .map(str::to_owned)
            .map_err(|errno| io::Error::from_raw_os_error(errno.raw_os_error()))
    });
    (parse_stat_read(read), reads.into_inner())
}

#[cfg(target_os = "linux")]
#[test]
fn a_stat_that_caught_its_process_being_reaped_is_read_again() {
    let reaped = |state, group| {
        format!("55 (a) b) {state} 0 {group} -1 0 -1 0 0 0 0 0 0 0 0 0 20 0 0 0 42 0\n")
    };
    let found = "55 (a) b) S 1 55 55 0 -1 0 0 0 0 0 0 0 0 0 20 0 0 0 43 0\n";
    // A dead state is read again even with its group still there.
    for (state, group) in [
        ('Z', -1),
        ('R', -1),
        ('S', -1),
        ('X', -1),
        ('x', -1),
        ('X', 55),
        ('x', 55),
    ] {
        let reaped = reaped(state, group);
        for errno in [Errno::NOENT, Errno::SRCH] {
            assert!(matches!(
                reread(&[Ok(&reaped), Err(errno)]),
                (ProcRead::Gone, 2)
            ));
        }
        // The number is held again, by a thread that called exec or by a new
        // process: that one is what's there, never a gone one.
        assert!(matches!(
            reread(&[Ok(&reaped), Ok(found)]),
            (
                ProcRead::Found(ProcStat {
                    group: 55,
                    start_time: 43,
                }),
                2
            )
        ));
        assert!(matches!(
            reread(&[Ok(&reaped), Err(Errno::ACCESS)]),
            (ProcRead::Unknown, 2)
        ));
    }
    // The reads end for one that never settles. Without a dead state it
    // proves nothing.
    for state in ['Z', 'R'] {
        assert!(matches!(
            reread(&[Ok(&reaped(state, -1))]),
            (ProcRead::Unknown, 4)
        ));
    }
    // A lasting dead state is gone, with or without its group.
    for state in ['X', 'x'] {
        for group in [-1, 55] {
            assert!(matches!(
                reread(&[Ok(&reaped(state, group))]),
                (ProcRead::Gone, 4)
            ));
        }
    }
    // Any other stat is read once, even with -1 in another field, and so is
    // a zombie that still has its group.
    assert!(matches!(reread(&[Ok(found)]), (ProcRead::Found(_), 1)));
    assert!(matches!(
        reread(&[Ok(&reaped('Z', 55))]),
        (ProcRead::Found(_), 1)
    ));
}

/// A process outside the group, reaped as the scan reads it, once made the
/// whole scan unknown, and a kill that got that answer was never sent.
#[cfg(target_os = "linux")]
#[test]
fn a_bystander_reaped_as_a_scan_reads_it_does_not_hide_the_group() {
    let live = |pids: &[u32]| {
        let bystander_reads = AtomicUsize::new(0);
        let read = |pid| {
            reread_reaped(|| match pid {
                10 if bystander_reads.fetch_add(1, Ordering::SeqCst) == 0 => Ok(
                    "10 (bystander) Z 0 -1 -1 0 -1 0 0 0 0 0 0 0 0 0 20 0 0 0 42 0\n".to_owned(),
                ),
                11 => Ok("11 (member) S 1 55 55 0 -1 0 0 0 0 0 0 0 0 0 20 0 0 0 43 0\n".to_owned()),
                _ => Err(io::Error::from_raw_os_error(Errno::NOENT.raw_os_error())),
            })
        };
        let probe = Probe {
            read: &read,
            group_of: &|_| Err(io::Error::from_raw_os_error(Errno::SRCH.raw_os_error())),
        };
        group_live_in(pids, &probe, 55)
    };
    assert_eq!(live(&[10, 11]), Some(true));
    assert_eq!(live(&[10]), Some(false));
}

fn id(group: u32, boot: &str, leader_start: u64) -> Identity {
    Identity {
        group,
        boot_id: boot.to_owned(),
        leader_start,
    }
}

fn process_group(command: &mut Command) -> &mut Command {
    command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// Longer than `CLEANUP_BOUND`, so a stop that gives up in time fails on its
/// own assertions first.
const TEST_BOUND: Duration = Duration::from_secs(20);

/// Runs a test's `body` on another thread and fails if it outlasts `limit`,
/// killing `group` first so nothing it started outlives the test. Taking an
/// unreaped zombie for live once made these tests wait forever; a regression
/// like that now fails instead of hanging the suite.
fn bounded(limit: Duration, group: Option<u32>, body: impl FnOnce() + Send + 'static) {
    bounded_value(limit, group, body)
}

/// `bounded`, handing back what `body` returns.
fn bounded_value<T: Send + 'static>(
    limit: Duration,
    group: Option<u32>,
    body: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (sender, finished) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        let _ = sender.send(body());
    });
    match finished.recv_timeout(limit) {
        Ok(value) => value,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            if let Some(group) = group.and_then(|group| Pid::from_raw(group as i32)) {
                let _ = rustix::process::kill_process_group(group, Signal::KILL);
            }
            panic!("the test didn't finish within {limit:?}");
        }
        // Disconnected means the body panicked; join hands its panic on.
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => match worker.join() {
            Err(panic) => std::panic::resume_unwind(panic),
            Ok(()) => unreachable!("the body ended without an answer or a panic"),
        },
    }
}

/// The soft and hard "Max core file size" of a process, as /proc prints them.
#[cfg(target_os = "linux")]
fn core_limits(pid: u32) -> (String, String) {
    let limits = fs::read_to_string(format!("/proc/{pid}/limits")).unwrap();
    let line = limits
        .lines()
        .find(|line| line.starts_with("Max core file size"))
        .unwrap();
    let mut fields = line.split_whitespace().skip(4);
    (
        fields.next().unwrap().to_owned(),
        fields.next().unwrap().to_owned(),
    )
}

#[cfg(target_os = "linux")]
#[test]
fn quieting_core_dumps_sets_the_soft_limit_to_one_and_keeps_the_hard_limit() {
    let own = core_limits(std::process::id());
    if own.1 == "0" {
        return;
    }
    let mut child = process_group(&mut Command::new("sleep"))
        .arg("30")
        .spawn()
        .unwrap();
    quiet_core_dumps(&child);
    let limits = core_limits(child.id());
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(limits, ("1".to_owned(), own.1));
}

#[cfg(target_os = "linux")]
#[test]
fn a_child_left_alone_keeps_the_inherited_core_limit() {
    let mut child = process_group(&mut Command::new("sleep"))
        .arg("30")
        .spawn()
        .unwrap();
    let limits = core_limits(child.id());
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(limits, core_limits(std::process::id()));
}

#[test]
fn a_running_process_has_a_start_time_and_the_boot_an_id() {
    let own = start_time(std::process::id()).unwrap();
    assert!(own > 0);
    assert_eq!(start_time(std::process::id()), Some(own));
    assert!(!boot_id().unwrap().is_empty());
    assert_eq!(start_time(u32::MAX), None);
}

#[test]
fn a_live_group_is_signaled_without_touching_a_foreign_group() {
    let mut owned = ready_group("sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let foreign = KillOnDrop::group(
        process_group(&mut Command::new("sleep"))
            .arg("30")
            .spawn()
            .unwrap(),
    );
    let group = owned.id();
    let boot = boot_id().unwrap();
    let leader_start = start_time(group).unwrap();

    assert_eq!(
        id(group, &boot, leader_start).ownership(),
        GroupOwnership::Owned
    );
    assert_eq!(
        id(group, &boot, leader_start)
            .signal_if_owned(Signal::KILL)
            .unwrap(),
        GroupOwnership::Owned
    );
    // Checked before the leader is reaped, so if the kill missed the sleeper
    // the guard still reaches the group and ends it.
    let deadline = Instant::now() + Duration::from_secs(2);
    while group_has_live_members(group) != Some(false) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(group_has_live_members(group), Some(false));
    owned.wait().unwrap();
    assert_ne!(
        id(group, &boot, leader_start).ownership(),
        GroupOwnership::Owned
    );
    assert_eq!(
        Identity::of(foreign.id()).unwrap().ownership(),
        GroupOwnership::Owned
    );
}

/// A member whose details can't be read just before its signal is skipped,
/// and a kill that skipped one proves nothing, even though the leader still
/// reads as owning the group.
#[test]
fn a_member_that_cant_be_checked_is_never_signalled_and_proves_nothing() {
    let mut owned = ready_group("sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let identity = Identity::of(owned.id()).unwrap();
    assert_eq!(identity.ownership(), GroupOwnership::Owned);
    let unreadable = |_| ProcRead::Unknown;
    assert_eq!(
        identity
            .signal_if_owned_by(Signal::KILL, &unreadable)
            .unwrap(),
        GroupOwnership::Unknown
    );
    assert_eq!(
        identity
            .signal_if_live_by(Signal::KILL, &unreadable)
            .unwrap(),
        GroupOwnership::Unknown
    );
    assert_eq!(group_has_live_members(identity.group), Some(true));
    assert!(owned.try_wait().unwrap().is_none());
}

/// The leader goes last, after its members. When its own check can't be
/// read, it is left alone, and the member already killed proves nothing.
#[test]
fn a_leader_that_cant_be_checked_after_its_members_makes_the_kill_prove_nothing() {
    let mut owned = ready_group("sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let identity = Identity::of(owned.id()).unwrap();
    let group = identity.group;
    let leader_unreadable = |pid| {
        if pid == group {
            ProcRead::Unknown
        } else {
            read_stat(pid)
        }
    };
    assert_eq!(
        identity
            .signal_if_owned_by(Signal::KILL, &leader_unreadable)
            .unwrap(),
        GroupOwnership::Unknown
    );
    // The sleeper was killed, so the shell's `wait` returns and it exits by
    // itself; a killed leader would end by the signal.
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = owned.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "the member was never killed");
        thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "{status:?}");
}

/// A kill tells whether it signaled anything apart from what it proved: one
/// that stopped partway did, and one whose leader was already dead didn't.
#[test]
fn a_kill_tells_whether_it_signaled_anything() {
    let owned = ready_group("sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let identity = Identity::of(owned.id()).unwrap();
    let group = identity.group;
    let tell = |read: &dyn Fn(u32) -> ProcRead| {
        let mut signaled = false;
        let ownership = identity
            .signal_if_owned_telling(
                Signal::KILL,
                &read,
                &open_group_members,
                &steady_clock(),
                &mut signaled,
            )
            .unwrap();
        (ownership, signaled)
    };
    assert_eq!(
        tell(&|_| ProcRead::Unknown),
        (GroupOwnership::Unknown, false)
    );
    let leader_unreadable = |pid| {
        if pid == group {
            ProcRead::Unknown
        } else {
            read_stat(pid)
        }
    };
    assert_eq!(tell(&leader_unreadable), (GroupOwnership::Unknown, true));

    let whole = ready_group("echo ready; sleep 30; :");
    let identity = Identity::of(whole.id()).unwrap();
    let (ownership, signaled) = identity.signal_if_owned_noting(Signal::KILL);
    assert_eq!(
        (ownership.unwrap(), signaled),
        (GroupOwnership::Owned, true)
    );
}

/// A group's members as a kill lists them.
type Listed = Result<Vec<(u32, u64, Member)>, ()>;

/// The group's members as a kill reads them, with `shown` deciding for each
/// read, numbered from 0, which non-leaders it shows.
fn listing(shown: impl Fn(usize, u32) -> bool) -> (impl Fn(u32) -> Listed, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    let list = move |group| {
        let read = counted.fetch_add(1, Ordering::SeqCst);
        Ok(open_group_members(group)?
            .into_iter()
            .filter(|(pid, _, _)| *pid == group || shown(read, *pid))
            .collect())
    };
    (list, reads)
}

/// The group's members other than its leader, as a kill would read them.
fn sleepers(group: u32) -> Vec<u32> {
    open_group_members(group)
        .unwrap()
        .into_iter()
        .map(|(pid, _, _)| pid)
        .filter(|&pid| pid != group)
        .collect()
}

/// Whether `pid` stops running within a few seconds.
fn stops_running(pid: u32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while crate::test_script::process_running(pid) {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

/// A member born after a kill first read the group, as one a forking
/// member starts while the others are signalled, still gets the signal.
#[test]
fn a_kill_signals_a_member_born_after_its_first_read() {
    for live in [false, true] {
        let owned =
            ready_group("sleep 30 >/dev/null 2>&1 & sleep 30 >/dev/null 2>&1 & echo ready; wait");
        let identity = Identity::of(owned.id()).unwrap();
        let members = sleepers(identity.group);
        assert_eq!(members.len(), 2);
        let late = members[1];
        let (list, reads) = listing(move |read, pid| read > 0 || pid != late);
        let killed = if live {
            identity.signal_if_live_with(Signal::KILL, &read_stat, &list)
        } else {
            identity.signal_if_owned_clocked(Signal::KILL, &read_stat, &list, &steady_clock())
        };
        assert_eq!(killed.unwrap(), GroupOwnership::Owned, "live: {live}");
        assert!(reads.load(Ordering::SeqCst) > 1, "live: {live}");
        assert!(
            stops_running(late),
            "the member born after the first read was never killed (live: {live})"
        );
    }
}

/// A group that shows a new member at every read can't hold a kill
/// forever: it reads again `RESWEEPS` times on each side of the leader's
/// signal, or after the first read for a live group, and leaves the rest.
#[test]
fn a_kill_that_keeps_finding_new_members_stops_at_the_bound() {
    const SLEEPERS: usize = 2 * RESWEEPS + 4;
    let script = format!(
        "i=0; while [ \"$i\" -lt {SLEEPERS} ]; do sleep 30 >/dev/null 2>&1 & i=$((i + 1)); done; echo ready; wait"
    );
    for live in [false, true] {
        let owned = ready_group(&script);
        let identity = Identity::of(owned.id()).unwrap();
        let members = sleepers(identity.group);
        assert_eq!(members.len(), SLEEPERS);
        let order = members.clone();
        // Each read shows one more, as if one were born every time.
        let (list, reads) =
            listing(move |read, pid| order[..=read.min(SLEEPERS - 1)].contains(&pid));
        let killed = if live {
            identity.signal_if_live_with(Signal::KILL, &read_stat, &list)
        } else {
            identity.signal_if_owned_clocked(Signal::KILL, &read_stat, &list, &steady_clock())
        };
        let expected_reads = if live { 1 + RESWEEPS } else { 1 + 2 * RESWEEPS };
        assert_eq!(killed.unwrap(), GroupOwnership::Owned, "live: {live}");
        assert_eq!(reads.load(Ordering::SeqCst), expected_reads, "live: {live}");
        for &pid in &members[..expected_reads] {
            assert!(
                stops_running(pid),
                "{pid} was shown but not killed (live: {live})"
            );
        }
        for &pid in &members[expected_reads..] {
            assert!(
                crate::test_script::process_running(pid),
                "{pid} was never shown but is gone (live: {live})"
            );
        }
    }
}

/// Now, in start-time units, is never before a process started earlier nor
/// after one started later.
#[test]
fn start_time_now_reads_in_the_units_of_start_times() {
    let before = os::start_time_now().unwrap();
    let child = KillOnDrop::new(
        process_group(&mut Command::new("sleep"))
            .arg("30")
            .spawn()
            .unwrap(),
    );
    let started = start_time(child.id()).unwrap();
    let after = os::start_time_now().unwrap();
    assert!(
        before <= started && started <= after,
        "{before} {started} {after}"
    );
}

/// On Linux the cutoff is two ticks past the tick of the read after the
/// leader's signal, however late in that tick the read lands, and nothing
/// when the reads around the signal are more than two ticks apart or out
/// of order.
#[cfg(target_os = "linux")]
#[test]
fn a_linux_cutoff_is_two_ticks_past_the_read_after_the_signal() {
    let at = |nanos| ClockRead {
        elapsed: nanos,
        start: nanos,
    };
    let tick = 10_000_000;
    let before = at(5 * tick);
    assert_eq!(os::cutoff_for_tick(before, before, tick), Some(7));
    assert_eq!(os::cutoff_for_tick(before, at(6 * tick - 1), tick), Some(7));
    assert_eq!(os::cutoff_for_tick(before, at(6 * tick), tick), Some(8));
    // A read after the signal that came late, but within the gap, still
    // gives its own tick, not a later one.
    assert_eq!(os::cutoff_for_tick(before, at(7 * tick), tick), Some(9));
    assert_eq!(os::cutoff_for_tick(before, at(7 * tick + 1), tick), None);
    assert_eq!(os::cutoff_for_tick(before, at(5 * tick - 1), tick), None);
    assert_eq!(
        os::cutoff_for_tick(at(u64::MAX), at(u64::MAX), tick),
        Some(u64::MAX / tick + 2)
    );
    assert_eq!(os::cutoff_for_tick(before, before, 0), None);
}

/// On macOS the cutoff is five milliseconds past the wall clock's read
/// after the leader's signal, and a birth stamped at the end of them is
/// still below it. Nothing when more than five milliseconds passed between
/// the reads on the clock that counts them, even when the wall clock says
/// less, or when the wall clock stepped back.
#[cfg(target_os = "macos")]
#[test]
fn a_macos_cutoff_is_five_milliseconds_past_the_read_after_the_signal() {
    let at = |elapsed, start| ClockRead { elapsed, start };
    let before = at(1_000_000, 50_000_000);
    assert_eq!(os::cutoff_after(before, before), Some(50_005_001));
    assert_eq!(
        os::cutoff_after(before, at(1_005_000, 50_005_000)),
        Some(50_010_001)
    );
    assert_eq!(os::cutoff_after(before, at(1_005_001, 50_005_001)), None);
    assert_eq!(os::cutoff_after(before, at(1_005_001, 50_000_001)), None);
    assert_eq!(os::cutoff_after(before, at(1_000_001, 49_999_999)), None);
    assert_eq!(os::cutoff_after(before, at(999_999, 50_000_001)), None);
    assert_eq!(os::cutoff_after(before, at(1_000_001, u64::MAX)), None);
}

/// A pid space far larger than the smallest a sweep after the leader trusts.
const ROOMY_PID_MAX: Option<u64> = Some(4_194_304);

/// Looks around the leader's signal that read the clock the same every
/// time, so a kill's reads around its leader's signal are never too far
/// apart, however late the test runs.
fn steady_clock()
-> AroundLeader<impl Fn(Look) -> Option<ClockRead>, impl Fn() -> Option<u64>, impl Fn(bool)> {
    let now = os::start_clock_now(Look::Before);
    AroundLeader {
        clock: move |_| now,
        pid_max: || ROOMY_PID_MAX,
        sent: |_| {},
    }
}

/// How a test's kill sees the clock and the pid space around its leader's
/// signal: the clock reads `gap` apart, or can't be read at all, and pids
/// go up to `pid_max`.
struct Looks {
    gap: u64,
    clock: bool,
    pid_max: Option<u64>,
}

impl Looks {
    fn usual() -> Self {
        Self {
            gap: 1,
            clock: true,
            pid_max: ROOMY_PID_MAX,
        }
    }
}

/// What a test's kill did: its answer, how many times it listed the group,
/// and in what order it listed, read the clock, and sent the leader's
/// signal or found it not sent.
struct Swept {
    killed: GroupOwnership,
    reads: usize,
    events: Vec<&'static str>,
}

/// A kill's reads after the leader's signal, which come once it has shown
/// nothing new before it, find a member that was hidden until then, with
/// the clock and pid space as `looks` has them. `start` gives the start time
/// the member is listed and read with, from its real one and the cutoff the
/// clock's reads give.
fn after_the_leaders_signal(
    identity: &Identity,
    late: u32,
    looks: Looks,
    start: impl Fn(u64, u64) -> u64,
) -> Swept {
    let group = identity.group;
    let before = os::start_clock_now(Look::Before).unwrap();
    let after = ClockRead {
        elapsed: before.elapsed + looks.gap,
        start: before.start + looks.gap,
    };
    let cutoff = os::cutoff_after(before, after).unwrap_or(u64::MAX);
    let events = std::sync::Mutex::new(Vec::new());
    let around = AroundLeader {
        clock: |look| {
            events.lock().unwrap().push(match look {
                Look::Before => "clock",
                Look::After => "clock after",
            });
            match look {
                _ if !looks.clock => None,
                Look::Before => Some(before),
                Look::After => Some(after),
            }
        },
        pid_max: || looks.pid_max,
        sent: |sent| {
            events
                .lock()
                .unwrap()
                .push(if sent { "signal" } else { "unsent" });
        },
    };
    let reads = AtomicUsize::new(0);
    let list = |group| {
        events.lock().unwrap().push("list");
        let read = reads.fetch_add(1, Ordering::SeqCst);
        Ok(open_group_members(group)?
            .into_iter()
            .filter(|(pid, _, _)| read > 1 || *pid != late)
            .map(|(pid, real, member)| {
                let listed = if pid == late {
                    start(real, cutoff)
                } else {
                    real
                };
                (pid, listed, member)
            })
            .collect())
    };
    let read = |pid| match read_stat(pid) {
        ProcRead::Found(stat) if pid == late => ProcRead::Found(ProcStat {
            start_time: start(stat.start_time, cutoff),
            group,
        }),
        other => other,
    };
    let killed = identity
        .signal_if_owned_clocked(Signal::KILL, &read, &list, &around)
        .unwrap();
    Swept {
        killed,
        reads: reads.load(Ordering::SeqCst),
        events: events.into_inner().unwrap(),
    }
}

/// The first read and the sweep before the leader's signal, the clock just
/// before the signal, the signal, and the clock just after it, then `lists`
/// more reads.
fn in_order(lists: usize) -> Vec<&'static str> {
    let mut events = vec!["list", "list", "clock", "signal", "clock after"];
    events.extend(std::iter::repeat_n("list", lists));
    events
}

/// A group of a leader and two sleepers.
fn two_sleepers() -> KillOnDrop {
    ready_group("sleep 30 >/dev/null 2>&1 & sleep 30 >/dev/null 2>&1 & echo ready; wait")
}

/// A member born at the cutoff is left for the settlement wait, even in the
/// group: nothing tells it from a group that got the number back once the
/// original emptied.
#[test]
fn a_member_born_at_the_cutoff_is_left_alone() {
    let owned = two_sleepers();
    let identity = Identity::of(owned.id()).unwrap();
    let late = sleepers(identity.group)[1];
    let swept = after_the_leaders_signal(&identity, late, Looks::usual(), |_, cutoff| cutoff);
    assert_eq!(swept.killed, GroupOwnership::Owned);
    // One read after the signal, which finds nothing it may signal.
    assert_eq!(swept.events, in_order(1));
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(late));
    drop(owned);
}

/// A member born just before the cutoff, as one forked as the leader's
/// SIGKILL landed, is signalled.
#[test]
fn a_member_born_just_before_the_cutoff_is_signalled() {
    let owned = two_sleepers();
    let identity = Identity::of(owned.id()).unwrap();
    let late = sleepers(identity.group)[1];
    let swept = after_the_leaders_signal(&identity, late, Looks::usual(), |_, cutoff| cutoff - 1);
    assert_eq!(swept.killed, GroupOwnership::Owned);
    assert_eq!(swept.events, in_order(2));
    assert!(stops_running(late), "the straggler was never killed");
    drop(owned);
}

/// A member born before the leader's signal but found only after it, as one
/// the leader forked just before, is still signalled.
#[test]
fn a_member_found_only_after_the_leaders_signal_is_signalled() {
    let owned = two_sleepers();
    let identity = Identity::of(owned.id()).unwrap();
    let late = sleepers(identity.group)[1];
    let swept = after_the_leaders_signal(&identity, late, Looks::usual(), |real, _| real);
    assert_eq!(swept.killed, GroupOwnership::Owned);
    assert_eq!(swept.reads, 4);
    assert_eq!(swept.events, in_order(2));
    assert!(stops_running(late), "the straggler was never killed");
    drop(owned);
}

/// A kill held up at its leader's signal, past what the cutoff allows,
/// still signals the leader but sweeps nothing after it, even a member born
/// long before: the settlement wait takes those.
#[test]
fn a_kill_stalled_at_the_leaders_signal_sweeps_nothing_after_it() {
    let owned = two_sleepers();
    let identity = Identity::of(owned.id()).unwrap();
    let late = sleepers(identity.group)[1];
    // A thousand seconds on Linux, more on macOS.
    let looks = Looks {
        gap: 1_000_000_000_000,
        ..Looks::usual()
    };
    let swept = after_the_leaders_signal(&identity, late, looks, |real, _| real);
    assert_eq!(swept.killed, GroupOwnership::Owned);
    assert_eq!(swept.events, in_order(0));
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(late));
    drop(owned);
}

/// A kill that can't read the clock before its leader's signal signals the
/// leader and sweeps nothing after it.
#[test]
fn a_kill_that_cant_read_the_clock_sweeps_nothing_after_the_leader() {
    let owned = two_sleepers();
    let identity = Identity::of(owned.id()).unwrap();
    let late = sleepers(identity.group)[1];
    let looks = Looks {
        clock: false,
        ..Looks::usual()
    };
    let swept = after_the_leaders_signal(&identity, late, looks, |real, _| real);
    assert_eq!(swept.killed, GroupOwnership::Owned);
    assert_eq!(swept.events, ["list", "list", "clock", "signal"]);
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(late));
    drop(owned);
}

/// A pid space below the smallest a sweep after the leader trusts, or one
/// that can't be read, leaves the straggler; one at it sweeps.
#[test]
fn a_small_pid_space_sweeps_nothing_after_the_leader() {
    for (pid_max, swept_late) in [(Some(32_767), false), (None, false), (Some(32_768), true)] {
        let owned = two_sleepers();
        let identity = Identity::of(owned.id()).unwrap();
        let late = sleepers(identity.group)[1];
        let looks = Looks {
            pid_max,
            ..Looks::usual()
        };
        let swept = after_the_leaders_signal(&identity, late, looks, |real, _| real);
        assert_eq!(swept.killed, GroupOwnership::Owned, "{pid_max:?}");
        if swept_late {
            assert_eq!(swept.events, in_order(2));
            assert!(stops_running(late), "the straggler was never killed");
        } else {
            assert_eq!(swept.events, in_order(0), "{pid_max:?}");
            thread::sleep(Duration::from_millis(100));
            assert!(crate::test_script::process_running(late), "{pid_max:?}");
        }
        drop(owned);
    }
}

/// A leader that dies between the kill's check of it and its signal gets
/// no signal from this kill, and then nothing after it is swept: the group
/// could have emptied and its number been handed out again in between.
#[test]
fn a_leader_that_dies_before_its_signal_has_nothing_swept_after_it() {
    let owned = two_sleepers();
    let identity = Identity::of(owned.id()).unwrap();
    let group = identity.group;
    let late = sleepers(group)[1];
    let events = std::sync::Mutex::new(Vec::new());
    let around = AroundLeader {
        clock: |look| {
            events.lock().unwrap().push("clock");
            os::start_clock_now(look)
        },
        pid_max: || ROOMY_PID_MAX,
        sent: |sent| {
            events
                .lock()
                .unwrap()
                .push(if sent { "signal" } else { "unsent" });
        },
    };
    let reads = AtomicUsize::new(0);
    let list = |group| {
        events.lock().unwrap().push("list");
        let read = reads.fetch_add(1, Ordering::SeqCst);
        Ok(open_group_members(group)?
            .into_iter()
            .filter(|(pid, _, _)| read > 1 || *pid != late)
            .collect())
    };
    // The second look at the leader's number is the check just before its
    // signal; the leader dies right after it.
    let leader_reads = AtomicUsize::new(0);
    let read = |pid| {
        let stat = read_stat(pid);
        if pid == group && leader_reads.fetch_add(1, Ordering::SeqCst) == 1 {
            rustix::process::kill_process(
                rustix::process::Pid::from_raw(group as i32).unwrap(),
                Signal::KILL,
            )
            .unwrap();
            assert!(stops_running(group), "the leader never died");
        }
        stat
    };
    identity
        .signal_if_owned_clocked(Signal::KILL, &read, &list, &around)
        .unwrap();
    assert_eq!(leader_reads.load(Ordering::SeqCst), 2);
    assert_eq!(events.into_inner().unwrap(), ["list", "list"]);
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(late));
    drop(owned);
}

/// After the leader's signal, a read whose leader's number another process
/// holds, here a zombie the list leaves out, signals none of it, even a
/// member listed first.
#[test]
fn a_read_after_the_leaders_signal_with_another_holder_signals_none_of_it() {
    after_the_leaders_signal_the_number_reads(|group, leader_start| ProcStat {
        start_time: leader_start + 1,
        group,
    });
}

/// After the leader's signal, a read that finds the leader's number with
/// its start time but in another group signals none of it either.
#[test]
fn a_read_after_the_leaders_signal_with_the_leader_in_another_group_signals_none_of_it() {
    after_the_leaders_signal_the_number_reads(|group, leader_start| ProcStat {
        start_time: leader_start,
        group: group + 1,
    });
}

/// A kill whose reads after the leader's signal find the leader's number
/// as `holder` gives, from the group and the leader's start time, while
/// listing only a straggler, leaves that straggler alone.
fn after_the_leaders_signal_the_number_reads(holder: impl Fn(u32, u64) -> ProcStat) {
    let owned =
        ready_group("sleep 30 >/dev/null 2>&1 & sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let identity = Identity::of(owned.id()).unwrap();
    let group = identity.group;
    let leader_start = identity.leader_start;
    let late = sleepers(group)[1];
    let reads = AtomicUsize::new(0);
    let list = |group| {
        let read = reads.fetch_add(1, Ordering::SeqCst);
        let members = open_group_members(group)?;
        if read < 2 {
            return Ok(members
                .into_iter()
                .filter(|(pid, _, _)| *pid != late)
                .collect());
        }
        // Only the straggler: the holder is a zombie, which lists skip.
        Ok(members
            .into_iter()
            .filter(|(pid, _, _)| *pid == late)
            .collect())
    };
    let read = |pid| {
        if pid == group && reads.load(Ordering::SeqCst) > 2 {
            return ProcRead::Found(holder(group, leader_start));
        }
        read_stat(pid)
    };
    assert_eq!(
        identity
            .signal_if_owned_clocked(Signal::KILL, &read, &list, &steady_clock())
            .unwrap(),
        GroupOwnership::Owned
    );
    assert_eq!(reads.load(Ordering::SeqCst), 3);
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(late));
    drop(owned);
}

/// A read that puts another process on the leader's number shows the group
/// is gone, and none of that read is signalled, even a member listed before
/// that number.
#[test]
fn a_read_with_another_process_on_the_leaders_number_signals_none_of_it() {
    let owned =
        ready_group("sleep 30 >/dev/null 2>&1 & sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let identity = Identity::of(owned.id()).unwrap();
    let group = identity.group;
    let leader_start = identity.leader_start;
    let late = sleepers(group)[1];
    let reads = AtomicUsize::new(0);
    let list = |group| {
        let members = open_group_members(group)?;
        // Only the read before the leader's signal shows the new member.
        if reads.fetch_add(1, Ordering::SeqCst) != 1 {
            return Ok(members
                .into_iter()
                .filter(|(pid, _, _)| *pid != late)
                .collect());
        }
        // The new member first, then the leader's number with another start.
        let (mut listed, rest): (Vec<_>, Vec<_>) =
            members.into_iter().partition(|(pid, _, _)| *pid == late);
        for (pid, start, member) in rest {
            let start = if pid == group {
                leader_start + 1
            } else {
                start
            };
            listed.push((pid, start, member));
        }
        Ok(listed)
    };
    identity
        .signal_if_owned_clocked(Signal::KILL, &read_stat, &list, &steady_clock())
        .unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 3);
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(late));
    drop(owned);
}

/// A sweep that can't list the group, or can't check a member, only ends
/// the sweeping: the first read's signals and the leader's still stand.
#[test]
fn a_sweep_that_cant_read_leaves_the_kill_as_it_was() {
    for unreadable_member in [false, true] {
        let mut owned =
            ready_group("sleep 30 >/dev/null 2>&1 & sleep 30 >/dev/null 2>&1 & echo ready; wait");
        let identity = Identity::of(owned.id()).unwrap();
        let late = sleepers(identity.group)[1];
        // Never signalled, and out of the guard's reach once the leader is
        // reaped below.
        let _late = KillPidOnDrop(Pid::from_raw(late as i32).unwrap());
        let reads = AtomicUsize::new(0);
        let list = |group| {
            let members = open_group_members(group)?;
            match reads.fetch_add(1, Ordering::SeqCst) {
                0 => Ok(members
                    .into_iter()
                    .filter(|(pid, _, _)| *pid != late)
                    .collect()),
                _ if unreadable_member => Ok(members),
                _ => Err(()),
            }
        };
        let read = |pid| {
            if pid == late {
                ProcRead::Unknown
            } else {
                read_stat(pid)
            }
        };
        assert_eq!(
            identity
                .signal_if_owned_clocked(Signal::KILL, &read, &list, &steady_clock())
                .unwrap(),
            GroupOwnership::Owned,
            "unreadable member: {unreadable_member}"
        );
        // The failed read before the leader's signal, and one after it.
        assert_eq!(reads.load(Ordering::SeqCst), 3);
        // The leader was still signalled.
        let deadline = Instant::now() + Duration::from_secs(5);
        let status = loop {
            if let Some(status) = owned.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "the leader was never killed");
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&status),
            Some(9)
        );
    }
}

/// Only a SIGKILL sweeps. A program asked to close with anything else may
/// fork a helper from its handler to shut down, and that helper is left to
/// finish, even when a later read could find it.
#[test]
fn a_term_leaves_a_helper_its_handler_forks_alone() {
    let folder = crate::test_script::tempdir();
    let helper_file = folder.path().join("helper");
    let member = folder.path().join("member");
    crate::test_script::write_script(
        &member,
        format!(
            "#!/bin/sh\ntrap 'sleep 30 >/dev/null 2>&1 & echo $! >\"{}\"; wait; exit 0' TERM\nsleep 30 >/dev/null 2>&1 &\nwait\n",
            helper_file.display()
        ),
    );
    let owned = ready_group(&format!(
        "\"{}\" >/dev/null 2>&1 & echo ready; wait",
        member.display()
    ));
    let identity = Identity::of(owned.id()).unwrap();
    // The member and its sleeper, once both run.
    let deadline = Instant::now() + Duration::from_secs(5);
    while sleepers(identity.group).len() < 2 {
        assert!(Instant::now() < deadline, "the member never started");
        thread::sleep(Duration::from_millis(10));
    }
    let helper = || {
        std::fs::read_to_string(&helper_file)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
    };
    // A later read waits for the helper, so it would find it.
    let reads = AtomicUsize::new(0);
    let list = |group| {
        if reads.fetch_add(1, Ordering::SeqCst) > 0 {
            let deadline = Instant::now() + Duration::from_secs(5);
            while helper().is_none() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
        }
        open_group_members(group)
    };
    assert_eq!(
        identity
            .signal_if_owned_clocked(Signal::TERM, &read_stat, &list, &steady_clock())
            .unwrap(),
        GroupOwnership::Owned
    );
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    let deadline = Instant::now() + Duration::from_secs(5);
    let helper = loop {
        if let Some(pid) = helper() {
            break pid;
        }
        assert!(
            Instant::now() < deadline,
            "the handler never forked its helper"
        );
        thread::sleep(Duration::from_millis(10));
    };
    thread::sleep(Duration::from_millis(100));
    assert!(crate::test_script::process_running(helper));
    // The leader is unreaped, so its guard still ends the helper.
    drop(owned);
}

/// A member a sweep skips because it isn't in the group yet is looked at
/// again by the next one, and signalled once it is.
#[test]
fn a_sweep_looks_again_at_a_member_it_skipped() {
    let owned =
        ready_group("sleep 30 >/dev/null 2>&1 & sleep 30 >/dev/null 2>&1 & echo ready; wait");
    let identity = Identity::of(owned.id()).unwrap();
    let group = identity.group;
    let late = sleepers(group)[1];
    let (list, reads) = listing(move |read, pid| read > 0 || pid != late);
    let checks = AtomicUsize::new(0);
    // Its first check finds it in another group, as if still joining.
    let read = |pid| {
        let stat = read_stat(pid);
        match stat {
            ProcRead::Found(stat) if pid == late && checks.fetch_add(1, Ordering::SeqCst) == 0 => {
                ProcRead::Found(ProcStat {
                    start_time: stat.start_time,
                    group: group + 1,
                })
            }
            other => other,
        }
    };
    assert_eq!(
        identity
            .signal_if_owned_clocked(Signal::KILL, &read, &list, &steady_clock())
            .unwrap(),
        GroupOwnership::Owned
    );
    assert!(reads.load(Ordering::SeqCst) > 2);
    assert!(stops_running(late), "the skipped member was never killed");
    drop(owned);
}

#[test]
fn a_leaderless_group_is_unknown_and_keeps_its_children_alive() {
    let mut leader = process_group(&mut Command::new("sh"))
        .args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!; exit 0"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = leader.stdout.take().unwrap();
    let mut leader = KillOnDrop::group(leader);
    let group = leader.id();
    let boot = boot_id().unwrap();
    let leader_start = start_time(group).unwrap();
    let mut output = String::new();
    use std::io::Read;
    { stdout }.read_to_string(&mut output).unwrap();
    leader.wait().unwrap();
    let child_pid = output.trim().parse::<u32>().unwrap();
    // The leader is reaped, so its guard no longer reaches the child.
    let _child = KillPidOnDrop(Pid::from_raw(child_pid as i32).unwrap());
    let deadline = Instant::now() + Duration::from_secs(2);
    while start_time(group).is_some() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        id(group, &boot, leader_start).ownership(),
        GroupOwnership::Unknown
    );
    assert_eq!(
        id(group, &boot, leader_start)
            .signal_if_owned(Signal::KILL)
            .unwrap(),
        GroupOwnership::Unknown
    );
    assert!(start_time(child_pid).is_some());
}

/// Kills an orphaned test child even when an assertion panics first. It
/// sleeps for longer than the test runs, so the number is still its own.
struct KillPidOnDrop(Pid);

impl Drop for KillPidOnDrop {
    fn drop(&mut self) {
        let _ = rustix::process::kill_process(self.0, Signal::KILL);
    }
}

#[test]
fn a_leaderless_group_settles_once_only_zombies_are_left() {
    let mut leader = KillOnDrop::group(
        process_group(&mut Command::new("sleep"))
            .arg("30")
            .spawn()
            .unwrap(),
    );
    let group = leader.id();
    let mut member = KillOnDrop::new(
        Command::new("sleep")
            .arg("30")
            .process_group(group as i32)
            .spawn()
            .unwrap(),
    );
    bounded(TEST_BOUND, Some(group), move || {
        assert_eq!(leaderless_group_settled(group), None);

        leader.kill().unwrap();
        leader.wait().unwrap();
        assert_eq!(leaderless_group_settled(group), Some(false));

        // Killed but not yet reaped, the member is a zombie still in the group.
        let member_pid = Pid::from_raw(member.id() as i32).unwrap();
        rustix::process::kill_process(member_pid, Signal::KILL).unwrap();
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        let deadline = Instant::now() + Duration::from_secs(2);
        while waitid(WaitId::Pid(member_pid), options).unwrap().is_none()
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(group_exists(group), Some(true));
        assert_eq!(leaderless_group_settled(group), Some(true));

        member.wait().unwrap();
        assert_eq!(leaderless_group_settled(group), Some(true));
    });
}

/// Kills a test process's group even when an assertion panics first.
#[cfg(target_os = "linux")]
struct KillGroupOnDrop(std::process::Child);

#[cfg(target_os = "linux")]
impl Drop for KillGroupOnDrop {
    fn drop(&mut self) {
        if let Some(group) = Pid::from_raw(self.0.id() as i32) {
            let _ = rustix::process::kill_process_group(group, Signal::KILL);
        }
        let _ = self.0.wait();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_bystander_whose_name_is_not_utf8_does_not_stop_a_group_scan() {
    let dir = tempfile::tempdir().unwrap();
    // The kernel keeps 15 bytes of a name, which splits the final `é` here.
    let script = dir.path().join("aaaaaaaaaaaaaa\u{e9}");
    crate::test_script::write_script(&script, "#!/bin/sh\nsleep 30\nexit 0\n");
    let bystander = KillGroupOnDrop(process_group(&mut Command::new(&script)).spawn().unwrap());
    let comm = format!("/proc/{}/comm", bystander.0.id());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !fs::read(&comm).unwrap().contains(&0xc3) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(std::str::from_utf8(&fs::read(&comm).unwrap()).is_err());
    assert!(matches!(
        read_stat(bystander.0.id()),
        ProcRead::Found(stat) if stat.group == bystander.0.id()
    ));

    let leader = KillGroupOnDrop(
        process_group(&mut Command::new("sleep"))
            .arg("30")
            .spawn()
            .unwrap(),
    );
    let group = leader.0.id();
    assert_eq!(group_has_live_members(group), Some(true));
    drop(leader);
    assert_eq!(group_has_live_members(group), Some(false));
}

#[test]
fn a_live_owner_keeps_its_zombie_leader_as_a_witness_until_children_stop() {
    let mut child = KillOnDrop::group(
        process_group(&mut Command::new("sh"))
            .args(["-c", "sleep 2 >/dev/null 2>&1 & exit 0"])
            .spawn()
            .unwrap(),
    );
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let boot = boot_id().unwrap();
        let leader_start = start_time(group).unwrap();
        let pid = Pid::from_raw(group as i32).unwrap();
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut exited = false;
        while Instant::now() < deadline {
            if waitid(WaitId::Pid(pid), options).unwrap().is_some() {
                exited = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let ownership_with_zombie_leader = id(group, &boot, leader_start).ownership();
        let has_live_child = group_has_live_members(group);
        let signaled = id(group, &boot, leader_start).signal_if_live(Signal::KILL);
        let _ = rustix::process::kill_process_group(pid, Signal::KILL);
        let deadline = Instant::now() + Duration::from_secs(2);
        while group_has_live_members(group) != Some(false) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let settled_members = group_has_live_members(group);
        child.wait().unwrap();
        assert!(exited, "leader should exit while remaining unreaped");
        assert_eq!(ownership_with_zombie_leader, GroupOwnership::Owned);
        assert_eq!(has_live_child, Some(true));
        assert_eq!(signaled.unwrap(), GroupOwnership::Owned);
        assert_eq!(settled_members, Some(false));
    });
}

/// Starts `script` leading its own group and waits for it to print a line.
/// The group is guarded first, so a failed read or check can't leave it.
fn ready_group(script: &str) -> KillOnDrop {
    let mut child = process_group(&mut Command::new("sh"))
        .args(["-c", script])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let child = KillOnDrop::group(child);
    let mut ready = String::new();
    use std::io::BufRead;
    std::io::BufReader::new(stdout)
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready, "ready\n");
    child
}

/// Runs `stop_group` on `child`, with `stop` applied to the token from
/// another thread, and returns its answer, the steps taken, and how long
/// it took.
fn stopped(
    child: KillOnDrop,
    grace: Duration,
    stop: impl FnOnce(&Token) + Send + 'static,
) -> (Ended, Vec<Step>, Duration) {
    let group = child.id();
    bounded_value(TEST_BOUND, Some(group), move || {
        stopped_now(child, grace, stop)
    })
}

fn stopped_now(
    mut child: KillOnDrop,
    grace: Duration,
    stop: impl FnOnce(&Token) + Send + 'static,
) -> (Ended, Vec<Step>, Duration) {
    let token = Token::new();
    let stopper = token.clone();
    let started = Instant::now();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        stop(&stopper);
    });
    let mut steps = Vec::new();
    let mut escalation = Escalation::new(grace, None);
    let answer = stop_group(
        child.child(),
        Signal::TERM,
        &mut escalation,
        &token,
        None,
        |step| {
            steps.extend(step);
            Ok::<_, ()>(())
        },
    );
    let elapsed = started.elapsed();
    let live = group_has_live_members(child.id());
    let _ = signal_led_group(child.child(), Signal::KILL);
    child.wait().unwrap();
    assert_eq!(live, Some(false), "the group outlived the stop");
    (answer.unwrap().unwrap(), steps, elapsed)
}

#[test]
fn a_group_that_closes_when_asked_is_never_killed() {
    let child = ready_group("sleep 30 & echo ready; wait");
    let (stopped, steps, elapsed) = stopped(child, Duration::from_secs(30), Token::cancel);
    assert_eq!(stopped, Ended::Stopped);
    assert_eq!(steps, [Step::Ask]);
    assert!(elapsed < Duration::from_secs(5));
}

#[test]
fn a_group_that_ignores_the_ask_is_killed_after_the_grace_period() {
    let grace = Duration::from_millis(300);
    let child = ready_group("trap '' TERM; sleep 30 & echo ready; wait");
    let (stopped, steps, elapsed) = stopped(child, grace, Token::cancel);
    assert_eq!(stopped, Ended::Stopped);
    assert_eq!(steps, [Step::Ask, Step::Kill]);
    assert!(elapsed >= grace);
    assert!(elapsed < Duration::from_secs(5));
}

#[test]
fn a_zero_grace_period_kills_along_with_the_ask() {
    // The leader would exit cleanly after the ask if given any time.
    let child = ready_group("sleep 30 & trap '' TERM; echo ready; wait; exit 0");
    let (stopped, steps, _) = stopped(child, Duration::ZERO, Token::cancel);
    assert_eq!(stopped, Ended::Stopped);
    assert_eq!(steps, [Step::Ask, Step::Kill]);
}

#[test]
fn forcing_a_stop_kills_without_asking_or_waiting() {
    let child = ready_group("trap '' TERM; sleep 30 & echo ready; wait");
    let (stopped, steps, elapsed) = stopped(child, Duration::from_secs(30), Token::force);
    assert_eq!(stopped, Ended::Stopped);
    assert_eq!(steps, [Step::Kill]);
    assert!(elapsed < Duration::from_secs(5));
}

#[test]
fn a_stop_waits_for_the_whole_group_after_the_leader_exits() {
    // The leader exits at once, but its child ignores the ask.
    let grace = Duration::from_millis(300);
    let child =
        ready_group("trap 'exit 0' TERM; sh -c 'trap \"\" TERM; echo ready; sleep 30' & wait");
    let (stopped, steps, elapsed) = stopped(child, grace, Token::cancel);
    assert_eq!(stopped, Ended::Stopped);
    assert_eq!(steps, [Step::Ask, Step::Kill]);
    assert!(elapsed >= grace);
}

#[test]
fn a_leader_exiting_on_its_own_leaves_its_group_alone() {
    let mut child = ready_group("sleep 30 & echo ready; exit 0");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        let mut escalation = Escalation::new(Duration::ZERO, None);
        let stopped = stop_group(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |step| {
                assert_eq!(step, None);
                Ok::<_, ()>(())
            },
        );
        let live = group_has_live_members(child.id());
        let _ = signal_led_group(child.child(), Signal::KILL);
        child.wait().unwrap();
        assert_eq!(stopped.unwrap().unwrap(), Ended::Exited);
        assert_eq!(live, Some(true));
    });
}

// macOS has no wake source and polls, by design.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_with_nothing_happening_sleeps_until_the_leader_exits() {
    let mut child = process_group(&mut Command::new("sleep"))
        .arg("1")
        .spawn()
        .unwrap();
    let token = Token::new();
    let mut escalation = Escalation::new(Duration::ZERO, None);
    let mut rounds = 0;
    let stopped = stop_group(&child, Signal::TERM, &mut escalation, &token, None, |_| {
        rounds += 1;
        Ok::<_, ()>(())
    });
    child.wait().unwrap();
    assert_eq!(stopped.unwrap().unwrap(), Ended::Exited);
    // Once on the way in and once when the exit wakes it.
    assert!(rounds <= 3, "woke {rounds} times");
}

#[test]
fn a_stop_without_pidfd_or_eventfd_still_stops_and_settles_the_group() {
    let mut child = ready_group("trap '' TERM; sleep 30 & echo ready; wait");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        let stopper = token.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            stopper.cancel();
        });
        let grace = Duration::from_millis(200);
        let mut escalation = Escalation::new(grace, None);
        let mut steps = Vec::new();
        let answer = stop_group_with(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |step| {
                steps.extend(step);
                Ok::<_, ()>(())
            },
            group_has_live_members,
            Err(io::Error::from_raw_os_error(Errno::NOSYS.raw_os_error())),
        );
        let live = group_has_live_members(child.id());
        let _ = signal_led_group(child.child(), Signal::KILL);
        child.wait().unwrap();
        assert_eq!(answer.unwrap().unwrap(), Ended::Stopped);
        assert_eq!(steps, [Step::Ask, Step::Kill]);
        assert_eq!(live, Some(false));
    });
}

#[test]
fn a_killed_group_that_cant_be_inspected_is_never_called_stopped() {
    let mut child = ready_group("trap '' TERM; sleep 30 & echo ready; wait");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        token.force();
        let mut escalation = Escalation::new(Duration::from_secs(30), None);
        let answer = stop_group_probed(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |_| Ok::<_, ()>(()),
            |_| None,
        );
        let _ = signal_led_group(child.child(), Signal::KILL);
        child.wait().unwrap();
        assert_eq!(answer.unwrap().unwrap(), Ended::Unconfirmed);
    });
}

#[test]
fn a_failing_output_read_after_the_leader_exits_still_kills_its_group() {
    // The leader hands off to a descendant and exits, and then reading
    // its output fails, with no stop requested.
    let mut child = ready_group("sleep 30 & echo ready; exit 0");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !leader_exited(child.child()).unwrap() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let token = Token::new();
        let mut escalation = Escalation::new(Duration::from_secs(30), None);
        let answer = stop_group(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |step| step.map_or(Err("output read failed"), |_| Ok(())),
        );
        // Checked before reaping, while the group number is still pinned.
        let live = group_has_live_members(child.id());
        let _ = signal_led_group(child.child(), Signal::KILL);
        child.wait().unwrap();
        assert_eq!(answer.unwrap(), Err(("output read failed", Ended::Stopped)));
        assert_eq!(live, Some(false));
    });
}

/// Runs `cleanup` on another thread and fails rather than hangs if it
/// outlasts `limit`.
fn finishes_within<T: Send + 'static>(
    limit: Duration,
    cleanup: impl FnOnce() -> T + Send + 'static,
) -> (T, Duration) {
    let (sender, finished) = std::sync::mpsc::channel();
    let started = Instant::now();
    thread::spawn(move || {
        let _ = sender.send(cleanup());
    });
    let value = finished
        .recv_timeout(limit)
        .expect("cleanup did not finish within its bound");
    (value, started.elapsed())
}

#[test]
fn cleanup_of_a_group_that_never_settles_gives_up_unconfirmed() {
    // Stands in for a member stuck in uninterruptible sleep after SIGKILL.
    let child = ready_group("echo ready; sleep 30");
    let bound = Duration::from_millis(300);
    let child = std::sync::Arc::new(std::sync::Mutex::new(child));
    let leader = child.clone();
    let (answer, elapsed) = finishes_within(bound + Duration::from_secs(3), move || {
        let leader = leader.lock().unwrap();
        abandon(leader.child(), &|_| Some(true), "read failed", bound).map_err(|err| err.kind())
    });
    child.lock().unwrap().wait().unwrap();
    assert_eq!(answer, Ok(Err(("read failed", Ended::Unconfirmed))));
    assert!(elapsed >= bound);
}

#[test]
fn reaping_a_leader_that_never_becomes_waitable_gives_up() {
    let bound = Duration::from_millis(300);
    let (reaped, elapsed) = finishes_within(bound + Duration::from_secs(3), move || {
        let mut leader = process_group(&mut Command::new("sleep"))
            .arg("30")
            .spawn()
            .unwrap();
        // A reap that never succeeds, as for a leader in uninterruptible sleep.
        let reaped = reap_within(&mut leader, bound, |_| Ok(false));
        let _ = leader.kill();
        let _ = leader.wait();
        reaped
    });
    assert!(!reaped);
    assert!(elapsed >= bound);
}

#[test]
fn a_failing_step_callback_never_keeps_the_group_from_its_signal() {
    let mut child = ready_group("trap '' TERM; echo ready; sleep 30");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        token.force();
        let mut escalation = Escalation::new(Duration::from_secs(30), None);
        let started = Instant::now();
        let answer = stop_group(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |step| step.map_or(Ok(()), |_| Err("cleanup failed")),
        );
        if !matches!(answer, Ok(Err((_, Ended::Stopped)))) {
            // Whether the group read failed at once or never settled.
            eprintln!(
                "stop answered {answer:?} after {:?}; the group now reads {:?}",
                started.elapsed(),
                group_has_live_members(group)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while child.try_wait().unwrap().is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let status = child.try_wait().unwrap();
        if status.is_none() {
            // The whole group, while the unreaped leader still pins its number.
            let _ = signal_led_group(child.child(), Signal::KILL);
            let _ = child.wait();
        }
        assert_eq!(answer.unwrap(), Err(("cleanup failed", Ended::Stopped)));
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.and_then(|status| status.signal()), Some(9));
    });
}

/// What one refused group signal's settle did on a clock that moves only
/// when it sleeps: its answer, when it looked at the table, and how long it
/// slept each time, both counted from its start. Each sleep moves the clock
/// on by its length plus `oversleep`. The table reads as zombies from look
/// `zombies_from` on. Nothing here sends a real signal.
fn settled(
    settle: Duration,
    oversleep: Duration,
    zombies_from: Option<usize>,
) -> (io::Result<()>, Vec<Duration>, Vec<Duration>) {
    let start = Instant::now();
    let clock = std::cell::Cell::new(start);
    let looks = std::cell::RefCell::new(Vec::new());
    let sleeps = std::cell::RefCell::new(Vec::new());
    let answer = signal_led_group_with(
        4242,
        Signal::KILL,
        |_, _| Err(Errno::PERM),
        |_| {
            let mut looks = looks.borrow_mut();
            looks.push(clock.get() - start);
            zombies_from.is_some_and(|from| looks.len() > from)
        },
        settle,
        || clock.get(),
        |slept| {
            sleeps.borrow_mut().push(slept);
            clock.set(clock.get() + slept + oversleep);
        },
    );
    (answer, looks.into_inner(), sleeps.into_inner())
}

/// A group signal refused with `EPERM` while a member still reads as live,
/// as one macOS was still marking a zombie, counts as a group of zombies
/// once that member reads as one.
#[test]
fn a_refused_group_signal_waits_for_its_members_to_read_as_zombies() {
    let ms = Duration::from_millis;
    let (answer, looks, _) = settled(ms(12), Duration::ZERO, Some(2));
    assert!(answer.is_ok());
    assert_eq!(looks, [ms(0), ms(5), ms(10)]);
}

/// A refusal whose members stay live is a real one, and the settle never
/// looks at the table after its deadline: its last sleep is cut to what's
/// left, a sleep that overran it ends the settle, and with no time to
/// settle one look decides.
#[test]
fn a_refused_group_signal_never_looks_past_its_settle() {
    let ms = Duration::from_millis;
    let (answer, looks, sleeps) = settled(ms(12), Duration::ZERO, None);
    assert_eq!(
        answer.unwrap_err().raw_os_error(),
        Some(Errno::PERM.raw_os_error())
    );
    assert_eq!(looks, [ms(0), ms(5), ms(10), ms(12)]);
    assert_eq!(sleeps, [ms(5), ms(5), ms(2)]);

    // Sleeps that each run 3 ms long: the one that ends past the deadline
    // gets no look after it, even one that would have found zombies.
    let (answer, looks, _) = settled(ms(12), ms(3), Some(2));
    assert!(answer.is_err());
    assert_eq!(looks, [ms(0), ms(8)]);

    let (answer, looks, sleeps) = settled(Duration::ZERO, Duration::ZERO, None);
    assert!(answer.is_err());
    assert_eq!(looks, [ms(0)]);
    assert!(sleeps.is_empty());
}

/// Before a leader's signal the clock that measures the gap is read first,
/// and after it last, so the gap covers both reads of the clock start times
/// come from.
#[test]
fn the_gap_clock_is_read_outside_the_start_time_clock() {
    let order = std::cell::RefCell::new(Vec::new());
    let read = |look| {
        os::read_clocks(
            look,
            || {
                order.borrow_mut().push("elapsed");
                Some(1)
            },
            || {
                order.borrow_mut().push("start");
                Some(2)
            },
        )
    };
    let before = read(Look::Before).unwrap();
    let after = read(Look::After).unwrap();
    assert_eq!(order.into_inner(), ["elapsed", "start", "start", "elapsed"]);
    assert_eq!((before.elapsed, before.start), (1, 2));
    assert_eq!((after.elapsed, after.start), (1, 2));
}

/// A probe for `group`'s live members that starts a `sleep` in the group
/// the first time it's asked, after the stop's first kill, as macOS can
/// finish forking a member after a group kill went by. The `sleep` lands in
/// `joiner`.
fn joins_after_the_kill(
    group: u32,
    joiner: Arc<Mutex<Option<KillOnDrop>>>,
) -> impl Fn(u32) -> Option<bool> {
    move |leader| {
        let mut joiner = joiner.lock().unwrap();
        if joiner.is_none() {
            let child = process_group(&mut Command::new("sleep"))
                .arg("30")
                .process_group(group as i32)
                .spawn()
                .unwrap();
            *joiner = Some(KillOnDrop::new(child));
        }
        group_has_live_members(leader)
    }
}

/// How the late joiner ended, waiting a moment for the kill to land.
fn joiner_signal(joiner: &Mutex<Option<KillOnDrop>>) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    let mut joiner = joiner.lock().unwrap();
    let joiner = joiner.as_mut()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = joiner.try_wait().unwrap() {
            return status.signal();
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_failing_callback_kills_a_member_that_joins_after_the_kill() {
    let child = ready_group("echo ready; sleep 30");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        token.force();
        let mut escalation = Escalation::new(Duration::from_secs(30), None);
        let joiner = Arc::new(Mutex::new(None));
        let started = Instant::now();
        let answer = stop_group_probed(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |step| step.map_or(Ok(()), |_| Err("cleanup failed")),
            joins_after_the_kill(group, joiner.clone()),
        );
        let elapsed = started.elapsed();
        assert_eq!(answer.unwrap(), Err(("cleanup failed", Ended::Stopped)));
        assert!(elapsed < CLEANUP_BOUND, "took {elapsed:?}");
        assert_eq!(joiner_signal(&joiner), Some(9));
    });
}

#[test]
fn a_stop_kills_a_member_that_joins_after_the_kill() {
    let child = ready_group("echo ready; sleep 30");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        token.force();
        let mut escalation = Escalation::new(Duration::from_secs(30), None);
        let joiner = Arc::new(Mutex::new(None));
        let started = Instant::now();
        let answer = stop_group_probed(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |_| Ok::<(), ()>(()),
            joins_after_the_kill(group, joiner.clone()),
        );
        let elapsed = started.elapsed();
        assert_eq!(answer.unwrap(), Ok(Ended::Stopped));
        assert!(elapsed < CLEANUP_BOUND, "took {elapsed:?}");
        assert_eq!(joiner_signal(&joiner), Some(9));
    });
}

/// A group leader a test started. If the test ends without reaping it, as
/// when an assertion fails, the drop kills its group until no member is left
/// and only then reaps it, so a fork one kill missed is still killed while
/// the leader pins the group number.
struct Leader {
    child: Child,
    reaped: bool,
}

impl Leader {
    fn new(command: &mut Command) -> Self {
        Self {
            child: process_group(command).spawn().unwrap(),
            reaped: false,
        }
    }

    /// `kill_and_reap_with` on the leader, noting a reap.
    fn kill_and_reap_with(
        &mut self,
        bound: Duration,
        members: impl Fn(u32) -> Option<bool>,
    ) -> bool {
        self.reaped = kill_and_reap_with(&mut self.child, bound, members);
        self.reaped
    }

    /// For a leader the test reaped itself, which the drop then leaves alone.
    fn reaped_by_hand(&mut self) {
        self.reaped = true;
    }
}

impl Drop for Leader {
    fn drop(&mut self) {
        if !self.reaped {
            kill_and_reap_with(&mut self.child, CLEANUP_BOUND, group_has_live_members);
        }
    }
}

/// A round's working folder. Its members work there, so dropping it first
/// kills any still there, each re-checked as the folder's right before the
/// signal; whatever ended the round, the folder outlives that sweep. The
/// drop never panics: while unwinding, where a second panic would abort the
/// whole binary, it leaves them alone, as it does when a look fails, and
/// says so.
struct Round(crate::test_script::TempRoot);

impl Round {
    /// The round's members still running, each killed.
    fn sweep(&self) -> Vec<u32> {
        let left = crate::test_script::processes_in(self.0.path());
        for &pid in &left {
            crate::test_script::kill_owned(self.0.path(), pid);
        }
        left
    }
}

impl Drop for Round {
    fn drop(&mut self) {
        let folder = self.0.path();
        if thread::panicking() {
            eprintln!(
                "left whatever still works in {} unswept: the test is already failing",
                folder.display()
            );
            return;
        }
        let swept = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.sweep()));
        if swept.is_err() {
            eprintln!(
                "left whatever still works in {} unswept: a look at it failed",
                folder.display()
            );
        }
    }
}

#[test]
fn kill_and_reap_kills_a_member_that_joins_after_the_kill() {
    let mut leader = Leader::new(Command::new("sleep").arg("30"));
    let group = leader.child.id();
    bounded(TEST_BOUND, None, move || {
        let joiner = Arc::new(Mutex::new(None));
        let started = Instant::now();
        let reaped =
            leader.kill_and_reap_with(CLEANUP_BOUND, joins_after_the_kill(group, joiner.clone()));
        let elapsed = started.elapsed();
        assert!(reaped);
        assert!(elapsed < CLEANUP_BOUND, "took {elapsed:?}");
        assert_eq!(joiner_signal(&joiner), Some(9));
    });
}

/// A shell forking members as fast as it can when the kill comes, where
/// macOS can finish forking one after the group kill went by. The members
/// work in the round's own folder, so any left are found there by the
/// fixtures' pinned checks, never by a group number whose leader is gone.
/// Rounds go on until enough kills came mid-fork, however the test thread
/// was scheduled.
#[test]
fn kill_and_reap_leaves_nothing_of_a_group_forking_as_it_is_killed() {
    const MID_FORK: usize = 3;
    const MAX_ROUNDS: usize = 40;
    let started = Instant::now();
    let mut mid_fork = 0;
    let mut rounds = 0;
    while mid_fork < MID_FORK {
        assert!(
            rounds < MAX_ROUNDS && started.elapsed() < TEST_BOUND * 3,
            "only {mid_fork} of {rounds} kills came mid-fork in {:?}",
            started.elapsed()
        );
        rounds += 1;
        let round = Round(crate::test_script::tempdir());
        let folder = round.0.path().to_owned();
        let mut leader = Leader::new(
            Command::new("sh")
                .args([
                    "-c",
                    "sleep 30 & : >forking; i=1; while [ \"$i\" -lt 300 ]; do sleep 30 & i=$((i + 1)); done; : >forked; wait",
                ])
                .current_dir(&folder),
        );
        let interrupted = bounded_value(TEST_BOUND, None, move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !folder.join("forking").exists() {
                assert!(Instant::now() < deadline, "the shell never forked");
                thread::sleep(Duration::from_millis(1));
            }
            let last = Arc::new(Mutex::new(None));
            let seen = last.clone();
            assert!(leader.kill_and_reap_with(CLEANUP_BOUND, move |group| {
                let read = group_has_live_members(group);
                *seen.lock().unwrap() = Some(read);
                read
            }));
            // Seen empty while the leader still pinned the group.
            assert_eq!(*last.lock().unwrap(), Some(Some(false)));
            // The shell is gone, so a marker still missing means it never
            // finished forking.
            !folder.join("forked").exists()
        });
        assert_eq!(round.sweep(), [0u32; 0], "members outlived the kill");
        mid_fork += usize::from(interrupted);
    }
}

/// What one round of a lost group's kill saw.
struct LostRound {
    /// Members other than the leader in the kill's first read.
    first_read: usize,
    /// A member was in the group right after the first read that wasn't in
    /// it, so it was born after.
    born_after: bool,
    /// A read after the leader's signal found a member no earlier read had,
    /// so one born after the last read before the signal.
    forked_up_to_signal: bool,
    killed: io::Result<GroupOwnership>,
    waited: crate::error::Result<()>,
    /// Every member any read of the kill listed, by number and start time.
    listed: BTreeSet<(u32, u64)>,
}

/// How a round of a lost group's kill ended.
#[derive(Debug, PartialEq, Eq)]
enum LostVerdict {
    /// Owned, settled, nothing left.
    Settled,
    /// Owned, but the wait gave up with only survivors that no read of the
    /// kill ever listed: a child forked in flight as the signal landed,
    /// which the plan accepts as a limit (stragglers go to the settlement
    /// wait, which fails safe). Neither a failure nor a qualifying round.
    Limit,
    Failed,
}

/// Sorts a round by what it left. A survivor is unlisted only when no read
/// listed a member with its number, whatever the start times: the sweep reads
/// survivors after the fact, so a listed child that exited and had its number
/// reused could otherwise pass for a new one. Judging by number alone can
/// only cause a false failure, never a false pass.
fn lost_verdict(
    killed: &io::Result<GroupOwnership>,
    waited: &crate::error::Result<()>,
    left: &[u32],
    listed: &BTreeSet<(u32, u64)>,
) -> LostVerdict {
    if !matches!(killed, Ok(GroupOwnership::Owned)) {
        return LostVerdict::Failed;
    }
    if waited.is_ok() && left.is_empty() {
        return LostVerdict::Settled;
    }
    let unsettled = matches!(waited, Err(crate::error::Error::Unsettled(_)));
    let unlisted = |pid: &u32| !listed.iter().any(|&(seen, _)| seen == *pid);
    if unsettled && !left.is_empty() && left.iter().all(unlisted) {
        LostVerdict::Limit
    } else {
        LostVerdict::Failed
    }
}

/// What the rounds so far count.
#[derive(Debug, Default, PartialEq, Eq)]
struct LostTally {
    qualifying: usize,
    limits: usize,
}

impl LostTally {
    /// Counts a round by its verdict: a settled one qualifies when the test
    /// says so, a limit round is counted apart and never qualifies, and a
    /// failed one counts as neither. Returns whether the round failed.
    fn add(&mut self, verdict: &LostVerdict, qualifies: bool) -> bool {
        match verdict {
            LostVerdict::Settled => self.qualifying += usize::from(qualifies),
            LostVerdict::Limit => self.limits += 1,
            LostVerdict::Failed => return true,
        }
        false
    }
}

/// One round's kill, once its leader's script writes `go`: the leader is
/// killed through `signal_if_owned`, and the group waited on as a lost run's.
fn kill_lost_group(leader: u32, folder: &std::path::Path) -> Result<LostRound, String> {
    let identity = Identity::of(leader).ok_or("the leader's identity couldn't be read")?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !folder.join("go").exists() {
        if Instant::now() >= deadline {
            return Err("the script never started".to_owned());
        }
        thread::sleep(Duration::from_millis(1));
    }
    let reads = AtomicUsize::new(0);
    let first_read = AtomicUsize::new(0);
    let born_after = std::sync::atomic::AtomicBool::new(false);
    // How many reads came before the leader's signal, from the clock read
    // just before it.
    let reads_before_signal = std::sync::Mutex::new(None);
    let around = AroundLeader {
        clock: |look| {
            reads_before_signal
                .lock()
                .unwrap()
                .get_or_insert(reads.load(Ordering::SeqCst));
            os::start_clock_now(look)
        },
        pid_max: os::pid_max,
        sent: |_| {},
    };
    let listed = std::sync::Mutex::new(BTreeSet::new());
    let forked_up_to_signal = std::sync::atomic::AtomicBool::new(false);
    let list = |group| {
        let members = open_group_members(group);
        let read = reads.fetch_add(1, Ordering::SeqCst);
        if let Ok(members) = &members {
            let after_signal = reads_before_signal.lock().unwrap().is_some();
            let mut listed = listed.lock().unwrap();
            for (pid, start, _) in members {
                if listed.insert((*pid, *start)) && after_signal {
                    forked_up_to_signal.store(true, Ordering::SeqCst);
                }
            }
        }
        if read == 0
            && let Ok(members) = &members
        {
            let read: Vec<u32> = members.iter().map(|(pid, _, _)| *pid).collect();
            first_read.store(read.len().saturating_sub(1), Ordering::SeqCst);
            // A second look, which only the test takes, to tell whether any
            // member was born after the first.
            let again = open_group_members(group).unwrap_or_default();
            born_after.store(
                again.iter().any(|(pid, _, _)| !read.contains(pid)),
                Ordering::SeqCst,
            );
        }
        members
    };
    let killed = identity.signal_if_owned_clocked(Signal::KILL, &read_stat, &list, &around);
    let waited = crate::runner::wait_for_recorded_group(Some(&identity));
    Ok(LostRound {
        first_read: first_read.into_inner(),
        born_after: born_after.into_inner(),
        forked_up_to_signal: forked_up_to_signal.into_inner(),
        killed,
        waited,
        listed: listed.into_inner().unwrap(),
    })
}

/// Runs `script` as a lost run's group, round after round, until `wanted`
/// rounds `qualify`, `max_rounds` have run, or a minute has passed. Each
/// leader is reaped the moment it dies, as whatever adopted it would be,
/// and each round's folder is swept, leader and all, before anything is
/// asserted, so a failed or stuck round leaves nothing running. Every round
/// that ran must settle with nothing left, bar that limit. No qualifying round means
/// nothing was tested, which fails; some but fewer than `wanted` says so and
/// passes rather than fail on a loaded runner. A round that ends at the
/// plan's accepted limit (see `LostVerdict::Limit`) is counted apart: it
/// neither fails nor qualifies.
fn lost_group_rounds(
    script: &str,
    wanted: usize,
    max_rounds: usize,
    qualifies: impl Fn(&LostRound) -> bool,
) {
    let started = Instant::now();
    let mut rounds = 0;
    let mut tally = LostTally::default();
    let mut failed = Vec::new();
    while tally.qualifying < wanted && rounds < max_rounds && started.elapsed() < TEST_BOUND * 3 {
        rounds += 1;
        let round = Round(crate::test_script::tempdir());
        let folder = round.0.path().to_owned();
        let spawned =
            process_group(Command::new("sh").args(["-c", script]).current_dir(&folder)).spawn();
        let leader = match spawned {
            Ok(child) => KillOnDrop::group(child),
            Err(err) => {
                failed.push(format!("round {rounds}: spawn failed: {err}"));
                continue;
            }
        };
        let pid = leader.id();
        // The leader's script ends by itself, so this wait is bounded even
        // when the kill never comes; once it reaps, the round's sweep below
        // is what still reaches the leader's members.
        let reaper = thread::spawn(move || {
            let mut leader = leader;
            let _ = leader.wait();
        });
        let (sender, outcome) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = sender.send(kill_lost_group(pid, &folder));
        });
        let outcome = outcome.recv_timeout(TEST_BOUND);
        let left = round.sweep();
        let _ = reaper.join();
        let outcome = match outcome {
            Ok(outcome) => {
                let _ = worker.join();
                outcome
            }
            Err(err) => Err(format!("the kill didn't finish: {err:?}")),
        };
        match outcome {
            Ok(seen) => {
                let verdict = lost_verdict(&seen.killed, &seen.waited, &left, &seen.listed);
                if tally.add(&verdict, qualifies(&seen)) {
                    failed.push(format!(
                        "round {rounds}: kill {:?}, wait {:?}, left {left:?}, listed {:?}",
                        seen.killed, seen.waited, seen.listed
                    ));
                }
            }
            Err(err) => failed.push(format!("round {rounds}: {err}, left {left:?}")),
        }
    }
    let LostTally { qualifying, limits } = tally;
    assert!(
        failed.is_empty(),
        "{} of {rounds} rounds failed ({qualifying} qualifying, {limits} at the limit): {failed:#?}",
        failed.len()
    );
    assert!(
        qualifying > 0,
        "none of {rounds} rounds qualified ({limits} at the limit) in {:?}",
        started.elapsed()
    );
    if qualifying < wanted {
        eprintln!(
            "inconclusive: only {qualifying} of {rounds} rounds qualified ({limits} at the limit) in {:?}",
            started.elapsed()
        );
    } else {
        eprintln!("{rounds} rounds ran, {qualifying} qualifying, {limits} at the limit");
    }
}

/// A member forking while a kill signals the others: its children are born
/// after the kill's first read, and the leader, waiting on it, still proves
/// the group, so the sweeps catch every one before the leader goes. The
/// leader turns into a sleeper once its forker is gone, without a fork that
/// could come after the last sweep. One forker, as more fork fast enough on
/// macOS to make other tests' process table reads fail. A round qualifies
/// when a member was born after the first read.
#[test]
fn killing_a_lost_group_whose_members_fork_as_it_is_killed_settles_it() {
    lost_group_rounds(
        "( i=0; while [ \"$i\" -lt 300 ]; do sleep 2 & i=$((i + 1)); done; wait ) & : >go; wait; exec sleep 5",
        5,
        40,
        |round| round.born_after,
    );
}

/// The started hook's shape: a leader looping short children, forking up to
/// its own signal. A child forked before the cutoff is found after it, and
/// one forked after it ends within the leaderless grace. A round qualifies
/// when the kill found a child running or born after its first read.
#[test]
fn killing_a_lost_group_looping_short_children_settles_it() {
    lost_group_rounds(
        ": >go; i=0; while [ \"$i\" -lt 100 ]; do sleep 0.1; i=$((i + 1)); done",
        10,
        40,
        |round| round.first_read > 0 || round.born_after,
    );
}

/// A leader forking long children, one every few milliseconds, right up to
/// its own signal: those born before the cutoff are found after it. A round
/// qualifies when a read after the leader's signal found a child no read
/// before it had.
#[test]
fn killing_a_lost_group_whose_leader_forks_as_it_is_killed_settles_it() {
    lost_group_rounds(
        ": >go; i=0; while [ \"$i\" -lt 400 ]; do sleep 2 & sleep 0.01; i=$((i + 1)); done; wait",
        5,
        40,
        |round| round.forked_up_to_signal,
    );
}

#[test]
fn a_lost_round_with_only_unlisted_survivors_is_a_limit() {
    let listed = BTreeSet::from([(10, 100), (11, 110)]);
    let unsettled = || Err(crate::error::Error::Unsettled(Text::plain("x").into()));
    let owned = || Ok(GroupOwnership::Owned);
    // A survivor no read listed.
    assert_eq!(
        lost_verdict(&owned(), &unsettled(), &[12], &listed),
        LostVerdict::Limit
    );
    // A listed survivor, even beside an unlisted one.
    assert_eq!(
        lost_verdict(&owned(), &unsettled(), &[10], &listed),
        LostVerdict::Failed
    );
    assert_eq!(
        lost_verdict(&owned(), &unsettled(), &[12, 11], &listed),
        LostVerdict::Failed
    );
}

#[test]
fn a_lost_round_judges_survivors_by_number_alone() {
    // Child 10 was listed, may have exited, and its number may have been
    // reused since: it fails whatever the new process's start time, as a
    // reused number can only cause a false failure, never a false pass.
    let listed = BTreeSet::from([(10, 100)]);
    let unsettled = Err(crate::error::Error::Unsettled(Text::plain("x").into()));
    assert_eq!(
        lost_verdict(&Ok(GroupOwnership::Owned), &unsettled, &[10], &listed),
        LostVerdict::Failed
    );
}

#[test]
fn a_lost_round_is_a_limit_only_for_an_owned_unsettled_wait_with_survivors() {
    let listed = BTreeSet::new();
    let unsettled = || Err(crate::error::Error::Unsettled(Text::plain("x").into()));
    let owned = || Ok(GroupOwnership::Owned);
    let survivor = [12];
    assert_eq!(
        lost_verdict(&owned(), &Ok(()), &[], &listed),
        LostVerdict::Settled
    );
    // Settled yet something left, or unsettled with nothing left to excuse.
    assert_eq!(
        lost_verdict(&owned(), &Ok(()), &survivor, &listed),
        LostVerdict::Failed
    );
    assert_eq!(
        lost_verdict(&owned(), &unsettled(), &[], &listed),
        LostVerdict::Failed
    );
    // Any other wait error.
    assert_eq!(
        lost_verdict(
            &owned(),
            &Err(crate::error::Error::NoHome),
            &survivor,
            &listed
        ),
        LostVerdict::Failed
    );
    // Any other kill answer.
    assert_eq!(
        lost_verdict(
            &Ok(GroupOwnership::Unknown),
            &unsettled(),
            &survivor,
            &listed
        ),
        LostVerdict::Failed
    );
    assert_eq!(
        lost_verdict(
            &Err(io::Error::other("x")),
            &unsettled(),
            &survivor,
            &listed
        ),
        LostVerdict::Failed
    );
}

#[test]
fn the_lost_round_tally_counts_a_limit_apart_from_qualifying_and_failing() {
    let mut tally = LostTally::default();
    // A settled round qualifies only when the test says so.
    assert!(!tally.add(&LostVerdict::Settled, false));
    assert_eq!(
        tally,
        LostTally {
            qualifying: 0,
            limits: 0
        }
    );
    assert!(!tally.add(&LostVerdict::Settled, true));
    assert_eq!(
        tally,
        LostTally {
            qualifying: 1,
            limits: 0
        }
    );
    // A limit round neither fails nor qualifies, even when the test would
    // have it qualify.
    assert!(!tally.add(&LostVerdict::Limit, true));
    assert!(!tally.add(&LostVerdict::Limit, false));
    assert_eq!(
        tally,
        LostTally {
            qualifying: 1,
            limits: 2
        }
    );
    // A failed round fails and counts as neither.
    assert!(tally.add(&LostVerdict::Failed, true));
    assert_eq!(
        tally,
        LostTally {
            qualifying: 1,
            limits: 2
        }
    );
}

/// The bound for the unit tests below, short so a wait that runs it out
/// shows.
const SHORT_BOUND: Duration = Duration::from_millis(500);

#[test]
fn kill_and_reap_stops_at_once_on_members_it_cant_read() {
    let mut leader = Leader::new(Command::new("sleep").arg("30"));
    let reads = Arc::new(Mutex::new(0));
    let counted = reads.clone();
    // A bound long enough that the read always comes inside it.
    let started = Instant::now();
    let reaped = leader.kill_and_reap_with(CLEANUP_BOUND, move |_| {
        *counted.lock().unwrap() += 1;
        None
    });
    let elapsed = started.elapsed();
    assert!(reaped);
    assert_eq!(*reads.lock().unwrap(), 1);
    // Well before the bound, by a margin no slow scheduler reaches.
    assert!(elapsed < CLEANUP_BOUND / 2, "took {elapsed:?}");
}

/// Over the bound, but by a margin no slow scheduler reaches; a wait that
/// ignored the bound runs to the test's own limit instead.
const SHORT_BOUND_MARGIN: Duration = Duration::from_secs(5);

/// A member that never goes, read as live every time, ends the wait at the
/// bound with the leader reaped.
#[test]
fn kill_and_reap_reaps_the_leader_when_members_outlast_the_bound() {
    let mut leader = Leader::new(Command::new("sleep").arg("30"));
    bounded(TEST_BOUND, None, move || {
        let started = Instant::now();
        // No read count: a thread stalled past the bound rightly goes
        // straight to the reap without reading.
        let reaped = leader.kill_and_reap_with(SHORT_BOUND, |_| Some(true));
        let elapsed = started.elapsed();
        assert!(reaped);
        assert!(elapsed >= SHORT_BOUND / 2, "took {elapsed:?}");
        assert!(
            elapsed < SHORT_BOUND + SHORT_BOUND_MARGIN,
            "took {elapsed:?}"
        );
    });
}

/// A leader the kill never reaches stands in for one stuck in
/// uninterruptible sleep: it isn't a group leader, so the group signal
/// finds no group.
#[test]
fn kill_and_reap_gives_up_on_a_stuck_leader_at_the_bound() {
    let child = Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let mut leader = Leader {
        child,
        reaped: false,
    };
    bounded(TEST_BOUND, None, move || {
        let started = Instant::now();
        let reaped = leader.kill_and_reap_with(SHORT_BOUND, |_| Some(true));
        let elapsed = started.elapsed();
        let running = leader.child.try_wait().unwrap().is_none();
        // Not a group leader, so the guard's group kill can't end it.
        let _ = leader.child.kill();
        let _ = leader.child.wait();
        leader.reaped_by_hand();
        assert!(!reaped);
        assert!(running);
        assert!(elapsed >= SHORT_BOUND / 2, "took {elapsed:?}");
        assert!(
            elapsed < SHORT_BOUND + SHORT_BOUND_MARGIN,
            "took {elapsed:?}"
        );
    });
}

/// The bound for the tests that run one read past it.
const SLOW_BOUND: Duration = Duration::from_secs(1);

/// A members reader whose first read runs past `bound`, answering alive, so
/// the wait is out of time at its next step and what it reads then is
/// `at_bound`. The counter lets a test tell the wait really read alive inside
/// the bound and then read at it, however the scheduler ran.
fn alive_then(
    bound: Duration,
    at_bound: Option<bool>,
) -> (impl Fn(u32) -> Option<bool>, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    let members = move |_| {
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            thread::sleep(bound + Duration::from_millis(200));
            Some(true)
        } else {
            at_bound
        }
    };
    (members, reads)
}

/// `kill_and_reap_report` on a fresh leader whose members read alive inside
/// the bound, then `at_bound` at it.
fn report_after_an_alive_read(at_bound: Option<bool>) -> Cleaned {
    let mut leader = Leader::new(Command::new("sleep").arg("30"));
    bounded_value(TEST_BOUND, None, move || {
        let (members, reads) = alive_then(SLOW_BOUND, at_bound);
        let cleaned = kill_and_reap_report(&mut leader.child, SLOW_BOUND, members);
        if cleaned.reaped {
            leader.reaped_by_hand();
        }
        // One read inside the bound, which answered alive, and one at it.
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        cleaned
    })
}

#[test]
fn kill_and_reap_report_says_a_member_alive_at_the_bound_is_left() {
    assert_eq!(
        report_after_an_alive_read(Some(true)),
        Cleaned {
            reaped: true,
            member_left: true
        }
    );
}

/// The last read inside the bound was alive, but the group is empty by the
/// bound: only a read at it can tell.
#[test]
fn kill_and_reap_report_says_nothing_is_left_when_the_bound_read_finds_none() {
    assert_eq!(
        report_after_an_alive_read(Some(false)),
        Cleaned {
            reaped: true,
            member_left: false
        }
    );
}

#[test]
fn kill_and_reap_report_doesnt_count_members_it_cant_read_at_the_bound() {
    assert_eq!(
        report_after_an_alive_read(None),
        Cleaned {
            reaped: true,
            member_left: false
        }
    );
}

/// The read at the bound comes before the reap: the unreaped leader is what
/// keeps the group number from being reused meanwhile.
#[test]
fn kill_and_reap_report_reads_at_the_bound_before_the_reap() {
    let mut leader = Leader::new(Command::new("sleep").arg("30"));
    let pid = Pid::from_raw(leader.child.id() as i32).unwrap();
    bounded(TEST_BOUND, None, move || {
        let (alive, reads) = alive_then(SLOW_BOUND, Some(true));
        let unreaped = Arc::new(Mutex::new(Vec::new()));
        let seen = unreaped.clone();
        let members = move |group| {
            let read = alive(group);
            // A reaped leader answers ECHILD; an exited one still answers.
            let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
            seen.lock()
                .unwrap()
                .push(waitid(WaitId::Pid(pid), options).is_ok());
            read
        };
        let cleaned = kill_and_reap_report(&mut leader.child, SLOW_BOUND, members);
        if cleaned.reaped {
            leader.reaped_by_hand();
        }
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        // Both reads, the one at the bound last, found the leader unreaped.
        assert_eq!(*unreaped.lock().unwrap(), [true, true]);
        assert!(cleaned.reaped);
    });
}

/// The report's extra read is the hook's alone: `kill_and_reap_with` runs out
/// of time on the same reader and never reads at the bound.
#[test]
fn kill_and_reap_with_never_reads_at_the_bound() {
    let mut leader = Leader::new(Command::new("sleep").arg("30"));
    bounded(TEST_BOUND, None, move || {
        let (members, reads) = alive_then(SLOW_BOUND, Some(true));
        assert!(leader.kill_and_reap_with(SLOW_BOUND, members));
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    });
}

/// A wait that ends before the bound has nothing to report, and reads
/// nothing more: a second read would find a member alive, to catch one that
/// reads again anyway.
#[test]
fn kill_and_reap_report_leaves_a_wait_that_ended_early_alone() {
    for early in [Some(false), None] {
        let mut leader = Leader::new(Command::new("sleep").arg("30"));
        bounded(TEST_BOUND, None, move || {
            let reads = Arc::new(AtomicUsize::new(0));
            let counted = reads.clone();
            let cleaned =
                kill_and_reap_report(&mut leader.child, SLOW_BOUND, move |_| {
                    match counted.fetch_add(1, Ordering::SeqCst) {
                        0 => early,
                        _ => Some(true),
                    }
                });
            if cleaned.reaped {
                leader.reaped_by_hand();
            }
            assert_eq!(reads.load(Ordering::SeqCst), 1);
            assert_eq!(
                cleaned,
                Cleaned {
                    reaped: true,
                    member_left: false
                }
            );
        });
    }
}

/// Kills and reaps its child, which leads no group of its own, when dropped,
/// so a failed assertion can't leave it running.
struct Ungrouped(Child);

impl Drop for Ungrouped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A leader the kill never reaches is itself still alive at the bound, even
/// though the wait never got to read the members.
#[test]
fn kill_and_reap_report_counts_a_stuck_leader_as_left() {
    let mut leader = Ungrouped(
        Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    bounded(TEST_BOUND, None, move || {
        // Not a group leader, so the group kill can't end it.
        let cleaned = kill_and_reap_report(&mut leader.0, SHORT_BOUND, |_| Some(true));
        assert_eq!(
            cleaned,
            Cleaned {
                reaped: false,
                member_left: true
            }
        );
    });
}

#[test]
fn a_reused_group_number_is_never_signaled() {
    let mut child = process_group(&mut Command::new("sleep"))
        .arg("30")
        .spawn()
        .unwrap();
    let real = Identity::of(child.id()).unwrap();
    for stale in [
        Identity {
            leader_start: real.leader_start + 1,
            ..real.clone()
        },
        Identity {
            boot_id: "another-boot".to_owned(),
            ..real.clone()
        },
    ] {
        assert_eq!(stale.ownership(), GroupOwnership::Gone);
        assert_eq!(stale.kill_now().unwrap(), GroupOwnership::Gone);
        assert_eq!(
            stale.signal_if_live(Signal::KILL).unwrap(),
            GroupOwnership::Gone
        );
    }
    let running = child.try_wait().unwrap().is_none();
    let _ = child.kill();
    child.wait().unwrap();
    assert!(running);
}

#[test]
fn escalation_asks_then_kills_and_retries_only_when_told_to() {
    let start = Instant::now();
    let grace = Duration::from_secs(5);
    let mut once = Escalation::new(grace, None);
    assert_eq!(once.poll(start), None);
    assert_eq!(once.request(false, start), Some(Step::Ask));
    assert_eq!(once.deadline(), Some(start + grace));
    assert_eq!(once.poll(start + grace / 2), None);
    assert_eq!(once.poll(start + grace), Some(Step::Kill));
    assert_eq!(once.poll(start + grace * 4), None);
    assert_eq!(once.request(false, start + grace * 4), Some(Step::Rekill));

    let retry = Duration::from_secs(1);
    let mut repeating = Escalation::new(grace, Some(retry));
    assert_eq!(repeating.request(true, start), Some(Step::Kill));
    assert!(repeating.stopping());
    assert_eq!(repeating.killed_at(), Some(start));
    assert_eq!(repeating.poll(start + retry), Some(Step::Rekill));
    assert_eq!(repeating.killed_at(), Some(start));

    let token = Token::new();
    let mut following = Escalation::new(grace, None);
    assert_eq!(following.follow(&token, start), None);
    token.cancel();
    assert_eq!(following.follow(&token, start), Some(Step::Ask));
    assert_eq!(following.follow(&token, start), None);
    token.force();
    assert_eq!(following.follow(&token, start), Some(Step::Kill));
    assert_eq!(following.follow(&token, start), None);
}

#[test]
fn stale_group_classification_requires_a_complete_matching_identity() {
    let group = 1234;
    assert_eq!(
        classify_group(
            None,
            Some("boot"),
            Some(7),
            ProcRead::Gone,
            Some(false),
            group
        ),
        GroupOwnership::Unknown
    );
    assert_eq!(
        classify_group(
            Some("old"),
            Some("new"),
            Some(7),
            ProcRead::Unknown,
            None,
            group
        ),
        GroupOwnership::Gone
    );
    assert_eq!(
        classify_group(
            Some("boot"),
            Some("boot"),
            Some(7),
            ProcRead::Found(ProcStat {
                start_time: 8,
                group,
            }),
            Some(true),
            group,
        ),
        GroupOwnership::Gone
    );
    assert_eq!(
        classify_group(
            Some("boot"),
            Some("boot"),
            Some(7),
            ProcRead::Gone,
            Some(true),
            group,
        ),
        GroupOwnership::Unknown
    );
    assert_eq!(
        classify_group(
            Some("boot"),
            Some("boot"),
            Some(7),
            ProcRead::Unknown,
            Some(true),
            group,
        ),
        GroupOwnership::Unknown
    );
    assert_eq!(
        classify_group(
            Some("boot"),
            Some("boot"),
            Some(7),
            ProcRead::Found(ProcStat {
                start_time: 7,
                group,
            }),
            Some(true),
            group,
        ),
        GroupOwnership::Owned
    );
}

#[test]
fn a_tracked_child_reports_how_it_ended() {
    let tracked = TrackedChild::default();
    let status = tracked
        .run(Command::new("sh").args(["-c", "exit 3"]).process_group(0))
        .unwrap();
    assert_eq!(status.unwrap().code(), Some(3));
    assert!(tracked.close());
}

#[test]
fn nothing_starts_in_a_closed_tracked_child() {
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("ran");
    let tracked = TrackedChild::default();
    assert!(tracked.close());
    let ran = tracked
        .run(Command::new("touch").arg(&marker).process_group(0))
        .unwrap();
    assert!(ran.is_none());
    assert_eq!(tracked.unless_closed(|| 1), None);
    thread::sleep(Duration::from_millis(50));
    assert!(!marker.exists());
}

/// Closes on drop, since a failed assertion leaves `TrackedChild` open.
struct ClosesOnDrop(TrackedChild);

impl Drop for ClosesOnDrop {
    fn drop(&mut self) {
        self.0.close();
    }
}

#[test]
fn closing_leaves_the_group_of_a_child_that_already_exited() {
    let mut leader = Command::new("true").process_group(0).spawn().unwrap();
    let id = leader.id();
    let pid = Pid::from_raw(id as i32).unwrap();
    let exited = waitid(
        WaitId::Pid(pid),
        WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
    );
    if let Err(err) = exited {
        let _ = leader.wait();
        panic!("{err}");
    }
    // Joined only now, so it can't have ended with the leader on its own. The
    // unreaped leader keeps the group there to join.
    let survivor = Command::new("sleep")
        .arg("20")
        .process_group(id as i32)
        .spawn();
    let tracked = TrackedChild::default();
    // Where `run` is once its wait returns but before it gets the lock back.
    tracked.lock().child = Some(leader);
    let mut survivor = crate::test_script::KillOnDrop::new(survivor.unwrap());
    assert!(tracked.close());
    thread::sleep(Duration::from_millis(50));
    assert!(survivor.try_wait().unwrap().is_none());
}

#[test]
fn closing_ends_a_running_tracked_child_and_its_group() {
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("up");
    let tracked = TrackedChild::default();
    let _guard = ClosesOnDrop(tracked.clone());
    let running = {
        let (tracked, marker) = (tracked.clone(), marker.clone());
        thread::spawn(move || {
            tracked.run(
                Command::new("sh")
                    .args(["-c", "sleep 20 & touch \"$1\"; wait", "sh"])
                    .arg(&marker)
                    .process_group(0),
            )
        })
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() {
        assert!(Instant::now() < deadline, "never started");
        thread::sleep(Duration::from_millis(10));
    }
    let closing = Instant::now();
    assert!(tracked.close());
    assert!(running.join().unwrap().unwrap().is_none());
    assert!(closing.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_sigint_bit_in_the_sigign_mask_says_it_is_ignored_and_other_bits_do_not() {
    let status = |mask: &str| format!("Name:\twineo\nSigIgn:\t{mask}\nSigCgt:\t0000000000000002\n");
    assert!(sigint_ignored_in(&status("0000000000000002")));
    assert!(sigint_ignored_in(&status("0000000000000003")));
    assert!(!sigint_ignored_in(&status("0000000000000001")));
    assert!(!sigint_ignored_in(&status("0000000000000004")));
    assert!(!sigint_ignored_in(&status("0000000000000000")));
    assert!(!sigint_ignored_in(
        "Name:\twineo\nSigCgt:\t0000000000000002\n"
    ));
    assert!(!sigint_ignored_in("SigIgn:\tnot-a-mask\n"));
    assert!(!sigint_ignored_in("SigIgn:\n"));
    assert!(!sigint_ignored_in(""));
}

/// Starts `script` leading its own group and waits, without reaping it,
/// until it has exited, leaving it a zombie in its group as a supervisor
/// keeps its leader.
fn exited_leader(script: &str) -> KillOnDrop {
    let child = KillOnDrop::group(
        process_group(&mut Command::new("sh"))
            .args(["-c", script])
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !leader_exited(child.child()).unwrap() {
        assert!(Instant::now() < deadline, "the leader never exited");
        thread::sleep(Duration::from_millis(10));
    }
    child
}

#[test]
fn a_zombie_leader_still_reads_as_owned_and_its_group_has_no_live_members() {
    let mut spawned = process_group(&mut Command::new("sh"))
        .args(["-c", "read -r _"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = spawned.stdin.take().unwrap();
    let mut child = KillOnDrop::group(spawned);
    let group = child.id();
    let recorded = Identity::of(group).expect("a live leader has an identity");
    assert_eq!(recorded.ownership(), GroupOwnership::Owned);
    assert_eq!(group_has_live_members(group), Some(true));

    // Closing its stdin lets the leader exit, and it stays unreaped.
    drop(stdin);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !leader_exited(child.child()).unwrap() {
        assert!(Instant::now() < deadline, "the leader never exited");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(
        read_stat(group),
        ProcRead::Found(stat) if stat.start_time == recorded.leader_start && stat.group == group
    ));
    assert_eq!(group_exists(group), Some(true));
    assert_eq!(recorded.ownership(), GroupOwnership::Owned);
    assert_eq!(group_has_live_members(group), Some(false));
    // A zombie leader is still there, so the group isn't leaderless.
    assert_eq!(leaderless_group_settled(group), None);

    child.wait().unwrap();
    assert_eq!(recorded.ownership(), GroupOwnership::Gone);
}

/// What each system says to a signal for a group left with only zombies:
/// Linux takes it, macOS refuses with `EPERM`. Either way wineo's own group
/// signal treats it as nothing left to signal.
#[test]
fn a_group_of_only_zombies_has_nothing_to_signal() {
    let child = exited_leader("exit 0");
    let group = child.id();
    let pid = Pid::from_raw(group as i32).unwrap();
    for signal in [Signal::TERM, Signal::KILL] {
        let raw = kill_process_group(pid, signal);
        eprintln!("kill(-{group}, {signal:?}) on a zombie-only group: {raw:?}");
        #[cfg(target_os = "macos")]
        assert_eq!(raw, Err(Errno::PERM), "{signal:?}");
        #[cfg(target_os = "linux")]
        assert_eq!(raw, Ok(()), "{signal:?}");
        signal_led_group(child.child(), signal).unwrap();
    }
}

/// A cancel that races the leader's exit, as `exec`, a prefix wait, or a
/// hook's stop can, reaches its normal end rather than an error.
#[test]
fn a_stop_after_the_leader_exits_ends_as_stopped() {
    let mut child = exited_leader("exit 0");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        token.cancel();
        let mut escalation = Escalation::new(Duration::ZERO, None);
        let mut steps = Vec::new();
        let answer = stop_group(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |step| {
                steps.extend(step);
                Ok::<_, ()>(())
            },
        );
        child.wait().unwrap();
        assert_eq!(answer.unwrap(), Ok(Ended::Stopped));
        assert_eq!(steps, [Step::Ask, Step::Kill]);
    });
}

/// A caller that fails once the leader has exited gets its error back with
/// the group's end, not an error from signalling a group of zombies.
#[test]
fn abandoning_a_group_after_the_leader_exits_ends_as_stopped() {
    let mut child = exited_leader("exit 0");
    let group = child.id();
    bounded(TEST_BOUND, Some(group), move || {
        let token = Token::new();
        let mut escalation = Escalation::new(Duration::ZERO, None);
        let answer = stop_group(
            child.child(),
            Signal::TERM,
            &mut escalation,
            &token,
            None,
            |_| Err("output read failed"),
        );
        child.wait().unwrap();
        assert_eq!(answer.unwrap(), Err(("output read failed", Ended::Stopped)));
    });
}

#[test]
fn a_pinned_process_is_signalled_only_while_still_meant() {
    let mut stranger = KillOnDrop::new(
        process_group(&mut Command::new("sleep"))
            .arg("30")
            .spawn()
            .unwrap(),
    );
    let pid = stranger.id();
    let mut asked = 0;
    let signalled = signal_pinned(pid, Signal::KILL, || {
        asked += 1;
        Ok(false)
    });
    assert!(!signalled.unwrap());
    assert_eq!(asked, 1);
    thread::sleep(Duration::from_millis(100));
    assert!(stranger.try_wait().unwrap().is_none(), "signalled anyway");

    assert!(signal_pinned(pid, Signal::KILL, || Ok(true)).unwrap());
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(stranger.wait().unwrap().signal(), Some(9));
}

#[test]
fn a_stop_that_cant_be_confirmed_keeps_the_error_behind_it() {
    let failed = || crate::error::Error::Io {
        context: Text::plain("asking"),
        source: std::io::Error::other("why"),
    };
    let said = |error| crate::text::text!("core-prefix-unconfirmed-after", error);
    let unconfirmed = failed_stop(failed(), false, said);
    assert!(matches!(unconfirmed, crate::error::Error::Unsettled(_)));
    assert_eq!(
        crate::error::chain(&unconfirmed),
        "the prefix processes could not be confirmed stopped after: asking: why"
    );
    let settled = failed_stop(failed(), true, said);
    assert!(matches!(settled, crate::error::Error::Io { .. }));
}
