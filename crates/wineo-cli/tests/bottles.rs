//! CrossOver bottles: making one with `new`, importing, cloning, and copying
//! one, the layout checks that keep bottles and other runners apart, and
//! the rule that no two environments share a bottle. The fake CrossOver
//! stands in for the real app on every OS.

use crate::common;

use std::fs;
use std::os::unix::process::{CommandExt, ExitStatusExt};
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

/// Kills the fake cxbottle's process group if a test ends while it still
/// runs. wineo starts it in a group of its own, out of reach of the guard
/// on wineo, so the fake's pid file is all there is to go on.
struct CxbottleGroup(Option<Pid>);

impl Drop for CxbottleGroup {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _ = rustix::process::kill_process_group(pid, Signal::KILL);
        }
    }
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
    let pid_file = app.join("Contents/SharedSupport/CrossOver/bin/fake-cxbottle.pid");
    wait_for("cxbottle to begin", || {
        bottle.join("system.reg").exists()
            && fs::read_to_string(&pid_file).is_ok_and(|pid| pid.ends_with('\n'))
    });
    let cxbottle: i32 = fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let mut guard = CxbottleGroup(Pid::from_raw(cxbottle));
    // A program in the bottle, recorded the way the fake wineserver finds it.
    let mut server = KillOnDrop::group(
        Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let program = server.id();
    fs::write(bottle.join("fake-pids"), format!("{program} {program}\n")).unwrap();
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
    let mut ended = None;
    wait_for("the bottle's program to end", || {
        ended = server.try_wait().unwrap();
        ended.is_some()
    });
    assert_eq!(ended.unwrap().signal(), Some(9));
    // wineo waited for cxbottle, so its group is gone.
    assert_eq!(
        rustix::process::test_kill_process_group(guard.0.take().unwrap()),
        Err(rustix::io::Errno::SRCH)
    );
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
    // Named, since CrossOver is the default runner on macOS.
    let output = run(
        &f,
        &app,
        &["new", "-n", "game", "--runner", "wine", "--dir", path],
    );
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

/// With the bottle check passed for a ready bottle, a start runs its
/// target through CrossOver's wrapper.
#[test]
fn a_ready_bottle_starts_through_the_wrapper() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let exe = f.root.path().join("bin/game.exe");
    write_script(&exe, "#!/bin/sh\n");
    f.environment_with_runner(
        "game",
        "crossover",
        &format!(
            "[targets.game]\nexe = \"{}\"\ndefault = true\n",
            exe.display()
        ),
    );
    assert_success(&run(&f, &app, &["start", "game"]));
    f.wait_for_run_end("game", "exited");
    let log = fs::read_to_string(f.root.path().join("prefixes/game/fake-crossover.log")).unwrap();
    assert!(log.contains("arg=Z:"), "{log}");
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
            .contains(&format!("prefix = \"{}\"", f.shown(&inside))),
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

/// `set prefix=` follows `import --adopt`: on CrossOver, a bottle outside
/// the prefix root is refused, whether the environment is on CrossOver
/// already or switches in the same command. A folder not made yet, a bottle
/// inside the root, and a Wine environment's prefix anywhere are fine.
#[test]
fn set_prefix_to_a_bottle_outside_the_prefix_root_is_refused() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let use_import = "is already a CrossOver bottle. Bring it in with `wineo import` instead.";
    // Stand-ins for a portable folder's bottle and the CrossOver app's own.
    let portable = f.root.path().join("Portable/prefixes/game");
    let app_bottle = f
        .root
        .path()
        .join("Library/Application Support/CrossOver/Bottles/game");
    hand_written(&f, "game", "crossover", &prefixes(&f).join("game"));
    f.environment("wined", "");
    for outside in [&portable, &app_bottle] {
        bottle(outside, ARM64);
        let prefix = format!("prefix={}", outside.display());
        refused(&run(&f, &app, &["set", "game", &prefix]), use_import);
        refused(
            &run(&f, &app, &["set", "wined", "runner=crossover", &prefix]),
            use_import,
        );
        assert!(
            !f.created_config("game")
                .contains(&outside.display().to_string())
        );
        let wined = f.created_config("wined");
        assert!(!wined.contains(&outside.display().to_string()), "{wined}");
        assert!(!wined.contains("crossover"), "{wined}");
        assert_eq!(conf(outside), ARM64);
    }

    let missing = f.root.path().join("Elsewhere/game");
    assert_success(&run(
        &f,
        &app,
        &["set", "game", &format!("prefix={}", missing.display())],
    ));
    assert!(!missing.exists());

    let inside = prefixes(&f).join("kept");
    bottle(&inside, ARM64);
    assert_success(&run(
        &f,
        &app,
        &["set", "game", &format!("prefix={}", inside.display())],
    ));
    assert!(
        f.created_config("game")
            .contains(&format!("prefix = \"{}\"", f.shown(&inside))),
        "{}",
        f.created_config("game")
    );

    let wine = f.root.path().join("Portable/prefixes/wine");
    fs::create_dir_all(wine.join("drive_c")).unwrap();
    fs::write(wine.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    assert_success(&run(
        &f,
        &app,
        &["set", "wined", &format!("prefix={}", wine.display())],
    ));
}

/// Switching to CrossOver follows the same rule for the folder the
/// environment already names, which only a hand-edited config can point at
/// a bottle while on Wine.
#[test]
fn set_runner_to_crossover_on_a_bottle_outside_the_prefix_root_is_refused() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let outside = f.root.path().join("Portable/prefixes/game");
    bottle(&outside, ARM64);
    hand_written(&f, "outside", "wine", &outside);
    refused(
        &run(&f, &app, &["set", "outside", "runner=crossover"]),
        "is already a CrossOver bottle. Bring it in with `wineo import` instead.",
    );
    assert!(f.created_config("outside").contains("runner = \"wine\""));
    assert_eq!(conf(&outside), ARM64);

    let inside = prefixes(&f).join("kept");
    bottle(&inside, ARM64);
    hand_written(&f, "inside", "wine", &inside);
    assert_success(&run(&f, &app, &["set", "inside", "runner=crossover"]));
    assert!(f.created_config("inside").contains("crossover"));
}

