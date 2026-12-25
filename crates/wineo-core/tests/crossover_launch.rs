//! Opening a launch on CrossOver, from a child test process that has the
//! test switch set, since a test can't set it on itself.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::environment::Environment;
use wineo_core::installer::{Installer, Outcome, Output};
use wineo_core::launch::{self, ExecEvent, Launch, Overrides};
use wineo_core::paths::Paths;
use wineo_core::runtime::{RunMode, RunState, Runtime};

#[allow(dead_code)]
#[path = "common/runners.rs"]
mod runners;
#[path = "common/test_script.rs"]
mod test_script;

const ROOT: &str = "WINEO_CROSSOVER_LAUNCH_TEST_ROOT";
const DONE: &str = "crossover launch checked";

fn paths(root: &Path) -> Paths {
    Paths::from_lookup(|key| (key == "HOME").then(|| root.as_os_str().to_owned())).unwrap()
}

/// A ready bottle opens for a launch, which goes through CrossOver's wrapper
/// with the program on the `Z:` drive.
#[test]
fn starting_on_crossover_launches_through_the_wrapper() {
    run_child("crossover_open_subprocess", DONE);
}

/// An installer on CrossOver gets full x87 precision, unless the environment
/// sets the variable itself.
#[test]
fn an_installer_on_crossover_gets_full_x87_precision_unless_env_says_otherwise() {
    run_child("crossover_installer_subprocess", INSTALLER_DONE);
}

const INSTALLER_DONE: &str = "crossover installer precision checked";
const FEX: &str = "FEX_X87REDUCEDPRECISION";

#[test]
fn crossover_installer_subprocess() {
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    for (name, value, expected) in [("plain", None, "0"), ("own", Some("1"), "1")] {
        ready_bottle(root, &paths, name);
        if let Some(value) = value {
            let config = paths.environment_config(name);
            let text = fs::read_to_string(&config).unwrap();
            fs::write(&config, format!("{text}\n[env]\n{FEX} = \"{value}\"\n")).unwrap();
        }
        let seen = root.join(format!("{name}.seen"));
        let setup = root.join(format!("{name}-setup.exe"));
        test_script::write_script(
            &setup,
            format!(
                "#!/bin/sh\nprintf '%s' \"${{{FEX}-unset}}\" >'{}'\n",
                seen.display()
            ),
        );
        let outcome = Installer::prepare(
            &paths,
            &GlobalConfig::default(),
            name,
            setup.to_str().unwrap(),
        )
        .unwrap()
        .run(
            &Token::new(),
            Duration::from_secs(5),
            Output::Inherit,
            |_| {},
        )
        .unwrap();
        assert!(
            matches!(outcome, Outcome::Finished { exit_code: Some(0) }),
            "{name}: {outcome:?}"
        );
        assert_eq!(fs::read_to_string(&seen).unwrap(), expected, "{name}");
    }
    println!("{INSTALLER_DONE}");
}

/// Cancelling `launch::exec` on CrossOver, asked or forced, ends what it
/// started in the bottle through its wineserver, and with a run of the
/// environment going or lost there, leaves the bottle alone and says so.
#[test]
fn cancelling_an_exec_on_crossover_sees_to_the_bottle() {
    run_child("crossover_exec_subprocess", EXEC_DONE);
}

/// Cancelling a CrossOver exec from a GOG game folder once its wrapper has
/// exited, from the `Exited` event itself, still ends what the program left
/// in the bottle, and the folder stays in use until then.
#[test]
fn cancelling_a_folder_exec_on_crossover_after_its_wrapper_sees_to_the_bottle() {
    run_child("crossover_folder_exec_subprocess", FOLDER_DONE);
}

const FOLDER_DONE: &str = "crossover folder exec cancel checked";

