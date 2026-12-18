//! CrossOver bottles: making one with `new`, importing, cloning, and copying
//! one, the layout checks that keep bottles and other runners apart, and
//! the rule that no two environments share a bottle. The fake CrossOver
//! stands in for the real app on every OS.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::*;
use rustix::process::{Pid, Signal, kill_process};

fn wineo(f: &Fixture, app: &Path) -> Command {
    let mut command = f.wineo();
    command.env(CROSSOVER_SWITCH, app);
    command
}

fn run(f: &Fixture, app: &Path, args: &[&str]) -> Output {
    wineo(f, app).args(args).output().unwrap()
}

fn refused(output: &Output, text: &str) {
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr(output).contains(text), "{}", stderr(output));
}

/// A bottle as CrossOver's app leaves one, with `conf` as its settings.
fn bottle(dir: &Path, conf: &str) {
    fs::create_dir_all(dir.join("drive_c")).unwrap();
    fs::write(
        dir.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    fs::write(dir.join("cxbottle.conf"), conf).unwrap();
}

const ARM64: &str = "[Bottle]\n\"BottleID\" = \"source\"\n\"WineArch\" = \"arm64\"\n\"Preview\" = \"1\"\n\"MenuMode\" = \"install\"\n\"AssocMode\" = \"ignore\"\n";

fn prefixes(f: &Fixture) -> PathBuf {
    f.data_dir().join("prefixes")
}

/// Every `wineserver-arm64` call the fake app saw, as `ARGS WINEPREFIX`.
fn server_calls(app: &Path) -> String {
    fs::read_to_string(app.join("Contents/SharedSupport/CrossOver/bin/fake-wineserver-arm64.log"))
        .unwrap_or_default()
}

fn killed(app: &Path, bottle: &Path) -> bool {
    let wanted = format!("-k {}", std::path::absolute(bottle).unwrap().display());
    server_calls(app).lines().any(|line| line == wanted)
}

fn conf(dir: &Path) -> String {
    fs::read_to_string(dir.join("cxbottle.conf")).unwrap()
}

#[test]
fn a_failed_cxbottle_leaves_no_bottle_and_stops_its_server() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let output = wineo(&f, &app)
        .env("FAKE_CXBOTTLE_FAIL", "1")
        .args(["new", "-n", "game", "--runner", "crossover"])
        .output()
        .unwrap();
    refused(
        &output,
        "cxbottle failed to create the bottle: fake cxbottle: the template failed, full output in",
    );
    let bottle = prefixes(&f).join("game");
    assert!(!bottle.exists());
    assert!(killed(&app, &bottle), "{}", server_calls(&app));
    assert!(f.created_config("game").is_empty());
}

/// wineo asks for an arm64 bottle and checks it got one, and that CrossOver
/// Preview's has the `Preview` mark its wrapper needs.
#[test]
fn a_bottle_new_makes_is_checked_for_arm64_and_preview() {
    let f = Fixture::new();
    let app = f.crossover_app();
    for (var, runner, text) in [
        (
            "FAKE_CXBOTTLE_ARCH",
            "crossover",
            "is a win64 bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.",
        ),
        (
            "FAKE_CXBOTTLE_NO_PREVIEW",
            "crossover-preview",
            "isn't a CrossOver Preview bottle, so `crossover-preview` can't run it.",
        ),
    ] {
        let output = wineo(&f, &app)
            .env(var, "win64")
            .args(["new", "-n", "game", "--runner", runner])
            .output()
            .unwrap();
        refused(&output, text);
        assert!(!prefixes(&f).join("game").exists(), "{var}");
        assert!(f.created_config("game").is_empty(), "{var}");
    }
    // Stable CrossOver's wrapper isn't known to need the mark.
    let output = wineo(&f, &app)
        .env("FAKE_CXBOTTLE_NO_PREVIEW", "1")
        .args(["new", "-n", "game", "--runner", "crossover"])
        .output()
        .unwrap();
    assert_success(&output);
}

