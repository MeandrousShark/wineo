//! Opening a launch on CrossOver, from a child test process that has the
//! test switch set, since a test can't set it on itself.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use wineo_core::config::GlobalConfig;
use wineo_core::environment::Environment;
use wineo_core::launch::{Launch, Overrides};
use wineo_core::paths::Paths;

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

/// The child half: does nothing unless the parent started it.
#[test]
fn crossover_open_subprocess() {
    let Some(root) = std::env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&root);
    let paths = paths(root);
    // A bottle `wineo` would take as ready.
    let bottle = root.join("bottle");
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
    let config = paths.environment_config("game");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        format!(
            "prefix = {:?}\nrunner = \"crossover\"\narch = \"win64\"\n\n[targets.game]\nexe = 'C:\\game.exe'\ndefault = true\n",
            bottle.display().to_string()
        ),
    )
    .unwrap();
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