/// `launch::exec`, which is the app's Run program, beside another one in the
/// same bottle: cancelling one leaves the other's program running and says
/// something else is there, and cancelling the rest together ends the bottle.
#[test]
fn cancelling_an_exec_on_crossover_beside_another_leaves_the_bottle_alone() {
    // Execs canceled together wait seconds for each other instead of a tenth
    // of one, so they meet however late a loaded machine gets each of them
    // there.
    run_child_with(
        "crossover_execs_subprocess",
        EXECS_DONE,
        &[("WINEO_TEST_CLAIM_ATTEMPTS", "1000")],
    );
}

const EXECS_DONE: &str = "crossover execs cancel checked";

/// Runs the child half `test` with a fake CrossOver and checks it got as far
/// as printing `done`. The child gets two minutes, and whatever it or its
/// programs left is killed however it ends.
fn run_child(test: &str, done: &str) {
    run_child_with(test, done, &[]);
}

/// `run_child`, with `envs` set for the child.
fn run_child_with(test: &str, done: &str, envs: &[(&str, &str)]) {
    struct Cleanup<'a>(&'a Path, &'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            // A program's own children aren't on record, but the bottle's
            // `-k` ends them with its group.
            let server = self
                .1
                .join("Contents/SharedSupport/CrossOver/bin/wineserver-arm64");
            for entry in fs::read_dir(self.0).into_iter().flatten().flatten() {
                if entry.path().join("cxbottle.conf").exists() {
                    let _ = Command::new(&server)
                        .arg("-k")
                        .env("WINEPREFIX", entry.path())
                        .stdin(Stdio::null())
                        .status();
                }
            }
            test_script::kill_fake_programs(self.0);
        }
    }
    let root = test_script::tempdir();
    let app = root.path().join("CrossOver.app");
    let _cleanup = Cleanup(root.path(), &app);
    runners::write_fake_crossover(&app, "27.0.0.41303");
    // Files, not pipes: a program left in the bottle would hold a pipe open.
    let (out, err) = (root.path().join("child.out"), root.path().join("child.err"));
    let mut child = test_script::KillOnDrop::group(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(ROOT, root.path())
            .env("WINEO_TEST_CROSSOVER", &app)
            .env_remove(FEX)
            .envs(envs.iter().copied())
            .stdin(Stdio::null())
            .stdout(fs::File::create(&out).unwrap())
            .stderr(fs::File::create(&err).unwrap())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "{test} never finished:\n{}",
            fs::read_to_string(&err).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    let stdout = fs::read_to_string(&out).unwrap_or_default();
    let stderr = fs::read_to_string(&err).unwrap_or_default();
    assert!(status.success(), "{status}\n{stdout}\n{stderr}");
    // The child reached its assertions rather than returning early or being
    // filtered out.
    assert!(stdout.contains("1 passed"), "{stdout}\n{stderr}");
    assert!(stdout.contains(done), "{stdout}\n{stderr}");
}

/// Joins `worker`, failing after a minute rather than hanging the test.
fn join_within<T>(worker: std::thread::JoinHandle<T>, what: &str) -> T {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !worker.is_finished() {
        assert!(Instant::now() < deadline, "{what}: the exec never returned");
        std::thread::sleep(Duration::from_millis(10));
    }
    worker.join().unwrap()
}

const EXEC_DONE: &str = "crossover exec cancel checked";

