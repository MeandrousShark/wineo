//! The fill against the stand-in server, with the app's part played by a
//! `Wants` a test can change at any moment.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use jiff::SignedDuration;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::rating::{self, Rating};
use super::super::request::Address;
use super::super::saved::{Record, Said};
use super::super::tests::server::{Reply, Server};
use super::*;
use crate::text::Text;

mod anticheat;
mod ratings;

const EN: Language = Language::English;
const LIMIT: Duration = Duration::from_secs(30);

struct Fixture {
    root: TempDir,
    paths: Paths,
    wants: Arc<Mutex<Wants>>,
}

fn paths_at(root: &Path, data: &str) -> Paths {
    Paths::from_lookup(|key| match key {
        "HOME" => Some(root.into()),
        "XDG_DATA_HOME" => Some(root.join(data).join("data").into()),
        "XDG_CONFIG_HOME" => Some(root.join(data).join("config").into()),
        _ => None,
    })
    .unwrap()
}

impl Fixture {
    /// A library whose owner said yes. It has the anti-cheat list already:
    /// `anticheat` has the tests where it doesn't.
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_at(root.path(), "one");
        library::set_details_lookup(&paths, true).unwrap();
        crate::details::keep_fresh_anticheat_list(&paths);
        let wants = Wants {
            front: None,
            language: EN,
        };
        Self {
            root,
            paths,
            wants: Arc::new(Mutex::new(wants)),
        }
    }

    /// Adds a game, newer than every one before it.
    fn add(&self, name: &str, id: &str) {
        add_to(&self.paths, name, id);
    }

    fn remove(&self, name: &str) {
        fs::remove_file(self.paths.environment_config(name)).unwrap();
    }

    fn fill(&self, server: &Server) -> Fill {
        fill_at(&self.paths, server, Duration::ZERO)
    }

    fn open(&self, name: Option<&str>) {
        self.wants.lock().unwrap().front = name.map(str::to_owned);
    }

    fn turn(&self, fill: &mut Fill) -> Next {
        fill.refresh();
        fill.turn(&|| self.wants.lock().unwrap().clone(), &Token::new())
            .unwrap()
    }

    /// Takes turns until there's nothing left to do now.
    fn run(&self, fill: &mut Fill) -> Next {
        for _ in 0..1000 {
            match self.turn(fill) {
                Next::Again(_) => {}
                next => return next,
            }
        }
        panic!("it never came to rest");
    }

    fn write_library(&self, details: &str) {
        let text = format!("schema_version = 1\n{details}");
        fs::write(self.paths.library_file(), text).unwrap();
    }

    fn saved(&self, id: &StoreId) -> Option<Saved> {
        saved::load(&self.paths, id, EN)
    }

    /// Saves an answer as if it came `hours` ago.
    fn keep(&self, id: &StoreId, language: Language, said: Said, hours: i64) {
        let at = Timestamp::now() - SignedDuration::from_hours(hours);
        let (_, unsaved) = saved::keep(&self.paths, id, language, said, at);
        assert_eq!(unsaved, None);
    }
}

/// A Steam game has its rating already, so that only details are asked for.
/// `ratings` has the tests where it doesn't.
fn add_to(paths: &Paths, name: &str, id: &str) {
    add_unrated(paths, name, id);
    if let Some(number) = id.strip_prefix("steam:") {
        let number = number.parse().unwrap();
        let (_, unsaved) = rating::keep(paths, number, Ok(Rating::NoReports), Timestamp::now());
        assert_eq!(unsaved, None);
    }
}

fn add_unrated(paths: &Paths, name: &str, id: &str) {
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let before = library::load(paths).environments.len();
    let kind = match id.split_once(':').unwrap() {
        ("steam", id) => format!("kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"{id}\"\n"),
        (store, id) => format!(
            "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n{store}_id = \"{id}\"\n"
        ),
    };
    fs::write(config, format!("schema_version = 1\n{kind}")).unwrap();
    let day = before + 1;
    let path = paths.library_file();
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    text += &format!("\n[environments.{name}]\nadded = 2026-01-{day:02}T00:00:00Z\n");
    fs::write(path, text).unwrap();
}