#[test]
fn ctrl_c_while_cxbottle_runs_removes_the_bottle_and_stops_its_server() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let bottle = prefixes(&f).join("game");
    let child = KillOnDrop::new(
        wineo(&f, &app)
            .env("FAKE_CXBOTTLE_SLEEP", "30")
            .args(["new", "-n", "game", "--runner", "crossover"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for("cxbottle to begin", || bottle.join("system.reg").exists());
    kill_process(Pid::from_raw(child.id() as i32).unwrap(), Signal::INT).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", stderr(&output));
    assert!(
        stderr(&output).ends_with("Canceled. Nothing was created.\n"),
        "{}",
        stderr(&output)
    );
    assert!(!bottle.exists());
    assert!(killed(&app, &bottle), "{}", server_calls(&app));
    assert!(f.created_config("game").is_empty());
}

/// cxbottle makes the folder itself, so an existing one, even empty (it
/// could be a mount point), is refused before cxbottle runs and left as is.
#[test]
fn new_on_crossover_refuses_a_folder_that_exists() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let dir = prefixes(&f).join("game");
    fs::create_dir_all(&dir).unwrap();
    let output = run(&f, &app, &["new", "-n", "game", "--runner", "crossover"]);
    refused(
        &output,
        "already exists, and CrossOver makes each bottle in a new folder. Pick one that isn't there yet.",
    );
    assert!(dir.is_dir());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    assert!(f.created_config("game").is_empty());
}

/// `new` never adopts a bottle: CrossOver is pointed at `import`, and Wine
/// is told it's the wrong layout, without either touching it.
#[test]
fn new_dir_naming_a_bottle_is_refused() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let dir = f.root.path().join("made in crossover");
    bottle(&dir, ARM64);
    let path = dir.to_str().unwrap();
    let output = run(
        &f,
        &app,
        &["new", "-n", "game", "--runner", "crossover", "--dir", path],
    );
    refused(
        &output,
        "is already a CrossOver bottle. Bring it in with `wineo import` instead.",
    );
    let output = run(&f, &app, &["new", "-n", "game", "--dir", path]);
    refused(
        &output,
        "holds a CrossOver bottle, but runner wine needs a Wine prefix",
    );
    assert_eq!(conf(&dir), ARM64);
    assert!(!dir.join("reg.log").exists());
    assert!(f.created_config("game").is_empty());
}

/// The Linux side of the layout check: a Wine environment whose prefix is a
/// bottle is refused at start, read from the folder.
#[test]
fn a_wine_runner_on_a_bottle_is_refused_at_start() {
    let f = Fixture::new();
    f.environment("game", "[targets.game]\nexe = \"app\"\ndefault = true\n");
    let prefix = f.root.path().join("prefixes/game");
    write_bottle_conf(&prefix, "game");
    let output = f.run(&["start", "game"]);
    refused(
        &output,
        "holds a CrossOver bottle, but runner wine needs a Wine prefix",
    );
    assert!(!prefix.join("reg.log").exists());
    assert!(!prefix.join("fake-pids").exists());
}

/// With the bottle check passed for a ready bottle, a start reaches
/// `launch::open`, which waits for runs on CrossOver.
#[test]
fn a_ready_bottle_reaches_the_launch_guard() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner(
        "game",
        "crossover",
        "[targets.game]\nexe = \"C:\\\\game.exe\"\ndefault = true\n",
    );
    let output = run(&f, &app, &["start", "game"]);
    refused(
        &output,
        "Starting a program isn't supported with CrossOver yet.",
    );
}

#[test]
fn importing_a_bottle_copies_it_and_gives_the_copy_a_new_id() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("elsewhere/source");
    bottle(&source, ARM64);
    fs::write(source.join("drive_c/save.dat"), "saved").unwrap();
    let output = run(
        &f,
        &app,
        &[
            "import",
            "prefix",
            source.to_str().unwrap(),
            "-n",
            "copy",
            "--runner",
            "crossover",
        ],
    );
    assert_success(&output);
    let copy = prefixes(&f).join("copy");
    assert_eq!(
        fs::read_to_string(copy.join("drive_c/save.dat")).unwrap(),
        "saved"
    );
    let copied = conf(&copy);
    assert!(!copied.contains("\"BottleID\" = \"source\""), "{copied}");
    assert!(copied.contains("\"MenuMode\" = \"ignore\""), "{copied}");
    assert_eq!(
        fs::read_to_string(copy.join("fake-cxbottle.log")).unwrap(),
        "restored \n"
    );
    // The source is CrossOver's, so it's left as it was.
    assert_eq!(conf(&source), ARM64);
    let config = f.created_config("copy");
    assert!(config.contains("runner = \"crossover\""), "{config}");
    assert!(config.contains("arch = \"win64\""), "{config}");
}

