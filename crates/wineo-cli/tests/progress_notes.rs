//! `wineo progress`, `wineo notes` without the editor, `list --progress`, and
//! what `status` and `list` show of both.

use crate::common;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Output, Stdio};

use common::*;
use serde_json::json;

const NATIVE: &str = "kind = 'native'\n\n[targets.game]\nexe = '/bin/true'\n";
const BG3: &str = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"1086940\"\n";

fn write(f: &Fixture, name: &str, text: &str) {
    let path = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn library_file(f: &Fixture) -> PathBuf {
    f.config_dir().join("library.toml")
}

fn library(f: &Fixture) -> String {
    fs::read_to_string(library_file(f)).unwrap_or_default()
}

fn write_library(f: &Fixture, text: &str) {
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(library_file(f), text).unwrap();
}

fn games() -> Fixture {
    let f = Fixture::new();
    write(&f, "hades", NATIVE);
    write(&f, "celeste", NATIVE);
    f
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", stdout(output)))
}

fn failed(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{}", stderr(output));
    stderr(output)
}

fn with_stdin(f: &Fixture, args: &[&str], input: &str) -> Output {
    let mut child = f
        .wineo()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// What `notes show NAME --json` says the notes are.
fn shown(f: &Fixture, name: &str) -> serde_json::Value {
    let out = f.run(&["notes", "show", name, "--json"]);
    assert_success(&out);
    json(&out)["notes"].clone()
}

#[test]
fn progress_set_and_clear_report_each_environment() {
    let f = games();
    let out = f.run(&["progress", "set", "playing", "hades", "celeste"]);
    assert_success(&out);
    assert_eq!(
        stdout(&out),
        "Set progress for hades to playing\nSet progress for celeste to playing\n"
    );
    assert_eq!(stderr(&out), "");
    assert!(
        library(&f).contains("[environments.hades]\nprogress = \"playing\"\n"),
        "{}",
        library(&f)
    );

    let out = f.run(&["progress", "set", "on-hold", "hades", "celeste", "--json"]);
    assert_success(&out);
    assert_eq!(
        json(&out),
        json!({"progress": "on-hold", "changed": ["hades", "celeste"], "unchanged": [], "errors": []})
    );
    let out = f.run(&["progress", "set", "on-hold", "hades"]);
    assert_success(&out);
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out), "hades is already on-hold\n");

    let out = f.run(&["progress", "clear", "hades"]);
    assert_success(&out);
    assert_eq!(stdout(&out), "Cleared progress for hades\n");
    let out = f.run(&["progress", "clear", "hades", "celeste", "--json"]);
    assert_success(&out);
    assert_eq!(
        json(&out),
        json!({"progress": null, "changed": ["celeste"], "unchanged": ["hades"], "errors": []})
    );
    let out = f.run(&["progress", "clear", "hades"]);
    assert_success(&out);
    assert_eq!(stderr(&out), "hades has no progress\n");
    assert!(!library(&f).contains("progress"), "{}", library(&f));
}

#[test]
fn a_bad_progress_value_writes_nothing() {
    let f = games();
    for (value, said) in [
        (
            "finished",
            "unknown progress `finished`: use playing, on-hold",
        ),
        ("none", "use `wineo progress clear` instead"),
        ("Playing", "unknown progress `Playing`"),
    ] {
        let out = f.run(&["progress", "set", value, "hades", "--json"]);
        let err = failed(&out);
        assert!(err.contains(said), "{err}");
        assert_eq!(stdout(&out), "");
    }
    assert!(!library_file(&f).exists());
}