fn fill_at(paths: &Paths, server: &Server, gap: Duration) -> Fill {
    let address = Address::select(true, Some(&server.base)).unwrap();
    let mut fill = Fill::with(paths, Online::at(paths, address, gap, LIMIT).unwrap());
    // Whatever this runs on, and in a release build too.
    fill.capabilities = Capabilities::LINUX;
    fill
}

fn steam(id: u32) -> StoreId {
    StoreId::steam(id)
}

fn gog(id: &str) -> StoreId {
    StoreId::new(Store::Gog, id).unwrap()
}

fn known() -> Said {
    let record = Record {
        developers: vec!["Them".into()],
        ..Record::default()
    };
    Said::about(record)
}

fn failed() -> Said {
    Said::Failed(Text::plain("before"))
}

fn body(body: &Value) -> Reply {
    Reply::new(200, &[], body.to_string().as_bytes())
}

/// What a request was for: Steam's numbers, or GamesDB's store and id.
fn asked(target: &str) -> String {
    let url = reqwest::Url::parse(&format!("http://x{target}")).unwrap();
    if !target.starts_with("/api.steampowered.com/") {
        let parts: Vec<&str> = url.path().split('/').collect();
        return format!("{}:{}", parts[3], parts[5]);
    }
    let (_, input) = url.query_pairs().next().unwrap();
    let input: Value = serde_json::from_str(&input).unwrap();
    let ids = input["ids"].as_array().unwrap();
    let ids: Vec<String> = ids.iter().map(|id| id["appid"].to_string()).collect();
    format!("steam:{}", ids.join(","))
}

fn requests(server: &Server) -> Vec<String> {
    server
        .seen()
        .iter()
        .map(|seen| asked(&seen.target))
        .collect()
}

/// An answer that knows every game asked for.
fn finds(target: &str) -> Reply {
    let asked = asked(target);
    let (store, ids) = asked.split_once(':').unwrap();
    if store != "steam" {
        return body(&json!({
            "external_id": ids,
            "platform_id": store,
            "game": {"developers": [{"name": "Them"}]},
        }));
    }
    let items: Vec<Value> = ids
        .split(',')
        .map(|id| json!({"id": id.parse::<u32>().unwrap(), "success": 1, "tagids": [19]}))
        .collect();
    body(&json!({"response": {"store_items": items}}))
}

fn finding() -> Server {
    Server::start(|target, _| finds(target))
}

fn count(tried: usize, total: usize) -> Progress {
    Progress { tried, total }
}

