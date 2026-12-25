use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::*;
use crate::process;

fn runtime(root: &Path) -> Runtime {
    let home = root.to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap();
    Runtime::new(&paths, "notepad")
}

fn run_state(status: RunStatus) -> RunState {
    RunState {
        status,
        lost: false,
        phase: None,
        mode: RunMode::Detached,
        target: "notepad".to_owned(),
        runner: None,
        prefix: None,
        native: false,
        launcher: None,
        pid: 4242,
        group: Some(4242),
        boot_id: None,
        leader_start: None,
        started_at: "2026-09-16T21:02:11Z".parse().unwrap(),
        running_at: None,
        heartbeat_at: None,
        program_exited_at: None,
        ended_at: None,
        exit_code: None,
        requested_target: None,
        args: Vec::new(),
        env: BTreeMap::new(),
        started: None,
    }
}

#[test]
fn lock_is_exclusive_until_dropped() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let first = runtime.try_lock().unwrap();
    assert!(first.is_some());
    assert!(runtime.try_lock().unwrap().is_none());
    drop(first);
    assert!(runtime.try_lock().unwrap().is_some());
}

#[test]
fn run_lock_releases_even_if_a_forked_child_still_holds_the_fd() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let lock = runtime.try_lock().unwrap().unwrap();
    // Stands in for a forked child's copy of the fd, kept alive past the drop.
    let clone = lock.file.try_clone().unwrap();
    drop(lock);
    assert!(runtime.try_lock().unwrap().is_some());
    drop(clone);
}

#[test]
fn is_running_probe_releases_its_lock_even_if_a_forked_child_still_holds_the_fd() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let file = runtime.open_lock().unwrap();
    // Stands in for a forked child's copy of the fd, kept alive past the probe.
    let clone = file.try_clone().unwrap();
    assert!(runtime.probe(&file).unwrap());
    drop(file);
    let fresh = runtime.open_lock().unwrap();
    assert!(
        runtime
            .flock(&fresh, FlockOperation::NonBlockingLockExclusive)
            .unwrap()
    );
    drop(clone);
}

#[test]
fn dropping_and_retaking_the_run_lock_survives_concurrent_forks() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let stop = Arc::new(AtomicBool::new(false));
    let forkers: Vec<_> = (0..4)
        .map(|_| {
            let stop = stop.clone();
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let _ = std::process::Command::new("true").status();
                }
            })
        })
        .collect();
    for _ in 0..500 {
        let lock = runtime.try_lock().unwrap();
        assert!(lock.is_some(), "the previous drop should have freed it");
        drop(lock);
    }
    stop.store(true, Ordering::Relaxed);
    for forker in forkers {
        forker.join().unwrap();
    }
}

#[test]
fn probes_never_mistake_each_other_for_a_run() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    drop(runtime.try_lock().unwrap());
    let until = Instant::now() + Duration::from_millis(300);
    let probers: Vec<_> = (0..4)
        .map(|_| {
            let runtime = runtime.clone();
            thread::spawn(move || {
                let mut seen_running = false;
                while Instant::now() < until {
                    seen_running |= runtime.is_running().unwrap();
                }
                seen_running
            })
        })
        .collect();
    for prober in probers {
        assert!(!prober.join().unwrap());
    }
}

#[test]
fn a_new_run_gets_the_lock_while_something_probes() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    drop(runtime.try_lock().unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let prober = {
        let (runtime, stop) = (runtime.clone(), stop.clone());
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                runtime.is_running().unwrap();
                thread::sleep(Duration::from_millis(1));
            }
        })
    };
    for _ in 0..50 {
        assert!(runtime.try_lock().unwrap().is_some());
    }
    stop.store(true, Ordering::Relaxed);
    prober.join().unwrap();
}

#[test]
fn lock_records_the_holder_pid_until_released() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    assert_eq!(runtime.holder_pid().unwrap(), None);
    assert!(!runtime.is_running().unwrap());

    let lock = runtime.try_lock().unwrap().unwrap();
    assert_eq!(runtime.holder_pid().unwrap(), Some(std::process::id()));
    assert_eq!(
        runtime.holder().unwrap().unwrap().start_time,
        Some(process::start_time(std::process::id()).unwrap())
    );
    assert!(runtime.is_running().unwrap());
    // Probing must not disturb the holder's pid.
    assert_eq!(runtime.holder_pid().unwrap(), Some(std::process::id()));

    drop(lock);
    assert_eq!(runtime.holder_pid().unwrap(), None);
    assert!(!runtime.is_running().unwrap());
}

#[test]
fn a_holder_line_without_a_start_time_still_names_the_pid() {
    let holder = |pid, start_time| Some(Holder { pid, start_time });
    assert_eq!(Holder::parse("4242 123456\n"), holder(4242, Some(123456)));
    // An older wineo recorded only its pid.
    assert_eq!(Holder::parse("4242\n"), holder(4242, None));
    assert_eq!(Holder::parse("4242"), holder(4242, None));
    for broken in ["", "\n", "x", "4242 x", "4242 12 34", "-1 5"] {
        assert_eq!(Holder::parse(broken), None, "{broken:?}");
    }
}

/// How wineo 1.13.3 reads the lock file in `Runtime::holder_pid`, copied
/// from its source.
fn holder_pid_in_1_13(text: Option<String>) -> Option<u32> {
    text.and_then(|text| text.trim().parse().ok())
}

#[test]
fn wineo_1_13_reads_the_lock_this_version_writes() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let lock = runtime.dir().join("lock");
    let _held = runtime.try_lock().unwrap().unwrap();
    let text = fs::read_to_string(&lock).unwrap();
    assert_eq!(text, format!("{}\n", std::process::id()));
    assert_eq!(holder_pid_in_1_13(Some(text)), Some(std::process::id()));
}

/// Writes the lock as `text`, as another release or an earlier holder would,
/// and returns when it was written, later than anything before it.
fn write_lock(runtime: &Runtime, text: &str) -> Written {
    std::thread::sleep(Duration::from_millis(20));
    let path = runtime.dir().join("lock");
    fs::create_dir_all(runtime.dir()).unwrap();
    fs::write(&path, text).unwrap();
    written(&File::open(&path).unwrap()).unwrap()
}

fn write_start(runtime: &Runtime, pid: u32, start: u64, lock: Option<Written>) {
    let mut text = format!("{pid} {start}\n");
    if let Some((seconds, nanos)) = lock {
        text.push_str(&format!("{seconds} {nanos}\n"));
    }
    fs::write(runtime.dir().join("lock-start"), text).unwrap();
}

/// A lock an older release or an earlier build left is read as it stands,
/// whatever start time is beside it.
#[test]
fn a_lock_in_either_older_form_still_reads() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    for beside in [None, Some(Some((1, 2))), Some(None)] {
        if let Some(lock) = beside {
            write_start(&runtime, 77, 5, lock);
        }
        write_lock(&runtime, "4242\n");
        let holder = |start_time| {
            Some(Holder {
                pid: 4242,
                start_time,
            })
        };
        assert_eq!(runtime.holder().unwrap(), holder(None));
        write_lock(&runtime, "4242 99\n");
        assert_eq!(runtime.holder().unwrap(), holder(Some(99)));
    }
}

