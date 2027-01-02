use std::fs;

use jiff::SignedDuration;
use tempfile::TempDir;

use super::super::genre::Genre;
use super::super::saved::{Said, keep};
use super::super::steam;
use super::*;
use crate::config::EnvironmentConfig;

const STEAM: &str = "schema_version = 1\nkind = \"proxied\"\nlauncher = \"steam\"\napp_id = ";
const NATIVE: &str = "schema_version = 1\nkind = \"native\"\n";
const WINE: &str = "schema_version = 1\nrunner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";

struct Fixture {
    _root: TempDir,
    paths: Paths,
}

fn now() -> Timestamp {
    "2027-01-15T12:00:00Z".parse().unwrap()
}

fn config(text: &str) -> EnvironmentConfig {
    EnvironmentConfig::parse("/x/game.toml".as_ref(), text).unwrap()
}

fn hades() -> EnvironmentConfig {
    config(&format!("{STEAM}\"1145360\""))
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        Self { _root: root, paths }
    }

    fn keep(&self, language: Language, record: Record, hours_ago: i64) {
        let at = now() - SignedDuration::from_hours(hours_ago);
        let id = StoreId::steam(1145360);
        keep(&self.paths, &id, language, Said::about(record), at);
    }

    fn details(&self, language: Language) -> Option<Details> {
        self.show(&hades(), language).details
    }

    fn show(&self, config: &EnvironmentConfig, language: Language) -> Shown {
        let game = Game::new(config, None);
        show(&self.paths, game, "Hades", language, now())
    }

    fn save_product(&self, id: u64, holds: u64, slug: &str) {
        let product = serde_json::json!({
            "fetched_at": 0,
            "product": {
                "id": holds, "title": "T", "slug": slug, "game_type": null,
                "compatibility": {"windows": true, "mac": false, "linux": false},
                "languages": {},
                "images": {
                    "background": null, "logo": null, "logo2x": null, "icon": null,
                    "sidebar_icon": null, "sidebar_icon2x": null,
                },
                "installers": [], "patches": [], "dlc_ids": [], "dlcs": [],
            },
        });
        let path = self.paths.gog_product_cache(id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, product.to_string()).unwrap();
    }
}

fn record(text: &str, tags: &[u32]) -> Record {
    Record {
        summary: Some(text.into()),
        tags: tags.to_vec(),
        ..Record::default()
    }
}

#[test]
fn a_real_answer_shows_whole() {
    let f = Fixture::new();
    let answer = include_bytes!("../../../tests/steam-fixtures/english.json");
    let Said::Known(record) = steam::parse(answer, &[1145360]).unwrap().remove(0).1 else {
        panic!("not found");
    };
    f.keep(Language::English, *record, 0);
    let details = f.details(Language::English).unwrap();
    assert_eq!(details.source, Source::Steam);
    assert_eq!(details.language, Language::English);
    assert_eq!(details.fetched, now());
    assert_eq!(details.developers, ["Supergiant Games"]);
    assert_eq!(details.publishers, ["Supergiant Games"]);
    assert_eq!(
        details.genres.known,
        [Genre::Action, Genre::Rpg, Genre::Indie, Genre::HackAndSlash]
    );
    assert!(details.genres.others.is_empty());
    assert_eq!(details.day, Some(Day::OnSteamSince(date(2019, 12, 10))));
    assert!(details.summary.unwrap().starts_with("Defy the god"));
}

#[test]
fn the_own_language_goes_before_english_and_no_other_shows() {
    let f = Fixture::new();
    let text = |language| Some(f.details(language)?.summary.unwrap());
    assert_eq!(text(Language::German), None);
    f.keep(Language::German, record("deutsch", &[]), 5);
    assert_eq!(text(Language::German).as_deref(), Some("deutsch"));
    assert_eq!(text(Language::English), None);
    f.keep(Language::English, record("english", &[]), 0);
    assert_eq!(text(Language::German).as_deref(), Some("deutsch"));
    assert_eq!(text(Language::English).as_deref(), Some("english"));
}

