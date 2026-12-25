use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use super::*;
use crate::operation::{Locks, Operation};
use crate::process::GroupOwnership;
use rustix::process::Pid;

const POLL: Duration = Duration::from_millis(20);

fn paths(root: &Path, portable: bool) -> Paths {
    Paths::select(
        |key| (key == "HOME").then(|| root.as_os_str().to_owned()),
        portable.then_some(root),
    )
    .unwrap()
}

fn context<'a>(wine: Option<(&'a Runner, &'a Path)>, hook: Hook) -> Context<'a> {
    Context {
        steam: None,
        environment: "hades",
        target: "editor",
        exe: "C:\\Games\\Hades.exe",
        wine,
        hook,
    }
}

fn variables(paths: &Paths, context: &Context<'_>) -> BTreeMap<String, String> {
    let mut command = Command::new("sh");
    // Seed this command rather than mutating shared process environment.
    for name in VARIABLES.into_iter().chain([PORTABLE_VAR]) {
        command.env(name, "stale");
    }
    command.env("HOOK_INHERITED", "kept");
    configure(&mut command, paths, context, "env");
    let output = command.output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

#[test]
fn hooks_before_variables_for_wine_proton_and_native() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let wine = Runner::fake("wine");
    let proton = Runner::fake_proton("proton");
    let prefix = root.path().join("prefix");
    for (runner, expected) in [
        (Some(&wine), Some(prefix.clone())),
        (Some(&proton), Some(prefix.join("pfx"))),
        (None, None),
    ] {
        let context = context(
            runner.map(|runner| (runner, prefix.as_path())),
            Hook::Before,
        );
        let vars = variables(&paths, &context);
        assert_eq!(vars["WINEO_ENVIRONMENT"], "hades");
        assert_eq!(vars["WINEO_TARGET"], "editor");
        assert_eq!(vars["WINEO_EXE"], context.exe);
        assert_eq!(vars["WINEO_HOOK"], "before");
        assert_eq!(vars["HOOK_INHERITED"], "kept");
        assert_eq!(
            vars.get("WINEO_PREFIX"),
            expected
                .as_ref()
                .map(|path| path.to_str().unwrap().to_owned())
                .as_ref()
        );
        for key in [
            "WINEPREFIX",
            "WINEO_END",
            "WINEO_EXIT_CODE",
            "WINEO_SECONDS",
            PORTABLE_VAR,
        ] {
            assert!(!vars.contains_key(key), "{key}");
        }
    }
}

#[test]
fn hooks_after_variables_and_portable_root() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), true);
    for (end, exit_code) in [
        (End::Exited, Some(0)),
        (End::Failed, Some(7)),
        (End::Stopped, None),
    ] {
        let context = context(
            None,
            Hook::After(Ending {
                end,
                exit_code,
                seconds: 42,
            }),
        );
        let vars = variables(&paths, &context);
        assert_eq!(vars["WINEO_HOOK"], "after");
        assert_eq!(vars["WINEO_END"], end.as_str());
        assert_eq!(
            vars["WINEO_EXIT_CODE"],
            exit_code.map(|code| code.to_string()).unwrap_or_default()
        );
        assert_eq!(vars["WINEO_SECONDS"], "42");
        assert_eq!(
            vars[PORTABLE_VAR],
            paths.portable_root().unwrap().to_str().unwrap()
        );
        assert!(!vars.contains_key("WINEO_PREFIX"));
        assert!(!vars.contains_key("WINEPREFIX"));
    }
}

#[test]
fn hooks_run_in_home_capture_output_and_report_nonzero_exit() {
    // Canonical, since `pwd` prints macOS's /private/var for /var.
    let root = crate::test_script::tempdir();
    let paths = paths(root.path(), false);
    let locks = Locks::new(&paths);
    let guard = locks
        .acquire(Operation::Hook(Phase::Before), "hades", &[])
        .unwrap();
    let output = root.path().join("output");
    let outcome = run(
        "pwd; echo stderr >&2; read line || echo stdin-null; exit 7",
        &paths,
        &context(None, Hook::Before),
        &guard,
        &Token::new(),
        Duration::from_secs(1),
        Output::File(File::create(&output).unwrap()),
    )
    .unwrap();
    let Outcome::Finished(status) = outcome else {
        panic!("hook was canceled");
    };
    assert_eq!(status.code(), Some(7));
    assert_eq!(
        fs::read_to_string(output).unwrap(),
        format!("{}\nstderr\nstdin-null\n", paths.home().display())
    );
    assert!(locks.hook_group("hades").unwrap().is_none());
}

