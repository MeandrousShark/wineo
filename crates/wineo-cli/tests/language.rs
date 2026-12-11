//! The terminal's language: the `language` setting, `set --global language`,
//! and output in Pirate English.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{Fixture, assert_success, stderr, stdout};

/// `wineo` without the harness's en-US pin, on a system whose locale is `C`,
/// so only the setting or `WINEO_LANGUAGE` picks the language.
fn unpinned(f: &Fixture) -> Command {
    let mut command = f.wineo();
    command
        .env_remove("WINEO_LANGUAGE")
        .env_remove("LANGUAGE")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env("LC_ALL", "C");
    command
}

fn run(mut command: Command, args: &[&str]) -> Output {
    command.args(args).output().expect("wineo should start")
}

fn library(f: &Fixture) -> String {
    fs::read_to_string(f.config_dir().join("library.toml")).unwrap_or_default()
}

/// The `language` line `library.toml` holds, if any.
fn language_line(f: &Fixture) -> Option<String> {
    library(f)
        .lines()
        .find(|line| line.trim_start().starts_with("language"))
        .map(str::to_owned)
}

fn write_config(f: &Fixture, text: &str) {
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(f.config_dir().join("config.toml"), text).unwrap();
}

fn config(f: &Fixture) -> String {
    fs::read_to_string(f.config_dir().join("config.toml")).unwrap_or_default()
}

/// A command that fails with core's English error, for the prefix.
const FAILING: &[&str] = &["start", "missing"];

#[test]
fn set_global_language_switches_later_runs_and_unset_switches_back() {
    let f = Fixture::new();
    let result = run(unpinned(&f), FAILING);
    assert!(
        stderr(&result).starts_with("error: "),
        "{}",
        stderr(&result)
    );

    let set = run(unpinned(&f), &["set", "--global", "language=en-x-pirate"]);
    assert_success(&set);
    assert_eq!(stdout(&set), "");
    assert_eq!(stderr(&set), "");
    assert_eq!(
        language_line(&f).as_deref(),
        Some("language = \"en-x-pirate\"")
    );

    let result = run(unpinned(&f), FAILING);
    assert!(!result.status.success());
    let text = stderr(&result);
    // The prefix is the terminal's; what follows is core's, which stays
    // English.
    assert!(text.starts_with("blunder: "), "{text}");
    let english = run(f.wineo(), FAILING);
    assert_eq!(
        text.strip_prefix("blunder: "),
        stderr(&english).strip_prefix("error: ")
    );

    let unset = run(unpinned(&f), &["set", "--global", "--unset", "language"]);
    assert_success(&unset);
    assert_eq!(stderr(&unset), "");
    assert_eq!(language_line(&f), None);
    let result = run(unpinned(&f), FAILING);
    assert!(
        stderr(&result).starts_with("error: "),
        "{}",
        stderr(&result)
    );
}

#[test]
fn the_variable_beats_the_setting() {
    let f = Fixture::new();
    assert_success(&run(
        unpinned(&f),
        &["set", "--global", "language=en-x-pirate"],
    ));
    let mut command = unpinned(&f);
    command.env("WINEO_LANGUAGE", "en-US");
    let result = run(command, FAILING);
    assert!(
        stderr(&result).starts_with("error: "),
        "{}",
        stderr(&result)
    );

    // A variable naming nothing shipped moves on to the setting.
    let mut command = unpinned(&f);
    command.env("WINEO_LANGUAGE", "x-klingon");
    let result = run(command, FAILING);
    assert!(
        stderr(&result).starts_with("blunder: "),
        "{}",
        stderr(&result)
    );
}

#[test]
fn the_setting_beats_the_system_locale_which_applies_when_unset() {
    let f = Fixture::new();
    let mut command = unpinned(&f);
    command.env("LC_ALL", "en_GB.UTF-8");
    assert!(stderr(&run(command, FAILING)).starts_with("error: "));

    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(
        f.config_dir().join("library.toml"),
        "[appearance]\nlanguage = \"en-x-pirate\"\n",
    )
    .unwrap();
    let mut command = unpinned(&f);
    command.env("LC_ALL", "en_GB.UTF-8");
    assert!(stderr(&run(command, FAILING)).starts_with("blunder: "));
}

#[test]
fn an_unreadable_library_file_reads_as_unset_without_a_word() {
    let f = Fixture::new();
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(
        f.config_dir().join("library.toml"),
        "[appearance]\nlanguage = \"en-x-pirate\"\nnot toml = [\n",
    )
    .unwrap();
    let result = run(unpinned(&f), FAILING);
    let english = run(f.wineo(), FAILING);
    assert_eq!(stderr(&result), stderr(&english));
    assert!(
        stderr(&result).starts_with("error: "),
        "{}",
        stderr(&result)
    );
}