#[test]
fn each_environment_stands_alone() {
    let f = games();
    write(&f, "broken", "kind = 'native'\nnope = [\n");
    let names = ["hades", "missing", "../config", "celeste", "broken"];

    let mut args = vec!["progress", "set", "beaten"];
    args.extend(names);
    let out = f.run(&args);
    let err = failed(&out);
    // A broken config isn't read: progress lives in library.toml.
    assert_eq!(
        stdout(&out),
        "Set progress for hades to beaten\nSet progress for celeste to beaten\nSet progress for broken to beaten\n"
    );
    assert!(
        err.contains("error: environment `missing` does not exist"),
        "{err}"
    );
    assert!(err.contains("error: invalid name `../config`"), "{err}");

    args.push("--json");
    args[1] = "clear";
    args.remove(2);
    let out = f.run(&args);
    failed(&out);
    let found = json(&out);
    assert_eq!(found["changed"], json!(["hades", "celeste", "broken"]));
    assert_eq!(found["errors"][0]["name"], "missing");
    assert_eq!(found["errors"][1]["name"], "../config");
    assert_eq!(found["errors"].as_array().unwrap().len(), 2);

    write_library(
        &f,
        "[environments.hades]\nnotes = 'a'\n[environments.celeste]\nnotes = 'b'\n",
    );
    let mut args = vec!["notes", "clear"];
    args.extend(names);
    let out = f.run(&args);
    let err = failed(&out);
    assert_eq!(
        stdout(&out),
        "Cleared notes for hades\nCleared notes for celeste\n"
    );
    assert!(err.contains("broken has no notes"), "{err}");
    assert!(
        err.contains("error: environment `missing` does not exist"),
        "{err}"
    );
    args.push("--json");
    let out = f.run(&args);
    failed(&out);
    let found = json(&out);
    assert_eq!(found["changed"], json!([]));
    assert_eq!(found["unchanged"], json!(["hades", "celeste", "broken"]));
    assert_eq!(found["errors"].as_array().unwrap().len(), 2);
    assert_eq!(
        found.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["changed", "errors", "unchanged"]
    );
}

#[test]
fn a_path_for_a_name_never_reaches_the_file() {
    let f = games();
    // A key wineo never writes, so only the name check stands in the way.
    write_library(
        &f,
        "[environments.\"../config\"]\nnotes = 'secret'\nprogress = 'beaten'\n",
    );
    let before = library(&f);
    for args in [
        &["progress", "set", "playing", "../config"][..],
        &["progress", "clear", "../config"],
        &["notes", "show", "../config"],
        &["notes", "set", "../config", "x"],
        &["notes", "clear", "../config"],
    ] {
        let out = f.run(args);
        let err = failed(&out);
        assert!(err.contains("invalid name `../config`"), "{args:?}: {err}");
        assert!(!stdout(&out).contains("secret"), "{args:?}");
    }
    assert_eq!(library(&f), before);
}

#[test]
fn notes_set_show_and_clear() {
    let f = games();
    let out = f.run(&["notes", "show", "hades"]);
    assert_success(&out);
    assert_eq!(stdout(&out), "");
    let out = f.run(&["notes", "show", "hades", "--json"]);
    assert_eq!(json(&out), json!({"name": "hades", "notes": null}));

    let out = f.run(&["notes", "set", "hades", "Stuck on the third boss."]);
    assert_success(&out);
    assert_eq!(stdout(&out), "Saved notes for hades\n");
    let out = f.run(&["notes", "show", "hades"]);
    assert_eq!(stdout(&out), "Stuck on the third boss.\n");

    // Standard input, cleaned as it's stored, one line in the file.
    let out = with_stdin(
        &f,
        &["notes", "set", "hades", "-", "--json"],
        "\r\nfirst\r\n\tsecond \"quoted\"\n\n",
    );
    assert_success(&out);
    assert_eq!(
        json(&out),
        json!({"name": "hades", "notes": "first\n\tsecond \"quoted\"", "changed": true})
    );
    assert!(
        library(&f).contains("notes = \"first\\n\\tsecond \\\"quoted\\\"\"\n"),
        "{}",
        library(&f)
    );
    let out = f.run(&["notes", "show", "hades"]);
    assert_eq!(stdout(&out), "first\n\tsecond \"quoted\"\n");

    // The same notes again are unchanged, and always written over otherwise.
    let out = f.run(&["notes", "set", "hades", "first\n\tsecond \"quoted\"\n"]);
    assert_success(&out);
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out), "The notes for hades are unchanged\n");
    let out = f.run(&["notes", "set", "hades", "--", "-dash first"]);
    assert_success(&out);
    assert_eq!(shown(&f, "hades"), "-dash first");

    // Empty text clears.
    let out = f.run(&["notes", "set", "hades", ""]);
    assert_success(&out);
    assert_eq!(stdout(&out), "Cleared notes for hades\n");
    assert!(!library(&f).contains("notes"));
    let out = f.run(&["notes", "set", "hades", " \n", "--json"]);
    assert_eq!(
        json(&out),
        json!({"name": "hades", "notes": null, "changed": false})
    );

    f.run(&["notes", "set", "hades", "a"]);
    f.run(&["notes", "set", "celeste", "b"]);
    let out = f.run(&["notes", "clear", "hades", "celeste", "--json"]);
    assert_success(&out);
    assert_eq!(
        json(&out),
        json!({"changed": ["hades", "celeste"], "unchanged": [], "errors": []})
    );
    let out = f.run(&["notes", "clear", "hades"]);
    assert_success(&out);
    assert_eq!(stderr(&out), "hades has no notes\n");
}