#[test]
fn nothing_is_asked_without_a_clear_yes() {
    let f = Fixture::new();
    let server = finding();
    f.add("a", "steam:1");
    f.add("b", "gog:2");
    f.open(Some("a"));
    for answer in [
        "",
        "[details]\nlookup = false\n",
        "[details]\nlookup = \"true\"\n",
        "details = true\n",
        "[details]\nlookup = true\nlookup = true\n",
    ] {
        f.write_library(answer);
        let mut fill = f.fill(&server);
        assert_eq!(f.run(&mut fill), Next::Off, "{answer}");
        assert_eq!(fill.progress(), None);
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn nothing_is_asked_from_a_portable_folder() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let paths = Paths::select(
        |key| (key == "HOME").then(|| home.clone().into()),
        Some(root.path()),
    )
    .unwrap();
    library::set_details_lookup(&paths, true).unwrap();
    add_to(&paths, "a", "steam:1");
    let server = finding();
    let mut fill = fill_at(&paths, &server, Duration::ZERO);
    fill.refresh();
    let wants = || Wants {
        front: Some("a".into()),
        language: EN,
    };
    assert_eq!(fill.turn(&wants, &Token::new()).unwrap(), Next::Off);
    assert_eq!(server.count(), 0);
}

#[test]
fn steam_goes_first_the_newest_first_and_failed_games_last() {
    let f = Fixture::new();
    for (name, id) in [
        ("old", "steam:1"),
        ("gog-old", "gog:10"),
        ("bad", "steam:2"),
        ("gog-bad", "gog:20"),
        ("epic", "epic:Min"),
        ("new", "steam:3"),
        ("seen", "steam:4"),
        ("german", "steam:5"),
        ("wait", "gog:30"),
        ("unknown", "gog:40"),
    ] {
        f.add(name, id);
    }
    f.keep(&steam(2), EN, failed(), 2);
    f.keep(&gog("20"), EN, failed(), 2);
    f.keep(&steam(4), EN, known(), 24 * 90);
    // Something to show in another language is enough.
    f.keep(&steam(5), Language::German, known(), 1);
    f.keep(&gog("30"), EN, failed(), 0);
    f.keep(&gog("40"), EN, Said::Unknown, 1);
    let server = finding();
    let mut fill = f.fill(&server);
    fill.refresh();
    assert_eq!(fill.progress().unwrap(), count(6, 10));
    assert!(matches!(f.run(&mut fill), Next::Wait(_)));
    assert_eq!(
        requests(&server),
        ["steam:3,1", "steam:2", "epic:Min", "gog:10", "gog:20"]
    );
    assert_eq!(fill.progress().unwrap(), count(10, 10));
    assert_eq!(Progress::of(&f.paths), Some(count(10, 10)));
}

#[test]
fn a_first_fill_ends_with_a_game_that_always_fails_and_one_that_recovers() {
    let f = Fixture::new();
    for id in 1..=20 {
        f.add(&format!("s{id}"), &format!("steam:{id}"));
    }
    f.add("g7", "gog:7");
    f.add("g8", "gog:8");
    let gog_asked = Arc::new(Mutex::new(0));
    let server = Server::start(move |target, _| {
        let asked = asked(target);
        let has = |id| asked[6..].split(',').any(|asked| asked == id);
        if asked.starts_with("steam:") && has("13") {
            return Reply::new(500, &[], b"");
        }
        if asked == "gog:8" {
            let mut times = gog_asked.lock().unwrap();
            *times += 1;
            if *times == 1 {
                return Reply::new(500, &[], b"");
            }
        }
        finds(target)
    });
    let mut fill = f.fill(&server);
    fill.refresh();
    let mut counts = vec![fill.progress().unwrap()];
    while matches!(f.turn(&mut fill), Next::Again(_)) {
        counts.push(fill.progress().unwrap());
    }
    assert_eq!(counts[0], count(0, 22));
    assert!(counts.is_sorted_by_key(|progress| progress.tried));
    assert_eq!(*counts.last().unwrap(), count(22, 22));
    // All together, then each alone, then the other store.
    assert_eq!(server.count(), 1 + 20 + 2);
    for id in 1..=20 {
        assert_eq!(f.saved(&steam(id)).unwrap().copy.is_some(), id != 13);
    }

    // Both are due again. Nothing else is asked for, and no count goes back.
    f.keep(&steam(13), EN, failed(), 30);
    f.keep(&gog("8"), EN, failed(), 30);
    for id in [steam(13), gog("8")] {
        let saved = saved_for(&f.paths, &id);
        fill.list.saved.insert(id, saved);
    }
    fill.looked = Instant::now().checked_sub(LOOK_AGAIN);
    assert!(matches!(f.run(&mut fill), Next::Wait(_)));
    assert_eq!(requests(&server)[23..], ["steam:13", "gog:8"]);
    assert_eq!(fill.progress().unwrap(), count(22, 22));
    assert!(f.saved(&gog("8")).unwrap().copy.is_some());
    assert_eq!(f.saved(&steam(13)).unwrap().failures, 3);
}

#[test]
fn games_that_failed_together_stay_apart_when_a_new_one_comes() {
    let f = Fixture::new();
    f.add("a", "steam:1");
    f.add("b", "steam:2");
    f.add("c", "steam:3");
    let server = Server::start(|target, _| {
        if asked(target).contains(',') {
            return Reply::new(500, &[], b"");
        }
        finds(target)
    });
    let mut fill = f.fill(&server);
    f.turn(&mut fill);
    f.turn(&mut fill);
    f.add("d", "steam:4");
    fill.look_again();
    f.run(&mut fill);
    assert_eq!(
        requests(&server),
        ["steam:3,2,1", "steam:3", "steam:2", "steam:1", "steam:4"]
    );
}

#[test]
fn the_open_panel_gets_every_other_turn_and_asks_alone() {
    let f = Fixture::new();
    for id in 1..=6 {
        f.add(&format!("g{id}"), &format!("gog:{id}"));
    }
    f.add("s", "steam:9");
    f.keep(&steam(9), EN, known(), 24 * 31);
    let server = finding();
    let mut fill = f.fill(&server);
    for name in ["g1", "g2", "s", "g3"] {
        f.open(Some(name));
        f.turn(&mut fill);
        f.turn(&mut fill);
    }
    assert_eq!(
        requests(&server),
        [
            "gog:1", "gog:6", "gog:2", "gog:5", "steam:9", "gog:4", "gog:3"
        ]
    );
    // The last turn had nothing left for the fill.
    assert!(matches!(f.run(&mut fill), Next::Wait(_)));
    assert_eq!(server.count(), 7);
}

#[test]
fn a_panel_that_always_has_a_new_game_leaves_the_fill_its_turns() {
    let f = Fixture::new();
    for id in 1..=6 {
        f.add(&format!("g{id}"), &format!("gog:{id}"));
    }
    let server = finding();
    let mut fill = f.fill(&server);
    for name in ["g1", "g2", "g2", "g3", "g3"] {
        f.open(Some(name));
        f.turn(&mut fill);
    }
    assert_eq!(
        requests(&server),
        ["gog:1", "gog:6", "gog:2", "gog:5", "gog:3"]
    );
}

#[test]
fn the_panel_asks_in_its_language_and_the_fill_does_not() {
    let f = Fixture::new();
    f.add("a", "steam:1");
    f.add("b", "steam:2");
    f.keep(&steam(1), EN, known(), 1);
    f.keep(&steam(2), EN, known(), 1);
    f.wants.lock().unwrap().language = Language::German;
    let server = finding();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(server.count(), 0);
    f.open(Some("b"));
    f.run(&mut fill);
    assert_eq!(requests(&server), ["steam:2"]);
    assert!(server.seen()[0].target.contains("german"));
}

/// A turn in which the `after`th look at what the app wants finds `then`
/// done. The looks go on from before the turn to right before the request.
fn turn_changing(f: &Fixture, fill: &mut Fill, after: usize, then: &dyn Fn()) -> (Next, usize) {
    let looks = Cell::new(0);
    fill.refresh();
    let next = fill.turn(
        &|| {
            looks.set(looks.get() + 1);
            if looks.get() == after {
                then();
            }
            f.wants.lock().unwrap().clone()
        },
        &Token::new(),
    );
    (next.unwrap(), looks.get())
}

/// The look right after the gap, before anything is read again, for a request
/// to GamesDB and one to Steam.
const GAP_OVER: usize = 2;
const STEAMS_GAP_OVER: usize = 3;

const GAP: Duration = Duration::from_millis(600);

#[test]
fn a_panel_that_opens_during_the_gap_goes_ahead() {
    let f = Fixture::new();
    for id in 1..=3 {
        f.add(&format!("g{id}"), &format!("gog:{id}"));
    }
    for id in 1..=2 {
        f.add(&format!("s{id}"), &format!("steam:{id}"));
    }
    let server = finding();
    let mut fill = fill_at(&f.paths, &server, GAP);
    f.open(Some("g2"));
    f.turn(&mut fill);
    f.open(None);
    f.turn(&mut fill);
    // The fill's next one was going to be for 3.
    let (next, _) = turn_changing(&f, &mut fill, GAP_OVER, &|| f.open(Some("g1")));
    assert_eq!(next, Next::Again(Vec::new()));
    f.turn(&mut fill);
    f.turn(&mut fill);
    assert_eq!(requests(&server), ["gog:2", "steam:2,1", "gog:1", "gog:3"]);
    server.assert_spaced(GAP);

    // Steam's are kept together when they step aside.
    let f = Fixture::new();
    f.add("g", "gog:1");
    f.add("h", "gog:2");
    f.add("s1", "steam:1");
    f.add("s2", "steam:2");
    let server = finding();
    let mut fill = f.fill(&server);
    turn_changing(&f, &mut fill, STEAMS_GAP_OVER, &|| f.open(Some("g")));
    f.turn(&mut fill);
    f.turn(&mut fill);
    assert_eq!(requests(&server), ["gog:1", "steam:2,1"]);
}

#[test]
fn an_id_that_changes_or_goes_while_its_turn_comes_is_not_asked_for() {
    for is_panel in [true, false] {
        for new in [Some("gog:2"), None] {
            let f = Fixture::new();
            f.add("a", "gog:1");
            let server = finding();
            f.open(is_panel.then_some("a"));
            let mut fill = f.fill(&server);
            let change = || match new {
                Some(_) => {
                    let config = f.paths.environment_config("a");
                    let text = fs::read_to_string(&config).unwrap();
                    fs::write(config, text.replace("gog_id = \"1\"", "gog_id = \"2\"")).unwrap();
                }
                None => f.remove("a"),
            };
            let (next, _) = turn_changing(&f, &mut fill, GAP_OVER, &change);
            assert_eq!(next, Next::Again(Vec::new()), "{is_panel} {new:?}");
            if is_panel {
                // The app says so once it has read the library again.
                fill.look_again();
            }
            f.run(&mut fill);
            let expected: Vec<&str> = new.into_iter().collect();
            assert_eq!(requests(&server), expected);
            assert_eq!(
                fill.progress().unwrap(),
                count(expected.len(), expected.len())
            );
        }
    }
}

#[test]
fn an_answer_that_comes_after_a_no_is_dropped() {
    for (id, name) in [("steam:1", steam(1)), ("gog:1", gog("1"))] {
        let f = Fixture::new();
        f.add("a", id);
        let paths = f.paths.clone();
        let server = Server::start(move |target, before| {
            if before == 0 {
                library::set_details_lookup(&paths, false).unwrap();
            }
            finds(target)
        });
        let mut fill = f.fill(&server);
        f.turn(&mut fill);
        assert_eq!(server.count(), 1);
        assert_eq!(f.saved(&name), None);
        assert_eq!(f.turn(&mut fill), Next::Off);
        // A yes starts over.
        library::set_details_lookup(&f.paths, true).unwrap();
        f.run(&mut fill);
        assert_eq!(server.count(), 2);
        assert!(f.saved(&name).is_some());
    }
}

#[test]
fn a_no_while_a_request_is_prepared_sends_nothing() {
    // Each with how many looks come before the answer is read.
    for (games, is_panel, before) in [
        (
            &["steam:1", "steam:2", "steam:3"][..],
            false,
            STEAMS_GAP_OVER,
        ),
        (&["steam:1"], true, STEAMS_GAP_OVER),
        (&["gog:1"], false, GAP_OVER),
        (&["gog:1"], true, GAP_OVER),
    ] {
        for after in 1..=before {
            let f = Fixture::new();
            for (n, id) in games.iter().enumerate() {
                f.add(&format!("g{n}"), id);
            }
            f.open(is_panel.then_some("g0"));
            let server = finding();
            let mut fill = f.fill(&server);
            let off = || {
                library::set_details_lookup(&f.paths, false).unwrap();
            };
            let (next, looks) = turn_changing(&f, &mut fill, after, &off);
            assert!(looks >= after);
            assert_eq!(server.count(), 0, "{games:?} {is_panel} {after}");
            assert_eq!(next, Next::Again(Vec::new()));
            assert_eq!(f.turn(&mut fill), Next::Off);
            // Nothing was sent, so a yes finds everything as it was.
            library::set_details_lookup(&f.paths, true).unwrap();
            let gap = Duration::from_secs(20);
            fill.online.turns.gap = gap;
            let began = Instant::now();
            f.turn(&mut fill);
            assert!(began.elapsed() < gap / 2, "it waited for no request");
            assert_eq!(server.count(), 1);
        }
    }
}

#[test]
fn a_batch_goes_out_in_the_language_of_that_moment() {
    let (english, german) = (Language::for_tag("en-US"), Language::for_tag("de"));
    assert_ne!(english, german);
    for is_panel in [false, true] {
        let mut after = 1;
        loop {
            let f = Fixture::new();
            f.add("a", "steam:1");
            if !is_panel {
                f.add("b", "steam:2");
            }
            f.open(is_panel.then_some("a"));
            f.wants.lock().unwrap().language = english;
            let server = finding();
            let mut fill = f.fill(&server);
            let switch = || f.wants.lock().unwrap().language = german;
            let (_, looks) = turn_changing(&f, &mut fill, after, &switch);
            if looks < after {
                assert!(after > 3);
                break;
            }
            f.run(&mut fill);
            let seen = server.seen();
            assert_eq!(seen.len(), 1, "{is_panel} {after}");
            assert!(seen[0].target.contains("german"), "{is_panel} {after}");
            assert!(saved::load(&f.paths, &steam(1), german).is_some());
            after += 1;
        }
    }

    // While the answer is read, which comes last of all that takes time.
    let f = Fixture::new();
    f.add("a", "steam:1");
    let server = finding();
    let mut fill = f.fill(&server);
    let (wants, allowed) = (f.wants.clone(), fill.online.allowed.take().unwrap());
    fill.online = fill.online.only_while(move || {
        let allowed = allowed();
        wants.lock().unwrap().language = german;
        allowed
    });
    f.turn(&mut fill);
    assert_eq!(server.count(), 0);
    f.run(&mut fill);
    assert_eq!(server.count(), 1);
    assert!(server.seen()[0].target.contains("german"));
}

#[test]
fn a_library_that_cannot_be_read_is_not_an_empty_one() {
    let f = Fixture::new();
    f.add("a", "gog:1");
    f.add("b", "gog:2");
    let folder = f.paths.environments_dir();
    let aside = f.root.path().join("aside");
    let server = finding();
    let mut fill = f.fill(&server);
    f.turn(&mut fill);
    assert_eq!(fill.progress(), Some(count(1, 2)));

    fs::rename(&folder, &aside).unwrap();
    fs::write(&folder, "not a folder").unwrap();
    fill.look_again();
    let next = f.turn(&mut fill);
    assert!(!matches!(next, Next::Stuck(_)), "{next:?}");
    assert_eq!(fill.progress(), None);
    assert_eq!(Progress::of(&f.paths), None);
    // It rests, and doesn't try all the time.
    let Next::Wait(wait) = f.run(&mut fill) else {
        panic!("nothing can be asked for");
    };
    assert!(wait > LOOK_AGAIN / 2, "{wait:?}");
    fs::remove_file(&folder).unwrap();
    fs::rename(&aside, &folder).unwrap();
    f.run(&mut fill);
    assert_eq!(fill.progress(), Some(count(2, 2)));

    // A broken config was read, and has no game to look up.
    for name in ["a", "b"] {
        f.remove(name);
    }
    assert_eq!(Progress::of(&f.paths), Some(count(0, 0)));
    fs::write(f.paths.environment_config("broken"), "[").unwrap();
    assert_eq!(Progress::of(&f.paths), Some(count(0, 0)));
    // One that's there and can't be read, not even by root.
    #[cfg(target_os = "linux")]
    {
        let unreadable = f.paths.environment_config("unreadable");
        std::os::unix::fs::symlink("/proc/self/mem", unreadable).unwrap();
        assert_eq!(Progress::of(&f.paths), None);
        f.add("a", "gog:1");
        assert_eq!(Progress::of(&f.paths), Some(count(1, 1)));
    }
}

#[test]
fn a_game_that_comes_while_the_last_one_is_asked_about_is_counted_at_once() {
    for id in ["gog:2", "steam:2"] {
        let f = Fixture::new();
        f.add("a", "gog:1");
        let paths = f.paths.clone();
        let server = Server::start(move |target, before| {
            if before == 0 {
                add_to(&paths, "b", id);
            }
            finds(target)
        });
        let mut fill = f.fill(&server);
        f.turn(&mut fill);
        assert_eq!(fill.progress().unwrap(), count(1, 2));
        f.turn(&mut fill);
        assert_eq!(fill.progress().unwrap(), count(2, 2));
        assert_eq!(requests(&server), ["gog:1", id]);
    }
}

#[test]
fn a_library_not_read_yet_is_not_taken_for_an_empty_one() {
    let f = Fixture::new();
    f.add("a", "gog:1");
    let server = finding();
    let mut fill = f.fill(&server);
    library::set_details_lookup(&f.paths, false).unwrap();
    fill.refresh();
    library::set_details_lookup(&f.paths, true).unwrap();
    let wants = || f.wants.lock().unwrap().clone();
    let next = fill.turn(&wants, &Token::new()).unwrap();
    assert_eq!(next, Next::Again(vec![gog("1")]));
    assert_eq!(fill.progress().unwrap(), count(1, 1));
    // Nor is one it may no longer look at.
    library::set_details_lookup(&f.paths, false).unwrap();
    fill.refresh();
    assert_eq!(fill.progress(), None);
}

#[test]
fn a_no_during_the_gap_sends_nothing() {
    let f = Fixture::new();
    f.add("a", "steam:1");
    f.add("b", "steam:2");
    let server = finding();
    let mut fill = fill_at(&f.paths, &server, GAP);
    f.turn(&mut fill);
    f.add("c", "steam:3");
    fill.look_again();
    turn_changing(&f, &mut fill, STEAMS_GAP_OVER, &|| {
        library::set_details_lookup(&f.paths, false).unwrap();
    });
    assert_eq!(server.count(), 1);
}

#[test]
fn one_source_waiting_does_not_stop_another() {
    let f = Fixture::new();
    f.add("a", "steam:1");
    f.add("b", "gog:2");
    let server = Server::start(|target, _| {
        if asked(target).starts_with("gog") {
            finds(target)
        } else {
            Reply::new(429, &[("Retry-After", "120")], b"")
        }
    });
    let mut fill = f.fill(&server);
    // The panel can't ask the one that waits either.
    f.open(Some("a"));
    let next = f.run(&mut fill);
    assert_eq!(requests(&server), ["steam:1", "gog:2"]);
    let [waiting] = fill.waiting()[..] else {
        panic!("{:?}", fill.waiting());
    };
    assert_eq!(
        (waiting.source, waiting.why),
        (Source::Steam, Why::SlowDown)
    );
    assert_eq!(fill.progress().unwrap(), count(1, 2));
    assert!(matches!(next, Next::Wait(wait) if wait <= LOOK_AGAIN));

    // After a restart only the wait is known, not why.
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(fill.waiting()[0].why, Why::Paused);
    assert_eq!(server.count(), 2);
}

#[test]
fn with_no_connection_both_sources_wait_and_no_game_is_to_blame() {
    let f = Fixture::new();
    f.add("a", "steam:1");
    f.add("b", "gog:2");
    // Taken and given back, so nobody listens there.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let address = Address::select(true, Some(&address)).unwrap();
    let online = Online::at(&f.paths, address, Duration::ZERO, LIMIT).unwrap();
    let mut fill = Fill::with(&f.paths, online);
    assert!(matches!(f.run(&mut fill), Next::Wait(_)));
    let waiting: Vec<(Source, Why)> = fill
        .waiting()
        .iter()
        .map(|waiting| (waiting.source, waiting.why))
        .collect();
    assert_eq!(
        waiting,
        [
            (Source::Steam, Why::NoConnection),
            (Source::GamesDb, Why::NoConnection)
        ]
    );
    assert_eq!(fill.progress().unwrap(), count(0, 2));
}

#[test]
fn a_source_is_asked_again_once_its_wait_is_over() {
    let f = Fixture::new();
    f.add("a", "steam:1");
    let server = Server::start(|target, before| match before {
        0 => Reply::new(429, &[("Retry-After", "1")], b""),
        _ => finds(target),
    });
    let mut fill = f.fill(&server);
    let Next::Wait(wait) = f.run(&mut fill) else {
        panic!("it didn't wait");
    };
    assert!(wait <= Duration::from_secs(1), "{wait:?}");
    thread::sleep(wait + Duration::from_millis(50));
    f.run(&mut fill);
    assert_eq!(server.count(), 2);
    assert_eq!(fill.waiting(), []);
    assert_eq!(fill.progress().unwrap(), count(1, 1));
}

#[test]
fn a_cache_folder_that_cannot_be_written_stops_it() {
    let f = Fixture::new();
    f.add("a", "gog:1");
    f.add("b", "gog:2");
    let dir = f.paths.details_dir();
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    if fs::write(dir.join("probe"), "").is_ok() {
        // Root writes anywhere.
        return;
    }
    let server = finding();
    let mut fill = f.fill(&server);
    let next = f.turn(&mut fill);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(next, Next::Stuck(_)), "{next:?}");
    assert_eq!(server.count(), 1);
}

