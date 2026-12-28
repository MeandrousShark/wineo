// The fake Steam client and the sweep read /proc and signal through pidfds,
// so these tests only run on Linux.
#![cfg(target_os = "linux")]

use crate::common;

use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::steam::{SteamFixture, read_pid};
use common::{KillOnDrop, assert_success, stderr, stdout, wait_for};

fn signal(pid: u32, kind: &str) {
    assert!(
        Command::new("kill")
            .args([kind, &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
}

fn alive(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| stat.rsplit_once(") ").map(|(_, fields)| fields.to_owned()))
        .is_some_and(|fields| !fields.starts_with('Z'))
}

fn fixture_supervisors(s: &SteamFixture) -> Vec<u32> {
    let marker = format!("WINEO_TEST_STEAM_FIXTURE={}", s.f.root.path().display());
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
        .filter(|pid| {
            let root = format!("/proc/{pid}");
            let command = fs::read(format!("{root}/cmdline")).unwrap_or_default();
            let environment = fs::read(format!("{root}/environ")).unwrap_or_default();
            command
                .split(|byte| *byte == 0)
                .any(|argument| argument == b"__supervise")
                && environment
                    .split(|byte| *byte == 0)
                    .any(|entry| entry == marker.as_bytes())
        })
        .collect()
}

fn parent_pid(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn process_group(pid: u32) -> u32 {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    stat.rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .nth(2)
        .unwrap()
        .parse()
        .unwrap()
}

/// Waits for the supervisor to record its claim, since the reaper's child can
/// exist while the run state is still in its starting phase.
fn claimed_pid(s: &SteamFixture) -> u32 {
    let mut pid = 0;
    wait_for("the run to claim its reaper", || {
        let state = s.f.state("civ");
        if state.contains("phase = \"starting\"") {
            return false;
        }
        pid = state
            .lines()
            .find_map(|line| line.strip_prefix("pid = "))
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        pid != 0
    });
    pid
}

#[test]
fn start_claims_reaper_and_stop_leaves_steam_client_alive() {
    let s = SteamFixture::new();
    s.config("");
    let started = s.run(&["start", "civ", "--target", "steam", "--", "--windowed"]);
    assert_success(&started);
    assert!(
        stdout(&started).contains("Asked Steam to start civ."),
        "{}",
        stdout(&started)
    );
    wait_for("Steam dispatch", || s.dispatch_count() == 1);
    // A client is already running, so there is nothing to start silently.
    assert_eq!(dispatches(&s), ["-applaunch 289070 --windowed"]);
    wait_for("Steam reaper claim", || {
        let state = s.f.state("civ");
        state.contains("target = \"steam\"") && state.contains("running_at = ")
    });
    let reaper = claimed_pid(&s);
    assert_eq!(process_group(reaper), process_group(s.client_pid()));
    let status = s.run(&["status", "civ"]);
    assert_success(&status);
    assert!(
        stdout(&status).contains("civ: running"),
        "{}",
        stdout(&status)
    );
    let listed = s.run(&["list"]);
    assert_success(&listed);
    assert!(stdout(&listed).contains("running"), "{}", stdout(&listed));
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    assert!(alive(s.client_pid()), "Stop signaled the fake Steam client");
    assert!(!s.f.stats_log("civ").exists());
}

fn dispatches(s: &SteamFixture) -> Vec<String> {
    fs::read_to_string(&s.dispatches)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_cold_start_runs_steam_silently_and_the_launch_waits_for_the_client() {
    let s = SteamFixture::cold();
    s.hold_silent_start();
    s.config("");
    let started = s.run(&["start", "civ", "--target", "steam", "--", "--windowed"]);
    assert_success(&started);
    wait_for("the silent start", || s.dispatch_count() == 1);
    // Many polls of the helper's 250 ms wait pass here, so a launch that
    // didn't wait for the client would already be sent.
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(dispatches(&s), ["-silent"]);
    s.release_silent_start();
    wait_for("the launch", || s.dispatch_count() == 2);
    assert_eq!(dispatches(&s), ["-silent", "-applaunch 289070 --windowed"]);
    wait_for("Steam reaper claim", || {
        let state = s.f.state("civ");
        state.contains("target = \"steam\"") && state.contains("running_at = ")
    });
    let reaper = claimed_pid(&s);
    assert_eq!(process_group(reaper), process_group(s.client_pid()));
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    assert!(alive(s.client_pid()), "Stop signaled the fake Steam client");
}

#[test]
fn a_steam_client_still_starting_gets_no_second_start_and_the_launch_waits() {
    let s = SteamFixture::starting();
    s.config("");
    let started = s.run(&["start", "civ", "--target", "steam"]);
    assert_success(&started);
    // Many polls of the helper's 250 ms wait pass here, so a launch that
    // didn't wait for the client would already be sent, and a cold start
    // would have sent `-silent`.
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(dispatches(&s), Vec::<String>::new());
    s.release_client_ready();
    wait_for("the launch", || s.dispatch_count() == 1);
    assert_eq!(dispatches(&s), ["-applaunch 289070"]);
    wait_for("Steam reaper claim", || {
        let state = s.f.state("civ");
        state.contains("target = \"steam\"") && state.contains("running_at = ")
    });
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn a_steam_client_updating_at_start_holds_the_launch_and_the_run_succeeds() {
    let s = SteamFixture::starting();
    s.config("");
    s.append_client_log(concat!(
        "[2026-11-13 10:32:51] Startup - updater built Oct 21 2026 21:09:45\n",
        "[2026-11-13 10:32:51] Startup - Steam Client launched with: '/home/user/.local/share/Steam/ubuntu12_32/steam' '-srt-logger-opened' '-silent'\n",
        "[2026-11-13 10:32:51] Checking for update on startup\n",
    ));
    let started = s
        .wineo()
        .env("WINEO_TEST_STEAM_START_TIMEOUT_MS", "2000")
        .env("WINEO_TEST_STEAM_CLIENT_WAIT_MS", "500")
        .env("WINEO_TEST_STEAM_CLIENT_STALL_MS", "2500")
        .args(["start", "civ", "--target", "steam"])
        .output()
        .unwrap();
    assert_success(&started);
    // The update outlasts both the start limit and the client wait, and each
    // line keeps the log well inside the silence limit.
    for done in 1..=40 {
        thread::sleep(Duration::from_millis(100));
        s.append_client_log(&format!(
            "[2026-11-13 10:32:52] Downloading update ({done},000 of 40,000 KB)...\n"
        ));
        assert_eq!(dispatches(&s), Vec::<String>::new());
        assert!(
            !s.f.state("civ").contains("status = \"failed\""),
            "the client update was treated as a failed start"
        );
    }
    s.append_client_log(concat!(
        "[2026-11-13 10:33:10] Update complete, launching Steam...\n",
        "[2026-11-13 10:33:10] Shutdown\n\n\n",
        "[2026-11-13 10:33:11] Startup - updater built Nov  9 2026 22:38:13\n",
        "[2026-11-13 10:33:11] Verifying installation...\n",
    ));
    s.release_client_ready();
    wait_for("the launch", || s.dispatch_count() == 1);
    assert_eq!(dispatches(&s), ["-applaunch 289070"]);
    claimed_pid(&s);
    let status = s.run(&["status", "civ"]);
    assert!(
        stdout(&status).contains("civ: running"),
        "{}",
        stdout(&status)
    );
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn a_steam_client_that_never_gets_ready_gets_the_launch_after_the_client_wait() {
    let s = SteamFixture::starting();
    s.config("");
    let started = s
        .wineo()
        .env("WINEO_TEST_STEAM_CLIENT_WAIT_MS", "1500")
        .args(["start", "civ", "--target", "steam"])
        .output()
        .unwrap();
    assert_success(&started);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(dispatches(&s), Vec::<String>::new());
    wait_for("the launch", || s.dispatch_count() == 1);
    assert_eq!(dispatches(&s), ["-applaunch 289070"]);
    // The fake `steam` waits on the client's request pipe until it reads.
    s.release_client_ready();
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn a_cold_started_client_that_quits_gets_one_silent_restart_then_the_launch() {
    let s = SteamFixture::cold();
    s.hold_client_ready();
    s.config("");
    let started = s
        .wineo()
        .env("WINEO_TEST_STEAM_CLIENT_WAIT_MS", "10000")
        .args(["start", "civ", "--target", "steam"])
        .output()
        .unwrap();
    assert_success(&started);
    let first = s.client_pid();
    // Several polls of the helper, so it has seen the client coming up. The
    // fake `steam -silent` has already exited, as `steam.sh` does once its
    // client is gone.
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(dispatches(&s), ["-silent"]);
    signal(first, "-KILL");
    wait_for("the silent restart", || s.dispatch_count() == 2);
    assert_eq!(dispatches(&s), ["-silent", "-silent"]);
    s.release_client_ready();
    wait_for("the launch", || s.dispatch_count() == 3);
    assert_eq!(dispatches(&s), ["-silent", "-silent", "-applaunch 289070"]);
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn a_client_relaunching_itself_under_our_silent_start_gets_no_second_start() {
    let s = SteamFixture::cold();
    s.hold_client_ready();
    s.relaunch_client_once();
    s.config("");
    let started = s
        .wineo()
        .env("WINEO_TEST_STEAM_CLIENT_WAIT_MS", "20000")
        .args(["start", "civ", "--target", "steam"])
        .output()
        .unwrap();
    assert_success(&started);
    let first = s.client_pid();
    // Several polls of the helper, so it has seen the client coming up.
    thread::sleep(Duration::from_millis(1000));
    signal(first, "-KILL");
    let pids = s.f.root.path().join("steam-client-pid");
    wait_for("the relaunched client", || {
        fs::read_to_string(&pids).unwrap().lines().count() == 2
    });
    // Polls of the helper pass with the new client up, after a gap that
    // `steam -silent` outlived.
    thread::sleep(Duration::from_millis(700));
    assert_eq!(dispatches(&s), ["-silent"]);
    s.release_client_ready();
    wait_for("the launch", || s.dispatch_count() == 2);
    assert_eq!(dispatches(&s), ["-silent", "-applaunch 289070"]);
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn a_launch_waits_out_the_first_stage_of_a_two_stage_start() {
    let s = SteamFixture::cold();
    s.start_in_two_stages();
    s.config("");
    assert_success(&s.run(&["start", "civ", "--target", "steam"]));
    let first = s.client_pid();
    let pid_file = s.f.root.path().join(".steam/steam.pid");
    wait_for("the first stage to hold the pipe", || {
        fs::read_to_string(&pid_file).is_ok_and(|pid| pid.trim() == first.to_string())
    });
    // Many polls of the helper's 250 ms wait pass here, so a launch that
    // took the first stage for the client would already be sent.
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(dispatches(&s), ["-silent"]);
    s.end_first_stage();
    wait_for("the launch", || s.dispatch_count() == 2);
    assert_eq!(dispatches(&s), ["-silent", "-applaunch 289070"]);
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn the_launch_is_sent_when_the_wait_for_the_client_runs_out() {
    let s = SteamFixture::cold();
    s.make_silent_start_inert();
    s.set_mode("none");
    s.config("");
    let started = s
        .wineo()
        .env("WINEO_TEST_STEAM_CLIENT_WAIT_MS", "3000")
        .args(["start", "civ"])
        .output()
        .unwrap();
    assert_success(&started);
    wait_for("the silent start", || s.dispatch_count() == 1);
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(dispatches(&s), ["-silent"]);
    wait_for("the launch", || s.dispatch_count() == 2);
    assert_eq!(dispatches(&s), ["-silent", "-applaunch 289070"]);
}

#[test]
fn run_waits_for_natural_exit_and_sets_hook_variables() {
    let s = SteamFixture::new();
    s.set_mode("exit");
    let hook_log = s.f.root.path().join("hooks.log");
    let pfx = s.root.join("steamapps/compatdata/289070/pfx");
    fs::create_dir_all(&pfx).unwrap();
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"before:%s:%s:%s:%s:%s:%s\\n\" \"$WINEO_ENVIRONMENT\" \"$WINEO_TARGET\" \"$WINEO_LAUNCHER\" \"$WINEO_APP_ID\" \"$WINEO_PREFIX\" \"${{WINEO_EXE-unset}}\" >> {}'\nafter = 'printf \"after:%s:%s:%s:%s\\n\" \"$WINEO_END\" \"${{WINEO_EXIT_CODE-unset}}\" \"$WINEO_SECONDS\" \"$WINEO_HOOK\" >> {}'\n",
        hook_log.display(), hook_log.display()
    ));
    let ran = s.run(&["run", "civ"]);
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    let hooks = fs::read_to_string(&hook_log).unwrap();
    assert!(
        hooks.contains(&format!(
            "before:civ:steam:steam:289070:{}:unset",
            pfx.display()
        )),
        "{hooks}"
    );
    assert!(hooks.contains("after:exited::"), "{hooks}");
    assert!(hooks.contains(":after"), "{hooks}");
    assert_eq!(hooks.lines().count(), 2, "{hooks}");
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn hook_prefix_comes_from_the_library_with_the_game_manifest() {
    let s = SteamFixture::new();
    let library = s.f.root.path().join("second-library");
    let root_pfx = s.root.join("steamapps/compatdata/289070/pfx");
    fs::remove_file(s.root.join("steamapps/appmanifest_289070.acf")).unwrap();
    fs::create_dir_all(&root_pfx).unwrap();
    s.add_library(&library);
    s.set_game_progress_in(&library, "289070", "Civilization VI", 4, 0, 0);
    s.set_mode("exit");
    let hook_log = s.f.root.path().join("hooks.log");
    let pfx = library.join("steamapps/compatdata/289070/pfx");
    fs::create_dir_all(&pfx).unwrap();
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"%s\\n\" \"$WINEO_PREFIX\" > {}'\n",
        hook_log.display()
    ));

    let ran = s.run(&["run", "civ"]);

    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    assert_eq!(
        fs::read_to_string(hook_log).unwrap().trim(),
        pfx.display().to_string()
    );
}

#[test]
fn steam_started_game_is_visible_and_stop_runs_no_hooks() {
    let s = SteamFixture::new();
    let marker = s.f.root.path().join("hooks");
    s.config(&format!(
        "[hooks]\nbefore = 'touch {}'\nafter = 'touch {}'\n",
        marker.display(),
        marker.display()
    ));
    s.launch_from_steam("289070");
    wait_for("Steam started game status", || {
        stdout(&s.run(&["status", "civ"])).contains("started from Steam")
    });
    let started = s.run(&["start", "civ"]);
    assert_success(&started);
    assert!(
        stderr(&started).contains("already running (started from Steam)"),
        "{}",
        stderr(&started)
    );
    let run = s.run(&["run", "civ"]);
    assert!(!run.status.success());
    assert_eq!(s.dispatch_count(), 0);
    assert!(!marker.exists());
    assert_success(&s.run(&["stop", "civ"]));
    wait_for("Steam reaper stopped", || {
        stdout(&s.run(&["status", "civ"])).contains("inactive")
    });
    assert!(alive(s.client_pid()));
    assert!(!marker.exists());
}

#[test]
fn game_started_during_before_is_adopted_without_dispatch() {
    let s = SteamFixture::new();
    let marker = s.f.root.path().join("after");
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"AppId=289070 hold\\n\" > {}; sleep 0.3'\nafter = 'touch {}'\n",
        s.fifo.display(),
        marker.display()
    ));
    let started = s.run(&["start", "civ"]);
    assert_success(&started);
    assert!(
        stdout(&started).contains("Steam had already launched it"),
        "{}",
        stdout(&started)
    );
    assert_eq!(s.dispatch_count(), 0);
    assert!(!marker.exists(), "after ran while the game was alive");
    assert_success(&s.run(&["stop", "civ"]));
    wait_for("after hook", || marker.exists());
}

#[test]
fn a_missing_reaper_fails_after_short_test_timeout_and_runs_after() {
    let s = SteamFixture::new();
    s.set_mode("none");
    let marker = s.f.root.path().join("after");
    s.config(&format!(
        "[hooks]\nafter = 'printf \"%s\" \"$WINEO_END\" > {}'\n",
        marker.display()
    ));
    assert_success(&s.run_with_start_timeout(&["start", "civ"], 500));
    s.f.wait_for_run_end("civ", "failed");
    // The shell creates the file before printf writes to it.
    wait_for("failed after hook", || {
        fs::read_to_string(&marker).is_ok_and(|text| !text.is_empty())
    });
    assert_eq!(fs::read_to_string(marker).unwrap(), "failed");
    assert!(
        s.f.log("civ").contains("Steam didn't start civ."),
        "{}",
        s.f.log("civ")
    );
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn missing_reaper_failure_is_logged_before_the_after_hook_starts() {
    let s = SteamFixture::new();
    s.set_mode("none");
    let captured = s.f.root.path().join("log-at-after");
    let finished = s.f.root.path().join("after-finished");
    s.config(&format!(
        "[hooks]\nafter = 'cat {} > {}; touch {}; sleep 0.3'\n",
        s.f.runtime("civ").log_path().display(),
        captured.display(),
        finished.display()
    ));
    assert_success(&s.run_with_start_timeout(&["start", "civ"], 500));
    wait_for("after hook log capture", || finished.exists());
    let log = fs::read_to_string(captured).unwrap();
    assert!(log.contains("Steam didn't start civ."), "{log}");
    s.f.wait_for_run_end("civ", "failed");
}

#[test]
fn attached_run_exits_one_when_steam_never_starts_the_game() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    let ran = s.run_with_start_timeout(&["run", "civ"], 500);
    assert_eq!(ran.status.code(), Some(1), "{}", stderr(&ran));
    assert!(stderr(&ran).contains("Steam didn't start civ."));
    s.f.wait_for_run_end("civ", "failed");
    assert!(!s.f.stats_log("civ").exists());
}

/// An attached `wineo run civ`, in its own group so a failed assertion can't
/// leave it or its fake Steam running. Its stderr goes to a file.
fn spawn_run(s: &SteamFixture, env: &[(&str, &str)]) -> (KillOnDrop, std::path::PathBuf) {
    let log = s.f.root.path().join("run-stderr");
    let mut command = s.wineo();
    command
        .envs(env.iter().copied())
        .args(["run", "civ"])
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log).unwrap());
    (KillOnDrop::group(command.spawn().unwrap()), log)
}

/// The exit code of a run that must end within `limit`, so a run held for
/// the 30 minute cap fails the test instead of hanging it.
fn finish(run: &mut KillOnDrop, limit: Duration) -> Option<i32> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = run.try_wait().unwrap() {
            return status.code();
        }
        assert!(Instant::now() < deadline, "the run is still going");
        thread::sleep(Duration::from_millis(50));
    }
}

fn wait_starting(s: &SteamFixture) {
    wait_for("starting state", || {
        s.f.state("civ").contains("phase = \"starting\"")
    });
}

#[test]
fn a_shader_pass_keeps_a_steam_launch_starting_past_the_start_window() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    let (mut run, _) = spawn_run(&s, &[("WINEO_TEST_STEAM_START_TIMEOUT_MS", "5000")]);
    wait_starting(&s);
    s.append_launch_task("289070", "ProcessingShaderCache");
    thread::sleep(Duration::from_millis(6500));
    assert!(run.try_wait().unwrap().is_none(), "the pass ended the run");
    s.append_launch_task("289070", "CreatingProcess");
    s.launch_from_steam("289070");
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    assert_eq!(finish(&mut run, Duration::from_secs(15)), Some(130));
}

