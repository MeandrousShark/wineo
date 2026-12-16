//! The CrossOver runner names: what `runners` lists, what can't be done to
//! them, and what stays refused until later steps of the macOS port. The
//! fake CrossOver stands in for the real app on every OS.

mod common;

use std::fs;

use common::*;

const SWITCH: &str = "WINEO_TEST_CROSSOVER";

#[test]
fn runners_lists_both_names_as_crossover_with_the_bundle_version() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let output = f.wineo().env(SWITCH, &app).arg("runners").output().unwrap();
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
}

#[test]
fn an_app_without_the_arm64_loader_is_listed_with_why() {
    let f = Fixture::new();
    let app = f.crossover_app();
    fs::remove_file(app.join(
        "Contents/SharedSupport/CrossOver/lib/wine/aarch64-unix/wine.app/Contents/MacOS/wine",
    ))
    .unwrap();
    let output = f.wineo().env(SWITCH, &app).arg("runners").output().unwrap();
    assert_success(&output);
    let out = stdout(&output);
    assert!(
        out.contains(
            "no arm64 loader (lib/wine/aarch64-unix/wine.app), so it can't run arm64 bottles"
        ),
        "{out}"
    );
}

/// A missing app isn't offered at all.
#[test]
fn runners_leaves_out_an_app_that_is_not_there() {
    let f = Fixture::new();
    let output = f
        .wineo()
        .env(SWITCH, f.root.path().join("nothing.app"))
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
        .env(SWITCH, &app)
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
            .env(SWITCH, &app)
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
        .env(SWITCH, &app)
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

/// Bottles arrive with plan 0078 step 7, so `new` on CrossOver says so and
/// leaves nothing behind.
#[test]
fn new_on_crossover_waits_for_bottles() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let output = f
        .wineo()
        .env(SWITCH, &app)
        .args(["new", "-n", "game", "--runner", "crossover-preview"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("Creating a bottle isn't supported with CrossOver yet."),
        "{}",
        stderr(&output)
    );
    assert!(!f.config_dir().join("environments/game.toml").exists());
    assert!(
        !app.join("Contents/SharedSupport/CrossOver/bin/fake-cxbottle.log")
            .exists()
    );
}

/// Off macOS, without the test switch, the names are plain folder names, and
/// a missing one says CrossOver is for macOS.
#[cfg(not(target_os = "macos"))]
#[test]
fn off_macos_a_missing_crossover_runner_says_where_crossover_runs() {
    let f = Fixture::new();
    let output = f
        .wineo()
        .env_remove(SWITCH)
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
        .env_remove(SWITCH)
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
        let _ = f.wineo().env(SWITCH, &app).args(args).output().unwrap();
        assert_eq!(fs::read_to_string(&config).unwrap(), text, "{args:?}");
    }
    let set = f
        .wineo()
        .env(SWITCH, &app)
        .args(["set", "--global", "stop_timeout=7"])
        .output()
        .unwrap();
    assert_success(&set);
    // An edit stamps the schema version, and nothing else of its own.
    let after = fs::read_to_string(&config).unwrap();
    assert!(after.contains("stop_timeout = 7"), "{after}");
    assert!(!after.contains("runner"), "{after}");

    // `new` with no runner gets the default: CrossOver on macOS, where
    // bottles aren't here yet, and the system wine elsewhere.
    let new = f
        .wineo()
        .env(SWITCH, &app)
        .args(["new", "-n", "game"])
        .output()
        .unwrap();
    if cfg!(target_os = "macos") {
        assert!(
            stderr(&new).contains("Creating a bottle isn't supported with CrossOver yet."),
            "{}",
            stderr(&new)
        );
    } else {
        assert_success(&new);
        assert!(f.created_config("game").contains("runner = \"wine\""));
    }
    assert_eq!(fs::read_to_string(&config).unwrap(), after);
}

/// Runs on CrossOver arrive with plan 0078 step 8, and bottles with step 7.
/// Until then starting or running something in an environment that names
/// one says so, and runs nothing Wine's way. The bottle check comes first;
/// `launch::open` refuses too, for when step 7 lifts it.
#[test]
fn starting_on_crossover_waits_for_runs() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner(
        "game",
        "crossover",
        "[targets.game]\nexe = \"C:\\\\game.exe\"\ndefault = true\n",
    );
    for args in [&["start", "game"][..], &["exec", "game", "winecfg"]] {
        let output = f.wineo().env(SWITCH, &app).args(args).output().unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(
            stderr(&output).contains("isn't supported with CrossOver yet."),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    let prefix = f.root.path().join("prefixes/game");
    assert!(!prefix.join("fake-crossover.log").exists());
    assert!(!prefix.join("fake-pids").exists());
    assert!(!prefix.join("reg.log").exists());
}
