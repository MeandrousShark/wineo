use std::fs;

use jiff::SignedDuration;
use tempfile::TempDir;

use super::*;

const DOTA: &[u8] = include_bytes!("../../../../wineo-gog/tests/gamesdb-fixtures/steam-570.json");

fn setup() -> (TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    (root, paths)
}

fn now() -> Timestamp {
    "2027-01-15T12:00:00Z".parse().unwrap()
}

fn hours(hours: i64) -> SignedDuration {
    SignedDuration::from_hours(hours)
}

fn known(text: &str) -> Said {
    Said::about(Record {
        summary: Some(text.into()),
        ..Record::default()
    })
}

fn failed() -> Said {
    Said::Failed(Text::plain("no"))
}

fn epic(id: &str) -> StoreId {
    StoreId::new(Store::Epic, id).unwrap()
}

fn text_of(saved: Option<Saved>) -> Option<String> {
    saved?.copy?.record.summary
}

fn files(paths: &Paths) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(paths.details_dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn what_a_source_said_reads_back_whole_and_in_its_own_words() {
    let (_root, paths) = setup();
    let release = gamesdb::parse(DOTA, gamesdb::Platform::Steam, "570").unwrap();
    let record = Record {
        kind: Some(0),
        tags: vec![19, 122],
        on_steam: Some("2013-07-09".parse().unwrap()),
        ..Record::from_gamesdb(release)
    };
    assert_eq!(record.titles, ["Dota 2", "Dota 2"]);
    assert_eq!(record.steam_ids, ["570", "205790"]);
    assert_eq!(record.released, Some("2013-07-09".parse().unwrap()));
    let id = epic("Min");
    let (saved, unsaved) = keep(
        &paths,
        &id,
        Language::English,
        Said::about(record.clone()),
        now(),
    );
    assert_eq!(unsaved, None);
    assert_eq!(
        saved,
        Saved {
            copy: Some(GoodCopy {
                fetched: now(),
                record
            }),
            failures: 0,
            ask_again: now() + hours(720),
            is_unknown: false,
        }
    );
    assert_eq!(load(&paths, &id, Language::English), Some(saved));
    let file = fs::read_to_string(path(&paths, &id, Language::English)).unwrap();
    assert!(file.contains(r#""name":"MOBA""#) && file.contains(r#""tags":[19,122]"#));
    assert!(file.contains(r#""language":"en""#));
}

#[test]
fn a_failure_or_an_empty_answer_leaves_the_good_copy() {
    let (_root, paths) = setup();
    let id = StoreId::steam(620);
    let mut at = now();
    let mut say = |said| {
        at += hours(1);
        let (saved, _) = keep(&paths, &id, Language::English, said, at);
        assert_eq!(load(&paths, &id, Language::English).as_ref(), Some(&saved));
        let copy = saved.copy.as_ref();
        (
            copy.and_then(|copy| copy.record.summary.clone()),
            copy.map(|copy| at.duration_since(copy.fetched).as_hours()),
            saved.failures,
            saved.ask_again.duration_since(at).as_hours(),
        )
    };
    assert_eq!(say(failed()), (None, None, 1, 1));
    assert_eq!(say(failed()), (None, None, 2, 2));
    assert_eq!(say(Said::Unknown), (None, None, 0, 720));
    let good = Some("good".to_owned());
    assert_eq!(say(known("good")), (good.clone(), Some(0), 0, 720));
    assert_eq!(say(failed()), (good.clone(), Some(1), 1, 1));
    assert_eq!(say(failed()), (good.clone(), Some(2), 2, 2));
    assert_eq!(say(Said::about(Record::default())), (good, Some(3), 0, 720));
    assert_eq!(say(failed()).2, 1);
    assert_eq!(say(known("new")), (Some("new".into()), Some(0), 0, 720));
}

#[test]
fn a_record_with_only_a_title_has_nothing_in_it() {
    let titled = Record {
        titles: vec!["A".into()],
        kind: Some(0),
        ..Record::default()
    };
    assert_eq!(Said::about(titled.clone()), Said::Unknown);
    let tagged = Record {
        tags: vec![19],
        ..titled
    };
    assert_eq!(Said::about(tagged.clone()), Said::Known(Box::new(tagged)));
}

#[test]
fn hostile_ids_stay_in_the_folder_and_apart() {
    let (_root, paths) = setup();
    let ids = ["../x", "a/b", "x?y=1", "/etc/passwd", "Min", "min", "..."];
    for id in ids {
        keep(&paths, &epic(id), Language::English, known(id), now());
    }
    for id in ids {
        let id = epic(id);
        let saved = load(&paths, &id, Language::English);
        assert_eq!(text_of(saved).as_deref(), Some(id.as_str()));
    }
    let names = files(&paths);
    assert_eq!(names.len(), ids.len());
    for name in names {
        let hash = name.strip_prefix("epic-").unwrap();
        let hash = hash.strip_suffix(".json").unwrap();
        assert!(hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
}

#[test]
fn stores_and_steams_languages_have_files_of_their_own() {
    let (_root, paths) = setup();
    let steam = StoreId::steam(7);
    let gog = StoreId::new(Store::Gog, "7").unwrap();
    for (id, language, text) in [
        (&steam, Language::English, "english"),
        (&steam, Language::German, "deutsch"),
        (&gog, Language::English, "gog"),
        (&epic("7"), Language::English, "epic"),
    ] {
        keep(&paths, id, language, known(text), now());
    }
    let read = |id, language| text_of(load(&paths, id, language)).unwrap();
    assert_eq!(read(&steam, Language::English), "english");
    assert_eq!(read(&steam, Language::German), "deutsch");
    assert_eq!(read(&gog, Language::English), "gog");
    let names = files(&paths);
    assert_eq!(names.len(), 4);
    assert!(names[2].ends_with("-de.json") && names[3].ends_with("-en.json"));
}

#[test]
fn a_file_that_cant_be_trusted_is_no_file() {
    let (_root, paths) = setup();
    let id = epic("a");
    let english = Language::English;
    let file = path(&paths, &id, english);
    let is_missing = || load(&paths, &id, english).is_none();
    assert!(is_missing());
    keep(&paths, &id, english, known("x"), now());
    let good = fs::read_to_string(&file).unwrap();
    assert!(!is_missing());
    for bad in [
        String::new(),
        good[..good.len() - 1].to_owned(),
        "[]".into(),
        good.replace(r#""id":"a""#, r#""id":"b""#),
        good.replace(r#""store":"epic""#, r#""store":"gog""#),
        good.replace(r#""language":"en""#, r#""language":"de""#),
        good.replace(r#""failures":0"#, r#""failures":-1"#),
    ] {
        assert_ne!(bad, good);
        fs::write(&file, &bad).unwrap();
        assert!(is_missing(), "{bad}");
    }
    let padded = |size: usize| format!("{good}{}", " ".repeat(size - good.len()));
    fs::write(&file, padded(FILE_LIMIT)).unwrap();
    assert!(!is_missing());
    fs::write(&file, padded(FILE_LIMIT + 1)).unwrap();
    assert!(is_missing());
    // What's asked for next takes its place.
    keep(&paths, &id, english, known("y"), now());
    assert_eq!(text_of(load(&paths, &id, english)).as_deref(), Some("y"));
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(is_missing());
    fs::remove_dir(&file).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &file,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR,
        0,
    )
    .unwrap();
    assert!(is_missing());
}

#[test]
fn a_summary_in_a_file_is_cleaned_like_one_that_just_came() {
    let (_root, paths) = setup();
    let id = epic("a");
    let english = Language::English;
    keep(&paths, &id, english, known("x"), now());
    let file = path(&paths, &id, english);
    let good = fs::read_to_string(&file).unwrap();
    let long = "x".repeat(5000);
    for (written, read) in [
        ("a\u{1b}[31mb\u{7}\0", Some("a[31mb")),
        ("a\u{202e}b\u{2066}c\u{200f}", Some("abc")),
        (" \n One\r\ntwo \n\n", Some("One\ntwo")),
        (" \t\n", None),
        (" \u{202e}\u{7}\n", None),
        ("", None),
        (&long, Some(&long[..4000])),
        // Its HTML went as it came, so what looks like some is text.
        ("<b> is &amp;lt;b&gt;", Some("<b> is &amp;lt;b&gt;")),
    ] {
        let written = serde_json::to_string(written).unwrap();
        let bad = good.replace(r#""summary":"x""#, &format!(r#""summary":{written}"#));
        assert_ne!(bad, good);
        fs::write(&file, bad).unwrap();
        let saved = load(&paths, &id, english).unwrap();
        assert_eq!(saved.copy.unwrap().record.summary.as_deref(), read);
    }
}

#[test]
fn an_answer_that_cant_be_written_still_comes_back() {
    let (_root, paths) = setup();
    let dir = paths.details_dir();
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::write(&dir, "in the way").unwrap();
    let id = epic("a");
    let (saved, unsaved) = keep(&paths, &id, Language::English, known("x"), now());
    assert_eq!(text_of(Some(saved)).as_deref(), Some("x"));
    assert!(unsaved.unwrap().to_string().contains("failed to create"));
}

#[test]
fn a_time_to_ask_again_from_a_changed_clock_has_come() {
    let saved = |failures, ahead| Saved {
        copy: None,
        failures,
        ask_again: now() + hours(ahead),
        is_unknown: false,
    };
    for (failures, ahead, is_due) in [
        (0, 720, false),
        (0, 721, true),
        (0, 0, true),
        (1, 1, false),
        (1, 2, true),
        (2, 2, false),
    ] {
        assert_eq!(
            saved(failures, ahead).is_due(now()),
            is_due,
            "{failures} {ahead}"
        );
    }
}

#[test]
fn a_gamesdb_answer_of_blanks_leaves_the_good_copy() {
    let blank = || Named {
        id: Some(1),
        name: " \u{202e}\n".into(),
    };
    let release = gamesdb::Release {
        title: Some(" ".into()),
        game_title: Some("Real".into()),
        summary: Some("<br>&nbsp;".into()),
        developers: vec!["   ".into()],
        publishers: vec!["\u{1b}".into()],
        genres: vec![blank()],
        themes: vec![blank()],
        first_release: None,
        steam_ids: Vec::new(),
    };
    let record = Record::from_gamesdb(release.clone());
    let only_titled = Record {
        titles: vec!["Real".into()],
        ..Record::default()
    };
    assert_eq!(record, only_titled);
    let (_root, paths) = setup();
    let id = epic("a");
    keep(&paths, &id, Language::English, known("good"), now());
    let (saved, _) = keep(&paths, &id, Language::English, Said::about(record), now());
    assert_eq!(text_of(Some(saved)).as_deref(), Some("good"));
    // One name is enough, and stays as it came.
    let named = Record::from_gamesdb(gamesdb::Release {
        developers: vec!["   ".into(), " A ".into()],
        ..release
    });
    assert_eq!(named.developers, [" A "]);
    assert!(matches!(Said::about(named), Said::Known(_)));
}

#[test]
fn an_id_that_cant_be_asked_for_is_none() {
    for (store, bad) in [
        (Store::Steam, "62a"),
        (Store::Steam, "+620"),
        (Store::Steam, "-1"),
        (Store::Steam, ""),
        (Store::Steam, "4294967296"),
        (Store::Steam, "0"),
        (Store::Steam, "0007"),
        (Store::Epic, "."),
        (Store::Epic, ".."),
        (Store::Epic, ""),
        (Store::Gog, ".."),
    ] {
        assert_eq!(StoreId::new(store, bad), None, "{store:?} {bad:?}");
    }
    let largest = StoreId::new(Store::Steam, "4294967295").unwrap();
    assert_eq!(largest, StoreId::steam(u32::MAX));
}

#[test]
fn only_a_stores_own_id_counts() {
    let id = |config: &str| {
        let config = format!("schema_version = 1\n{config}");
        let config = EnvironmentConfig::parse("/x/game.toml".as_ref(), &config).unwrap();
        StoreId::of(&config)
    };
    let steam = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = ";
    assert_eq!(id(&format!("{steam}\"620\"")), Some(StoreId::steam(620)));
    assert_eq!(id(&format!("{steam}\"x620\"")), None);
    let wine = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";
    let gog = StoreId::new(Store::Gog, "7");
    assert_eq!(id(&format!("{wine}gog_id = \"7\"")), gog);
    assert_eq!(id("kind = \"native\"\ngog_id = \"7\""), gog);
    assert_eq!(id(&format!("{wine}epic_id = \"Min\"")), Some(epic("Min")));
    assert_eq!(id(&format!("{wine}heroic_id = \"Min\"")), None);
    assert_eq!(id(wine), None);
}

#[test]
fn a_language_without_one_of_its_own_asks_for_english() {
    for (tag, language) in [
        ("en-US", Language::English),
        ("en-GB", Language::English),
        ("en-x-pirate", Language::English),
        ("de", Language::German),
        ("de-AT", Language::German),
        ("fr", Language::English),
    ] {
        assert_eq!(Language::for_tag(tag), language, "{tag}");
    }
}

#[test]
fn names_are_bounded_when_they_come_and_when_theyre_read() {
    let long = "x".repeat(201);
    let cut = &long[..200];
    let many = || -> Vec<String> { (0..30).map(|n| format!("{n}{long}")).collect() };
    let named = || -> Vec<Named> {
        let names = many().into_iter();
        names.map(|name| Named { id: Some(1), name }).collect()
    };
    let check = |record: &Record| {
        for names in [&record.developers, &record.publishers] {
            assert_eq!(names.len(), 20);
            assert!(names.iter().all(|name| name.len() == 200));
        }
        for named in [&record.genres, &record.themes] {
            assert_eq!(named.len(), 20);
            assert!(named.iter().all(|named| named.name.len() == 200));
        }
        assert_eq!(record.titles, [cut]);
    };
    check(&Record::from_gamesdb(gamesdb::Release {
        title: Some(long.clone()),
        game_title: None,
        summary: None,
        developers: many(),
        publishers: many(),
        genres: named(),
        themes: named(),
        first_release: None,
        steam_ids: Vec::new(),
    }));

    let (_root, paths) = setup();
    let id = epic("a");
    let unchecked = Record {
        titles: vec![long.clone()],
        developers: many(),
        publishers: many(),
        genres: named(),
        themes: named(),
        ..Record::default()
    };
    let english = Language::English;
    keep(&paths, &id, english, Said::about(unchecked), now());
    let file = fs::read_to_string(path(&paths, &id, english)).unwrap();
    assert!(file.contains(&format!("\"29{long}\"")), "as it was given");
    check(&load(&paths, &id, english).unwrap().copy.unwrap().record);
}