/// Preview's wrapper exits without a word on a bottle that isn't its own, so
/// neither `set` nor the bulk switch may leave an environment on one.
#[test]
fn a_runner_change_refuses_a_bottle_the_new_app_cant_run() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let ordinary = ARM64.replace("\"Preview\" = \"1\"\n", "");
    let intel = ARM64.replace("\"arm64\"", "\"win64\"");
    let not_preview = "isn't a CrossOver Preview bottle, so `crossover-preview` can't run it.";
    let make = |name: &str, conf: &str| {
        let dir = prefixes(&f).join(name);
        bottle(&dir, conf);
        hand_written(&f, name, "crossover", &dir);
    };
    make("ordinary", &ordinary);
    make("preview", ARM64);
    // Not built yet, so the next start makes the right kind.
    hand_written(&f, "unbuilt", "crossover", &prefixes(&f).join("unbuilt"));

    let before = f.created_config("ordinary");
    let set = |name: &str, runner: &str| {
        let runner = format!("runner={runner}");
        run(&f, &app, &["set", name, &runner])
    };
    refused(&set("ordinary", "crossover-preview"), not_preview);
    assert_eq!(f.created_config("ordinary"), before);
    for name in ["preview", "unbuilt"] {
        assert_success(&set(name, "crossover-preview"));
        assert!(f.created_config(name).contains("\"crossover-preview\""));
        assert_success(&set(name, "crossover"));
    }

    let switch = |from: &str, to: &str| run(&f, &app, &["runners", "switch", from, to]);
    let output = switch("crossover", "crossover-preview");
    let said = format!("{}{}", stdout(&output), stderr(&output));
    assert!(said.contains(not_preview), "{said}");
    assert_eq!(f.created_config("ordinary"), before);
    for name in ["preview", "unbuilt"] {
        assert!(f.created_config(name).contains("\"crossover-preview\""));
    }

    // Stable runs either kind.
    hand_written(
        &f,
        "ordinary",
        "crossover-preview",
        &prefixes(&f).join("ordinary"),
    );
    assert_success(&switch("crossover-preview", "crossover"));
    for name in ["ordinary", "preview", "unbuilt"] {
        assert!(f.created_config(name).contains("\"crossover\""), "{name}");
    }

    // Neither runs one that isn't arm64.
    make("intel", &intel);
    let before = f.created_config("intel");
    refused(&set("intel", "crossover-preview"), "arm64");
    assert_eq!(f.created_config("intel"), before);
}

/// A CrossOver environment on a bottle outside the prefix root may name its
/// own folder again, in any spelling and with the other CrossOver name, but
/// not another bottle there.
#[test]
fn set_prefix_keeps_a_crossover_environments_own_outside_bottle() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let own = f.root.path().join("Bottles/game");
    bottle(&own, ARM64);
    hand_written(&f, "game", "crossover", &own);
    // HOME in the fixture, so `~` is its root.
    let run = |f: &Fixture, app: &Path, args: &[&str]| {
        wineo(f, app)
            .env("HOME", f.root.path())
            .args(args)
            .output()
            .unwrap()
    };
    for args in [
        vec!["set", "game", "prefix=~/Bottles/game"],
        vec!["set", "game", &format!("prefix={}", own.display())],
        vec![
            "set",
            "game",
            "runner=crossover-preview",
            "prefix=~/Bottles/game",
        ],
    ] {
        assert_success(&run(&f, &app, &args));
    }
    let config = f.created_config("game");
    assert!(config.contains("crossover-preview"), "{config}");
    assert!(config.contains("\"~/Bottles/game\""), "{config}");

    let other = f.root.path().join("Bottles/other");
    bottle(&other, ARM64);
    refused(
        &run(&f, &app, &["set", "game", "prefix=~/Bottles/other"]),
        USE_IMPORT,
    );
    assert!(!f.created_config("game").contains("other"));
}

const USE_IMPORT: &str = "is already a CrossOver bottle. Bring it in with `wineo import` instead.";