#[test]
fn the_system_locale_is_read_when_nothing_else_picks() {
    let f = Fixture::new();
    let mut command = unpinned(&f);
    command
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANGUAGE", "en-x-pirate");
    let result = run(command, FAILING);
    assert!(
        stderr(&result).starts_with("blunder: "),
        "{}",
        stderr(&result)
    );
}

#[test]
fn a_malformed_tag_in_the_library_file_is_ignored_without_a_word() {
    let f = Fixture::new();
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(
        f.config_dir().join("library.toml"),
        "[appearance]\nlanguage = \"not a tag!\"\n",
    )
    .unwrap();
    let result = run(unpinned(&f), FAILING);
    assert_eq!(stderr(&result), stderr(&run(f.wineo(), FAILING)));

    // Ignored, so the system locale still applies.
    let mut command = unpinned(&f);
    command
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANGUAGE", "en-x-pirate");
    let result = run(command, FAILING);
    let text = stderr(&result);
    assert!(text.starts_with("blunder: "), "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
}

#[test]
fn a_portable_folder_keeps_its_own_language() {
    for by_flag in [true, false] {
        let f = Fixture::new();
        let dir = f.root.path().join("usb");
        fs::create_dir_all(&dir).unwrap();
        let portable = || {
            let mut command = unpinned(&f);
            if by_flag {
                command.arg("--portable").arg(&dir);
            } else {
                command.env("WINEO_PORTABLE_DIR", &dir);
            }
            command
        };

        assert_success(&run(
            portable(),
            &["set", "--global", "language=en-x-pirate"],
        ));
        let written = fs::read_to_string(dir.join("config/library.toml")).unwrap();
        assert!(written.contains("language = \"en-x-pirate\""), "{written}");
        assert_eq!(language_line(&f), None, "by flag: {by_flag}");

        let result = run(portable(), FAILING);
        assert!(
            stderr(&result).starts_with("blunder: "),
            "by flag: {by_flag}: {}",
            stderr(&result)
        );
        let host = run(unpinned(&f), FAILING);
        assert!(
            stderr(&host).starts_with("error: "),
            "by flag: {by_flag}: {}",
            stderr(&host)
        );
    }
}

#[test]
fn a_config_this_version_refuses_does_not_block_the_language() {
    let f = Fixture::new();
    let newer = "from_a_newer_wineo = true\n";
    write_config(&f, newer);
    let refused = run(f.wineo(), &["set", "--global", "log_limit_mb=100"]);
    assert!(!refused.status.success());

    let set = run(f.wineo(), &["set", "--global", "language=en-x-pirate"]);
    assert_success(&set);
    assert_eq!(
        language_line(&f).as_deref(),
        Some("language = \"en-x-pirate\"")
    );
    assert_eq!(config(&f), newer);
}

#[test]
fn mixed_keys_edit_the_config_first_and_write_the_language_only_if_it_worked() {
    let f = Fixture::new();
    let refused = run(
        f.wineo(),
        &["set", "--global", "steam=snap", "language=en-x-pirate"],
    );
    assert!(!refused.status.success());
    assert!(stderr(&refused).contains("invalid value for `steam`"));
    assert_eq!(language_line(&f), None);
    assert_eq!(config(&f), "");

    let set = run(
        f.wineo(),
        &[
            "set",
            "--global",
            "language=en-x-pirate",
            "log_limit_mb=100",
        ],
    );
    assert_success(&set);
    assert!(config(&f).contains("log_limit_mb = 100"), "{}", config(&f));
    assert!(!config(&f).contains("language"), "{}", config(&f));
    assert_eq!(
        language_line(&f).as_deref(),
        Some("language = \"en-x-pirate\"")
    );

    let unset = run(
        f.wineo(),
        &[
            "set",
            "--global",
            "--unset",
            "log_limit_mb",
            "--unset",
            "language",
        ],
    );
    assert_success(&unset);
    assert!(!config(&f).contains("log_limit_mb"), "{}", config(&f));
    assert_eq!(language_line(&f), None);
}

#[test]
fn a_malformed_or_empty_tag_is_refused_and_nothing_is_written() {
    let f = Fixture::new();
    for setting in ["language=pirate_speak", "language=", "language= en-US"] {
        let result = run(f.wineo(), &["set", "--global", setting, "log_limit_mb=100"]);
        assert!(!result.status.success(), "{setting}");
        assert!(
            stderr(&result)
                .starts_with("error: expected a locale tag like en-US for language, found \""),
            "{setting}: {}",
            stderr(&result)
        );
        assert_eq!(language_line(&f), None, "{setting}");
        assert_eq!(config(&f), "", "{setting}");
    }
}

#[test]
fn a_well_formed_tag_with_no_catalog_is_written_with_a_warning() {
    let f = Fixture::new();
    let result = run(f.wineo(), &["set", "--global", "language=de"]);
    assert_success(&result);
    assert_eq!(
        stderr(&result),
        "warning: this version of wineo has no de catalog, so it follows the system language instead\n"
    );
    assert_eq!(language_line(&f).as_deref(), Some("language = \"de\""));
    // Matching a shipped catalog by language isn't worth a warning.
    let result = run(f.wineo(), &["set", "--global", "language=en-GB"]);
    assert_success(&result);
    assert_eq!(stderr(&result), "");
}

#[test]
fn unsetting_a_language_that_is_not_set_says_so() {
    let f = Fixture::new();
    let result = run(f.wineo(), &["set", "--global", "--unset", "language"]);
    assert_success(&result);
    assert_eq!(stderr(&result), "`language` was not set\n");
}

#[test]
fn setting_and_unsetting_the_language_at_once_is_refused() {
    let f = Fixture::new();
    let result = run(
        f.wineo(),
        &[
            "set",
            "--global",
            "language=en-x-pirate",
            "--unset",
            "language",
        ],
    );
    assert!(!result.status.success());
    assert_eq!(
        stderr(&result),
        "error: set language or unset it, not both\n"
    );
    assert_eq!(language_line(&f), None);
}

#[test]
fn an_environment_has_no_language_key() {
    let f = Fixture::new();
    assert_success(&f.run(&["new", "-n", "app"]));
    let result = run(f.wineo(), &["set", "app", "language=en-x-pirate"]);
    assert!(!result.status.success());
    let text = stderr(&result);
    assert!(text.contains("language"), "{text}");
    assert_eq!(language_line(&f), None);
}

#[test]
fn set_itself_speaks_pirate_english() {
    let f = Fixture::new();
    assert_success(&run(
        unpinned(&f),
        &["set", "--global", "language=en-x-pirate"],
    ));
    let result = run(unpinned(&f), &["set", "--global", "language=de"]);
    assert_success(&result);
    assert_eq!(
        stderr(&result),
        "avast: this wineo has no de catalog aboard, so it follows the system language instead\n"
    );
    // The setting changed during that run, so this one is English again.
    let result = run(
        unpinned(&f),
        &["set", "--global", "--unset", "log_limit_mb"],
    );
    assert_eq!(stderr(&result), "`log_limit_mb` was not set\n");
}

#[test]
fn a_deprecation_warning_speaks_pirate_english() {
    let f = Fixture::new();
    assert_success(&run(
        unpinned(&f),
        &["set", "--global", "language=en-x-pirate"],
    ));
    let result = run(unpinned(&f), &["rm", "missing", "--delete-prefix"]);
    let text = stderr(&result);
    assert!(
        text.starts_with(
            "avast: --delete-prefix be an old spellin'; use --include-prefix\nblunder: "
        ),
        "{text}"
    );
}

fn pirate(f: &Fixture) -> Command {
    let mut command = unpinned(f);
    command.env("WINEO_LANGUAGE", "en-x-pirate");
    command
}

#[test]
fn a_plural_speaks_pirate_english_for_one_and_for_several() {
    let f = Fixture::new();
    f.environment("game", "");
    let one = run(pirate(&f), &["validate"]);
    assert_success(&one);
    assert_eq!(stdout(&one), "Not a problem aboard 1 environment.\n");
    f.environment("other", "");
    let several = run(pirate(&f), &["validate"]);
    assert_success(&several);
    assert_eq!(stdout(&several), "Not a problem aboard 2 environments.\n");
}

#[test]
fn a_summary_table_speaks_pirate_english_and_keeps_its_labels() {
    let f = Fixture::new();
    f.environment("game", "");
    f.environment("never-played", "");
    f.write_stats_log(
        "game",
        "{\"target\":\"game\",\"started_at\":\"2026-09-04T18:00:00Z\",\"ended_at\":\"2026-09-04T20:00:00Z\",\"seconds\":7200,\"end\":\"exited\"}\n",
    );
    let output = run(pirate(&f), &["stats"]);
    assert_success(&output);
    let text = stdout(&output);
    let header = text.lines().next().unwrap_or_default();
    // Column labels stay recognizable, per the glossary.
    for label in ["played", "sessions", "last played"] {
        assert!(header.contains(label), "{text}");
    }
    assert!(text.lines().any(|line| line.starts_with("game ")), "{text}");
    assert!(
        text.ends_with("1 never set sail. All told 2 h.\n"),
        "{text}"
    );
}
