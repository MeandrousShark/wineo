//! The started hook: run beside the game, ended with it, and found again
//! after wineo itself died.

mod common;

use std::fs;
#[cfg(target_os = "linux")]
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

// The fake Steam client needs /proc, so Steam tests only run on Linux.
#[cfg(target_os = "linux")]
use common::steam::SteamFixture;
use common::*;
use rustix::process::{Pid, Signal, kill_process};

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn quoted(path: &Path) -> String {
    shell_quote(&path.display().to_string())
}

fn toml_string(value: &str) -> String {
    serde_json::to_string(value).unwrap()
}

/// Runs until asked to stop, for a minute at most.
const GAME: &str = "#!/bin/sh\ni=0\nwhile [ \"$i\" -lt 600 ]; do sleep 0.1; i=$((i + 1)); done\n";
/// Exits by itself after a second.
const QUICK: &str = "#!/bin/sh\nsleep 1\n";
/// Ignores requests to close, so only a kill ends it.
const STUBBORN: &str =
    "#!/bin/sh\ntrap '' TERM\ni=0\nwhile [ \"$i\" -lt 600 ]; do sleep 0.1; i=$((i + 1)); done\n";

/// A native environment running `program`, with `hooks` as its config's
/// hook lines.
fn native(f: &Fixture, name: &str, program: &str, hooks: &str) {
    let exe = f.root.path().join("bin").join(format!("{name}-game"));
    write_script(&exe, program);
    let config = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        config,
        format!(
            "kind = 'native'\n\n{hooks}\n[targets.{name}]\nexe = {}\n",
            toml_string(&exe.display().to_string())
        ),
    )
    .unwrap();
}

fn started(command: &str) -> String {
    format!("[hooks]\nstarted = {}\n", toml_string(command))
}

fn stop_timeout(f: &Fixture, seconds: u32) {
    f.global_config(&format!("stop_timeout = {seconds}\n"));
}

/// How a long-lived test hook takes TERM.
#[derive(Clone, Copy)]
enum Term {
    /// Ends, as a shell does by default.
    End,
    /// Notes it in `termed` and runs on, so only a kill ends it.
    Ignore,
}

/// Files a long-lived test hook writes, in its own folder.
struct Hook {
    dir: PathBuf,
}

impl Hook {
    fn new(f: &Fixture, name: &str) -> Self {
        let dir = f.root.path().join(name);
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn pid_file(&self) -> PathBuf {
        self.dir.join("pid")
    }

    fn termed(&self) -> PathBuf {
        self.dir.join("termed")
    }

    fn child_file(&self) -> PathBuf {
        self.dir.join("child")
    }

    /// Records its pid and a background child's, then runs for a minute at
    /// most. The child is in its group too. Nothing holds the run's output
    /// open, so a hook left running fails a test instead of hanging it.
    fn command(&self, term: Term) -> String {
        let trap = match term {
            Term::End => format!("trap 'touch {}; exit 0' TERM; ", quoted(&self.termed())),
            Term::Ignore => format!("trap 'touch {}' TERM; ", quoted(&self.termed())),
        };
        format!(
            "exec >/dev/null 2>&1; {trap}sleep 60 & echo $! > {child}; echo $$ > {pid}; i=0; while [ \"$i\" -lt 600 ]; do sleep 0.1; i=$((i + 1)); done",
            child = quoted(&self.child_file()),
            pid = quoted(&self.pid_file()),
        )
    }

    fn pid(&self) -> u32 {
        let mut pid = None;
        wait_for("the started hook to record itself", || {
            pid = read_pid(&self.pid_file());
            pid.is_some()
        });
        pid.unwrap()
    }

    fn child(&self) -> u32 {
        let mut pid = None;
        wait_for("the started hook's child", || {
            pid = read_pid(&self.child_file());
            pid.is_some()
        });
        pid.unwrap()
    }

    /// Whether the hook or its child still runs.
    fn alive(&self) -> bool {
        [self.pid_file(), self.child_file()]
            .iter()
            .filter_map(|path| read_pid(path))
            .any(alive)
    }

    fn wait_gone(&self) {
        wait_for("the started hook to be gone", || !self.alive());
    }
}

fn read_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// A zombie can't run, so it counts as gone.
fn alive(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| stat.rsplit_once(") ").map(|(_, fields)| fields.to_owned()))
        .is_some_and(|fields| !fields.starts_with('Z'))
}

fn kill(pid: u32) {
    if let Some(pid) = Pid::from_raw(pid as i32) {
        let _ = kill_process(pid, Signal::KILL);
    }
}

