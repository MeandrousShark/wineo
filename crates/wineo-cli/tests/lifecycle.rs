//! Starting, stopping, and restarting against fake wine and wineserver scripts,
//! so the supervisor is covered without wine installed.

mod common;

use std::fs;
use std::os::unix::fs::symlink;
// Only the Linux-only tests use these.
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::*;

const APP: &str = "[targets.app]\nexe = \"app\"\n";
const NOISY: &str = "[targets.noisy]\nexe = \"noisy\"\n";

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn detached_launch_holds_build_locks_until_the_run_ends() {
    use wineo_core::build_lock::{Kind, try_exclusive};
    use wineo_core::paths::Paths;

    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.install_build("dxvk", "2.0", &["x64", "x32"]);
    f.install_build("vkd3d", "2.0", &["x64", "x86"]);
    f.environment("app", APP);
    assert_success(&f.run(&[
        "set",
        "app",
        "runner=wine-tkg",
        "dxvk=latest",
        "vkd3d=latest",
    ]));
    let paths = Paths::from_lookup(|key| match key {
        "XDG_STATE_HOME" => Some(f.root.path().join("state").into_os_string()),
        other => std::env::var_os(other),
    })
    .unwrap();
    assert_success(&f.run(&["start", "app"]));
    for (kind, name) in [
        (Kind::Runner, "wine-tkg"),
        (Kind::Dxvk, "2.0"),
        (Kind::Vkd3d, "2.0"),
    ] {
        let start = Instant::now();
        assert!(try_exclusive(&paths, kind, name).unwrap().is_none());
        assert!(start.elapsed() < Duration::from_secs(1));
    }
    assert_success(&f.run(&["stop", "app"]));
    wait_for("the supervisor to release its build locks", || {
        [
            (Kind::Runner, "wine-tkg"),
            (Kind::Dxvk, "2.0"),
            (Kind::Vkd3d, "2.0"),
        ]
        .into_iter()
        .all(|(kind, name)| try_exclusive(&paths, kind, name).unwrap().is_some())
    });
}

#[test]
#[ignore = "runs real Wine and winetricks"]
fn declarative_winetricks_runs_once_against_real_wine() {
    let f = Fixture::real();
    assert_success(&f.run(&["new", "-n", "verbs"]));
    assert_success(&f.run(&["set", "verbs", "targets.app.exe=cmd"]));
    assert_success(&f.run(&["set", "verbs", "targets.app.args=[\"/c\",\"exit\"]"]));
    assert_success(&f.run(&["set", "verbs", "winetricks=[\"win10\"]"]));
    let first = f.run(&["run", "verbs"]);
    assert_success(&first);
    assert!(stderr(&first).contains("Installing win10 with winetricks"));
    let second = f.run(&["run", "verbs"]);
    assert_success(&second);
    assert!(!stderr(&second).contains("Installing win10 with winetricks"));
}