/// The pid of a live process stands for one a dead holder had, which
/// another process got since: whatever a crash left, the dead holder's start
/// time never goes to a new holder with that pid.
#[test]
fn a_start_time_left_by_an_earlier_holder_never_goes_to_a_new_one() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let child = sleeping_group();
    let pid = child.id();
    let now = process::start_time(pid).unwrap();
    let earlier = now - 1;
    let line = format!("{pid}\n");
    let holder = |start_time| Some(Holder { pid, start_time });

    // A crashed holder's own lock keeps its start time, so the process that
    // has its number now is told apart.
    let lock = write_lock(&runtime, &line);
    write_start(&runtime, pid, earlier, Some(lock));
    assert_eq!(runtime.holder().unwrap(), holder(Some(earlier)));

    // 1.13 takes the lock next, with the same number.
    write_lock(&runtime, &line);
    assert_eq!(runtime.holder().unwrap(), holder(None));

    // A holder that died before the lock got its pid, on its own and with
    // 1.13 taking the lock next.
    write_lock(&runtime, "");
    write_start(&runtime, pid, earlier, None);
    assert_eq!(runtime.holder().unwrap(), None);
    write_lock(&runtime, &line);
    assert_eq!(runtime.holder().unwrap(), None);

    // The same record from the process that's running is its own, as it is
    // between the lock's write and the record's end.
    write_start(&runtime, pid, now, None);
    assert_eq!(runtime.holder().unwrap(), holder(Some(now)));
}

/// Taking the lock over what a crash left replaces both files' contents.
#[test]
fn a_new_holder_replaces_an_earlier_ones_start_time() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let pid = std::process::id();
    let own = process::start_time(pid).unwrap();
    let lock = write_lock(&runtime, &format!("{pid}\n"));
    write_start(&runtime, pid, own - 1, Some(lock));
    let held = runtime.try_lock().unwrap().unwrap();
    let holder = |start_time| Some(Holder { pid, start_time });
    assert_eq!(runtime.holder().unwrap(), holder(Some(own)));
    // The finished record says which write of the lock it belongs to.
    let record = HolderStart::parse(&runtime.read_start().unwrap()).unwrap();
    assert_eq!(record.lock_written, Some(runtime.read_lock().unwrap().1));
    drop(held);
    assert_eq!(runtime.read_start().unwrap(), "");
    // Later than `lock` on a coarse clock too, or the record left below would
    // name the next write.
    std::thread::sleep(Duration::from_millis(20));

    // One that can't be recorded doesn't keep the lock from being taken, or
    // leave the earlier start time to be read as this holder's.
    write_start(&runtime, pid, own - 1, Some(lock));
    let start = runtime.dir().join("lock-start");
    fs::set_permissions(&start, fs::Permissions::from_mode(0o400)).unwrap();
    let _held = runtime.try_lock().unwrap().unwrap();
    assert_eq!(runtime.holder().unwrap(), holder(None));
}

/// A start time whose second line couldn't be written is cleared with the
/// lock all the same, so none is left behind once the run is over.
#[test]
fn a_half_recorded_start_time_is_cleared_with_the_lock() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let pid = std::process::id();
    let held = runtime
        .try_lock_with(|_| Err(io::Error::other("no time")))
        .unwrap()
        .unwrap();
    let own = process::start_time(pid).unwrap();
    assert_eq!(runtime.read_start().unwrap(), format!("{pid} {own}\n"));
    drop(held);
    assert_eq!(runtime.read_start().unwrap(), "");
}

/// Whoever reads while the lock changes hands gets the holder with its start
/// time or nobody, never a pid on its own.
#[test]
fn a_lock_changing_hands_never_reads_as_a_pid_alone() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let stop = Arc::new(AtomicBool::new(false));
    let readers: Vec<_> = (0..2)
        .map(|_| {
            let (runtime, stop) = (runtime.clone(), stop.clone());
            thread::spawn(move || {
                let mut found = 0;
                while !stop.load(Ordering::Relaxed) {
                    if let Some(holder) = runtime.holder().unwrap() {
                        assert_eq!(holder.pid, std::process::id());
                        assert!(holder.start_time.is_some(), "a pid without its start time");
                        found += 1;
                    }
                }
                found
            })
        })
        .collect();
    for _ in 0..3000 {
        assert!(runtime.try_lock().unwrap().is_some());
    }
    let _held = runtime.try_lock().unwrap().unwrap();
    thread::sleep(Duration::from_millis(100));
    stop.store(true, Ordering::Relaxed);
    for reader in readers {
        assert!(reader.join().unwrap() > 0);
    }
}

#[test]
fn state_round_trips() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    assert_eq!(runtime.read_state().unwrap(), None);

    let state = RunState {
        status: RunStatus::Stopped,
        mode: RunMode::Attached,
        program_exited_at: Some("2026-09-16T21:04:59Z".parse().unwrap()),
        ended_at: Some("2026-09-16T21:05:00Z".parse().unwrap()),
        exit_code: Some(0),
        requested_target: Some("notepad".to_owned()),
        args: vec!["-x".to_owned()],
        env: BTreeMap::from([("DXVK_HUD".to_owned(), "1".to_owned())]),
        prefix: None,
        boot_id: None,
        leader_start: None,
        ..run_state(RunStatus::Running)
    };
    runtime.write_state(&state).unwrap();
    assert_eq!(runtime.read_state().unwrap(), Some(state));
    assert_eq!(
        runtime.dir(),
        crate::test_dirs::home_state_dir(root.path()).join("notepad")
    );
}

#[test]
fn state_without_newer_fields_still_parses() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    fs::create_dir_all(runtime.dir()).unwrap();
    fs::write(
            runtime.dir().join("state.toml"),
            "status = \"exited\"\nmode = \"attached\"\ntarget = \"notepad\"\npid = 1\nstarted_at = \"2026-09-16T21:02:11Z\"\n",
        )
        .unwrap();
    let state = runtime.read_state().unwrap().unwrap();
    assert_eq!(state.status, RunStatus::Exited);
    assert_eq!(state.requested_target, None);
    assert_eq!(state.group, None);
}

/// `state.toml` files from before proxied runs read as the kind they
/// always were.
#[test]
fn older_state_files_keep_their_kind() {
    let base = "status = \"running\"\nmode = \"detached\"\ntarget = \"game\"\npid = 1\nstarted_at = \"2026-09-16T21:02:11Z\"\n";
    for (extra, kind) in [
        ("native = true\n", RunKind::Native),
        ("native = false\n", RunKind::Wine),
        ("", RunKind::Wine),
    ] {
        let root = tempfile::tempdir().unwrap();
        let runtime = runtime(root.path());
        fs::create_dir_all(runtime.dir()).unwrap();
        fs::write(runtime.dir().join("state.toml"), format!("{base}{extra}")).unwrap();
        let state = runtime.read_state().unwrap().unwrap();
        assert_eq!(state.kind(), kind, "{extra:?}");
        assert_eq!(state.launcher, None, "{extra:?}");
    }
}

#[test]
fn a_proxied_run_round_trips_its_launcher() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let state = RunState {
        launcher: Some(Launcher::Steam),
        ..run_state(RunStatus::Running)
    };
    runtime.write_state(&state).unwrap();
    let text = fs::read_to_string(runtime.dir().join("state.toml")).unwrap();
    assert!(text.contains("launcher = \"steam\""), "{text}");
    assert!(!text.contains("native"), "{text}");
    let read = runtime.read_state().unwrap().unwrap();
    assert_eq!(read.kind(), RunKind::Proxied(Launcher::Steam));
    assert_eq!(read, state);
}

