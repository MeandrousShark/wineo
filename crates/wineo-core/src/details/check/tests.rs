//! The check against the stand-in server.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::TIME_LIMIT;
use super::super::request::Address;
use super::super::saved::{self, StoreId};
use super::super::steam_title;
use super::super::tests::server::{Reply, Server};
use super::*;
use crate::library;

const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";

struct Fixture {
    _root: TempDir,
    paths: Paths,
}

fn paths_at(root: &Path, portable: bool) -> Paths {
    Paths::from_lookup(|key| match key {
        "HOME" => Some(root.into()),
        "WINEO_PORTABLE_DIR" if portable => Some(root.join("portable").into()),
        _ => None,
    })
    .unwrap()
}

impl Fixture {
    /// Someone who said yes.
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_at(root.path(), false);
        library::set_details_lookup(&paths, true).unwrap();
        Self { _root: root, paths }
    }

    fn check_as(&self, server: &Server, number: &str, language: Language, cancel: &Token) -> Found {
        check_in(&self.paths, server, WINE, number, language, cancel)
            .unwrap()
            .found
    }

    fn check(&self, server: &Server, number: &str) -> Found {
        self.check_as(server, number, Language::English, &Token::new())
    }
}

fn check_in(
    paths: &Paths,
    server: &Server,
    config: &str,
    number: &str,
    language: Language,
    cancel: &Token,
) -> Result<Check> {
    let config = format!("schema_version = 1\n{config}");
    let config = EnvironmentConfig::parse(Path::new("/x/game.toml"), &config).unwrap();
    let online = || {
        let address = Address::select(true, Some(&server.base)).unwrap();
        Online::at(paths, address, Duration::ZERO, TIME_LIMIT)
    };
    check_with(
        online,
        Asker::App,
        paths,
        &config,
        number,
        language,
        &mut |_| {},
        cancel,
    )
}

fn items(item: &Value) -> Reply {
    let body = json!({"response": {"store_items": [item]}});
    Reply::new(200, &[], body.to_string().as_bytes())
}

fn item(kind: u32, name: &str) -> Value {
    json!({"id": 7, "success": 1, "type": kind, "name": name, "tagids": [19]})
}

fn answering(item: Value) -> Server {
    Server::start(move |_, _| items(&item))
}