fn spawn(f: &Fixture, args: &[&str]) -> KillOnDrop {
    KillOnDrop::new(
        f.wineo()
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}

fn interrupt(child: &KillOnDrop) {
    kill_process(Pid::from_raw(child.id() as i32).unwrap(), Signal::INT).unwrap();
}

/// Waits for a spawned wineo for up to `limit`.
fn finish(child: KillOnDrop, limit: Duration) -> Output {
    let started = Instant::now();
    let mut child = child;
    while child.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < limit,
            "wineo didn't finish in {limit:?}"
        );
        thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

/// Processes a started hook of this fixture left. Hooks and their children
/// alone carry `WINEO_HOOK=started` with the fixture's state folder.
fn leftovers(root: &Path) -> Vec<u32> {
    let state = format!("XDG_STATE_HOME={}", root.join("state").display());
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
        .filter(|&pid| {
            let environ = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
            let entries: Vec<&[u8]> = environ.split(|byte| *byte == 0).collect();
            alive(pid)
                && entries.contains(&&b"WINEO_HOOK=started"[..])
                && entries.contains(&state.as_bytes())
        })
        .collect()
}

/// Every test that starts a long-lived hook ends here: nothing of the hook's
/// may be left, and anything that is gets killed before the test fails.
fn sweep(root: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut left = leftovers(root);
    while !left.is_empty() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
        left = leftovers(root);
    }
    for &pid in &left {
        kill(pid);
    }
    assert!(left.is_empty(), "the started hook left {left:?} running");
}

fn state_value<'a>(state: &'a str, key: &str) -> Option<&'a str> {
    state
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key} = ")))
}

/// A finished run never keeps a hook record.
#[track_caller]
fn assert_no_record(f: &Fixture, name: &str) {
    let state = f.state(name);
    assert!(!state.contains("[started]"), "{state}");
}