#[test]
fn english_stands_in_for_a_language_without_a_good_copy() {
    let f = Fixture::new();
    f.keep(Language::English, record("english", &[]), 0);
    let id = StoreId::steam(1145360);
    keep(&f.paths, &id, Language::German, Said::Unknown, now());
    let details = f.details(Language::German).unwrap();
    assert_eq!(details.summary.as_deref(), Some("english"));
    assert_eq!(details.language, Language::English);
}

#[test]
fn genres_come_from_the_newest_copy_in_both_languages() {
    for (english_ago, german_ago, expected) in [(2, 1, Genre::Racing), (1, 2, Genre::Action)] {
        let f = Fixture::new();
        f.keep(Language::English, record("english", &[19]), english_ago);
        f.keep(Language::German, record("deutsch", &[699]), german_ago);
        for (language, text) in [
            (Language::English, "english"),
            (Language::German, "deutsch"),
        ] {
            let details = f.details(language).unwrap();
            assert_eq!(details.genres.known, [expected]);
            assert_eq!(details.summary.as_deref(), Some(text));
        }
        // A newer failure is no newer copy.
        let id = StoreId::steam(1145360);
        let failed = Said::Failed(crate::text::Text::plain("no"));
        keep(&f.paths, &id, Language::English, failed, now());
        assert_eq!(
            f.details(Language::English).unwrap().genres.known,
            [expected]
        );
    }
}

#[test]
fn genres_need_no_copy_in_a_language_that_shows() {
    let f = Fixture::new();
    let id = StoreId::steam(1145360);
    assert_eq!(genres(&f.paths, &id), Genres::default());
    f.keep(Language::German, record("deutsch", &[699]), 2);
    assert_eq!(f.details(Language::English), None);
    assert_eq!(genres(&f.paths, &id).known, [Genre::Racing]);
    f.keep(Language::English, record("english", &[19]), 1);
    assert_eq!(genres(&f.paths, &id).known, [Genre::Action]);
}

#[test]
fn a_copy_in_a_language_that_isnt_shown_gives_only_its_genres() {
    let f = Fixture::new();
    let shown = |config: &EnvironmentConfig| f.show(config, Language::English);
    assert_eq!(shown(&hades()).known(), None);
    let german = Record {
        developers: vec!["A".into()],
        released: Some(date(2020, 1, 2)),
        ..record("deutsch", &[699])
    };
    f.keep(Language::German, german, 2);
    let only = shown(&hades());
    let genres = Genres {
        known: vec![Genre::Racing],
        others: Vec::new(),
    };
    let expected = Details {
        source: Source::Steam,
        language: Language::German,
        fetched: now() - SignedDuration::from_hours(2),
        summary: None,
        genres,
        developers: Vec::new(),
        publishers: Vec::new(),
        day: None,
    };
    assert_eq!(only.known(), Some(&expected));
    // One that's shown has its text too.
    f.keep(Language::English, record("english", &[]), 3);
    let both = shown(&hades());
    assert_eq!(both.known().unwrap().summary.as_deref(), Some("english"));
    assert_eq!(both.known().unwrap().genres.known, [Genre::Racing]);
    // And without a genre there's nothing.
    let f = Fixture::new();
    f.keep(Language::German, record("deutsch", &[1]), 0);
    assert_eq!(f.show(&hades(), Language::English).known(), None);
}

