//! One game's rating against the stand-in server.

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::TIME_LIMIT;
use super::super::request::Address;
use super::super::saved::{self, StoreId};
use super::super::tests::server::{Reply, Server};
use super::super::{NumberFrom, Rating, Tier};
use super::*;
use crate::config::EnvironmentConfig;
use crate::library::AppId;

const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";
const GOG: &str = "gog_id = \"1\"\n";

struct Fixture {
    _root: TempDir,
    paths: Paths,
}

fn config(more: &str) -> EnvironmentConfig {
    let text = format!("schema_version = 1\n{WINE}{more}");
    EnvironmentConfig::parse(Path::new("/x/game.toml"), &text).unwrap()
}

fn body(value: &Value) -> Reply {
    Reply::new(200, &[], value.to_string().as_bytes())
}

/// Number 7 is the game's on Steam, and gold.
fn answer(target: &str) -> Reply {
    if target.starts_with("/gamesdb.gog.com/") {
        body(&json!({
            "external_id": "1", "platform_id": "gog", "title": {"*": "One"},
            "game": {
                "developers": [{"name": "Them"}],
                "releases": [{"platform_id": "steam", "external_id": "7"}],
            },
        }))
    } else if target.starts_with("/www.protondb.com/") {
        body(&json!({"tier": "gold", "trendingTier": "platinum", "total": 9}))
    } else {
        body(&json!({"response": {"store_items": [{
            "id": 7, "success": 1, "type": 0, "name": "One", "tagids": [19],
            "basic_info": {"developers": [{"name": "Them"}]},
        }]}}))
    }
}

fn hosts(server: &Server) -> Vec<String> {
    let host = |target: &str| target.split('/').nth(1).unwrap().to_owned();
    let seen = server.seen();
    seen.iter().map(|seen| host(&seen.target)).collect()
}

const STEAM: &str = "api.steampowered.com";
const PROTONDB: &str = "www.protondb.com";

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        Self { _root: root, paths }
    }

    fn online(&self, server: &Server) -> Online {
        let address = Address::select(true, Some(&server.base)).unwrap();
        Online::at(&self.paths, address, Duration::ZERO, TIME_LIMIT).unwrap()
    }

    /// Saves what GamesDB says about the game.
    fn look_up(&self, server: &Server, config: &EnvironmentConfig) {
        let id = Game::new(config, None).store_id().unwrap();
        let end = self.online(server).ask_gamesdb(
            &id,
            &mut |_| true,
            &mut |_| {},
            &mut |_| {},
            &Token::new(),
        );
        assert_eq!(end.unwrap(), End::Done);
    }

    fn ask(&self, server: &Server, game: Game<'_>, is_refresh: bool) -> AskedRating {
        let online = self.online(server);
        let linux = Capabilities::LINUX;
        online
            .ask_rating_on(linux, game, None, is_refresh, &mut |_| {}, &Token::new())
            .unwrap()
    }

    fn need(&self, game: Game<'_>) -> RatingNeed {
        rating_need(&self.paths, game, Timestamp::now())
    }
}

#[track_caller]
fn assert_gold(asked: &AskedRating, from: NumberFrom) {
    let rated = asked.rated.as_ref().unwrap();
    assert_eq!((rated.app_id, rated.from), (7, from));
    let rating = Rating::Rated {
        tier: Tier::Gold,
        recent: Some(Tier::Platinum),
        reports: 9,
    };
    assert_eq!(rated.rating.as_ref().unwrap().rating, rating);
    assert!(asked.problem.is_none(), "{asked:?}");
    assert_eq!(asked.unsaved, None);
}

#[test]
fn a_gog_games_number_is_found_and_then_its_rating_once() {
    let f = Fixture::new();
    let config = config(GOG);
    let game = Game::new(&config, None);
    let server = Server::start(|target, _| answer(target));
    // Nobody has said which numbers it could be.
    assert_eq!(f.need(game), RatingNeed::Nothing);
    f.look_up(&server, &config);
    assert_eq!(f.need(game), RatingNeed::Ask);
    assert_gold(&f.ask(&server, game, false), NumberFrom::Match);
    assert_eq!(f.need(game), RatingNeed::Nothing);
    assert_gold(&f.ask(&server, game, false), NumberFrom::Match);
    assert_eq!(hosts(&server)[1..], [STEAM, PROTONDB]);
    // The match is settled, so only the rating can have changed.
    assert_gold(&f.ask(&server, game, true), NumberFrom::Match);
    assert_eq!(hosts(&server)[3..], [PROTONDB]);
}