#[test]
fn a_shader_pass_from_an_earlier_launch_does_not_hold_this_one() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    s.append_launch_task("289070", "ProcessingShaderCache");
    let (mut run, log) = spawn_run(&s, &[("WINEO_TEST_STEAM_START_TIMEOUT_MS", "500")]);
    assert_eq!(finish(&mut run, Duration::from_secs(15)), Some(1));
    let stderr = fs::read_to_string(log).unwrap();
    assert!(stderr.contains("Steam didn't start civ."), "{stderr}");
    s.f.wait_for_run_end("civ", "failed");
}

#[test]
fn a_shader_pass_is_waited_on_only_up_to_its_cap() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    let began = Instant::now();
    let (mut run, log) = spawn_run(
        &s,
        &[
            ("WINEO_TEST_STEAM_START_TIMEOUT_MS", "3000"),
            ("WINEO_TEST_STEAM_SHADER_CAP_MS", "2000"),
        ],
    );
    wait_starting(&s);
    s.append_launch_task("289070", "ProcessingShaderCache");
    assert_eq!(finish(&mut run, Duration::from_secs(20)), Some(1));
    // The pass is seen after it is written, then held for the cap, and the
    // usual window follows. Without the pass the run ends at 3 s.
    assert!(began.elapsed() >= Duration::from_millis(4500));
    let stderr = fs::read_to_string(log).unwrap();
    assert!(stderr.contains("Steam didn't start civ."), "{stderr}");
}

