//! The CrossOver runner names: what `runners` lists, what can't be done to
//! them, and what stays refused until later steps of the macOS port. The
//! fake CrossOver stands in for the real app on every OS.

use crate::common;

use std::fs;

use common::*;

#[test]
fn runners_lists_both_names_as_crossover_with_the_bundle_version() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .arg("runners")
        .output()
        .unwrap();
    assert_success(&output);
    let out = stdout(&output);
    let app = fs::canonicalize(&app).unwrap();
    for name in ["crossover", "crossover-preview"] {
        let line = out
            .lines()
            .find(|line| line.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("no {name} in:\n{out}"));
        let words: Vec<_> = line.split_whitespace().collect();
        assert_eq!(words[1], "crossover", "{line}");
        assert_eq!(words[2], "27.0.0.41303", "{line}");
        assert!(line.ends_with(&app.display().to_string()), "{line}");
    }
    // A usable app is a runner, so nothing says none are installed.
    assert_eq!(stderr(&output), "");
}

#[test]
fn an_app_without_the_arm64_loader_is_listed_with_why() {
    let f = Fixture::new();
    let app = f.crossover_app();
    fs::remove_file(app.join(
        "Contents/SharedSupport/CrossOver/lib/wine/aarch64-unix/wine.app/Contents/MacOS/wine",
    ))
    .unwrap();
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .arg("runners")
        .output()
        .unwrap();
    assert_success(&output);
    let out = stdout(&output);
    assert!(
        out.contains(
            "no arm64 loader (lib/wine/aarch64-unix/wine.app), so it can't run arm64 bottles"
        ),
        "{out}"
    );
    // An app that can't be used isn't a runner.
    assert!(
        stderr(&output).contains("No runners installed"),
        "{}",
        stderr(&output)
    );
}

/// A missing app isn't offered at all.
#[test]
fn runners_leaves_out_an_app_that_is_not_there() {
    let f = Fixture::new();
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, f.root.path().join("nothing.app"))
        .arg("runners")
        .output()
        .unwrap();
    assert_success(&output);
    assert!(
        !stdout(&output).contains("crossover"),
        "{}",
        stdout(&output)
    );
}

/// Where the names mean CrossOver, a folder in the runners root called one
/// is never used in its place.
#[test]
fn a_runners_root_folder_named_crossover_is_reserved() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.install_runner("crossover");
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args(["runners", "--all"])
        .output()
        .unwrap();
    assert_success(&output);
    let out = stdout(&output);
    assert!(out.contains("this name is reserved for CrossOver"), "{out}");
    let line = out
        .lines()
        .find(|line| line.starts_with("crossover "))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains("27.0.0.41303"), "{line}");
}

#[test]
fn neither_app_can_be_removed_as_a_managed_build() {
    let f = Fixture::new();
    let app = f.crossover_app();
    for name in ["crossover", "crossover-preview"] {
        let output = f
            .wineo()
            .env(CROSSOVER_SWITCH, &app)
            .args(["runners", "remove", name, "--yes"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains(&format!("{name} is not a managed build")),
            "{}",
            stderr(&output)
        );
    }
    assert!(app.join("Contents/Info.plist").is_file());
}

#[test]
fn win32_is_refused_on_crossover() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args([
            "new",
            "-n",
            "old",
            "--runner",
            "crossover",
            "--arch",
            "win32",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains(
            "CrossOver has no 32-bit bottles, so --arch win32 can't be used with `crossover`"
        ),
        "{}",
        stderr(&output)
    );
    assert!(!f.config_dir().join("environments/old.toml").exists());
}

/// `new` on CrossOver has cxbottle make an arm64 bottle in the prefix root,
/// described with the environment's name, and writes a win64 config.
#[test]
fn new_on_crossover_makes_a_bottle() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args(["new", "-n", "game", "--runner", "crossover-preview"])
        .output()
        .unwrap();
    assert_success(&output);
    let bottle = f.data_dir().join("prefixes/game");
    assert!(
        stderr(&output).contains("Creating a CrossOver bottle in"),
        "{}",
        stderr(&output)
    );
    let conf = fs::read_to_string(bottle.join("cxbottle.conf")).unwrap();
    assert!(conf.contains("\"Description\" = \"wineo: game\""), "{conf}");
    assert!(conf.contains("\"WineArch\" = \"arm64\""), "{conf}");
    assert_eq!(
        fs::read_to_string(bottle.join("fake-cxbottle.log")).unwrap(),
        "create wineo: game\n"
    );
    let config = f.created_config("game");
    assert!(
        config.contains("runner = \"crossover-preview\""),
        "{config}"
    );
    assert!(config.contains("arch = \"win64\""), "{config}");
}