/// The outside-bottle rule judges where a path lands, and every `prefix=`
/// in a command; a Wine environment still gets the layout refusal, and the
/// runner switch names another environment's bottle first.
#[test]
fn set_judges_an_outside_bottle_where_it_lands() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let outside = f.root.path().join("Portable/prefixes/game");
    bottle(&outside, ARM64);
    let root = prefixes(&f);
    fs::create_dir_all(&root).unwrap();
    hand_written(&f, "game", "crossover", &root.join("game"));
    let refused_for = |prefixes: &[String]| {
        let mut args = vec!["set".to_owned(), "game".to_owned()];
        args.extend(prefixes.iter().map(|path| format!("prefix={path}")));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        refused(&run(&f, &app, &args), USE_IMPORT);
        assert!(
            f.created_config("game")
                .contains(&root.join("game").display().to_string())
        );
    };

    // Through a folder not made yet, out of the root.
    let ups = "../".repeat(
        root.strip_prefix(f.root.path())
            .unwrap()
            .components()
            .count()
            + 1,
    );
    refused_for(&[format!(
        "{}/later/{ups}Portable/prefixes/game",
        root.display()
    )]);
    // Through a symlink in the root.
    let link = root.join("link");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    refused_for(&[link.display().to_string()]);
    // The second of two.
    refused_for(&[
        root.join("fresh").display().to_string(),
        outside.display().to_string(),
    ]);

    f.environment("wined", "");
    let output = run(
        &f,
        &app,
        &["set", "wined", &format!("prefix={}", outside.display())],
    );
    refused(&output, "runner wine needs a Wine or Proton prefix");
    assert!(!stderr(&output).contains(USE_IMPORT), "{}", stderr(&output));

    // Only a bottle already on CrossOver keeps its own folder.
    let unowned = f.root.path().join("Portable/prefixes/unowned");
    bottle(&unowned, ARM64);
    hand_written(&f, "unowned", "wine", &unowned);
    refused(
        &run(
            &f,
            &app,
            &[
                "set",
                "unowned",
                "runner=crossover",
                &format!("prefix={}", unowned.display()),
            ],
        ),
        USE_IMPORT,
    );

    hand_written(&f, "owner", "crossover", &outside);
    hand_written(&f, "switching", "wine", &outside);
    refused(
        &run(&f, &app, &["set", "switching", "runner=crossover"]),
        "is already owner's bottle, and bottles can't be shared.",
    );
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
/// Wine start makes its prefix, then runs its target there.
#[test]
fn a_start_makes_a_missing_bottle() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let bottle = prefixes(&f).join("game");
    let exe = f.root.path().join("bin/game.exe");
    write_script(&exe, "#!/bin/sh\n");
    let path = f.config_dir().join("environments/game.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        format!(
            "prefix = \"{}\"\nrunner = \"crossover\"\narch = \"win64\"\n\n[targets.game]\nexe = \"{}\"\ndefault = true\n",
            bottle.display(),
            exe.display()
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
    assert_success(&output);
    f.wait_for_run_end("game", "exited");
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

/// A failed `new` removes only the folder cxbottle made. `missing/../keep`
/// reaches a folder that was already there once `missing` is made, through
/// a symlinked parent too, and that folder is left alone.
#[test]
fn a_failed_new_never_removes_a_folder_that_was_there() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let real = f.root.path().join("real");
    let keep = real.join("keep");
    fs::create_dir_all(&keep).unwrap();
    fs::write(keep.join("mine"), "mine").unwrap();
    std::os::unix::fs::symlink(&real, f.root.path().join("link")).unwrap();
    for dir in [
        real.join("missing/../keep"),
        f.root.path().join("link/gone/../keep"),
    ] {
        let output = wineo(&f, &app)
            .env("FAKE_CXBOTTLE_FAIL", "1")
            .args(["new", "-n", "game", "--runner", "crossover", "--dir"])
            .arg(&dir)
            .output()
            .unwrap();
        refused(
            &output,
            &format!(
                "{} already exists, and CrossOver makes each bottle in a new folder.",
                keep.display()
            ),
        );
        assert_eq!(fs::read_to_string(keep.join("mine")).unwrap(), "mine");
        assert!(!killed(&app, &keep), "{}", server_calls(&app));
        assert!(f.created_config("game").is_empty());
    }
}

/// A bottle in `pfx/`, or reached through a `pfx` symlink, is still a
/// bottle: Proton can't import, clone, copy, or start it.
#[test]
fn a_bottle_in_pfx_never_passes_as_proton() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.install_proton("GE-Proton9-1");
    let proton = "GE-Proton9-1";
    let wrong = "holds a CrossOver bottle, but runner GE-Proton9-1 needs a Proton prefix";

    let compat = f.root.path().join("compat");
    bottle(&compat.join("pfx"), ARM64);
    let linked = f.root.path().join("linked");
    bottle(&f.root.path().join("elsewhere"), ARM64);
    fs::create_dir_all(&linked).unwrap();
    std::os::unix::fs::symlink(f.root.path().join("elsewhere"), linked.join("pfx")).unwrap();
    for source in [compat.clone(), compat.join("pfx"), linked.clone()] {
        refused(&import(&f, &app, &source, proton), "CrossOver bottle");
        assert!(!prefixes(&f).join("copy").exists(), "{}", source.display());
        assert!(f.created_config("copy").is_empty());
    }

    f.proton_environment(
        "game",
        proton,
        "[targets.game]\nexe = \"C:\\\\game.exe\"\ndefault = true\n",
    );
    let pfx = f.root.path().join("prefixes/game/pfx");
    write_bottle_conf(&pfx, "game");
    refused(&run(&f, &app, &["clone", "game", "copy"]), wrong);
    assert!(!prefixes(&f).join("copy").exists());
    let folder = f.root.path().join("portable");
    let output = wineo(&f, &app)
        .args(["portable", "copy", "game", "--to"])
        .arg(&folder)
        .output()
        .unwrap();
    refused(&output, wrong);
    assert!(!folder.join("prefixes/game").exists());
    refused(&run(&f, &app, &["start", "game"]), wrong);
    assert!(!pfx.join("fake-pids").exists());
}

