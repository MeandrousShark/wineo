//! The match on real answers, and when it's decided.

use serde_json::Value;
use tempfile::TempDir;
use wineo_gog::gamesdb;

use super::super::saved::{Said, keep};
use super::super::{matching, steam};
use super::*;
use crate::text::Text;

const GAMESDB: &str = include_str!("../../../tests/match-fixtures/gamesdb.json");
const STEAM: &[u8] = include_bytes!("../../../tests/match-fixtures/steam.json");
const EN: Language = Language::English;

fn setup() -> (TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    (root, paths)
}

fn answers() -> serde_json::Map<String, Value> {
    serde_json::from_str(GAMESDB).unwrap()
}

/// What GamesDB said about the game with this store and id.
fn game(key: &str) -> (StoreId, Record) {
    let (store, id) = key.split_once(':').unwrap();
    let (store, platform) = match store {
        "gog" => (Store::Gog, gamesdb::Platform::Gog),
        "epic" => (Store::Epic, gamesdb::Platform::Epic),
        _ => (Store::Steam, gamesdb::Platform::Steam),
    };
    let body = answers()[key].to_string();
    let release = gamesdb::parse(body.as_bytes(), platform, id).unwrap();
    (
        StoreId::new(store, id).unwrap(),
        Record::from_gamesdb(release),
    )
}

fn said(number: u32) -> Said {
    let (_, said) = steam::parse(STEAM, &[number]).unwrap().remove(0);
    assert!(!matches!(said, Said::Failed(_)), "{number}");
    said
}

fn on_steam(number: u32) -> Record {
    let Said::Known(record) = said(number) else {
        panic!("{number}");
    };
    *record
}

fn save(paths: &Paths, number: u32, said: Said, at: Timestamp) {
    let (_, unsaved) = keep(paths, &StoreId::steam(number), EN, said, at);
    assert_eq!(unsaved, None);
}

/// Every GOG and Epic game with a number, and the one that's right.
const GAMES: [(&str, Option<u32>); 25] = [
    // GamesDB and Steam name the developer differently.
    ("epic:024016801c114f02b6d4eeb1f5d95091", None),
    ("epic:247a0f0f5803429eb3be2c06f3ea77ff", Some(1_092_660)),
    ("epic:5daeb974a22a435988892319b3a4f476", Some(22_380)),
    ("epic:6684d2b2f9764f5c9c1c59de162c8a8e", Some(1_060_210)),
    // The developer again.
    ("epic:68c214c58f694ae88c2dab6f209b43e4", None),
    ("epic:803f8eed1fc44bf4b696a580193f758c", Some(2_067_160)),
    ("epic:8f2d950a8b1d46048057a62ff13661cd", Some(597_820)),
    ("epic:91bfb663fe7a4b9698ba08bd80549b34", Some(1_593_500)),
    ("epic:CrabEA", Some(526_870)),
    ("epic:Ginger", Some(1_091_500)),
    ("epic:Min", Some(1_145_360)),
    ("epic:Sugar", Some(252_950)),
    ("epic:a5faf668dbaf499c8dc2917bf1c346e5", Some(3_513_350)),
    // Steam's title adds "Complete Edition".
    ("epic:f280b8f51e3c4202af327f6ca6c6b15b", None),
    ("gog:1086743022", Some(521_890)),
    ("gog:1117352613", Some(649_950)),
    ("gog:1207664643", Some(292_030)),
    ("gog:1390579243", Some(379_720)),
    ("gog:1423049311", Some(1_091_500)),
    ("gog:1441704920", Some(2200)),
    // The developer.
    ("gog:1445505773", None),
    ("gog:1517281470", Some(406_970)),
    ("gog:1609812781", Some(895_870)),
    // The developer.
    ("gog:1896187920", None),
    ("gog:2089824097", Some(783_170)),
];

#[test]
fn real_games_get_their_own_number_or_none() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    for (key, right) in GAMES {
        let (id, record) = game(key);
        let numbers = matching::numbers(&record);
        assert!(!numbers.is_empty(), "{key}");
        for number in numbers {
            save(&paths, number, said(number), now);
        }
        keep(&paths, &id, EN, Said::about(record), now);
        assert_eq!(state(&paths, &id, now), State::Decide(right), "{key}");
    }
    let without = answers()
        .keys()
        .filter(|key| !key.starts_with("steam:"))
        .filter(|key| !GAMES.iter().any(|(game, _)| game == key))
        .map(|key| game(key).1)
        .all(|record| matching::numbers(&record).is_empty());
    assert!(without, "every game with a number is in the table");
}