#[cfg(target_os = "linux")]
#[test]
fn started_runs_once_the_program_is_recorded_and_is_gone_before_after() {
    for mode in ["start", "run"] {
        let f = Fixture::new();
        let order = f.root.path().join("order");
        let at_start = f.root.path().join("state-at-start");
        let hook = Hook::new(&f, "hook");
        let append = |value: &str| format!("printf '%s\\n' {value} >> {}", quoted(&order));
        let state_file = f.runtime("app").dir().join("state.toml");
        let program = format!("#!/bin/sh\n{}\nsleep 1\n", append("program"));
        let before = append("before");
        let started = format!(
            "cp {} {}; {}; {}",
            quoted(&state_file),
            quoted(&at_start),
            append("started"),
            hook.command(Term::End)
        );
        let after = format!(
            "live() {{ [ -e /proc/$1 ] && ! grep -q '^State:.Z' /proc/$1/status 2>/dev/null; }}; if live $(cat {}) || live $(cat {}); then {}; else {}; fi",
            quoted(&hook.pid_file()),
            quoted(&hook.child_file()),
            append("after-with-started-alive"),
            append("after"),
        );
        native(
            &f,
            "app",
            &program,
            &format!(
                "[hooks]\nbefore = {}\nstarted = {}\nafter = {}\n",
                toml_string(&before),
                toml_string(&started),
                toml_string(&after)
            ),
        );

        assert_success(&f.run(&[mode, "app"]));
        f.wait_for_run_end("app", "exited");
        wait_for("after", || {
            fs::read_to_string(&order).is_ok_and(|text| text.contains("after"))
        });
        let text = fs::read_to_string(&order).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{mode}: {text}");
        assert_eq!(lines[0], "before", "{mode}: {text}");
        assert_eq!(lines[3], "after", "{mode}: {text}");
        let mut middle = lines[1..3].to_vec();
        middle.sort_unstable();
        assert_eq!(middle, ["program", "started"], "{mode}: {text}");
        // The run was recorded before the hook began, and the hook after it.
        let seen = fs::read_to_string(&at_start).unwrap();
        assert!(seen.contains("status = \"running\""), "{mode}: {seen}");
        assert!(state_value(&seen, "pid").is_some(), "{mode}: {seen}");
        assert!(!hook.alive(), "{mode}");
        assert_no_record(&f, "app");
        sweep(f.root.path());
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn the_hook_is_recorded_while_it_runs_and_tells_its_variables() {
    let f = Fixture::new();
    let variables = f.root.path().join("variables");
    let hook = Hook::new(&f, "hook");
    f.environment(
        "app",
        &(started(&format!(
            "printf '%s|%s|%s|%s|%s\\n' \"$WINEO_HOOK\" \"$WINEO_ENVIRONMENT\" \"$WINEO_TARGET\" \"$WINEO_EXE\" \"$WINEO_PREFIX\" > {}; {}",
            quoted(&variables),
            hook.command(Term::End)
        )) + "\n[targets.app]\nexe = 'game'\n"),
    );
    assert_success(&f.run(&["start", "app"]));
    let pid = hook.pid();
    wait_for("the hook's record", || f.state("app").contains("[started]"));
    let state = f.state("app");
    let record = state.split("[started]").nth(1).unwrap();
    assert_eq!(
        state_value(record, "group"),
        Some(pid.to_string().as_str()),
        "{state}"
    );
    assert!(state_value(record, "leader_start").is_some(), "{state}");
    let prefix = f.root.path().join("prefixes/app");
    assert_eq!(
        fs::read_to_string(&variables).unwrap(),
        format!("started|app|app|game|{}\n", prefix.display())
    );
    // A started hook takes no lock and isn't busy: the run is what's going on.
    let status = f.run(&["status", "app", "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(json["state"], "running");
    assert_eq!(json["busy"], serde_json::Value::Null);
    assert_success(&f.run(&["stop", "app"]));
    f.wait_for_run_end("app", "stopped");
    hook.wait_gone();
    assert_no_record(&f, "app");
    sweep(f.root.path());
}

/// `start` returns once the hook is in the run state, so a `stop` right
/// after it always knows to wait for the hook. One that can't be started
/// still lets `start` return.
#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn start_returns_once_the_hook_is_recorded_or_failed_to_start() {
    let f = Fixture::new();
    let hook = Hook::new(&f, "hook");
    native(&f, "app", GAME, &started(&hook.command(Term::End)));
    // Missing folders ahead of the real ones slow the hook's start, which
    // would leave `start` time to return before the record if it could.
    let mut path = std::ffi::OsString::new();
    // Short entries, since one environment string holds at most 128 KiB.
    for i in 0..15_000 {
        path.push(format!("/x{i}:"));
    }
    path.push(&f.path_var);
    let start = f
        .wineo()
        .env("PATH", path)
        .args(["start", "app"])
        .output()
        .unwrap();
    assert_success(&start);
    let state = f.state("app");
    assert!(state.contains("[started]"), "{state}");
    assert_success(&f.run(&["stop", "app"]));
    f.wait_for_run_end("app", "stopped");
    hook.wait_gone();
    sweep(f.root.path());

    let f = Fixture::new();
    let sleep = find_on_path("sleep").unwrap();
    native(
        &f,
        "app",
        &format!("#!/bin/sh\n{} 1\n", sleep.display()),
        &started("true"),
    );
    let empty = f.root.path().join("empty-path");
    fs::create_dir_all(&empty).unwrap();
    let start = f
        .wineo()
        .env("PATH", &empty)
        .args(["start", "app"])
        .output()
        .unwrap();
    assert_success(&start);
    f.wait_for_run_end("app", "exited");
    assert!(
        f.log("app")
            .contains("wineo: warning: failed to start the started hook"),
        "{}",
        f.log("app")
    );
    assert_no_record(&f, "app");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_hook_that_ends_or_fails_or_never_starts_leaves_the_game_running() {
    // Exits early and cleanly: nothing to say.
    let f = Fixture::new();
    native(&f, "app", QUICK, &started("exit 0"));
    let run = f.run(&["run", "app"]);
    assert_success(&run);
    assert!(!stderr(&run).contains("started hook"), "{}", stderr(&run));
    assert!(f.state("app").contains("status = \"exited\""));

    // Exits non-zero: said once the run ends, and the game ran on.
    let f = Fixture::new();
    native(&f, "app", QUICK, &started("exit 3"));
    let run = f.run(&["run", "app"]);
    assert_success(&run);
    assert!(
        stderr(&run).contains("warning: the started hook exited with code 3."),
        "{}",
        stderr(&run)
    );
    assert!(f.state("app").contains("status = \"exited\""));
    assert_success(&f.run(&["start", "app"]));
    f.wait_for_run_end("app", "exited");
    assert!(
        f.log("app")
            .contains("wineo: warning: the started hook exited with code 3."),
        "{}",
        f.log("app")
    );

    // Can't be started: no `sh` to run it with.
    let f = Fixture::new();
    let sleep = find_on_path("sleep").unwrap();
    native(
        &f,
        "app",
        &format!("#!/bin/sh\n{} 1\n", sleep.display()),
        &started("true"),
    );
    let empty = f.root.path().join("empty-path");
    fs::create_dir_all(&empty).unwrap();
    let run = f
        .wineo()
        .env("PATH", &empty)
        .args(["run", "app"])
        .output()
        .unwrap();
    assert_success(&run);
    assert!(
        stderr(&run).contains("warning: failed to start the started hook"),
        "{}",
        stderr(&run)
    );
    assert!(f.state("app").contains("status = \"exited\""));
    assert_no_record(&f, "app");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_hook_and_what_it_left_in_the_background_end_with_the_game() {
    let f = Fixture::new();
    let hook = Hook::new(&f, "hook");
    native(&f, "app", QUICK, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["run", "app"]));
    assert!(hook.termed().exists(), "the hook never got its TERM");
    assert!(!hook.alive());
    sweep(f.root.path());

    // A hook that put something in the background and exited.
    let f = Fixture::new();
    let child = f.root.path().join("child");
    native(
        &f,
        "app",
        QUICK,
        &started(&format!(
            "sleep 60 >/dev/null 2>&1 & echo $! > {}; exit 0",
            quoted(&child)
        )),
    );
    let run = f.run(&["run", "app"]);
    assert_success(&run);
    assert!(!stderr(&run).contains("started hook"), "{}", stderr(&run));
    let child = read_pid(&child).unwrap();
    wait_for("the background child to be gone", || !alive(child));
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_hook_that_ignores_term_adds_nothing_to_playtime() {
    let f = Fixture::new();
    stop_timeout(&f, 2);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", QUICK, &started(&hook.command(Term::Ignore)));
    let run = f.run(&["run", "app"]);
    let returned = jiff::Timestamp::now();
    assert_success(&run);
    let state = f.runtime("app").read_state().unwrap().unwrap();
    let ended = state.ended_at.unwrap();
    // The hook held the run for its whole grace after the game ended.
    assert!(
        returned.duration_since(ended) >= jiff::SignedDuration::from_millis(1500),
        "ended {ended}, returned {returned}"
    );
    let log = f.read_stats_log("app");
    let session: serde_json::Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(session["ended_at"], ended.to_string(), "{log}");
    assert!(session["seconds"].as_i64().unwrap() <= 2, "{log}");
    assert!(!hook.alive());
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn status_says_running_with_details_while_the_hook_is_stopped() {
    let f = Fixture::new();
    stop_timeout(&f, 4);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", QUICK, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["start", "app"]));
    hook.pid();
    wait_for("the hook's TERM", || hook.termed().exists());
    let status = f.run(&["status", "app", "--json"]);
    assert_success(&status);
    let json: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(json["state"], "running", "{json}");
    assert_eq!(json["run"]["exit_code"], 0, "{json}");
    assert_eq!(json["run"]["ended_at"], serde_json::Value::Null, "{json}");
    assert!(json["run"]["pid"].is_u64(), "{json}");
    assert!(hook.alive());
    f.wait_for_run_end("app", "exited");
    assert!(!hook.alive());
    assert_no_record(&f, "app");
    sweep(f.root.path());
}

/// Both take their whole `stop_timeout`, which is longer than the 10 s
/// `stop` allows on top of the game's, so `stop` has to wait for the hook.
#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn restart_waits_for_a_game_and_a_hook_that_take_their_whole_timeouts() {
    let f = Fixture::new();
    stop_timeout(&f, 11);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", STUBBORN, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["start", "app"]));
    let first = hook.pid();
    let restart = f.run(&["restart", "app"]);
    assert_success(&restart);
    assert!(
        stdout(&restart).contains("Restarted app"),
        "{}",
        stdout(&restart)
    );
    assert!(!alive(first));
    wait_for("the new run's hook", || {
        read_pid(&hook.pid_file()).is_some_and(|pid| pid != first)
    });
    assert_success(&f.run(&["stop", "--force", "app"]));
    hook.wait_gone();
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn one_ctrl_c_in_run_leaves_the_hook_its_term_and_full_grace() {
    let f = Fixture::new();
    stop_timeout(&f, 2);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", GAME, &started(&hook.command(Term::Ignore)));
    let run = spawn(&f, &["run", "app"]);
    hook.pid();
    interrupt(&run);
    wait_for("the hook's TERM", || hook.termed().exists());
    let termed = Instant::now();
    let output = finish(run, Duration::from_secs(20));
    assert!(
        termed.elapsed() >= Duration::from_millis(1500),
        "the hook was cut short: {}",
        stderr(&output)
    );
    assert!(!hook.alive());
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_game_killed_by_its_timeout_leaves_the_hook_its_term_and_full_grace() {
    let f = Fixture::new();
    stop_timeout(&f, 2);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", STUBBORN, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["start", "app"]));
    hook.pid();
    let stop = spawn(&f, &["stop", "app"]);
    wait_for("the hook's TERM", || hook.termed().exists());
    let termed = Instant::now();
    let stopped = finish(stop, Duration::from_secs(30));
    assert_success(&stopped);
    assert!(termed.elapsed() >= Duration::from_millis(1500));
    assert!(!hook.alive());
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_game_killed_by_its_timeout_in_run_leaves_the_hook_its_term_and_full_grace() {
    let f = Fixture::new();
    stop_timeout(&f, 2);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", STUBBORN, &started(&hook.command(Term::Ignore)));
    let run = spawn(&f, &["run", "app"]);
    hook.pid();
    let stop = spawn(&f, &["stop", "app"]);
    wait_for("the hook's TERM", || hook.termed().exists());
    let termed = Instant::now();
    let output = finish(run, Duration::from_secs(30));
    assert!(
        termed.elapsed() >= Duration::from_millis(1500),
        "the hook was cut short: {}",
        stderr(&output)
    );
    assert_success(&finish(stop, Duration::from_secs(30)));
    assert!(!hook.alive());
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_force_kills_the_hook_at_once_before_and_after_the_game_ended() {
    // Before: the force carries over, and the hook never gets a TERM.
    let f = Fixture::new();
    stop_timeout(&f, 30);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", STUBBORN, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["start", "app"]));
    hook.pid();
    hook.child();
    let begun = Instant::now();
    assert_success(&f.run(&["stop", "--force", "app"]));
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert!(!hook.alive());
    assert!(!hook.termed().exists());
    sweep(f.root.path());

    // During the hook's grace.
    let f = Fixture::new();
    stop_timeout(&f, 30);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", QUICK, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["start", "app"]));
    wait_for("the hook's TERM", || hook.termed().exists());
    let begun = Instant::now();
    assert_success(&f.run(&["stop", "--force", "app"]));
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert!(!hook.alive());
    f.wait_for_run_end("app", "exited");
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_first_stop_during_the_hooks_grace_waits_and_a_second_kills_it() {
    let f = Fixture::new();
    stop_timeout(&f, 30);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", QUICK, &started(&hook.command(Term::Ignore)));
    assert_success(&f.run(&["start", "app"]));
    wait_for("the hook's TERM", || hook.termed().exists());
    let first = spawn(&f, &["stop", "app"]);
    thread::sleep(Duration::from_secs(1));
    assert!(hook.alive(), "a first stop killed the hook");
    let begun = Instant::now();
    assert_success(&f.run(&["stop", "app"]));
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert!(!hook.alive());
    assert_success(&finish(first, Duration::from_secs(10)));
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn ctrl_c_twice_in_run_kills_the_hook_at_once() {
    let f = Fixture::new();
    stop_timeout(&f, 30);
    let hook = Hook::new(&f, "hook");
    native(&f, "app", STUBBORN, &started(&hook.command(Term::Ignore)));
    let run = spawn(&f, &["run", "app"]);
    hook.pid();
    hook.child();
    interrupt(&run);
    thread::sleep(Duration::from_millis(500));
    interrupt(&run);
    let begun = Instant::now();
    finish(run, Duration::from_secs(10));
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert!(!hook.alive());
    assert!(!hook.termed().exists());
    sweep(f.root.path());
}

/// `stop` reads the hook from the run, so the extra wait holds whatever
/// became of the config since the launch.
#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_waits_for_the_hook_when_the_config_broke_or_dropped_it() {
    let cases = [
        "kind = [\n",
        "kind = 'native'\n\n[targets.app]\nexe = 'gone'\n",
    ];
    let runs: Vec<_> = cases
        .into_iter()
        .map(|config| {
            thread::spawn(move || {
                let f = Fixture::new();
                stop_timeout(&f, 11);
                let hook = Hook::new(&f, "hook");
                native(&f, "app", STUBBORN, &started(&hook.command(Term::Ignore)));
                assert_success(&f.run(&["start", "app"]));
                hook.pid();
                fs::write(f.config_dir().join("environments/app.toml"), config).unwrap();
                let stopped = f.run(&["stop", "app"]);
                assert_success(&stopped);
                assert!(!hook.alive(), "{config}");
                assert!(!f.runtime("app").is_running().unwrap(), "{config}");
                assert_no_record(&f, "app");
                sweep(f.root.path());
            })
        })
        .collect();
    for run in runs {
        run.join().unwrap();
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_hook_the_run_state_cant_record_is_killed_with_a_warning() {
    for wine in [false, true] {
        let f = Fixture::new();
        let marker = f.root.path().join("hook-ran");
        let hook = format!("sleep 0.3; touch {}", quoted(&marker));
        let configure = |program: &str| {
            if wine {
                let exe = if program == QUICK { "exit-0" } else { "game" };
                f.environment(
                    "app",
                    &(started(&hook) + &format!("\n[targets.app]\nexe = '{exe}'\n")),
                );
            } else {
                native(&f, "app", program, &started(&hook));
            }
        };
        // A first run makes the state folder, which is then made read-only.
        configure(QUICK);
        assert_success(&f.run(&["run", "app"]));
        let _ = fs::remove_file(&marker);
        configure(GAME);
        let dir = f.runtime("app").dir().to_owned();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        let errors = f.root.path().join("run.stderr");
        let run = KillOnDrop::new(
            f.wineo()
                .args(["run", "app"])
                .stdout(Stdio::null())
                .stderr(fs::File::create(&errors).unwrap())
                .spawn()
                .unwrap(),
        );
        let warning = "the started hook was stopped, since the run state could not record it";
        wait_for("the warning", || {
            fs::read_to_string(&errors).is_ok_and(|text| text.contains(warning))
        });
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        // The game runs on.
        thread::sleep(Duration::from_millis(500));
        assert!(f.runtime("app").is_running().unwrap());
        assert!(!marker.exists(), "the unrecorded hook ran on");
        assert_success(&f.run(&["stop", "app"]));
        finish(run, Duration::from_secs(20));
        assert!(!marker.exists(), "the unrecorded hook ran on");
        sweep(f.root.path());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_steam_hook_the_run_state_cant_record_is_killed_with_a_warning() {
    let s = SteamFixture::new();
    s.set_mode("none");
    let marker = s.f.root.path().join("hook-ran");
    s.config(&started(&format!("sleep 0.5; touch {}", quoted(&marker))));
    let child = KillOnDrop::new(
        s.wineo()
            .args(["run", "civ"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for("starting state", || {
        s.f.state("civ").contains("phase = \"starting\"")
    });
    let state = s.f.runtime("civ").dir().join("state.toml");
    fs::remove_file(&state).unwrap();
    fs::create_dir(&state).unwrap();
    let mut request = fs::OpenOptions::new().write(true).open(&s.fifo).unwrap();
    writeln!(request, "AppId=289070 exit").unwrap();
    drop(request);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stderr(&output)
            .contains("the started hook was stopped, since the run state could not record it"),
        "{}",
        stderr(&output)
    );
    assert!(!marker.exists());
    sweep(s.f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_failed_settle_takes_the_hook_with_it() {
    let f = Fixture::new();
    let hook = Hook::new(&f, "hook");
    f.environment(
        "app",
        &(started(&hook.command(Term::Ignore)) + "\n[targets.app]\nexe = 'break-wineserver'\n"),
    );
    let wineserver = f.root.path().join("bin/wineserver");
    let saved = fs::read(&wineserver).unwrap();
    let run = f.run(&["run", "app"]);
    write_script(&wineserver, &saved);
    assert!(!run.status.success(), "{}", stderr(&run));
    // Left marked live, so whatever the run left can still be found.
    let state = f.state("app");
    assert!(state.contains("status = \"running\""), "{state}");
    let group: u32 = state_value(state.split("[started]").nth(1).unwrap(), "group")
        .unwrap()
        .parse()
        .unwrap();
    assert!(!alive(group));
    assert!(!hook.alive());
    sweep(f.root.path());
}

/// A hook whose shell exits at once, leaving a child in its group.
fn only_child(hook: &Hook) -> String {
    format!(
        "sleep 60 >/dev/null 2>&1 & echo $! > {}; echo $$ > {}; exit 0",
        quoted(&hook.child_file()),
        quoted(&hook.pid_file())
    )
}

/// The shell stays a zombie of the supervisor, so it counts as exited.
fn wait_for_shell_exit(hook: &Hook) {
    let shell = hook.pid();
    wait_for("the hook's shell to exit", || !alive(shell));
}

/// Kills the detached supervisor, as a crash would.
fn lose_the_run(f: &Fixture, name: &str) {
    let supervisor = f.runtime(name).holder_pid().unwrap().unwrap();
    kill(supervisor);
    wait_for("the run lock to go", || {
        !f.runtime(name).is_running().unwrap()
    });
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_lost_runs_hook_is_killed_by_stop_and_validate_fix() {
    for wine in [false, true] {
        for cleaner in [&["stop", "app"][..], &["validate", "app", "--fix"][..]] {
            let f = Fixture::new();
            let hook = Hook::new(&f, "hook");
            if wine {
                f.environment(
                    "app",
                    &(started(&hook.command(Term::Ignore)) + "\n[targets.app]\nexe = 'game'\n"),
                );
            } else {
                native(&f, "app", GAME, &started(&hook.command(Term::Ignore)));
            }
            assert_success(&f.run(&["start", "app"]));
            hook.pid();
            hook.child();
            lose_the_run(&f, "app");
            assert!(hook.alive());
            let cleaned = f.run(cleaner);
            assert_success(&cleaned);
            assert!(
                !stderr(&cleaned).contains("started hook"),
                "{}",
                stderr(&cleaned)
            );
            hook.wait_gone();
            let state = f.state("app");
            assert!(
                state.contains("status = \"stopped\""),
                "{cleaner:?}: {state}"
            );
            assert_no_record(&f, "app");
            // Nothing is left unresolved: the next launch goes ahead.
            assert_success(&f.run(&["start", "app"]));
            hook.pid();
            assert_success(&f.run(&["stop", "--force", "app"]));
            hook.wait_gone();
            sweep(f.root.path());
        }
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_lost_hook_that_left_only_a_child_is_a_warning_and_nothing_is_signaled() {
    let f = Fixture::new();
    let hook = Hook::new(&f, "hook");
    native(&f, "app", GAME, &started(&only_child(&hook)));
    assert_success(&f.run(&["start", "app"]));
    let child = hook.child();
    wait_for_shell_exit(&hook);
    wait_for("the hook's record", || f.state("app").contains("[started]"));
    lose_the_run(&f, "app");
    let stopped = f.run(&["stop", "app"]);
    assert_success(&stopped);
    let text = stderr(&stopped) + &stdout(&stopped);
    assert!(
        text.contains("could not be confirmed as wineo's, so it was left alone"),
        "{text}"
    );
    assert!(
        alive(child),
        "a hook that couldn't be verified was signaled"
    );
    kill(child);
    assert_no_record(&f, "app");
    assert!(f.state("app").contains("status = \"stopped\""));
    let restarted = f.run(&["start", "app"]);
    assert_success(&restarted);
    assert_success(&f.run(&["stop", "--force", "app"]));
    sweep(f.root.path());
}

#[cfg(target_os = "linux")]
fn steam_hook(s: &SteamFixture) -> Hook {
    let hook = Hook::new(&s.f, "hook");
    s.config(&started(&format!(
        "printf '%s|%s\\n' \"$WINEO_HOOK\" \"$WINEO_APP_ID\" > {}; {}",
        quoted(&s.f.root.path().join("variables")),
        hook.command(Term::End)
    )));
    hook
}

#[cfg(target_os = "linux")]
fn wait_for_claim(s: &SteamFixture) {
    wait_for("the claim", || {
        let state = s.f.state("civ");
        state.contains("running_at = ") && !state.contains("phase = \"starting\"")
    });
}

#[cfg(target_os = "linux")]
#[test]
fn a_steam_hook_runs_at_the_claim_and_for_an_adopted_game() {
    let s = SteamFixture::new();
    s.set_mode("none");
    let hook = steam_hook(&s);
    assert_success(&s.run(&["start", "civ"]));
    wait_for("starting state", || {
        s.f.state("civ").contains("phase = \"starting\"")
    });
    thread::sleep(Duration::from_millis(500));
    assert!(!hook.pid_file().exists(), "the hook ran before the claim");
    s.launch_from_steam("289070");
    wait_for_claim(&s);
    hook.pid();
    assert_eq!(
        fs::read_to_string(s.f.root.path().join("variables")).unwrap(),
        "started|289070\n"
    );
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    assert!(!hook.alive());
    assert_no_record(&s.f, "civ");
    sweep(s.f.root.path());

    // Steam starts the game while before runs, so it's adopted.
    let s = SteamFixture::new();
    let hook = Hook::new(&s.f, "hook");
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"AppId=289070 hold\\n\" > {}; sleep 0.3'\nstarted = {}\n",
        s.fifo.display(),
        toml_string(&hook.command(Term::Ignore))
    ));
    let started = s.run(&["start", "civ"]);
    assert_success(&started);
    assert!(
        stdout(&started).contains("Steam had already launched it"),
        "{}",
        stdout(&started)
    );
    hook.pid();
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    assert!(!hook.alive());
    sweep(s.f.root.path());
}

#[cfg(target_os = "linux")]
#[test]
fn an_attached_steam_run_stops_its_hook_once_the_game_exits() {
    let s = SteamFixture::new();
    s.set_mode("exit");
    let hook = steam_hook(&s);
    let ran = s.run(&["run", "civ"]);
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    hook.pid();
    assert!(hook.termed().exists());
    assert!(!hook.alive());
    assert_no_record(&s.f, "civ");
    sweep(s.f.root.path());

    // Adopted: Steam starts the game while before runs.
    let s = SteamFixture::new();
    let hook = Hook::new(&s.f, "hook");
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"AppId=289070 exit\\n\" > {}; sleep 0.3'\nstarted = {}\n",
        s.fifo.display(),
        toml_string(&hook.command(Term::End))
    ));
    let ran = s.run(&["run", "civ"]);
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    assert_eq!(s.dispatch_count(), 0);
    hook.pid();
    assert!(hook.termed().exists());
    assert!(!hook.alive());
    assert_no_record(&s.f, "civ");
    sweep(s.f.root.path());
}

#[cfg(target_os = "linux")]
#[test]
fn a_lost_steam_runs_hook_is_ended_by_stop_and_by_status() {
    // `stop` ends the hook, then the game that Steam still runs.
    let s = SteamFixture::new();
    let hook = steam_hook(&s);
    assert_success(&s.run(&["start", "civ"]));
    wait_for_claim(&s);
    hook.pid();
    let reaper: u32 = state_value(&s.f.state("civ"), "pid")
        .unwrap()
        .parse()
        .unwrap();
    lose_the_run(&s.f, "civ");
    assert!(alive(reaper));
    let stopped = s.run(&["stop", "civ"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped civ\n", "{}", stderr(&stopped));
    hook.wait_gone();
    wait_for("Steam's game to stop", || !alive(reaper));
    assert_no_record(&s.f, "civ");
    sweep(s.f.root.path());

    // Reading status releases the run, and ends its hook with it.
    let s = SteamFixture::new();
    let hook = steam_hook(&s);
    assert_success(&s.run(&["start", "civ"]));
    wait_for_claim(&s);
    hook.pid();
    lose_the_run(&s.f, "civ");
    assert_success(&s.run(&["status", "civ"]));
    hook.wait_gone();
    let state = s.f.state("civ");
    assert!(state.contains("status = \"stopped\""), "{state}");
    assert!(state.contains("lost = true"), "{state}");
    assert_no_record(&s.f, "civ");
    assert_success(&s.run(&["stop", "civ"]));
    sweep(s.f.root.path());
}

#[cfg(target_os = "linux")]
#[test]
fn a_lost_steam_runs_hook_is_ended_by_validate_fix() {
    let s = SteamFixture::new();
    let hook = steam_hook(&s);
    assert_success(&s.run(&["start", "civ"]));
    wait_for_claim(&s);
    hook.pid();
    hook.child();
    lose_the_run(&s.f, "civ");
    assert!(hook.alive());
    let fixed = s.run(&["validate", "civ", "--fix"]);
    assert_success(&fixed);
    assert!(
        !stderr(&fixed).contains("started hook"),
        "{}",
        stderr(&fixed)
    );
    hook.wait_gone();
    let state = s.f.state("civ");
    assert!(state.contains("status = \"stopped\""), "{state}");
    assert!(state.contains("lost = true"), "{state}");
    assert_no_record(&s.f, "civ");
    // Steam's game is still Steam's to stop.
    assert_success(&s.run(&["stop", "civ"]));
    sweep(s.f.root.path());
}

#[cfg(target_os = "linux")]
#[test]
fn status_logs_a_lost_steam_hook_it_cant_verify() {
    let s = SteamFixture::new();
    let hook = Hook::new(&s.f, "hook");
    s.config(&started(&only_child(&hook)));
    assert_success(&s.run(&["start", "civ"]));
    wait_for_claim(&s);
    let child = hook.child();
    wait_for_shell_exit(&hook);
    wait_for("the hook's record", || {
        s.f.state("civ").contains("[started]")
    });
    lose_the_run(&s.f, "civ");
    let status = s.run(&["status", "civ"]);
    assert_success(&status);
    assert!(
        !stderr(&status).contains("started hook"),
        "{}",
        stderr(&status)
    );
    let log = s.f.log("civ");
    assert!(
        log.contains("wineo: warning: the started hook of the lost run (process group"),
        "{log}"
    );
    assert!(
        alive(child),
        "a hook that couldn't be verified was signaled"
    );
    kill(child);
    assert_no_record(&s.f, "civ");
    assert_success(&s.run(&["stop", "civ"]));
    sweep(s.f.root.path());
}

#[cfg(target_os = "linux")]
#[test]
fn a_second_launch_of_a_running_steam_game_leaves_its_hook_alone() {
    let s = SteamFixture::new();
    let hook = steam_hook(&s);
    assert_success(&s.run(&["start", "civ"]));
    wait_for_claim(&s);
    let pid = hook.pid();
    let again = s.run(&["start", "civ"]);
    assert_success(&again);
    thread::sleep(Duration::from_millis(300));
    assert!(alive(pid));
    assert!(s.f.state("civ").contains("[started]"));
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    assert!(!hook.alive());
    sweep(s.f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_targets_own_hooks_and_hooks_off_leave_started_out() {
    let f = Fixture::new();
    let marker = f.root.path().join("started");
    let hook = format!("touch {}", quoted(&marker));
    let quick = f.root.path().join("bin/quick");
    write_script(&quick, QUICK);
    let config = f.config_dir().join("environments/app.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    for target in ["[targets.app.hooks]\nafter = 'true'\n", "hooks = false\n"] {
        fs::write(
            &config,
            format!(
                "kind = 'native'\n\n{}\n[targets.app]\nexe = {}\n{target}",
                started(&hook),
                toml_string(&quick.display().to_string())
            ),
        )
        .unwrap();
        assert_success(&f.run(&["run", "app"]));
        assert!(!marker.exists(), "{target}");
    }
    // A target's own table can have one of its own.
    fs::write(
        &config,
        format!(
            "kind = 'native'\n\n[targets.app]\nexe = {}\n[targets.app.hooks]\nstarted = {}\n",
            toml_string(&quick.display().to_string()),
            toml_string(&hook)
        ),
    )
    .unwrap();
    assert_success(&f.run(&["run", "app"]));
    assert!(marker.exists());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_started_only_environment_takes_no_locks_and_gets_the_wine_prefix() {
    let f = Fixture::new();
    let prefix = f.root.path().join("wineo-prefix");
    let hook = Hook::new(&f, "hook");
    f.environment(
        "app",
        &(started(&format!(
            "printf '%s' \"$WINEO_PREFIX\" > {}; {}",
            quoted(&prefix),
            hook.command(Term::End)
        )) + "\n[targets.app]\nexe = 'game'\n"),
    );
    assert_success(&f.run(&["start", "app"]));
    hook.pid();
    assert_eq!(
        fs::read_to_string(&prefix).unwrap(),
        f.root.path().join("prefixes/app").display().to_string()
    );
    let lock_dir = f.root.path().join("state/wineo/.locks");
    let files: Vec<_> = fs::read_dir(&lock_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files.len(), 2, "unexpected operation locks: {files:?}");
    assert!(
        !files.iter().any(|file| file.starts_with("admit-")
            || file.starts_with("launch-")
            || file.contains("hook")),
        "a started-only launch took hook locks: {files:?}"
    );
    assert_success(&f.run(&["stop", "app"]));
    hook.wait_gone();
    sweep(f.root.path());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn exec_winetricks_and_installers_never_run_started() {
    let f = Fixture::new();
    let marker = f.root.path().join("started");
    let hook = format!("touch {}", quoted(&marker));
    f.environment(
        "app",
        &(started(&hook) + "\n[targets.app]\nexe = 'exit-0'\n"),
    );
    assert_success(&f.run(&["exec", "app", "exit-0"]));
    write_script(f.root.path().join("bin/winetricks"), "#!/bin/sh\nexit 0\n");
    assert_success(&f.run(&["winetricks", "app", "list-installed"]));
    f.write_template("hooked", &started(&hook));
    assert_success(&f.run(&[
        "new",
        "-n",
        "installer",
        "-t",
        "hooked",
        "--install-exe",
        "exit-0",
    ]));
    thread::sleep(Duration::from_millis(300));
    assert!(!marker.exists());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn without_a_started_hook_the_run_state_and_messages_are_as_before() {
    for mode in ["start", "run"] {
        let f = Fixture::new();
        native(&f, "app", QUICK, "[hooks]\nafter = 'true'\n");
        let launched = f.run(&[mode, "app"]);
        assert_success(&launched);
        f.wait_for_run_end("app", "exited");
        let state = f.state("app");
        assert!(!state.contains("[started]"), "{state}");
        assert!(!stderr(&launched).contains("started hook"));
        assert!(!f.log("app").contains("started hook"));
    }
}