#[test]
fn two_copies_of_a_game_share_a_lookup_and_count_as_two() {
    let f = Fixture::new();
    f.add("a", "gog:1");
    f.add("b", "gog:1");
    f.add("c", "gog:2");
    let server = finding();
    let mut fill = f.fill(&server);
    f.turn(&mut fill);
    assert_eq!(fill.progress().unwrap(), count(1, 3));
    f.turn(&mut fill);
    assert_eq!(fill.progress().unwrap(), count(3, 3));
    f.run(&mut fill);
    assert_eq!(requests(&server), ["gog:2", "gog:1"]);

    let f = Fixture::new();
    f.add("a", "steam:1");
    f.add("b", "steam:1");
    let server = finding();
    f.run(&mut f.fill(&server));
    assert_eq!(requests(&server), ["steam:1"]);
}

#[test]
fn games_added_and_removed_on_the_way_change_the_total() {
    let f = Fixture::new();
    f.add("a", "gog:1");
    f.add("b", "gog:2");
    f.add("c", "gog:3");
    let server = finding();
    let mut fill = f.fill(&server);
    f.turn(&mut fill);
    f.remove("b");
    f.add("d", "gog:4");
    f.add("e", "gog:5");
    // Nobody said so, and it's too soon to look.
    fill.refresh();
    assert_eq!(fill.progress().unwrap(), count(1, 3));
    fill.looked = Instant::now().checked_sub(LOOK_AGAIN);
    fill.refresh();
    assert_eq!(fill.progress().unwrap(), count(1, 4));
    f.run(&mut fill);
    assert_eq!(requests(&server), ["gog:3", "gog:5", "gog:4", "gog:1"]);
}