fn wait_ready(root: &Path, locks: &Locks) -> Identity {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if root.join("ready").exists()
            && let Some((phase, running)) = locks.hook_group("hades").unwrap()
        {
            assert_eq!(phase, Phase::Before);
            return running;
        }
        assert!(Instant::now() < deadline, "hook never became ready");
        thread::sleep(POLL);
    }
}

fn interrupted(
    text: &str,
    timeout: Duration,
    stop: impl FnOnce(&Token, &Identity),
) -> (ExitStatus, Duration) {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let paths = paths(root.path(), false);
    let locks = Locks::new(&paths);
    let token = Token::new();
    let task = {
        let (root, paths, locks, token, text) = (
            root.clone(),
            paths.clone(),
            locks.clone(),
            token.clone(),
            text.to_owned(),
        );
        thread::spawn(move || {
            let _root = root;
            let guard = locks
                .acquire(Operation::Hook(Phase::Before), "hades", &[])
                .unwrap();
            run(
                &text,
                &paths,
                &context(None, Hook::Before),
                &guard,
                &token,
                timeout,
                Output::Inherit,
            )
            .unwrap()
        })
    };
    let running = wait_ready(root.path(), &locks);
    assert_eq!(running.ownership(), GroupOwnership::Owned);
    let started = Instant::now();
    stop(&token, &running);
    let outcome = join_with_watchdog(task, &running);
    let status = match outcome {
        Outcome::Canceled(status) => {
            assert!(token.is_canceled());
            status
        }
        Outcome::Finished(status) => {
            assert!(!token.is_canceled());
            status
        }
    };
    let elapsed = started.elapsed();
    assert_eq!(process::group_has_live_members(running.group), Some(false));
    assert!(locks.hook_group("hades").unwrap().is_none());
    (status, elapsed)
}

fn join_with_watchdog<T>(task: thread::JoinHandle<T>, running: &Identity) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !task.is_finished() {
        if Instant::now() >= deadline {
            let _ = running.kill_now();
            panic!("hook worker did not finish within five seconds");
        }
        thread::sleep(POLL);
    }
    task.join().unwrap()
}

#[test]
fn hooks_cancel_kills_background_sleep() {
    interrupted(
        "sleep 60 & echo ready > ready; wait",
        Duration::from_secs(1),
        |token, _| token.cancel(),
    );
}

#[test]
fn hooks_cancel_escalates_after_timeout_for_term_trap() {
    let timeout = Duration::from_millis(200);
    let (status, elapsed) = interrupted(
        "trap '' TERM; sleep 60 & echo ready > ready; wait",
        timeout,
        |token, _| token.cancel(),
    );
    assert_eq!(status.signal(), Some(9));
    assert!(elapsed >= timeout);
    assert!(elapsed < Duration::from_secs(5));
}

#[test]
fn hooks_cancel_keeps_identity_when_leader_exits_before_child() {
    interrupted(
        "trap 'exit 0' TERM; sh -c 'trap \"\" TERM; echo ready > ready; sleep 60' & wait",
        Duration::from_millis(100),
        |token, _| token.cancel(),
    );
}

#[test]
fn hooks_force_token_kills_now() {
    let (status, elapsed) = interrupted(
        "trap '' TERM; sleep 60 & echo ready > ready; wait",
        Duration::from_secs(60),
        |token, _| token.force(),
    );
    assert_eq!(status.signal(), Some(9));
    assert!(elapsed < Duration::from_secs(5));
}

#[test]
fn hooks_recorded_group_can_be_killed_by_another_caller() {
    // The shell spins rather than waiting on `sleep`: members are killed
    // before the leader, and a `wait` would let the shell exit 0 on its own
    // in between.
    let (status, elapsed) = interrupted(
        "trap '' TERM; sleep 60 & echo ready > ready; while :; do :; done",
        Duration::from_secs(60),
        |_, running| {
            assert_eq!(running.kill_now().unwrap(), GroupOwnership::Owned);
        },
    );
    assert_eq!(status.signal(), Some(9), "{status:?}");
    assert!(elapsed < Duration::from_secs(5));
}

#[test]
fn hooks_cancel_term_trap_exiting_zero_is_canceled() {
    let (status, _) = interrupted(
        "trap 'exit 0' TERM; echo ready > ready; while :; do :; done",
        Duration::from_secs(1),
        |token, _| token.cancel(),
    );
    assert!(status.success());
}