#[test]
fn notes_over_the_limit_are_refused_whole() {
    let f = games();
    f.run(&["notes", "set", "hades", "kept"]);
    let long = "x".repeat(4001);
    let out = f.run(&["notes", "set", "hades", &long]);
    let err = failed(&out);
    assert!(
        err.contains("Notes can be at most 4,000 characters long, and these are 4,001."),
        "{err}"
    );
    assert_eq!(shown(&f, "hades"), "kept");
    // Blank lines at the ends don't count.
    let fits = format!("\n\n{}\n\n", "x".repeat(4000));
    assert_success(&f.run(&["notes", "set", "hades", &fits]));
}

#[test]
fn show_and_clear_take_a_stray_entry_and_nothing_else_does() {
    let f = games();
    write_library(
        &f,
        "[environments.gone]\nadded = 2026-11-02T18:04:11Z\nfavorite = true\nnotes = \"one\\ntwo\"\nprogress = \"beaten\"\n",
    );
    let out = f.run(&["notes", "show", "gone"]);
    assert_success(&out);
    assert_eq!(stdout(&out), "one\ntwo\n");
    let out = f.run(&["notes", "show", "gone", "--json"]);
    assert_eq!(json(&out), json!({"name": "gone", "notes": "one\ntwo"}));

    for args in [
        &["notes", "set", "gone", "x"][..],
        &["progress", "set", "playing", "gone"],
        &["progress", "clear", "gone"],
        &["notes", "show", "never"],
        &["notes", "clear", "never"],
    ] {
        let err = failed(&f.run(args));
        assert!(err.contains("does not exist"), "{args:?}: {err}");
    }
    let out = f.run(&["notes", "clear", "gone", "--json"]);
    assert_success(&out);
    assert_eq!(
        json(&out),
        json!({"changed": ["gone"], "unchanged": [], "errors": []})
    );
    // Only the notes go; the rest of the entry is the stray fix's to remove.
    assert_eq!(
        library(&f),
        "schema_version = 1\n[environments.gone]\nadded = 2026-11-02T18:04:11Z\nfavorite = true\nprogress = \"beaten\"\n"
    );
    let out = f.run(&["notes", "clear", "gone"]);
    assert_success(&out);
    assert_eq!(stderr(&out), "gone has no notes\n");
}

#[test]
fn a_stray_entry_with_a_pending_trash_entry_is_refused() {
    let f = games();
    let removed = f.run(&["rm", "hades"]);
    assert_success(&removed);
    let paths = f.paths();
    let manifest = paths
        .trash_dir()
        .join(trash_id(&removed))
        .join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        text.replace("phase = \"trashed\"", "phase = \"removing\""),
    )
    .unwrap();
    let pending = wineo_core::environment::Environment::ensure_exists(&paths, "hades")
        .unwrap_err()
        .to_string();
    assert!(!pending.contains("does not exist"), "{pending}");
    write_library(&f, "[environments.hades]\nnotes = 'mine'\n");
    for args in [
        &["notes", "show", "hades"][..],
        &["notes", "clear", "hades"],
        &["notes", "set", "hades", "x"],
        &["progress", "set", "playing", "hades"],
    ] {
        let out = f.run(args);
        let err = failed(&out);
        assert!(err.contains(&pending), "{args:?}: {err}");
        assert_eq!(stdout(&out), "", "{args:?}");
    }
    assert_eq!(library(&f), "[environments.hades]\nnotes = 'mine'\n");
}