#[test]
fn two_apps_on_two_roots_and_a_terminal_take_turns_and_ask_for_nothing_twice() {
    const SHORT: Duration = Duration::from_millis(120);
    let f = Fixture::new();
    let other = paths_at(f.root.path(), "two");
    assert_eq!(other.details_dir(), f.paths.details_dir());
    library::set_details_lookup(&other, true).unwrap();
    for id in 1..=5 {
        f.add(&format!("g{id}"), &format!("gog:{id}"));
        add_to(&other, &format!("h{id}"), &format!("gog:{id}"));
    }
    add_to(&other, "only", "steam:7");
    let server = Server::start(|target, _| finds(target).after(Duration::from_millis(20)));
    let run = |paths: &Paths| {
        let mut fill = fill_at(paths, &server, SHORT);
        let wants = || Wants {
            front: None,
            language: EN,
        };
        loop {
            fill.refresh();
            match fill.turn(&wants, &Token::new()).unwrap() {
                Next::Again(_) => {}
                next => {
                    assert!(matches!(next, Next::Wait(_)));
                    return fill.progress().unwrap();
                }
            }
        }
    };
    let terminal = || {
        let address = Address::select(true, Some(&server.base)).unwrap();
        let online = Online::at(&f.paths, address, SHORT, LIMIT).unwrap();
        for id in 1..=5 {
            let id = gog(&id.to_string());
            let mut wanted = |id: &StoreId| f.saved(id).is_none();
            online
                .ask_gamesdb(&id, &mut wanted, &mut |_| {}, &mut |_| {}, &Token::new())
                .unwrap();
        }
    };
    thread::scope(|scope| {
        let first = scope.spawn(|| run(&f.paths));
        let second = scope.spawn(|| run(&other));
        scope.spawn(terminal);
        assert_eq!(first.join().unwrap(), count(5, 5));
        assert_eq!(second.join().unwrap(), count(6, 6));
    });
    let mut asked = requests(&server);
    asked.sort();
    assert_eq!(
        asked,
        ["gog:1", "gog:2", "gog:3", "gog:4", "gog:5", "steam:7"]
    );
    server.assert_spaced(SHORT);
}

#[test]
fn canceling_ends_it_at_once() {
    let f = Fixture::new();
    f.add("a", "gog:1");
    let server = finding();
    let mut fill = f.fill(&server);
    let token = Token::new();
    token.cancel();
    fill.refresh();
    let wants = || f.wants.lock().unwrap().clone();
    assert_eq!(fill.turn(&wants, &token).unwrap(), Next::Canceled);
    assert_eq!(server.count(), 0);
}
