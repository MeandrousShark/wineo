//! `wineo details NAME --app-id`.

use super::ratings::{answer, windows};
use super::*;

const GIVE: &[&str] = &["details", "game", "--app-id", "1145360"];

fn with_yes<'a>(args: &[&'a str]) -> Vec<&'a str> {
    args.iter().copied().chain(["--yes"]).collect()
}

/// The number the game has in `library.toml`.
fn saved(f: &Fixture) -> Option<String> {
    let library = wineo_core::library::load(&f.paths());
    let entry = library.environments.get("game")?;
    entry.app_id.map(|app_id| app_id.to_string())
}

fn hidden(number: u32) -> Reply {
    items(&[json!({"id": number, "success": 15})])
}

#[test]
fn a_yes_saves_the_number_and_brings_the_details() {
    let f = Fixture::new();
    windows(&f, "game", "");
    settle_the_rest(&f, 1145360);
    let server = Server::start(|target, _| answer(target));
    let mut pty = Pty::spawn(command(&f, &server.base, GIVE));
    pty.expect("Use Hades for this game? [y/N]: ");
    assert_eq!(saved(&f), None);
    pty.send("y");
    pty.expect("game has Steam number 1145360 now, which is Hades.\n");
    assert!(pty.finish().0.success());
    assert_eq!(saved(&f).as_deref(), Some("1145360"));
    let shown = json(&run(&f, &server, &["status", "game", "--json"]));
    assert_eq!(shown["details"]["developers"], json!(["Supergiant Games"]));
    rate(&f, 1145360, json!("no-reports"));
    let shown = json(&run(&f, &server, &["status", "game", "--json"]));
    assert_eq!(shown["protondb"]["app_id_from"], "you");
    assert_eq!(server.count(), 1);
}

#[test]
fn a_no_changes_nothing() {
    let f = Fixture::new();
    windows(&f, "game", "");
    for (number, question) in [
        ("1145360", "Use Hades for this game? [y/N]: "),
        (
            "91310",
            "Steam doesn't show a game with number 91310. Use it anyway? [y/N]: ",
        ),
    ] {
        let server = Server::start(|target, _| {
            if target.contains("91310") {
                hidden(91310)
            } else {
                answer(target)
            }
        });
        for answer in ["n", ""] {
            let args = ["details", "game", "--app-id", number];
            let mut pty = Pty::spawn(command(&f, &server.base, &args));
            pty.expect(question);
            pty.send(answer);
            pty.expect("Nothing was changed.\n");
            assert_eq!(pty.finish().0.code(), Some(130));
            assert_eq!(saved(&f), None);
        }
    }
}