/// A lost Steam supervisor releases the run while leaving Steam's live tree alone.
#[test]
fn a_lost_proxied_run_is_released_without_signaling() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut child = std::process::Command::new("sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = child.id();
    let mut run = run_state(RunStatus::Running);
    run.launcher = Some(Launcher::Steam);
    run.pid = pid;
    run.group = Some(pid);
    run.boot_id = process::boot_id();
    run.leader_start = process::start_time(pid);
    run.heartbeat_at = Some("2026-09-16T21:03:00Z".parse().unwrap());
    assert_eq!(run.group_ownership(), GroupOwnership::Owned);
    runtime.write_state(&run).unwrap();
    assert!(!runtime.is_running().unwrap());
    let stats_log = root.path().join("stats.jsonl");
    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(1), &stats_log)
        .unwrap();
    assert!(
        matches!(cleaned, LostRunCleanup::Gone { warning: None }),
        "{cleaned:?}"
    );
    assert_eq!(
        runtime.read_state().unwrap().unwrap().status,
        RunStatus::Stopped
    );
    assert_eq!(
        runtime.read_state().unwrap().unwrap().ended_at,
        run.heartbeat_at
    );
    assert!(runtime.read_state().unwrap().unwrap().lost);
    // Steam's own total is the playtime, so no session is logged for it.
    assert!(!stats_log.exists());
    let again = runtime
        .clean_up_lost_run(Duration::from_secs(1), &stats_log)
        .unwrap();
    assert!(matches!(again, LostRunCleanup::NotLost), "{again:?}");
    assert!(!stats_log.exists());
    assert!(child.try_wait().unwrap().is_none());
    assert!(runtime.try_lock().unwrap().is_some());
    runtime.check_quiet("game").unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(!stats_log.exists());
}

#[test]
fn a_starting_steam_run_keeps_the_legacy_running_status_on_disk() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut run = run_state(RunStatus::Running);
    run.launcher = Some(Launcher::Steam);
    run.starting();
    let lock = runtime.try_lock().unwrap().unwrap();
    runtime.write_state(&run).unwrap();
    let text = fs::read_to_string(runtime.state_path()).unwrap();
    assert!(text.contains("status = \"running\""), "{text}");
    assert!(text.contains("phase = \"starting\""), "{text}");
    assert_eq!(runtime.status().unwrap().state, State::Starting);
    drop(lock);
}

#[test]
fn overrides_round_trip_through_state() {
    let overrides = Overrides {
        target: Some("bridge".to_owned()),
        env: BTreeMap::from([("A".to_owned(), "1".to_owned())]),
        args: vec!["-nosplash".to_owned()],
    };
    let mut state = RunState::running(
        RunMode::Detached,
        "bridge".to_owned(),
        7,
        Some(7),
        &overrides,
    );
    assert_eq!(state.status, RunStatus::Running);
    let kept = state.overrides();
    assert_eq!(kept.target, overrides.target);
    assert_eq!(kept.env, overrides.env);
    assert_eq!(kept.args, overrides.args);

    state.program_exited(Some(3), true);
    assert!(state.program_exited_at.is_some());
    assert_eq!(state.exit_code, Some(3));
    assert_eq!(state.ended_at, None);
    state.finish(RunStatus::Failed);
    assert_eq!(state.status, RunStatus::Failed);
    assert!(state.ended_at.is_some());
}

#[test]
fn status_follows_lock_and_state() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let status = runtime.status().unwrap();
    assert_eq!(
        (status.state, status.run, status.lost),
        (State::Inactive, None, false)
    );

    for (recorded, state) in [
        (RunStatus::Exited, State::Exited),
        (RunStatus::Failed, State::Failed),
        (RunStatus::Stopped, State::Stopped),
    ] {
        runtime.write_state(&run_state(recorded)).unwrap();
        let status = runtime.status().unwrap();
        assert_eq!(status.state, state);
        assert!(!status.lost);
        assert_eq!(status.run.unwrap().status, recorded);
    }

    // A new run holds the lock before it writes its state.
    let lock = runtime.try_lock().unwrap().unwrap();
    let status = runtime.status().unwrap();
    assert_eq!((status.state, status.run), (State::Running, None));

    runtime.write_state(&run_state(RunStatus::Running)).unwrap();
    let status = runtime.status().unwrap();
    assert_eq!(status.state, State::Running);
    assert!(status.run.is_some());

    // The holder died without finishing its state.
    drop(lock);
    let status = runtime.status().unwrap();
    assert_eq!(status.state, State::Failed);
    assert!(status.lost);
    assert!(status.run.is_some());
}

#[test]
fn check_quiet_refuses_runs_lost_runs_and_unresolved_operations() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    runtime.check_quiet("notepad").unwrap();

    let lock = runtime.try_lock().unwrap().unwrap();
    assert!(matches!(
        runtime.check_quiet("notepad"),
        Err(Error::Running { .. })
    ));
    runtime.write_state(&run_state(RunStatus::Running)).unwrap();
    drop(lock);
    assert!(matches!(
        runtime.check_quiet("notepad"),
        Err(Error::LostRun(_))
    ));

    runtime.write_state(&run_state(RunStatus::Stopped)).unwrap();
    runtime
        .write_operation(&OperationState {
            operation: Operation::Install,
            program: "setup.exe".to_owned(),
            runner: Runner::fake("wine"),
            prefix: root.path().join("prefix"),
            pid: None,
            group: None,
            boot_id: None,
            leader_start: None,
            started_at: Timestamp::now(),
        })
        .unwrap();
    assert!(matches!(
        runtime.check_quiet("notepad"),
        Err(Error::Unresolved(_))
    ));
    runtime.clear_operation().unwrap();
    runtime.check_quiet("notepad").unwrap();

    // An unreadable state file cannot make the lost-run block disappear.
    fs::write(runtime.dir().join("state.toml"), "garbage [").unwrap();
    assert!(matches!(
        runtime.check_quiet("notepad"),
        Err(Error::LostRun(_))
    ));
    assert!(matches!(
        runtime.check_resolved("notepad"),
        Err(Error::LostRun(_))
    ));
    assert!(runtime.state_path().is_file());
}

#[test]
fn rotating_keeps_one_previous_log() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    writeln!(runtime.rotate_log().unwrap(), "first").unwrap();
    assert!(!runtime.previous_log_path().exists());
    writeln!(runtime.rotate_log().unwrap(), "second").unwrap();
    writeln!(runtime.rotate_log().unwrap(), "third").unwrap();
    assert_eq!(fs::read_to_string(runtime.log_path()).unwrap(), "third\n");
    assert_eq!(
        fs::read_to_string(runtime.previous_log_path()).unwrap(),
        "second\n"
    );
}

#[test]
fn exit_codes_follow_shell_convention() {
    assert_eq!(exit_code(ExitStatus::from_raw(3 << 8)), 3);
    assert_eq!(exit_code(ExitStatus::from_raw(9)), 137);
}

#[test]
fn a_lost_run_is_logged_exactly_once_even_across_a_failed_state_write() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut run = run_state(RunStatus::Running);
    run.native = true;
    // A boot id that never matches the current one, so ownership resolves
    // to `Gone` without touching any real process.
    run.boot_id = Some("an-earlier-boot".to_owned());
    run.leader_start = Some(1);
    run.heartbeat_at = Some("2026-09-16T21:03:00Z".parse().unwrap());
    runtime.write_state(&run).unwrap();
    let stats_log = root.path().join("stats.jsonl");

    // The runtime dir can't be written to, so the state write inside
    // cleanup fails before anything is appended.
    let dir = runtime.dir().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    let failed = runtime.clean_up_lost_run(Duration::from_secs(5), &stats_log);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(failed.is_err(), "{failed:?}");
    assert!(!stats_log.exists());
    assert_eq!(
        runtime.read_state().unwrap().unwrap().status,
        RunStatus::Running,
        "a failed write must not mark the run finished"
    );

    // A retry now succeeds, and logs the lost session exactly once.
    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(5), &stats_log)
        .unwrap();
    assert!(matches!(cleaned, LostRunCleanup::Gone { warning: None }));
    let log = fs::read_to_string(&stats_log).unwrap();
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(log.contains("\"end\":\"lost\""), "{log}");
    assert!(
        log.contains("\"ended_at\":\"2026-09-16T21:03:00Z\""),
        "{log}"
    );
}