fn import(f: &Fixture, app: &Path, source: &Path, runner: &str) -> Output {
    run(
        f,
        app,
        &[
            "import",
            "prefix",
            source.to_str().unwrap(),
            "-n",
            "copy",
            "--runner",
            runner,
        ],
    )
}

#[test]
fn importing_refuses_bottles_wineo_cant_run() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let rosetta = f.root.path().join("rosetta");
    bottle(
        &rosetta,
        "[Bottle]\n\"WineArch\" = \"win64\"\n\"Preview\" = \"1\"\n",
    );
    refused(
        &import(&f, &app, &rosetta, "crossover"),
        "is a win64 bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.",
    );
    let stable = f.root.path().join("stable");
    bottle(&stable, "[Bottle]\n\"WineArch\" = \"arm64\"\n");
    refused(
        &import(&f, &app, &stable, "crossover-preview"),
        "isn't a CrossOver Preview bottle, so `crossover-preview` can't run it.",
    );
    // A bottle with Wine, and a Wine prefix with CrossOver.
    refused(
        &import(&f, &app, &stable, "wine"),
        "holds a CrossOver bottle, but runner wine needs a Wine prefix",
    );
    let wine = f.root.path().join("wine");
    fs::create_dir_all(wine.join("drive_c")).unwrap();
    fs::write(
        wine.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    refused(
        &import(&f, &app, &wine, "crossover"),
        "holds a Wine prefix, but runner crossover needs a CrossOver bottle",
    );
    assert!(!prefixes(&f).join("copy").exists());
    assert!(f.created_config("copy").is_empty());
}

/// CrossOver's own copy shuts a bottle down first; wineo refuses one with a
/// program running instead.
#[test]
fn importing_refuses_a_bottle_in_use() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("source");
    bottle(&source, ARM64);
    let program = KillOnDrop::new(
        Command::new("sleep")
            .arg("30")
            .current_dir(&source)
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let pid = program.id();
    fs::write(source.join("fake-pids"), format!("{pid} {pid}\n")).unwrap();
    refused(
        &import(&f, &app, &source, "crossover"),
        "is in use. Quit its programs and try again.",
    );
    assert!(!prefixes(&f).join("copy").exists());
    drop(program);
    // Idle again, it imports.
    fs::remove_file(source.join("fake-pids")).unwrap();
    assert_success(&import(&f, &app, &source, "crossover"));
}

/// A copy the restore step fails on is wineo's and unregistered, so it goes.
#[test]
fn a_copy_cxbottle_cant_restore_is_removed() {
    for (var, value, text) in [
        (
            "FAKE_CXBOTTLE_RESTORE_FAIL",
            "1",
            "cxbottle failed to prepare the copied bottle",
        ),
        (
            "FAKE_CXBOTTLE_MENUS",
            "install",
            "lets CrossOver add menus or file associations: MenuMode and AssocMode aren't `ignore`.",
        ),
    ] {
        let f = Fixture::new();
        let app = f.crossover_app();
        let source = f.root.path().join("source");
        bottle(&source, ARM64);
        let output = wineo(&f, &app)
            .env(var, value)
            .args([
                "import",
                "prefix",
                source.to_str().unwrap(),
                "-n",
                "copy",
                "--runner",
                "crossover",
            ])
            .output()
            .unwrap();
        refused(&output, text);
        assert!(!prefixes(&f).join("copy").exists(), "{var}");
        assert!(f.created_config("copy").is_empty(), "{var}");
        assert_eq!(conf(&source), ARM64, "{var}");
    }
}