#[test]
fn a_given_number_needs_no_search() {
    let f = Fixture::new();
    let config = config("");
    let server = Server::start(|target, _| answer(target));
    assert_eq!(f.need(Game::new(&config, None)), RatingNeed::Nothing);
    let game = Game::new(&config, AppId::parse("7"));
    assert_eq!(f.need(game), RatingNeed::Ask);
    assert_gold(&f.ask(&server, game, false), NumberFrom::You);
    assert_eq!(hosts(&server), [PROTONDB]);
}

#[test]
fn a_game_that_gets_no_rating_isnt_asked_about() {
    let f = Fixture::new();
    let text = "schema_version = 1\nkind = \"native\"\ngog_id = \"1\"\n";
    let native = EnvironmentConfig::parse(Path::new("/x/game.toml"), text).unwrap();
    let server = Server::start(|target, _| answer(target));
    f.look_up(&server, &native);
    let asked = f.ask(&server, Game::new(&native, None), true);
    assert!(asked.rated.is_none() && asked.problem.is_none());
    let windows = config("");
    let game = Game::new(&windows, AppId::parse("7"));
    let online = f.online(&server);
    let mac = Capabilities::MACOS;
    let asked = online.ask_rating_on(mac, game, None, false, &mut |_| {}, &Token::new());
    assert!(asked.unwrap().rated.is_none());
    assert_eq!(server.count(), 1);
}

#[test]
fn a_number_that_failed_waits_and_a_refresh_doesnt() {
    let f = Fixture::new();
    let config = config(GOG);
    let game = Game::new(&config, None);
    let server = Server::start(|target, before| {
        if before == 1 {
            Reply::new(500, &[], b"")
        } else {
            answer(target)
        }
    });
    f.look_up(&server, &config);
    let asked = f.ask(&server, game, false);
    let Some(RatingProblem::Failed { ask_again, .. }) = asked.problem else {
        panic!("{asked:?}")
    };
    let saved = saved::load(&f.paths, &StoreId::steam(7), Language::English);
    assert_eq!(ask_again, saved.unwrap().ask_again);
    assert_eq!(f.need(game), RatingNeed::Later(ask_again));
    let asked = f.ask(&server, game, false);
    assert!(matches!(asked.problem, Some(RatingProblem::Later(at)) if at == ask_again));
    assert_eq!(server.count(), 2);
    assert_gold(&f.ask(&server, game, true), NumberFrom::Match);
    assert_eq!(hosts(&server)[2..], [STEAM, PROTONDB]);
}

#[test]
fn a_rating_that_failed_waits_and_a_saved_one_stays() {
    let f = Fixture::new();
    let config = config("");
    let game = Game::new(&config, AppId::parse("7"));
    let server = Server::start(|target, before| {
        if before == 1 {
            answer(target)
        } else {
            Reply::new(500, &[], b"")
        }
    });
    let asked = f.ask(&server, game, false);
    let Some(RatingProblem::Failed { ask_again, .. }) = asked.problem else {
        panic!("{asked:?}")
    };
    assert_eq!(f.need(game), RatingNeed::Later(ask_again));
    let asked = f.ask(&server, game, false);
    assert!(matches!(asked.problem, Some(RatingProblem::Later(at)) if at == ask_again));
    assert_eq!(server.count(), 1);
    assert_gold(&f.ask(&server, game, true), NumberFrom::You);
    let asked = f.ask(&server, game, true);
    assert!(matches!(asked.problem, Some(RatingProblem::Failed { .. })));
    assert!(asked.rated.unwrap().rating.is_some());
    assert_eq!(f.need(game), RatingNeed::Nothing);
}

#[test]
fn a_source_that_says_to_slow_down_is_named() {
    for (limited, source) in [(STEAM, Source::Steam), (PROTONDB, Source::ProtonDb)] {
        let f = Fixture::new();
        let config = config(GOG);
        let server = Server::start(move |target, _| {
            if target.contains(limited) {
                Reply::new(429, &[], b"")
            } else {
                answer(target)
            }
        });
        f.look_up(&server, &config);
        let asked = f.ask(&server, Game::new(&config, None), false);
        let Some(RatingProblem::Stopped { source: told, end }) = asked.problem else {
            panic!("{asked:?}")
        };
        assert_eq!(told, source);
        assert!(matches!(end, End::SlowDown { .. }), "{end:?}");
    }
}

#[test]
fn an_answer_that_cant_be_saved_is_still_shown() {
    let f = Fixture::new();
    let folder = f.paths.details_dir();
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(folder, "not a folder").unwrap();
    let config = config("");
    let server = Server::start(|target, _| answer(target));
    let asked = f.ask(&server, Game::new(&config, AppId::parse("7")), false);
    assert!(asked.unsaved.is_some());
    assert!(asked.rated.unwrap().rating.is_some());
}