/// A Steam run lost with a live started hook, both standing in as `sleep`.
fn lost_steam_run_with_hook(
    runtime: &Runtime,
    hook: &crate::test_script::KillOnDrop,
    boot_id: Option<String>,
) -> RunState {
    let mut run = run_state(RunStatus::Running);
    run.launcher = Some(Launcher::Steam);
    run.group = None;
    run.boot_id = boot_id;
    let identity = crate::process::Identity {
        group: hook.id(),
        boot_id: run.boot_id.clone().unwrap_or_default(),
        leader_start: process::start_time(hook.id()).unwrap(),
    };
    assert!(run.boot_id.is_none() || run.record_started(&identity));
    if run.boot_id.is_none() {
        run.started = Some(HookRecord {
            group: identity.group,
            leader_start: identity.leader_start,
        });
    }
    runtime.write_state(&run).unwrap();
    run
}

fn sleeping_group() -> crate::test_script::KillOnDrop {
    crate::test_script::KillOnDrop::group(
        std::process::Command::new("sleep")
            .arg("60")
            .process_group(0)
            .spawn()
            .unwrap(),
    )
}

#[test]
fn a_lost_runs_verified_hook_is_killed_and_its_record_cleared() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut hook = sleeping_group();
    lost_steam_run_with_hook(&runtime, &hook, process::boot_id());
    let lost = runtime
        .clean_up_lost(Duration::from_secs(1), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(lost.hook, HookCleanup::Killed);
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
    assert!(!hook.wait().unwrap().success());
    let state = runtime.read_state().unwrap().unwrap();
    assert_eq!(state.status, RunStatus::Stopped);
    assert_eq!(state.started, None);
}

#[test]
fn a_hook_recorded_before_a_reboot_reads_as_gone() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut hook = sleeping_group();
    lost_steam_run_with_hook(&runtime, &hook, Some("an-earlier-boot".to_owned()));
    let lost = runtime
        .clean_up_lost(Duration::from_secs(1), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(lost.hook, HookCleanup::Gone);
    assert_eq!(lost.hook.warning(), None);
    assert!(
        hook.try_wait().unwrap().is_none(),
        "a stranger was signaled"
    );
    assert_eq!(runtime.read_state().unwrap().unwrap().started, None);
}

#[test]
fn a_hook_without_a_boot_id_is_left_alone_with_a_warning_naming_it() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut hook = sleeping_group();
    lost_steam_run_with_hook(&runtime, &hook, None);
    let lost = runtime
        .clean_up_lost(Duration::from_secs(1), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(lost.hook, HookCleanup::Unverified { group: hook.id() });
    let warning = lost.hook.warning().unwrap();
    assert!(
        warning
            .to_string()
            .contains(&format!("process group {}", hook.id())),
        "{warning}"
    );
    assert!(hook.try_wait().unwrap().is_none());
    // Not unresolved: the run is released all the same.
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
    assert_eq!(runtime.read_state().unwrap().unwrap().started, None);
    runtime.check_quiet("game").unwrap();
}

#[test]
fn a_hook_warning_reaches_the_log_when_the_cleanup_fails() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut hook = sleeping_group();
    lost_steam_run_with_hook(&runtime, &hook, None);
    // The log is already there, so it can still be appended to once the
    // folder can't be written to, which fails the state write.
    drop(runtime.rotate_log().unwrap());
    drop(runtime.try_lock().unwrap());
    let dir = runtime.dir().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    let failed = runtime.clean_up_lost(Duration::from_secs(1), &root.path().join("stats.jsonl"));
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(failed.is_err(), "{failed:?}");
    let log = fs::read_to_string(runtime.log_path()).unwrap();
    assert!(
        log.contains(&format!(
            "wineo: warning: the started hook of the lost run (process group {})",
            hook.id()
        )),
        "{log}"
    );
    assert!(hook.try_wait().unwrap().is_none());
}

#[test]
fn a_live_runs_hook_is_never_touched_by_cleanup() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut hook = sleeping_group();
    let lock = runtime.try_lock().unwrap().unwrap();
    lost_steam_run_with_hook(&runtime, &hook, process::boot_id());
    let lost = runtime
        .clean_up_lost(Duration::from_secs(1), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(lost.run, LostRunCleanup::NotLost);
    assert_eq!(lost.hook, HookCleanup::None);
    assert!(hook.try_wait().unwrap().is_none());
    assert!(runtime.read_state().unwrap().unwrap().started.is_some());
    drop(lock);
}

#[test]
fn every_finish_clears_the_hook_record() {
    let identity = crate::process::Identity {
        group: 7,
        boot_id: "boot".to_owned(),
        leader_start: 9,
    };
    let mut run = run_state(RunStatus::Running);
    assert!(!run.record_started(&identity), "a run with no boot id");
    run.boot_id = Some("other".to_owned());
    assert!(!run.record_started(&identity), "another boot's hook");
    run.boot_id = Some("boot".to_owned());
    assert!(run.record_started(&identity));
    assert_eq!(run.started_identity(), Some(identity.clone()));
    let mut finished = run.clone();
    finished.finish(RunStatus::Exited);
    assert_eq!(finished.started, None);
    let at: Timestamp = "2026-09-16T21:04:00Z".parse().unwrap();
    run.finish_at(RunStatus::Stopped, at);
    assert_eq!(run.started, None);
    assert_eq!(run.ended_at, Some(at));
}

#[test]
fn a_hook_record_round_trips_and_is_absent_without_one() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let mut run = run_state(RunStatus::Running);
    runtime.write_state(&run).unwrap();
    let text = fs::read_to_string(runtime.state_path()).unwrap();
    assert!(!text.contains("started]"), "{text}");
    run.started = Some(HookRecord {
        group: 12,
        leader_start: 34,
    });
    runtime.write_state(&run).unwrap();
    assert_eq!(runtime.read_state().unwrap(), Some(run));
}