#[test]
fn an_unreadable_library_fails_what_needs_it_and_warns_elsewhere() {
    let f = games();
    let broken = "[environments.hades]\nnotes = \n";
    write_library(&f, broken);
    let problem = "library.toml can't be read (line 2: ";
    for args in [
        &["progress", "set", "playing", "hades"][..],
        &["progress", "clear", "hades", "--json"],
        &["notes", "show", "hades"],
        &["notes", "set", "hades", "x", "--json"],
        &["notes", "clear", "hades"],
        &["list", "--progress", "playing"],
        &["list", "--progress", "none", "--json"],
    ] {
        let out = f.run(args);
        let err = failed(&out);
        assert!(
            err.contains(&format!("error: {problem}")),
            "{args:?}: {err}"
        );
        assert_eq!(stdout(&out), "", "{args:?}");
    }
    assert_eq!(library(&f), broken);

    let warning = format!("warning: {problem}");
    let out = f.run(&["list", "--json"]);
    assert_success(&out);
    let err = stderr(&out);
    assert!(
        err.starts_with(&warning) && err.lines().count() == 1,
        "{err}"
    );
    let found = json(&out);
    assert_eq!(found["environments"][0]["progress"], json!(null));
    assert_eq!(found["environments"].as_array().unwrap().len(), 2);
    let out = f.run(&["list"]);
    assert_success(&out);
    assert!(stderr(&out).starts_with(&warning));

    let out = f.run(&["status", "hades", "--json"]);
    assert_success(&out);
    let err = stderr(&out);
    assert!(
        err.starts_with(&warning) && err.lines().count() == 1,
        "{err}"
    );
    let found = json(&out);
    assert_eq!(found["progress"], json!(null));
    assert_eq!(found["notes"], json!(null));
    let out = f.run(&["status", "hades"]);
    assert_success(&out);
    assert!(stderr(&out).starts_with(&warning));
    let out = f.run(&["status", "--json"]);
    assert_success(&out);
    assert!(stderr(&out).starts_with(&warning));
}