/// The copier keeps modes, so a failed restore has to open up a read-only
/// folder before the copy can go.
#[test]
fn a_copy_with_a_read_only_folder_is_still_removed() {
    use std::os::unix::fs::PermissionsExt;

    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("source");
    bottle(&source, ARM64);
    let locked = source.join("drive_c/locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("file"), "kept").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let output = wineo(&f, &app)
        .env("FAKE_CXBOTTLE_RESTORE_FAIL", "1")
        .args(["import", "prefix"])
        .arg(&source)
        .args(["-n", "copy", "--runner", "crossover"])
        .output()
        .unwrap();
    refused(&output, "cxbottle failed to prepare the copied bottle");
    assert!(
        !stderr(&output).contains("couldn't be removed"),
        "{}",
        stderr(&output)
    );
    let copy = prefixes(&f).join("copy");
    let left = copy.exists();
    if left {
        fs::set_permissions(
            copy.join("drive_c/locked"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!left);
    assert!(f.created_config("copy").is_empty());
}

/// Switching a Wine environment to CrossOver makes its folder a bottle, so
/// one another environment names is refused, built or not.
#[test]
fn set_runner_to_crossover_refuses_a_shared_folder() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let shared = f.root.path().join("not yet");
    hand_written(&f, "one", "wine", &shared);
    hand_written(&f, "two", "wine", &shared);
    refused(
        &run(&f, &app, &["set", "one", "runner=crossover"]),
        "is already two's bottle, and bottles can't be shared.",
    );
    assert!(f.created_config("one").contains("runner = \"wine\""));
}

/// An environment that names CrossOver owns its folder before the bottle is
/// made: Wine can't claim it through `new`, `set prefix=`, or a restore.
#[test]
fn a_planned_bottle_is_not_free_for_wine() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let planned = f.root.path().join("planned");
    let taken = "is already first's bottle, and bottles can't be shared.";
    hand_written(&f, "first", "crossover", &planned);
    let output = wineo(&f, &app)
        .args(["new", "-n", "second", "--dir"])
        .arg(&planned)
        .output()
        .unwrap();
    refused(&output, taken);
    assert!(!planned.exists());

    f.environment("wine_one", "");
    let path = format!("prefix={}", planned.display());
    refused(&run(&f, &app, &["set", "wine_one", &path]), taken);

    // A config-only Wine environment comes back from the trash to find the
    // folder planned as a bottle.
    let elsewhere = f.root.path().join("later");
    hand_written(&f, "returning", "wine", &elsewhere);
    let removed = run(&f, &app, &["rm", "returning"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    hand_written(&f, "third", "crossover", &elsewhere);
    refused(
        &run(&f, &app, &["restore", &id]),
        "is already third's bottle, and bottles can't be shared.",
    );
    assert!(f.created_config("returning").is_empty());
}

fn trash_id(removed: &Output) -> String {
    stdout(removed)
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap()
        .to_owned()
}

/// A restore and a `prefix=` edit read the folder too, so neither puts a
/// runner on another kind of runner's layout.
#[test]
fn restore_and_set_prefix_check_the_folder() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment("game", "");
    let prefix = f.root.path().join("prefixes/game");
    let removed = run(&f, &app, &["rm", "game"]);
    assert_success(&removed);
    // Converted into a bottle in place while the config was in the trash.
    write_bottle_conf(&prefix, "game");
    refused(
        &run(&f, &app, &["restore", &trash_id(&removed)]),
        "holds a CrossOver bottle, but runner wine needs a Wine or Proton prefix",
    );
    assert!(f.created_config("game").is_empty());

    f.environment_with_runner("bottled", "crossover", "");
    let wine = f.root.path().join("loose");
    fs::create_dir_all(wine.join("drive_c")).unwrap();
    fs::write(
        wine.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    refused(
        &run(
            &f,
            &app,
            &["set", "bottled", &format!("prefix={}", wine.display())],
        ),
        "holds a Wine prefix, but runner crossover needs a CrossOver bottle",
    );
    assert!(!f.created_config("bottled").contains("loose"));
}

/// The error `validate NAME` gives with `code`, if any.
fn validate_messages(f: &Fixture, app: &Path, name: &str, code: &str) -> Vec<String> {
    let output = run(f, app, &["validate", name, "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|problem| problem["code"] == code)
        .map(|problem| {
            assert_eq!(problem["level"], "error");
            assert_eq!(problem["area"], "wine");
            problem["message"].as_str().unwrap().to_owned()
        })
        .collect()
}

/// A bottle the app can't run is refused wherever it's named, in the same
/// words: by `set prefix=`, a launch, `validate`, and a restore that leaves
/// it where it is. One not made yet, and one the app does run, are taken.
#[test]
fn a_bottle_the_app_cant_run_is_refused_wherever_its_named() {
    let ordinary = ARM64.replace("\"Preview\" = \"1\"\n", "");
    let intel = ARM64.replace("\"arm64\"", "\"win64\"");
    for (runner, conf, why) in [
        (
            "crossover-preview",
            &ordinary,
            "isn't a CrossOver Preview bottle, so `crossover-preview` can't run it.",
        ),
        ("crossover", &intel, "arm64"),
    ] {
        let f = Fixture::new();
        let app = f.crossover_app();
        let dir = |name: &str| prefixes(&f).join(name);
        bottle(&dir("bad"), conf);
        bottle(&dir("good"), ARM64);
        hand_written(&f, "game", runner, &dir("unbuilt"));
        let before = f.created_config("game");

        let set = |name: &str| {
            let prefix = format!("prefix={}", dir(name).display());
            run(&f, &app, &["set", "game", &prefix])
        };
        let output = set("bad");
        refused(&output, why);
        let message = stderr(&output)
            .lines()
            .find(|line| line.contains(why))
            .unwrap()
            .trim_start_matches("error: ")
            .to_owned();
        assert_eq!(f.created_config("game"), before);
        for name in ["good", "unbuilt"] {
            assert_success(&set(name));
        }
        assert!(validate_messages(&f, &app, "game", "prefix_refused").is_empty());

        // Written by hand, so nothing refused it before now.
        let bad = dir("bad");
        assert!(message.contains(bad.to_str().unwrap()), "{message}");
        hand_written(&f, "game", runner, &bad);
        assert_eq!(
            validate_messages(&f, &app, "game", "prefix_refused"),
            [message.replace(bad.to_str().unwrap(), &f.shown(&bad))]
        );
        let path = f.config_dir().join("environments/game.toml");
        let target = "\n[targets.game]\nexe = 'C:\\game.exe'\ndefault = true\n";
        fs::write(&path, f.created_config("game") + target).unwrap();
        fs::write(dir("bad").join("drive_c/game.exe"), "").unwrap();
        for args in [
            &["run", "game"][..],
            &["start", "game"],
            &["exec", "game", "winecfg"],
        ] {
            refused(&run(&f, &app, args), &message);
        }
        assert!(!dir("bad").join("fake-crossover.log").exists());

        let removed = run(&f, &app, &["rm", "game"]);
        assert_success(&removed);
        refused(&run(&f, &app, &["restore", &trash_id(&removed)]), &message);
        assert!(f.created_config("game").is_empty());
        // Once the bottle is one the app runs, the same entry comes back.
        fs::write(dir("bad").join("cxbottle.conf"), ARM64).unwrap();
        assert_success(&run(&f, &app, &["restore", &trash_id(&removed)]));
    }
}

/// A bottle that went to the trash with its environment comes back with it
/// even when the app can't run it, and then a launch and `validate` name it
/// where it is.
#[test]
fn a_bottle_the_app_cant_run_still_comes_back_from_the_trash() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let dir = prefixes(&f).join("bad");
    bottle(&dir, &ARM64.replace("\"Preview\" = \"1\"\n", ""));
    hand_written(&f, "game", "crossover-preview", &dir);
    let removed = run(&f, &app, &["rm", "game", "--include-prefix"]);
    assert_success(&removed);
    assert!(!dir.exists());

    assert_success(&run(&f, &app, &["restore", &trash_id(&removed)]));
    assert!(dir.join("cxbottle.conf").exists());
    let messages = validate_messages(&f, &app, "game", "prefix_refused");
    let [message] = &messages[..] else {
        panic!("{messages:?}");
    };
    let shown = f.shown(&dir);
    assert!(message.contains(&shown), "{message}");
    refused(
        &run(&f, &app, &["exec", "game", "winecfg"]),
        &message.replace(&shown, dir.to_str().unwrap()),
    );
}

/// So does a prefix of a layout its runner can't use, either way round.
#[test]
fn a_prefix_of_the_wrong_layout_still_comes_back_from_the_trash() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let (bottled, plain) = (prefixes(&f).join("bottled"), prefixes(&f).join("plain"));
    bottle(&bottled, ARM64);
    bottle(&plain, ARM64);
    fs::remove_file(plain.join("cxbottle.conf")).unwrap();
    for (name, runner, dir, wrong) in [
        (
            "bottled",
            "wine",
            &bottled,
            "holds a CrossOver bottle, but runner wine needs a Wine prefix",
        ),
        (
            "plain",
            "crossover",
            &plain,
            "holds a Wine prefix, but runner crossover needs a CrossOver bottle",
        ),
    ] {
        hand_written(&f, name, runner, dir);
        let config = f.created_config(name);
        let removed = run(&f, &app, &["rm", name, "--include-prefix"]);
        assert_success(&removed);
        assert!(!dir.exists());

        // Another environment naming the folder meanwhile still stops it.
        hand_written(&f, "taker", runner, dir);
        let restore = || run(&f, &app, &["restore", &trash_id(&removed)]);
        refused(&restore(), "taker");
        assert!(!dir.exists());
        fs::remove_file(f.config_dir().join("environments/taker.toml")).unwrap();
        assert_success(&restore());
        assert!(dir.join("system.reg").exists());
        assert_eq!(f.created_config(name), config);
        refused(&run(&f, &app, &["exec", name, "winecfg"]), wrong);
        let output = run(&f, &app, &["validate", name]);
        assert!(!output.status.success());
        assert!(stdout(&output).contains(wrong), "{}", stdout(&output));
    }
}

/// A launch refuses a variable wineo manages on CrossOver, so `validate`
/// says so in the same words, with the file that sets it, for the
/// environment's own `[env]` and the global one. Wine takes them.
#[test]
fn validate_names_a_managed_variable_on_crossover_and_its_file() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.global_config("[env]\nCX_BOTTLE = 'other'\nFINE = '1'\n");
    f.environment_with_runner(
        "game",
        "crossover",
        "[env]\nCX_ROOT = '/tmp'\nDXVK_HUD = '1'\n",
    );
    f.environment_with_runner("plain", "wine", "[env]\nCX_ROOT = '/tmp'\n");
    let messages = validate_messages(&f, &app, "game", "env_managed");
    assert_eq!(messages.len(), 2, "{messages:?}");
    for (message, file, key) in [
        (&messages[0], "config.toml", "CX_BOTTLE"),
        (&messages[1], "environments/game.toml", "CX_ROOT"),
    ] {
        let end = format!("{file}: {key} is managed by wineo and can't be overridden");
        assert!(message.ends_with(&end), "{message}");
    }
    refused(
        &run(&f, &app, &["exec", "game", "winecfg"]),
        "is managed by wineo and can't be overridden",
    );
    assert!(validate_messages(&f, &app, "plain", "env_managed").is_empty());
}

/// A bottle is a bottle by its `cxbottle.conf` alone, so `rm` takes one
/// with nothing else in it.
#[test]
fn rm_include_prefix_takes_a_bottle_with_only_its_conf() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let dir = f.root.path().join("bare");
    fs::create_dir_all(&dir).unwrap();
    write_bottle_conf(&dir, "bare");
    hand_written(&f, "bare", "crossover", &dir);
    assert_success(&run(&f, &app, &["rm", "bare", "--include-prefix"]));
    assert!(!dir.exists());
}

/// A copy outside the prefix root can't be adopted, so the retry hint after
/// a failed registration says to remove it instead.
#[test]
fn a_failed_registration_outside_the_root_says_to_remove_the_copy() {
    use std::os::unix::fs::PermissionsExt;

    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("source");
    bottle(&source, ARM64);
    let destination = f.root.path().join("custom");
    let configs = f.config_dir().join("environments");
    fs::create_dir_all(&configs).unwrap();
    fs::set_permissions(&configs, fs::Permissions::from_mode(0o555)).unwrap();
    let output = wineo(&f, &app)
        .args(["import", "prefix"])
        .arg(&source)
        .args(["-n", "copy", "--runner", "crossover", "--dir"])
        .arg(&destination)
        .output()
        .unwrap();
    fs::set_permissions(&configs, fs::Permissions::from_mode(0o755)).unwrap();
    refused(
        &output,
        &format!("remove {} and retry the import", destination.display()),
    );
    assert!(!stderr(&output).contains("--adopt"), "{}", stderr(&output));
}

/// In a portable folder, an outside bottle hears why adopting can't work
/// before anything about the path.
#[test]
fn a_portable_adopt_of_an_outside_bottle_says_to_drop_adopt() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("Bottles/game");
    bottle(&source, ARM64);
    let output = wineo(&f, &app)
        .arg("--portable")
        .arg(f.root.path().join("portable"))
        .args(["import", "prefix"])
        .arg(&source)
        .args(["-n", "game", "--runner", "crossover", "--adopt"])
        .output()
        .unwrap();
    refused(&output, "Bottles are imported as a copy; drop --adopt.");
}