/// A group whose leader has just exited, unreaped as a dead supervisor's
/// leader is until something adopts it, with `member` still running in it.
/// The identity is read while the leader is live, as a run records it.
fn exited_leader_with(member: &str) -> (crate::test_script::KillOnDrop, crate::process::Identity) {
    let mut spawned = std::process::Command::new("sh")
        .args(["-c", &format!("{member} & read -r _")])
        .stdin(std::process::Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    let stdin = spawned.stdin.take().unwrap();
    let leader = crate::test_script::KillOnDrop::group(spawned);
    let identity = crate::process::Identity::of(leader.id()).unwrap();
    drop(stdin);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !process::leader_exited(leader.child()).unwrap() {
        assert!(Instant::now() < deadline, "the leader never exited");
        std::thread::sleep(Duration::from_millis(5));
    }
    (leader, identity)
}

/// A lost native run whose group is `identity`'s.
fn lost_native_run(runtime: &Runtime, identity: &crate::process::Identity) {
    let mut run = run_state(RunStatus::Running);
    run.native = true;
    run.pid = identity.group;
    run.group = Some(identity.group);
    run.boot_id = Some(identity.boot_id.clone());
    run.leader_start = Some(identity.leader_start);
    runtime.write_state(&run).unwrap();
}

/// A lost Steam run whose started hook is `identity`'s group.
fn lost_steam_run_with_hook_identity(runtime: &Runtime, identity: &crate::process::Identity) {
    let mut run = run_state(RunStatus::Running);
    run.launcher = Some(Launcher::Steam);
    run.group = None;
    run.boot_id = Some(identity.boot_id.clone());
    assert!(run.record_started(identity));
    runtime.write_state(&run).unwrap();
}

/// A lost game's group that its kill answered for, then read leaderless for
/// longer than the live stop's grace, settles within the cleanup's own
/// timeout. The kill is real; the wait's reads are given, so the group is
/// leaderless for as long as the test says.
#[test]
fn a_lost_game_left_leaderless_past_the_live_grace_settles_within_its_timeout() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let leader = crate::test_script::KillOnDrop::group(
        std::process::Command::new("sleep")
            .arg("60")
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let identity = crate::process::Identity::of(leader.id()).unwrap();
    lost_native_run(&runtime, &identity);
    let run = runtime.read_state().unwrap().unwrap();
    // Reaped once it dies, as whatever adopted it would.
    let reaper = std::thread::spawn(move || {
        let mut leader = leader;
        leader.wait().unwrap()
    });
    let waits = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = waits.clone();
    let late_reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let late = late_reads.clone();
    let cleaned = runtime
        .clean_up_lost_game_with(
            run,
            Duration::from_secs(10),
            &root.path().join("stats.jsonl"),
            move |identity, graces| {
                seen.lock().unwrap().push(identity.group);
                let first = std::sync::Mutex::new(None::<Instant>);
                runner::wait_for_owned_group_within(
                    identity.group,
                    graces,
                    || GroupOwnership::Unknown,
                    |_| panic!("the group never reads as owned"),
                    |_| {
                        let now = Instant::now();
                        let first = *first.lock().unwrap().get_or_insert(now);
                        let past = now - first >= Duration::from_millis(500);
                        late.fetch_add(usize::from(past), Ordering::SeqCst);
                        Some(past)
                    },
                )
            },
        )
        .unwrap();
    let status = reaper.join().unwrap();
    // The kill came before the wait, from the cleanup itself.
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(status.signal(), Some(9));
    assert_eq!(*waits.lock().unwrap(), [identity.group]);
    // The wait was still reading past the live grace, and settled there.
    assert_eq!(late_reads.load(Ordering::SeqCst), 1);
    assert_eq!(cleaned, LostRunCleanup::Killed { warning: None });
    assert_eq!(
        runtime.read_state().unwrap().unwrap().status,
        RunStatus::Stopped
    );
}

/// A lost hook's leader that exits as its kill comes leaves the wait to
/// find the group settled, which is a kill with nothing to warn about.
#[test]
fn a_lost_hook_whose_leader_exits_before_its_kill_settles_in_the_wait() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let (_leader, identity) = exited_leader_with("sleep 1");
    lost_steam_run_with_hook_identity(&runtime, &identity);
    let lost = runtime
        .clean_up_lost(Duration::from_secs(10), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(lost.hook, HookCleanup::Killed);
    assert_eq!(lost.hook.warning(), None);
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
}

/// The answer for a hook nothing was signaled in, in its exact words.
fn assert_left_alone(hook: &HookCleanup, group: u32) {
    assert_eq!(*hook, HookCleanup::Unverified { group });
    assert_eq!(
        hook.warning().unwrap(),
        format!(
            "the started hook of the lost run (process group {group}) could not be confirmed as wineo's, so it was left alone"
        )
    );
}

/// A lost hook's member still running when the wait runs out was never
/// signaled, as its shell had exited, so the warning says it was left alone,
/// and the run is released all the same.
#[test]
fn a_lost_hooks_member_that_outlives_the_wait_is_a_warning() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let (_leader, identity) = exited_leader_with("sleep 30");
    lost_steam_run_with_hook_identity(&runtime, &identity);
    let lost = runtime
        .clean_up_lost(Duration::from_millis(500), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_left_alone(&lost.hook, identity.group);
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
    assert_eq!(runtime.read_state().unwrap().unwrap().started, None);
}

/// A lost hook whose leader exited before its kill, and is then reaped with
/// a member still running, was never signaled and can't be told from a
/// stranger's any more: it's reported as unconfirmed well before the wait
/// runs out, never as something wineo stopped.
#[test]
fn a_lost_hook_whose_leader_goes_before_its_kill_is_left_unconfirmed() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let (leader, identity) = exited_leader_with("sleep 60");
    // By number, since what cleans the group up needs its leader unreaped.
    let member = crate::os::pids_maybe_in(identity.group)
        .unwrap()
        .into_iter()
        .find(|pid| {
            *pid != identity.group
                && matches!(
                    crate::os::read_stat(*pid),
                    crate::os::ProcRead::Found(stat) if stat.group == identity.group
                )
        })
        .expect("the member is running");
    struct Kill(u32);
    impl Drop for Kill {
        fn drop(&mut self) {
            let pid = rustix::process::Pid::from_raw(self.0 as i32).unwrap();
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        }
    }
    let _member = Kill(member);
    lost_steam_run_with_hook_identity(&runtime, &identity);
    let reaper = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        let mut leader = leader;
        leader.wait().unwrap();
    });
    let began = Instant::now();
    let lost = runtime
        .clean_up_lost(Duration::from_secs(30), &root.path().join("stats.jsonl"))
        .unwrap();
    let took = began.elapsed();
    reaper.join().unwrap();
    assert_eq!(
        lost.hook,
        HookCleanup::Unverified {
            group: identity.group
        }
    );
    assert!(took < Duration::from_secs(10), "{took:?}");
    assert!(process::start_time(member).is_some(), "it was signaled");
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
}

/// The wait on a group the kill never reached, with its reads given: one
/// that goes by itself in a moment has nothing to warn about, and one that
/// loses its leader and stays, or can't be read, is unconfirmed soon.
#[test]
fn an_unsignaled_hooks_wait_ends_soon_once_nothing_proves_the_group() {
    let bound = Duration::from_secs(30);
    let began = Instant::now();
    let unverified = HookCleanup::Unverified { group: 7 };
    for settled in [Some(false), None] {
        let reads = std::cell::Cell::new(0);
        let leader_goes = || {
            reads.set(reads.get() + 1);
            if reads.get() < 3 {
                GroupOwnership::Owned
            } else {
                GroupOwnership::Unknown
            }
        };
        let left = settle_unsignaled_hook(7, bound, leader_goes, |_| Some(true), |_| settled);
        assert_eq!(left, unverified, "{settled:?}");
    }
    assert!(began.elapsed() < Duration::from_secs(10));

    let reads = std::cell::Cell::new(0);
    let goes = settle_unsignaled_hook(
        7,
        bound,
        || GroupOwnership::Unknown,
        |_| Some(true),
        |_| {
            reads.set(reads.get() + 1);
            // A second read comes even when a busy machine stalls past the
            // grace. A third would have to start within it.
            Some(reads.get() > 1)
        },
    );
    assert_eq!(goes, HookCleanup::Killed);
}

/// A shell that's dead but not reaped still leads the group, and that
/// doesn't keep the cleanup waiting out its whole bound for a member nothing
/// was sent to.
#[test]
fn an_unsignaled_hook_with_an_unreaped_shell_is_left_alone_soon() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let (_leader, identity) = exited_leader_with("sleep 60");
    lost_steam_run_with_hook_identity(&runtime, &identity);
    let began = Instant::now();
    let lost = runtime
        .clean_up_lost(Duration::from_secs(40), &root.path().join("stats.jsonl"))
        .unwrap();
    let took = began.elapsed();
    assert_left_alone(&lost.hook, identity.group);
    assert!(took < Duration::from_secs(20), "{took:?}");
    assert_eq!(
        process::group_has_live_members(identity.group),
        Some(true),
        "it was signaled"
    );
}