#[test]
fn hooks_kill_now_rejects_stale_identity_and_leaves_live_child() {
    let child = Command::new("sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let mut spawned = Spawned {
        child,
        finished: false,
        gave_up: false,
    };
    let running = Identity {
        group: spawned.child.id(),
        boot_id: process::boot_id().unwrap(),
        leader_start: process::start_time(spawned.child.id()).unwrap(),
    };
    for stale in [
        Identity {
            boot_id: "wrong-boot".to_owned(),
            ..running.clone()
        },
        Identity {
            leader_start: running.leader_start + 1,
            ..running.clone()
        },
    ] {
        assert_eq!(stale.kill_now().unwrap(), GroupOwnership::Gone);
        assert!(spawned.child.try_wait().unwrap().is_none());
        assert_eq!(running.ownership(), GroupOwnership::Owned);
    }
}

#[test]
fn hooks_cancel_escalates_when_process_inspection_is_unknown() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let child = Command::new("sh")
        .args(["-c", "trap '' TERM; sleep 60 & echo ready > ready; wait"])
        .current_dir(root.path())
        .process_group(0)
        .spawn()
        .unwrap();
    let mut spawned = Spawned {
        child,
        finished: false,
        gave_up: false,
    };
    let running = Identity {
        group: spawned.child.id(),
        boot_id: process::boot_id().unwrap(),
        leader_start: process::start_time(spawned.child.id()).unwrap(),
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.path().join("ready").exists() {
        assert!(Instant::now() < deadline, "hook never became ready");
        thread::sleep(POLL);
    }
    let token = Token::new();
    token.cancel();
    let timeout = Duration::from_millis(100);
    let started = Instant::now();
    let task = thread::spawn(move || {
        let _root = root;
        // Killed, but with nothing to inspect it can't be called stopped.
        let unconfirmed = wait_for_exit(&spawned.child, &token, timeout, |_| None);
        assert!(
            matches!(&unconfirmed, Err(Error::Unsettled(message)) if *message == "the hook's processes could not be confirmed stopped"),
            "{unconfirmed:?}"
        );
        let status = spawned.child.wait().unwrap();
        spawned.finished = true;
        drop(spawned);
        status
    });
    let status = join_with_watchdog(task, &running);
    assert_eq!(status.signal(), Some(9));
    assert!(started.elapsed() >= timeout);
    let deadline = Instant::now() + Duration::from_secs(5);
    while process::group_has_live_members(running.group) != Some(false) {
        assert!(Instant::now() < deadline, "hook child survived escalation");
        thread::sleep(POLL);
    }
}

#[test]
fn hooks_normal_exit_leaves_background_child_running() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let locks = Locks::new(&paths);
    let guard = locks
        .acquire(Operation::Hook(Phase::Before), "hades", &[])
        .unwrap();
    let outcome = run(
        "sleep 60 & echo $! > child; echo $$ > group; exit 0",
        &paths,
        &context(None, Hook::Before),
        &guard,
        &Token::new(),
        Duration::from_secs(1),
        Output::Inherit,
    )
    .unwrap();
    let child: u32 = fs::read_to_string(root.path().join("child"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    struct Cleanup<'a>(&'a Path, u32);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            crate::test_script::kill_owned(self.0, self.1);
        }
    }
    let _cleanup = Cleanup(root.path(), child);
    assert!(matches!(outcome, Outcome::Finished(status) if status.success()));
    assert!(process::start_time(child).is_some());
    assert!(rustix::process::test_kill_process(Pid::from_raw(child as i32).unwrap()).is_ok());
    let group = fs::read_to_string(root.path().join("group"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(process::group_has_live_members(group), Some(true));
    assert!(locks.hook_group("hades").unwrap().is_none());
}

#[test]
fn hooks_wrong_operation_guard_returns_error_before_spawning() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let locks = Locks::new(&paths);
    for operation in [Operation::Launch, Operation::Hook(Phase::After)] {
        let guard = locks.acquire(operation, "hades", &[]).unwrap();
        assert!(matches!(
            run(
                "touch started",
                &paths,
                &context(None, Hook::Before),
                &guard,
                &Token::new(),
                Duration::ZERO,
                Output::Inherit,
            ),
            Err(Error::Unsettled(_))
        ));
        assert!(!root.path().join("started").exists());
    }
}

