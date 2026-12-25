//! A slice of the terminal under the pseudo-locale, one test per kind of
//! output: tables, summaries and plurals, warnings and errors around core's
//! text, a dry run, the setting, a guided flow, and `--help`. Every human
//! line must come out bracketed, so none skipped the catalogs, and `--json`
//! must not change at all.

use crate::common;

use std::process::{Command, Output};

use common::pseudo::{Sweep, core_composed, pseudo, shown};
use common::pty::Pty;
use common::{Fixture, assert_success, stderr, stdout};

fn run(mut command: Command, args: &[&str]) -> Output {
    command.args(args).output().expect("wineo should start")
}

/// Both streams of `args` under the pseudo-locale, each noted as a place.
fn look(sweep: &mut Sweep, f: &Fixture, args: &[&str], data: &[&str]) -> Output {
    look_with_core(sweep, f, args, data, &[])
}

/// `look`, letting core's values through for this one command.
fn look_with_core(
    sweep: &mut Sweep,
    f: &Fixture,
    args: &[&str],
    data: &[&str],
    core: &[String],
) -> Output {
    let output = run(pseudo(f), args);
    let place = args.join(" ");
    sweep.look_with_core(&format!("{place} (stdout)"), &stdout(&output), data, core);
    sweep.look_with_core(&format!("{place} (stderr)"), &stderr(&output), data, core);
    output
}

/// Names no catalog holds, so the fixture's data can't excuse a leaked
/// English word.
const ENVIRONMENTS: [&str; 2] = ["ystrad", "qorvel"];
const TARGET: &str = "zembla";
const TAG: &str = "krelt";
const NEW: &str = "vossk";

/// Two environments, one with a target and two hours of play, and a
/// downloaded runner.
fn library() -> Fixture {
    let f = Fixture::new();
    f.environment(
        ENVIRONMENTS[0],
        &format!("[targets.{TARGET}]\nexe = \"{TARGET}.exe\"\n"),
    );
    f.environment(ENVIRONMENTS[1], "");
    f.install_runner("wine-tkg");
    f.write_stats_log(
        ENVIRONMENTS[0],
        &format!(
            "{{\"target\":\"{TARGET}\",\"started_at\":\"2026-09-04T18:00:00Z\",\"ended_at\":\"2026-09-04T20:00:00Z\",\"seconds\":7200,\"end\":\"exited\"}}\n"
        ),
    );
    f
}

/// What the fixture supplies that shows as typed: names, the runners, the
/// fake wine's version, and paths under the fixture.
fn data(f: &Fixture) -> Vec<String> {
    let mut data: Vec<String> = [ENVIRONMENTS[0], ENVIRONMENTS[1], TARGET, TAG, NEW]
        .into_iter()
        .map(str::to_owned)
        .collect();
    data.push(format!("{TARGET}.exe"));
    // Runner names, and what `runners` says installed one.
    for name in ["wine", "wine-tkg", "wine-fake", "wineo", "win64"] {
        data.push(name.to_owned());
    }
    data.push(f.root.path().display().to_string());
    data
}

fn borrowed(data: &[String]) -> Vec<&str> {
    data.iter().map(String::as_str).collect()
}

/// `library` with a config core can't read.
fn broken_library() -> Fixture {
    let f = library();
    std::fs::write(
        f.config_dir().join(format!("environments/{NEW}.toml")),
        "prefix = 3\n",
    )
    .unwrap();
    f
}