/// A kill that lost its proof partway, or failed, after it had signaled
/// something never says the hook was left alone, and one that signaled
/// nothing never says wineo stopped it.
#[test]
fn a_hook_is_only_left_alone_when_nothing_was_signaled() {
    let settle = |answer, signaled, bound, live| {
        settle_hook_kill(
            7,
            answer,
            signaled,
            Duration::from_millis(bound),
            || GroupOwnership::Owned,
            |_| live,
            |_| live.map(|live: bool| !live),
        )
    };
    let failed = || Err(io::Error::from(io::ErrorKind::PermissionDenied));
    let left = HookCleanup::Unverified { group: 7 };
    for answer in [|| Ok(GroupOwnership::Unknown), failed] {
        for (bound, live, signaled) in [
            (300, Some(true), HookCleanup::Outlived),
            (300, Some(false), HookCleanup::Killed),
            (300, None, HookCleanup::Unconfirmed),
            (0, Some(true), HookCleanup::Unconfirmed),
        ] {
            assert_eq!(settle(answer(), true, bound, live), signaled, "{bound}");
        }
        for (bound, live) in [(300, Some(true)), (300, None), (0, Some(true))] {
            assert_eq!(settle(answer(), false, bound, live), left, "{bound}");
        }
    }
    let owned = || Ok(GroupOwnership::Owned);
    assert_eq!(settle(owned(), false, 300, Some(true)), left);
    assert_eq!(settle(owned(), true, 0, Some(true)), HookCleanup::Killed);
    assert_eq!(
        HookCleanup::Unconfirmed.warning().unwrap(),
        "the started hook's processes could not be confirmed stopped"
    );
}

/// The hook's wait, with its reads given: a leaderless group that settles
/// after the live grace is a kill, members live at the bound are a warning,
/// and a group that can't be read at all stays unverified.
#[test]
fn a_lost_hooks_wait_rides_out_its_bound_and_tells_what_it_found() {
    let leaderless = || GroupOwnership::Unknown;
    let began = Instant::now();
    let settles_late = move |_| Some(began.elapsed() >= Duration::from_millis(500));
    let killed = settle_lost_hook(
        7,
        Duration::from_secs(5),
        leaderless,
        |_| Some(true),
        settles_late,
    );
    assert_eq!(killed, HookCleanup::Killed);

    // Reads that say nothing for longer than the live stop's grace.
    let began = Instant::now();
    let readable_late = move |_| (began.elapsed() >= Duration::from_millis(1500)).then_some(true);
    let killed = settle_lost_hook(
        7,
        Duration::from_secs(5),
        leaderless,
        |_| Some(true),
        readable_late,
    );
    assert_eq!(killed, HookCleanup::Killed);

    let outlived = settle_lost_hook(
        7,
        Duration::from_millis(300),
        leaderless,
        |_| Some(true),
        |_| Some(false),
    );
    assert_eq!(outlived, HookCleanup::Outlived);

    let unreadable = settle_lost_hook(
        7,
        Duration::from_millis(300),
        leaderless,
        |_| None,
        |_| None,
    );
    assert_eq!(unreadable, HookCleanup::Unverified { group: 7 });
}

/// The hook's wait runs on the cleanup's own thread and ends at its bound,
/// so nothing goes on reading the group once the cleanup has returned: a
/// group that stays owned with a live member would have kept a worker
/// thread polling for good.
#[test]
fn a_lost_hooks_wait_reads_only_on_the_cleanups_thread_and_stops_at_its_bound() {
    let caller = std::thread::current().id();
    let reads = std::cell::Cell::new(0);
    let elsewhere = std::cell::Cell::new(0);
    let count = || {
        reads.set(reads.get() + 1);
        if std::thread::current().id() != caller {
            elsewhere.set(elsewhere.get() + 1);
        }
    };
    let owned = || {
        count();
        GroupOwnership::Owned
    };
    let live = |_| {
        count();
        Some(true)
    };
    let cleaned = settle_lost_hook(7, Duration::from_millis(300), owned, live, |_| {
        count();
        Some(false)
    });
    assert_eq!(cleaned, HookCleanup::Outlived);
    assert!(reads.get() > 0);
    assert_eq!(elsewhere.get(), 0);
}

/// A wait whose bound has already run out reads nothing, so one given the
/// cleanup's deadline can't outlive it on a thread of its own either.
#[test]
fn a_lost_wait_past_its_bound_reads_nothing() {
    let graces = runner::Graces::lost(Duration::ZERO);
    let reads = std::cell::Cell::new(0);
    let waited = runner::wait_for_owned_group_within(
        7,
        graces,
        || {
            reads.set(reads.get() + 1);
            GroupOwnership::Owned
        },
        |_| Some(true),
        |_| Some(false),
    );
    assert!(waited.is_err(), "{waited:?}");
    assert_eq!(reads.get(), 0);
}

/// `status` cleans up a lost Steam run with no time to wait, which leaves
/// the hook as it did before the wait: a kill that couldn't be confirmed
/// is unverified, never a member found still running.
#[test]
fn a_zero_bound_leaves_the_hook_as_before_the_wait() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let (_leader, identity) = exited_leader_with("sleep 30");
    lost_steam_run_with_hook_identity(&runtime, &identity);
    let lost = runtime
        .clean_up_lost(Duration::ZERO, &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(
        lost.hook,
        HookCleanup::Unverified {
            group: identity.group
        }
    );
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
}

/// The started_hook tests' game, looping short children, so it forks every
/// 100 ms right up to its kill.
const LOOPING: &str = ": >go; i=0; while [ \"$i\" -lt 600 ]; do sleep 0.1; i=$((i + 1)); done";