fn why(found: Found) -> NotAsked {
    match found {
        Found::NotAsked(why) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_game_has_its_title_and_what_steam_said_is_kept_but_nothing_is_given() {
    let f = Fixture::new();
    let server = answering(item(0, "Hades\u{7}"));
    let before = fs::read_to_string(f.paths.library_file()).unwrap();
    let check = check_in(
        &f.paths,
        &server,
        WINE,
        "7",
        Language::German,
        &Token::new(),
    );
    let title = "Hades".to_owned();
    assert_eq!(
        check.unwrap(),
        Check {
            app_id: AppId::parse("7").unwrap(),
            found: Found::Game { title }
        }
    );
    assert_eq!(server.count(), 1);
    assert!(server.seen()[0].target.contains("german"));
    assert!(saved::load(&f.paths, &StoreId::steam(7), Language::German).is_some());
    let after = fs::read_to_string(f.paths.library_file()).unwrap();
    assert_eq!(after, before);
}

#[test]
fn a_number_steam_does_not_show_is_up_to_the_user() {
    let f = Fixture::new();
    let server = answering(json!({"id": 7, "success": 15}));
    assert_eq!(f.check(&server, "7"), Found::NotShown);
}

#[test]
fn a_dlc_and_a_demo_are_not_games() {
    for kind in [4, 1] {
        let f = Fixture::new();
        let server = answering(item(kind, "Hades Extra"));
        assert_eq!(f.check(&server, "7"), Found::NotAGame, "{kind}");
    }
}

#[test]
fn an_answer_that_does_not_say_what_it_is_leaves_it_unchecked() {
    let mut without = item(0, "Hades");
    without.as_object_mut().unwrap().remove("type");
    for item in [without, item(0, " ")] {
        let f = Fixture::new();
        let server = answering(item);
        assert!(matches!(why(f.check(&server, "7")), NotAsked::Failed(_)));
    }
}

#[test]
fn it_is_unchecked_when_steam_fails_or_has_to_wait() {
    let f = Fixture::new();
    let server = Server::start(|_, before| match before {
        0 => Reply::new(500, &[], b""),
        _ => Reply::new(429, &[], b""),
    });
    assert!(matches!(why(f.check(&server, "7")), NotAsked::Failed(_)));
    // Someone asked, so a failure a moment ago is no reason not to try.
    let slow_down = why(f.check(&server, "7"));
    assert!(
        matches!(slow_down, NotAsked::Waiting(End::SlowDown { .. })),
        "{slow_down:?}"
    );
    let paused = why(f.check(&server, "7"));
    assert!(
        matches!(paused, NotAsked::Waiting(End::Paused { .. })),
        "{paused:?}"
    );
    assert_eq!(server.count(), 2);
}

#[test]
fn it_is_unchecked_when_no_request_can_be_made() {
    let f = Fixture::new();
    let server = answering(item(0, "Hades"));
    // Where the turns are kept.
    let turns = f.paths.details_turns();
    fs::create_dir_all(&turns).unwrap();
    let stuck = why(f.check(&server, "7"));
    assert!(matches!(stuck, NotAsked::Stuck(_)), "{stuck:?}");
    assert_eq!(server.count(), 0);
}

#[test]
fn nothing_is_asked_after_a_no_without_an_answer_or_in_a_portable_folder() {
    let root = tempfile::tempdir().unwrap();
    let config = format!("schema_version = 1\n{WINE}");
    let config = EnvironmentConfig::parse(Path::new("/x/game.toml"), &config).unwrap();
    for (portable, lookup) in [(false, None), (false, Some(false)), (true, Some(true))] {
        let paths = paths_at(root.path(), portable);
        if let Some(lookup) = lookup {
            library::set_details_lookup(&paths, lookup).unwrap();
        }
        // It doesn't even wait for a turn.
        let online = || panic!("{portable} {lookup:?}");
        let english = Language::English;
        let token = Token::new();
        let check = check_with(
            online,
            Asker::App,
            &paths,
            &config,
            "7",
            english,
            &mut |_| {},
            &token,
        );
        assert_eq!(why(check.unwrap().found), NotAsked::Off);
    }
}

#[test]
fn a_no_on_the_way_is_not_a_cancel_and_keeps_nothing() {
    let f = Fixture::new();
    let paths = Arc::new(f.paths.clone());
    let server = Server::start(move |_, _| {
        library::set_details_lookup(&paths, false).unwrap();
        items(&item(0, "Hades"))
    });
    assert_eq!(why(f.check(&server, "7")), NotAsked::Off);
    assert_eq!(
        saved::load(&f.paths, &StoreId::steam(7), Language::English),
        None
    );
}

#[test]
fn a_cancel_is_never_taken_for_unchecked() {
    let f = Fixture::new();
    let server = answering(item(0, "Hades"));
    let token = Token::new();
    token.cancel();
    let found = f.check_as(&server, "7", Language::English, &token);
    assert_eq!(found, Found::Canceled);
    assert_eq!(server.count(), 0);

    // And so is one that comes once the answer is there.
    let token = Token::new();
    let other = token.clone();
    let server = Server::start(move |_, _| {
        other.cancel();
        items(&item(0, "Hades"))
    });
    let found = f.check_as(&server, "7", Language::English, &token);
    assert_eq!(found, Found::Canceled);
}

#[test]
fn what_is_no_number_or_no_game_for_one_is_refused_before_asking() {
    let f = Fixture::new();
    let server = answering(item(0, "Hades"));
    let check = |config, number| {
        let english = Language::English;
        check_in(&f.paths, &server, config, number, english, &Token::new()).unwrap_err()
    };
    for bad in ["0", "0007", "", "hades", "4294967296"] {
        assert_eq!(
            check(WINE, bad).to_string(),
            format!(
                "invalid Steam number `{bad}`: use only digits, with no 0 in front, up to 4294967295"
            )
        );
    }
    let steam = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"9\"\n";
    for (config, expected) in [
        (steam, NoAppId::Steam),
        ("kind = \"native\"\n", NoAppId::Native),
    ] {
        let error = check(config, "7");
        assert!(matches!(error, Error::AppIdRefused(why) if why == expected));
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn what_is_not_a_game_is_refused_with_only_a_title_and_a_type() {
    let f = Fixture::new();
    let english = include_bytes!("../../../tests/steam-fixtures/english.json");
    let server = Server::start(move |_, _| Reply::new(200, &[], english));
    // Steam Community Items.
    assert_eq!(f.check(&server, "753"), Found::NotAGame);

    let server = answering(json!({"id": 7, "success": 1, "type": 4, "name": "Hades Extra"}));
    assert_eq!(f.check(&server, "7"), Found::NotAGame);
}

#[test]
fn a_game_with_only_a_title_keeps_it_until_there_is_more() {
    let f = Fixture::new();
    let server = Server::start(|_, before| match before {
        0 => items(&json!({"id": 7, "success": 1, "type": 0, "name": "Hades"})),
        1 => Reply::new(500, &[], b""),
        2 => items(&json!({"id": 7, "success": 15})),
        _ => items(&item(0, "Hades II")),
    });
    let title = || steam_title(&f.paths, AppId::parse("7").unwrap(), Language::English);
    let hades = || Some("Hades".to_owned());
    let found = Found::Game {
        title: "Hades".into(),
    };
    assert_eq!(f.check(&server, "7"), found);
    assert_eq!(title(), hades());
    assert!(matches!(why(f.check(&server, "7")), NotAsked::Failed(_)));
    assert_eq!(title(), hades());
    assert_eq!(f.check(&server, "7"), Found::NotShown);
    assert_eq!(title(), hades());
    f.check(&server, "7");
    assert_eq!(title().as_deref(), Some("Hades II"));
}

#[test]
fn one_steam_shows_without_saying_what_it_is_is_unchecked() {
    let f = Fixture::new();
    for item in [
        json!({"id": 7, "success": 1, "name": "Hades"}),
        json!({"id": 7, "success": 1}),
    ] {
        let server = answering(item);
        assert!(matches!(why(f.check(&server, "7")), NotAsked::Failed(_)));
    }
}

#[test]
fn the_terminal_asks_whatever_the_question_was_answered_and_in_a_portable_folder() {
    let config = format!("schema_version = 1\n{WINE}");
    let config = EnvironmentConfig::parse(Path::new("/x/game.toml"), &config).unwrap();
    for (portable, lookup) in [(false, None), (false, Some(false)), (true, None)] {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_at(root.path(), portable);
        if let Some(lookup) = lookup {
            library::set_details_lookup(&paths, lookup).unwrap();
        }
        let server = answering(item(0, "Hades"));
        let check = |asker| {
            let address = Address::select(true, Some(&server.base)).unwrap();
            let found = check_with(
                || Online::at(&paths, address, Duration::ZERO, TIME_LIMIT),
                asker,
                &paths,
                &config,
                "7",
                Language::English,
                &mut |_| {},
                &Token::new(),
            );
            found.unwrap().found
        };
        assert_eq!(check(Asker::App), Found::NotAsked(NotAsked::Off));
        assert_eq!(server.count(), 0);
        let title = "Hades".to_owned();
        assert_eq!(check(Asker::Terminal), Found::Game { title });
        assert_eq!(server.count(), 1);
    }
}