#[test]
fn without_a_terminal_it_takes_yes() {
    let f = Fixture::new();
    windows(&f, "game", "");
    let server = Server::start(|target, _| {
        if target.contains("91310") {
            hidden(91310)
        } else {
            answer(target)
        }
    });
    check(
        &run(&f, &server, GIVE),
        1,
        "",
        "error: Giving a game a Steam number without a terminal needs --yes.\n",
    );
    assert_eq!(server.count(), 0);
    assert_eq!(saved(&f), None);
    check(
        &run(&f, &server, &with_yes(GIVE)),
        0,
        "game has Steam number 1145360 now, which is Hades.\n",
        "",
    );
    let output = run(
        &f,
        &server,
        &["details", "game", "--app-id", "91310", "--yes"],
    );
    assert_eq!(
        stdout(&output),
        "game has Steam number 91310 now. Steam doesn't show a game with it.\n"
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(saved(&f).as_deref(), Some("91310"));
}

#[test]
fn what_isnt_a_game_is_refused_whatever_is_answered() {
    let f = Fixture::new();
    windows(&f, "game", "");
    let server = Server::start(|_, _| {
        items(&[json!({"id": 1145360, "success": 1, "type": 4, "name": "Extra"})])
    });
    let said = "error: Steam number 1145360 isn't a game. It may be DLC or a demo.\n";
    check(&run(&f, &server, &with_yes(GIVE)), 1, "", said);
    assert_eq!(saved(&f), None);
}

#[test]
fn a_number_steam_cant_be_asked_about_is_saved_and_said_to_be_unchecked() {
    let f = Fixture::new();
    windows(&f, "game", "");
    let refused = wineo_gog::fake::refused();
    // There's nothing to ask, so a terminal gets no question either.
    let mut pty = Pty::spawn(command(&f, &refused, GIVE));
    pty.expect("game has Steam number 1145360 now, but it wasn't checked. Steam can't be reached. It can be asked again at ");
    assert!(pty.finish().0.success());
    assert_eq!(saved(&f).as_deref(), Some("1145360"));

    let f = Fixture::new();
    windows(&f, "game", "");
    let server = Server::start(|_, _| status(500));
    check(
        &run(&f, &server, &with_yes(GIVE)),
        0,
        "game has Steam number 1145360 now, but it wasn't checked. Steam couldn't be asked: the server answered 500 Internal Server Error.\n",
        "",
    );
    assert_eq!(saved(&f).as_deref(), Some("1145360"));
}

#[test]
fn games_with_their_own_number_or_none_and_wrong_numbers_are_refused() {
    let f = Fixture::new();
    steam(&f, "steam", 7);
    native(&f, "native");
    write(
        &f,
        "emulated",
        "kind = \"native\"\n[emulation]\nemulator = \"dolphin\"\nrom = \"/roms/a.rvz\"\n",
    );
    windows(&f, "game", "");
    let server = Server::start(|target, _| answer(target));
    for (name, number, said) in [
        (
            "steam",
            "1145360",
            "A Steam game has its own Steam number, so it can't be given one.",
        ),
        (
            "native",
            "1145360",
            "A native game can't be given a Steam number. Only Windows games can.",
        ),
        (
            "emulated",
            "1145360",
            "An emulated game can't be given a Steam number. Only Windows games can.",
        ),
        (
            "game",
            "0007",
            "invalid Steam number `0007`: use only digits, with no 0 in front, up to 4294967295",
        ),
        (
            "game",
            "hades",
            "invalid Steam number `hades`: use only digits, with no 0 in front, up to 4294967295",
        ),
    ] {
        let args = ["details", name, "--app-id", number];
        let said = format!("error: {said}\n");
        // With or without --yes, which wouldn't help.
        check(&run(&f, &server, &args), 1, "", &said);
        check(&run(&f, &server, &with_yes(&args)), 1, "", &said);
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn auto_takes_the_number_back() {
    let f = Fixture::new();
    given(&f, "game", "");
    let server = Server::start(|target, _| answer(target));
    let auto = &["details", "game", "--app-id", "auto"];
    check(
        &run(&f, &server, auto),
        0,
        "game no longer has a Steam number you gave it.\n",
        "",
    );
    assert_eq!(saved(&f), None);
    check(
        &run(&f, &server, auto),
        0,
        "",
        "game has no Steam number you gave it.\n",
    );
    assert_eq!(server.count(), 0);
}

#[test]
fn a_library_that_cant_be_saved_is_the_error() {
    let f = Fixture::new();
    windows(&f, "game", "");
    let library = f.config_dir().join("library.toml");
    fs::write(&library, "nope = [\n").unwrap();
    let server = Server::start(|target, _| answer(target));
    let output = run(&f, &server, &with_yes(GIVE));
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("error: "));
    assert_eq!(stdout(&output), "");
    assert_eq!(fs::read_to_string(library).unwrap(), "nope = [\n");
    assert_eq!(server.count(), 0);
}

#[test]
fn ctrl_c_during_the_check_saves_nothing() {
    let f = Fixture::new();
    windows(&f, "game", "");
    let server = Server::start(|target, _| answer(target).after(Duration::from_secs(30)));
    let child = spawn(&f, &server, &with_yes(GIVE));
    server.wait_for(1);
    interrupt(&child);
    check(&child.wait_with_output().unwrap(), 130, "", "");
    assert_eq!(saved(&f), None);
}

#[test]
fn it_goes_with_a_name_and_nothing_else() {
    let f = Fixture::new();
    windows(&f, "game", "");
    let server = Server::start(|target, _| answer(target));
    for args in [
        &["details", "--app-id", "7"][..],
        &["details", "--missing", "--app-id", "7"],
        &["details", "game", "--app-id", "7", "--json"],
        &["details", "game", "--app-id", "7", "--refresh"],
        &["details", "game", "--yes"],
    ] {
        let output = run(&f, &server, args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
    assert_eq!(server.count(), 0);
}

/// Both while the question waits: a library that can't be read any more, and
/// a game that has gone.
#[test]
fn a_save_that_fails_after_a_yes_changes_nothing_and_says_so() {
    for (is_gone, said) in [
        (false, "library.toml"),
        (
            true,
            "environment `game` changed before its Steam number could be saved",
        ),
    ] {
        let f = Fixture::new();
        windows(&f, "game", "");
        let server = Server::start(|target, _| answer(target));
        let library = f.config_dir().join("library.toml");
        let mut pty = Pty::spawn(command(&f, &server.base, GIVE));
        pty.expect("Use Hades for this game? [y/N]: ");
        if is_gone {
            fs::remove_file(f.config_dir().join("environments/game.toml")).unwrap();
        } else {
            fs::write(&library, "nope = [\n").unwrap();
        }
        pty.send("y");
        pty.expect("error: ");
        pty.expect(said);
        let (status, seen) = pty.finish();
        assert_eq!(status.code(), Some(1));
        assert!(!seen.contains("has Steam number"), "{}", seen.raw());
        let left = fs::read_to_string(library).ok();
        assert_eq!(left.as_deref(), (!is_gone).then_some("nope = [\n"));
    }
}
