//! What the terminal prints when wineo-core has something to say, word for
//! word and in full. Plan 0084 moves core's sentences into the catalogs, and
//! these must read the same after it. Both stores' update checks are beside
//! their own fixtures, in `epic_update/english_text.rs` and
//! `gog_update/english_text.rs`.

use crate::common;

use std::fs;
use std::process::Output;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use wineo_core::operation::{Locks, Operation};
use wineo_core::runtime::{RunMode, RunState};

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

/// `text` with the fixture's folders under fixed names: `~CONFIG` where
/// `wineo` wrote `~`, and `/CONFIG` where it wrote the whole path.
fn fixed(f: &Fixture, text: &str) -> String {
    let mut text = text.to_owned();
    for (path, name) in [
        (f.state_dir(), "STATE"),
        (f.config_dir(), "CONFIG"),
        (f.data_dir(), "DATA"),
    ] {
        let inside = path.strip_prefix(f.root.path()).unwrap();
        text = text
            .replace(path.to_str().unwrap(), &format!("/{name}"))
            .replace(&format!("~/{}", inside.display()), &format!("~{name}"));
    }
    text.replace(f.root.path().to_str().unwrap(), "/ROOT")
}

/// `wineo` with the fixture as its home on every OS, so what it shortens to
/// `~` is the same everywhere.
fn run(f: &Fixture, args: &[&str]) -> Output {
    f.run_at_home(args)
}

/// The exit code, stdout, and stderr, whole.
#[track_caller]
fn check(f: &Fixture, output: &Output, code: i32, out: &str, err: &str) {
    assert_eq!(fixed(f, &stdout(output)), out, "stdout");
    assert_eq!(fixed(f, &stderr(output)), err, "stderr");
    assert_eq!(output.status.code(), Some(code));
}