#[test]
fn hooks_already_canceled_token_starts_nothing() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let locks = Locks::new(&paths);
    let guard = locks
        .acquire(Operation::Hook(Phase::Before), "hades", &[])
        .unwrap();
    let token = Token::new();
    token.cancel();
    assert!(matches!(
        run(
            "touch started",
            &paths,
            &context(None, Hook::Before),
            &guard,
            &token,
            Duration::ZERO,
            Output::Inherit
        ),
        Err(Error::Canceled(crate::error::Work::Hook))
    ));
    assert!(!root.path().join("started").exists());
}

fn started_context() -> StartedContext<'static> {
    StartedContext {
        environment: "hades",
        target: "editor",
        exe: "C:\\Games\\Hades.exe",
        wine: None,
        steam: None,
    }
}

/// Waits for `path` to hold a pid, for up to 10 s.
fn wait_for_pid(path: &Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(pid) = fs::read_to_string(path)
            .ok()
            .and_then(|text| text.trim().parse().ok())
        {
            return pid;
        }
        assert!(Instant::now() < deadline, "no pid in {}", path.display());
        thread::sleep(POLL);
    }
}

fn gone(pid: u32) -> bool {
    !crate::test_script::process_running(pid)
}

fn wait_gone(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !gone(pid) {
        assert!(Instant::now() < deadline, "{pid} survived");
        thread::sleep(POLL);
    }
}

/// Live processes of a started hook run from `home`: they alone carry
/// `WINEO_HOOK=started` with it as their working folder.
#[cfg(target_os = "linux")]
fn leftovers(home: &Path) -> Vec<u32> {
    let home = fs::canonicalize(home).unwrap();
    crate::test_script::processes_with_environment(&["WINEO_HOOK=started"])
        .into_iter()
        .filter(|&pid| crate::test_script::process_cwd(pid).is_some_and(|cwd| cwd == home))
        .collect()
}

/// macOS shows no environment while SIP is on, but `home` is the test's
/// own folder, so only its hooks work there.
#[cfg(not(target_os = "linux"))]
fn leftovers(home: &Path) -> Vec<u32> {
    crate::test_script::processes_in(home)
}

/// Every test that starts a long-lived hook ends here: nothing of the hook's
/// may be left, and anything that is gets killed before the test fails.
fn sweep(home: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut left = leftovers(home);
    while !left.is_empty() && Instant::now() < deadline {
        thread::sleep(POLL);
        left = leftovers(home);
    }
    for &pid in &left {
        crate::test_script::kill_if(pid, || leftovers(home).contains(&pid));
    }
    assert!(left.is_empty(), "the started hook left {left:?} running");
}

/// Records its own pid and a background child's, notes TERM and runs on,
/// for 20 s at most.
fn stubborn_started(dir: &Path) -> String {
    format!(
        "trap 'touch {dir}/termed' TERM; sleep 60 & echo $! > {dir}/child; echo $$ > {dir}/pid; i=0; while [ \"$i\" -lt 200 ]; do sleep 0.1; i=$((i + 1)); done",
        dir = dir.display()
    )
}

#[test]
fn the_started_hook_is_told_it_is_started_and_has_no_end_variables() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let out = root.path().join("out");
    let running = spawn_started(
        &format!(
            "printf '%s|%s|%s\\n' \"$WINEO_HOOK\" \"$WINEO_EXE\" \"${{WINEO_END-unset}}\" > {}",
            out.display()
        ),
        &paths,
        &started_context(),
        Output::Inherit,
    )
    .unwrap();
    assert_eq!(running.identity().group, running.child.id());
    let deadline = Instant::now() + Duration::from_secs(10);
    while fs::read_to_string(&out).map_or(true, |text| !text.ends_with('\n')) {
        assert!(Instant::now() < deadline, "the hook never wrote");
        thread::sleep(POLL);
    }
    running
        .stop(Duration::from_secs(5), false, || false)
        .unwrap();
    assert_eq!(
        fs::read_to_string(out).unwrap(),
        "started|C:\\Games\\Hades.exe|unset\n"
    );
    sweep(root.path());
}

#[test]
fn stopping_the_started_hook_gives_it_term_then_kills_the_whole_group() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let running = spawn_started(
        &stubborn_started(root.path()),
        &paths,
        &started_context(),
        Output::Inherit,
    )
    .unwrap();
    let pid = wait_for_pid(&root.path().join("pid"));
    let child = wait_for_pid(&root.path().join("child"));
    let begun = Instant::now();
    running
        .stop(Duration::from_millis(500), false, || false)
        .unwrap();
    assert!(begun.elapsed() >= Duration::from_millis(400));
    assert!(root.path().join("termed").exists());
    assert!(gone(pid));
    wait_gone(child);
    sweep(root.path());
}