/// Adopting registers a bottle in place only inside wineo's prefix root,
/// where a copy left by a failed registration sits, with no restore step.
#[test]
fn adopting_a_bottle_works_only_inside_the_prefix_root() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let outside = f.root.path().join("Bottles/game");
    bottle(&outside, ARM64);
    let adopt = |source: &Path, name: &str| {
        run(
            &f,
            &app,
            &[
                "import",
                "prefix",
                source.to_str().unwrap(),
                "-n",
                name,
                "--runner",
                "crossover",
                "--adopt",
            ],
        )
    };
    refused(
        &adopt(&outside, "game"),
        "Bottles are imported as a copy; drop --adopt.",
    );
    assert!(f.created_config("game").is_empty());

    let inside = prefixes(&f).join("kept");
    bottle(&inside, ARM64);
    assert_success(&adopt(&inside, "game"));
    assert!(
        f.created_config("game")
            .contains(&format!("prefix = \"{}\"", inside.display())),
        "{}",
        f.created_config("game")
    );
    assert_eq!(conf(&inside), ARM64);
    assert!(!inside.join("fake-cxbottle.log").exists());

    // And not a second time: bottles aren't shared.
    refused(
        &adopt(&inside, "again"),
        "is already game's bottle, and bottles can't be shared.",
    );
    assert!(f.created_config("again").is_empty());
}

#[test]
fn cloning_a_bottle_gives_the_copy_a_new_id() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner("game", "crossover", "");
    let output = run(&f, &app, &["clone", "game", "copy"]);
    assert_success(&output);
    let copy = prefixes(&f).join("copy");
    assert!(
        !conf(&copy).contains("\"BottleID\" = \"test-game\""),
        "{}",
        conf(&copy)
    );
    assert_eq!(
        fs::read_to_string(copy.join("fake-cxbottle.log")).unwrap(),
        "restored \n"
    );

    let output = wineo(&f, &app)
        .env("FAKE_CXBOTTLE_RESTORE_FAIL", "1")
        .args(["clone", "game", "other"])
        .output()
        .unwrap();
    refused(&output, "cxbottle failed to prepare the copied bottle");
    assert!(!prefixes(&f).join("other").exists());
    assert!(f.created_config("other").is_empty());
}

#[test]
fn a_portable_copy_of_a_bottle_gets_a_new_id() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner("game", "crossover", "");
    let folder = f.root.path().join("portable");
    let output = wineo(&f, &app)
        .args(["portable", "copy", "game", "--to"])
        .arg(&folder)
        .output()
        .unwrap();
    assert_success(&output);
    let copy = folder.join("prefixes/game");
    assert!(
        !conf(&copy).contains("\"BottleID\" = \"test-game\""),
        "{}",
        conf(&copy)
    );
    assert_eq!(
        fs::read_to_string(copy.join("fake-cxbottle.log")).unwrap(),
        "restored \n"
    );
}

fn hand_written(f: &Fixture, name: &str, runner: &str, prefix: &Path) {
    let path = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        format!(
            "prefix = \"{}\"\nrunner = \"{runner}\"\narch = \"win64\"\n",
            prefix.display()
        ),
    )
    .unwrap();
}

/// Q15: a bottle belongs to one environment, even before it's made.
#[test]
fn new_and_set_prefix_refuse_another_environments_bottle() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let planned = f.root.path().join("planned");
    hand_written(&f, "first", "crossover", &planned);
    let output = run(
        &f,
        &app,
        &[
            "new",
            "-n",
            "second",
            "--runner",
            "crossover",
            "--dir",
            planned.to_str().unwrap(),
        ],
    );
    refused(
        &output,
        "is already first's bottle, and bottles can't be shared.",
    );
    assert!(!planned.exists());

    f.environment_with_runner("game", "crossover", "");
    f.environment_with_runner("other", "crossover", "");
    let game = f.root.path().join("prefixes/game");
    let output = run(
        &f,
        &app,
        &["set", "other", &format!("prefix={}", game.display())],
    );
    refused(
        &output,
        "is already game's bottle, and bottles can't be shared.",
    );
    // Wine prefixes may still be shared.
    f.environment("wine_one", "");
    f.environment("wine_two", "");
    let shared = f.root.path().join("prefixes/wine_one");
    assert_success(&run(
        &f,
        &app,
        &["set", "wine_two", &format!("prefix={}", shared.display())],
    ));
}

