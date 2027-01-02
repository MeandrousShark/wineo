//! The fill getting the anti-cheat list.

use super::super::super::anticheat::{AntiCheatWarning, accept_warning, warned};
use super::*;

const LIST: &str = "/raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/HEAD/games.json";
const REAL: &[u8] = include_bytes!("../../../../tests/anticheat-fixtures/games.json");

/// A library whose owner said yes, with no list yet.
fn without_list() -> Fixture {
    let f = Fixture::new();
    fs::remove_dir_all(f.paths.details_dir()).unwrap();
    f
}

fn finds_all(target: &str) -> Reply {
    if target == LIST {
        Reply::new(200, &[("ETag", "\"one\"")], REAL)
    } else {
        finds(target)
    }
}

fn server() -> Server {
    Server::start(|target, _| finds_all(target))
}

fn all_requests(server: &Server) -> Vec<String> {
    let seen = server.seen().into_iter();
    seen.map(|seen| match &seen.target {
        target if target == LIST => "list".to_owned(),
        target => asked(target),
    })
    .collect()
}

fn add_config(f: &Fixture, name: &str, config: &str) {
    let file = f.paths.environment_config(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("schema_version = 1\n{config}")).unwrap();
}

const VALORANT: &str =
    "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\ntitle = \"Valorant\"\n";

fn warning(f: &Fixture, name: &str) -> Option<AntiCheatWarning> {
    let environment = Environment::load(&f.paths, name).unwrap();
    let library = library::load(&f.paths);
    let entry = library.environments.get(name).cloned().unwrap_or_default();
    warned(
        &f.paths,
        &environment,
        &entry,
        || "Valorant".into(),
        || None,
    )
}

#[test]
fn the_list_comes_first_and_then_every_week() {
    let f = without_list();
    f.add("s", "steam:1");
    f.add("g", "gog:2");
    let server = server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["list", "steam:1", "gog:2"]);
    assert_eq!(fill.progress(), Some(count(2, 2)), "it counts as no game");
    f.run(&mut f.fill(&server));
    assert_eq!(server.count(), 3);
}

#[test]
fn a_panel_still_goes_ahead_and_the_list_has_the_next_turn() {
    let f = without_list();
    f.add("a", "gog:1");
    f.add("b", "gog:2");
    f.open(Some("a"));
    let server = server();
    f.run(&mut f.fill(&server));
    assert_eq!(all_requests(&server), ["gog:1", "list", "gog:2"]);

    // One that opens while the list waits for its turn.
    let f = without_list();
    f.add("a", "gog:1");
    let server = self::server();
    let mut fill = f.fill(&server);
    turn_changing(&f, &mut fill, GAP_OVER, &|| f.open(Some("a")));
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["gog:1", "list"]);
}

#[test]
fn it_is_for_games_that_can_be_warned_about() {
    let asks = |kind: &str, capabilities| {
        let f = without_list();
        add_config(&f, "game", kind);
        let server = server();
        let mut fill = f.fill(&server);
        fill.capabilities = capabilities;
        f.run(&mut fill);
        all_requests(&server)
    };
    // One without a store id too, which the list may know by its title.
    assert_eq!(asks(VALORANT, Capabilities::LINUX), ["list"]);
    assert!(asks(VALORANT, Capabilities::MACOS).is_empty());
    assert!(asks("kind = \"native\"\n", Capabilities::LINUX).is_empty());
}