#[test]
fn the_day_is_a_release_only_when_its_known_to_be_one() {
    let on = |released: Option<Date>, on_steam: Option<Date>| {
        let record = Record {
            released,
            on_steam,
            ..Record::default()
        };
        day(&record, now())
    };
    let old = date(1997, 3, 1);
    let new = date(2020, 9, 17);
    let today = date(2027, 1, 15);
    let ahead = date(2027, 1, 16);
    for (released, on_steam, expected) in [
        (None, None, None),
        (None, Some(new), Some(Day::OnSteamSince(new))),
        (Some(old), Some(new), Some(Day::Released(old))),
        (Some(new), None, Some(Day::Released(new))),
        // Half-Life's.
        (None, Some(old), Some(Day::Released(old))),
        (
            None,
            Some(date(2003, 9, 11)),
            Some(Day::Released(date(2003, 9, 11))),
        ),
        (
            None,
            Some(STEAM_OPENED),
            Some(Day::OnSteamSince(STEAM_OPENED)),
        ),
        (None, Some(today), Some(Day::OnSteamSince(today))),
        (None, Some(ahead), None),
        (Some(ahead), None, None),
        (Some(ahead), Some(new), Some(Day::OnSteamSince(new))),
        (Some(old), Some(ahead), Some(Day::Released(old))),
    ] {
        assert_eq!(
            on(released, on_steam),
            expected,
            "{released:?} {on_steam:?}"
        );
    }
}

#[test]
fn a_game_without_a_store_id_has_only_the_search() {
    let f = Fixture::new();
    let shown = f.show(&config(WINE), Language::English);
    assert_eq!(shown.details, None);
    assert_eq!(shown.links.store, None);
    assert_eq!(
        shown.links.pcgamingwiki,
        "https://www.pcgamingwiki.com/w/index.php?search=Hades"
    );
}

#[test]
fn a_title_survives_the_search_whole() {
    let title = "Tom & Jerry #1: 100% a=b?+\u{e9}\n";
    let url = Url::parse(&search(title)).unwrap();
    assert_eq!(url.host_str(), Some("www.pcgamingwiki.com"));
    assert_eq!(url.fragment(), None);
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    assert_eq!(pairs, [("search".to_owned(), title.to_owned())]);
}

#[test]
fn protondbs_page_is_the_numbers_or_a_search_for_the_title() {
    let title = "Tom & Jerry #1: 100% a=b?+\u{e9}\n";
    assert_eq!(
        protondb_page(Some(620), title),
        "https://www.protondb.com/app/620"
    );
    let url = Url::parse(&protondb_page(None, title)).unwrap();
    assert_eq!(url.host_str(), Some("www.protondb.com"));
    assert_eq!((url.path(), url.fragment()), ("/search", None));
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    assert_eq!(pairs, [("q".to_owned(), title.to_owned())]);
}

#[test]
fn each_store_has_its_own_page() {
    let f = Fixture::new();
    let page = |config: &EnvironmentConfig| f.show(config, Language::English).links.store;
    assert_eq!(
        page(&hades()).as_deref(),
        Some("https://store.steampowered.com/app/1145360")
    );
    assert_eq!(page(&config(&format!("{STEAM}\"../x\""))), None);
    assert_eq!(page(&config(&format!("{WINE}epic_id = \"Min\""))), None);
}

#[test]
fn gogs_page_needs_the_same_games_saved_product_and_a_plain_slug() {
    let f = Fixture::new();
    let game = config(&format!("{NATIVE}gog_id = \"7\""));
    let page = || f.show(&game, Language::English).links.store;
    assert_eq!(page(), None);
    // However old it is.
    f.save_product(7, 7, "the_witcher-3");
    assert_eq!(
        page().as_deref(),
        Some("https://www.gog.com/game/the_witcher-3")
    );
    for slug in ["", "../x", "a/b", "a?b", "a b", "\u{e9}", "a.b"] {
        f.save_product(7, 7, slug);
        assert_eq!(page(), None, "{slug}");
    }
    f.save_product(7, 8, "other");
    assert_eq!(page(), None);
}

#[test]
fn gamesdb_details_show_in_english_whatever_is_asked_for() {
    let f = Fixture::new();
    let id = StoreId::new(Store::Gog, "7").unwrap();
    let saved = Record {
        developers: vec!["A\u{1b}\u{202e}B".into(), " ".into()],
        ..record("english", &[])
    };
    keep(&f.paths, &id, Language::English, Said::about(saved), now());
    let game = config(&format!("{NATIVE}gog_id = \"7\""));
    let details = f.show(&game, Language::German).details.unwrap();
    assert_eq!(details.source, Source::GamesDb);
    assert_eq!(details.language, Language::English);
    assert_eq!(details.developers, ["AB"]);
}