#[test]
fn tables_summaries_and_plurals_are_bracketed() {
    let f = library();
    let mut data = data(&f);
    let mut sweep = Sweep::default();
    // Runner aliases are names, and one nothing installed answers shows
    // core's reason in its row.
    let paths = f.paths();
    let runners = wineo_core::runners::Runners::new(&paths, &Default::default()).unwrap();
    let listing = runners.list().unwrap();
    let mut unavailable = Vec::new();
    for candidate in runners.candidates(&listing) {
        data.push(candidate.name);
        if let Err(error) = candidate.runner {
            unavailable.push(error.to_string());
        }
    }
    let unavailable = core_composed(unavailable);
    let data = borrowed(&data);
    for args in [
        &["list"][..],
        &["list", "-v"],
        &["status"],
        &["stats"],
        &["validate"],
        &["tag", "add", TAG, ENVIRONMENTS[0], ENVIRONMENTS[1]],
        &["status", ENVIRONMENTS[0]],
    ] {
        assert_success(&look(&mut sweep, &f, args, &data));
    }
    assert_success(&look_with_core(
        &mut sweep,
        &f,
        &["runners"],
        &data,
        &unavailable,
    ));
    assert_success(&look(&mut sweep, &f, &["start", ENVIRONMENTS[0]], &data));
    for args in [&["status"][..], &["list"], &["status", ENVIRONMENTS[0]]] {
        assert_success(&look(&mut sweep, &f, args, &data));
    }
    assert_success(&look(&mut sweep, &f, &["stop", ENVIRONMENTS[0]], &data));
    sweep.done();
}

#[test]
fn warnings_and_errors_around_cores_text_are_bracketed() {
    let f = broken_library();
    let data = data(&f);
    let data = borrowed(&data);
    let mut sweep = Sweep::default();
    // The broken config's finding is core's, bracketed like the rest, around
    // what the TOML parser says word for word. This process may find more, like
    // no wine on its PATH, where the fixture's has a fake one.
    let report = wineo_core::validate::check_all(&f.paths()).unwrap();
    let findings: Vec<String> = report
        .problems
        .iter()
        .filter_map(|problem| {
            let finding = problem.message.to_string();
            let (_, parser) = finding.split_once(".toml: ")?;
            Some(parser.to_owned())
        })
        .collect();
    assert_eq!(findings.len(), 1, "{findings:?}");
    let findings = core_composed(findings);
    let unknown =
        core_composed([
            wineo_core::error::Error::UnknownEnvironment("missing".to_owned()).to_string(),
        ]);

    let failed = look_with_core(&mut sweep, &f, &["validate"], &data, &findings);
    assert_eq!(failed.status.code(), Some(1));
    // A deprecation warning, then core's error behind the error prefix.
    let failed = look_with_core(
        &mut sweep,
        &f,
        &["rm", "missing", "--delete-prefix"],
        &data,
        &unknown,
    );
    assert!(!failed.status.success());
    assert!(stderr(&failed).lines().count() >= 2, "{}", stderr(&failed));
    let failed = look_with_core(&mut sweep, &f, &["start", "missing"], &data, &unknown);
    assert!(!failed.status.success());
    // The terminal's own error, with commands in its hint.
    let failed = look(&mut sweep, &f, &["setup", ENVIRONMENTS[0]], &data);
    assert!(!failed.status.success());
    sweep.done();
}

#[test]
fn a_dry_run_is_bracketed() {
    let f = library();
    let data = data(&f);
    let data = borrowed(&data);
    let mut sweep = Sweep::default();
    assert_success(&look(
        &mut sweep,
        &f,
        &["new", "-n", NEW, "--dry-run"],
        &data,
    ));
    sweep.done();
}

#[test]
fn set_global_language_is_bracketed_and_the_setting_picks_the_pseudo_locale() {
    let f = library();
    let data = data(&f);
    let mut data = borrowed(&data);
    data.extend(["de", "log_limit_mb"]);
    let mut sweep = Sweep::default();
    // A tag with no catalog warns; unsetting what isn't set says so.
    assert_success(&look(
        &mut sweep,
        &f,
        &["set", "--global", "language=de"],
        &data,
    ));
    assert_success(&look(
        &mut sweep,
        &f,
        &["set", "--global", "--unset", "log_limit_mb"],
        &data,
    ));
    assert_success(&look(
        &mut sweep,
        &f,
        &["set", "--global", "language=en-x-pseudo"],
        &data,
    ));
    // The setting alone now picks the pseudo-locale.
    let mut command = pseudo(&f);
    command.env_remove("WINEO_LANGUAGE");
    let output = run(command, &["list"]);
    assert_success(&output);
    assert!(stdout(&output).contains('['), "{}", stdout(&output));
    sweep.look("list under the setting", &stdout(&output), &data);
    sweep.done();
}

