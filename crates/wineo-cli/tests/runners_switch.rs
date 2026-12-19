//! `wineo runners switch FROM TO` (plan 0078 Q21): every environment naming
//! one runner moves to another, running ones are skipped and named, and the
//! config keeps its comments.

mod common;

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