#[test]
fn list_progress_matches_any_value_given_and_none() {
    let f = games();
    write(&f, "cabin", NATIVE);
    write(&f, "dome", NATIVE);
    write(&f, "broken", "kind = 'native'\nnope = [\n");
    f.run(&["progress", "set", "playing", "hades"]);
    f.run(&["progress", "set", "on-hold", "celeste"]);
    f.run(&["progress", "set", "beaten", "cabin", "broken"]);
    let names = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["list", "--json"];
        all.extend(args);
        let out = f.run(&all);
        assert_success(&out);
        json(&out)["environments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|environment| environment["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names(&["--progress", "playing"]), ["hades"]);
    assert_eq!(
        names(&["--progress", "playing", "--progress", "on-hold"]),
        ["celeste", "hades"]
    );
    assert_eq!(names(&["--progress", "none"]), ["dome"]);
    assert_eq!(
        names(&["--progress", "none", "--progress", "beaten"]),
        ["broken", "cabin", "dome"]
    );
    assert_eq!(names(&["--progress", "completed"]), Vec::<String>::new());

    let out = f.run(&["list", "--json"]);
    let found = json(&out);
    let hades = found["environments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|environment| environment["name"] == "hades")
        .unwrap();
    assert_eq!(hades["progress"], "playing");
    assert!(hades.get("notes").is_none(), "{hades}");

    let out = f.run(&["list", "--progress", "completed"]);
    assert_success(&out);
    assert_eq!(stderr(&out), "No environments with progress completed.\n");
    assert!(stdout(&out).is_empty(), "{}", stdout(&out));
    let out = f.run(&["list", "--progress", "playing"]);
    assert!(stdout(&out).starts_with("hades "), "{}", stdout(&out));

    let err = failed(&f.run(&["list", "--progress", "done"]));
    assert!(
        err.contains("unknown progress `done`: use playing, on-hold, plan-to-play, beaten, completed, abandoned, or none"),
        "{err}"
    );
}

#[test]
fn status_shows_progress_and_the_first_line_of_the_notes() {
    let f = games();
    let out = f.run(&["status", "hades"]);
    assert_success(&out);
    assert!(!stdout(&out).contains("progress"), "{}", stdout(&out));
    assert!(!stdout(&out).contains("notes"), "{}", stdout(&out));

    f.run(&["progress", "set", "plan-to-play", "hades"]);
    let first = "a".repeat(61);
    f.run(&["notes", "set", "hades", &format!("{first}\n\nthird")]);
    let out = f.run(&["status", "hades"]);
    assert_success(&out);
    let text = stdout(&out);
    assert!(text.contains("\n  progress    plan-to-play\n"), "{text}");
    assert!(
        text.contains(&format!(
            "\n  notes       {}... (2 more lines)\n",
            "a".repeat(60)
        )),
        "{text}"
    );
    f.run(&["notes", "set", "hades", "short"]);
    let text = stdout(&f.run(&["status", "hades"]));
    assert!(text.contains("\n  notes       short\n"), "{text}");
    f.run(&["notes", "set", "hades", "one\ntwo"]);
    let text = stdout(&f.run(&["status", "hades"]));
    assert!(
        text.contains("\n  notes       one (1 more line)\n"),
        "{text}"
    );

    let out = f.run(&["status", "hades", "--json"]);
    let found = json(&out);
    assert_eq!(found["progress"], "plan-to-play");
    assert_eq!(found["notes"], "one\ntwo");
    let out = f.run(&["status", "celeste", "--json"]);
    let found = json(&out);
    assert_eq!(found["progress"], json!(null));
    assert_eq!(found["notes"], json!(null));
}

#[test]
fn a_steam_game_takes_both() {
    let f = Fixture::new();
    write(&f, "bg3", BG3);
    assert_success(&f.run(&["progress", "set", "completed", "bg3"]));
    assert_success(&f.run(&["notes", "set", "bg3", "Act 3 next."]));
    let out = f.run(&["status", "bg3", "--json"]);
    assert_success(&out);
    let found = json(&out);
    assert_eq!(found["progress"], "completed");
    assert_eq!(found["notes"], "Act 3 next.");
    let out = f.run(&["list", "--progress", "completed", "--json"]);
    assert_eq!(json(&out)["environments"][0]["name"], "bg3");
    assert_eq!(
        fs::read_to_string(f.config_dir().join("environments/bg3.toml")).unwrap(),
        BG3
    );
}

#[test]
fn a_portable_folder_keeps_its_own() {
    let f = Fixture::new();
    let dir = f.root.path().join("portable");
    let config = dir.join("config/environments/hades.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, NATIVE).unwrap();
    let dir_arg = dir.to_str().unwrap();
    assert_success(&f.run(&["--portable", dir_arg, "progress", "set", "beaten", "hades"]));
    assert_success(&f.run(&["--portable", dir_arg, "notes", "set", "hades", "carried"]));
    let text = fs::read_to_string(dir.join("config/library.toml")).unwrap();
    assert!(text.contains("progress = \"beaten\""), "{text}");
    assert!(text.contains("notes = \"carried\""), "{text}");
    assert!(!library_file(&f).exists());
    let out = f.run(&["--portable", dir_arg, "notes", "show", "hades"]);
    assert_eq!(stdout(&out), "carried\n");
    let out = f.run(&[
        "--portable",
        dir_arg,
        "list",
        "--progress",
        "beaten",
        "--json",
    ]);
    assert_eq!(json(&out)["environments"][0]["name"], "hades");
    let err = failed(&f.run(&["notes", "show", "hades"]));
    assert!(err.contains("does not exist"), "{err}");
}

#[test]
fn a_library_from_a_newer_wineo_is_refused_or_warned_about() {
    let f = games();
    let newer =
        "schema_version = 2\n[environments.hades]\nprogress = 'playing'\nnotes = 'x'\nlater = 1\n";
    write_library(&f, newer);
    let said = "library.toml was written by a newer wineo; update wineo to use it.";
    for args in [
        &["progress", "set", "beaten", "hades"][..],
        &["progress", "clear", "hades", "--json"],
        &["notes", "show", "hades"],
        &["notes", "set", "hades", "y", "--json"],
        &["notes", "clear", "hades"],
        &["list", "--progress", "playing"],
    ] {
        let out = f.run(args);
        let err = failed(&out);
        assert!(err.contains(&format!("error: {said}")), "{args:?}: {err}");
        assert_eq!(stdout(&out), "", "{args:?}");
    }
    assert_eq!(library(&f), newer);

    for args in [
        &["list", "--json"][..],
        &["status", "hades", "--json"],
        &["status", "--json"],
    ] {
        let out = f.run(args);
        assert_success(&out);
        assert_eq!(stderr(&out), format!("warning: {said}\n"), "{args:?}");
        let found = json(&out);
        let progress = match args[0] {
            "list" => found["environments"][0]["progress"].clone(),
            _ if args.len() == 3 => found["progress"].clone(),
            _ => json!(null),
        };
        assert_eq!(progress, json!(null), "{args:?}");
    }
    assert_eq!(library(&f), newer);
}

#[test]
fn list_progress_works_with_tags_and_a_search() {
    let f = Fixture::new();
    write(&f, "hades", &format!("tags = ['co-op']\n{NATIVE}"));
    write(&f, "halo", &format!("tags = ['co-op']\n{NATIVE}"));
    write(&f, "celeste", NATIVE);
    f.run(&["progress", "set", "playing", "hades", "celeste"]);
    let names = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["list", "--json"];
        all.extend(args);
        let out = f.run(&all);
        assert_success(&out);
        json(&out)["environments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|environment| environment["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(&["--progress", "playing", "--tag", "co-op"]),
        ["hades"]
    );
    assert_eq!(names(&["--progress", "none", "--tag", "co-op"]), ["halo"]);
    assert_eq!(names(&["--progress", "playing", "cel"]), ["celeste"]);
    assert_eq!(
        names(&["--progress", "playing", "--tag", "co-op", "cel"]),
        Vec::<String>::new()
    );

    let said = |args: &[&str]| -> String {
        let mut all = vec!["list"];
        all.extend(args);
        let out = f.run(&all);
        assert_success(&out);
        assert!(stdout(&out).is_empty(), "{}", stdout(&out));
        stderr(&out)
    };
    for (args, line) in [
        (
            &["--progress", "beaten"][..],
            "No environments with progress beaten.",
        ),
        (
            &[
                "--progress",
                "beaten",
                "--progress",
                "abandoned",
                "--progress",
                "beaten",
            ],
            "No environments with progress beaten or abandoned.",
        ),
        (
            &[
                "--progress",
                "beaten",
                "--progress",
                "none",
                "--tag",
                "solo",
            ],
            "No environments tagged solo with progress beaten, or without progress.",
        ),
        (
            &["--progress", "none", "--tag", "solo"],
            "No environments tagged solo without progress.",
        ),
        (
            &["--progress", "none", "zzz"],
            "No environments without progress match \"zzz\".",
        ),
        (
            &["--progress", "beaten", "--tag", "co-op", "zzz"],
            "No environments tagged co-op with progress beaten match \"zzz\".",
        ),
    ] {
        assert_eq!(said(args), format!("{line}\n"), "{args:?}");
    }
    f.run(&["progress", "set", "beaten", "halo"]);
    assert_eq!(
        said(&["--progress", "none", "--tag", "co-op"]),
        "No environments tagged co-op without progress.\n"
    );
}

#[test]
fn notes_set_from_standard_input_checks_the_name_before_reading() {
    use std::time::{Duration, Instant};
    let f = games();
    // Standard input stays open, so a read would wait until the test gives up.
    let child = f
        .wineo()
        .args(["notes", "set", "missing", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = KillOnDrop::new(child);
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "wineo waited on standard input");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(1));
}