#[test]
fn another_edition_or_a_sequel_is_never_the_game() {
    for (game_id, other) in [
        (7670, 409_710),
        (3970, 480_490),
        (17_470, 1_693_980),
        (43_110, 286_690),
        (400, 620),
        (1_145_360, 1_145_350),
        (20_920, 292_030),
        (49_520, 397_540),
        // Steam's title adds "Director's Cut".
        (20_900, 20_900),
    ] {
        let (_, game) = game(&format!("steam:{game_id}"));
        assert!(!game.developers.is_empty() && !game.titles.is_empty());
        assert!(!matching::is_same(&game, &on_steam(other)), "{game_id}");
    }
    for same in [17_470, 43_110, 400, 1_145_360, 20_920, 49_520] {
        let (_, game) = game(&format!("steam:{same}"));
        assert!(matching::is_same(&game, &on_steam(same)), "{same}");
    }
}

fn record_with(numbers: &[u32]) -> Record {
    Record {
        titles: vec!["Game".into()],
        developers: vec!["Them".into()],
        steam_ids: numbers.iter().map(u32::to_string).collect(),
        ..Record::default()
    }
}

fn is_game(kind: u32) -> Said {
    Said::about(Record {
        kind: Some(kind),
        ..record_with(&[])
    })
}

fn failed() -> Said {
    Said::Failed(Text::plain("no"))
}

fn gog() -> StoreId {
    StoreId::new(Store::Gog, "1").unwrap()
}

fn hours(hours: i64) -> jiff::SignedDuration {
    jiff::SignedDuration::from_hours(hours)
}

#[test]
fn it_is_decided_once_every_number_is_answered_for_and_only_one_counts() {
    use State::{Ask, Decide, Later};
    let now = Timestamp::now();
    let right = || Some((is_game(0), 1));
    let unknown = || Some((Said::Unknown, 1));
    type Answer = Option<(Said, i64)>;
    let cases: Vec<(Answer, Answer, State)> = vec![
        (None, None, Ask(vec![1, 2])),
        (right(), None, Ask(vec![2])),
        (right(), Some((failed(), 0)), Later),
        // A wrong one answered, and the right one may be the one that failed.
        (Some((is_game(4), 1)), Some((failed(), 0)), Later),
        (right(), Some((failed(), 2)), Ask(vec![2])),
        (right(), right(), Decide(None)),
        (right(), unknown(), Decide(Some(1))),
        (unknown(), right(), Decide(Some(2))),
        (unknown(), unknown(), Decide(None)),
        // A demo, DLC, and a collection.
        (right(), Some((is_game(1), 1)), Decide(Some(1))),
        (right(), Some((is_game(4), 1)), Decide(Some(1))),
        (right(), Some((is_game(2), 1)), Decide(Some(1))),
        // An answer that's due is asked for again before it counts.
        (Some((is_game(0), 24 * 31)), unknown(), Ask(vec![1])),
    ];
    for (at, (first, second, expected)) in cases.into_iter().enumerate() {
        let (_root, paths) = setup();
        keep(&paths, &gog(), EN, Said::about(record_with(&[1, 2])), now);
        for (number, answer) in [(1, first), (2, second)] {
            if let Some((said, before)) = answer {
                save(&paths, number, said, now - hours(before));
            }
        }
        assert_eq!(state(&paths, &gog(), now), expected, "case {at}");
    }
}

#[test]
fn a_number_steam_no_longer_shows_does_not_count_by_its_old_answer() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    keep(&paths, &gog(), EN, Said::about(record_with(&[1])), now);
    save(&paths, 1, is_game(0), now - hours(24 * 40));
    save(&paths, 1, Said::Unknown, now);
    assert!(about(&paths, 1).unwrap().copy.is_some());
    assert_eq!(state(&paths, &gog(), now), State::Decide(None));
}