#[test]
fn what_just_came_goes_before_the_file_and_needs_none() {
    let f = Fixture::new();
    let fresh = |text: &str, tag| Saved {
        copy: Some(GoodCopy {
            fetched: now(),
            record: record(text, &[tag]),
        }),
        failures: 0,
        ask_again: now(),
        is_unknown: false,
    };
    let shown = |config: &EnvironmentConfig, language, saved: Option<&Saved>| {
        let game = Game::new(config, None);
        let shown = show_with(&f.paths, game, "Hades", language, saved, now());
        let details = shown.details.unwrap();
        (
            details.language,
            details.summary.unwrap(),
            details.genres.known,
        )
    };
    let new = fresh("new", 19);
    let expected = |language, genre| (language, "new".to_owned(), vec![genre]);
    // GamesDB's is English whatever was asked for.
    let gog = config(&format!("{NATIVE}gog_id = \"1\"\n"));
    assert_eq!(
        shown(&gog, Language::German, Some(&new)),
        expected(Language::English, Genre::Action)
    );
    f.keep(Language::German, record("old", &[699]), 0);
    assert_eq!(
        shown(&hades(), Language::German, Some(&new)),
        expected(Language::German, Genre::Action)
    );
    assert_eq!(shown(&hades(), Language::German, None).1, "old");
}

#[test]
fn details_are_empty_when_nothing_in_them_can_be_shown() {
    let f = Fixture::new();
    let is_empty = |record: Record| {
        f.keep(Language::English, record, 0);
        f.details(Language::English).unwrap().is_empty()
    };
    assert!(is_empty(Record {
        tags: vec![1],
        ..Record::default()
    }));
    let day = Some(date(2020, 1, 2));
    let names = || vec!["A".to_owned()];
    for record in [
        record("text", &[]),
        Record {
            tags: vec![19],
            ..Record::default()
        },
        Record {
            developers: names(),
            ..Record::default()
        },
        Record {
            publishers: names(),
            ..Record::default()
        },
        Record {
            released: day,
            ..Record::default()
        },
        Record {
            genres: vec![wineo_gog::gamesdb::Named {
                id: Some(1),
                name: "Card".into(),
            }],
            ..Record::default()
        },
    ] {
        assert!(!is_empty(record.clone()), "{record:?}");
    }
}

#[test]
fn a_saved_summary_of_nothing_isnt_shown() {
    let f = Fixture::new();
    f.keep(Language::English, record(" \u{202e}\n", &[19]), 0);
    let shown = f.show(&hades(), Language::English);
    let known = shown.known().unwrap();
    assert_eq!(known.summary, None);
    assert_eq!(known.genres.known, [Genre::Action]);
    f.keep(Language::English, record(" \u{202e}\n", &[]), 0);
    assert_eq!(f.show(&hades(), Language::English).known(), None);
}

#[test]
fn a_game_added_by_hand_shows_what_steam_says_about_its_number() {
    let f = Fixture::new();
    f.keep(Language::English, record("Escape.", &[19]), 1);
    let plain = config(WINE);
    let given = crate::library::AppId::parse("1145360");
    let game = Game::new(&plain, given);
    let shown = show(&f.paths, game, "My game", Language::English, now());
    let details = shown.details.unwrap();
    assert_eq!(details.source, Source::Steam);
    assert_eq!(details.summary.as_deref(), Some("Escape."));
    assert_eq!(
        shown.links.store.as_deref(),
        Some("https://store.steampowered.com/app/1145360")
    );
    assert!(shown.links.pcgamingwiki.ends_with("search=My+game"));
    assert_eq!(f.show(&plain, Language::English).details, None);

    // A GOG game's details stay GOG's.
    let gog = config(&format!("{WINE}gog_id = \"1\"\n"));
    let shown = show(
        &f.paths,
        Game::new(&gog, given),
        "Hades",
        Language::English,
        now(),
    );
    assert_eq!((shown.details, shown.links.store), (None, None));
}