/// cxbottle gets none of the variables CrossOver's scripts would read to
/// pick another bottle or app, and the flags that make an arm64 bottle from
/// the Windows 11 template, then a new id for a copy.
#[test]
fn cxbottle_runs_with_wineos_flags_and_none_of_the_managed_variables() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let mut command = wineo(&f, &app);
    for key in [
        "CX_BOTTLE",
        "CX_BOTTLE_PATH",
        "CX_ROOT",
        "CX_ENV",
        "CX_DEBUGMSG",
        "WINEPREFIX",
        "WINELOADER",
        "WINESERVER",
        "WINEDLLPATH",
        "WINEDLLOVERRIDES",
        "WINEDEBUG",
    ] {
        command.env(key, "/elsewhere");
    }
    assert_success(
        &command
            .args(["new", "-n", "game", "--runner", "crossover"])
            .output()
            .unwrap(),
    );
    let mut command = wineo(&f, &app);
    command
        .env("CX_ROOT", "/elsewhere")
        .env("WINEPREFIX", "/elsewhere");
    assert_success(&command.args(["clone", "game", "copy"]).output().unwrap());
    let args =
        fs::read_to_string(app.join("Contents/SharedSupport/CrossOver/bin/fake-cxbottle.args"))
            .unwrap();
    let made = prefixes(&f).join("game");
    let copy = prefixes(&f).join("copy");
    assert_eq!(
        args,
        format!(
            "--bottle {} --create --template win11_64 --winearch arm64 --description wineo: game\n--bottle {} --restored --new-uuid\n",
            made.display(),
            copy.display()
        )
    );
}