#[test]
fn a_guided_flow_and_its_review_are_bracketed() {
    let f = Fixture::new();
    let mut command = pseudo(&f);
    command.arg("new");
    let mut pty = Pty::spawn(command);
    pty.expect(&shown(|| wineo_l10n::tr!("wizard-kind-question")));
    pty.send("");
    pty.expect(&shown(|| wineo_l10n::tr!("wizard-template-question")));
    pty.send("1");
    pty.expect(&shown(|| wineo_l10n::tr!("wizard-name-label")));
    pty.send(NEW);
    pty.expect(&shown(|| wineo_l10n::tr!("wizard-location-label")));
    pty.send("");
    pty.expect(&shown(|| {
        wineo_l10n::tr!("wizard-settings-title", name = NEW)
    }));
    pty.send("1");
    pty.expect(&shown(|| {
        wineo_l10n::tr!("wizard-how-question", name = NEW)
    }));
    pty.send("3");
    pty.expect(&shown(|| {
        wineo_l10n::tr!("wizard-review-title", name = NEW)
    }));
    pty.expect(&shown(|| wineo_l10n::tr!("wizard-create-it")));
    // The answer words stay English under the pseudo-locale.
    pty.send("n");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    let mut data = data(&f);
    // The built-in template's name, and the component builds it sets as
    // its config writes them.
    data.extend(["gaming", "DXVK latest", "vkd3d-proton latest"].map(str::to_owned));
    let mut sweep = Sweep::default();
    sweep.look("guided new", output.raw(), &borrowed(&data));
    sweep.done();
}

#[test]
fn help_for_a_command_and_a_nested_commands_flag_is_bracketed() {
    let f = Fixture::new();
    let mut sweep = Sweep::default();
    for args in [
        &["--help"][..],
        &["rm", "--help"],
        &["rm", "-h"],
        &["set", "--help"],
        &["snapshot", "restore", "--help"],
        &["help", "snapshot", "restore"],
    ] {
        let output = run(pseudo(&f), args);
        assert_success(&output);
        sweep.help(&args.join(" "), &stdout(&output));
    }
    sweep.done();
}

#[test]
fn json_is_the_same_under_the_pseudo_locale() {
    let f = broken_library();
    for args in [
        &["list", "--json"][..],
        &["status", "--json"],
        &["status", ENVIRONMENTS[0], "--json"],
        &["stats", "--json"],
        &["validate", "--json"],
    ] {
        let english = run(f.wineo(), args);
        let pseudo = run(pseudo(&f), args);
        assert!(stdout(&english).starts_with(['{', '[']), "{args:?}");
        assert_eq!(stdout(&pseudo), stdout(&english), "{args:?}");
        assert_eq!(pseudo.status.code(), english.status.code(), "{args:?}");
    }
}

/// The check itself: words outside brackets count unless they're data, a
/// flag, a path, or core's value as a whole cell.
#[test]
fn only_words_outside_brackets_data_and_cores_cells_pass() {
    let core = "no compatible stable release is installed";
    let mut sweep = Sweep::default();
    let allowed = core_composed([core.to_owned()]);
    let clean = [
        "[Ŀîšţ éñṽîŕöñɱéñţš~~]".to_owned(),
        "ystrad  [îñåçţîṽé~~]  /tmp/ystrad".to_owned(),
        "  -v, --verbose  [Šĥöŵ~]".to_owned(),
        "  <NAME>  [Ñåɱé~]".to_owned(),
        format!("GE-Proton-Latest  [åļîåš]  {core}"),
        shown(|| wineo_l10n::tr!("error-line", message = core)),
        "[Ŵåŕñîñĝ: [ñéšţéð~]~~]".to_owned(),
        "  3) 42".to_owned(),
    ];
    sweep.look_with_core(
        "clean",
        &clean.join("\n"),
        &["ystrad", "GE-Proton-Latest"],
        &allowed,
    );
    assert_eq!(sweep.misses(), &[] as &[String]);
    let leaks = [
        "Saved: [Ŀöåð~]".to_owned(),
        "[Ŝåṽé~] Cancel".to_owned(),
        "ystrads".to_owned(),
        format!("{core}, matey"),
        format!("Unpacked {core}"),
        shown(|| wineo_l10n::tr!("error-line", message = "wineo setup needs a terminal")),
    ];
    for leak in &leaks {
        let mut sweep = Sweep::default();
        sweep.look_with_core("leak", leak, &["ystrad"], &allowed);
        assert_eq!(sweep.misses().len(), 1, "{leak:?}");
    }
}