/// Off macOS, without the test switch, the names are plain folder names, and
/// a missing one says CrossOver is for macOS.
#[cfg(not(target_os = "macos"))]
#[test]
fn off_macos_a_missing_crossover_runner_says_where_crossover_runs() {
    let f = Fixture::new();
    let output = f
        .wineo()
        .env_remove(CROSSOVER_SWITCH)
        .args(["new", "-n", "game", "--runner", "crossover"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("runner `crossover` is not installed")
            && stderr(&output).contains("CrossOver runs on macOS only."),
        "{}",
        stderr(&output)
    );

    f.install_runner("crossover");
    let output = f
        .wineo()
        .env_remove(CROSSOVER_SWITCH)
        .args(["new", "-n", "game", "--runner", "crossover"])
        .output()
        .unwrap();
    assert_success(&output);
    assert!(f.created_config("game").contains("runner = \"crossover\""));
}

/// The default on macOS is whichever app qualifies, and it's only ever read:
/// neither a read nor an edit of another key writes it into config.toml.
#[test]
fn the_default_runner_is_never_written_back() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let text = "# mine\nstop_timeout = 5\n\n[defaults]\narch = \"win64\"\n";
    f.global_config(text);
    let config = f.config_dir().join("config.toml");

    for args in [&["runners"][..], &["config"], &["validate"]] {
        let _ = f
            .wineo()
            .env(CROSSOVER_SWITCH, &app)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(fs::read_to_string(&config).unwrap(), text, "{args:?}");
    }
    let set = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args(["set", "--global", "stop_timeout=7"])
        .output()
        .unwrap();
    assert_success(&set);
    // An edit stamps the schema version, and nothing else of its own.
    let after = fs::read_to_string(&config).unwrap();
    assert!(after.contains("stop_timeout = 7"), "{after}");
    assert!(!after.contains("runner"), "{after}");

    // `new` with no runner gets the default: CrossOver on macOS, and the
    // system wine elsewhere.
    let new = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args(["new", "-n", "game"])
        .output()
        .unwrap();
    assert_success(&new);
    assert!(
        f.created_config("game")
            .contains(if cfg!(target_os = "macos") {
                "runner = \"crossover\""
            } else {
                "runner = \"wine\""
            })
    );
    assert_eq!(fs::read_to_string(&config).unwrap(), after);
}

/// Starting a target and running a program in an environment that names
/// CrossOver both go through its wrapper, with the program as a `Z:` path,
/// and nothing runs Wine's way.
#[test]
fn starting_on_crossover_goes_through_the_wrapper() {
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
    for args in [
        &["run", "game"][..],
        &["exec", "game", exe.to_str().unwrap()],
    ] {
        let output = f
            .wineo()
            .env(CROSSOVER_SWITCH, &app)
            .args(args)
            .output()
            .unwrap();
        assert_success(&output);
    }
    let prefix = f.root.path().join("prefixes/game");
    let log = fs::read_to_string(prefix.join("fake-crossover.log")).unwrap();
    let windows = format!("arg=Z:{}\n", exe.display().to_string().replace('/', "\\"));
    assert_eq!(log.matches(&windows).count(), 2, "{log}");
    assert!(!prefix.join("fake-pids").exists());
    assert!(!prefix.join("reg.log").exists());
}

/// In-process callers here, like `pseudo.rs`'s `Runners::candidates`, never
/// search the real `/Applications`, and every `wineo` the fixture starts
/// has the switch pinned to a folder that isn't there, whatever the harness
/// exported.
#[test]
fn tests_never_reach_a_real_crossover() {
    assert!(wineo_core::test_support::crossover_search_roots().is_empty());
    let f = Fixture::new();
    let pinned: Vec<_> = f
        .wineo()
        .get_envs()
        .filter(|(key, _)| *key == CROSSOVER_SWITCH)
        .map(|(_, value)| value.map(std::path::PathBuf::from))
        .collect();
    assert_eq!(pinned, [Some(f.no_crossover())]);
    assert!(!f.no_crossover().exists());
}

/// A Wine prefix or a Proton one can't become a bottle by a runner switch,
/// while the two CrossOver names share a layout and may swap.
#[test]
fn set_runner_refuses_other_kinds_and_allows_the_other_crossover() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.install_proton("GE-Proton10-1");
    f.environment("wined", "");
    f.proton_environment("protoned", "GE-Proton10-1", "");
    for (name, current) in [("wined", "wine"), ("protoned", "GE-Proton10-1")] {
        let output = f
            .wineo()
            .env(CROSSOVER_SWITCH, &app)
            .args(["set", name, "runner=crossover"])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{name}");
        assert!(
            stderr(&output).contains(&format!(
                "`{name}` runs on {current} and `crossover` is a crossover runner."
            )),
            "{name}: {}",
            stderr(&output)
        );
        let config =
            fs::read_to_string(f.config_dir().join(format!("environments/{name}.toml"))).unwrap();
        assert!(
            config.contains(&format!("runner = \"{current}\"")),
            "{config}"
        );
    }

    f.environment_with_runner("bottled", "crossover", "");
    let output = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args(["set", "bottled", "runner=crossover-preview"])
        .output()
        .unwrap();
    assert_success(&output);
    let config = fs::read_to_string(f.config_dir().join("environments/bottled.toml")).unwrap();
    assert!(
        config.contains("runner = \"crossover-preview\""),
        "{config}"
    );
}
