//! Opening a launch on CrossOver, from a child test process that has the
//! test switch set, since a test can't set it on itself.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::environment::Environment;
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
    let root = test_script::tempdir();
    let app = root.path().join("CrossOver.app");
    runners::write_fake_crossover(&app, "27.0.0.41303");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crossover_open_subprocess", "--nocapture"])
        .env(ROOT, root.path())
        .env("WINEO_TEST_CROSSOVER", &app)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    // The child reached its assertion rather than returning early or being
    // filtered out.
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 passed"), "{output:?}");
    assert!(stdout.contains(DONE), "{output:?}");
}

/// Cancelling `launch::exec` on CrossOver, asked or forced, ends what it
/// started in the bottle through its wineserver, and with a run of the
/// environment going or lost there, leaves the bottle alone and says so.
#[test]
fn cancelling_an_exec_on_crossover_sees_to_the_bottle() {
    let root = test_script::tempdir();
    let app = root.path().join("CrossOver.app");
    runners::write_fake_crossover(&app, "27.0.0.41303");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crossover_exec_subprocess", "--nocapture"])
        .env(ROOT, root.path())
        .env("WINEO_TEST_CROSSOVER", &app)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    test_script::kill_fake_programs(root.path());
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 passed"), "{output:?}");
    assert!(stdout.contains(EXEC_DONE), "{output:?}");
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
                    |event| {
                        if let ExecEvent::OutputLine(line) = event {
                            lines.push(line);
                        }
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
        if forced {
            token.force();
        } else {
            token.cancel();
        }
        let (result, lines) = worker.join().unwrap();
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

/// The child half: does nothing unless the parent started it.
#[test]
fn crossover_open_subprocess() {
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    ready_bottle(root, &paths, "game");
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