/// A config written by hand can name a folder another CrossOver config
/// does. The start that would make the bottle refuses, so it's never both's.
#[test]
fn a_start_wont_build_a_bottle_another_environment_names() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let shared = f.root.path().join("shared");
    for name in ["first", "second"] {
        let path = f.config_dir().join(format!("environments/{name}.toml"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            format!(
                "prefix = \"{}\"\nrunner = \"crossover\"\narch = \"win64\"\n\n[targets.game]\nexe = \"C:\\\\game.exe\"\ndefault = true\n",
                shared.display()
            ),
        )
        .unwrap();
    }
    refused(
        &run(&f, &app, &["start", "first"]),
        "is already second's bottle, and bottles can't be shared.",
    );
    assert!(!shared.exists());
}

/// Adopting a Wine prefix can't take a folder a CrossOver config names.
#[test]
fn a_wine_adopt_cant_take_a_planned_bottle() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let planned = f.root.path().join("planned");
    hand_written(&f, "first", "crossover", &planned);
    fs::create_dir_all(planned.join("drive_c")).unwrap();
    fs::write(
        planned.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    let output = wineo(&f, &app)
        .args(["import", "prefix"])
        .arg(&planned)
        .args(["-n", "second", "--runner", "wine", "--adopt"])
        .output()
        .unwrap();
    refused(
        &output,
        "is already first's bottle, and bottles can't be shared.",
    );
    assert!(f.created_config("second").is_empty());
}

/// A bottle in `pfx/` with only its `cxbottle.conf` is still a bottle to
/// `rm --include-prefix`.
#[test]
fn rm_include_prefix_takes_a_bare_bottle_in_pfx() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let dir = f.root.path().join("compat");
    fs::create_dir_all(dir.join("pfx")).unwrap();
    write_bottle_conf(&dir.join("pfx"), "compat");
    hand_written(&f, "compat", "crossover", &dir);
    assert_success(&run(&f, &app, &["rm", "compat", "--include-prefix"]));
    assert!(!dir.exists());
}

/// A runner-only switch to Wine reads a bottle in `pfx/` too, even when the
/// current runner doesn't resolve.
#[test]
fn set_runner_to_wine_sees_a_bottle_in_pfx() {
    let f = Fixture::new();
    let dir = f.root.path().join("compat");
    fs::create_dir_all(dir.join("pfx")).unwrap();
    write_bottle_conf(&dir.join("pfx"), "compat");
    hand_written(&f, "compat", "crossover", &dir);
    refused(
        &f.run(&["set", "compat", "runner=wine"]),
        "`compat` runs on crossover and `wine` is a wine runner.",
    );
}