#[test]
fn nothing_is_asked_without_a_clear_yes_or_from_a_portable_folder() {
    let f = without_list();
    let server = server();
    add_config(&f, "game", VALORANT);
    for answer in [
        "",
        "[details]\nlookup = false\n",
        "[details]\nlookup = \"true\"\n",
        "[details]\nlookup = true\nlookup = true\n",
    ] {
        f.write_library(answer);
        assert_eq!(f.run(&mut f.fill(&server)), Next::Off, "{answer}");
    }

    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let lookup = |key: &str| (key == "HOME").then(|| home.clone().into());
    let paths = Paths::select(lookup, Some(root.path())).unwrap();
    library::set_details_lookup(&paths, true).unwrap();
    let file = paths.environment_config("game");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("schema_version = 1\n{VALORANT}")).unwrap();
    let mut fill = fill_at(&paths, &server, Duration::ZERO);
    fill.refresh();
    let wants = || f.wants.lock().unwrap().clone();
    assert_eq!(fill.turn(&wants, &Token::new()).unwrap(), Next::Off);
    assert_eq!(server.count(), 0);
}

#[test]
fn a_no_while_it_waits_sends_nothing_and_one_while_it_is_out_drops_it() {
    for after in 1..=GAP_OVER {
        let f = without_list();
        add_config(&f, "game", VALORANT);
        let server = server();
        let mut fill = f.fill(&server);
        let off = || {
            library::set_details_lookup(&f.paths, false).unwrap();
        };
        let (_, looks) = turn_changing(&f, &mut fill, after, &off);
        assert!(looks >= after, "{looks}");
        assert_eq!(server.count(), 0, "{after}");
    }

    let f = without_list();
    add_config(&f, "game", VALORANT);
    let paths = f.paths.clone();
    let server = Server::start(move |target, before| {
        if before == 0 {
            library::set_details_lookup(&paths, false).unwrap();
        }
        finds_all(target)
    });
    let mut fill = f.fill(&server);
    f.turn(&mut fill);
    assert_eq!(server.count(), 1);
    assert_eq!(warning(&f, "game"), None);
    library::set_details_lookup(&f.paths, true).unwrap();
    f.run(&mut fill);
    assert_eq!(server.count(), 2);
    assert!(warning(&f, "game").is_some());
}

#[test]
fn a_list_that_fails_or_has_to_wait_holds_nothing_up() {
    for (status, waiting) in [(500, None), (429, Some(Source::GitHub))] {
        let f = without_list();
        f.add("g", "gog:1");
        let server = Server::start(move |target, _| match target {
            LIST => Reply::new(status, &[], b""),
            _ => finds(target),
        });
        let mut fill = f.fill(&server);
        f.run(&mut fill);
        assert_eq!(all_requests(&server), ["list", "gog:1"], "{status}");
        let waits = fill.waiting().first().map(|waiting| waiting.source);
        assert_eq!(waits, waiting);
    }
}

#[test]
fn a_list_that_cannot_be_saved_stops_it() {
    let f = without_list();
    f.add("g", "gog:1");
    fs::create_dir_all(f.paths.details_dir().join("anticheat.json/in the way")).unwrap();
    let server = server();
    let next = f.turn(&mut f.fill(&server));
    assert!(matches!(next, Next::Stuck(_)), "{next:?}");
    assert_eq!(server.count(), 1);
}

#[test]
fn looking_for_a_warning_and_accepting_it_never_asks() {
    let f = without_list();
    add_config(&f, "game", VALORANT);
    let server = server();
    assert_eq!(warning(&f, "game"), None);
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(server.count(), 1);
    let about = warning(&f, "game").unwrap().about;
    accept_warning(&f.paths, &about).unwrap();
    assert!(warning(&f, "game").unwrap().is_accepted);
    assert_eq!(server.count(), 1);
}

#[test]
fn a_title_that_changes_and_changes_back_is_noticed_when_the_library_is_read() {
    let f = without_list();
    add_config(&f, "game", VALORANT);
    let server = server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    let about = warning(&f, "game").unwrap().about;
    accept_warning(&f.paths, &about).unwrap();
    fill.look_again();
    fill.refresh();
    assert!(warning(&f, "game").unwrap().is_accepted);
    add_config(&f, "game", &VALORANT.replace("Valorant", "Something else"));
    fill.look_again();
    fill.refresh();
    add_config(&f, "game", VALORANT);
    assert!(!warning(&f, "game").unwrap().is_accepted);
}