#[test]
fn a_shader_pass_ends_when_steam_goes_away_during_it() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    let (mut run, log) = spawn_run(
        &s,
        &[
            ("WINEO_TEST_STEAM_START_TIMEOUT_MS", "3000"),
            ("WINEO_TEST_STEAM_CLIENT_ABSENT_MS", "500"),
        ],
    );
    wait_starting(&s);
    s.append_launch_task("289070", "ProcessingShaderCache");
    thread::sleep(Duration::from_millis(1500));
    assert!(run.try_wait().unwrap().is_none());
    signal(s.client_pid(), "-KILL");
    assert_eq!(finish(&mut run, Duration::from_secs(20)), Some(1));
    let stderr = fs::read_to_string(log).unwrap();
    assert!(stderr.contains("Steam didn't start civ."), "{stderr}");
}

#[test]
fn staging_progress_keeps_a_steam_launch_starting_past_the_normal_limit() {
    let s = SteamFixture::new();
    s.set_game_progress("289070", "Civilization VI", 1030, 100, 0);
    s.set_mode("none");
    s.config("");
    let started = s
        .wineo()
        .env("WINEO_TEST_STEAM_START_TIMEOUT_MS", "250")
        .env("WINEO_TEST_STEAM_STALL_TIMEOUT_MS", "1800")
        .args(["start", "civ"])
        .output()
        .unwrap();
    assert_success(&started);
    wait_for("updating game starting", || {
        s.f.state("civ").contains("phase = \"starting\"")
    });
    let status = s.run(&["status", "civ"]);
    assert!(
        stdout(&status).contains("civ: starting"),
        "{}",
        stdout(&status)
    );
    let listed = s.run(&["list"]);
    assert!(stdout(&listed).contains("starting"), "{}", stdout(&listed));
    let json = s.run(&["status", "--json", "civ"]);
    assert_success(&json);
    let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(json["state"], "starting");
    assert_eq!(json["started_by"], "wineo");
    assert!(json["run"]["pid"].is_null());
    for staged in 1..=16 {
        thread::sleep(Duration::from_millis(150));
        s.set_game_progress("289070", "Civilization VI", 1030, 100, staged);
        assert!(
            !s.f.state("civ").contains("status = \"failed\""),
            "staging progress was treated as a stall"
        );
    }
    s.launch_from_steam("289070");
    wait_for("reaper claimed after staging", || {
        s.f.state("civ").contains("running_at = ")
    });
    let status = s.run(&["status", "civ"]);
    assert!(
        stdout(&status).contains("civ: running"),
        "{}",
        stdout(&status)
    );
    let listed = s.run(&["list"]);
    assert!(stdout(&listed).contains("running"), "{}", stdout(&listed));
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn stalled_update_fails_even_though_steam_still_says_updating() {
    let s = SteamFixture::new();
    s.add_game("289070", "Civilization VI", 1030);
    s.set_mode("none");
    s.config("");
    assert_success(
        &s.wineo()
            .env("WINEO_TEST_STEAM_STALL_TIMEOUT_MS", "500")
            .args(["start", "civ"])
            .output()
            .unwrap(),
    );
    s.f.wait_for_run_end("civ", "failed");
    assert!(s.f.log("civ").contains("Steam didn't start civ."));
    assert_eq!(s.dispatch_count(), 1);
}

#[test]
fn completed_update_gets_a_fresh_start_window_and_the_run_succeeds() {
    let s = SteamFixture::new();
    s.set_game_progress("289070", "Civilization VI", 1030, 100, 0);
    s.set_mode("none");
    s.config("");
    let child = s
        .wineo()
        .env("WINEO_TEST_STEAM_START_TIMEOUT_MS", "1200")
        .env("WINEO_TEST_STEAM_STALL_TIMEOUT_MS", "5000")
        .args(["run", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("update launch dispatch", || s.dispatch_count() == 1);
    thread::sleep(Duration::from_millis(1800));
    s.set_game_progress("289070", "Civilization VI", 4, 100, 100);
    thread::sleep(Duration::from_millis(500));
    let mut request = fs::OpenOptions::new().write(true).open(&s.fifo).unwrap();
    writeln!(request, "AppId=289070 exit").unwrap();
    drop(request);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    s.f.wait_for_run_end("civ", "exited");
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn transient_unknown_manifest_after_updating_does_not_end_the_run() {
    let s = SteamFixture::new();
    s.set_game_progress("289070", "Civilization VI", 1030, 100, 0);
    s.set_mode("none");
    s.config("");
    assert_success(
        &s.wineo()
            .env("WINEO_TEST_STEAM_START_TIMEOUT_MS", "1500")
            .env("WINEO_TEST_STEAM_STALL_TIMEOUT_MS", "5000")
            .args(["start", "civ"])
            .output()
            .unwrap(),
    );
    wait_for("updating dispatch", || s.dispatch_count() == 1);
    thread::sleep(Duration::from_millis(1700));
    fs::write(s.root.join("steamapps/appmanifest_289070.acf"), "rewriting").unwrap();
    thread::sleep(Duration::from_millis(700));
    assert!(!s.f.state("civ").contains("status = \"failed\""));
    s.set_game_progress("289070", "Civilization VI", 4, 100, 100);
    s.launch_from_steam("289070");
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn claim_state_write_failure_does_not_fail_a_live_attached_run() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    let child = s
        .wineo()
        .env("WINEO_TEST_STEAM_START_TIMEOUT_MS", "5000")
        .args(["run", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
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
    assert!(stderr(&output).contains("warning:"), "{}", stderr(&output));
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn a_failed_steam_spawn_fails_the_run_and_runs_after() {
    let s = SteamFixture::new();
    let marker = s.f.root.path().join("after");
    s.config(&format!(
        "[hooks]\nafter = 'printf \"%s\" \"$WINEO_END\" > {}'\n",
        marker.display()
    ));
    let ran = s
        .wineo()
        .env("PATH", &s.f.sandbox)
        .args(["run", "civ"])
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(1), "{}", stderr(&ran));
    assert!(
        stderr(&ran).contains("failed to start Steam"),
        "{}",
        stderr(&ran)
    );
    assert_eq!(fs::read_to_string(marker).unwrap(), "failed");
    assert_eq!(s.dispatch_count(), 0);
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn detached_spawn_failure_fails_start_and_runs_after_once() {
    let s = SteamFixture::new();
    let marker = s.f.root.path().join("after");
    s.config(&format!(
        "[hooks]\nafter = 'printf \"%s\\n\" \"$WINEO_END\" >> {}'\n",
        marker.display()
    ));
    let started = s
        .wineo()
        .env("PATH", &s.f.sandbox)
        .args(["start", "civ"])
        .output()
        .unwrap();
    assert_eq!(started.status.code(), Some(1), "{}", stderr(&started));
    assert!(
        stderr(&started).contains("failed to start Steam"),
        "{}",
        stderr(&started)
    );
    // The shell creates the file before printf writes to it.
    wait_for("failed launch after hook", || {
        fs::read_to_string(&marker).is_ok_and(|text| !text.is_empty())
    });
    assert_eq!(fs::read_to_string(marker).unwrap(), "failed\n");
    assert_eq!(s.dispatch_count(), 0);
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn two_steam_started_reapers_show_running_but_stop_refuses_and_signals_nothing() {
    let s = SteamFixture::new();
    let marker = s.f.root.path().join("hooks");
    s.config(&format!(
        "[hooks]\nbefore = 'touch {0}'\nafter = 'touch {0}'\n",
        marker.display()
    ));
    s.launch_from_steam("289070");
    s.launch_from_steam("289070");
    let install = wineo_core::steam::installs(s.f.root.path()).remove(0);
    wait_for("two Steam reapers", || {
        wineo_core::steam::matching_reapers(&install, "289070")
            .unwrap()
            .len()
            == 2
    });
    let reapers = wineo_core::steam::matching_reapers(&install, "289070").unwrap();
    let status = s.run(&["status", "civ"]);
    assert_success(&status);
    assert!(
        stdout(&status).contains("running (started from Steam)"),
        "{}",
        stdout(&status)
    );
    let json: serde_json::Value =
        serde_json::from_slice(&s.run(&["status", "--json", "civ"]).stdout).unwrap();
    assert_eq!(json["state"], "running");
    assert!(json["run"].is_null());
    for args in [
        ["stop", "civ"].as_slice(),
        ["stop", "--force", "civ"].as_slice(),
    ] {
        let stopped = s.run(args);
        assert_eq!(stopped.status.code(), Some(1));
        assert!(
            stderr(&stopped).contains("More than one Steam process matches civ."),
            "{}",
            stderr(&stopped)
        );
        assert!(reapers.iter().all(|reaper| alive(reaper.pid)));
        assert!(alive(s.client_pid()));
    }
    assert!(!marker.exists());
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn stop_during_starting_does_not_claim_a_later_reaper() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    assert_success(&s.run(&["start", "civ"]));
    wait_for("starting state", || {
        s.f.state("civ").contains("phase = \"starting\"")
    });
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
    s.launch_from_steam("289070");
    wait_for("later Steam launch", || {
        stdout(&s.run(&["status", "civ"])).contains("started from Steam")
    });
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn launch_request_that_never_exits_does_not_block_start() {
    let s = SteamFixture::new();
    s.config("");
    fs::write(s.f.root.path().join("steam-linger"), "").unwrap();
    let began = Instant::now();
    let started = s.run(&["start", "civ"]);
    assert_success(&started);
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "handoff waited for the Steam request"
    );
    wait_for("reaper claim", || {
        s.f.state("civ").contains("running_at = ")
    });
}

#[test]
fn wrong_app_id_is_not_claimed() {
    let s = SteamFixture::new();
    s.config("");
    s.set_mode("none");
    s.launch_from_steam("2890");
    assert_success(&s.run_with_start_timeout(&["start", "civ"], 500));
    s.f.wait_for_run_end("civ", "failed");
    assert!(alive(s.client_pid()));
}

#[test]
fn a_reaper_from_the_other_install_is_not_claimed() {
    let mut s = SteamFixture::new();
    s.config("");
    s.set_mode("none");
    s.launch_from_other_install("289070");
    let installs = wineo_core::steam::installs(s.f.root.path());
    let other = installs
        .iter()
        .find(|install| install.kind() == wineo_core::steam::InstallKind::Flatpak)
        .unwrap();
    wait_for("other install reaper", || {
        !wineo_core::steam::matching_reapers(other, "289070")
            .unwrap()
            .is_empty()
    });
    assert!(stdout(&s.run(&["status", "civ"])).contains("inactive"));
    assert_success(&s.run_with_start_timeout(&["start", "civ"], 500));
    s.f.wait_for_run_end("civ", "failed");
    assert_eq!(s.dispatch_count(), 1);
    assert!(
        !wineo_core::steam::matching_reapers(other, "289070")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_matching_reaper_with_an_unrelated_parent_is_not_reported_claimed_or_stopped() {
    let mut s = SteamFixture::new();
    s.config("");
    s.set_mode("none");
    let reaper = s.launch_from_unrelated_parent("289070");
    wait_for("unrelated reaper", || alive(reaper));

    let status = s.run(&["status", "civ"]);
    assert_success(&status);
    assert!(
        stdout(&status).contains("civ: inactive"),
        "{}",
        stdout(&status)
    );
    let listed = s.run(&["list"]);
    assert_success(&listed);
    assert!(!stdout(&listed).contains("running"), "{}", stdout(&listed));
    let stop = s.run(&["stop", "civ"]);
    assert_success(&stop);
    assert!(stderr(&stop).contains("not running"), "{}", stderr(&stop));
    assert!(
        alive(reaper),
        "Stop signaled a reaper with an unrelated parent"
    );

    assert_success(&s.run_with_start_timeout(&["start", "civ"], 500));
    s.f.wait_for_run_end("civ", "failed");
    assert_eq!(s.dispatch_count(), 1);
    assert!(
        alive(reaper),
        "launch claimed or stopped the unrelated reaper"
    );
    let status = s.run(&["status", "civ"]);
    assert_success(&status);
    assert!(stdout(&status).contains("failed"), "{}", stdout(&status));
    assert!(
        !stdout(&status).contains("started from Steam"),
        "{}",
        stdout(&status)
    );
    assert!(!stdout(&status).contains("running"), "{}", stdout(&status));
    let stop = s.run(&["stop", "civ"]);
    assert_success(&stop);
    assert!(stderr(&stop).contains("not running"), "{}", stderr(&stop));
    assert!(
        alive(reaper),
        "Stop signaled a reaper with an unrelated parent"
    );
}

#[test]
fn dropping_the_fixture_kills_every_tracked_process() {
    let mut s = SteamFixture::new();
    s.config("");
    s.set_mode("child");
    s.launch_from_other_install("289070");
    let installs = wineo_core::steam::installs(s.f.root.path());
    let other = installs
        .iter()
        .find(|install| install.kind() == wineo_core::steam::InstallKind::Flatpak)
        .unwrap();
    wait_for("tracked other-install reaper", || {
        !wineo_core::steam::matching_reapers(other, "289070")
            .unwrap()
            .is_empty()
    });
    let unrelated = s.launch_from_unrelated_parent("289070");
    assert!(alive(unrelated));
    fs::write(s.f.root.path().join("steam-linger"), "").unwrap();
    assert_success(&s.run(&["start", "civ"]));
    wait_for("claimed run and lingering Steam request", || {
        s.f.state("civ").contains("running_at = ")
            && read_pid(&s.request_pids).is_some()
            && read_pid(&s.child_pid).is_some()
    });
    let mut tracked = s.tracked_pids();
    tracked.extend(fixture_supervisors(&s));
    tracked.sort_unstable();
    tracked.dedup();
    let request = read_pid(&s.request_pids).unwrap();
    assert!(tracked.contains(&request));
    assert!(alive(request));
    assert!(tracked.contains(&unrelated));
    assert!(
        !fixture_supervisors(&s).is_empty(),
        "supervisor wasn't tracked"
    );

    drop(s);

    wait_for("fixture processes exited", || {
        tracked.iter().all(|pid| !alive(*pid))
    });
    assert!(tracked.iter().all(|pid| !alive(*pid)));
}

#[test]
fn fixture_cleanup_spares_a_foreign_process_with_a_stale_logged_pid() {
    let s = SteamFixture::new();
    s.config("");
    // Not a group guard: this process sits in the fake Steam client's group.
    let mut foreign = KillOnDrop::new(
        Command::new("sleep")
            .arg("30")
            .process_group(s.client_pid() as i32)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    // A historical PID can now name a stranger, even in the client's group.
    fs::write(&s.request_pids, format!("{}\n", foreign.id())).unwrap();

    drop(s);

    let survived = foreign.try_wait().unwrap().is_none();
    assert!(survived, "fixture cleanup signaled a foreign process");
}

#[test]
fn force_stop_kills_reparented_child_but_not_steam_client() {
    let s = SteamFixture::new();
    s.f.global_config("stop_timeout = 1\n");
    s.set_mode("child");
    s.config("");
    assert_success(&s.run(&["start", "civ"]));
    wait_for("reaper child", || read_pid(&s.child_pid).is_some());
    let child = read_pid(&s.child_pid).unwrap();
    assert!(alive(child));
    claimed_pid(&s);
    assert_success(&s.run(&["stop", "--force", "civ"]));
    wait_for("reparented child killed", || !alive(child));
    assert!(alive(s.client_pid()), "Stop signaled the fake Steam client");
}

#[test]
fn polite_stop_kills_a_child_reparented_away_from_the_reaper() {
    let s = SteamFixture::new();
    s.f.global_config("stop_timeout = 1\n");
    s.set_mode("child");
    s.config("");
    assert_success(&s.run(&["start", "civ"]));
    wait_for("reaper child", || read_pid(&s.child_pid).is_some());
    let child = read_pid(&s.child_pid).unwrap();
    let reaper = claimed_pid(&s);
    assert_eq!(parent_pid(child), Some(reaper));
    let stop = s
        .wineo()
        .args(["stop", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("child reparented during polite Stop", || {
        alive(child) && parent_pid(child) != Some(reaper)
    });
    let stopped = stop.wait_with_output().unwrap();
    assert_success(&stopped);
    wait_for("reparented child killed", || !alive(child));
    assert!(alive(s.client_pid()), "Stop signaled the fake Steam client");
}

#[test]
fn external_stop_makes_attached_steam_run_exit_130() {
    let s = SteamFixture::new();
    s.config("");
    let child = s
        .wineo()
        .args(["run", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("claimed run", || s.f.state("civ").contains("running_at = "));
    assert_success(&s.run(&["stop", "civ"]));
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn ctrl_c_during_starting_stops_the_wait() {
    let s = SteamFixture::new();
    s.set_mode("none");
    s.config("");
    let child = s
        .wineo()
        .args(["run", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("starting state", || {
        s.f.state("civ").contains("phase = \"starting\"")
    });
    signal(child.id(), "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn ctrl_c_during_running_stops_the_reaper_tree() {
    let s = SteamFixture::new();
    s.config("");
    let child = s
        .wineo()
        .args(["run", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("claimed run", || s.f.state("civ").contains("running_at = "));
    signal(child.id(), "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("press Ctrl+C again to force it"),
        "{}",
        stderr(&output)
    );
    s.f.wait_for_run_end("civ", "stopped");
    assert!(alive(s.client_pid()));
}

#[test]
fn second_ctrl_c_forces_a_steam_run_without_waiting_for_stop_timeout() {
    let s = SteamFixture::new();
    s.f.global_config("stop_timeout = 4\n");
    s.set_mode("child");
    s.config("");
    let child = s
        .wineo()
        .args(["run", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("reaper child", || read_pid(&s.child_pid).is_some());
    let survivor = read_pid(&s.child_pid).unwrap();
    let reaper = claimed_pid(&s);
    let began = Instant::now();
    signal(child.id(), "-INT");
    wait_for("first Ctrl+C started polite Stop", || {
        alive(survivor) && parent_pid(survivor) != Some(reaper)
    });
    signal(child.id(), "-INT");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "second Ctrl+C waited for stop_timeout"
    );
    assert!(
        stderr(&output).contains("press Ctrl+C again to force it"),
        "{}",
        stderr(&output)
    );
    wait_for("forced child kill", || !alive(survivor));
    assert!(alive(s.client_pid()));
}

#[test]
fn two_reapers_started_during_before_are_not_claimed() {
    let s = SteamFixture::new();
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"AppId=289070 hold\\n\" > {0}; printf \"AppId=289070 hold\\n\" > {0}; sleep 0.3'\n",
        s.fifo.display()
    ));
    let start = s.run(&["start", "civ"]);
    assert!(!start.status.success(), "{}", stdout(&start));
    assert!(
        stderr(&start).contains("More than one Steam process matches civ."),
        "{}",
        stderr(&start)
    );
    assert_eq!(s.dispatch_count(), 0);
    assert!(alive(s.client_pid()));
}

#[test]
fn force_stop_escalates_a_detached_steam_run_after_the_reaper_exits() {
    let s = SteamFixture::new();
    s.f.global_config("stop_timeout = 4\n");
    s.set_mode("child");
    s.config("");
    assert_success(&s.run(&["start", "civ"]));
    wait_for("claimed run with reaper child", || {
        read_pid(&s.child_pid).is_some() && s.f.state("civ").contains("running_at = ")
    });
    let survivor = read_pid(&s.child_pid).unwrap();
    let reaper = claimed_pid(&s);
    let stop = s
        .wineo()
        .args(["stop", "civ"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("reaper exited during polite Stop", || {
        !alive(reaper) && alive(survivor) && parent_pid(survivor) != Some(reaper)
    });
    let began = Instant::now();
    assert_success(&s.run(&["stop", "--force", "civ"]));
    assert_success(&stop.wait_with_output().unwrap());
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "force Stop waited for stop_timeout"
    );
    wait_for("forced child kill", || !alive(survivor));
    s.f.wait_for_run_end("civ", "stopped");
    assert!(alive(s.client_pid()), "Stop signaled the fake Steam client");
    assert!(!s.f.stats_log("civ").exists());
}

#[test]
fn attached_run_exits_one_when_two_reapers_appear_during_before() {
    let s = SteamFixture::new();
    s.config(&format!(
        "[hooks]\nbefore = 'printf \"AppId=289070 hold\\n\" > {0}; printf \"AppId=289070 hold\\n\" > {0}; sleep 0.3'\n",
        s.fifo.display()
    ));
    let ran = s.run(&["run", "civ"]);
    assert_eq!(ran.status.code(), Some(1), "{}", stderr(&ran));
    assert!(
        stderr(&ran).contains("More than one Steam process matches civ."),
        "{}",
        stderr(&ran)
    );
    assert_eq!(s.dispatch_count(), 0);
    assert!(alive(s.client_pid()));
}

#[test]
fn lost_proxied_run_does_not_kill_a_live_group_or_write_a_session() {
    let s = SteamFixture::new();
    s.config("");
    let runtime = s.f.runtime("civ");
    fs::create_dir_all(runtime.dir()).unwrap();
    let pid = s.client_pid();
    let boot = wineo_core::process::boot_id().unwrap();
    let start = wineo_core::process::start_time(pid).unwrap();
    fs::write(
        runtime.dir().join("state.toml"),
        format!("status = \"running\"\nphase = \"starting\"\nmode = \"detached\"\ntarget = \"steam\"\nlauncher = \"steam\"\npid = {pid}\ngroup = {pid}\nboot_id = \"{boot}\"\nleader_start = {start}\nstarted_at = \"2026-10-07T00:00:00Z\"\nheartbeat_at = \"2026-10-07T00:01:00Z\"\n"),
    ).unwrap();
    assert!(runtime.status().unwrap().lost);
    let status = s.run(&["status", "civ"]);
    assert_success(&status);
    let state = s.f.state("civ");
    assert!(state.contains("status = \"stopped\""), "{state}");
    assert!(
        state.contains("ended_at = \"2026-10-07T00:01:00Z\""),
        "{state}"
    );
    assert!(
        alive(pid),
        "lost cleanup signaled the live fake Steam client group"
    );
    assert!(!s.f.stats_log("civ").exists());
    assert_success(&s.run(&["start", "civ"]));
}

#[test]
fn start_is_refused_while_steam_installs_or_uninstalls_the_game() {
    let s = SteamFixture::new();
    s.config("");
    for (flags, message) in [
        (1026, "Steam is still installing civ."),
        (512 | 2, "Steam is still installing civ."),
        (4 | 2048, "Steam is uninstalling civ."),
        (2, "Steam lists civ as not installed."),
    ] {
        s.add_game("289070", "Civilization VI", flags);
        let output = s.run(&["start", "civ"]);
        assert!(!output.status.success(), "{flags}");
        assert!(
            stderr(&output).contains(message),
            "{flags}: {}",
            stderr(&output)
        );
    }
    assert_eq!(s.dispatch_count(), 0);
}

#[test]
fn stop_of_a_proxied_game_goes_on_with_defaults_for_an_unreadable_global_config() {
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
        let s = SteamFixture::new();
        s.config("");
        s.f.global_config(config);
        let stopped = s.run(&["stop", "civ"]);
        assert_success(&stopped);
        let message = stderr(&stopped);
        assert_eq!(
            message.matches("warning: using default settings: ").count(),
            1,
            "{config}: {message}"
        );
        assert_eq!(message.matches(hint).count(), 1, "{config}: {message}");
        assert!(message.contains("civ is not running"), "{message}");
    }
}