/// Quotes typed into a `prefix=` value are kept in the path the config
/// gets, so the checks look at that path, not the one without them.
#[test]
fn set_prefix_checks_the_path_it_stores() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let here = f.root.path().join("here");
    fs::create_dir_all(&here).unwrap();
    let quoted = here.join("\"game\"");
    let path = f.config_dir().join("environments/first.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        format!(
            "prefix = '{}'\nrunner = \"crossover\"\narch = \"win64\"\n",
            quoted.display()
        ),
    )
    .unwrap();
    f.environment("second", "");
    let output = wineo(&f, &app)
        .current_dir(&here)
        .args(["set", "second", "prefix=\"game\""])
        .output()
        .unwrap();
    refused(
        &output,
        "is already first's bottle, and bottles can't be shared.",
    );
}

/// A copy cxbottle already took away counts as removed, and one that truly
/// can't go is named in the error so it can be removed by hand.
#[test]
fn a_failed_restore_reports_only_a_copy_still_there() {
    use std::os::unix::fs::PermissionsExt;

    for (how, left) in [("gone", false), ("stuck", true)] {
        let f = Fixture::new();
        let app = f.crossover_app();
        let source = f.root.path().join("source");
        bottle(&source, ARM64);
        let output = wineo(&f, &app)
            .env("FAKE_CXBOTTLE_RESTORE_FAIL", how)
            .args(["import", "prefix"])
            .arg(&source)
            .args(["-n", "copy", "--runner", "crossover"])
            .output()
            .unwrap();
        let copy = prefixes(&f).join("copy");
        let _ = fs::set_permissions(prefixes(&f), fs::Permissions::from_mode(0o755));
        refused(&output, "cxbottle failed to prepare the copied bottle");
        let reported = stderr(&output).contains(&format!(
            "the copy at {} couldn't be removed",
            copy.display()
        ));
        assert_eq!(reported, left, "{how}: {}", stderr(&output));
        assert_eq!(copy.exists(), left, "{how}");
        assert!(f.created_config("copy").is_empty(), "{how}");
    }
}

/// On APFS's default case-insensitive volumes, a copy can't land on a
/// spelling of a folder another environment names before it exists.
#[cfg(target_os = "macos")]
#[test]
fn a_clone_cant_take_another_spelling_of_a_named_folder() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment("game", "");
    hand_written(&f, "first", "wine", &prefixes(&f).join("Copy"));
    refused(
        &run(&f, &app, &["clone", "game", "copy"]),
        "is already first's prefix. Pick another directory.",
    );
    assert!(!prefixes(&f).join("copy").exists());
}

/// Nesting folds case too: a copy can't land on a missing `copy` while
/// another environment names `Copy/child`.
#[cfg(target_os = "macos")]
#[test]
fn a_clone_cant_nest_with_another_spelling_of_a_named_folder() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment("game", "");
    hand_written(&f, "inner", "wine", &prefixes(&f).join("Copy/child"));
    refused(
        &run(&f, &app, &["clone", "game", "copy"]),
        "inner's prefix is inside copy's prefix.",
    );
    assert!(!prefixes(&f).join("copy").exists());
}

/// Where the CrossOver names aren't reserved, which is Linux without the
/// test switch. A bottle CrossOver made there is the plain Wine or Proton
/// prefix it holds, and only an arm64 one is refused.
#[cfg(target_os = "linux")]
mod on_linux {
    use super::*;

    const WIN64: &str =
        "[Bottle]\n\"BottleID\" = \"mine\"\n\"WineArch\" = \"win64\"\n\"MenuMode\" = \"install\"\n";
    const NO_ARCH: &str = "[Bottle]\n\"BottleID\" = \"mine\"\n";
    const TARGET: &str = "\n[targets.game]\nexe = \"exit-0\"\ndefault = true\n";

    fn wineo(f: &Fixture) -> Command {
        let mut command = f.wineo();
        command.env_remove(CROSSOVER_SWITCH);
        command
    }

    fn run(f: &Fixture, args: &[&str]) -> Output {
        wineo(f).args(args).output().unwrap()
    }

    /// CrossOver's own folder of bottles, outside wineo's prefix root.
    fn made(f: &Fixture, name: &str, conf: &str) -> PathBuf {
        let dir = f.root.path().join("cxoffice").join(name);
        bottle(&dir, conf);
        dir
    }