#[test]
fn no_numbers_are_decided_by_without_asking() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    assert_eq!(state(&paths, &gog(), now), State::Settled(None));
    for numbers in [&[][..], &[1, 2, 3, 4, 5, 6]] {
        keep(&paths, &gog(), EN, Said::about(record_with(numbers)), now);
        assert_eq!(state(&paths, &gog(), now), State::Decide(None));
    }
    let own = StoreId::steam(7);
    assert_eq!(state(&paths, &own, now), State::Settled(Some(7)));
    assert_eq!(current(&paths, &own), Some(7));
}

#[test]
fn a_decided_number_goes_by_the_answer_it_came_from() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    let online = Online::new(&paths).unwrap();
    let about_game = |record: Record| {
        keep(&paths, &gog(), EN, Said::about(record), now);
    };
    about_game(record_with(&[1]));
    assert_eq!(online.decide_in_turn(&gog()), Ok(false));
    save(&paths, 1, is_game(0), now);
    assert_eq!(current(&paths, &gog()), None);
    assert_eq!(online.decide_in_turn(&gog()), Ok(true));
    assert_eq!(online.decide_in_turn(&gog()), Ok(false));
    assert_eq!(current(&paths, &gog()), Some(1));

    // The same answer again, or a newer one about the number.
    about_game(record_with(&[1]));
    save(&paths, 1, Said::Unknown, now);
    assert_eq!(state(&paths, &gog(), now), State::Settled(Some(1)));

    for changed in [
        Record {
            summary: Some("New words.".into()),
            ..record_with(&[1])
        },
        record_with(&[2]),
        Record {
            titles: vec!["Other".into()],
            ..record_with(&[1])
        },
        Record {
            developers: vec!["Others".into()],
            ..record_with(&[1])
        },
    ] {
        about_game(changed);
        assert_ne!(state(&paths, &gog(), now), State::Settled(Some(1)));
        assert_eq!(current(&paths, &gog()), Some(1), "the old one stays");
    }
}

#[test]
fn a_reply_with_nothing_in_it_is_decided_as_no_number() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    let online = Online::new(&paths).unwrap();
    let hear = |said: Said| {
        keep(&paths, &gog(), EN, said, now);
    };
    hear(Said::about(record_with(&[1])));
    save(&paths, 1, is_game(0), now);
    assert_eq!(online.decide_in_turn(&gog()), Ok(true));

    // A failure says nothing new.
    hear(failed());
    assert_eq!(state(&paths, &gog(), now), State::Settled(Some(1)));
    assert_eq!(online.decide_in_turn(&gog()), Ok(false));

    let only_a_title = Record {
        titles: vec!["Game".into()],
        ..Record::default()
    };
    hear(Said::about(only_a_title));
    let saved = saved::load(&paths, &gog(), EN).unwrap();
    assert!(saved.is_unknown && saved.copy.is_some());
    assert_eq!(state(&paths, &gog(), now), State::Decide(None));
    // Nor does one before or after it's decided take that back.
    hear(failed());
    assert_eq!(state(&paths, &gog(), now), State::Decide(None));
    assert_eq!(current(&paths, &gog()), Some(1), "the old one stays");
    assert_eq!(online.decide_in_turn(&gog()), Ok(true));
    assert_eq!(current(&paths, &gog()), None);
    hear(failed());
    assert_eq!(state(&paths, &gog(), now), State::Settled(None));

    // The very answer the first one came from.
    hear(Said::about(record_with(&[1])));
    assert_eq!(state(&paths, &gog(), now), State::Decide(Some(1)));
    assert_eq!(online.decide_in_turn(&gog()), Ok(true));
    assert_eq!(current(&paths, &gog()), Some(1));
}

#[test]
fn a_new_summary_has_steams_newer_answer_gone_by() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    let online = Online::new(&paths).unwrap();
    let month_ago = now - hours(24 * 31);
    let about_game = |words: &str, at| {
        let record = Record {
            summary: Some(words.into()),
            ..record_with(&[1])
        };
        keep(&paths, &gog(), EN, Said::about(record), at);
    };
    about_game("Old words.", month_ago);
    save(&paths, 1, is_game(0), now);
    online.decide_in_turn(&gog()).unwrap();
    save(&paths, 1, is_game(0), month_ago);
    about_game("New words.", now);
    assert_eq!(state(&paths, &gog(), now), State::Ask(vec![1]));
    assert_eq!(current(&paths, &gog()), Some(1));
    save(&paths, 1, Said::Unknown, now);
    assert_eq!(online.decide_in_turn(&gog()), Ok(true));
    assert_eq!(current(&paths, &gog()), None);
    assert_eq!(state(&paths, &gog(), now), State::Settled(None));
}