/// The child half of the exec cancel test.
#[test]
fn crossover_exec_subprocess() {
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    let bin = Path::new(&std::env::var_os("WINEO_TEST_CROSSOVER").unwrap())
        .join("Contents/SharedSupport/CrossOver/bin");
    // The environment's name says what the case is: whether the bottle
    // should be ended, and how the exec is canceled.
    for (name, ended, forced) in [
        ("plain", true, false),
        ("forced", true, true),
        ("held", false, false),
        ("lost", false, true),
        ("broken", false, false),
    ] {
        let bottle = ready_bottle(root, &paths, name);
        let tool = root.join(format!("{name}-tool.exe"));
        test_script::write_script(
            &tool,
            "#!/bin/sh\necho $$ >\"$0.pid\"\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
        );
        let runtime = Runtime::new(&paths, name);
        let _held = (name == "held").then(|| runtime.try_lock().unwrap().unwrap());
        // A run lost while the exec runs: marked running, with its lock free.
        let lose = || {
            let run = RunState::running(
                RunMode::Detached,
                "game".to_owned(),
                1,
                None,
                &Overrides::default(),
            );
            runtime.write_state(&run).unwrap();
        };
        let token = Token::new();
        let worker = {
            let (paths, token, tool, name) =
                (paths.clone(), token.clone(), tool.clone(), name.to_owned());
            std::thread::spawn(move || {
                let mut lines = Vec::new();
                let result = launch::exec(
                    &paths,
                    &name,
                    tool.to_str().unwrap(),
                    &[],
                    &BTreeMap::new(),
                    &token,
                    |event| match event {
                        ExecEvent::OutputLine(line) => lines.push(line),
                        ExecEvent::Notice(notice) => lines.push(notice.to_string()),
                        _ => {}
                    },
                );
                (result.map_err(|err| format!("{err:#}")), lines)
            })
        };
        let pid_file = root.join(format!("{name}-tool.exe.pid"));
        let deadline = Instant::now() + Duration::from_secs(10);
        let pid = loop {
            if let Some(pid) = fs::read_to_string(&pid_file)
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                break pid;
            }
            assert!(Instant::now() < deadline, "{name}: the tool never started");
            std::thread::sleep(Duration::from_millis(10));
        };
        if name == "lost" {
            lose();
        }
        // A wineserver gone by the cancel: its `-k` can't even start.
        let server = bin.join("wineserver-arm64");
        let moved = bin.join("wineserver-arm64.away");
        if name == "broken" {
            fs::rename(&server, &moved).unwrap();
        }
        if forced {
            token.force();
        } else {
            token.cancel();
        }
        let (result, lines) = join_within(worker, name);
        if name == "broken" {
            fs::rename(&moved, &server).unwrap();
            let error = result.unwrap_err();
            assert!(
                error.contains("could not be confirmed stopped"),
                "{name}: {error}"
            );
            assert!(test_script::process_running(pid), "{name}");
            let killed = Command::new(&server)
                .arg("-k")
                .env("WINEPREFIX", &bottle)
                .status()
                .unwrap();
            assert!(killed.success());
            continue;
        }
        let kills = fs::read_to_string(bin.join("fake-wineserver-arm64.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.starts_with("-k ") && line.ends_with(bottle.to_str().unwrap()))
            .count();
        let left_open = format!(
            "{name}-tool.exe may still be open, since {name} is running in the same bottle."
        );
        assert!(result.is_ok(), "{name}: {result:?}");
        if ended {
            assert_eq!(kills, 1, "{name}");
            assert!(!lines.contains(&left_open), "{name}: {lines:?}");
            let deadline = Instant::now() + Duration::from_secs(5);
            while test_script::process_running(pid) {
                assert!(
                    Instant::now() < deadline,
                    "{name}: the tool outlived the cancel"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        } else {
            assert_eq!(kills, 0, "{name}");
            assert!(lines.contains(&left_open), "{name}: {lines:?}");
            assert!(test_script::process_running(pid), "{name}");
            let killed = Command::new(bin.join("wineserver-arm64"))
                .arg("-k")
                .env("WINEPREFIX", &bottle)
                .status()
                .unwrap();
            assert!(killed.success());
        }
    }
    println!("{EXEC_DONE}");
}

/// The child half of the test with several execs in one bottle.
#[test]
fn crossover_execs_subprocess() {
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    ready_bottle(root, &paths, "game");
    let start = |name: &'static str| {
        let tool = root.join(format!("{name}.exe"));
        test_script::write_script(
            &tool,
            "#!/bin/sh\necho $$ >\"$0.pid\"\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
        );
        let token = Token::new();
        let worker = {
            let (paths, token, tool) = (paths.clone(), token.clone(), tool.clone());
            std::thread::spawn(move || {
                let mut lines = Vec::new();
                let result = launch::exec(
                    &paths,
                    "game",
                    tool.to_str().unwrap(),
                    &[],
                    &BTreeMap::new(),
                    &token,
                    |event| match event {
                        ExecEvent::OutputLine(line) => lines.push(line),
                        ExecEvent::Notice(notice) => lines.push(notice.to_string()),
                        _ => {}
                    },
                );
                (result.map_err(|err| format!("{err:#}")), lines)
            })
        };
        let pid_file = root.join(format!("{name}.exe.pid"));
        let deadline = Instant::now() + Duration::from_secs(10);
        let pid = loop {
            if let Some(pid) = fs::read_to_string(&pid_file)
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                break pid;
            }
            assert!(Instant::now() < deadline, "{name}: the tool never started");
            std::thread::sleep(Duration::from_millis(10));
        };
        (token, worker, pid)
    };
    let (token, worker, first) = start("first");
    let others = ["second", "third"].map(start);
    token.cancel();
    let (result, lines) = join_within(worker, "first");
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        lines,
        ["first.exe may still be open, since something else is using the same bottle."]
    );
    assert!(test_script::process_running(first));
    for (_, _, pid) in &others {
        assert!(test_script::process_running(*pid));
    }

    for (token, _, _) in &others {
        token.cancel();
    }
    let mut pids = vec![first];
    for (_, worker, pid) in others {
        let (result, lines) = join_within(worker, "together");
        assert!(result.is_ok(), "{result:?}");
        assert!(lines.is_empty(), "{lines:?}");
        pids.push(pid);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while pids.iter().any(|pid| test_script::process_running(*pid)) {
        assert!(Instant::now() < deadline, "a tool outlived the cancels");
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("{EXECS_DONE}");
}

/// The child half of the folder exec cancel test.
#[test]
fn crossover_folder_exec_subprocess() {
    use wineo_core::gog::folder::{Committed, FolderLock, FolderState, Platform, Track};
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    let bin = Path::new(&std::env::var_os("WINEO_TEST_CROSSOVER").unwrap())
        .join("Contents/SharedSupport/CrossOver/bin");
    let bottle = ready_bottle(root, &paths, "game");
    let folder = fs::canonicalize(root).unwrap().join("Games/Game");
    fs::create_dir_all(&folder).unwrap();
    let state = FolderState {
        committed: Some(Committed {
            source: None,
            gog_id: 1_207_658_924,
            platform: Platform::Windows,
            language: "en-US".to_owned(),
            track: Track::Installer,
            products: Vec::new(),
            files: Vec::new(),
        }),
        ..FolderState::new(folder.clone(), Some("game".to_owned()))
    };
    FolderLock::exclusive(&paths, &folder, &|| false)
        .unwrap()
        .write(&state)
        .unwrap();
    // A launcher that hands off to a child and exits at once.
    let launcher = folder.join("launcher.exe");
    let pid_file = root.join("launcher.child");
    test_script::write_script(
        &launcher,
        format!(
            "#!/bin/sh\nsh -c 'echo $$ >\"$1\"; i=0; while [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done' child '{}' &\n",
            pid_file.display()
        ),
    );
    let read_pid = || {
        fs::read_to_string(&pid_file)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
    };
    let token = Token::new();
    let worker = {
        let (paths, token, launcher) = (paths.clone(), token.clone(), launcher.clone());
        let (pid_file, folder) = (pid_file.clone(), folder.clone());
        std::thread::spawn(move || {
            let mut in_use = None;
            let mut child = None;
            let result = launch::exec(
                &paths,
                "game",
                launcher.to_str().unwrap(),
                &[],
                &BTreeMap::new(),
                &token,
                |event| {
                    if let ExecEvent::Exited { .. } = event {
                        // Once the child it handed off to has started.
                        let deadline = Instant::now() + Duration::from_secs(10);
                        while child.is_none() && Instant::now() < deadline {
                            child = fs::read_to_string(&pid_file)
                                .ok()
                                .and_then(|text| text.trim().parse::<u32>().ok());
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        in_use = Some(
                            wineo_core::gog::folder::lock_for_update(&paths, &folder, "game")
                                .is_err(),
                        );
                        token.cancel();
                    }
                },
            );
            (result.map_err(|err| format!("{err:#}")), in_use, child)
        })
    };
    let (result, in_use, child) = join_within(worker, "folder");
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(in_use, Some(true));
    let child = child
        .or_else(read_pid)
        .expect("the launcher's child never started");
    let kills = fs::read_to_string(bin.join("fake-wineserver-arm64.log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("-k ") && line.ends_with(bottle.to_str().unwrap()))
        .count();
    assert_eq!(kills, 1);
    assert!(
        !test_script::process_running(child),
        "the child outlived the cancel"
    );
    assert!(wineo_core::gog::folder::lock_for_update(&paths, &folder, "game").is_ok());
    println!("{FOLDER_DONE}");
}

/// The child half: does nothing unless the parent started it.
#[test]
fn crossover_open_subprocess() {
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    let bottle = ready_bottle(root, &paths, "game");
    let environment = Environment::load(&paths, "game").unwrap();
    let launch = Launch::target(
        &paths,
        &GlobalConfig::default(),
        &environment,
        &Overrides::default(),
    )
    .unwrap();
    let command = launch.command();
    let wrapper = Path::new(&std::env::var_os("WINEO_TEST_CROSSOVER").unwrap())
        .canonicalize()
        .unwrap()
        .join("Contents/SharedSupport/CrossOver/bin/wine");
    assert_eq!(Path::new(command.get_program()), wrapper);
    let args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_str().unwrap().to_owned())
        .collect();
    let dash = args.iter().position(|arg| arg == "--").unwrap();
    assert_eq!(args[dash + 1..], [r"C:\game.exe"]);
    assert!(args[..dash].contains(&"--no-convert".to_owned()));

    // Opening one the app can't run is refused, whoever opens it.
    fs::write(
        bottle.join("cxbottle.conf"),
        "[Bottle]\n\"WineArch\" = \"win64\"\n",
    )
    .unwrap();
    let refused = Launch::target(
        &paths,
        &GlobalConfig::default(),
        &environment,
        &Overrides::default(),
    )
    .unwrap_err();
    assert!(refused.to_string().contains("arm64"), "{refused}");
    println!("{DONE}");
}

/// A bottle `wineo` would take as ready, at `ROOT/NAME`, and an environment
/// `name` on CrossOver with it as its prefix.
fn ready_bottle(root: &Path, paths: &Paths, name: &str) -> std::path::PathBuf {
    let bottle = root.join(name);
    fs::create_dir_all(bottle.join("drive_c")).unwrap();
    fs::write(bottle.join("drive_c/game.exe"), "").unwrap();
    fs::create_dir_all(bottle.join("dosdevices")).unwrap();
    std::os::unix::fs::symlink("../drive_c", bottle.join("dosdevices/c:")).unwrap();
    fs::write(
        bottle.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    fs::write(
        bottle.join("cxbottle.conf"),
        "[Bottle]\n\"WineArch\" = \"arm64\"\n\"Preview\" = \"1\"\n",
    )
    .unwrap();
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        format!(
            "prefix = {:?}\nrunner = \"crossover\"\narch = \"win64\"\n\n[targets.game]\nexe = 'C:\\game.exe'\ndefault = true\n",
            bottle.display().to_string()
        ),
    )
    .unwrap();
    bottle
}