    fn registered(f: &Fixture, name: &str, runner: &str, prefix: &Path) {
        hand_written(f, name, runner, prefix);
        let path = f.config_dir().join(format!("environments/{name}.toml"));
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text + TARGET).unwrap();
    }

    fn no_problems(f: &Fixture, name: &str) {
        let output = run(f, &["validate", name, "--json"]);
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let wine: Vec<_> = json["problems"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|problem| problem["area"] == "wine")
            .collect();
        assert!(wine.is_empty(), "{wine:?}");
    }

    #[test]
    fn a_bottle_runs_with_wine_and_proton_unless_its_arm64() {
        let f = Fixture::new();
        f.install_proton("GE-Proton9-1");
        for (name, conf) in [("win", WIN64), ("bare", NO_ARCH)] {
            let dir = made(&f, name, conf);
            registered(&f, name, "wine", &dir);
            assert_success(&run(&f, &["run", name]));
            no_problems(&f, name);

            let compat = f.root.path().join(format!("compat-{name}"));
            bottle(&compat.join("pfx"), conf);
            let proton = format!("proton-{name}");
            registered(&f, &proton, "GE-Proton9-1", &compat);
            assert_success(&run(&f, &["run", &proton]));
            no_problems(&f, &proton);
        }

        let arm = made(&f, "arm", ARM64);
        registered(&f, "arm", "wine", &arm);
        let wrong = "holds a CrossOver bottle, but runner wine needs a Wine prefix";
        refused(&run(&f, &["run", "arm"]), wrong);
        assert!(!arm.join("fake-pids").exists());
        let output = run(&f, &["validate", "arm"]);
        assert!(!output.status.success());
        assert!(stdout(&output).contains(wrong), "{}", stdout(&output));

        let compat = f.root.path().join("compat-arm");
        bottle(&compat.join("pfx"), ARM64);
        registered(&f, "proton-arm", "GE-Proton9-1", &compat);
        refused(
            &run(&f, &["run", "proton-arm"]),
            "holds a CrossOver bottle, but runner GE-Proton9-1 needs a Proton prefix",
        );
    }

    #[test]
    fn new_and_set_take_a_bottle_unless_its_arm64() {
        let f = Fixture::new();
        f.install_runner("wine-tkg");
        let (win, arm) = (made(&f, "win", WIN64), made(&f, "arm", ARM64));
        let (win, arm) = (win.to_str().unwrap(), arm.to_str().unwrap());
        assert_success(&run(&f, &["new", "-n", "adopted", "--dir", win]));
        // Two environments may share one, as they may share any Wine prefix.
        assert_success(&run(&f, &["new", "-n", "second", "--dir", win]));
        f.environment("moved", "");
        assert_success(&run(&f, &["set", "moved", &format!("prefix={win}")]));
        assert!(f.created_config("moved").contains(win));
        assert_success(&run(&f, &["set", "moved", "runner=wine-tkg"]));
        for name in ["adopted", "second", "moved"] {
            no_problems(&f, name);
        }

        let wrong = "holds a CrossOver bottle, but runner wine needs a Wine";
        refused(&run(&f, &["new", "-n", "no", "--dir", arm]), wrong);
        assert!(f.created_config("no").is_empty());
        f.environment("stays", "");
        refused(&run(&f, &["set", "stays", &format!("prefix={arm}")]), wrong);
        hand_written(&f, "arm", "wine", Path::new(arm));
        refused(
            &run(&f, &["set", "arm", "runner=wine-tkg"]),
            "`arm` runs on wine and `wine-tkg` is a wine runner.",
        );
    }

    #[test]
    fn copies_take_a_bottle_as_it_is_unless_its_arm64() {
        let f = Fixture::new();
        let (win, arm) = (made(&f, "win", WIN64), made(&f, "arm", ARM64));
        let import = |source: &Path, name: &str, adopt: bool| {
            let mut args = vec!["import", "prefix", source.to_str().unwrap(), "-n", name];
            args.extend(["--runner", "wine"]);
            args.extend(adopt.then_some("--adopt"));
            run(&f, &args)
        };
        let copy_to = |name: &str, folder: &Path| {
            let folder = folder.to_str().unwrap();
            run(&f, &["portable", "copy", name, "--to", folder])
        };
        // CrossOver isn't there to give a copy a new id, as in 1.13.
        assert_success(&import(&win, "copied", false));
        assert_eq!(conf(&prefixes(&f).join("copied")), WIN64);
        assert_success(&import(&win, "adopted", true));
        assert_success(&run(&f, &["clone", "adopted", "cloned"]));
        assert_eq!(conf(&prefixes(&f).join("cloned")), WIN64);
        let folder = f.root.path().join("portable");
        assert_success(&copy_to("adopted", &folder));
        assert_eq!(conf(&folder.join("prefixes/adopted")), WIN64);

        let wrong = "holds a CrossOver bottle, but runner wine needs a Wine prefix";
        refused(&import(&arm, "no", false), wrong);
        refused(&import(&arm, "no", true), wrong);
        hand_written(&f, "arm", "wine", &arm);
        refused(&run(&f, &["clone", "arm", "no"]), wrong);
        refused(&copy_to("arm", &f.root.path().join("other")), wrong);
        assert!(f.created_config("no").is_empty());
        assert!(!prefixes(&f).join("no").exists());
    }

    #[test]
    fn a_bottle_comes_back_from_the_trash_unless_an_arm64_one_stayed_put() {
        let f = Fixture::new();
        let win = made(&f, "win", WIN64);
        registered(&f, "win", "wine", &win);
        // With its prefix, then without.
        let removed = run(&f, &["rm", "win", "--include-prefix"]);
        assert_success(&removed);
        assert!(!win.exists());
        assert_success(&run(&f, &["restore", &super::trash_id(&removed)]));
        assert_eq!(conf(&win), WIN64);
        let removed = run(&f, &["rm", "win"]);
        assert_success(&removed);
        // Another environment on it meanwhile is sharing, not a refusal.
        registered(&f, "sharer", "wine", &win);
        assert_success(&run(&f, &["restore", &super::trash_id(&removed)]));
        assert_success(&run(&f, &["run", "win"]));

        let arm = made(&f, "arm", ARM64);
        registered(&f, "arm", "wine", &arm);
        let config = f.created_config("arm");
        // Coming back with its config, it's only a launch that can't use it.
        let removed = run(&f, &["rm", "arm", "--include-prefix"]);
        assert_success(&removed);
        assert!(!arm.exists());
        assert_success(&run(&f, &["restore", &super::trash_id(&removed)]));
        assert_eq!(conf(&arm), ARM64);
        assert_eq!(f.created_config("arm"), config);
        let wrong = "holds a CrossOver bottle, but runner wine needs a Wine prefix";
        refused(&run(&f, &["run", "arm"]), wrong);
        let output = run(&f, &["validate", "arm"]);
        assert!(!output.status.success());
        assert!(stdout(&output).contains(wrong), "{}", stdout(&output));

        let removed = run(&f, &["rm", "arm"]);
        assert_success(&removed);
        refused(
            &run(&f, &["restore", &super::trash_id(&removed)]),
            "holds a CrossOver bottle, but runner wine needs a Wine or Proton prefix",
        );
    }
}
