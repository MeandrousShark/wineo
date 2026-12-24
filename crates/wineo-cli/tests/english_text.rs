//! What the terminal prints when wineo-core has something to say, word for
//! word and in full. Plan 0084 moves core's sentences into the catalogs, and
//! these must read the same after it. Both stores' update checks are beside
//! their own fixtures, in `epic_update/english_text.rs` and
//! `gog_update/english_text.rs`.

use crate::common;

use std::fs;
use std::process::Output;

use common::*;
use serde_json::{Value, json};
use wineo_core::operation::{Locks, Operation};

const NATIVE: &str = "kind = 'native'\n\n[targets.game]\nexe = '/bin/sh'\n";
/// The parser's own error, on four lines.
const BROKEN: &str = "kind = 'native'\nnope = [\n";

fn write(f: &Fixture, name: &str, text: &str) {
    let path = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn write_library(f: &Fixture, text: &str) {
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(f.config_dir().join("library.toml"), text).unwrap();
}

/// `text` with the fixture's folders under fixed names, in either spelling
/// `wineo` prints.
fn fixed(f: &Fixture, text: &str) -> String {
    let mut text = text.to_owned();
    for (path, name) in [
        (f.state_dir(), "/STATE"),
        (f.config_dir(), "/CONFIG"),
        (f.root.path().to_owned(), "/ROOT"),
    ] {
        text = text
            .replace(path.to_str().unwrap(), name)
            .replace(&f.shown(&path), name);
    }
    text
}

/// The exit code, stdout, and stderr, whole.
#[track_caller]
fn check(f: &Fixture, output: &Output, code: i32, out: &str, err: &str) {
    assert_eq!(fixed(f, &stdout(output)), out, "stdout");
    assert_eq!(fixed(f, &stderr(output)), err, "stderr");
    assert_eq!(output.status.code(), Some(code));
}

/// The same for `--json`, whose text is checked as a value.
#[track_caller]
fn check_json(f: &Fixture, output: &Output, code: i32, out: &Value, err: &str) {
    let found: Value = serde_json::from_str(&fixed(f, &stdout(output)))
        .unwrap_or_else(|error| panic!("{error}: {}", stdout(output)));
    assert_eq!(&found, out);
    assert_eq!(fixed(f, &stderr(output)), err, "stderr");
    assert_eq!(output.status.code(), Some(code));
}

#[test]
fn an_error_of_several_lines_is_printed_whole() {
    let f = Fixture::new();
    write(&f, "broken", BROKEN);
    check(
        &f,
        &f.run(&["status", "broken"]),
        1,
        "",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\n",
    );
    check(
        &f,
        &f.run(&["start", "broken"]),
        1,
        "",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\n",
    );
    f.global_config("[epic]\nnope = 1\n");
    write(&f, "game", NATIVE);
    check(
        &f,
        &f.run(&["start", "game"]),
        1,
        "",
        "error: invalid config /CONFIG/config.toml: TOML parse error at line 2, column 1\n  |\n2 | nope = 1\n  | ^^^^\nunknown field `nope`, expected `legendary`\nA newer version of wineo may have written it; update wineo or remove the key.\n",
    );
}

#[test]
fn a_list_keeps_the_games_it_can_read_and_says_why_not_the_rest() {
    let f = Fixture::new();
    write(&f, "broken", BROKEN);
    write(&f, "game", NATIVE);
    write_library(&f, "[environments.game]\nnotes = \n");
    check(
        &f,
        &f.run(&["list"]),
        0,
        "broken  inactive\ngame    inactive\n",
        "warning: library.toml can't be read (line 2: string values must be quoted, expected literal string)\n",
    );
    check_json(
        &f,
        &f.run(&["list", "--json"]),
        0,
        &json!({
            "environments": [
                {
                    "busy": null,
                    "hooks": null,
                    "kind": null,
                    "lost": false,
                    "name": "broken",
                    "progress": null,
                    "run": null,
                    "state": "inactive",
                    "tags": [],
                    "unresolved": false
                },
                {
                    "busy": null,
                    "hooks": null,
                    "kind": "native",
                    "lost": false,
                    "name": "game",
                    "progress": null,
                    "run": null,
                    "state": "inactive",
                    "tags": [],
                    "unresolved": false
                }
            ],
            "errors": []
        }),
        "warning: library.toml can't be read (line 2: string values must be quoted, expected literal string)\n",
    );
    fs::remove_file(f.config_dir().join("library.toml")).unwrap();
    let tagged = ["list", "--tag", "co-op"];
    check(
        &f,
        &f.run(&tagged),
        1,
        "No environments are tagged co-op\n",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\n",
    );
    let tagged = ["list", "--tag", "co-op", "--json"];
    check_json(
        &f,
        &f.run(&tagged),
        1,
        &json!({
            "environments": [],
            "errors": [
                {
                    "message": "invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n",
                    "name": "broken"
                }
            ]
        }),
        "",
    );
}

#[test]
fn names_that_dont_exist_list_the_ones_that_do() {
    let f = Fixture::new();
    f.install_runner("wine-b");
    f.install_runner("wine-a");
    f.environment(
        "game",
        "[targets.a]\nexe = \"a\"\n[targets.b]\nexe = \"b\"\n",
    );
    check(
        &f,
        &f.run(&["start", "game"]),
        1,
        "",
        "error: environment `game` has several targets and none is the default, pick one with --target: a, b\n",
    );
    check(
        &f,
        &f.run(&["start", "game", "-t", "c"]),
        1,
        "",
        "error: environment `game` has no target `c`\n",
    );
    check(
        &f,
        &f.run(&["set", "game", "runner=nope"]),
        1,
        "",
        "error: runner `nope` is not installed, installed runners are: wine-a, wine-b\n",
    );
    check(
        &f,
        &f.run(&["new", "-n", "x", "--template", "nope"]),
        1,
        "",
        "error: there is no template `nope`, the templates are: gaming\n",
    );
    check(
        &f,
        &f.run(&["tag", "add", "a,b", "game"]),
        1,
        "",
        "error: Invalid tag \"a,b\": `,` not allowed.\n",
    );
}

#[test]
fn a_partly_failed_tag_says_what_happened_to_each() {
    let f = Fixture::new();
    write(&f, "broken", BROKEN);
    write(&f, "game", NATIVE);
    let args = ["tag", "add", "co-op", "game", "broken", "missing", "../x"];
    check(
        &f,
        &f.run(&args),
        1,
        "Added co-op to game\n",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\nerror: environment `missing` does not exist\nerror: invalid name `../x`: use letters, digits, `-`, and `_`\n",
    );
    let mut args = args.to_vec();
    args.push("--json");
    check_json(
        &f,
        &f.run(&args),
        1,
        &json!({
            "changed": [],
            "errors": [
                {
                    "message": "invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n",
                    "name": "broken"
                },
                {
                    "message": "environment `missing` does not exist",
                    "name": "missing"
                },
                {
                    "message": "invalid name `../x`: use letters, digits, `-`, and `_`",
                    "name": "../x"
                }
            ],
            "tag": "co-op",
            "unchanged": [
                "game"
            ]
        }),
        "",
    );
}

#[test]
fn partly_failed_notes_and_progress_say_what_happened_to_each() {
    let f = Fixture::new();
    write(&f, "game", NATIVE);
    write(&f, "other", NATIVE);
    write_library(&f, "[environments.game]\nnotes = 'a'\n");
    let names = ["game", "other", "missing", "../x"];
    let run = |command: &[&str], json: bool| {
        let mut args = command.to_vec();
        args.extend(names);
        if json {
            args.push("--json");
        }
        f.run(&args)
    };
    let progress = ["progress", "set", "beaten"];
    check(
        &f,
        &run(&progress, false),
        1,
        "Set progress for game to beaten\nSet progress for other to beaten\n",
        "error: environment `missing` does not exist\nerror: invalid name `../x`: use letters, digits, `-`, and `_`\n",
    );
    check_json(
        &f,
        &run(&["progress", "clear"], true),
        1,
        &json!({
            "changed": [
                "game",
                "other"
            ],
            "errors": [
                {
                    "message": "environment `missing` does not exist",
                    "name": "missing"
                },
                {
                    "message": "invalid name `../x`: use letters, digits, `-`, and `_`",
                    "name": "../x"
                }
            ],
            "progress": null,
            "unchanged": []
        }),
        "",
    );
    check(
        &f,
        &run(&["notes", "clear"], false),
        1,
        "Cleared notes for game\n",
        "other has no notes\nerror: environment `missing` does not exist\nerror: invalid name `../x`: use letters, digits, `-`, and `_`\n",
    );
    check_json(
        &f,
        &run(&["notes", "clear"], true),
        1,
        &json!({
            "changed": [],
            "errors": [
                {
                    "message": "environment `missing` does not exist",
                    "name": "missing"
                },
                {
                    "message": "invalid name `../x`: use letters, digits, `-`, and `_`",
                    "name": "../x"
                }
            ],
            "unchanged": [
                "game",
                "other"
            ]
        }),
        "",
    );
    let long = "x".repeat(4001);
    check(
        &f,
        &f.run(&["notes", "set", "game", &long]),
        1,
        "",
        "error: Notes can be at most 4,000 characters long, and these are 4,001.\n",
    );
    check(
        &f,
        &f.run(&["progress", "set", "done", "game"]),
        1,
        "",
        "error: unknown progress `done`: use playing, on-hold, plan-to-play, beaten, completed, abandoned\n",
    );
}

#[test]
fn validate_prints_every_problem_whole() {
    let f = Fixture::new();
    f.global_config("[epic]\nnope = 1\n");
    write(&f, "broken", BROKEN);
    f.environment("game", "[targets.game]\nexe = \"/nonexistent/game\"\n");
    write_library(
        &f,
        "[environments.game]\nfavorite = 'yes'\n[environments.gone]\nnotes = 'a'\n",
    );
    f.stray_state("oldgame");
    check(
        &f,
        &f.run(&["validate"]),
        1,
        "/CONFIG/config.toml\n  error    invalid config /CONFIG/config.toml: TOML parse error at line 2, column 1\n             |\n           2 | nope = 1\n             | ^^^^\n           unknown field `nope`, expected `legendary`\n           A newer version of wineo may have written it; update wineo or remove the key.\nbroken\n  error    invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n             |\n           2 | nope = [\n             |         ^\n           unclosed array, expected `]`\ngame\n  error    target game: /nonexistent/game not found\n  warning  library.toml: environments.game.favorite: expected true or false, found 'yes'\ngone\n  warning  library.toml has an entry for gone, which doesn't exist, and it holds notes, so it's kept. Read them with `wineo notes show gone` and remove them with `wineo notes clear gone`.\noldgame\n  warning  state dir /STATE/oldgame has no environment\n\n3 errors, 3 warnings.\n",
        "",
    );
    check_json(
        &f,
        &f.run(&["validate", "--json"]),
        1,
        &json!({
            "errors": [],
            "fixed": [],
            "notes": [],
            "problems": [
                {
                    "area": "global_config",
                    "code": "global_config_invalid",
                    "environment": null,
                    "fix": null,
                    "level": "error",
                    "message": "invalid config /CONFIG/config.toml: TOML parse error at line 2, column 1\n  |\n2 | nope = 1\n  | ^^^^\nunknown field `nope`, expected `legendary`\nA newer version of wineo may have written it; update wineo or remove the key."
                },
                {
                    "area": "environment_config",
                    "code": "environment_config_invalid",
                    "environment": "broken",
                    "fix": null,
                    "level": "error",
                    "message": "invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n"
                },
                {
                    "area": "target",
                    "code": "exe_missing",
                    "environment": "game",
                    "fix": null,
                    "level": "error",
                    "message": "target game: /nonexistent/game not found"
                },
                {
                    "area": "library",
                    "code": "library_field_invalid",
                    "environment": "game",
                    "fix": null,
                    "level": "warning",
                    "message": "library.toml: environments.game.favorite: expected true or false, found 'yes'"
                },
                {
                    "area": "library",
                    "code": "library_entry_stray",
                    "environment": null,
                    "fix": null,
                    "level": "warning",
                    "message": "library.toml has an entry for gone, which doesn't exist, and it holds notes, so it's kept. Read them with `wineo notes show gone` and remove them with `wineo notes clear gone`."
                },
                {
                    "area": "runtime",
                    "code": "state_dir_stray",
                    "environment": null,
                    "fix": "Remove oldgame's leftover state",
                    "level": "warning",
                    "message": "state dir /STATE/oldgame has no environment"
                }
            ]
        }),
        "",
    );
}

/// One fix fails, another leaves a note, and the rest go on.
#[test]
fn a_failed_fix_and_a_fixs_note_are_printed_whole() {
    let library = "[environments.game]\nfavorite = true\nfavorite true\n";
    let broken = || {
        let f = Fixture::new();
        write(&f, "game", NATIVE);
        write_library(&f, library);
        f.stray_state("oldgame");
        f.stray_state("retired");
        f
    };
    // The copy is named after the time.
    let stamped = |f: &Fixture, mut output: Output| {
        let name = fs::read_dir(f.config_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .find(|name| name.starts_with("library.toml.broken-"))
            .unwrap();
        output.stdout = stdout(&output).replace(&name, "BACKUP").into_bytes();
        output
    };
    let f = broken();
    let _busy = Locks::new(&f.paths())
        .acquire(Operation::Snapshot, "oldgame", &[])
        .unwrap();
    let output = stamped(&f, f.run(&["validate", "--fix"]));
    check(
        &f,
        &output,
        1,
        "/CONFIG/library.toml\n  error    library.toml can't be read (line 3: key with no value, expected `=`)\noldgame\n  warning  state dir /STATE/oldgame has no environment\nretired\n  warning  state dir /STATE/retired has no environment\n\n1 error, 2 warnings.\nRecovered the one recognized entry. Some data could not be recovered.\nOriginal saved as BACKUP.\nFixed 2 problems. 1 warning left.\n",
        "error: Remove oldgame's leftover state failed: environment `oldgame` is busy: a snapshot operation is running\n",
    );

    let f = broken();
    let _busy = Locks::new(&f.paths())
        .acquire(Operation::Snapshot, "oldgame", &[])
        .unwrap();
    let output = stamped(&f, f.run(&["validate", "--fix", "--json"]));
    check_json(
        &f,
        &output,
        1,
        &json!({
            "errors": [
                {
                    "fix": "Remove oldgame's leftover state",
                    "message": "environment `oldgame` is busy: a snapshot operation is running"
                }
            ],
            "fixed": [
                "Repair library.toml, keeping a copy of the original",
                "Remove retired's leftover state"
            ],
            "notes": [
                "Recovered the one recognized entry. Some data could not be recovered.\nOriginal saved as BACKUP."
            ],
            "problems": [
                {
                    "area": "runtime",
                    "code": "state_dir_stray",
                    "environment": null,
                    "fix": "Remove oldgame's leftover state",
                    "level": "warning",
                    "message": "state dir /STATE/oldgame has no environment"
                }
            ]
        }),
        "",
    );
}

#[test]
fn a_failed_background_start_says_the_whole_reason_on_one_line() {
    let f = Fixture::new();
    f.environment("game", "[targets.game]\nexe = \"game\"\n");
    write_script(
        f.root.path().join("bin/wine"),
        "#!/nonexistent/interpreter\n",
    );
    check(
        &f,
        &f.run(&["start", "game"]),
        1,
        "",
        "error: failed to start game: failed to start wine: No such file or directory (os error 2)\n",
    );
    assert_eq!(
        fixed(&f, &f.log("game")),
        "error: failed to start wine: No such file or directory (os error 2)\n"
    );
}

#[test]
fn a_runs_log_has_wineos_own_lines() {
    let f = Fixture::new();
    let game = f.root.path().join("bin/game");
    write_script(&game, "#!/bin/sh\necho 'the game {ran}'\n");
    write(
        &f,
        "game",
        &format!(
            "kind = 'native'\n[hooks]\nafter = 'echo from the hook; exit 3'\n[targets.game]\nexe = '{}'\n",
            game.display()
        ),
    );
    check(&f, &f.run(&["start", "game"]), 0, "Started game\n", "");
    wait_for("the hook's warning", || f.log("game").contains("wineo: "));
    f.wait_for_run_end("game", "exited");
    assert_eq!(
        fixed(&f, &f.log("game")),
        "the game {ran}\nfrom the hook\nwineo: warning: the after hook exited with code 3.\n"
    );
}

/// The game waits for the hook, whose code is told only when it ends first.
#[test]
fn a_started_hook_that_failed_is_in_the_log() {
    let f = Fixture::new();
    let game = f.root.path().join("bin/game");
    write_script(
        &game,
        "#!/bin/sh\ni=0\nwhile [ ! -e \"$0.hook\" ] && [ \"$i\" -lt 600 ]; do sleep 0.1; i=$((i + 1)); done\nsleep 1\n",
    );
    write(
        &f,
        "game",
        &format!(
            "kind = 'native'\n[hooks]\nstarted = ': >\"{0}.hook\"; exit 4'\n[targets.game]\nexe = '{0}'\n",
            game.display()
        ),
    );
    check(&f, &f.run(&["start", "game"]), 0, "Started game\n", "");
    f.wait_for_run_end("game", "exited");
    assert_eq!(
        fixed(&f, &f.log("game")),
        "wineo: warning: the started hook exited with code 4.\n"
    );
}

#[test]
fn a_restore_that_cant_save_notes_prints_them() {
    let f = Fixture::new();
    write(&f, "game", NATIVE);
    write_library(&f, "[environments.game]\nnotes = 'kept'\n");
    let removed = f.run(&["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    write_library(
        &f,
        "schema_version = 1\n[environments.game]\nnotes = \"stray {notes}\\n\\nend\"\n",
    );
    let notes = f.state_dir().join(".restore-notes");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "").unwrap();
    let restored = f.run(&["restore", &id]);
    assert_eq!(
        stdout(&restored),
        format!("Restored environment game from trash {id}\n")
    );
    assert_eq!(
        fixed(&f, &stderr(&restored)),
        "warning: The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /STATE/.restore-notes: File exists (os error 17). Here they are:\nstray {notes}\n\nend\n"
    );
    assert_success(&restored);
}

/// The library can't be read either, so the values of its own are named.
#[test]
fn a_restore_into_a_broken_library_names_what_it_lost() {
    let f = Fixture::new();
    write(&f, "game", NATIVE);
    write_library(
        &f,
        "[environments.game]\nfavorite = true\nprogress = 'beaten'\nnotes = 'kept'\n",
    );
    let removed = f.run(&["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    write_library(&f, "[broken\n");
    let notes = f.state_dir().join(".restore-notes");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "").unwrap();
    let restored = f.run(&["restore", &id]);
    assert_eq!(
        stdout(&restored),
        format!("Restored environment game from trash {id}\n")
    );
    assert_eq!(
        fixed(&f, &stderr(&restored)),
        "warning: Can't restore game in library.toml: it can't be read: invalid config /CONFIG/library.toml: TOML parse error at line 1, column 8\n  |\n1 | [broken\n  |        ^\nunclosed table, expected `]`. Values not restored: favorite, progress beaten, notes. The notes couldn't be saved to a file either: failed to create /STATE/.restore-notes: File exists (os error 17). Here they are:\nkept\n"
    );
    assert_success(&restored);
}
