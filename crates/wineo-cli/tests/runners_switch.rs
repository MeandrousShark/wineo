//! `wineo runners switch FROM TO` (plan 0078 Q21): every environment naming
//! one runner moves to another, running ones are skipped and named, and the
//! config keeps its comments.

use crate::common;

use std::fs;

use common::*;

/// The fake Wine runners these move between need the Linux list, which a
/// macOS run without `WINEO_TEST_LINUX_RUNNERS` wouldn't have.
fn run(f: &Fixture, args: &[&str]) -> std::process::Output {
    f.wineo()
        .env("WINEO_TEST_PLATFORM", "linux")
        .args(args)
        .output()
        .unwrap()
}

fn config(f: &Fixture, name: &str) -> String {
    fs::read_to_string(f.config_dir().join(format!("environments/{name}.toml"))).unwrap()
}

#[test]
fn switch_moves_every_environment_and_skips_a_running_one() {
    let f = Fixture::new();
    f.install_runner("old");
    f.install_runner("new");
    for name in ["alpha", "beta", "hades"] {
        f.environment_with_runner(name, "old", "[targets.app]\nexe = 'game'\n");
    }
    f.environment_with_runner("other", "new", "");
    let alpha = f.config_dir().join("environments/alpha.toml");
    let text = fs::read_to_string(&alpha).unwrap();
    fs::write(&alpha, format!("# kept\n{text}")).unwrap();
    assert_success(&run(&f, &["start", "hades"]));

    let switched = run(&f, &["runners", "switch", "old", "new"]);
    assert_success(&switched);
    assert_eq!(
        stdout(&switched),
        "Moved 2 environments to new. 1 is running and was skipped: hades\n",
        "{}",
        stderr(&switched)
    );
    for name in ["alpha", "beta"] {
        assert!(config(&f, name).contains("runner = \"new\""), "{name}");
    }
    assert!(config(&f, "alpha").starts_with("# kept\n"));
    assert!(config(&f, "hades").contains("runner = \"old\""));
    assert!(config(&f, "other").contains("runner = \"new\""));

    assert_success(&run(&f, &["stop", "--force", "hades"]));
    let switched = run(&f, &["runners", "switch", "old", "new"]);
    assert_eq!(
        stdout(&switched),
        "Moved 1 environment to new.\n",
        "{}",
        stderr(&switched)
    );
    let none = run(&f, &["runners", "switch", "old", "new"]);
    assert_success(&none);
    assert_eq!(stdout(&none), "No environments use old.\n");
}

/// A runner to move to that doesn't resolve moves nothing, and one that
/// `set` would refuse for an environment leaves it, says why, and exits 1.
#[test]
fn switch_refuses_a_missing_target_and_reports_what_set_refuses() {
    let f = Fixture::new();
    f.install_runner("old");
    f.environment_with_runner("alpha", "old", "");
    let missing = run(&f, &["runners", "switch", "old", "nowhere"]);
    assert!(!missing.status.success());
    assert_eq!(stdout(&missing), "", "{}", stderr(&missing));
    assert!(config(&f, "alpha").contains("runner = \"old\""));

    // A Wine prefix can't move to Proton, whose layout differs.
    f.install_runner("old2");
    f.environment_with_runner("beta", "old2", "");
    f.install_proton("GE-Proton9-1");
    let refused = run(&f, &["runners", "switch", "old2", "GE-Proton9-1"]);
    assert_eq!(refused.status.code(), Some(1), "{}", stdout(&refused));
    assert_eq!(stdout(&refused), "Moved 0 environments to GE-Proton9-1.\n");
    assert!(
        stderr(&refused).starts_with("beta stays on old2: "),
        "{}",
        stderr(&refused)
    );
    assert!(config(&f, "beta").contains("runner = \"old2\""));
}

/// The two CrossOver names swap with the command the not-found error names.
#[test]
fn switch_moves_environments_between_the_crossover_names() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner("game", "crossover-preview", "");
    let switched = f
        .wineo()
        .env(CROSSOVER_SWITCH, &app)
        .args(["runners", "switch", "crossover-preview", "crossover"])
        .output()
        .unwrap();
    assert_success(&switched);
    assert_eq!(stdout(&switched), "Moved 1 environment to crossover.\n");
    assert!(config(&f, "game").contains("runner = \"crossover\""));
}

/// A step after the write failing, here a desktop entry wineo can't rewrite,
/// leaves the environment moved, and says so with the warning.
#[cfg(target_os = "linux")]
#[test]
fn a_failure_after_the_write_reports_the_environment_as_moved() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    f.install_runner("old");
    f.install_runner("new");
    let exe = f.root.path().join("prefixes/alpha/drive_c/game.exe");
    f.environment_with_runner(
        "alpha",
        "old",
        &format!("[targets.app]\nexe = '{}'\n", exe.display()),
    );
    fs::write(&exe, "").unwrap();
    let made = run(&f, &["set", "alpha", "targets.app.desktop=true"]);
    assert_success(&made);
    let applications = f.root.path().join("data/applications");
    let entry = applications.join("wineo-alpha-app.desktop");
    let text = fs::read_to_string(&entry)
        .unwrap_or_else(|err| panic!("{err}: {}{}", stdout(&made), stderr(&made)));
    assert!(text.contains("Exec="), "{text}");
    // Hand-edited off, so the switch's desktop step removes the entry.
    let path = f.config_dir().join("environments/alpha.toml");
    let config_text = fs::read_to_string(&path).unwrap();
    fs::write(&path, config_text.replace("desktop = true\n", "")).unwrap();
    fs::set_permissions(&applications, fs::Permissions::from_mode(0o555)).unwrap();
    let switched = run(&f, &["runners", "switch", "old", "new"]);
    fs::set_permissions(&applications, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(switched.status.code(), Some(1), "{}", stderr(&switched));
    assert_eq!(stdout(&switched), "Moved 1 environment to new.\n");
    assert!(
        stderr(&switched).starts_with("alpha moved to new, but: "),
        "{}",
        stderr(&switched)
    );
    assert!(config(&f, "alpha").contains("runner = \"new\""));
}

/// A runner set by something else after the switch read the environment,
/// but before it took the lock, wins: the switch leaves it and says so. The
/// gate that reaches that moment is read only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn switch_leaves_an_environment_set_meanwhile() {
    let f = Fixture::new();
    for runner in ["old", "new", "mine"] {
        f.install_runner(runner);
    }
    f.environment_with_runner("alpha", "old", "");
    let gate = f.root.path().join("gate");
    let out = f.root.path().join("switch.out");
    let mut switch = KillOnDrop::new(
        f.wineo()
            .env("WINEO_TEST_PLATFORM", "linux")
            .env("WINEO_TEST_SWITCH_GATE", &gate)
            .args(["runners", "switch", "old", "new"])
            .stdout(fs::File::create(&out).unwrap())
            .spawn()
            .unwrap(),
    );
    wait_for("the switch to reach the gate", || gate.exists());
    assert_success(&run(&f, &["set", "alpha", "runner=mine"]));
    fs::remove_file(&gate).unwrap();
    assert!(switch.wait().unwrap().success());
    assert_eq!(
        fs::read_to_string(&out).unwrap(),
        "Moved 0 environments to new.\nalpha no longer uses old, so it was skipped.\n"
    );
    assert!(config(&f, "alpha").contains("runner = \"mine\""));
}