#[test]
fn restore_refuses_a_bottle_another_environment_took() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner("game", "crossover", "");
    let removed = run(&f, &app, &["rm", "game"]);
    assert_success(&removed);
    let id = stdout(&removed)
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap()
        .to_owned();
    hand_written(
        &f,
        "taker",
        "crossover",
        &f.root.path().join("prefixes/game"),
    );
    let output = run(&f, &app, &["restore", &id]);
    refused(
        &output,
        "is already taker's bottle, and bottles can't be shared.",
    );
    assert!(f.created_config("game").is_empty());
}

#[test]
fn validate_reports_a_shared_bottle_with_a_stable_code() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner("first", "crossover", "");
    let bottle = f.root.path().join("prefixes/first");
    hand_written(&f, "second", "crossover", &bottle);
    let output = run(&f, &app, &["validate", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let found: Vec<&serde_json::Value> = json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["code"] == "bottle_shared")
        .collect();
    assert_eq!(found.len(), 1, "{json}");
    assert_eq!(found[0]["level"], "error");
    assert_eq!(found[0]["area"], "wine");
    assert_eq!(found[0]["environment"], "second");
    let message = found[0]["message"].as_str().unwrap();
    assert!(
        message.ends_with("prefixes/first is also first's bottle, and bottles can't be shared."),
        "{message}"
    );
}

/// The layout is read from the folder, so a bottle keeps a non-CrossOver
/// runner out even when its own runner doesn't resolve, and an
/// environment with no folder yet may switch either way.
#[test]
fn set_runner_reads_the_folder() {
    let f = Fixture::new();
    f.environment_with_runner("bottled", "crossover", "");
    // The fixture's switch names no app, so `crossover` doesn't resolve.
    let output = f.run(&["set", "bottled", "runner=wine"]);
    refused(
        &output,
        "`bottled` runs on crossover and `wine` is a wine runner.",
    );
    assert!(
        f.created_config("bottled")
            .contains("runner = \"crossover\"")
    );

    let app = f.crossover_app();
    hand_written(&f, "unbuilt", "wine", &f.root.path().join("not yet"));
    assert_success(&run(&f, &app, &["set", "unbuilt", "runner=crossover"]));
    assert!(
        f.created_config("unbuilt")
            .contains("runner = \"crossover\"")
    );
}

/// A start whose bottle isn't there yet has cxbottle make it first, as a
/// Wine start makes its prefix.
#[test]
fn a_start_makes_a_missing_bottle() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let bottle = prefixes(&f).join("game");
    let path = f.config_dir().join("environments/game.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        format!(
            "prefix = \"{}\"\nrunner = \"crossover\"\narch = \"win64\"\n\n[targets.game]\nexe = \"C:\\\\game.exe\"\ndefault = true\n",
            bottle.display()
        ),
    )
    .unwrap();
    let output = run(&f, &app, &["start", "game"]);
    assert!(
        stderr(&output).contains(&format!(
            "Creating a CrossOver bottle for game in {}, this takes about ten seconds",
            f.shown(&bottle)
        )),
        "{}",
        stderr(&output)
    );
    refused(
        &output,
        "Starting a program isn't supported with CrossOver yet.",
    );
    assert_eq!(
        fs::read_to_string(bottle.join("fake-cxbottle.log")).unwrap(),
        "create wineo: game\n"
    );
}

/// An arm64 bottle runs 32-bit programs too, so a win32 default arch
/// doesn't reach a CrossOver environment's config.
#[test]
fn a_bottle_is_win64_whatever_the_default_arch() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.global_config("[defaults]\narch = \"win32\"\n");
    assert_success(&run(
        &f,
        &app,
        &["new", "-n", "game", "--runner", "crossover"],
    ));
    let config = f.created_config("game");
    assert!(config.contains("arch = \"win64\""), "{config}");
}