/// Starts `LOOPING` leading its own group, working in `folder`, and waits
/// until it runs. A reaper thread reaps it the moment it dies, as whatever
/// adopts a dead supervisor's children would, which can leave its group
/// leaderless while a member is still exiting.
fn looping_group(folder: &Path) -> (crate::process::Identity, std::thread::JoinHandle<()>) {
    fs::create_dir_all(folder).unwrap();
    let leader = crate::test_script::KillOnDrop::group(
        std::process::Command::new("sh")
            .args(["-c", LOOPING])
            .current_dir(folder)
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !folder.join("go").exists() {
        assert!(Instant::now() < deadline, "the script never started");
        std::thread::sleep(Duration::from_millis(1));
    }
    let identity = crate::process::Identity::of(leader.id()).unwrap();
    let reaper = std::thread::spawn(move || {
        let mut leader = leader;
        let _ = leader.wait();
    });
    (identity, reaper)
}

/// Whether `identity`'s leader is gone while its group is still there,
/// which sends a lost cleanup's wait through its leaderless grace.
fn leaderless(identity: &crate::process::Identity) -> bool {
    process::start_time(identity.group) != Some(identity.leader_start)
        && process::group_exists(identity.group) == Some(true)
}

/// Lost runs whose game and started hook both loop short children, cleaned
/// up round after round under pid churn, as the started_hook tests' lost
/// runs are. Every round must clean up both with nothing left. A round
/// qualifies when a look during the cleanup found either group leaderless and
/// still there, which sends the wait through its leaderless grace; no
/// qualifying round fails, since nothing was tested then.
#[test]
fn lost_runs_looping_short_children_under_pid_churn_are_cleaned_up() {
    const WANTED: usize = 15;
    const MAX_ROUNDS: usize = 40;
    let churning = Arc::new(AtomicBool::new(true));
    let burners: Vec<_> = (0..2)
        .map(|_| {
            let churning = churning.clone();
            std::thread::spawn(move || {
                let end = Instant::now() + Duration::from_secs(120);
                while churning.load(Ordering::SeqCst) && Instant::now() < end {
                    let _ = std::process::Command::new("true").status();
                }
            })
        })
        .collect();
    let started = Instant::now();
    // Rounds where a look also found a leaderless member still live, the
    // shape the live grace was too short for on a loaded Mac.
    let (mut rounds, mut qualifying, mut live_left) = (0, 0, 0);
    let mut failed = Vec::new();
    while qualifying < WANTED && rounds < MAX_ROUNDS && started.elapsed() < Duration::from_secs(60)
    {
        rounds += 1;
        let root = crate::test_script::tempdir();
        let runtime = runtime(&root.path().join("home"));
        let (game, game_reaper) = looping_group(&root.path().join("game"));
        let (hook, hook_reaper) = looping_group(&root.path().join("hook"));
        lost_native_run(&runtime, &game);
        let mut run = runtime.read_state().unwrap().unwrap();
        assert!(run.record_started(&hook));
        runtime.write_state(&run).unwrap();

        let looking = Arc::new(AtomicBool::new(true));
        let sampler = {
            let (looking, game, hook) = (looking.clone(), game.clone(), hook.clone());
            std::thread::spawn(move || {
                let (mut seen, mut live) = (false, false);
                while looking.load(Ordering::SeqCst) {
                    for identity in [&game, &hook] {
                        if leaderless(identity) {
                            seen = true;
                            live |= process::group_has_live_members(identity.group) == Some(true);
                        }
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                (seen, live)
            })
        };
        let cleaned =
            runtime.clean_up_lost(Duration::from_secs(10), &root.path().join("stats.jsonl"));
        looking.store(false, Ordering::SeqCst);
        let (seen, live) = sampler.join().unwrap();
        let left = crate::test_script::processes_in(root.path());
        for &pid in &left {
            crate::test_script::kill_owned(root.path(), pid);
        }
        let _ = game_reaper.join();
        let _ = hook_reaper.join();
        let ok = matches!(
            &cleaned,
            Ok(LostRun {
                run: LostRunCleanup::Killed { warning: None },
                hook: HookCleanup::Killed,
            })
        ) && left.is_empty();
        if !ok {
            failed.push(format!("round {rounds}: {cleaned:?}, left {left:?}"));
        }
        qualifying += usize::from(seen);
        live_left += usize::from(live);
    }
    churning.store(false, Ordering::SeqCst);
    for burner in burners {
        let _ = burner.join();
    }
    assert!(
        failed.is_empty(),
        "{} of {rounds} rounds failed ({qualifying} qualifying): {failed:#?}",
        failed.len()
    );
    assert!(
        qualifying > 0,
        "none of {rounds} rounds qualified in {:?}",
        started.elapsed()
    );
    if qualifying < WANTED {
        eprintln!(
            "inconclusive: only {qualifying} of {rounds} rounds qualified in {:?}",
            started.elapsed()
        );
    } else {
        eprintln!("{rounds} rounds cleaned up, {qualifying} of them qualifying");
    }
    eprintln!("{live_left} rounds found a leaderless member still live");
}

/// A fake CrossOver app and an arm64 bottle under `root`, for lost runs
/// and the installer's cleanup.
pub(crate) struct Bottle {
    root: PathBuf,
    pub(crate) runner: crate::runner::Runner,
    pub(crate) bottle: PathBuf,
}

impl Bottle {
    pub(crate) fn new(root: &Path) -> Self {
        let app = root.join("CrossOver.app");
        crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
        let runner = crate::crossover::check_app(crate::crossover::CROSSOVER, &app).unwrap();
        let bottle = root.join("bottle");
        let created = crate::crossover::bottle::create_command(&runner, &bottle, "game")
            .unwrap()
            .stdin(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(created.success());
        Self {
            root: root.to_owned(),
            runner,
            bottle,
        }
    }

    /// Starts a launcher that leaves a child running in the bottle, for 30
    /// seconds at most, and exits. Returns the wrapper, leading its own
    /// group as a run's does, once it has exited, unreaped, and the identity
    /// it had while it lived.
    pub(crate) fn hand_off(&self) -> (crate::test_script::KillOnDrop, crate::process::Identity) {
        let handed = self.hand_off_for(300);
        assert!(self.busy(), "the launcher's child isn't in the bottle");
        handed
    }

    /// `hand_off`, with a child that runs `tenths` tenths of a second.
    pub(crate) fn hand_off_for(
        &self,
        tenths: u32,
    ) -> (crate::test_script::KillOnDrop, crate::process::Identity) {
        let launcher = self.root.join("launcher.exe");
        crate::test_script::write_script(
            &launcher,
            format!(
                "#!/bin/sh\nsh -c 'i=0; while [ \"$i\" -lt {tenths} ]; do sleep 0.1; i=$((i + 1)); done' &\nread -r _ <\"$0.go\"\n"
            ),
        );
        // The launcher waits on a FIFO, so the wrapper's identity is read
        // while it lives.
        let go = self.root.join("launcher.exe.go");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&go)
                .status()
                .unwrap()
                .success()
        );
        let mut command = self
            .runner
            .crossover_command(&self.bottle, "x=d", None, Some(&self.root))
            .unwrap();
        command
            .arg(crate::crossover::windows_path(launcher.to_str().unwrap()))
            .stdin(std::process::Stdio::null())
            .process_group(0);
        let mut wrapper = crate::test_script::KillOnDrop::group(command.spawn().unwrap());
        let identity = crate::process::Identity::of(wrapper.id()).unwrap();
        // Opened without blocking, so a wrapper that never starts the
        // launcher fails the test instead of hanging it.
        let deadline = Instant::now() + Duration::from_secs(10);
        let fd = loop {
            match rustix::fs::open(
                &go,
                rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::NONBLOCK,
                rustix::fs::Mode::empty(),
            ) {
                Ok(fd) => break fd,
                Err(rustix::io::Errno::NXIO) => {
                    assert!(
                        wrapper.try_wait().unwrap().is_none(),
                        "the wrapper ended before the launcher started"
                    );
                    assert!(Instant::now() < deadline, "the launcher never started");
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => panic!("{}: {err}", go.display()),
            }
        };
        std::io::Write::write_all(&mut std::fs::File::from(fd), b"go\n").unwrap();
        while !process::leader_exited(wrapper.child()).unwrap() {
            assert!(Instant::now() < deadline, "the wrapper never returned");
            std::thread::sleep(Duration::from_millis(10));
        }
        (wrapper, identity)
    }

    /// Waits for the bottle to have nothing left running.
    pub(crate) fn wait_idle(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.busy() {
            assert!(Instant::now() < deadline, "the bottle never went idle");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Makes `-k0` unable to tell whether the bottle runs anything.
    pub(crate) fn unclear(&self) {
        std::fs::write(self.bottle.join("fake-k0-unclear"), "").unwrap();
        assert!(crate::crossover::bottle::in_use(&self.runner, &self.bottle).is_err());
    }

    fn clear(&self) {
        let _ = std::fs::remove_file(self.bottle.join("fake-k0-unclear"));
    }

    pub(crate) fn busy(&self) -> bool {
        crate::crossover::bottle::in_use(&self.runner, &self.bottle).unwrap()
    }

    /// The `wineserver-arm64` calls so far, `-k0` probes left out.
    pub(crate) fn server_calls(&self) -> Vec<String> {
        std::fs::read_to_string(
            self.root.join(
                "CrossOver.app/Contents/SharedSupport/CrossOver/bin/fake-wineserver-arm64.log",
            ),
        )
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.starts_with("-k0 "))
        .map(str::to_owned)
        .collect()
    }

    /// A run of this bottle that wineo lost, recorded as `identity`.
    fn lose(&self, runtime: &Runtime, identity: &crate::process::Identity) {
        let mut run = run_state(RunStatus::Running);
        run.runner = Some(self.runner.clone());
        run.prefix = Some(self.bottle.clone());
        run.pid = identity.group;
        run.group = Some(identity.group);
        run.boot_id = Some(identity.boot_id.clone());
        run.leader_start = Some(identity.leader_start);
        runtime.write_state(&run).unwrap();
    }

    /// Nothing the bottle ran is left, and its record is gone.
    pub(crate) fn assert_empty(&self) {
        self.clear();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let left = crate::test_script::processes_in(&self.root);
            if left.is_empty() {
                break;
            }
            assert!(Instant::now() < deadline, "still running: {left:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!self.busy());
        assert!(!self.bottle.join("fake-pids").exists());
    }
}

impl Drop for Bottle {
    /// The bottle's wineserver kills each recorded program's whole group,
    /// which a kill by recorded pid would miss.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.bottle.join("fake-k0-unclear"));
        let _ = self.runner.kill(&self.bottle, None);
        crate::test_script::kill_fake_programs(&self.root);
    }
}

fn lost_lines(stats_log: &Path) -> usize {
    std::fs::read_to_string(stats_log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("\"end\":\"lost\""))
        .count()
}

/// A lost CrossOver run whose wrapper is gone while what its launcher
/// started runs on detached in the bottle: the bottle's wineserver ends it,
/// the cleanup says it killed something, since `-k0` found the bottle busy,
/// and the run is finished as lost, once.
#[test]
fn a_lost_crossover_run_whose_wrapper_is_gone_is_ended_through_its_bottle() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, identity) = bottle.hand_off();
    wrapper.wait().unwrap();
    assert_eq!(identity.ownership(), process::GroupOwnership::Gone);
    bottle.lose(&runtime, &identity);

    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(10), &stats_log)
        .unwrap();
    assert_eq!(cleaned, LostRunCleanup::Killed { warning: None });
    assert!(
        bottle
            .server_calls()
            .iter()
            .any(|call| call.starts_with("-k ")),
        "{:?}",
        bottle.server_calls()
    );
    assert_eq!(
        runtime.read_state().unwrap().unwrap().status,
        RunStatus::Stopped
    );
    assert_eq!(lost_lines(&stats_log), 1);
    // Done once: a second cleanup finds nothing lost.
    assert_eq!(
        runtime
            .clean_up_lost_run(Duration::from_secs(10), &stats_log)
            .unwrap(),
        LostRunCleanup::NotLost
    );
    assert_eq!(lost_lines(&stats_log), 1);
    drop(wrapper);
    bottle.assert_empty();
}

/// The same with the wrapper an unreaped zombie, as a supervisor holds a
/// run's leader: the group is still the run's, so it's killed, and the
/// bottle's wineserver ends the program.
#[test]
fn a_lost_crossover_run_whose_wrapper_is_a_held_zombie_is_killed_through_its_bottle() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, identity) = bottle.hand_off();
    assert_eq!(identity.ownership(), process::GroupOwnership::Owned);
    bottle.lose(&runtime, &identity);

    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(10), &stats_log)
        .unwrap();
    assert_eq!(cleaned, LostRunCleanup::Killed { warning: None });
    assert!(
        bottle
            .server_calls()
            .iter()
            .any(|call| call.starts_with("-k ")),
        "{:?}",
        bottle.server_calls()
    );
    assert_eq!(lost_lines(&stats_log), 1);
    wrapper.wait().unwrap();
    bottle.assert_empty();
}