#[test]
fn a_number_is_decided_while_no_other_wineo_can() {
    use rustix::fs::{FlockOperation, flock};
    use std::sync::atomic::{AtomicUsize, Ordering};

    let (_root, paths) = setup();
    let now = Timestamp::now();
    keep(&paths, &gog(), EN, Said::about(record_with(&[1])), now);
    save(&paths, 1, is_game(0), now);
    let (lock, looks) = (
        paths.details_lock(),
        std::sync::Arc::new(AtomicUsize::new(0)),
    );
    let looked = looks.clone();
    // Runs right before the file is written.
    let online = Online::new(&paths).unwrap().only_while(move || {
        let file = std::fs::File::open(&lock).expect("somebody took the lock");
        let taken = flock(&file, FlockOperation::NonBlockingLockExclusive);
        assert_eq!(taken, Err(rustix::io::Errno::WOULDBLOCK));
        looked.fetch_add(1, Ordering::Relaxed);
        true
    });
    assert_eq!(online.decide_number(&gog(), &Token::new()).unwrap(), None);
    assert_eq!(looks.load(Ordering::Relaxed), 1);
    assert_eq!(current(&paths, &gog()), Some(1));

    // Waiting for it can be canceled.
    std::fs::remove_file(path(&paths, &gog())).unwrap();
    let _held = online.turns.hold(&|| {}, &Token::new()).unwrap();
    let token = Token::new();
    token.cancel();
    assert_eq!(online.decide_number(&gog(), &token).unwrap(), None);
    assert_eq!(current(&paths, &gog()), None);
}

#[test]
fn nothing_is_decided_once_canceled_though_the_lock_is_free() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    keep(&paths, &gog(), EN, Said::about(record_with(&[1])), now);
    save(&paths, 1, is_game(0), now);
    let online = Online::new(&paths).unwrap();
    let token = Token::new();
    token.cancel();
    assert_eq!(online.decide_number(&gog(), &token).unwrap(), None);
    assert!(load(&paths, &gog()).is_none());
    assert_eq!(
        online.decide_number(&gog(), &Token::new()).unwrap(),
        None,
        "nothing else was in the way"
    );
    assert!(load(&paths, &gog()).is_some());
}

#[test]
fn nothing_is_decided_after_a_no() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    keep(&paths, &gog(), EN, Said::about(record_with(&[1])), now);
    save(&paths, 1, is_game(0), now);
    let online = Online::new(&paths).unwrap().only_while(|| false);
    assert_eq!(online.decide_in_turn(&gog()), Ok(false));
    assert!(load(&paths, &gog()).is_none());
}

#[test]
fn a_file_about_another_game_or_damaged_is_none() {
    let (_root, paths) = setup();
    let now = Timestamp::now();
    keep(&paths, &gog(), EN, Said::about(record_with(&[1])), now);
    save(&paths, 1, is_game(0), now);
    let online = Online::new(&paths).unwrap();
    online.decide_in_turn(&gog()).unwrap();
    let file = path(&paths, &gog());
    let text = std::fs::read_to_string(&file).unwrap();
    for other in [
        text.replace(r#""store":"gog""#, r#""store":"epic""#),
        text.replace(r#""id":"1""#, r#""id":"2""#),
        // Never one of its numbers, and no longer one.
        text.replace(r#""app_id":1"#, r#""app_id":12"#),
        text.replace(r#""steam_ids":["1"]"#, r#""steam_ids":["2"]"#),
        text[1..].to_owned(),
    ] {
        assert_ne!(other, text);
        std::fs::write(&file, other).unwrap();
        assert_eq!(current(&paths, &gog()), None);
        assert_eq!(state(&paths, &gog(), now), State::Decide(Some(1)));
    }
}