/// The soft and hard "Max core file size" from the text of a /proc limits file
/// or a line of it.
#[cfg(target_os = "linux")]
fn core_limits(text: &str) -> (String, String) {
    let line = text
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
fn own_core_limits() -> (String, String) {
    core_limits(&fs::read_to_string("/proc/self/limits").unwrap())
}

#[cfg(target_os = "linux")]
#[test]
fn a_started_program_keeps_the_inherited_core_limit() {
    let f = Fixture::new();
    f.environment("app", "[targets.app]\nexe = \"corelimit\"\n");
    assert_success(&f.run(&["start", "app"]));
    let recorded = f.root.path().join("prefixes/app/core-limit");
    wait_for("the program to record its core limit", || recorded.exists());
    // Written whole by one redirect, but give a slow machine a moment.
    wait_for("the core limit line", || {
        fs::read_to_string(&recorded).is_ok_and(|text| !text.is_empty())
    });
    assert_eq!(
        core_limits(&fs::read_to_string(&recorded).unwrap()),
        own_core_limits()
    );
    assert_success(&f.run(&["stop", "app"]));
}

#[cfg(target_os = "linux")]
#[test]
fn prefix_creation_gets_a_soft_core_limit_of_one() {
    let hard = own_core_limits().1;
    // A hard limit of 0 leaves no room for a soft limit of 1.
    if hard == "0" {
        return;
    }
    let f = Fixture::new();
    let output = f
        .wineo()
        .env("WINEO_TEST_RECORD_CORE", "1")
        .args(["new", "-n", "game"])
        .output()
        .unwrap();
    assert_success(&output);
    let recorded =
        fs::read_to_string(f.root.path().join("data/wineo/prefixes/game/core-limit")).unwrap();
    assert_eq!(core_limits(&recorded), ("1".to_owned(), hard));
}

#[cfg(target_os = "linux")]
#[test]
fn attached_exec_gets_a_soft_core_limit_of_one() {
    let hard = own_core_limits().1;
    // A hard limit of 0 leaves no room for a soft limit of 1.
    if hard == "0" {
        return;
    }
    let f = Fixture::new();
    f.environment("app", APP);
    assert_success(&f.run(&["exec", "app", "quiet-corelimit"]));
    let recorded = fs::read_to_string(f.root.path().join("prefixes/app/core-limit")).unwrap();
    assert_eq!(core_limits(&recorded), ("1".to_owned(), hard));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn start_then_stop() {
    let f = Fixture::new();
    f.environment("app", APP);

    let started = f.run(&["start", "app"]);
    assert_success(&started);
    assert_eq!(stdout(&started), "Started app\n");
    let state = f.state("app");
    assert!(state.contains("status = \"running\""), "{state}");
    assert!(state.contains("mode = \"detached\""), "{state}");
    wait_for("the program's output in the log", || {
        f.log("app").contains("fake wine: app")
    });

    let again = f.run(&["start", "app"]);
    assert_success(&again);
    assert_eq!(stderr(&again), "app is already running\n");
    let with_options = f.run(&["start", "app", "-e", "FAKE_VAR=1"]);
    assert_success(&with_options);
    assert!(
        stderr(&with_options).contains("options weren't applied"),
        "{}",
        stderr(&with_options)
    );

    let stopped = f.run(&["stop", "app"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped app\n");
    let state = f.state("app");
    assert!(state.contains("status = \"stopped\""), "{state}");
    assert!(!f.fake_program_running("app"));
    let log = f.log("app");
    assert!(
        log.contains("wineo: stopping, asking programs to close"),
        "{log}"
    );
    assert!(!log.contains("killing"), "{log}");
    let stats_log = f.read_stats_log("app");
    assert_eq!(stats_log.lines().count(), 1, "{stats_log}");
    assert!(stats_log.contains("\"end\":\"stopped\""), "{stats_log}");

    let not_running = f.run(&["stop", "app"]);
    assert_success(&not_running);
    assert_eq!(stderr(&not_running), "app is not running\n");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn start_reconciles_a_desktop_setting_added_by_hand() {
    let f = Fixture::new();
    f.environment("app", "[targets.app]\nexe = \"exit-0\"\n");

    assert_success(&f.run(&["start", "app"]));
    f.wait_for_run_end("app", "exited");
    let stats_log = f.read_stats_log("app");
    assert_eq!(stats_log.lines().count(), 1, "{stats_log}");
    assert!(stats_log.contains("\"end\":\"exited\""), "{stats_log}");

    let config = f.config_dir().join("environments/app.toml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("desktop = true\n");
    fs::write(&config, text).unwrap();

    let started = f.run(&["start", "app"]);
    assert_success(&started);
    assert!(
        f.root
            .path()
            .join("data/applications/wineo-app-app.desktop")
            .is_file()
    );
    assert!(
        stderr(&started).contains("Added a desktop entry for app in app"),
        "{}",
        stderr(&started)
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_program_exiting_on_its_own_records_its_code() {
    let f = Fixture::new();
    f.environment("app", "[targets.fail]\nexe = \"exit-3\"\n");

    assert_success(&f.run(&["start", "app"]));
    f.wait_for_run_end("app", "failed");
    let state = f.state("app");
    assert!(state.contains("exit_code = 3"), "{state}");
    assert!(state.contains("program_exited_at"), "{state}");
    assert!(state.contains("ended_at"), "{state}");
    let stats_log = f.read_stats_log("app");
    assert_eq!(stats_log.lines().count(), 1, "{stats_log}");
    assert!(stats_log.contains("\"end\":\"failed\""), "{stats_log}");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn restart_reuses_previous_options_until_new_ones_are_given() {
    let f = Fixture::new();
    f.environment("app", APP);

    let restarted = f.run(&["restart", "app", "-e", "FAKE_VAR=first", "--", "-windowed"]);
    assert_success(&restarted);
    assert_eq!(stdout(&restarted), "Started app\n");
    wait_for("the first run's output", || {
        f.log("app").contains("FAKE_VAR=first")
    });
    assert!(f.log("app").contains("fake wine: app -windowed"));

    let restarted = f.run(&["restart", "app"]);
    assert_success(&restarted);
    assert_eq!(stdout(&restarted), "Restarted app\n");
    wait_for("the second run's output", || {
        f.log("app").contains("FAKE_VAR=first")
    });
    assert!(f.log("app").contains("fake wine: app -windowed"));
    let previous = fs::read_to_string(f.runtime("app").previous_log_path()).unwrap();
    assert!(previous.contains("wineo: stopping"), "{previous}");

    assert_success(&f.run(&["restart", "app", "-e", "FAKE_VAR=second"]));
    wait_for("the third run's output", || {
        f.log("app").contains("FAKE_VAR=second")
    });
    let log = f.log("app");
    assert!(!log.contains("-windowed"), "{log}");
    assert!(f.state("app").contains("status = \"running\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn restart_checks_the_launch_before_stopping() {
    let f = Fixture::new();
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app"]));

    let restarted = f.run(&["restart", "app", "--target", "nope"]);
    assert!(!restarted.status.success());
    assert!(
        stderr(&restarted).contains("has no target `nope`"),
        "{}",
        stderr(&restarted)
    );
    assert!(f.runtime("app").is_running().unwrap());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn starting_another_target_while_running_is_an_error() {
    let f = Fixture::new();
    f.environment(
        "app",
        "[targets.a]\nexe = \"app\"\ndefault = true\n[targets.b]\nexe = \"app\"\n",
    );
    assert_success(&f.run(&["start", "app"]));

    let other = f.run(&["start", "app", "--target", "b"]);
    assert!(!other.status.success());
    assert!(
        stderr(&other).contains("already running target `a`"),
        "{}",
        stderr(&other)
    );
    assert_success(&f.run(&["start", "app", "--target", "a"]));
}

/// A supervisor that lets go of the run without finishing it, here by dying
/// mid-stop, leaves it lost, so `stop` cleans it up as one rather than
/// calling it stopped while the program runs on.
#[test]
fn a_stop_whose_supervisor_leaves_the_run_live_cleans_it_up_as_lost() {
    let f = Fixture::new();
    f.global_config("stop_timeout = 30\n");
    f.environment("app", "[targets.stubborn]\nexe = \"stubborn\"\n");
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    let supervisor = f.runtime("app").holder_pid().unwrap().unwrap();

    let stopping = KillOnDrop::new(
        f.wineo()
            .args(["stop", "app"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for("the request to close", || {
        f.log("app").contains("wineo: stopping")
    });
    let killed = Command::new("kill")
        .args(["-KILL", &supervisor.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());

    let stopped = stopping.wait_with_output().unwrap();
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "");
    assert!(
        stderr(&stopped)
            .contains("wineo lost track of app's last run, so it killed anything left behind"),
        "{}",
        stderr(&stopped)
    );
    assert!(!f.fake_program_running("app"));
    assert!(f.state("app").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_kills_what_ignores_a_request_to_close() {
    let f = Fixture::new();
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(f.config_dir().join("config.toml"), "stop_timeout = 1\n").unwrap();
    f.environment("app", "[targets.stubborn]\nexe = \"stubborn\"\n");
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let began = Instant::now();
    assert_success(&f.run(&["stop", "app"]));
    assert!(began.elapsed() >= Duration::from_secs(1));
    assert!(!f.fake_program_running("app"));
    let log = f.log("app");
    assert!(log.contains("wineo: stopping"), "{log}");
    assert!(
        log.contains("wineo: killing everything left in the prefix"),
        "{log}"
    );
    assert!(f.state("app").contains("status = \"stopped\""));
}

#[cfg(target_os = "linux")]
#[test]
fn dropping_the_fixture_kills_fakes_whose_config_is_gone() {
    let f = Fixture::new();
    f.environment("app", "[targets.app]\nexe = \"app\"\n");
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    let pids: Vec<String> = fs::read_to_string(f.prefix("app").join("fake-pids"))
        .unwrap()
        .split_whitespace()
        .map(|pid| format!("/proc/{pid}"))
        .collect();
    assert_eq!(pids.len(), 2);
    // A stop by name has nothing to find without the config.
    fs::remove_file(f.config_dir().join("environments/app.toml")).unwrap();

    drop(f);

    wait_for("the fake programs to be gone", || {
        pids.iter().all(|pid| !Path::new(pid).exists())
    });
}

/// A program killed outright, as by a crash or the OOM killer, leaves wineo
/// holding it as a zombie while `wineserver -w` decides the prefix is idle,
/// which the fake does by taking a zombie for gone and ending what's left.
#[test]
fn a_program_killed_outright_ends_its_run_once_the_prefix_is_idle() {
    let f = Fixture::new();
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    let pids: Vec<u32> = fs::read_to_string(f.prefix("app").join("fake-pids"))
        .unwrap()
        .split_whitespace()
        .map(|pid| pid.parse().unwrap())
        .collect();
    let [program, sleeper] = pids[..] else {
        panic!("unexpected fake-pids {pids:?}");
    };
    let killed = Command::new("kill")
        .args(["-KILL", &program.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());

    f.wait_for_run_end("app", "failed");
    assert!(!f.fake_program_running("app"));
    wait_for("the program's sleeper to end", || !process_running(sleeper));
}

#[cfg(target_os = "linux")]
#[test]
fn a_guard_leaves_the_group_of_a_leader_that_was_already_reaped() {
    let dir = tempfile::tempdir().unwrap();
    let recorded = dir.path().join("leftover");
    // The leader exits at once and leaves a sleeper in its group.
    let mut leader = KillOnDrop::group(
        Command::new("sh")
            .args(["-c", "sleep 30 & echo $! >\"$1\"", "sh"])
            .arg(&recorded)
            .process_group(0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_for("the sleeper to be recorded", || {
        fs::read_to_string(&recorded).is_ok_and(|text| text.ends_with('\n'))
    });
    let sleeper = fs::read_to_string(&recorded).unwrap().trim().to_owned();
    // Held from before anything can reap the sleeper, so the cleanup below
    // can't signal a process that reused its number.
    let sleeper_fd = rustix::process::pidfd_open(
        rustix::process::Pid::from_raw(sleeper.parse().unwrap()).unwrap(),
        rustix::process::PidfdFlags::empty(),
    )
    .unwrap();
    leader.wait().unwrap();

    // The leader's number is free to be reused once it is reaped, so the
    // guard must not signal the group it led.
    drop(leader);

    // A signalled process takes a moment to die, and a dead one lingers as a
    // zombie until reaped, so look after giving a kill time to land.
    thread::sleep(Duration::from_millis(300));
    let state = fs::read_to_string(format!("/proc/{sleeper}/stat")).unwrap_or_default();
    let state = state.rsplit(')').next().unwrap_or("").trim_start();
    assert!(state.starts_with('S'), "the guard killed the old group");
    let _ = rustix::process::pidfd_send_signal(&sleeper_fd, rustix::process::Signal::TERM);
}

#[cfg(target_os = "linux")]
#[test]
fn the_fake_sweep_finds_fakes_through_a_symlinked_root() {
    use std::os::unix::process::ExitStatusExt;

    let dir = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(dir.path()).unwrap().join("real");
    let prefix = real.join("prefixes/app");
    fs::create_dir_all(&prefix).unwrap();
    let link = dir.path().join("link");
    symlink(&real, &link).unwrap();

    // wineo hands Wine the canonical prefix, however the root was reached.
    // Spawn can return before the child's exec swaps in its own memory, and
    // until then its environment reads as this test's, with no WINEPREFIX,
    // so the sweep would take it for a stranger. A fake wine's `sleep` never
    // has that gap, since its script already carries the prefix.
    let fake = |wineprefix: &Path| {
        let child = KillOnDrop::new(
            Command::new("sleep")
                .arg("30")
                .env("WINEPREFIX", wineprefix)
                .spawn()
                .unwrap(),
        );
        let wanted = format!("WINEPREFIX={}", wineprefix.display()).into_bytes();
        let environment = format!("/proc/{}/environ", child.id());
        wait_for("the fake to show its prefix", || {
            fs::read(&environment)
                .unwrap_or_default()
                .split(|byte| *byte == 0)
                .any(|var| var == wanted)
        });
        child
    };
    let mut ours = fake(&prefix);
    let mut stranger = fake(dir.path());
    fs::write(
        prefix.join("fake-pids"),
        format!("{} {}\n", ours.id(), stranger.id()),
    )
    .unwrap();

    kill_fake_programs(&link);

    assert_eq!(ours.wait().unwrap().signal(), Some(9));
    assert!(stranger.try_wait().unwrap().is_none(), "it was signalled");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn force_stop_kills_right_away() {
    let f = Fixture::new();
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(f.config_dir().join("config.toml"), "stop_timeout = 30\n").unwrap();
    f.environment("app", "[targets.stubborn]\nexe = \"stubborn\"\n");
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let began = Instant::now();
    let stopped = f.run(&["stop", "--force", "app"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped app\n");
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(!f.fake_program_running("app"));
    let log = f.log("app");
    assert!(!log.contains("wineo: stopping"), "{log}");
    assert!(log.contains("wineo: killing"), "{log}");
    assert!(f.state("app").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn force_stop_catches_a_program_that_was_still_starting() {
    let f = Fixture::new();
    f.environment("app", "[targets.slow]\nexe = \"slow\"\n");
    assert_success(&f.run(&["start", "app"]));

    let began = Instant::now();
    let stopped = f.run(&["stop", "--force", "app"]);
    assert_success(&stopped);
    assert!(began.elapsed() < Duration::from_secs(5));
    assert!(!f.fake_program_running("app"));
    assert!(f.state("app").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn start_reports_wine_failing_to_spawn() {
    let f = Fixture::new();
    f.environment("app", APP);
    let wine = f.root.path().join("bin/wine");
    write_script(&wine, "#!/nonexistent/interpreter\n");

    let started = f.run(&["start", "app"]);
    assert!(!started.status.success());
    assert!(
        stderr(&started).contains("failed to start app: failed to start wine"),
        "{}",
        stderr(&started)
    );
    assert_eq!(f.state("app"), "");
    assert!(!f.runtime("app").is_running().unwrap());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_ends_an_attached_run() {
    let f = Fixture::new();
    f.environment("app", APP);
    let run = f
        .wineo()
        .args(["run", "app"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the attached run to start", || {
        f.fake_program_running("app")
    });
    assert!(f.state("app").contains("mode = \"attached\""));

    let stopped = f.run(&["stop", "app"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped app\n");
    let output = run.wait_with_output().unwrap();
    assert_success(&output);
    assert!(stdout(&output).contains("fake wine: app"));
    assert!(
        stderr(&output).contains("Stopping app, press Ctrl+C again to force it"),
        "{}",
        stderr(&output)
    );
    assert!(f.state("app").contains("status = \"stopped\""));
    let stats_log = f.read_stats_log("app");
    assert_eq!(
        stats_log.lines().count(),
        1,
        "an attached run appends one session too: {stats_log}"
    );
    assert!(stats_log.contains("\"end\":\"stopped\""), "{stats_log}");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_cleans_up_after_a_dead_supervisor() {
    let f = Fixture::new();
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    // Simulates a heartbeat recorded a moment before the crash, so the lost
    // session can be checked to end there rather than at cleanup time.
    let heartbeat_at = jiff::Timestamp::now();
    let state_path = f.runtime("app").dir().join("state.toml");
    let state_text = fs::read_to_string(&state_path).unwrap();
    // Inserted before any `[table]` header, so it lands as a top-level key
    // rather than one nested under `[runner]`.
    let at = state_text.find("\n[").unwrap_or(state_text.len());
    let mut state_text = state_text;
    state_text.insert_str(at, &format!("\nheartbeat_at = \"{heartbeat_at}\""));
    fs::write(&state_path, state_text).unwrap();

    let supervisor = f.runtime("app").holder_pid().unwrap().unwrap();
    let killed = Command::new("kill")
        .args(["-KILL", &supervisor.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    wait_for("the lock to be released", || {
        !f.runtime("app").is_running().unwrap()
    });
    assert!(f.runtime("app").status().unwrap().lost);
    assert!(f.fake_program_running("app"));

    let stopped = f.run(&["stop", "app"]);
    assert_success(&stopped);
    assert!(
        stderr(&stopped).contains("lost track"),
        "{}",
        stderr(&stopped)
    );
    assert!(!f.fake_program_running("app"));
    assert!(f.state("app").contains("status = \"stopped\""));
    let stats_log = f.read_stats_log("app");
    assert_eq!(stats_log.lines().count(), 1, "{stats_log}");
    assert!(stats_log.contains("\"end\":\"lost\""), "{stats_log}");
    assert!(
        stats_log.contains(&format!("\"ended_at\":\"{heartbeat_at}\"")),
        "{stats_log}"
    );

    // The cleanup happens once, so a later stop leaves the prefix alone.
    let again = f.run(&["stop", "app"]);
    assert_success(&again);
    assert_eq!(stderr(&again), "app is not running\n");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn an_untracked_lost_run_stays_blocked_without_signaling_its_group() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.environment("other", APP);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let supervisor = f.runtime("app").holder_pid().unwrap().unwrap();
    let killed = Command::new("kill")
        .args(["-KILL", &supervisor.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    wait_for("the run lock to be released", || {
        !f.runtime("app").is_running().unwrap()
    });

    let state_path = f.runtime("app").dir().join("state.toml");
    let current = fs::read_to_string(&state_path).unwrap();
    let legacy = current
        .lines()
        .filter(|line| {
            !line.starts_with("boot_id = ")
                && !line.starts_with("leader_start = ")
                && !line.starts_with("prefix = ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&state_path, legacy).unwrap();

    let stopped = f.run(&["stop", "app"]);
    let still_running = f.fake_program_running("app");
    let still_lost = f.state("app").contains("status = \"running\"");
    let refused = f.run(&["start", "app"]);
    let other = f.run(&["exec", "other", "exit-0"]);

    fs::write(&state_path, current).unwrap();
    let cleanup = f.run(&["stop", "app"]);
    let stopped_running = !f.fake_program_running("app");
    assert!(!stopped.status.success());
    assert!(
        stderr(&stopped).contains("could not confirm ownership"),
        "{}",
        stderr(&stopped)
    );
    assert!(still_running, "stop signaled an untracked group");
    assert!(still_lost);
    assert!(!refused.status.success());
    assert_success(&other);
    assert_success(&cleanup);
    assert!(stopped_running);
    assert!(f.state("app").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_corrupt_state_file_keeps_lost_run_cleanup_blocked() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.environment("other", APP);
    let state = f.runtime("app").dir().join("state.toml");
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(&state, "").unwrap();
    fs::write(f.runtime("app").log_path(), "old output\n").unwrap();

    let logs = f.run(&["logs", "app"]);
    assert_success(&logs);
    assert_eq!(stdout(&logs), "old output\n");
    let stopped = f.run(&["stop", "app"]);
    assert!(!stopped.status.success());
    assert!(
        stderr(&stopped).contains("state") && stderr(&stopped).contains("remove"),
        "{}",
        stderr(&stopped)
    );
    let started = f.run(&["start", "app"]);
    assert!(!started.status.success());
    assert!(!f.fake_program_running("app"));
    assert_success(&f.run(&["exec", "other", "exit-0"]));

    fs::remove_file(&state).unwrap();
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    let stopped = f.run(&["stop", "app"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped app\n");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_broken_global_config_does_not_block_stop() {
    let f = Fixture::new();
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    fs::write(f.config_dir().join("config.toml"), "typo_key = 1\n").unwrap();

    let stopped = f.run(&["stop", "app"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped app\n");
    assert!(
        stderr(&stopped).contains("warning: using default settings: invalid config"),
        "{}",
        stderr(&stopped)
    );
    assert!(!f.fake_program_running("app"));
}

// Deliberate under plan 0053: stopping a run never waits on a config it
// can't read, so it stops with the default timeout and says why.
#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_goes_on_with_defaults_for_a_global_config_it_refuses_elsewhere() {
    for (config, hint) in [
        (
            "typo_key = 1\n",
            "A newer version of wineo may have written it; update wineo or remove the key.",
        ),
        (
            "schema_version = 2\n",
            "A newer version of wineo wrote it; update wineo to use this file.",
        ),
    ] {
        let f = Fixture::new();
        f.environment("app", APP);
        assert_success(&f.run(&["start", "app"]));
        wait_for("the program to start", || f.fake_program_running("app"));
        fs::write(f.config_dir().join("config.toml"), config).unwrap();

        let stopped = f.run(&["stop", "app"]);
        assert_success(&stopped);
        assert_eq!(stdout(&stopped), "Stopped app\n");
        let message = stderr(&stopped);
        assert_eq!(
            message.matches("warning: using default settings: ").count(),
            1,
            "{config}: {message}"
        );
        assert_eq!(message.matches(hint).count(), 1, "{config}: {message}");
        assert!(!f.fake_program_running("app"));
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_of_an_idle_environment_goes_on_with_defaults_for_an_unreadable_global_config() {
    for config in ["typo_key = 1\n", "schema_version = 2\n"] {
        let f = Fixture::new();
        f.environment("app", APP);
        fs::write(f.config_dir().join("config.toml"), config).unwrap();

        let stopped = f.run(&["stop", "app"]);
        assert_success(&stopped);
        let message = stderr(&stopped);
        assert_eq!(
            message.matches("warning: using default settings: ").count(),
            1,
            "{config}: {message}"
        );
        assert!(message.contains("app is not running"), "{message}");
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn following_logs_ends_with_the_run() {
    let f = Fixture::new();
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let mut follow = f
        .wineo()
        .args(["logs", "app", "-f"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    assert_success(&f.run(&["stop", "app"]));

    wait_for("logs -f to exit", || {
        matches!(follow.try_wait(), Ok(Some(_)))
    });
    let output = follow.wait_with_output().unwrap();
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("fake wine: app"), "{text}");
    assert!(
        text.contains("wineo: stopping, asking programs to close"),
        "{text}"
    );
}

#[test]
#[ignore = "runs wine and opens notepad"]
fn start_status_logs_restart_and_stop_with_real_wine() {
    let f = Fixture::real();
    assert_success(&f.run(&["new", "-n", "notepad"]));
    assert_success(&f.run(&["set", "notepad", "targets.notepad.exe=notepad"]));

    let started = f.run(&["start", "notepad"]);
    assert_success(&started);
    assert_eq!(stdout(&started), "Started notepad\n");
    // Let notepad open its window, so it can be asked to close.
    thread::sleep(Duration::from_secs(3));

    let status = f.run(&["status"]);
    assert_success(&status);
    assert!(
        stdout(&status).starts_with("notepad "),
        "{}",
        stdout(&status)
    );
    let status = stdout(&f.run(&["status", "notepad"]));
    assert!(status.starts_with("notepad: running since "), "{status}");
    assert!(status.contains("  runner      wine (wine-"), "{status}");
    let list = stdout(&f.run(&["list"]));
    assert!(list.contains("running"), "{list}");
    assert_success(&f.run(&["logs", "notepad", "-n", "5"]));

    let restarted = f.run(&["restart", "notepad"]);
    assert_success(&restarted);
    assert_eq!(stdout(&restarted), "Restarted notepad\n");
    let previous = fs::read_to_string(f.runtime("notepad").previous_log_path()).unwrap();
    assert!(previous.contains("wineo: stopping"), "{previous}");
    thread::sleep(Duration::from_secs(3));

    let stopped = f.run(&["stop", "notepad"]);
    assert_success(&stopped);
    assert_eq!(stdout(&stopped), "Stopped notepad\n");
    let status = stdout(&f.run(&["status", "notepad"]));
    assert!(status.starts_with("notepad: stopped at "), "{status}");

    assert_success(&f.run(&["start", "notepad"]));
    thread::sleep(Duration::from_secs(3));
    let closed = f.run(&["exec", "notepad", "taskkill", "/im", "notepad.exe"]);
    assert_success(&closed);
    wait_for("notepad's run to end", || {
        !f.runtime("notepad").is_running().unwrap()
    });
    let status = stdout(&f.run(&["status", "notepad"]));
    assert!(
        status.starts_with("notepad: exited with code 0 at "),
        "{status}"
    );

    let applications = f.root.path().join("data/applications");
    let entries: Vec<_> = fs::read_dir(&applications)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    assert!(entries.is_empty(), "{entries:?}");
}

#[cfg(target_os = "linux")]
fn gamescope_available() -> bool {
    if find_on_path("gamescope").is_some() {
        true
    } else {
        eprintln!("skipping: gamescope is not on PATH");
        false
    }
}

#[cfg(target_os = "linux")]
fn program_in_group(group: u32, name: &str) -> bool {
    fs::read_dir("/proc").unwrap().flatten().any(|entry| {
        let path = entry.path();
        let Ok(stat) = fs::read_to_string(path.join("stat")) else {
            return false;
        };
        let Some((_, fields)) = stat.rsplit_once(") ") else {
            return false;
        };
        let process_group = fields
            .split_whitespace()
            .nth(2)
            .and_then(|id| id.parse::<u32>().ok());
        process_group == Some(group)
            && fs::read_to_string(path.join("comm")).is_ok_and(|comm| comm.trim().starts_with(name))
    })
}

#[cfg(target_os = "linux")]
fn gamescope_in_group(group: u32) -> bool {
    program_in_group(group, "gamescope")
}

#[cfg(target_os = "linux")]
fn stopped_gamescope(f: &Fixture, name: &str) {
    let group = f
        .state(name)
        .lines()
        .find_map(|line| line.strip_prefix("group = "))
        .unwrap()
        .parse::<u32>()
        .unwrap();
    assert!(
        gamescope_in_group(group),
        "gamescope did not join the run's group"
    );
    assert_success(&f.run(&["stop", name]));
    wait_for("gamescope to exit", || !gamescope_in_group(group));
    assert!(f.state(name).contains("status = \"stopped\""));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "runs system Wine and headless gamescope"]
fn a_real_wine_launcher_hands_off_under_headless_gamescope() {
    if !gamescope_available() || find_on_path("wine").is_none() {
        eprintln!("skipping: system Wine is not on PATH");
        return;
    }
    let f = Fixture::real();
    assert_success(&f.run(&["new", "-n", "headless-wine"]));
    let config = f.config_dir().join("environments/headless-wine.toml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("\n[gamescope]\nargs = [\"--backend\", \"headless\"]\n");
    fs::write(config, text).unwrap();
    assert_success(&f.run(&["set", "headless-wine", "targets.handoff.exe=cmd"]));
    assert_success(&f.run(&[
        "set",
        "headless-wine",
        "targets.handoff.args=['/c', 'start /b ping -n 30 127.0.0.1 & echo launcher-finished']",
    ]));
    assert_success(&f.run(&["start", "headless-wine", "--target", "handoff"]));
    wait_for("Wine launcher to finish", || {
        f.log("headless-wine").contains("launcher-finished")
    });
    thread::sleep(Duration::from_secs(2));
    let group = f
        .state("headless-wine")
        .lines()
        .find_map(|line| line.strip_prefix("group = "))
        .unwrap()
        .parse::<u32>()
        .unwrap();
    assert!(
        program_in_group(group, "ping.exe"),
        "{}",
        f.log("headless-wine")
    );
    assert!(
        f.runtime("headless-wine").is_running().unwrap(),
        "{}",
        f.log("headless-wine")
    );
    stopped_gamescope(&f, "headless-wine");
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "runs umu/Proton and headless gamescope"]
fn a_real_proton_target_stops_headless_gamescope() {
    if !gamescope_available() {
        return;
    }
    if std::env::var_os("WINEO_TEST_PROTON").is_none() || find_on_path("umu-run").is_none() {
        eprintln!("skipping: set WINEO_TEST_PROTON and install umu-run");
        return;
    }
    let f = Fixture::real();
    let runner = real_proton(&f);
    assert_success(&f.run(&["new", "-n", "headless-proton", "--runner", &runner]));
    let config = f.config_dir().join("environments/headless-proton.toml");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("\n[gamescope]\nargs = [\"--backend\", \"headless\"]\n");
    fs::write(config, text).unwrap();
    assert_success(&f.run(&["set", "headless-proton", "targets.ping.exe=ping"]));
    assert_success(&f.run(&[
        "set",
        "headless-proton",
        "targets.ping.args=['-n', '30', '127.0.0.1']",
    ]));
    assert_success(&f.run(&["start", "headless-proton", "--target", "ping"]));
    wait_for("Proton gamescope to run", || {
        f.state("headless-proton")
            .lines()
            .find_map(|line| line.strip_prefix("group = "))
            .and_then(|id| id.parse::<u32>().ok())
            .is_some_and(gamescope_in_group)
    });
    stopped_gamescope(&f, "headless-proton");
}

impl Fixture {
    fn resets(&self, name: &str) -> u64 {
        let mut path = self.runtime(name).log_path().into_os_string();
        path.push(".reset");
        fs::read_to_string(PathBuf::from(path))
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(0)
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn an_oversized_log_is_cleared_while_the_run_goes_on() {
    let f = Fixture::new();
    f.global_config("log_limit_mb = 1\n");
    f.environment("noisy", NOISY);
    assert_success(&f.run(&["start", "noisy"]));

    wait_for("the log to be cleared", || f.resets("noisy") > 0);
    assert_success(&f.run(&["stop", "noisy"]));

    let text = f.log("noisy");
    assert!(
        text.contains("wineo: the log passed 1 MB; all output before this reset was dropped"),
        "{}",
        &text[..text.len().min(400)]
    );
    // Far less than the four megabytes the program wrote. Not a hard bound:
    // output between two checks can push it past the limit for a while.
    assert!(text.len() < 4 * 1024 * 1024, "{} bytes kept", text.len());
    // The second burst was written after the first reset, so the cap kept going.
    assert!(f.resets("noisy") >= 2, "only {} resets", f.resets("noisy"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_disabled_log_limit_keeps_everything() {
    let f = Fixture::new();
    f.global_config("log_limit_mb = 0\n");
    f.environment("noisy", NOISY);
    assert_success(&f.run(&["start", "noisy"]));

    // Waits for the whole second burst, so a cap would have had every chance.
    wait_for("both bursts to be written", || {
        f.log("noisy").len() > 4 * 1024 * 1024
    });
    assert_success(&f.run(&["stop", "noisy"]));

    assert_eq!(f.resets("noisy"), 0);
    assert!(!f.log("noisy").contains("all output before this reset"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_previous_log_is_left_at_whatever_size_it_was() {
    let f = Fixture::new();
    f.global_config("log_limit_mb = 0\n");
    f.environment("noisy", NOISY);
    assert_success(&f.run(&["start", "noisy"]));
    wait_for("both bursts to be written", || {
        f.log("noisy").len() > 4 * 1024 * 1024
    });
    assert_success(&f.run(&["stop", "noisy"]));

    // The next run's cap has nothing to say about the log before it.
    f.global_config("log_limit_mb = 1\n");
    f.environment("app", APP);
    assert_success(&f.run(&["start", "noisy"]));
    wait_for("the new log to be cleared", || f.resets("noisy") > 0);
    assert_success(&f.run(&["stop", "noisy"]));

    let previous = fs::read_to_string(f.runtime("noisy").previous_log_path()).unwrap();
    assert!(previous.len() > 4 * 1024 * 1024, "{} bytes", previous.len());
    assert!(!previous.contains("all output before this reset"));
    // And each run counts its own resets.
    assert!(f.resets("noisy") >= 1);
}

#[test]
#[ignore = "runs wine and opens notepad"]
fn an_oversized_real_wine_log_is_cleared() {
    let f = Fixture::real();
    f.global_config("log_limit_mb = 1\n");
    assert_success(&f.run(&["new", "-n", "notepad"]));
    assert_success(&f.run(&["set", "notepad", "targets.notepad.exe=notepad"]));
    assert_success(&f.run(&["start", "notepad", "-e", "WINEDEBUG=+all"]));

    wait_for("wine's debug output to pass the limit", || {
        f.resets("notepad") > 0
    });
    assert_success(&f.run(&["stop", "notepad"]));
    assert!(
        f.log("notepad")
            .contains("wineo: the log passed 1 MB; all output before this reset was dropped")
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn the_cap_keeps_going_while_background_processes_write() {
    let f = Fixture::new();
    f.global_config("log_limit_mb = 1\n");
    f.environment("bg", "[targets.bg]\nexe = \"noisy-exit\"\n");
    assert_success(&f.run(&["start", "bg"]));

    // The program is gone before any of this is written, so everything that
    // passes the limit comes from what it left running in the prefix.
    wait_for("the program to exit", || {
        f.state("bg").contains("program_exited_at")
    });
    wait_for("the log to be cleared", || f.resets("bg") > 0);

    f.run(&["stop", "bg"]);
    assert!(
        f.log("bg")
            .contains("wineo: the log passed 1 MB; all output before this reset was dropped")
    );
}

#[test]
fn the_log_limit_is_a_global_setting() {
    let f = Fixture::new();
    assert_success(&f.run(&["set", "--global", "log_limit_mb=100"]));
    assert!(
        fs::read_to_string(f.config_dir().join("config.toml"))
            .unwrap()
            .contains("log_limit_mb = 100")
    );
    // It parses back, so the next start picks it up rather than erroring.
    let shown = f.run(&["config"]);
    assert_success(&shown);
    assert!(
        stdout(&shown).contains("log_limit_mb = 100"),
        "{}",
        stdout(&shown)
    );
    assert_success(&f.run(&["set", "--global", "--unset", "log_limit_mb"]));
    assert!(
        !fs::read_to_string(f.config_dir().join("config.toml"))
            .unwrap()
            .contains("log_limit_mb")
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_custom_runner_drives_a_whole_run() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.environment_with_runner("app", "wine-tkg", APP);

    // No fakes on PATH, so only the runners root can supply wine.
    assert_success(&f.run_without_fakes(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let listed = f.run_without_fakes(&["runners"]);
    assert_success(&listed);
    assert!(stdout(&listed).contains("wine-tkg"), "{}", stdout(&listed));

    let shown = f.run_without_fakes(&["status", "app"]);
    assert_success(&shown);
    assert!(stdout(&shown).contains("wine-tkg"), "{}", stdout(&shown));

    assert_success(&f.run_without_fakes(&["stop", "app"]));
    assert!(!f.fake_program_running("app"));
    // The fake wine says so in the log, so this could not have been system wine.
    assert!(f.log("app").contains("fake wine: app"), "{}", f.log("app"));
}

#[test]
fn runners_lists_the_system_wine_and_what_is_installed() {
    let f = Fixture::new();
    let listed = f.run(&["runners"]);
    assert_success(&listed);
    // Nothing installed yet, so it says where to put one.
    assert!(stderr(&listed).contains("runners"), "{}", stderr(&listed));
    assert!(stdout(&listed).starts_with("wine"), "{}", stdout(&listed));

    f.install_runner("wine-tkg");
    fs::create_dir_all(f.root.path().join("data/wineo/runners/broken/bin")).unwrap();

    let listed = f.run(&["runners"]);
    assert_success(&listed);
    assert!(stdout(&listed).contains("wine-tkg"), "{}", stdout(&listed));
    assert!(!stdout(&listed).contains("broken"), "{}", stdout(&listed));

    let all = f.run(&["runners", "--all"]);
    assert_success(&all);
    assert!(stdout(&all).contains("broken"), "{}", stdout(&all));
    assert!(stdout(&all).contains("no bin/wine"), "{}", stdout(&all));
}

#[test]
fn new_checks_the_runner_before_creating_anything() {
    let f = Fixture::new();
    let created = f.run(&["new", "-n", "app", "--runner", "nope"]);
    assert!(!created.status.success());
    assert!(
        stderr(&created).contains("is not installed"),
        "{}",
        stderr(&created)
    );
    assert!(!f.config_dir().join("environments/app.toml").exists());
    assert!(!f.root.path().join("data/wineo/prefixes/app").exists());
}

#[test]
fn set_runner_checks_the_name_and_warns_about_the_prefix() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.environment("app", APP);

    let bad = f.run(&["set", "app", "runner=nope"]);
    assert!(!bad.status.success());
    assert!(
        stderr(&bad).contains("is not installed"),
        "{}",
        stderr(&bad)
    );
    assert!(
        fs::read_to_string(f.config_dir().join("environments/app.toml"))
            .unwrap()
            .contains("runner = \"wine\"")
    );

    let changed = f.run(&["set", "app", "runner=wine-tkg"]);
    assert_success(&changed);
    assert!(
        stderr(&changed).contains("was not migrated"),
        "{}",
        stderr(&changed)
    );
    assert!(
        fs::read_to_string(f.config_dir().join("environments/app.toml"))
            .unwrap()
            .contains("runner = \"wine-tkg\"")
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn set_runner_is_refused_while_the_environment_runs() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let refused = f.run(&["set", "app", "runner=wine-tkg"]);
    assert!(!refused.status.success());
    assert!(stderr(&refused).contains("is busy"), "{}", stderr(&refused));
    assert!(
        fs::read_to_string(f.config_dir().join("environments/app.toml"))
            .unwrap()
            .contains("runner = \"wine\"")
    );

    assert_success(&f.run(&["stop", "app"]));
    assert_success(&f.run(&["set", "app", "runner=wine-tkg"]));
}

#[test]
fn the_runner_root_can_be_moved() {
    let f = Fixture::new();
    let elsewhere = f.root.path().join("my-runners");
    let bin = elsewhere.join("wine-tkg/bin");
    fs::create_dir_all(&bin).unwrap();
    for (file, script) in [("wine", FAKE_WINE), ("wineserver", FAKE_WINESERVER)] {
        let path = bin.join(file);
        write_script(&path, script);
    }

    // Not in the default root, so it is invisible until the setting moves.
    assert!(!stdout(&f.run(&["runners"])).contains("wine-tkg"));
    assert_success(&f.run(&[
        "set",
        "--global",
        &format!("defaults.runner_root={}", elsewhere.display()),
    ]));
    assert!(stdout(&f.run(&["runners"])).contains("wine-tkg"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn gamemode_wraps_a_started_game() {
    let f = Fixture::new();
    f.global_config("gamemode = true\n");
    f.environment("app", APP);

    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let shown = f.run(&["status", "app"]);
    assert_success(&shown);
    assert!(stdout(&shown).contains("gamemode"), "{}", stdout(&shown));

    assert_success(&f.run(&["stop", "app"]));
    let log = f.log("app");
    // Wrapped, and the program underneath still ran.
    assert!(log.contains("gamemoderun wrapped:"), "{log}");
    assert!(log.contains("fake wine: app"), "{log}");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_target_can_opt_out_of_gamemode() {
    let f = Fixture::new();
    f.environment(
        "app",
        "[targets.app]\nexe = \"app\"\n\n[targets.launcher]\nexe = \"launcher\"\ngamemode = false\n",
    );
    assert_success(&f.run(&["set", "app", "gamemode=true"]));

    assert_success(&f.run(&["start", "app", "--target", "launcher"]));
    wait_for("the launcher to start", || f.fake_program_running("app"));
    assert_success(&f.run(&["stop", "app"]));
    let log = f.log("app");
    assert!(!log.contains("gamemoderun"), "{log}");
    assert!(log.contains("fake wine: launcher"), "{log}");

    // The other target still takes the environment's setting.
    assert_success(&f.run(&["start", "app", "--target", "app"]));
    wait_for("the game to start", || f.fake_program_running("app"));
    assert_success(&f.run(&["stop", "app"]));
    assert!(
        f.log("app").contains("gamemoderun wrapped:"),
        "{}",
        f.log("app")
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn gamemode_never_wraps_tools_in_the_prefix() {
    let f = Fixture::new();
    f.global_config("gamemode = true\n");
    f.environment("app", APP);

    // Running a program in the prefix is not playing a game.
    let ran = f.run(&["exec", "app", "exit-0"]);
    assert_success(&ran);
    assert!(!stdout(&ran).contains("gamemoderun"), "{}", stdout(&ran));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_launch_is_refused_when_gamemode_is_not_installed() {
    let f = Fixture::new();
    f.global_config("gamemode = true\n");
    f.environment("app", APP);

    for verb in ["start", "run"] {
        let refused = f.run_without_gamemode(&[verb, "app"]);
        assert!(!refused.status.success(), "{verb} was allowed");
        let message = stderr(&refused);
        assert!(
            message.contains("gamemode is on for `app`"),
            "{verb}: {message}"
        );
        assert!(
            message.contains("wineo set app gamemode=false"),
            "{verb}: {message}"
        );
        // Nothing was started, and nothing was recorded as a run.
        assert!(!f.fake_program_running("app"), "{verb} left wine running");
        assert!(f.state("app").is_empty(), "{verb} recorded a run");
    }

    // Turning the setting off is enough to launch again.
    assert_success(&f.run_without_gamemode(&["set", "app", "gamemode=false"]));
    assert_success(&f.run_without_gamemode(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    assert_success(&f.run_without_gamemode(&["stop", "app"]));
}

#[test]
fn gamemode_can_be_set_and_unset_at_every_level() {
    let f = Fixture::new();
    f.environment("app", APP);

    assert_success(&f.run(&["set", "--global", "gamemode=true"]));
    assert_success(&f.run(&["set", "app", "gamemode=false"]));
    assert_success(&f.run(&["set", "app", "targets.app.gamemode=true"]));

    let config = fs::read_to_string(f.config_dir().join("environments/app.toml")).unwrap();
    assert!(config.contains("gamemode = false"), "{config}");
    assert!(config.contains("gamemode = true"), "{config}");

    for args in [
        vec!["set", "--global", "--unset", "gamemode"],
        vec!["set", "app", "--unset", "gamemode"],
        vec!["set", "app", "--unset", "targets.app.gamemode"],
    ] {
        assert_success(&f.run(&args));
    }
    assert!(
        !fs::read_to_string(f.config_dir().join("config.toml"))
            .unwrap()
            .contains("gamemode")
    );
    assert!(
        !fs::read_to_string(f.config_dir().join("environments/app.toml"))
            .unwrap()
            .contains("gamemode")
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn wayland_x11_fallback_is_noted_once_for_each_launch_command() {
    let f = Fixture::new();
    f.install_runner("wayland-wine");
    let driver = f
        .root
        .path()
        .join("data/wineo/runners/wayland-wine/lib/wine/x86_64-unix/winewayland.so");
    fs::create_dir_all(driver.parent().unwrap()).unwrap();
    fs::write(driver, b"").unwrap();
    f.environment_with_runner(
        "app",
        "wayland-wine",
        "wayland = true\n[targets.app]\nexe = 'app'\n",
    );

    let expected = "Not a Wayland session, starting app on X11.\n";
    let started = f
        .wineo()
        .env_remove("WAYLAND_DISPLAY")
        .args(["start", "app"])
        .output()
        .unwrap();
    assert_success(&started);
    assert_eq!(stderr(&started), expected);
    wait_for("the program to start", || f.fake_program_running("app"));

    let restarted = f
        .wineo()
        .env_remove("WAYLAND_DISPLAY")
        .args(["restart", "app"])
        .output()
        .unwrap();
    assert_success(&restarted);
    assert_eq!(stderr(&restarted), expected);
    assert_success(&f.run(&["stop", "app"]));

    assert_success(&f.run(&["set", "app", "targets.app.exe=exit-0"]));
    let ran = f
        .wineo()
        .env_remove("WAYLAND_DISPLAY")
        .args(["run", "app"])
        .output()
        .unwrap();
    assert_success(&ran);
    assert_eq!(stderr(&ran), expected);
}

#[test]
fn status_shows_launch_settings_in_text_and_json() {
    let f = Fixture::new();
    f.environment(
        "app",
        "wayland = true\nmangohud = true\n[gamescope]\n[targets.app]\nexe = 'app'\n",
    );
    let shown = f.run(&["status", "app"]);
    assert_success(&shown);
    for line in ["gamescope   on", "mangohud    on", "wayland     on"] {
        assert!(stdout(&shown).contains(line), "{}", stdout(&shown));
    }
    let json = f.run(&["status", "app", "--json"]);
    assert_success(&json);
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    for key in ["gamescope", "mangohud", "wayland"] {
        assert_eq!(value[key], true, "{key}: {}", stdout(&json));
    }
    assert_eq!(value["gamemode"], false);
}

#[test]
fn runners_tells_wine_and_proton_apart() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.install_proton("GE-Proton9-20");

    let listed = f.run(&["runners"]);
    assert_success(&listed);
    let text = stdout(&listed);
    let row = |name: &str| {
        text.lines()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("no row for {name} in:\n{text}"))
            .to_owned()
    };
    assert!(row("wine-tkg").contains("wine"), "{text}");
    let proton = row("GE-Proton9-20");
    assert!(proton.contains("proton"), "{text}");
    // The version comes from Proton's own file, not from running anything.
    assert!(proton.contains("GE-Proton9-20"), "{text}");
}

#[test]
fn new_creates_a_proton_prefix_through_umu() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");

    let created = f.run(&["new", "-n", "hades", "--runner", "GE-Proton9-20"]);
    assert_success(&created);
    assert!(
        stderr(&created).contains("Steam Linux Runtime"),
        "{}",
        stderr(&created)
    );

    // The configured prefix is the compatdata dir, with the wine prefix inside.
    let prefix = f.root.path().join("data/wineo/prefixes/hades");
    assert!(prefix.join("pfx/system.reg").is_file());
    assert!(!prefix.join("system.reg").exists());

    let config = fs::read_to_string(f.config_dir().join("environments/hades.toml")).unwrap();
    assert!(config.contains("runner = \"GE-Proton9-20\""), "{config}");

    // umu was handed the compatdata dir and the runner root, not pfx/.
    let log = fs::read_to_string(f.runtime("hades").dir().join("create.log")).unwrap();
    assert!(
        log.contains(&format!("WINEPREFIX={}", prefix.display())),
        "{log}"
    );
    assert!(
        log.contains(&format!(
            "PROTONPATH={}",
            f.root
                .path()
                .join("data/wineo/runners/GE-Proton9-20")
                .display()
        )),
        "{log}"
    );
}

#[test]
fn a_proton_prefix_is_removed_whole() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    assert_success(&f.run(&["new", "-n", "hades", "--runner", "GE-Proton9-20"]));

    let prefix = f.root.path().join("data/wineo/prefixes/hades");
    let removed = f.run(&["rm", "hades", "--include-prefix"]);
    assert_success(&removed);
    assert!(!prefix.exists());
    assert!(!f.config_dir().join("environments/hades.toml").exists());
}

#[test]
fn proton_prefixes_are_always_win64() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    let refused = f.run(&[
        "new",
        "-n",
        "hades",
        "--runner",
        "GE-Proton9-20",
        "--arch",
        "win32",
    ]);
    assert!(!refused.status.success());
    assert!(stderr(&refused).contains("win64"), "{}", stderr(&refused));
    assert!(!f.config_dir().join("environments/hades.toml").exists());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn protonfixes_settings_reach_umu_on_a_launch_only() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    assert_success(&f.run(&["set", "hades", "gameid=umu-hades", "store=gog"]));

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));
    assert_success(&f.run(&["stop", "hades"]));
    assert!(
        f.log("hades").contains("GAMEID=umu-hades STORE=gog"),
        "{}",
        f.log("hades")
    );

    // A tool has no business triggering a game's fix script, which can install
    // things, so umu falls back to umu-default for those.
    for args in [
        vec!["exec", "hades", "winecfg"],
        vec!["winetricks", "hades", "dxvk"],
    ] {
        let printed = stdout(&f.run(&args));
        assert!(
            printed.contains("GAMEID=unset STORE=unset"),
            "{args:?}: {printed}"
        );
    }
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_launch_refuses_to_have_the_protonfixes_variables_set() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);

    for key in ["GAMEID", "STORE"] {
        let refused = f.run(&["start", "hades", "-e", &format!("{key}=x")]);
        assert!(!refused.status.success(), "{key} was allowed");
        assert!(
            stderr(&refused).contains(&format!("{key} is managed by wineo")),
            "{key}: {}",
            stderr(&refused)
        );
    }
}

#[test]
fn gameid_and_store_round_trip_and_show_in_status() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    let config = f.config_dir().join("environments/hades.toml");

    assert_success(&f.run(&["set", "hades", "gameid=umu-hades", "store=gog"]));
    let text = fs::read_to_string(&config).unwrap();
    assert!(text.contains("gameid = \"umu-hades\""), "{text}");
    assert!(text.contains("store = \"gog\""), "{text}");

    let shown = stdout(&f.run(&["status", "hades"]));
    assert!(shown.contains("gameid      umu-hades"), "{shown}");
    assert!(shown.contains("store       gog"), "{shown}");

    assert_success(&f.run(&["set", "hades", "--unset", "gameid", "--unset", "store"]));
    let text = fs::read_to_string(&config).unwrap();
    assert!(!text.contains("gameid"), "{text}");
    assert!(!text.contains("store"), "{text}");
    assert!(!stdout(&f.run(&["status", "hades"])).contains("gameid"));
}

#[test]
fn protonfixes_settings_are_refused_on_a_wine_environment() {
    let f = Fixture::new();
    f.environment("app", APP);

    for key in ["gameid", "store"] {
        let refused = f.run(&["set", "app", &format!("{key}=x")]);
        assert!(!refused.status.success(), "{key} was allowed");
        assert!(
            stderr(&refused).contains("only means something to Proton"),
            "{key}: {}",
            stderr(&refused)
        );
    }
    assert!(
        !fs::read_to_string(f.config_dir().join("environments/app.toml"))
            .unwrap()
            .contains("gameid")
    );
}

#[test]
fn set_runner_refuses_a_change_across_kinds() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.install_proton("GE-Proton9-20");
    f.environment("app", APP);
    f.proton_environment("hades", "GE-Proton9-20", HADES);

    let to_proton = f.run(&["set", "app", "runner=GE-Proton9-20"]);
    assert!(!to_proton.status.success());
    assert!(
        stderr(&to_proton).contains("prefix layouts are not compatible"),
        "{}",
        stderr(&to_proton)
    );
    let to_wine = f.run(&["set", "hades", "runner=wine-tkg"]);
    assert!(!to_wine.status.success());
    assert!(
        stderr(&to_wine).contains("prefix layouts are not compatible"),
        "{}",
        stderr(&to_wine)
    );

    // Neither config was touched, and a change within a kind still works.
    assert!(
        fs::read_to_string(f.config_dir().join("environments/hades.toml"))
            .unwrap()
            .contains("runner = \"GE-Proton9-20\"")
    );
    assert_success(&f.run(&["set", "app", "runner=wine-tkg"]));
}

#[test]
fn rm_refuses_a_compatdata_dir_that_holds_no_prefix() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    // Whatever is in there, it is not a prefix wineo made.
    let prefix = f.root.path().join("prefixes/hades");
    fs::remove_file(prefix.join("pfx/system.reg")).unwrap();

    let refused = f.run(&["rm", "hades", "--include-prefix"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("is not a wine prefix"),
        "{}",
        stderr(&refused)
    );
    assert!(prefix.exists());
    assert!(f.config_dir().join("environments/hades.toml").exists());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn rm_include_prefix_waits_for_wine_to_exit() {
    let f = Fixture::new();
    f.environment("game", "");
    // Null output, so only the wait on the prefix can outlast the handoff.
    let exec = f
        .wineo()
        .args(["exec", "game", "handoff"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(exec.success());
    assert!(f.fake_program_running("game"));

    let removed = f.run(&["rm", "game", "--include-prefix"]);
    assert_success(&removed);
    assert!(
        stderr(&removed).contains("Waiting for wine to exit in game"),
        "{}",
        stderr(&removed)
    );
    assert!(!f.root.path().join("prefixes/game").exists());
}

/// Installs the Proton build `WINEO_TEST_PROTON` names into the fixture's
/// runners root and returns its name. For the ignored tests only, which say
/// what to set rather than passing quietly when it is missing.
fn real_proton(f: &Fixture) -> String {
    let source = PathBuf::from(std::env::var("WINEO_TEST_PROTON").expect(
        "set WINEO_TEST_PROTON to a Proton build directory, the one holding its `proton` script",
    ));
    assert!(
        source.join("proton").is_file(),
        "{} has no `proton` script",
        source.display()
    );
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a Proton build directory has a name")
        .to_owned();
    let runners = f.root.path().join("data/wineo/runners");
    fs::create_dir_all(&runners).unwrap();
    symlink(&source, runners.join(&name)).unwrap();
    name
}

#[test]
#[ignore = "runs umu, which downloads the Steam Linux Runtime on first use"]
fn a_real_proton_environment_is_created_used_and_removed() {
    let f = Fixture::real();
    let runner = real_proton(&f);
    assert!(stdout(&f.run(&["runners"])).contains("proton"));

    assert_success(&f.run(&["new", "-n", "hades", "--runner", &runner]));
    let prefix = f.root.path().join("data/wineo/prefixes/hades");
    assert!(prefix.join("pfx/system.reg").is_file());

    // umu ships its own winetricks, so this needs none installed.
    assert_success(&f.run(&["winetricks", "hades", "list-installed"]));

    assert_success(&f.run(&["set", "hades", "gameid=umu-default"]));
    assert_success(&f.run(&["set", "hades", "targets.notepad.exe=notepad"]));
    assert_success(&f.run(&["start", "hades"]));
    // Let the runtime come up and notepad open its window.
    thread::sleep(Duration::from_secs(10));
    let status = stdout(&f.run(&["status", "hades"]));
    assert!(status.starts_with("hades: running"), "{status}");
    assert!(status.contains("gameid      umu-default"), "{status}");

    assert_success(&f.run(&["stop", "hades"]));
    assert!(f.state("hades").contains("status = \"stopped\""));

    assert_success(&f.run(&["rm", "hades", "--include-prefix"]));
    assert!(!prefix.exists());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn tools_on_proton_run_inside_umu() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    let prefix = f.root.path().join("prefixes/hades");
    let proton = f.root.path().join("data/wineo/runners/GE-Proton9-20");

    // Sandboxed, so neither tool can be reaching a winetricks or a wine that
    // happens to be installed on the machine running this.
    for (args, expected) in [
        (vec!["exec", "hades", "winecfg"], "umu-run: winecfg"),
        (
            vec!["winetricks", "hades", "dxvk"],
            "umu-run: winetricks dxvk",
        ),
    ] {
        let out = f.run_sandboxed(&args);
        assert_success(&out);
        let printed = stdout(&out);
        assert!(printed.contains(expected), "{args:?}: {printed}");
        assert!(
            printed.contains(&format!("WINEPREFIX={}", prefix.display())),
            "{args:?}: {printed}"
        );
        assert!(
            printed.contains(&format!("PROTONPATH={}", proton.display())),
            "{args:?}: {printed}"
        );
    }
}

const HADES: &str = "[targets.hades]\nexe = \"hades\"\n";

/// Gentoo's `umu-run` is a symlink to python-exec2, which picks the program by
/// the name it was started as and refuses any other.
#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn umu_is_started_by_the_name_it_was_found_under() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    let wrapper = f.root.path().join("python-exec2");
    let body = FAKE_UMU.replacen(
        "#!/bin/sh\n",
        "#!/bin/sh\ncase \"$(basename \"$0\")\" in\numu-run) ;;\n*)\n    echo \"python-exec2 is a wrapper, it must not be run directly.\" >&2\n    exit 1\n    ;;\nesac\n",
        1,
    );
    write_script(&wrapper, &body);
    let link = f.root.path().join("bin/umu-run");
    fs::remove_file(&link).unwrap();
    symlink(&wrapper, &link).unwrap();

    let out = f.run(&["exec", "hades", "winecfg"]);
    assert_success(&out);
    assert!(
        stdout(&out).contains("umu-run: winecfg"),
        "{}",
        stdout(&out)
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_target_launches_through_umu() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));

    let log = f.log("hades");
    assert!(log.contains("umu-run: hades"), "{log}");
    // The compatdata directory, not the wine prefix inside it.
    let prefix = f.root.path().join("prefixes/hades");
    assert!(
        log.contains(&format!("WINEPREFIX={}", prefix.display())),
        "{log}"
    );
    assert!(
        log.contains(&format!(
            "PROTONPATH={}",
            f.root
                .path()
                .join("data/wineo/runners/GE-Proton9-20")
                .display()
        )),
        "{log}"
    );
    // Nothing sets these until an environment can ask for protonfixes.
    assert!(log.contains("GAMEID=unset STORE=unset"), "{log}");

    let shown = stdout(&f.run(&["status", "hades"]));
    assert!(shown.contains("running"), "{shown}");
    assert!(shown.contains("GE-Proton9-20"), "{shown}");

    assert_success(&f.run(&["stop", "hades"]));
    assert!(!f.fake_program_running("hades"));
    assert!(f.state("hades").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_launch_resolves_windows_paths_inside_pfx() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment(
        "hades",
        "GE-Proton9-20",
        "[targets.hades]\nexe = 'C:\\Games\\hades.exe'\n",
    );
    let games = f.root.path().join("prefixes/hades/pfx/drive_c/Games");
    fs::create_dir_all(&games).unwrap();
    fs::write(games.join("hades.exe"), "").unwrap();

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program's output in the log", || {
        f.log("hades").contains("umu-run:")
    });
    assert!(
        f.log("hades").contains(r"umu-run: C:\Games\hades.exe"),
        "{}",
        f.log("hades")
    );
    assert_success(&f.run(&["stop", "--force", "hades"]));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn gamemode_wraps_a_proton_launch() {
    let f = Fixture::new();
    f.global_config("gamemode = true\n");
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));
    assert_success(&f.run(&["stop", "hades"]));

    let log = f.log("hades");
    assert!(log.contains("gamemoderun wrapped:"), "{log}");
    assert!(log.contains("umu-run: hades"), "{log}");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_launch_refuses_to_have_protonpath_set() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);

    let refused = f.run(&["start", "hades", "-e", "PROTONPATH=/elsewhere"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("PROTONPATH is managed by wineo"),
        "{}",
        stderr(&refused)
    );

    assert_success(&f.run(&["set", "hades", "env.PROTONPATH=/elsewhere"]));
    let refused = f.run(&["start", "hades"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("PROTONPATH is managed by wineo"),
        "{}",
        stderr(&refused)
    );

    // A wine environment has no PROTONPATH of wineo's to clash with.
    f.environment("app", APP);
    assert_success(&f.run(&["start", "app", "-e", "PROTONPATH=/elsewhere"]));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_run_ends_when_umu_exits() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment(
        "hades",
        "GE-Proton9-20",
        "[targets.hades]\nexe = \"exit-3\"\n",
    );

    assert_success(&f.run(&["start", "hades"]));
    f.wait_for_run_end("hades", "failed");
    let state = f.state("hades");
    assert!(state.contains("exit_code = 3"), "{state}");
    // umu waited for the game and left nothing in its group, so its exit
    // ended the run. umu's exit is only recorded when something it started
    // outlives it.
    assert!(!state.contains("program_exited_at"), "{state}");

    let shown = stdout(&f.run(&["status", "hades"]));
    assert!(shown.contains("failed with code 3"), "{shown}");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_run_lasts_until_what_umu_handed_off_to_exits() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment(
        "hades",
        "GE-Proton9-20",
        "[targets.hades]\nexe = \"handoff-held\"\n",
    );

    assert_success(&f.run(&["start", "hades"]));
    wait_for("umu to exit", || f.state("hades").contains("exit_code = 0"));
    // umu is gone, but what it left in its group still holds the run.
    let state = f.state("hades");
    assert!(state.contains("status = \"running\""), "{state}");
    assert!(f.runtime("hades").is_running().unwrap());
    assert!(!f.prefix("hades").join("handoff-done").exists());
    assert!(state.contains("program_exited_at"), "{state}");
    let shown = stdout(&f.run(&["status", "hades"]));
    assert!(shown.contains("exited"), "{shown}");
    assert!(
        shown.contains("other processes are keeping the prefix running"),
        "{shown}"
    );
    let json = f.run(&["status", "hades", "--json"]);
    assert_success(&json);
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(value["state"], "running", "{value}");
    assert!(value["run"]["program_exited_at"].is_string(), "{value}");

    fs::write(f.prefix("hades").join("handoff-release"), "").unwrap();
    f.wait_for_run_end("hades", "exited");
    assert!(f.prefix("hades").join("handoff-done").exists());
}

#[test]
fn stop_kills_what_a_proton_run_leaves_after_umu_closes() {
    let f = Fixture::new();
    f.global_config("stop_timeout = 1\n");
    f.install_proton("GE-Proton9-20");
    f.proton_environment(
        "hades",
        "GE-Proton9-20",
        "[targets.hades]\nexe = \"stubborn-child\"\n",
    );

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));
    let group: u32 = f
        .state("hades")
        .lines()
        .find_map(|line| line.strip_prefix("group = "))
        .and_then(|value| value.trim().parse().ok())
        .expect("a recorded process group");

    let began = Instant::now();
    assert_success(&f.run(&["stop", "hades"]));
    // umu closes on the request, so only the kill after the timeout can end
    // what it left behind.
    assert!(began.elapsed() >= Duration::from_secs(1));
    let log = f.log("hades");
    assert!(log.contains("wineo: killing"), "{log}");
    // What the supervisor waits on, so a leftover that is dead but not yet
    // reaped counts as gone.
    assert_eq!(
        wineo_core::process::group_has_live_members(group),
        Some(false)
    );
    assert!(f.state("hades").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_forces_a_proton_run_that_ignores_sigterm() {
    let f = Fixture::new();
    f.global_config("stop_timeout = 1\n");
    f.install_proton("GE-Proton9-20");
    f.proton_environment(
        "hades",
        "GE-Proton9-20",
        "[targets.hades]\nexe = \"stubborn\"\n",
    );

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));

    let began = Instant::now();
    assert_success(&f.run(&["stop", "hades"]));
    assert!(began.elapsed() >= Duration::from_secs(1));
    assert!(!f.run_group_alive("hades"));
    let log = f.log("hades");
    assert!(log.contains("wineo: stopping"), "{log}");
    assert!(log.contains("wineo: killing"), "{log}");
    assert!(f.state("hades").contains("status = \"stopped\""));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn force_stop_kills_a_proton_run_right_away() {
    let f = Fixture::new();
    f.global_config("stop_timeout = 30\n");
    f.install_proton("GE-Proton9-20");
    f.proton_environment(
        "hades",
        "GE-Proton9-20",
        "[targets.hades]\nexe = \"stubborn\"\n",
    );

    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));

    let began = Instant::now();
    assert_success(&f.run(&["stop", "--force", "hades"]));
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(!f.run_group_alive("hades"));
    let log = f.log("hades");
    assert!(!log.contains("wineo: stopping"), "{log}");
    assert!(log.contains("wineo: killing"), "{log}");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn stop_cleans_up_a_lost_proton_run_through_its_group() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    assert_success(&f.run(&["start", "hades"]));
    wait_for("the program to start", || f.fake_program_running("hades"));

    let supervisor = f.runtime("hades").holder_pid().unwrap().unwrap();
    assert!(
        Command::new("kill")
            .args(["-KILL", &supervisor.to_string()])
            .status()
            .unwrap()
            .success()
    );
    wait_for("the lock to be released", || {
        !f.runtime("hades").is_running().unwrap()
    });
    assert!(f.runtime("hades").status().unwrap().lost);
    assert!(f.run_group_alive("hades"));

    let stopped = f.run(&["stop", "hades"]);
    assert_success(&stopped);
    assert!(
        stderr(&stopped).contains("killed anything left behind"),
        "{}",
        stderr(&stopped)
    );
    wait_for("the process group to go", || !f.run_group_alive("hades"));
    assert!(f.state("hades").contains("status = \"stopped\""));

    // Cleaning up happens once, so a later stop has nothing to say.
    let again = f.run(&["stop", "hades"]);
    assert_success(&again);
    assert_eq!(stderr(&again), "hades is not running\n");
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_lost_run_that_recorded_no_group_says_it_cant_be_cleaned_up() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    // A state file from before wineo recorded the process group.
    let runtime = f.runtime("hades");
    fs::create_dir_all(runtime.dir()).unwrap();
    fs::write(
        runtime.dir().join("state.toml"),
        "status = \"running\"\nmode = \"detached\"\ntarget = \"hades\"\npid = 1\nstarted_at = \"2026-09-16T21:02:11Z\"\n",
    )
    .unwrap();
    assert!(runtime.status().unwrap().lost);

    let stopped = f.run(&["stop", "hades"]);
    assert!(!stopped.status.success());
    assert!(
        stderr(&stopped).contains("could not confirm ownership"),
        "{}",
        stderr(&stopped)
    );
    assert!(f.state("hades").contains("status = \"running\""));
}

#[test]
fn dxvk_is_installed_backed_up_and_restored() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    // A wine build that ships its own d3d11, and one that ships no dxgi at all.
    let original = f.system32("app").join("d3d11.dll");
    fs::write(&original, "wine").unwrap();

    let installed = f.run(&["set", "app", "dxvk=dxvk-2.7"]);
    assert_success(&installed);
    assert!(
        stderr(&installed).contains("Installed DXVK dxvk-2.7 into app"),
        "{}",
        stderr(&installed)
    );

    // Both architectures, and the original moved aside rather than lost.
    for dir in ["system32", "syswow64"] {
        let dir = f.system32("app").with_file_name(dir);
        assert!(dir.join("dxgi.dll").is_file(), "{dir:?}");
        assert!(dir.join("d3d11.dll").is_file(), "{dir:?}");
    }
    assert_ne!(fs::read_to_string(&original).unwrap(), "wine");
    let backup = f.system32("app").join("d3d11.dll.wineo-orig");
    assert_eq!(fs::read_to_string(&backup).unwrap(), "wine");
    // dxgi had no original, so nothing was backed up for it.
    assert!(!f.system32("app").join("dxgi.dll.wineo-orig").exists());

    let manifest = f.manifest("app");
    assert!(manifest.contains("build = \"dxvk-2.7\""), "{manifest}");
    assert!(manifest.contains("system32/dxgi.dll"), "{manifest}");
    assert!(manifest.contains("syswow64/dxgi.dll"), "{manifest}");

    // The overrides point wine at what was just copied in.
    let reg = f.reg_log("app");
    for dll in ["d3d8", "d3d9", "d3d10core", "d3d11", "dxgi"] {
        assert!(
            reg.contains(&format!(
                "add HKCU\\Software\\Wine\\DllOverrides /v {dll} /t REG_SZ /d native /f"
            )),
            "{dll} override missing from:\n{reg}"
        );
    }

    let removed = f.run(&["set", "app", "--unset", "dxvk"]);
    assert_success(&removed);
    assert!(
        stderr(&removed).contains("Removed DXVK dxvk-2.7 from app"),
        "{}",
        stderr(&removed)
    );
    // The original is back, what wineo added is gone, and so is the backup.
    assert_eq!(fs::read_to_string(&original).unwrap(), "wine");
    assert!(!backup.exists());
    assert!(!f.system32("app").join("dxgi.dll").exists());
    assert!(f.manifest("app").is_empty());
    assert!(
        f.reg_log("app")
            .contains("delete HKCU\\Software\\Wine\\DllOverrides /v dxgi /f")
    );
}

#[test]
fn swapping_a_build_removes_the_old_files_first() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("dxvk", "dxvk-2.10", &["x64", "x32"]);
    // A DLL only the old build ships, so a leftover would be visible.
    fs::write(
        f.root
            .path()
            .join("data/wineo/dxvk/dxvk-2.7/x64/d3d10core.dll"),
        "old",
    )
    .unwrap();

    assert_success(&f.run(&["set", "app", "dxvk=dxvk-2.7"]));
    assert!(f.system32("app").join("d3d10core.dll").is_file());

    let swapped = f.run(&["set", "app", "dxvk=dxvk-2.10"]);
    assert_success(&swapped);
    assert!(
        stderr(&swapped).contains("Replaced DXVK dxvk-2.7 with dxvk-2.10 in app"),
        "{}",
        stderr(&swapped)
    );
    assert!(!f.system32("app").join("d3d10core.dll").exists());
    let dxgi = fs::read_to_string(f.system32("app").join("dxgi.dll")).unwrap();
    assert!(dxgi.contains("dxvk-2.10"), "{dxgi}");
    assert!(f.manifest("app").contains("dxvk-2.10"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn latest_picks_up_a_build_dropped_in_later() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    assert_success(&f.run(&["set", "app", "dxvk=latest"]));
    assert!(f.manifest("app").contains("dxvk-2.7"));

    // The config still says `latest`, not the version it resolved to.
    let config = fs::read_to_string(f.config_dir().join("environments/app.toml")).unwrap();
    assert!(config.contains("dxvk = \"latest\""), "{config}");
    let shown = stdout(&f.run(&["status", "app"]));
    assert!(shown.contains("dxvk        latest (dxvk-2.7)"), "{shown}");

    // Extracting a newer one moves the prefix to it on the next launch, with
    // no `wineo set` in between.
    f.install_build("dxvk", "dxvk-2.10", &["x64", "x32"]);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));
    assert_success(&f.run(&["stop", "app"]));
    assert!(
        f.manifest("app").contains("dxvk-2.10"),
        "{}",
        f.manifest("app")
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_config_edited_by_hand_is_applied_at_the_next_launch() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);

    let config = f.config_dir().join("environments/app.toml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("dxvk = \"dxvk-2.7\"\n{text}")).unwrap();
    assert!(f.manifest("app").is_empty());
    let shown = stdout(&f.run(&["status", "app"]));
    assert!(
        shown.contains("will be installed on the next launch"),
        "{shown}"
    );

    let started = f.run(&["start", "app"]);
    assert_success(&started);
    assert!(
        stderr(&started).contains("Installed DXVK dxvk-2.7 into app"),
        "{}",
        stderr(&started)
    );
    wait_for("the program to start", || f.fake_program_running("app"));
    assert_success(&f.run(&["stop", "app"]));
    assert!(f.manifest("app").contains("dxvk-2.7"));
    assert!(!stdout(&f.run(&["status", "app"])).contains("will be installed"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_prefix_that_already_matches_is_left_alone() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    assert_success(&f.run(&["set", "app", "dxvk=dxvk-2.7"]));

    // Removing the build it came from changes nothing: the DLLs were copied,
    // not linked, so the prefix still has what the config asks for.
    fs::remove_dir_all(f.root.path().join("data/wineo/dxvk/dxvk-2.7")).unwrap();
    let started = f.run(&["start", "app"]);
    assert_success(&started);
    assert!(
        !stderr(&started).contains("Installed"),
        "{}",
        stderr(&started)
    );
    wait_for("the program to start", || f.fake_program_running("app"));
    assert_success(&f.run(&["stop", "app"]));
    assert!(f.system32("app").join("dxgi.dll").is_file());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_launch_is_refused_when_the_build_is_not_installed() {
    let f = Fixture::new();
    f.environment("app", APP);
    let config = f.config_dir().join("environments/app.toml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("dxvk = \"nope\"\n{text}")).unwrap();

    let refused = f.run(&["start", "app"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("is not installed"),
        "{}",
        stderr(&refused)
    );
    assert!(!f.system32("app").join("dxgi.dll").exists());
}

#[test]
fn dxvk_and_vkd3d_are_refused_on_a_proton_environment() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", HADES);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("vkd3d", "2.14", &["x64", "x86"]);

    for key in ["dxvk=dxvk-2.7", "vkd3d=2.14"] {
        let refused = f.run(&["set", "hades", key]);
        assert!(!refused.status.success(), "{key} was allowed");
        assert!(
            stderr(&refused).contains("bundles its own"),
            "{key}: {}",
            stderr(&refused)
        );
    }
    assert!(
        !fs::read_to_string(f.config_dir().join("environments/hades.toml"))
            .unwrap()
            .contains("dxvk")
    );
}

#[test]
fn vkd3d_needs_dxvk_beside_it() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("vkd3d", "2.14", &["x64", "x86"]);

    let refused = f.run(&["set", "app", "vkd3d=2.14"]);
    assert!(!refused.status.success());
    assert!(stderr(&refused).contains("DXGI"), "{}", stderr(&refused));
    assert!(f.manifest("app").is_empty());

    // Together they are fine, and both show in status.
    assert_success(&f.run(&["set", "app", "dxvk=dxvk-2.7", "vkd3d=2.14"]));
    let shown = stdout(&f.run(&["status", "app"]));
    assert!(shown.contains("dxvk        dxvk-2.7"), "{shown}");
    assert!(shown.contains("vkd3d       2.14"), "{shown}");
    assert!(f.system32("app").join("d3d12.dll").is_file());

    // Dropping DXVK alone would leave vkd3d without a DXGI, so it is refused.
    let orphaned = f.run(&["set", "app", "--unset", "dxvk"]);
    assert!(!orphaned.status.success());
    assert!(f.system32("app").join("dxgi.dll").is_file());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn installing_is_refused_while_the_environment_runs() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    assert_success(&f.run(&["start", "app"]));
    wait_for("the program to start", || f.fake_program_running("app"));

    let refused = f.run(&["set", "app", "dxvk=dxvk-2.7"]);
    assert!(!refused.status.success());
    assert!(stderr(&refused).contains("is busy"), "{}", stderr(&refused));
    assert!(!f.system32("app").join("dxgi.dll").exists());

    assert_success(&f.run(&["stop", "app"]));
    assert_success(&f.run(&["set", "app", "dxvk=dxvk-2.7"]));
}

#[test]
fn a_win32_prefix_takes_only_its_32_bit_dlls() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    // A win32 prefix has no syswow64 at all.
    let prefix = f.root.path().join("prefixes/app");
    fs::remove_dir_all(prefix.join("drive_c/windows/syswow64")).unwrap();

    assert_success(&f.run(&["set", "app", "dxvk=dxvk-2.7"]));
    let dxgi = fs::read_to_string(f.system32("app").join("dxgi.dll")).unwrap();
    assert!(dxgi.contains("x32"), "{dxgi}");
    assert!(!prefix.join("drive_c/windows/syswow64").exists());
    let manifest = f.manifest("app");
    assert!(!manifest.contains("syswow64"), "{manifest}");
}

#[test]
#[ignore = "runs wine against a real DXVK build"]
fn a_real_dxvk_build_installs_and_comes_back_out() {
    let f = Fixture::real();
    let source = PathBuf::from(std::env::var("WINEO_TEST_DXVK").expect(
        "set WINEO_TEST_DXVK to an extracted DXVK release, the directory holding x64 and x32",
    ));
    assert!(
        source.join("x64/dxgi.dll").is_file(),
        "{} has no x64/dxgi.dll",
        source.display()
    );
    let root = f.root.path().join("data/wineo/dxvk");
    fs::create_dir_all(&root).unwrap();
    symlink(&source, root.join("under-test")).unwrap();

    assert_success(&f.run(&["new", "-n", "d3d"]));
    let prefix = f.root.path().join("data/wineo/prefixes/d3d");
    let system32 = prefix.join("drive_c/windows/system32");
    let before = fs::read(system32.join("d3d11.dll")).unwrap();

    assert_success(&f.run(&["set", "d3d", "dxvk=under-test"]));
    assert_eq!(
        fs::read(system32.join("d3d11.dll")).unwrap(),
        fs::read(source.join("x64/d3d11.dll")).unwrap()
    );
    // Wine itself agrees the override is in the prefix, not just wineo.
    let query = f.run(&[
        "exec",
        "d3d",
        "reg",
        "query",
        r"HKCU\Software\Wine\DllOverrides",
        "/v",
        "d3d11",
    ]);
    assert_success(&query);
    assert!(stdout(&query).contains("native"), "{}", stdout(&query));

    assert_success(&f.run(&["set", "d3d", "--unset", "dxvk"]));
    assert_eq!(fs::read(system32.join("d3d11.dll")).unwrap(), before);
    assert!(!system32.join("d3d11.dll.wineo-orig").exists());
    assert!(!prefix.join(".wineo-components.toml").exists());
}

#[test]
fn the_built_in_gaming_template_sets_up_a_whole_environment() {
    let f = Fixture::new();
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("vkd3d", "2.14", &["x64", "x86"]);

    let listed = stdout(&f.run(&["templates"]));
    assert!(listed.contains("gaming"), "{listed}");
    assert!(listed.contains("built-in"), "{listed}");

    let created = f.run(&["new", "-n", "hades", "--template", "gaming"]);
    assert_success(&created);
    assert!(
        stderr(&created).contains("Installed DXVK dxvk-2.7 into hades"),
        "{}",
        stderr(&created)
    );

    let config = f.created_config("hades");
    assert!(config.contains("gamemode = true"), "{config}");
    // The config keeps `latest` rather than the version it resolved to.
    assert!(config.contains("dxvk = \"latest\""), "{config}");
    assert!(config.contains("vkd3d = \"latest\""), "{config}");

    let prefix = f.root.path().join("data/wineo/prefixes/hades");
    assert!(prefix.join("drive_c/windows/system32/dxgi.dll").is_file());
    assert!(prefix.join("drive_c/windows/system32/d3d12.dll").is_file());
    let shown = stdout(&f.run(&["status", "hades"]));
    assert!(shown.contains("dxvk        latest (dxvk-2.7)"), "{shown}");
}

#[test]
fn the_built_in_fails_clearly_with_no_builds_installed() {
    let f = Fixture::new();
    let refused = f.run(&["new", "-n", "hades", "--template", "gaming"]);
    assert!(!refused.status.success());
    let message = stderr(&refused);
    assert!(
        message.contains("`latest` has nothing to pick"),
        "{message}"
    );
    assert!(message.contains("dxvk"), "{message}");
    // Nothing was created, so a retry after extracting a build is clean.
    assert!(!f.config_dir().join("environments/hades.toml").exists());
    assert!(!f.root.path().join("data/wineo/prefixes/hades").exists());
}

#[test]
fn a_template_sets_every_value_it_names() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.write_template(
        "mine",
        "runner = \"wine-tkg\"\narch = \"win32\"\ndxvk = \"dxvk-2.7\"\ngamemode = true\n\n[env]\nDXVK_HUD = \"fps\"\n",
    );

    assert_success(&f.run(&["new", "-n", "app", "--template", "mine"]));
    let config = f.created_config("app");
    assert!(config.contains("runner = \"wine-tkg\""), "{config}");
    assert!(config.contains("arch = \"win32\""), "{config}");
    assert!(config.contains("dxvk = \"dxvk-2.7\""), "{config}");
    assert!(config.contains("gamemode = true"), "{config}");
    assert!(config.contains("DXVK_HUD = \"fps\""), "{config}");
}

#[test]
fn explicit_flags_win_over_the_template() {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    f.write_template("mine", "runner = \"wine-tkg\"\narch = \"win32\"\n");

    assert_success(&f.run(&[
        "new",
        "-n",
        "app",
        "--template",
        "mine",
        "--runner",
        "wine",
        "--arch",
        "win64",
    ]));
    let config = f.created_config("app");
    assert!(config.contains("runner = \"wine\""), "{config}");
    assert!(config.contains("arch = \"win64\""), "{config}");
}

#[test]
fn a_user_template_shadows_the_built_in() {
    let f = Fixture::new();
    f.write_template("gaming", "gamemode = false\n");

    let listed = stdout(&f.run(&["templates"]));
    assert!(listed.contains("gaming"), "{listed}");
    assert!(!listed.contains("built-in"), "{listed}");

    // No builds are installed, and it still works: the shadow asks for none.
    assert_success(&f.run(&["new", "-n", "app", "--template", "gaming"]));
    let config = f.created_config("app");
    assert!(config.contains("gamemode = false"), "{config}");
    assert!(!config.contains("dxvk"), "{config}");
}

#[test]
fn a_template_that_cannot_be_used_fails_before_anything_is_created() {
    let f = Fixture::new();
    f.write_template("no-runner", "runner = \"nope\"\n");
    f.write_template("no-build", "dxvk = \"nope\"\n");
    f.write_template("has-prefix", "prefix = \"/p\"\n");
    f.write_template("has-targets", "[targets.app]\nexe = \"a\"\n");

    for (template, expected) in [
        ("nope", "there is no template"),
        ("no-runner", "is not installed"),
        ("no-build", "is not installed"),
        ("has-prefix", "belongs to an environment"),
        ("has-targets", "belongs to an environment"),
    ] {
        let refused = f.run(&["new", "-n", "app", "--template", template]);
        assert!(!refused.status.success(), "{template} was allowed");
        assert!(
            stderr(&refused).contains(expected),
            "{template}: {}",
            stderr(&refused)
        );
        assert!(
            !f.config_dir().join("environments/app.toml").exists(),
            "{template} left a config behind"
        );
        assert!(
            !f.root.path().join("data/wineo/prefixes/app").exists(),
            "{template} left a prefix behind"
        );
    }
}

#[test]
fn a_template_naming_proton_and_dxvk_leaves_dxvk_out() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.write_template(
        "mixed",
        "runner = \"GE-Proton9-20\"\ndxvk = \"dxvk-2.7\"\ngamemode = true\n",
    );

    let created = f.run(&["new", "-n", "hades", "--template", "mixed"]);
    assert_success(&created);
    assert!(
        stderr(&created).contains("GE-Proton9-20 bundles its own DXVK and vkd3d-proton"),
        "{}",
        stderr(&created)
    );
    let config = f.created_config("hades");
    assert!(config.contains("runner = \"GE-Proton9-20\""), "{config}");
    assert!(config.contains("gamemode = true"), "{config}");
    assert!(!config.contains("dxvk"), "{config}");
}

#[test]
fn gaming_runs_on_the_newest_proton_unless_told_otherwise() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.install_proton("GE-Proton11-7-x86_64");
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("vkd3d", "vkd3d-2.14", &["x64", "x86"]);

    assert_success(&f.run(&["new", "-n", "hades", "-t", "gaming"]));
    let config = f.created_config("hades");
    assert!(
        config.contains("runner = \"GE-Proton11-7-x86_64\""),
        "{config}"
    );
    assert!(config.contains("gamemode = true"), "{config}");
    assert!(!config.contains("dxvk"), "{config}");

    // A runner given on the command line still wins, and wine gets the builds.
    assert_success(&f.run(&["new", "-n", "wined", "-t", "gaming", "--runner", "wine"]));
    let config = f.created_config("wined");
    assert!(config.contains("runner = \"wine\""), "{config}");
    assert!(config.contains("dxvk = \"latest\""), "{config}");
}

impl Fixture {
    fn prefix(&self, name: &str) -> PathBuf {
        self.root.path().join("prefixes").join(name)
    }

    /// `new` running `installer`, with the prefix where the other helpers look.
    fn new_with_installer(&self, name: &str, extra: &[&str], installer: &str) -> Command {
        let mut command = self.wineo();
        command
            .args(["new", "-n", name, "--dir"])
            .arg(self.prefix(name))
            .args(extra)
            .args(["--install-exe", installer]);
        command
    }

    /// Whether an installer's recovery record is there.
    fn installer_recorded(&self, name: &str) -> bool {
        self.runtime(name).dir().join("operation.toml").exists()
    }
}

fn signal(child: &std::process::Child, signal: &str) {
    let sent = Command::new("kill")
        .args([signal, &child.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn new_waits_for_what_an_installer_hands_off_to() {
    let f = Fixture::new();
    // Nothing reads the output, so the handoff can't hold `new` up through a
    // pipe and only the wait on the prefix does.
    let mut child = f
        .new_with_installer("game", &[], "handoff")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for("the installer to hand off", || {
        f.fake_program_running("game")
    });

    // The installer itself has exited, but the environment is still held.
    let exec = f.run(&["exec", "game", "notepad"]);
    assert!(!exec.status.success());
    assert!(
        stderr(&exec).contains("an installer is running in it"),
        "{}",
        stderr(&exec)
    );
    let listed = f.run(&["list"]);
    assert!(stdout(&listed).contains("install"), "{}", stdout(&listed));

    assert!(child.wait().unwrap().success());
    assert!(f.prefix("game").join("handoff-done").exists());
    assert!(!f.installer_recorded("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn an_installers_exit_code_is_passed_on_and_the_environment_kept() {
    let f = Fixture::new();
    let output = f
        .new_with_installer("game", &[], "exit-3")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("The installer exited with code 3"),
        "{}",
        stderr(&output)
    );
    assert!(f.created_config("game").contains("runner = \"wine\""));
    assert!(f.prefix("game").join("system.reg").is_file());
    assert!(!f.installer_recorded("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn new_lists_what_a_failed_installer_left() {
    let f = Fixture::new();
    let installer = f.root.path().join("fail-game.exe");
    fs::write(&installer, b"").unwrap();
    let output = f
        .new_with_installer("game", &[], installer.to_str().unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("The installer exited with code 3."),
        "{}",
        stderr(&output)
    );
    assert!(stdout(&output).contains("Game"), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("Add one with: wineo set game targets.<target>.exe="),
        "{}",
        stderr(&output)
    );
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_canceled_installer_skips_the_program_list() {
    let f = Fixture::new();
    let child = f
        .new_with_installer("game", &[], "setup")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("game"));
    signal(&child, "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(
        text.contains("Kept game. Continue with `wineo setup game`."),
        "{text}"
    );
    assert!(!text.contains("Add one with"), "{text}");
    assert!(!text.contains("Nothing is installed"), "{text}");
    assert!(!stdout(&output).contains("Add a target with"));
}

#[test]
fn new_reports_recovery_when_the_installer_disappears_after_registration() {
    let f = Fixture::new();
    let installer = f.root.path().join("installer.exe");
    fs::write(&installer, b"").unwrap();
    let installer_arg = installer.to_str().unwrap();
    let output = f
        .new_with_installer("game", &[], installer_arg)
        .env("WINEO_TEST_REMOVE_INSTALLER", &installer)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("does not exist"), "{text}");
    assert!(
        text.contains("Kept game. Continue with `wineo setup game`."),
        "{text}"
    );
    assert!(f.created_config("game").contains("runner = \"wine\""));
    assert!(f.prefix("game").join("system.reg").is_file());
    assert!(!f.installer_recorded("game"));
}

#[test]
fn new_reports_recovery_when_the_installer_cannot_spawn_after_registration() {
    let f = Fixture::new();
    let installer = f.root.path().join("installer.exe");
    fs::write(&installer, b"").unwrap();
    let output = f
        .new_with_installer("game", &[], installer.to_str().unwrap())
        .env("PATH", f.path_with_spare_wine())
        .env("WINEO_TEST_REMOVE_WINE", f.root.path().join("bin/wine"))
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("failed to start wine"), "{text}");
    assert!(
        text.contains("Kept game. Continue with `wineo setup game`."),
        "{text}"
    );
    assert!(f.created_config("game").contains("runner = \"wine\""));
    assert!(f.prefix("game").join("system.reg").is_file());
    assert!(!f.installer_recorded("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn ctrl_c_cancels_an_installer_and_keeps_the_environment() {
    let f = Fixture::new();
    let child = f
        .new_with_installer("game", &[], "setup")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("game"));

    // An installer is not a run, so it is not stop's to end.
    let stop = f.run(&["stop", "game"]);
    assert!(!stop.status.success());
    assert!(
        stderr(&stop).contains("an installer is running in it"),
        "{}",
        stderr(&stop)
    );

    signal(&child, "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(
        text.contains("Canceling the installer, press Ctrl+C again to force it"),
        "{text}"
    );
    assert!(
        text.contains("Installer canceled.")
            && text.contains("Kept game. Continue with `wineo setup game`."),
        "{text}"
    );
    assert!(!f.fake_program_running("game"));
    assert!(!f.installer_recorded("game"));
    assert!(!f.created_config("game").is_empty());
    assert_success(&f.run(&["exec", "game", "exit-0"]));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_stubborn_installer_is_killed_once_the_stop_timeout_passes() {
    let f = Fixture::new();
    f.global_config("stop_timeout = 1\n");
    let child = f
        .new_with_installer("game", &[], "stubborn")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("game"));

    signal(&child, "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("Killing everything the installer left running"),
        "{}",
        stderr(&output)
    );
    assert!(!f.fake_program_running("game"));
    assert!(!f.installer_recorded("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_second_ctrl_c_kills_an_installer_right_away() {
    let f = Fixture::new();
    let child = f
        .new_with_installer("game", &[], "stubborn")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("game"));

    let started = Instant::now();
    signal(&child, "-INT");
    thread::sleep(Duration::from_millis(300));
    signal(&child, "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    // Well inside the default ten second stop timeout.
    assert!(started.elapsed() < Duration::from_secs(8));
    assert!(!f.fake_program_running("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_crashed_installer_is_refused_until_stop_cleans_up() {
    let f = Fixture::new();
    f.environment("other", APP);
    // The fake program would hold a piped output open for a minute.
    let mut child = f
        .new_with_installer("game", &[], "setup")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("game"));
    signal(&child, "-KILL");
    child.wait().unwrap();
    assert!(f.installer_recorded("game"));
    assert!(f.fake_program_running("game"));

    // A target is only a config edit, so it can still be changed.
    assert_success(&f.run(&["set", "game", "targets.app.exe=app"]));
    for args in [
        &["start", "game"][..],
        &["run", "game"],
        &["exec", "game", "notepad"],
        &["set", "game", "runner=wine"],
        &["rm", "game"],
    ] {
        let refused = f.run(args);
        assert!(!refused.status.success(), "{args:?} was allowed");
        let text = stderr(&refused);
        assert!(
            text.contains("last installer did not finish cleanly")
                && text.contains("`wineo stop game`"),
            "{args:?}: {text}"
        );
    }
    let status = f.run(&["status", "game"]);
    assert!(
        stdout(&status).contains("an installer did not finish cleanly"),
        "{}",
        stdout(&status)
    );
    let listed = f.run(&["list"]);
    assert!(
        stdout(&listed).contains("unresolved"),
        "{}",
        stdout(&listed)
    );
    // Nothing about it reaches another environment.
    assert!(
        stdout(&listed).contains("other  inactive"),
        "{}",
        stdout(&listed)
    );
    assert_success(&f.run(&["exec", "other", "exit-0"]));

    let stopped = f.run(&["stop", "game"]);
    assert_success(&stopped);
    assert!(
        stderr(&stopped).contains(
            "could not confirm that game's last installer had finished, so it stopped anything left behind"
        ),
        "{}",
        stderr(&stopped)
    );
    assert!(!f.fake_program_running("game"));
    assert!(!f.installer_recorded("game"));
    assert_success(&f.run(&["rm", "game"]));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn an_installer_whose_prefix_cannot_be_confirmed_idle_is_left_unresolved() {
    let f = Fixture::new();
    f.install_runner("fake");
    let output = f
        .new_with_installer("game", &["--runner", "fake"], "break-wineserver")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(
        text.contains("couldn't confirm the installer's processes stopped"),
        "{text}"
    );
    assert!(text.contains("The installer itself finished"), "{text}");
    assert!(text.contains("`wineo stop game`"), "{text}");
    assert!(f.installer_recorded("game"));

    // The cleanup needs the same wineserver, so it can't succeed until that
    // is back, and the environment stays refused until then.
    let failed = f.run(&["stop", "game"]);
    assert!(!failed.status.success());
    assert!(f.installer_recorded("game"));
    f.install_runner("fake");
    assert_success(&f.run(&["stop", "game"]));
    assert!(!f.installer_recorded("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_broken_environment_config_does_not_block_installer_cleanup() {
    let f = Fixture::new();
    f.install_runner("fake");
    let output = f
        .new_with_installer("game", &["--runner", "fake"], "break-wineserver")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(f.installer_recorded("game"));

    f.environment("game", "invalid = [TOML");
    f.install_runner("fake");
    assert_success(&f.run(&["stop", "game"]));
    assert!(!f.installer_recorded("game"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn a_proton_installer_lasts_until_its_process_group_is_gone() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    let status = f
        .new_with_installer("hades", &["--runner", "GE-Proton9-20"], "handoff")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    // umu exited right away. Only the wait on its group covers the handoff.
    assert!(f.prefix("hades").join("handoff-done").exists());
    assert!(!f.installer_recorded("hades"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn ctrl_c_cancels_a_proton_installer_through_its_group() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    let child = f
        .new_with_installer("hades", &["--runner", "GE-Proton9-20"], "setup")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("hades"));

    signal(&child, "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    assert!(!f.fake_program_running("hades"));
    assert!(!f.installer_recorded("hades"));
}

/// An unresolved installer record for `name`, as if wineo had died mid-install.
fn record_unresolved(f: &Fixture, name: &str, text: &str) {
    let dir = f.runtime(name).dir().to_owned();
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("operation.toml"), text).unwrap();
}

/// The group a Proton installer record names, as its leader's pid.
#[cfg(target_os = "linux")]
fn recorded_group(f: &Fixture, name: &str) -> u32 {
    fs::read_to_string(f.runtime(name).dir().join("operation.toml"))
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("group = "))
        .and_then(|group| group.trim().parse().ok())
        .expect("the record names a group")
}

#[cfg(target_os = "linux")]
#[test]
fn a_crashed_proton_installer_is_stopped_through_its_group() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    let mut child = f
        .new_with_installer("hades", &["--runner", "GE-Proton9-20"], "setup")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for("the installer to start", || f.fake_program_running("hades"));
    wait_for("the record to name its group", || {
        fs::read_to_string(f.runtime("hades").dir().join("operation.toml"))
            .is_ok_and(|text| text.contains("group = "))
    });
    signal(&child, "-KILL");
    child.wait().unwrap();
    let group = recorded_group(&f, "hades");
    assert!(PathBuf::from(format!("/proc/{group}")).exists());

    let stopped = f.run(&["stop", "hades"]);
    assert_success(&stopped);
    assert!(
        stderr(&stopped).contains("so it stopped anything left behind"),
        "{}",
        stderr(&stopped)
    );
    // The orphaned leader may remain a zombie until the system reaps it.
    wait_for("umu's group to have no live members", || {
        wineo_core::process::group_has_live_members(group) == Some(false)
    });
    assert!(!f.installer_recorded("hades"));
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_group_that_reused_the_number_is_never_signalled() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    f.proton_environment("hades", "GE-Proton9-20", "");
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap();
    for (boot_id, reused) in [(boot.trim(), true), ("some-other-boot", false)] {
        // Something unrelated now leads a group with the recorded number.
        let mut bystander = KillOnDrop::new(
            Command::new("sleep")
                .arg("30")
                .process_group(0)
                .spawn()
                .unwrap(),
        );
        let group = bystander.id();
        let started = fs::read_to_string(format!("/proc/{group}/stat")).unwrap();
        let started: u64 = started[started.rfind(')').unwrap() + 1..]
            .split_whitespace()
            .nth(19)
            .unwrap()
            .parse()
            .unwrap();
        // Either the leader started at another time, or the record is from
        // another boot.
        let leader_start = if reused { started + 1 } else { started };
        record_unresolved(
            &f,
            "hades",
            &format!(
                "operation = \"install\"\nprogram = \"setup\"\nprefix = \"{}\"\ngroup = {group}\nboot_id = \"{boot_id}\"\nleader_start = {leader_start}\nstarted_at = \"2026-09-20T00:00:00Z\"\n\n[runner]\nname = \"GE-Proton9-20\"\n\n[runner.kind.proton]\nroot = \"/nonexistent\"\n",
                f.prefix("hades").display()
            ),
        );
        let stopped = f.run(&["stop", "hades"]);
        assert_success(&stopped);
        assert!(
            stderr(&stopped).contains("what it started had already exited"),
            "{}",
            stderr(&stopped)
        );
        assert!(bystander.try_wait().unwrap().is_none(), "it was signalled");
        assert!(!f.installer_recorded("hades"));
    }
}

#[test]
fn winetricks_refuses_before_touching_the_prefix() {
    let f = Fixture::new();
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.environment("app", &format!("dxvk = \"dxvk-2.7\"\n\n{APP}"));
    record_unresolved(&f, "app", "not a record [");

    let refused = f.run_sandboxed(&["winetricks", "app", "-q", "corefonts"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("last installer did not finish cleanly"),
        "{}",
        stderr(&refused)
    );
    assert!(f.manifest("app").is_empty(), "{}", f.manifest("app"));
    assert!(f.reg_log("app").is_empty(), "{}", f.reg_log("app"));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn an_unreadable_installer_record_stays_blocked_until_manual_cleanup() {
    let f = Fixture::new();
    f.environment("app", APP);
    f.environment("other", APP);
    record_unresolved(&f, "app", "");

    let refused = f.run(&["start", "app"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("`wineo stop app`"),
        "{}",
        stderr(&refused)
    );

    let stopped = f.run(&["stop", "app"]);
    assert!(!stopped.status.success());
    assert!(stderr(&stopped).contains("delete"), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("operation.toml"),
        "{}",
        stderr(&stopped)
    );
    assert!(f.installer_recorded("app"));
    let still_blocked = f.run(&["exec", "app", "exit-0"]);
    assert!(!still_blocked.status.success());
    assert_success(&f.run(&["exec", "other", "exit-0"]));

    fs::remove_file(f.runtime("app").operation_path()).unwrap();
    assert_success(&f.run(&["exec", "app", "exit-0"]));
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn restart_is_refused_rather_than_cleaning_up() {
    let f = Fixture::new();
    f.environment("app", APP);
    record_unresolved(&f, "app", "");
    let refused = f.run(&["restart", "app"]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("last installer did not finish cleanly"),
        "{}",
        stderr(&refused)
    );
    assert!(f.installer_recorded("app"));
}

/// A `.lnk` pointing at `target`, with the one field a scan reads.
fn lnk(target: &str) -> Vec<u8> {
    fn set(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut info = vec![0u8; 0x1C];
    let base_at = u32::try_from(info.len()).unwrap();
    info.extend(target.bytes());
    info.push(0);
    let suffix_at = u32::try_from(info.len()).unwrap();
    info.push(0);
    let size = u32::try_from(info.len()).unwrap();
    set(&mut info, 0, size);
    set(&mut info, 4, 0x1C);
    set(&mut info, 8, 1);
    set(&mut info, 16, base_at);
    set(&mut info, 24, suffix_at);

    let mut out = vec![0u8; 0x4C];
    set(&mut out, 0, 0x4C);
    out[4..20].copy_from_slice(&[
        0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46,
    ]);
    set(&mut out, 20, 2);
    out.extend(info);
    out
}

#[cfg_attr(target_os = "macos", ignore = "plan 0078 step 4: process lifecycle")]
#[test]
fn set_leaves_icons_for_later_while_an_installer_is_unresolved() {
    let f = Fixture::new();
    f.environment("app", APP);
    let prefix = f.prefix("app");
    fs::create_dir_all(prefix.join("dosdevices")).unwrap();
    symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    fs::create_dir_all(prefix.join("drive_c/Game")).unwrap();
    fs::write(prefix.join("drive_c/Game/game.exe"), b"").unwrap();
    let menu = prefix.join("drive_c/ProgramData/Microsoft/Windows/Start Menu/Programs");
    fs::create_dir_all(&menu).unwrap();
    fs::write(menu.join("Game.lnk"), lnk(r"C:\Game\game.exe")).unwrap();
    record_unresolved(&f, "app", "");

    // Pulling out the icon would run wine in the prefix, so it waits.
    assert_success(&f.run(&[
        "set",
        "app",
        r"targets.game.exe=C:\Game\game.exe",
        "targets.game.desktop=true",
    ]));
    assert!(
        f.root
            .path()
            .join("data/applications/wineo-app-game.desktop")
            .exists()
    );
    assert!(!prefix.join("menubuilder.log").exists());

    // An unreadable record stays blocked until someone confirms cleanup.
    let stopped = f.run(&["stop", "app"]);
    assert!(!stopped.status.success());
    assert!(
        stderr(&stopped).contains("operation.toml"),
        "{}",
        stderr(&stopped)
    );
    assert!(f.installer_recorded("app"));

    // This fixture has no installer process, so manual cleanup is safe.
    fs::remove_file(f.runtime("app").operation_path()).unwrap();
    assert_success(&f.run(&["set", "app", "targets.game.name=Game"]));
    assert!(prefix.join("menubuilder.log").exists());
}
