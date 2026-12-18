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
        warning.contains(&format!("process group {}", hook.id())),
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

/// A lost hook's member still running when the wait runs out gets the live
/// stop's warning, and the run is released all the same.
#[test]
fn a_lost_hooks_member_that_outlives_the_wait_is_a_warning() {
    let root = tempfile::tempdir().unwrap();
    let runtime = runtime(root.path());
    let (_leader, identity) = exited_leader_with("sleep 30");
    lost_steam_run_with_hook_identity(&runtime, &identity);
    let lost = runtime
        .clean_up_lost(Duration::from_millis(500), &root.path().join("stats.jsonl"))
        .unwrap();
    assert_eq!(lost.hook, HookCleanup::Outlived);
    assert_eq!(
        lost.hook.warning().as_deref(),
        Some("the started hook's processes were still running after wineo stopped them")
    );
    assert_eq!(lost.run, LostRunCleanup::Gone { warning: None });
    assert_eq!(runtime.read_state().unwrap().unwrap().started, None);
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