#[test]
fn a_force_kills_the_started_hook_at_once_and_a_late_one_cuts_its_grace() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let running = spawn_started(
        &stubborn_started(root.path()),
        &paths,
        &started_context(),
        Output::Inherit,
    )
    .unwrap();
    let child = wait_for_pid(&root.path().join("child"));
    let begun = Instant::now();
    running
        .stop(Duration::from_secs(30), true, || false)
        .unwrap();
    assert!(begun.elapsed() < Duration::from_secs(5));
    assert!(!root.path().join("termed").exists(), "a force asked first");
    wait_gone(child);

    let root = tempfile::tempdir().unwrap();
    let running = spawn_started(
        &stubborn_started(root.path()),
        &paths,
        &started_context(),
        Output::Inherit,
    )
    .unwrap();
    let child = wait_for_pid(&root.path().join("child"));
    let termed = root.path().join("termed");
    let begun = Instant::now();
    running
        .stop(Duration::from_secs(30), false, || termed.exists())
        .unwrap();
    assert!(begun.elapsed() < Duration::from_secs(5));
    wait_gone(child);
    sweep(paths.home());
}

#[test]
fn a_started_hook_that_failed_by_itself_is_a_warning_and_one_wineo_stopped_isnt() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let running = spawn_started("exit 4", &paths, &started_context(), Output::Inherit).unwrap();
    thread::sleep(Duration::from_millis(200));
    let err = running
        .stop(Duration::from_secs(5), false, || false)
        .unwrap_err();
    assert_eq!(err.to_string(), "the started hook exited with code 4.");

    let running = spawn_started(
        "sleep 60; exit 4",
        &paths,
        &started_context(),
        Output::Inherit,
    )
    .unwrap();
    running
        .stop(Duration::from_secs(5), false, || false)
        .unwrap();
    sweep(root.path());
}

#[test]
fn dropping_the_started_hook_kills_its_group() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path(), false);
    let running = spawn_started(
        &stubborn_started(root.path()),
        &paths,
        &started_context(),
        Output::Inherit,
    )
    .unwrap();
    let pid = wait_for_pid(&root.path().join("pid"));
    let child = wait_for_pid(&root.path().join("child"));
    drop(running);
    assert!(gone(pid));
    wait_gone(child);
    assert!(!root.path().join("termed").exists());
    sweep(root.path());
}

/// Stands in for reading a group with a member stuck in uninterruptible
/// sleep, which no test can make: one is always left.
fn always_a_member_left(_group: u32) -> Option<bool> {
    Some(true)
}

/// A started hook whose stop gave up on a stuck member has spent its kill
/// bound twice over, once waiting after its kill and once giving up, so the
/// drop that ends `stop` kills once more and reaps without a third wait.
#[test]
fn a_started_hook_that_gave_up_is_dropped_without_another_wait() {
    let child = Command::new("sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let running = Running {
        identity: Identity::of(child.id()),
        child,
        finished: false,
        gave_up: false,
        members: always_a_member_left,
    };
    let started = Instant::now();
    let stopped = running.stop(Duration::from_secs(30), true, || false);
    let elapsed = started.elapsed();
    assert!(
        matches!(&stopped, Err(Error::Unsettled(message)) if *message == "the started hook's processes could not be confirmed stopped"),
        "{stopped:?}"
    );
    // Two bounds and their polling. A third would take ten seconds more, so
    // the margin is wide enough for a slow scheduler and still catches it.
    let limit = process::CLEANUP_BOUND * 2 + Duration::from_secs(7);
    assert!(elapsed < limit, "took {elapsed:?}");
}

/// A short bound for the outlive tests, so nothing waits the real one.
const OUTLIVE_BOUND: Duration = Duration::from_millis(300);

/// A test's limit, wide enough that only a wait ignoring the bound reaches it.
const OUTLIVE_LIMIT: Duration = Duration::from_secs(20);

/// Whether the child was reaped, which `waitid` can only see by failing:
/// an exited child nothing waited for still answers. Looked at this way so
/// the test never reaps what the code under test should have.
fn reaped(child: &Child) -> bool {
    process::leader_exited(child).is_err()
}

/// A `sleep` leading its own group in `dir`, killed with its group when the
/// guard drops unless it was already reaped, so a failed assertion leaves
/// nothing behind.
struct Held(Child);