#[test]
fn an_error_of_several_lines_is_printed_whole() {
    let f = Fixture::new();
    write(&f, "broken", BROKEN);
    check(
        &f,
        &run(&f, &["status", "broken"]),
        1,
        "",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\n",
    );
    check(
        &f,
        &run(&f, &["start", "broken"]),
        1,
        "",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\n",
    );
    f.global_config("[epic]\nnope = 1\n");
    write(&f, "game", NATIVE);
    check(
        &f,
        &run(&f, &["start", "game"]),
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
        &run(&f, &["list"]),
        0,
        "broken  broken  -       -  -\ngame    game    Native  -  -\n",
        "warning: library.toml can't be read (line 2: string values must be quoted, expected literal string)\n",
    );
    check(
        &f,
        &run(&f, &["list", "--json"]),
        0,
        "{\"environments\":[{\"name\":\"broken\",\"tags\":[],\"progress\":null,\"state\":\"inactive\",\"lost\":false,\"busy\":null,\"unresolved\":false,\"hooks\":null,\"run\":null,\"kind\":null,\"genres\":[],\"title\":\"broken\",\"source\":null,\"playtime_seconds\":null,\"last_played\":null,\"added\":null},{\"name\":\"game\",\"tags\":[],\"progress\":null,\"state\":\"inactive\",\"lost\":false,\"busy\":null,\"unresolved\":false,\"hooks\":null,\"run\":null,\"kind\":\"native\",\"genres\":[],\"title\":\"game\",\"source\":\"native\",\"playtime_seconds\":0,\"last_played\":null,\"added\":null}],\"errors\":[]}\n",
        "warning: library.toml can't be read (line 2: string values must be quoted, expected literal string)\n",
    );
    fs::remove_file(f.config_dir().join("library.toml")).unwrap();
    let tagged = ["list", "--tag", "co-op"];
    check(
        &f,
        &run(&f, &tagged),
        1,
        "",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\nNo environments are tagged co-op\n",
    );
    let tagged = ["list", "--tag", "co-op", "--json"];
    check(
        &f,
        &run(&f, &tagged),
        1,
        "{\"environments\":[],\"errors\":[{\"name\":\"broken\",\"message\":\"invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\\n  |\\n2 | nope = [\\n  |         ^\\nunclosed array, expected `]`\\n\"}]}\n",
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
        &run(&f, &["start", "game"]),
        1,
        "",
        "error: environment `game` has several targets and none is the default, pick one with --target: a, b\n",
    );
    check(
        &f,
        &run(&f, &["start", "game", "-t", "c"]),
        1,
        "",
        "error: environment `game` has no target `c`\n",
    );
    check(
        &f,
        &run(&f, &["set", "game", "runner=nope"]),
        1,
        "",
        "error: runner `nope` is not installed, installed runners are: wine-a, wine-b\n",
    );
    check(
        &f,
        &run(&f, &["new", "-n", "x", "--template", "nope"]),
        1,
        "",
        "error: there is no template `nope`, the templates are: gaming\n",
    );
    check(
        &f,
        &run(&f, &["tag", "add", "a,b", "game"]),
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
        &run(&f, &args),
        1,
        "Added co-op to game\n",
        "error: invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n  |\n2 | nope = [\n  |         ^\nunclosed array, expected `]`\n\nerror: environment `missing` does not exist\nerror: invalid name `../x`: use letters, digits, `-`, and `_`\n",
    );
    let mut args = args.to_vec();
    args.push("--json");
    check(
        &f,
        &run(&f, &args),
        1,
        "{\"tag\":\"co-op\",\"changed\":[],\"unchanged\":[\"game\"],\"errors\":[{\"name\":\"broken\",\"message\":\"invalid config /CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\\n  |\\n2 | nope = [\\n  |         ^\\nunclosed array, expected `]`\\n\"},{\"name\":\"missing\",\"message\":\"environment `missing` does not exist\"},{\"name\":\"../x\",\"message\":\"invalid name `../x`: use letters, digits, `-`, and `_`\"}]}\n",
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
    let run_on = |command: &[&str], json: bool| {
        let mut args = command.to_vec();
        args.extend(names);
        if json {
            args.push("--json");
        }
        run(&f, &args)
    };
    let progress = ["progress", "set", "beaten"];
    check(
        &f,
        &run_on(&progress, false),
        1,
        "Set progress for game to beaten\nSet progress for other to beaten\n",
        "error: environment `missing` does not exist\nerror: invalid name `../x`: use letters, digits, `-`, and `_`\n",
    );
    check(
        &f,
        &run_on(&["progress", "clear"], true),
        1,
        "{\"progress\":null,\"changed\":[\"game\",\"other\"],\"unchanged\":[],\"errors\":[{\"name\":\"missing\",\"message\":\"environment `missing` does not exist\"},{\"name\":\"../x\",\"message\":\"invalid name `../x`: use letters, digits, `-`, and `_`\"}]}\n",
        "",
    );
    check(
        &f,
        &run_on(&["notes", "clear"], false),
        1,
        "Cleared notes for game\n",
        "other has no notes\nerror: environment `missing` does not exist\nerror: invalid name `../x`: use letters, digits, `-`, and `_`\n",
    );
    check(
        &f,
        &run_on(&["notes", "clear"], true),
        1,
        "{\"changed\":[],\"unchanged\":[\"game\",\"other\"],\"errors\":[{\"name\":\"missing\",\"message\":\"environment `missing` does not exist\"},{\"name\":\"../x\",\"message\":\"invalid name `../x`: use letters, digits, `-`, and `_`\"}]}\n",
        "",
    );
    let long = "x".repeat(4001);
    check(
        &f,
        &run(&f, &["notes", "set", "game", &long]),
        1,
        "",
        "error: Notes can be at most 4,000 characters long, and these are 4,001.\n",
    );
    check(
        &f,
        &run(&f, &["progress", "set", "done", "game"]),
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
        &run(&f, &["validate"]),
        1,
        "~CONFIG/config.toml\n  error    invalid config ~CONFIG/config.toml: TOML parse error at line 2, column 1\n             |\n           2 | nope = 1\n             | ^^^^\n           unknown field `nope`, expected `legendary`\n           A newer version of wineo may have written it; update wineo or remove the key.\nbroken\n  error    invalid config ~CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\n             |\n           2 | nope = [\n             |         ^\n           unclosed array, expected `]`\ngame\n  error    target game: /nonexistent/game not found\n  warning  library.toml: environments.game.favorite: expected true or false, found 'yes'\ngone\n  warning  library.toml has an entry for gone, which doesn't exist, and it holds notes, so it's kept. Read them with `wineo notes show gone` and remove them with `wineo notes clear gone`.\noldgame\n  warning  state dir ~STATE/oldgame has no environment\n\n3 errors, 3 warnings.\n",
        "",
    );
    check(
        &f,
        &run(&f, &["validate", "--json"]),
        1,
        "{\"problems\":[{\"environment\":null,\"area\":\"global_config\",\"level\":\"error\",\"code\":\"global_config_invalid\",\"message\":\"invalid config ~CONFIG/config.toml: TOML parse error at line 2, column 1\\n  |\\n2 | nope = 1\\n  | ^^^^\\nunknown field `nope`, expected `legendary`\\nA newer version of wineo may have written it; update wineo or remove the key.\",\"fix\":null},{\"environment\":\"broken\",\"area\":\"environment_config\",\"level\":\"error\",\"code\":\"environment_config_invalid\",\"message\":\"invalid config ~CONFIG/environments/broken.toml: TOML parse error at line 2, column 9\\n  |\\n2 | nope = [\\n  |         ^\\nunclosed array, expected `]`\\n\",\"fix\":null},{\"environment\":\"game\",\"area\":\"target\",\"level\":\"error\",\"code\":\"exe_missing\",\"message\":\"target game: /nonexistent/game not found\",\"fix\":null},{\"environment\":\"game\",\"area\":\"library\",\"level\":\"warning\",\"code\":\"library_field_invalid\",\"message\":\"library.toml: environments.game.favorite: expected true or false, found 'yes'\",\"fix\":null},{\"environment\":null,\"area\":\"library\",\"level\":\"warning\",\"code\":\"library_entry_stray\",\"message\":\"library.toml has an entry for gone, which doesn't exist, and it holds notes, so it's kept. Read them with `wineo notes show gone` and remove them with `wineo notes clear gone`.\",\"fix\":null},{\"environment\":null,\"area\":\"runtime\",\"level\":\"warning\",\"code\":\"state_dir_stray\",\"message\":\"state dir ~STATE/oldgame has no environment\",\"fix\":\"Remove oldgame's leftover state\"}],\"fixed\":[],\"errors\":[],\"notes\":[]}\n",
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
        let stamp = fs::read_dir(f.config_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .find_map(|name| Some(name.strip_prefix("library.toml.broken-")?.to_owned()))
            .unwrap();
        output.stdout = stdout(&output).replace(&stamp, "TIME").into_bytes();
        output
    };
    let f = broken();
    let _busy = Locks::new(&f.paths())
        .acquire(Operation::Snapshot, "oldgame", &[])
        .unwrap();
    let output = stamped(&f, run(&f, &["validate", "--fix"]));
    check(
        &f,
        &output,
        1,
        "~CONFIG/library.toml\n  error    library.toml can't be read (line 3: key with no value, expected `=`)\noldgame\n  warning  state dir ~STATE/oldgame has no environment\nretired\n  warning  state dir ~STATE/retired has no environment\n\n1 error, 2 warnings.\nRecovered the one recognized entry. Some data could not be recovered.\nOriginal saved as library.toml.broken-TIME.\nFixed 2 problems. 1 warning left.\n",
        "error: Remove oldgame's leftover state failed: environment `oldgame` is busy: a snapshot operation is running\n",
    );

    let f = broken();
    let _busy = Locks::new(&f.paths())
        .acquire(Operation::Snapshot, "oldgame", &[])
        .unwrap();
    let output = stamped(&f, run(&f, &["validate", "--fix", "--json"]));
    check(
        &f,
        &output,
        1,
        "{\"problems\":[{\"environment\":null,\"area\":\"runtime\",\"level\":\"warning\",\"code\":\"state_dir_stray\",\"message\":\"state dir ~STATE/oldgame has no environment\",\"fix\":\"Remove oldgame's leftover state\"}],\"fixed\":[\"Repair library.toml, keeping a copy of the original\",\"Remove retired's leftover state\"],\"errors\":[{\"fix\":\"Remove oldgame's leftover state\",\"message\":\"environment `oldgame` is busy: a snapshot operation is running\"}],\"notes\":[\"Recovered the one recognized entry. Some data could not be recovered.\\nOriginal saved as library.toml.broken-TIME.\"]}\n",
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
        &run(&f, &["start", "game"]),
        1,
        "",
        "error: failed to start game: failed to start wine: No such file or directory (os error 2)\n",
    );
    assert_eq!(
        fixed(&f, &f.log("game")),
        "error: failed to start wine: No such file or directory (os error 2)\n"
    );
}

/// The reason has a line break of its own, which the launcher's line doesn't
/// keep and the log does.
#[test]
fn a_failed_background_start_flattens_a_reason_of_several_lines() {
    let f = Fixture::new();
    let game = f.root.path().join("bin/two\nlines");
    write_script(&game, "#!/nonexistent/interpreter\n");
    write(
        &f,
        "game",
        &format!(
            "kind = 'native'\n[targets.game]\nexe = \"{}\"\n",
            game.display().to_string().replace('\n', "\\n")
        ),
    );
    check(
        &f,
        &run(&f, &["start", "game"]),
        1,
        "",
        "error: failed to start game: failed to start /ROOT/bin/two lines: No such file or directory (os error 2)\n",
    );
    assert_eq!(
        fixed(&f, &f.log("game")),
        "error: failed to start /ROOT/bin/two\nlines: No such file or directory (os error 2)\n"
    );
}

/// The fix works, but the session it ends can't be logged.
#[test]
fn a_fixs_warning_is_printed_whole() {
    let lost = || {
        let f = Fixture::new();
        write(&f, "game", NATIVE);
        let mut state = RunState::running(
            RunMode::Detached,
            "game".to_owned(),
            4242,
            Some(4242),
            &Default::default(),
        );
        state.native = true;
        state.boot_id = Some("an-earlier-boot".to_owned());
        state.leader_start = Some(1);
        f.runtime("game").write_state(&state).unwrap();
        fs::create_dir_all(f.stats_log("game")).unwrap();
        f
    };
    let f = lost();
    check(
        &f,
        &run(&f, &["validate", "--fix"]),
        0,
        "game\n  warning  the last run was lost, so what it started may still be running\n\n1 warning.\nFixed 1 problem.\n",
        "warning: failed to open /DATA/stats/game.jsonl: Is a directory (os error 21)\n",
    );
    let f = lost();
    check(
        &f,
        &run(&f, &["validate", "--fix", "--json"]),
        0,
        "{\"problems\":[],\"fixed\":[\"Clean up game's lost run\"],\"errors\":[],\"notes\":[\"failed to open ~DATA/stats/game.jsonl: Is a directory (os error 21)\"]}\n",
        "warning: failed to open /DATA/stats/game.jsonl: Is a directory (os error 21)\n",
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
    check(&f, &run(&f, &["start", "game"]), 0, "Started game\n", "");
    wait_for("the hook's warning", || f.log("game").contains("wineo: "));
    f.wait_for_run_end("game", "exited");
    assert_eq!(
        fixed(&f, &f.log("game")),
        "the game {ran}\nfrom the hook\nwineo: warning: the after hook exited with code 3.\n"
    );
}

/// Its code is told only when it ended before the game did, so the game goes
/// on until the test has seen the hook's shell exit. A game that's never let go
/// fails, and the test gives up on the hook before the game does.
#[test]
fn a_started_hook_that_failed_is_in_the_log() {
    let f = Fixture::new();
    let game = f.root.path().join("bin/game");
    let (pid, go) = (
        f.root.path().join("hook-pid"),
        f.root.path().join("hook-exited"),
    );
    write_script(
        &game,
        format!(
            "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ]; do [ \"$i\" -lt 150 ] || exit 9; sleep 0.1; i=$((i + 1)); done\n",
            go.display()
        ),
    );
    write(
        &f,
        "game",
        &format!(
            "kind = 'native'\n[hooks]\nstarted = 'echo $$ > \"{}\"; exit 4'\n[targets.game]\nexe = '{}'\n",
            pid.display(),
            game.display()
        ),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(20));
        }
    };
    check(&f, &run(&f, &["start", "game"]), 0, "Started game\n", "");
    let shell = || {
        let text = fs::read_to_string(&pid).ok()?;
        text.strip_suffix('\n')?.parse::<u32>().ok()
    };
    wait("the hook to start", &|| shell().is_some());
    let shell = shell().unwrap();
    wait("the hook to exit", &|| !process_running(shell));
    fs::write(&go, "").unwrap();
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
    let removed = run(&f, &["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    write_library(
        &f,
        "schema_version = 1\n[environments.game]\nnotes = \"stray {notes}\\n\\nend\"\n",
    );
    let notes = f.state_dir().join(".restore-notes");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "").unwrap();
    let restored = run(&f, &["restore", &id]);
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
    let removed = run(&f, &["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    write_library(&f, "[broken\n");
    let notes = f.state_dir().join(".restore-notes");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "").unwrap();
    let restored = run(&f, &["restore", &id]);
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

/// The game comes back, but its notes have nowhere to go and a config wineo
/// can't use stops its shortcuts, so both are said, the notes first.
#[test]
fn a_restore_that_fails_with_unsaved_notes_says_both() {
    let f = Fixture::new();
    write(&f, "game", NATIVE);
    write_library(&f, "[environments.game]\nnotes = 'kept'\n");
    let removed = run(&f, &["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    write_library(
        &f,
        "schema_version = 1\n[environments.game]\nnotes = \"stray {notes}\\n\\nend\"\n",
    );
    let notes = f.state_dir().join(".restore-notes");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "").unwrap();
    f.global_config("nope = 1\n");
    check(
        &f,
        &run(&f, &["restore", &id]),
        1,
        "",
        "error: The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /STATE/.restore-notes: File exists (os error 17). Here they are:\nstray {notes}\n\nend: environment game was restored, but its desktop entries need attention: invalid config /CONFIG/config.toml: TOML parse error at line 1, column 1\n  |\n1 | nope = 1\n  | ^^^^\nunknown field `nope`, expected one of `schema_version`, `stop_timeout`, `log_limit_mb`, `gamemode`, `wayland`, `mangohud`, `external_runners`, `steam`, `defaults`, `art`, `gog`, `epic`, `retroarch`, `env`\nA newer version of wineo may have written it; update wineo or remove the key.\n",
    );
}