/// A recorded wrapper whose number another process took since reads as
/// gone: that process is never signalled, and the bottle is still ended
/// through its wineserver, which only its own programs share.
#[test]
fn a_lost_crossover_runs_reused_number_is_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, _) = bottle.hand_off();
    wrapper.wait().unwrap();
    // Leads its own group, as a reused number would, but started after the
    // run did.
    let mut stranger = sleeping_group();
    let mut identity = process::Identity::of(stranger.id()).unwrap();
    identity.leader_start -= 100;
    assert_eq!(identity.ownership(), process::GroupOwnership::Gone);
    bottle.lose(&runtime, &identity);

    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(10), &stats_log)
        .unwrap();
    assert_eq!(cleaned, LostRunCleanup::Killed { warning: None });
    assert!(
        stranger.try_wait().unwrap().is_none(),
        "the stranger was signalled"
    );
    assert_eq!(lost_lines(&stats_log), 1);
    drop(stranger);
    drop(wrapper);
    bottle.assert_empty();
}

/// A lost CrossOver run whose ownership can't be told is left unresolved,
/// and its bottle's wineserver is never told to kill anything.
#[test]
fn a_lost_crossover_run_of_unknown_ownership_never_runs_wineserver() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, identity) = bottle.hand_off();
    wrapper.wait().unwrap();
    bottle.lose(&runtime, &identity);
    // No boot id, so nothing proves the group was the run's.
    let mut run = runtime.read_state().unwrap().unwrap();
    run.boot_id = None;
    runtime.write_state(&run).unwrap();

    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(10), &stats_log)
        .unwrap();
    assert!(
        matches!(cleaned, LostRunCleanup::Unresolved { .. }),
        "{cleaned:?}"
    );
    assert_eq!(bottle.server_calls(), Vec::<String>::new());
    assert!(bottle.busy());
    assert!(runtime.status().unwrap().lost);
    assert_eq!(lost_lines(&stats_log), 0);
    drop(wrapper);
}

/// A lost CrossOver run's started hook whose member outlives the wait gets
/// the same left alone warning as on Wine, and the game is still ended through the
/// bottle.
#[test]
fn a_lost_crossover_runs_hook_that_outlives_the_wait_is_a_warning() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, identity) = bottle.hand_off();
    wrapper.wait().unwrap();
    bottle.lose(&runtime, &identity);
    let (_hook, hook) = exited_leader_with("sleep 30");
    let mut run = runtime.read_state().unwrap().unwrap();
    assert!(run.record_started(&hook));
    runtime.write_state(&run).unwrap();

    let lost = runtime
        .clean_up_lost(Duration::from_millis(500), &stats_log)
        .unwrap();
    assert_left_alone(&lost.hook, hook.group);
    assert_eq!(lost.run, LostRunCleanup::Killed { warning: None });
    assert_eq!(lost_lines(&stats_log), 1);
    drop(wrapper);
    bottle.assert_empty();
}

/// A lost CrossOver run whose wrapper is gone and whose bottle is idle by
/// the time it's cleaned up reads as already exited, as on Wine.
#[test]
fn a_lost_crossover_run_with_an_idle_bottle_had_already_exited() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, identity) = bottle.hand_off_for(1);
    wrapper.wait().unwrap();
    bottle.wait_idle();
    bottle.lose(&runtime, &identity);

    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(10), &stats_log)
        .unwrap();
    assert_eq!(cleaned, LostRunCleanup::Gone { warning: None });
    assert_eq!(lost_lines(&stats_log), 1);
    drop(wrapper);
    bottle.assert_empty();
}

/// When `-k0` can't tell, the bottle's wineserver still ends it, and the
/// cleanup says it killed something rather than claim it had exited.
#[test]
fn a_lost_crossover_run_whose_bottle_cant_be_told_is_killed() {
    let root = tempfile::tempdir().unwrap();
    let bottle = Bottle::new(root.path());
    let runtime = runtime(root.path());
    let stats_log = root.path().join("stats.jsonl");
    let (mut wrapper, identity) = bottle.hand_off();
    wrapper.wait().unwrap();
    bottle.lose(&runtime, &identity);
    bottle.unclear();

    let cleaned = runtime
        .clean_up_lost_run(Duration::from_secs(10), &stats_log)
        .unwrap();
    assert_eq!(cleaned, LostRunCleanup::Killed { warning: None });
    assert!(
        bottle
            .server_calls()
            .iter()
            .any(|call| call.starts_with("-k ")),
        "{:?}",
        bottle.server_calls()
    );
    assert_eq!(lost_lines(&stats_log), 1);
    drop(wrapper);
    bottle.assert_empty();
}
