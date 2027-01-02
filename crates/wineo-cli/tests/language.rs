//! The terminal's language: the `language` setting, `set --global language`,
//! and output in Pirate English.

use crate::common;

use std::fs;
use std::process::{Command, Output};

use common::pty::Pty;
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
fn a_british_computer_gets_british_spelling() {
    let f = Fixture::new();
    let mut command = unpinned(&f);
    command.env("LC_ALL", "en_GB.UTF-8");
    let result = run(command, &["set", "--global", "language=fo"]);
    assert_success(&result);
    assert_eq!(
        stderr(&result),
        "warning: this version of wineo has no fo catalogue, so it follows the system language instead\n"
    );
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
fn a_malformed_tag_is_refused_even_when_a_later_language_is_fine() {
    let f = Fixture::new();
    let result = run(
        f.wineo(),
        &[
            "set",
            "--global",
            "language=bad_tag",
            "language=en-x-pirate",
            "log_limit_mb=100",
        ],
    );
    assert!(!result.status.success());
    assert!(
        stderr(&result)
            .starts_with("error: expected a locale tag like en-US for language, found \"bad_tag\""),
        "{}",
        stderr(&result)
    );
    assert_eq!(language_line(&f), None);
    assert_eq!(config(&f), "");
    // The last one still wins when every one is well formed.
    let result = run(
        f.wineo(),
        &["set", "--global", "language=en-US", "language=en-x-pirate"],
    );
    assert_success(&result);
    assert_eq!(
        language_line(&f).as_deref(),
        Some("language = \"en-x-pirate\"")
    );
}

#[test]
fn a_well_formed_tag_with_no_catalog_is_written_with_a_warning() {
    let f = Fixture::new();
    let result = run(f.wineo(), &["set", "--global", "language=fo"]);
    assert_success(&result);
    assert_eq!(
        stderr(&result),
        "warning: this version of wineo has no fo catalog, so it follows the system language instead\n"
    );
    assert_eq!(language_line(&f).as_deref(), Some("language = \"fo\""));
    // Matching a shipped catalog by language or country isn't worth a warning.
    for tag in ["language=en-SG", "language=en-AU"] {
        let result = run(f.wineo(), &["set", "--global", tag]);
        assert_success(&result);
        assert_eq!(stderr(&result), "");
    }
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
    let result = run(unpinned(&f), &["set", "--global", "language=fo"]);
    assert_success(&result);
    assert_eq!(
        stderr(&result),
        "avast: this wineo has no fo catalog aboard, so it follows the system language instead\n"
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

/// `wineo runners remove wine-tkg` in Pirate English at a terminal, answered
/// with `answer`.
fn remove_runner(answer: &str) -> (Fixture, std::process::ExitStatus, String) {
    let f = Fixture::new();
    f.install_runner("wine-tkg");
    let mut command = pirate(&f);
    command.args(["runners", "remove", "wine-tkg"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Esc or Ctrl+C to abandon ship.");
    pty.expect("Cast off runner wine-tkg (");
    // The question shows Pirate English's own letters, no as the default.
    pty.expect(")? [a/N]: ");
    pty.send(answer);
    let (status, output) = pty.finish();
    (f, status, output.to_string())
}

fn runner_kept(f: &Fixture) -> bool {
    f.data_dir().join("runners/wine-tkg").exists()
}

#[test]
fn aye_answers_yes_in_pirate_english() {
    let (f, status, output) = remove_runner("aye");
    assert!(status.success(), "{output}");
    assert!(output.contains("Cast off runner wine-tkg ("), "{output}");
    assert!(!output.contains("[y/N]"), "{output}");
    assert!(!runner_kept(&f));
}

#[test]
fn englishs_y_still_answers_yes_in_pirate_english() {
    let (f, status, output) = remove_runner("y");
    assert!(status.success(), "{output}");
    assert!(!runner_kept(&f));
}

#[test]
fn nay_answers_no_in_pirate_english() {
    let (f, status, output) = remove_runner("nay");
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(
        output.contains("Belayed. Nothin' was cast off."),
        "{output}"
    );
    assert!(runner_kept(&f));
}

/// Walks guided `new` in Pirate English to its review, with no template,
/// the suggested location and settings, and nothing to run.
fn new_to_review(f: &Fixture) -> Pty {
    let mut command = pirate(f);
    command.arg("new");
    let mut pty = Pty::spawn(command);
    pty.expect("What manner o' environment?");
    pty.expect("  1) Windows program, through Wine or Proton");
    pty.expect("  2) Native Linux program, no Wine needed");
    pty.expect("Hit Enter to take 1, or pick a number. Esc or Ctrl+C to abandon ship.");
    pty.expect("Yer pick: ");
    pty.send("");
    pty.expect("Start from a template, or not?");
    pty.expect("  1) None, I'll pick each settin' meself");
    pty.expect("Esc to turn back, Ctrl+C to abandon ship.");
    pty.expect("Which template [1]: ");
    pty.send("1");
    pty.expect(
        "Ye'll use it in commands like `wineo start <name>`, and it names the prefix folder.",
    );
    pty.expect("Name it: ");
    pty.send("game");
    pty.expect("Where the prefix goes [");
    pty.send("");
    pty.expect("Settin's for game:");
    pty.expect("  template  nary a one");
    pty.expect("  1) Sail with these");
    pty.expect("Esc to turn back, Ctrl+C to abandon ship.");
    pty.expect("Yer pick [1]: ");
    pty.send("1");
    pty.expect("How does game come by its program?");
    pty.expect("  3) Naught fer now");
    pty.expect("Yer pick [1]: ");
    pty.send("3");
    pty.expect("mark ye: run `wineo art key` so ye can fetch art from SteamGridDB");
    pty.expect("Ready to build game:");
    pty.expect("  template  nary a one");
    pty.expect("  program   nary a one for now");
    pty.expect("  art       nary a one");
    pty.expect("Esc to turn back, Ctrl+C to abandon ship.");
    pty.expect("Build it? [A/n]: ");
    pty
}

fn registered(f: &Fixture, name: &str) -> bool {
    f.config_dir()
        .join(format!("environments/{name}.toml"))
        .exists()
}

#[test]
fn guided_new_asks_its_questions_in_pirate_english_and_takes_aye() {
    let f = Fixture::new();
    let mut pty = new_to_review(&f);
    pty.send("aye");
    pty.expect("Built game.");
    pty.expect("Add a target later thus: wineo setup game");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(registered(&f, "game"));
    // Nothing a person reads in the flow was left in English.
    for english in [
        "Esc to go back",
        "Ctrl+C to cancel",
        "Choice",
        "Create it?",
        "[Y/n]",
    ] {
        assert!(!output.contains(english), "{english} in {output}");
    }
}

#[test]
fn nay_declines_the_guided_new_review_in_pirate_english() {
    let f = Fixture::new();
    let mut pty = new_to_review(&f);
    pty.send("nay");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Belayed. Nothin' was built."), "{output}");
    assert!(!registered(&f, "game"));
}

fn write_language(dir: &std::path::Path, tag: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("library.toml"),
        format!("[appearance]\nlanguage = \"{tag}\"\n"),
    )
    .unwrap();
}

/// `wineo rm --help`'s own words in Pirate English, and what stays English:
/// clap's words, flag and value names.
fn assert_pirate_rm_help(text: &str) {
    for pirate in [
        "Cast off an environment",
        "Toss the Wine prefix an' snapshots in the trash too",
        "Keep config an' prefixes in DIR 'stead of the standard ports",
    ] {
        assert!(text.contains(pirate), "{pirate} in {text}");
    }
    for english in [
        "Usage: wineo rm [OPTIONS] <NAME>",
        "Options:",
        "--include-prefix",
        "--portable <DIR>",
        "Print help",
    ] {
        assert!(text.contains(english), "{english} in {text}");
    }
    assert!(!text.contains("Remove an environment"), "{text}");
}

#[test]
fn help_speaks_the_settings_language_and_keeps_clap_words_english() {
    let f = Fixture::new();
    write_language(&f.config_dir(), "en-x-pirate");
    for flag in ["--help", "-h"] {
        let result = run(unpinned(&f), &["rm", flag]);
        assert_success(&result);
        assert_pirate_rm_help(&stdout(&result));
    }

    let result = run(unpinned(&f), &["--help"]);
    assert_success(&result);
    let text = stdout(&result);
    assert!(
        text.starts_with("Keep yer Wine environments shipshape\n"),
        "{text}"
    );
    assert!(text.contains("Commands:"), "{text}");
    assert!(
        text.contains("Cast off an environment [alias: remove]"),
        "{text}"
    );

    // clap's errors stay English, help or not.
    let result = run(unpinned(&f), &["rm", "--no-such-flag"]);
    assert_eq!(result.status.code(), Some(2));
    let text = stderr(&result);
    assert!(
        text.starts_with("error: unexpected argument '--no-such-flag' found"),
        "{text}"
    );
    assert!(
        text.contains("For more information, try '--help'."),
        "{text}"
    );
}

#[test]
fn a_nested_commands_flag_speaks_pirate_english_and_its_values_stay_english() {
    let f = Fixture::new();
    let result = run(pirate(&f), &["snapshot", "restore", "--help"]);
    assert_success(&result);
    let text = stdout(&result);
    assert!(
        text.starts_with("Bring back the tucked-away prefix an' config\n"),
        "{text}"
    );
    assert!(
        text.contains("Take the restore ye looked over without a terminal at the helm askin'"),
        "{text}"
    );

    let result = run(pirate(&f), &["import", "gog", "--help"]);
    assert_success(&result);
    let text = stdout(&result);
    assert!(
        text.contains(
            "With --game, galaxy or installer; Galaxy's builds when GOG has 'em for a Windows game"
        ),
        "{text}"
    );
    // A value's help is clap's PossibleValue, which stays English.
    assert!(
        text.contains("- galaxy:    Galaxy's builds, file by file"),
        "{text}"
    );
    assert!(text.contains("[possible values: linux, windows]"), "{text}");
}

#[test]
fn help_speaks_the_portable_folders_language_however_it_is_named() {
    let f = Fixture::new();
    let dir = f.root.path().join("usb");
    write_language(&dir.join("config"), "en-x-pirate");
    let dir_text = dir.to_str().unwrap();
    let flag_value = format!("--portable={dir_text}");
    for args in [
        vec!["--portable", dir_text, "rm", "--help"],
        vec!["rm", "--portable", dir_text, "--help"],
        vec!["rm", flag_value.as_str(), "-h"],
    ] {
        let result = run(unpinned(&f), &args);
        assert_success(&result);
        assert_pirate_rm_help(&stdout(&result));
    }
    let mut command = unpinned(&f);
    command.env("WINEO_PORTABLE_DIR", &dir);
    let result = run(command, &["rm", "--help"]);
    assert_success(&result);
    assert_pirate_rm_help(&stdout(&result));

    // The host has no setting, so its help is English.
    let result = run(unpinned(&f), &["rm", "--help"]);
    assert_success(&result);
    assert!(
        stdout(&result).starts_with("Remove an environment\n"),
        "{}",
        stdout(&result)
    );
}

#[test]
fn a_portable_folder_without_a_setting_keeps_help_off_the_hosts_language() {
    let f = Fixture::new();
    write_language(&f.config_dir(), "en-x-pirate");
    let dir = f.root.path().join("usb");
    fs::create_dir_all(&dir).unwrap();
    let mut command = unpinned(&f);
    command.arg("--portable").arg(&dir);
    let result = run(command, &["rm", "--help"]);
    assert_success(&result);
    assert!(
        stdout(&result).starts_with("Remove an environment\n"),
        "{}",
        stdout(&result)
    );
    // `--portable` after `--` belongs to the program, so the host's setting
    // still applies.
    let result = run(
        unpinned(&f),
        &["exec", "--help", "--", "--portable", dir.to_str().unwrap()],
    );
    assert_success(&result);
    assert!(
        stdout(&result).starts_with("Run some other program inside an environment\n"),
        "{}",
        stdout(&result)
    );
}

#[test]
fn a_portable_flag_handed_to_a_program_leaves_the_hosts_language() {
    let f = Fixture::new();
    write_language(&f.config_dir(), "en-x-pirate");
    let dir = f.root.path().join("usb");
    fs::create_dir_all(&dir).unwrap();
    // The scan takes `--portable` for wineo's, but clap hands it to
    // winetricks, so the run goes back to the host's language once parsed.
    let result = run(
        unpinned(&f),
        &["winetricks", "missing", "--portable", dir.to_str().unwrap()],
    );
    assert!(!result.status.success());
    let text = stderr(&result);
    assert!(text.starts_with("blunder: "), "{text}");
}

/// A Pirate host library, with no `WINEO_LANGUAGE` to override it.
fn pirate_host(f: &Fixture) -> Command {
    write_language(&f.config_dir(), "en-x-pirate");
    unpinned(f)
}

#[test]
fn completion_scripts_and_man_pages_stay_english_under_a_pirate_setting() {
    let f = Fixture::new();
    // bash, zsh, and fish scripts only hook up dynamic completion; the
    // static ones carry each command's help.
    for shell in ["elvish", "powershell"] {
        let result = run(pirate_host(&f), &["completions", shell]);
        assert_success(&result);
        let text = stdout(&result);
        assert!(text.contains("Remove an environment"), "{shell}: {text}");
        assert!(!text.contains("Cast off an environment"), "{shell}: {text}");
    }

    let mut command = pirate_host(&f);
    command.env("COMPLETE", "fish").args(["--", "wineo", "rm"]);
    let result = command.output().unwrap();
    assert_success(&result);
    assert_eq!(stdout(&result), "rm\tRemove an environment\n");

    let dir = f.root.path().join("man");
    let result = run(pirate_host(&f), &["manpages", dir.to_str().unwrap()]);
    assert_success(&result);
    let page = fs::read_to_string(dir.join("wineo-rm.1")).unwrap();
    assert!(page.contains("Remove an environment"), "{page}");
    assert!(!page.contains("Cast off"), "{page}");
}

#[test]
fn the_help_command_and_a_missing_subcommands_help_speak_pirate_english() {
    let f = Fixture::new();
    let result = run(pirate_host(&f), &["help", "rm"]);
    assert_success(&result);
    assert_pirate_rm_help(&stdout(&result));

    let result = run(pirate_host(&f), &["snapshot"]);
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(stdout(&result), "");
    let text = stderr(&result);
    assert!(
        text.starts_with("Tuck away a local snapshot of an environment, or bring one back\n"),
        "{text}"
    );
    assert!(
        text.contains("Usage: wineo snapshot [OPTIONS] <COMMAND>"),
        "{text}"
    );
    assert!(
        text.contains("  remove   Cast off a snapshot by name [alias: rm]"),
        "{text}"
    );
}

#[test]
fn y_and_n_answer_in_engwish() {
    for (answer, kept) in [("y", false), ("yes", false), ("n", true), ("no", true)] {
        let f = Fixture::new();
        f.install_runner("wine-tkg");
        let mut command = unpinned(&f);
        command
            .env("WINEO_LANGUAGE", "en-x-engwish")
            .args(["runners", "remove", "wine-tkg"]);
        let mut pty = Pty::spawn(command);
        pty.expect(")? [y/N]: ");
        pty.send(answer);
        let (status, output) = pty.finish();
        assert_eq!(status.success(), !kept, "{answer}: {output}");
        assert_eq!(runner_kept(&f), kept, "{answer}: {output}");
    }
}

#[test]
fn help_speaks_engwish() {
    let f = Fixture::new();
    write_language(&f.config_dir(), "en-x-engwish");
    let result = run(unpinned(&f), &["help", "rm"]);
    assert_success(&result);
    common::pseudo::register();
    let about = wineo_l10n::message_in(
        wineo_l10n::find("en-x-engwish").unwrap(),
        "help-rm",
        &wineo_l10n::FluentArgs::new(),
    )
    .unwrap();
    let text = stdout(&result);
    assert!(text.contains(&about), "{about}: {text}");
    assert!(!text.contains("Remove an environment"), "{text}");
}

/// Every shipped language, and the one only the tests have, which writes
/// `1,5`.
const TAGS: [&str; 6] = [
    "en-US",
    "en-GB",
    "en-x-pirate",
    "en-x-bard",
    "en-x-engwish",
    "qaa",
];

#[test]
fn a_size_is_written_as_the_language_writes_it() {
    for tag in TAGS {
        let f = Fixture::new();
        // The fixture's own follows the latest DXVK, which would refuse.
        f.write_template("gaming", "schema_version = 1\ngamemode = true\n");
        f.install_build("dxvk", "2.0", &["x64", "x32"]);
        let big = f.data_dir().join("dxvk/2.0/x64/big");
        fs::write(big, vec![0; 3 * 1024 * 1024 / 2]).unwrap();
        let mut command = f.wineo();
        command.env("WINEO_LANGUAGE", tag);
        let result = run(command, &["dxvk", "remove", "2.0", "--yes"]);
        assert_success(&result);
        let size = if tag == "qaa" { "1,5 MiB" } else { "1.5 MiB" };
        assert!(stdout(&result).contains(size), "{tag}: {}", stdout(&result));
    }
}

#[test]
fn json_is_the_same_in_every_language() {
    let f = Fixture::new();
    assert_success(&f.run(&["new", "-n", "app"]));
    fs::write(
        f.config_dir().join("environments/broken.toml"),
        "nope = 1\n",
    )
    .unwrap();
    for args in [
        &["list", "--json"][..],
        &["status", "--json"],
        &["validate", "--json"],
        &["stats", "--json"],
    ] {
        let said = |tag: &str| {
            let mut command = f.wineo();
            command.env("WINEO_LANGUAGE", tag);
            stdout(&run(command, args))
        };
        let english = said("en-US");
        assert!(english.starts_with(['{', '[']), "{args:?}: {english}");
        for tag in TAGS {
            assert_eq!(said(tag), english, "{tag} {args:?}");
        }
    }
}