impl Held {
    fn new(dir: &Path) -> Self {
        Self(
            Command::new("sleep")
                .arg("60")
                .current_dir(dir)
                .process_group(0)
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if !reaped(&self.0)
            && let Some(pid) = Pid::from_raw(self.0.id() as i32)
        {
            let _ = rustix::process::kill_process_group(pid, Signal::KILL);
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// Nothing is left running in `dir`, for up to 5 s.
fn nothing_left_in(dir: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut left = crate::test_script::processes_in(dir);
    while !left.is_empty() && Instant::now() < deadline {
        thread::sleep(POLL);
        left = crate::test_script::processes_in(dir);
    }
    assert!(left.is_empty(), "left {left:?} running");
}

/// Runs `body` with a held leader on another thread, failing if it outlasts
/// the limit and killing the leader's group first, so a regression that
/// ignores the bound fails instead of hanging the suite. Afterwards nothing
/// of the leader is left.
fn with_held<T: Send + 'static>(body: impl FnOnce(&mut Child) -> T + Send + 'static) -> T {
    let dir = crate::test_script::tempdir();
    let held = Held::new(dir.path());
    let group = held.0.id();
    let (sender, finished) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        let mut held = held;
        let value = body(&mut held.0);
        // The code under test must have reaped it, not this check.
        assert!(reaped(&held.0), "the leader was left unreaped");
        let _ = sender.send(value);
    });
    let value = match finished.recv_timeout(OUTLIVE_LIMIT) {
        Ok(value) => value,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            if let Some(group) = Pid::from_raw(group as i32) {
                let _ = rustix::process::kill_process_group(group, Signal::KILL);
            }
            panic!("the test didn't finish within {OUTLIVE_LIMIT:?}");
        }
        // Disconnected means the body panicked; join hands its panic on.
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => match worker.join() {
            Err(panic) => std::panic::resume_unwind(panic),
            Ok(()) => unreachable!("the body ended without an answer or a panic"),
        },
    };
    worker.join().unwrap();
    nothing_left_in(dir.path());
    value
}

/// The line the drop writes when a member outlived its cleanup.
const OUTLIVED_LINE: &str =
    "warning: the started hook's processes were still running after wineo stopped them.\n";

/// What `end_started_and_warn` writes for a fresh held leader.
fn written(gave_up: bool, members: impl Fn(u32) -> Option<bool> + Send + 'static) -> String {
    with_held(move |child| {
        let mut out = Vec::new();
        end_started_and_warn(child, gave_up, OUTLIVE_BOUND, members, &mut out);
        String::from_utf8(out).unwrap()
    })
}

#[test]
fn a_started_hook_with_a_member_alive_at_the_bound_warns() {
    assert_eq!(written(false, always_a_member_left), OUTLIVED_LINE);
}

#[test]
fn a_started_hook_with_no_member_left_doesnt_warn() {
    assert_eq!(written(false, |_| Some(false)), "");
}

#[test]
fn a_started_hook_whose_members_cant_be_read_doesnt_warn() {
    assert_eq!(written(false, |_| None), "");
}

/// Its stop already returned an error, so the drop adds nothing.
#[test]
fn a_started_hook_that_gave_up_doesnt_warn() {
    assert_eq!(written(true, always_a_member_left), "");
}

/// A stderr that can't be written to must not panic the drop.
#[test]
fn a_warning_that_cant_be_written_is_dropped_quietly() {
    #[derive(Default)]
    struct Closed {
        writes: usize,
    }
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            self.writes += 1;
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }
    let writes = with_held(|child| {
        let mut closed = Closed::default();
        end_started_and_warn(
            child,
            false,
            OUTLIVE_BOUND,
            always_a_member_left,
            &mut closed,
        );
        closed.writes
    });
    // The warning was really attempted, so the quiet drop isn't vacuous.
    assert!(writes > 0);
}

/// Alive for a read that runs past the bound, so it is out of time by the
/// next step, and gone at the bound: the last read inside it is stale by
/// then, so only a read at it can tell. Counted, so the wait can't have
/// ended early and passed without ever reading at the bound.
#[test]
fn a_member_that_went_as_the_bound_ran_out_doesnt_warn() {
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = reads.clone();
    let out = written(false, move |_| {
        if counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            thread::sleep(OUTLIVE_BOUND + Duration::from_millis(200));
            Some(true)
        } else {
            Some(false)
        }
    });
    assert_eq!(out, "");
    // One alive read inside the bound, and one at it.
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 2);
}