#[test]
#[should_panic(expected = "the terminal's own en-US message")]
fn a_core_composed_value_cant_be_a_terminal_message() {
    core_composed([common::pseudo::english(|| wineo_l10n::tr!("new-dry-done"))]);
}

/// Help's own excuses: clap's words, a Commands row's name, and the command
/// path on the Usage line, and nothing past them.
#[test]
fn help_excuses_only_clap_words_command_names_and_the_usage_path() {
    let clean = "[Ŕéɱöṽé~]\n\nUsage: wineo snapshot restore [OPTIONS] <ENV> <LABEL>\n\nCommands:\n  rm    [Ŕéɱöṽé~]\n        [ɱöŕé~]\n  help  Print this message or the help of the given subcommand(s)\n\nArguments:\n  <ENV[.TARGET]>  [Éñṽ~]\n  <KEY=VALUE>  [Ŝéţ~]\n\nOptions:\n  -h, --help  Print help\n";
    let mut sweep = Sweep::default();
    sweep.help("clean", clean);
    assert_eq!(sweep.misses(), &[] as &[String]);
    for leak in [
        "Commands:\n  rm  Remove an environment\n",
        "Usage: wineo Rm <NAME>\n",
        "Usage: wineo snapshot restore <ENV>\n\nArguments:\n  <ENV>  restore\n",
        "Commands:\n  rm    [Ŕéɱöṽé~]\n        and more English\n",
        // Two spaces inside a wrapped row don't make its first word a name.
        "Commands:\n  rm    [Ŕéɱöṽé~]\n        leaked  [ɱöŕé~]\n",
        // Only clap's uppercase value names pass, not a leaked word in angle brackets.
        "Arguments:\n  <unknown>  [Éñṽ~]\n",
        "Arguments:\n  <Key=Value>\n",
    ] {
        let mut sweep = Sweep::default();
        sweep.help("leak", leak);
        assert_eq!(sweep.misses().len(), 1, "{leak:?}");
    }
}

/// A core-composed value excuses the call it was given for, and the same
/// text in another call is a miss.
#[test]
fn a_core_value_excuses_only_the_call_it_was_given_for() {
    let core = "no compatible stable release is installed";
    let allowed = core_composed([core.to_owned()]);
    let line = format!("GE-Proton-Latest  [åļîåš]  {core}");
    let mut sweep = Sweep::default();
    sweep.look_with_core("first", &line, &["GE-Proton-Latest"], &allowed);
    assert_eq!(sweep.misses(), &[] as &[String]);
    sweep.look("second", &line, &["GE-Proton-Latest"]);
    assert_eq!(sweep.misses().len(), 1, "{:?}", sweep.misses());
}

/// Core's error over several lines behind the error prefix passes as a
/// whole, and an English line inside it doesn't.
#[test]
fn a_multi_line_core_error_behind_the_prefix_passes_whole() {
    let core = "invalid config: parse error\n  |\ninvalid type: integer";
    let line = shown(|| wineo_l10n::tr!("error-line", message = core));
    assert!(line.lines().last().unwrap().ends_with("~]"), "{line:?}");
    let allowed = core_composed([core.to_owned()]);
    let mut sweep = Sweep::default();
    sweep.look_with_core("core", &line, &[], &allowed);
    assert_eq!(sweep.misses(), &[] as &[String]);

    let leaked = shown(|| {
        wineo_l10n::tr!(
            "error-line",
            message = "invalid config: parse error\n  |\nleaked words"
        )
    });
    let mut sweep = Sweep::default();
    sweep.look_with_core("leak", &leaked, &[], &allowed);
    assert_eq!(sweep.misses().len(), 2, "{:?}", sweep.misses());
}
