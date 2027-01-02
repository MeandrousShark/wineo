use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::SignedDuration;
use serde_json::json;
use tempfile::TempDir;

use super::super::number;
use super::super::request::Address;
use super::super::saved::{Language, Record, Said};
use super::super::tests::server::{Reply, Server};
use super::*;

const REAL: &[u8] = include_bytes!("../../../tests/anticheat-fixtures/games.json");
const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";

struct Fixture {
    _root: TempDir,
    paths: Paths,
}

fn steam(number: u32) -> String {
    format!("kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"{number}\"\n")
}

fn titled(title: &str) -> String {
    format!("{WINE}title = \"{title}\"\n")
}

fn hours(hours: i64) -> SignedDuration {
    SignedDuration::from_hours(hours)
}

fn entry(slug: &str, status: &str, steam: Option<u32>) -> Value {
    let stores = steam.map_or_else(|| json!({}), |id| json!({"steam": id.to_string()}));
    json!({
        "name": slug, "slug": slug, "status": status,
        "anticheats": [format!("{slug} guard")], "storeIds": stores,
    })
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        Self { _root: root, paths }
    }

    fn with_real_list() -> Self {
        let f = Self::new();
        f.list(REAL, 0);
        f
    }

    /// Saves a list as if it came `age` hours ago.
    fn list(&self, body: &[u8], age: i64) {
        let at = Timestamp::now() - hours(age);
        let copy = ListCopy {
            fetched: at,
            etag: Some("\"one\"".into()),
            entries: parse(body).unwrap(),
        };
        assert_eq!(keep(&self.paths, Ok(copy), at), None);
    }

    fn entries(&self, entries: &[Value]) {
        self.list(json!(entries).to_string().as_bytes(), 0);
    }

    fn game(&self, config: &str) {
        let file = self.paths.environment_config("game");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("schema_version = 1\n{config}")).unwrap();
    }

    /// Has Steam show this game.
    fn manifest(&self, id: u32, name: &str) {
        let file = self.manifest_file(id);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = format!(
            "\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"StateFlags\" \"4\" }}"
        );
        fs::write(file, text).unwrap();
    }

    fn manifest_file(&self, id: u32) -> PathBuf {
        let steam = self.paths.home().join(".local/share/Steam/steamapps");
        steam.join(format!("appmanifest_{id}.acf"))
    }

    fn warned_on(
        &self,
        capabilities: Capabilities,
        platform: Option<Platform>,
    ) -> Option<AntiCheatWarning> {
        let environment = Environment::load(&self.paths, "game").unwrap();
        let title = report::title_of(&self.paths, &GlobalConfig::default(), &environment);
        let library = library::load(&self.paths);
        let entry = library.environments.get("game").cloned();
        let entry = entry.unwrap_or_default();
        warned_on(
            capabilities,
            &self.paths,
            &environment,
            &entry,
            || title,
            || platform,
        )
    }

    fn warned(&self) -> Option<AntiCheatWarning> {
        self.warned_on(Capabilities::LINUX, None)
    }

    /// The warning for a game with this config.
    fn of(&self, config: &str) -> Option<AntiCheat> {
        self.game(config);
        self.warned().map(|warning| warning.anticheat)
    }

    fn asks(&self) -> bool {
        !self.warned().unwrap().is_accepted
    }

    fn accept(&self) {
        let about = self.warned().unwrap().about;
        let saved = accept_warning(&self.paths, &about).unwrap();
        assert_eq!(saved, Guarded::Set(true));
    }

    fn online(&self, server: &Server) -> Online {
        let address = Address::select(true, Some(&server.base)).unwrap();
        let limit = Duration::from_secs(30);
        Online::at(&self.paths, address, Duration::ZERO, limit).unwrap()
    }

    fn ask(&self, server: &Server) -> (End, Option<AntiCheatReport>) {
        self.ask_with(&self.online(server), &mut || true)
    }

    fn ask_with(
        &self,
        online: &Online,
        wanted: &mut dyn FnMut() -> bool,
    ) -> (End, Option<AntiCheatReport>) {
        let mut report = None;
        let end = online
            .ask_anticheat_on(
                Capabilities::LINUX,
                wanted,
                &mut |_| {},
                &mut |said| report = Some(said),
                &Token::new(),
            )
            .unwrap();
        (end, report)
    }

    fn saved(&self) -> Saved {
        load(&self.paths).unwrap()
    }
}

fn anticheat(status: AntiCheatStatus, names: &[&str]) -> AntiCheat {
    AntiCheat {
        status,
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        url: "https://areweanticheatyet.com/".into(),
    }
}

use AntiCheatStatus::{Broken, Denied};

#[test]
fn real_games_by_number() {
    let f = Fixture::with_real_list();
    let pubg = anticheat(Broken, &["Zakynthos", "BattlEye", "UNCHEATER"]);
    assert_eq!(f.of(&steam(578_080)), Some(pubg.clone()));
    let apex = anticheat(Denied, &["Easy Anti-Cheat", "Hyperion"]);
    assert_eq!(f.of(&steam(1_172_470)), Some(apex));
    // Supported, planned, and not on the list.
    for number in [976_730, 753_650, 1] {
        assert_eq!(f.of(&steam(number)), None, "{number}");
    }
    // Two entries: both Denied, both Broken, neither, and one of each.
    let siege = anticheat(Denied, &["FairFight", "BattlEye", "R6 ShieldGuard"]);
    assert_eq!(f.of(&steam(359_550)), Some(siege));
    let royale = anticheat(Broken, &["Easy Anti-Cheat"]);
    assert_eq!(f.of(&steam(813_820)), Some(royale));
    for number in [1_056_640, 961_200, 736_220] {
        assert_eq!(f.of(&steam(number)), None, "{number}");
    }

    // A GOG game by the number it was found to have on Steam.
    f.game(&format!("{WINE}gog_id = \"1\"\ntitle = \"Another\"\n"));
    assert_eq!(f.warned(), None);
    decide(&f.paths, Some(578_080));
    assert_eq!(f.warned().unwrap().anticheat, pubg);
}

/// Saves that the GOG game 1 has this number on Steam.
fn decide(paths: &Paths, number: Option<u32>) {
    let id = StoreId::new(saved::Store::Gog, "1").unwrap();
    let record = Record {
        titles: vec!["Same".into()],
        developers: vec!["Them".into()],
        steam_ids: number.iter().map(u32::to_string).collect(),
        kind: Some(0),
        ..Record::default()
    };
    let now = Timestamp::now();
    for id in number.map(StoreId::steam).iter().chain([&id]) {
        let said = Said::about(record.clone());
        saved::keep(paths, id, Language::English, said, now);
    }
    let address = Address::select(true, Some("http://127.0.0.1:1")).unwrap();
    let online = Online::at(paths, address, Duration::ZERO, Duration::from_secs(1)).unwrap();
    assert_eq!(online.decide_number(&id, &Token::new()).unwrap(), None);
    assert_eq!(number::current(paths, &id), number);
}

#[test]
fn real_games_by_title() {
    let f = Fixture::with_real_list();
    let valorant = anticheat(Denied, &["Vanguard"]);
    for title in ["Valorant", "VALORANT™", "Válorant!"] {
        assert_eq!(f.of(&titled(title)), Some(valorant.clone()), "{title}");
    }
    let guard = anticheat(Broken, &["nProtect GameGuard"]);
    for title in ["新天上碑", "生死狙击 战火重燃 国际版", "R2Beat: 音速觉醒"] {
        assert_eq!(f.of(&titled(title)), Some(guard.clone()), "{title}");
    }
    for title in [
        // These have a Steam number, which this game doesn't.
        "PUBG: Battlegrounds",
        "R2BEAT (アールツービート)",
        "R2Beat",
        "Valorant 2",
        "Fortnite",
        "Escape from Tarkov",
        "∞ ~ !",
    ] {
        assert_eq!(f.of(&titled(title)), None, "{title}");
    }
    // Two titles of only symbols aren't the same one.
    f.entries(&[json!({"name": "?!", "status": "Broken", "storeIds": {}})]);
    assert_eq!(f.of(&titled("∞ ~ !")), None);
    // With no title it goes by the name that's shown instead.
    f.entries(&[entry("game", "Broken", None)]);
    assert!(f.of(WINE).is_some());
}

#[test]
fn a_number_that_is_not_listed_leaves_it_to_the_title() {
    let f = Fixture::new();
    f.entries(&[
        entry("same", "Denied", None),
        entry("same", "Broken", Some(8)),
        entry("fine", "Running", Some(9)),
        entry("fine", "Broken", None),
    ]);
    let environment = |number| {
        f.game(&steam(number));
        Environment::load(&f.paths, "game").unwrap()
    };
    let warned = |number, title: &str| {
        let environment = environment(number);
        let entry = library::Entry::default();
        let found = warned_on(
            Capabilities::LINUX,
            &f.paths,
            &environment,
            &entry,
            || title.to_owned(),
            || None,
        );
        found.map(|warning| warning.anticheat.status)
    };
    assert_eq!(warned(7, "Same"), Some(Denied));
    assert_eq!(warned(8, "Same"), Some(Broken));
    // Its number is listed, so its title doesn't count.
    assert_eq!(warned(9, "Fine"), None);
    assert_eq!(warned(7, "Fine"), Some(Broken));
}

#[test]
fn several_entries_have_to_agree_and_their_names_come_once_in_one_order() {
    let several = |statuses: &[&str], turned: bool| {
        let f = Fixture::new();
        let mut entries: Vec<Value> = statuses
            .iter()
            .zip([
                ("b", vec!["PunkBuster", "VAC"]),
                ("a", vec!["VAC", "Punkbuster", "EAC"]),
            ])
            .map(|(status, (slug, names))| {
                json!({
                    "name": "Game!", "slug": slug, "status": status,
                    "anticheats": names, "storeIds": {},
                })
            })
            .collect();
        if turned {
            entries.reverse();
        }
        f.entries(&entries);
        f.of(WINE)
    };
    let both = anticheat(Denied, &["VAC", "Punkbuster", "EAC"]);
    for turned in [false, true] {
        assert_eq!(several(&["Broken", "Denied"], turned), Some(both.clone()));
        assert_eq!(several(&["Denied", "Broken"], turned), Some(both.clone()));
        for other in ["Running", "Supported", "Planned", "Melted"] {
            assert_eq!(several(&["Denied", other], turned), None, "{other}");
        }
    }
    assert_eq!(
        several(&["Broken"], false),
        Some(anticheat(Broken, &["PunkBuster", "VAC"]))
    );
}

#[test]
fn an_entry_that_cannot_be_read_costs_only_itself() {
    let good = entry("good", "Broken", None);
    let read = |other: Value| parse(json!([other, good]).to_string().as_bytes()).unwrap();
    for bad in [
        json!(null),
        json!("good"),
        json!([]),
        json!({}),
        json!({"name": "a", "storeIds": {}}),
        json!({"status": "Broken", "storeIds": {}}),
        json!({"name": " ", "status": "Broken", "storeIds": {}}),
        json!({"name": "a", "status": 1, "storeIds": {}}),
        // It doesn't say whether it has a number.
        json!({"name": "a", "status": "Broken"}),
        // It has a number, so it isn't one to find by its title.
        json!({"name": "a", "status": "Broken", "storeIds": {"steam": "07"}}),
        json!({"name": "a", "status": "Broken", "storeIds": {"steam": []}}),
        json!({"name": "a", "status": "Broken", "storeIds": ["7"]}),
    ] {
        assert_eq!(read(bad.clone()).len(), 1, "{bad}");
    }
    let plain = Listed {
        name: "a".into(),
        slug: None,
        status: "Melted".into(),
        anticheats: Vec::new(),
        steam: None,
    };
    for odd in [
        json!({"name": "a", "status": "Melted", "storeIds": {}}),
        json!({
            "name": "a\u{202e}", "status": "Melted", "slug": "",
            "anticheats": [1, null, " "], "storeIds": {},
        }),
        json!({"name": "a", "status": "Melted", "slug": 7, "anticheats": "x", "storeIds": null}),
        json!({"name": "a", "status": "Melted", "storeIds": {"steam": null}}),
        json!({"name": "a", "status": "Melted", "storeIds": {"steam": "", "epic": {}}}),
    ] {
        assert_eq!(read(odd.clone())[0], plain, "{odd}");
    }
    for number in [json!("7"), json!(7)] {
        let listed = read(json!({"name": "a", "status": "b", "storeIds": {"steam": number}}));
        assert_eq!(listed[0].steam, Some(7));
    }
    for shape in ["", "{}", "null", "[]", "[1, 2]", "{\"games\": []}", "[{"] {
        assert_eq!(parse(shape.as_bytes()), None, "{shape}");
    }
}

#[test]
fn only_games_that_can_have_a_rating_get_it() {
    let f = Fixture::with_real_list();
    f.game(&steam(578_080));
    let on = |capabilities, platform| f.warned_on(capabilities, platform).is_some();
    assert!(on(Capabilities::LINUX, None));
    assert!(on(Capabilities::LINUX, Some(Platform::Windows)));
    assert!(!on(Capabilities::LINUX, Some(Platform::Native)));
    assert!(!on(Capabilities::MACOS, None));
    let emulation = "[emulation]\nemulator = \"dolphin\"\nrom = \"/rom.iso\"\n";
    for more in ["", emulation] {
        let native = format!("kind = \"native\"\ntitle = \"Valorant\"\n{more}");
        assert_eq!(f.of(&native), None, "{native}");
    }
}

#[test]
fn it_serializes_as_json_output_has_it() {
    assert_eq!(
        serde_json::to_value(anticheat(Denied, &["Vanguard"])).unwrap(),
        json!({
            "status": "denied",
            "names": ["Vanguard"],
            "url": "https://areweanticheatyet.com/",
        })
    );
    assert_eq!(serde_json::to_value(Broken).unwrap(), json!("broken"));
}

#[test]
fn the_list_is_saved_with_its_etag_and_confirmed_a_week_later() {
    let f = Fixture::new();
    f.game(&titled("Valorant"));
    assert_eq!(f.warned(), None);
    let server = Server::start(|_, before| match before {
        0 => Reply::new(200, &[("ETag", "\"one\"")], REAL),
        1 => Reply::new(304, &[], b""),
        _ => Reply::new(
            200,
            &[],
            json!([entry("x", "Broken", None)]).to_string().as_bytes(),
        ),
    });
    let (end, report) = f.ask(&server);
    let report = report.unwrap();
    assert_eq!((end, report.answered), (End::Done, Answered::Found));
    assert_eq!(report.unsaved, None);
    let seen = &server.seen()[0];
    assert_eq!(
        seen.target,
        "/raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/HEAD/games.json"
    );
    assert!(!seen.head.to_lowercase().contains("if-none-match"));
    assert!(f.warned().is_some());
    let saved = f.saved();
    let copy = saved.copy.unwrap();
    assert_eq!(copy.etag.as_deref(), Some("\"one\""));
    assert_eq!(copy.entries.len(), 23);
    assert_eq!(saved.ask_again, copy.fetched + hours(24 * 7));

    // Nothing is sent before a week is over.
    f.list(REAL, 24 * 7 - 1);
    assert!(f.ask(&server).1.is_none());
    assert_eq!(server.count(), 1);

    f.list(REAL, 24 * 7);
    let began = Timestamp::now();
    let (_, report) = f.ask(&server);
    assert_eq!(report.unwrap().answered, Answered::Found);
    let head = server.seen()[1].head.to_lowercase();
    assert!(head.contains("if-none-match: \"one\""), "{head}");
    let saved = f.saved();
    let confirmed = saved.copy.unwrap();
    assert!(confirmed.fetched >= began);
    assert_eq!(saved.ask_again, confirmed.fetched + hours(24 * 7));
    assert_eq!(
        (&confirmed.entries, &confirmed.etag),
        (&copy.entries, &copy.etag)
    );

    // Another list takes the place of all of it.
    f.list(REAL, 24 * 7);
    f.ask(&server);
    let copy = f.saved().copy.unwrap();
    assert_eq!((copy.entries.len(), copy.etag), (1, None));
    assert_eq!(f.warned(), None);
}

#[test]
fn a_list_still_right_is_kept_though_the_cache_was_cleared_meanwhile() {
    let f = Fixture::new();
    f.list(REAL, 24 * 8);
    let file = path(&f.paths);
    let server = Server::start(move |_, _| {
        fs::remove_file(&file).unwrap();
        Reply::new(304, &[], b"")
    });
    f.ask(&server);
    assert_eq!(f.saved().copy.unwrap().entries.len(), 23);
}

#[test]
fn a_failure_keeps_the_list_and_waits_longer_each_time() {
    let real = String::from_utf8(REAL.to_vec()).unwrap();
    let cut = &REAL[..REAL.len() / 2];
    let big = format!("{real}{}", " ".repeat(SIZE_LIMIT));
    let short = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", REAL.len());
    let short = [short.as_bytes(), cut].concat();
    for (what, reply) in [
        ("cut in the file", Reply::new(200, &[], cut)),
        ("cut on its way", Reply::raw(short)),
        ("too big", Reply::new(200, &[], big.as_bytes())),
        ("another shape", Reply::new(200, &[], b"{\"games\": []}")),
        ("nothing in it", Reply::new(200, &[], b"[]")),
        ("gone", Reply::new(404, &[], b"")),
        ("an error", Reply::new(500, &[], b"")),
    ] {
        let f = Fixture::new();
        let server = Server::start(move |_, _| reply.clone());
        let (end, report) = f.ask(&server);
        let report = report.unwrap();
        assert_eq!(end, End::Done, "{what}");
        assert!(matches!(report.answered, Answered::Failed(_)), "{what}");
        assert_eq!((f.saved().copy, f.saved().failures), (None, 1), "{what}");
        // Too soon.
        assert!(f.ask(&server).1.is_none(), "{what}");

        f.list(REAL, 24 * 8);
        let old = f.saved().copy;
        for (failures, wait) in [(1, 1), (2, 2), (3, 4)] {
            let mut saved = f.saved();
            saved.ask_again = Timestamp::now() - hours(1);
            saved::write(&path(&f.paths), &saved);
            let began = Timestamp::now();
            f.ask(&server);
            let saved = f.saved();
            assert_eq!((&saved.copy, saved.failures), (&old, failures), "{what}");
            assert!(saved.ask_again >= began + hours(wait), "{what}");
            assert!(saved.ask_again <= Timestamp::now() + hours(wait), "{what}");
        }
        assert_eq!(server.count(), 4, "{what}");
    }
}

#[test]
fn a_list_of_the_largest_size_is_taken_and_can_be_read_back() {
    let f = Fixture::new();
    // The shortest entries there can be, and one long name.
    let mut body = String::from("[");
    while body.len() < SIZE_LIMIT / 2 {
        body += "{\"name\":\"a\",\"status\":\"b\",\"storeIds\":{}},";
    }
    let end = "\",\"status\":\"b\",\"storeIds\":{}}]";
    body += "{\"slug\":\"a\",\"name\":\"";
    body += &"n".repeat(SIZE_LIMIT - body.len() - end.len());
    body += end;
    assert_eq!(body.len(), 4 * 1024 * 1024);
    let server = Server::start(move |_, _| Reply::new(200, &[], body.as_bytes()));
    let (_, report) = f.ask(&server);
    assert_eq!(report.unwrap().answered, Answered::Found);
    assert!(f.saved().copy.is_some());
    assert!(!is_due(&f.paths));
}

#[test]
fn a_source_that_has_to_wait_is_no_failure_of_the_list() {
    let f = Fixture::new();
    f.list(REAL, 24 * 8);
    let before = f.saved();
    let server = Server::start(|_, _| Reply::new(429, &[], b""));
    let (end, report) = f.ask(&server);
    assert!(matches!(end, End::SlowDown { .. }), "{end:?}");
    assert!(report.is_none());
    let (end, _) = f.ask(&server);
    assert!(matches!(end, End::Paused { .. }), "{end:?}");
    assert_eq!(f.saved(), before);
    // A list that isn't due has nothing to wait for.
    f.list(REAL, 0);
    assert_eq!(f.ask(&server).0, End::Done);
    assert_eq!(server.count(), 1);
}

#[test]
fn nothing_is_sent_on_a_mac_or_once_another_wineo_got_it() {
    let f = Fixture::new();
    let server = Server::start(|_, _| Reply::new(200, &[], REAL));
    let online = f.online(&server);
    let end = online.ask_anticheat_on(
        Capabilities::MACOS,
        &mut || true,
        &mut |_| {},
        &mut |_| panic!("nothing was asked"),
        &Token::new(),
    );
    assert_eq!(end.unwrap(), End::Done);
    // While this one waits for its turn.
    let (sender, waits) = std::sync::mpsc::channel();
    let turn = online.turns.hold(&|| {}, &Token::new()).unwrap().unwrap();
    std::thread::scope(|scope| {
        let asks = scope.spawn(|| {
            let other = f.online(&server);
            other
                .ask_anticheat_on(
                    Capabilities::LINUX,
                    &mut || panic!("it isn't due any more"),
                    &mut |_| sender.send(()).unwrap(),
                    &mut |_| panic!("nothing was asked"),
                    &Token::new(),
                )
                .unwrap()
        });
        waits.recv_timeout(Duration::from_secs(20)).unwrap();
        f.list(REAL, 0);
        drop(turn);
        assert_eq!(asks.join().unwrap(), End::Done);
    });
    f.list(REAL, 24 * 8);
    assert!(f.ask_with(&online, &mut || false).1.is_none());
    assert_eq!(server.count(), 0);
}

#[test]
fn a_damaged_list_is_none_and_gets_a_whole_new_one() {
    let f = Fixture::with_real_list();
    f.game(&titled("Valorant"));
    fs::write(path(&f.paths), "{").unwrap();
    assert_eq!(f.warned(), None);
    let server = Server::start(|_, _| Reply::new(200, &[], REAL));
    f.ask(&server);
    let head = server.seen()[0].head.to_lowercase();
    assert!(!head.contains("if-none-match"), "{head}");
    assert!(f.warned().is_some());
}

#[test]
fn start_anyway_is_remembered_and_cancel_is_not() {
    let f = Fixture::with_real_list();
    f.game(&steam(578_080));
    assert!(f.asks());
    // Nothing is saved by looking, which is all there is to one that's
    // canceled.
    assert!(!f.paths.library_file().exists());
    assert!(f.asks());
    f.accept();
    assert!(!f.asks());
    assert_eq!(
        library::load(&f.paths).environments["game"].anticheat_accepted,
        ["pubg-battlegrounds"]
    );
    // The row stays.
    assert_eq!(f.warned().unwrap().anticheat.status, Broken);
    // So does the answer when the list only says it more strongly.
    f.entries(&[entry("pubg-battlegrounds", "Denied", Some(578_080))]);
    forget_left(&f.paths);
    assert!(!f.asks());
}

#[test]
fn another_entry_asks_again() {
    let f = Fixture::with_real_list();
    f.game(&steam(578_080));
    f.accept();
    f.game(&steam(1_172_470));
    assert!(f.asks());
    f.accept();
    f.game(&steam(578_080));
    assert!(f.asks(), "only the last one is remembered");

    // A second entry for the game is another too, and one fewer isn't.
    let (one, two) = (
        entry("one", "Broken", Some(7)),
        entry("two", "Broken", Some(7)),
    );
    f.game(&steam(7));
    f.entries(std::slice::from_ref(&one));
    f.accept();
    f.entries(&[one.clone(), two]);
    assert!(f.asks());
    f.accept();
    f.entries(&[one]);
    assert!(!f.asks());
}

#[test]
fn a_game_seen_to_leave_the_list_and_come_back_asks_again() {
    let on = json!([
        entry("other", "Broken", None),
        entry("seven", "Broken", Some(7))
    ]);
    for off in [
        json!([entry("other", "Broken", None)]),
        json!([entry("seven", "Running", Some(7))]),
        // Now it's on one that has nothing wrong too.
        json!([
            entry("seven", "Broken", Some(7)),
            entry("more", "Supported", Some(7))
        ]),
        // The list has another entry for it.
        json!([entry("again", "Broken", Some(7))]),
    ] {
        let f = Fixture::new();
        f.list(on.to_string().as_bytes(), 24 * 8);
        f.game(&steam(7));
        f.accept();
        let bodies = Arc::new(Mutex::new(vec![on.clone(), off.clone(), on.clone()]));
        let server = Server::start(move |_, _| {
            let body = bodies.lock().unwrap().pop().unwrap();
            Reply::new(200, &[], body.to_string().as_bytes())
        });
        let next = || {
            let mut saved = f.saved();
            saved.ask_again = Timestamp::now() - hours(1);
            saved::write(&path(&f.paths), &saved);
            f.ask(&server);
        };
        next();
        assert!(!f.asks(), "it never left");
        next();
        assert!(
            library::load(&f.paths).environments["game"]
                .anticheat_accepted
                .is_empty(),
            "{off}"
        );
        next();
        assert!(f.asks(), "{off}");
    }
}

#[test]
fn a_game_whose_number_is_not_known_has_not_left() {
    let f = Fixture::with_real_list();
    f.game(&format!("{WINE}gog_id = \"1\"\n"));
    decide(&f.paths, Some(578_080));
    f.accept();
    let accepted = || {
        let library = library::load(&f.paths);
        !library.environments["game"].anticheat_accepted.is_empty()
    };
    // The cache was cleared, and the list is back first.
    fs::remove_dir_all(f.paths.details_dir()).unwrap();
    forget_left(&f.paths);
    assert!(accepted(), "with no list nothing can be off it");
    f.list(REAL, 0);
    assert_eq!(f.warned(), None);
    forget_left(&f.paths);
    assert!(accepted());
    // Now it's known to have none.
    decide(&f.paths, None);
    forget_left(&f.paths);
    assert!(!accepted());
}

#[test]
fn what_cannot_be_saved_is_told() {
    let f = Fixture::with_real_list();
    f.game(&steam(578_080));
    let about = f.warned().unwrap().about;
    fs::write(f.paths.library_file(), "[broken").unwrap();
    assert!(accept_warning(&f.paths, &about).is_err());
    fs::remove_file(f.paths.library_file()).unwrap();
    assert!(f.asks());
    fs::remove_file(f.paths.environment_config("game")).unwrap();
    assert_eq!(accept_warning(&f.paths, &about).unwrap(), Guarded::Gone);
}

#[test]
fn an_open_question_can_tell_when_it_is_about_something_else() {
    let f = Fixture::new();
    let listed = |slug| entry(slug, "Broken", Some(7));
    f.entries(&[
        listed("a"),
        entry("b", "Broken", Some(8)),
        entry("game", "Broken", None),
    ]);
    f.game(&steam(7));
    let about = || f.warned().map(|warning| warning.about);
    let asked = about();
    assert!(asked.is_some());
    // Nothing that matters to it.
    f.entries(&[json!({
        "name": "New name", "slug": "a", "status": "Denied", "storeIds": {"steam": "7"},
    })]);
    assert_eq!(about(), asked);
    f.accept();
    assert_eq!(about(), asked);

    f.entries(&[listed("other")]);
    assert_ne!(about(), asked, "its entry");
    f.entries(&[listed("a"), entry("a", "Broken", Some(8))]);
    assert_eq!(about(), asked);
    f.game(&steam(8));
    assert_ne!(about(), asked, "its number");
    f.game(&steam(7));
    assert_eq!(about(), asked);
    let text = "[environments.game]\nadded = 2026-11-02T18:04:11Z\n";
    fs::write(f.paths.library_file(), text).unwrap();
    assert_ne!(about(), asked, "a new game under its name");
    f.entries(&[listed("c"), entry("d", "Running", Some(7))]);
    assert_eq!(about(), None);
}

#[test]
fn the_title_and_the_platform_are_found_out_only_when_needed() {
    let f = Fixture::new();
    let asked = |capabilities, config: &str| {
        f.game(config);
        let environment = Environment::load(&f.paths, "game").unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        let warning = warned_on(
            capabilities,
            &f.paths,
            &environment,
            &library::Entry::default(),
            || {
                asked.borrow_mut().push("title");
                "Same".to_owned()
            },
            || {
                asked.borrow_mut().push("platform");
                None
            },
        );
        (warning.is_some(), asked.into_inner())
    };
    let linux = |config: &str| asked(Capabilities::LINUX, config);
    assert_eq!(linux(&steam(7)), (false, vec![]), "no list");
    assert_eq!(linux(WINE), (false, vec![]), "no list");

    f.entries(&[
        entry("seven", "Broken", Some(7)),
        entry("eight", "Running", Some(8)),
    ]);
    assert_eq!(linux(&steam(7)), (true, vec!["platform"]));
    assert_eq!(linux(&steam(8)), (false, vec![]));
    assert_eq!(linux(&steam(9)), (false, vec!["title"]));
    assert_eq!(asked(Capabilities::MACOS, &steam(7)), (false, vec![]));
    assert_eq!(linux("kind = \"native\"\n"), (false, vec![]));
    f.entries(&[entry("same", "Broken", None)]);
    assert_eq!(linux(&steam(9)), (true, vec!["title", "platform"]));
}

#[test]
fn nothing_of_steams_is_read_without_a_list() {
    let f = Fixture::new();
    f.game(&steam(7));
    f.manifest(7, "Seven");
    let global = GlobalConfig::default();
    let environment = Environment::load(&f.paths, "game").unwrap();
    let reads = || {
        crate::read_log::clear();
        let found = warned_on(
            Capabilities::LINUX,
            &f.paths,
            &environment,
            &library::Entry::default(),
            || report::title_of(&f.paths, &global, &environment),
            || report::steam_platform_of(&f.paths, &global, &environment),
        );
        let count = crate::read_log::count;
        (
            found.is_some(),
            count("appmanifest_7.acf"),
            count("appinfo.vdf"),
        )
    };
    assert_eq!(reads(), (false, 0, 0));
    f.entries(&[entry("other", "Broken", None)]);
    assert_eq!(reads(), (false, 1, 0));
    f.entries(&[entry("seven", "Broken", Some(7))]);
    assert_eq!(reads(), (true, 1, 1));
}

#[test]
fn a_steam_game_that_steam_does_not_show_has_not_left() {
    let f = Fixture::new();
    f.entries(&[entry("same", "Broken", None)]);
    // What it was imported as, which Steam calls something else now.
    f.game(&format!("{}title = \"Old\"\n", steam(7)));
    f.manifest(7, "Same");
    f.accept();
    let accepted = || {
        forget_left(&f.paths);
        let library = library::load(&f.paths);
        !library.environments["game"].anticheat_accepted.is_empty()
    };
    assert!(accepted());
    fs::remove_file(f.manifest_file(7)).unwrap();
    assert!(accepted(), "its library isn't mounted");
    f.manifest(7, "");
    assert!(accepted(), "its manifest has no name");
    fs::write(f.manifest_file(7), "not vdf {").unwrap();
    assert!(accepted(), "its manifest can't be read");
    f.manifest(7, "Same");
    assert!(!f.asks());
    f.manifest(7, "Another");
    assert!(!accepted());

    // Its number says enough without a title.
    f.manifest(7, "Same");
    f.accept();
    fs::remove_file(f.manifest_file(7)).unwrap();
    f.entries(&[
        entry("same", "Broken", None),
        entry("seven", "Running", Some(7)),
    ]);
    assert!(!accepted());
}

#[test]
fn an_entry_that_left_is_forgotten_for_a_game_that_cannot_be_told() {
    let other = entry("other", "Broken", None);
    let accepted = |f: &Fixture| {
        forget_left(&f.paths);
        let library = library::load(&f.paths);
        !library.environments["game"].anticheat_accepted.is_empty()
    };
    for left in [None, Some(entry("it", "Running", None))] {
        let left: Vec<Value> = left.into_iter().chain([other.clone()]).collect();

        // An uninstalled Steam game, which was on it by its number.
        let f = Fixture::new();
        let on = [entry("it", "Broken", Some(7)), other.clone()];
        f.entries(&on);
        f.game(&steam(7));
        f.accept();
        assert!(accepted(&f));
        f.entries(&left);
        assert!(!accepted(&f));
        f.entries(&on);
        assert!(f.asks());

        // One on it by its title, in a library that isn't mounted.
        let f = Fixture::new();
        let on = [entry("it", "Broken", None), other.clone()];
        f.entries(&on);
        f.game(&steam(7));
        f.manifest(7, "It");
        f.accept();
        fs::remove_file(f.manifest_file(7)).unwrap();
        f.entries(&on);
        assert!(accepted(&f), "its entry never left");
        f.entries(&left);
        assert!(!accepted(&f));

        // A GOG game whose number isn't known since the cache was cleared.
        let f = Fixture::new();
        let on = [entry("it", "Broken", Some(7)), other.clone()];
        f.entries(&on);
        f.game(&format!("{WINE}gog_id = \"1\"\n"));
        decide(&f.paths, Some(7));
        f.accept();
        fs::remove_dir_all(f.paths.details_dir()).unwrap();
        f.entries(&on);
        assert!(accepted(&f));
        f.entries(&left);
        assert!(!accepted(&f));
    }
}

#[test]
fn what_the_list_says_is_kept_short() {
    let listed = |slug: &str, names: &[String]| {
        let entry = json!({
            "name": "Game", "slug": slug, "status": "Broken",
            "anticheats": names, "storeIds": {},
        });
        parse(json!([entry]).to_string().as_bytes())
    };
    let names = |names: &[String]| {
        let entries = listed("a", names).unwrap();
        problem(entries.iter().collect()).unwrap().0.names
    };
    // By characters, so none is cut in two.
    let longest = "é".repeat(80);
    assert_eq!(names(&[format!("{longest}é")]), [longest.as_str()]);
    assert_eq!(names(std::slice::from_ref(&longest)), [longest]);
    let spaced = format!("{} b", "a".repeat(79));
    assert_eq!(names(&[spaced]), ["a".repeat(79)]);

    // Each counts once.
    let many: Vec<String> = (0..24).map(|n| format!("Guard {}", n / 2)).collect();
    let shown: Vec<String> = (0..10).map(|n| format!("Guard {n}")).collect();
    assert_eq!(names(&many), shown);

    let id = "é".repeat(200);
    assert_eq!(listed(&id, &[]).unwrap()[0].id(), id);
    assert_eq!(listed(&format!("{id}é"), &[]), None);
    // Without a slug the name is its id.
    let unslugged = |name: &str| {
        let entry = json!({"name": name, "status": "Broken", "storeIds": {}});
        parse(json!([entry]).to_string().as_bytes()).is_some()
    };
    assert!(unslugged(&id));
    assert!(!unslugged(&format!("{id}é")));
}

#[test]
fn a_list_that_is_mostly_unreadable_keeps_the_old_one() {
    let good = entry("good", "Broken", None);
    // As if `storeIds` had another name now.
    let bad = json!({"name": "a", "slug": "a", "status": "Broken", "stores": {}});
    let body = |entries: &[&Value]| json!(entries).to_string();
    let half = parse(body(&[&bad, &good, &bad, &good]).as_bytes());
    assert_eq!(half.unwrap().len(), 2);
    let less = body(&[&bad, &good, &bad, &good, &bad]);
    assert_eq!(parse(less.as_bytes()), None);

    let f = Fixture::new();
    f.list(REAL, 24 * 8);
    let old = f.saved().copy;
    let server = Server::start(move |_, _| Reply::new(200, &[], less.as_bytes()));
    let (_, report) = f.ask(&server);
    assert!(matches!(report.unwrap().answered, Answered::Failed(_)));
    assert_eq!((f.saved().copy, f.saved().failures), (old, 1));
}

/// Looks and asks as the front ends do, on the platform its parent set.
#[cfg(debug_assertions)]
#[test]
fn platform_child() {
    let Some(platform) = std::env::var_os("WINEO_ANTICHEAT_TEST_CHILD") else {
        return;
    };
    let is_linux = platform == "linux";
    let f = Fixture::with_real_list();
    f.game(&steam(578_080));
    let environment = Environment::load(&f.paths, "game").unwrap();
    let entry = library::Entry::default();
    let found = warned(&f.paths, &environment, &entry, || "PUBG".into(), || None);
    assert_eq!(found.is_some(), is_linux);

    f.list(REAL, 24 * 8);
    let server = Server::start(|_, _| Reply::new(200, &[], REAL));
    let online = f.online(&server);
    let ask = |wanted: bool| {
        let mut reports = Vec::new();
        let end = online
            .ask_anticheat(
                &mut || wanted,
                &mut |_| {},
                &mut |report| reports.push(report.answered),
                &Token::new(),
            )
            .unwrap();
        assert_eq!(end, End::Done);
        reports
    };
    assert_eq!((ask(false), server.count()), (vec![], 0));
    let (reports, sent) = if is_linux {
        (vec![Answered::Found], 1)
    } else {
        (vec![], 0)
    };
    assert_eq!((ask(true), server.count()), (reports, sent));
    assert_eq!(is_due(&f.paths), !is_linux);
}

/// In processes of their own, since the switch is the environment's. A build
/// without debug assertions doesn't read it.
#[cfg(debug_assertions)]
#[test]
fn warning_and_asking_follow_this_platforms_list() {
    for platform in ["linux", "macos"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "details::anticheat::tests::platform_child"])
            .env("WINEO_ANTICHEAT_TEST_CHILD", platform)
            .env(crate::capabilities::TEST_SWITCH, platform)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && said.contains("1 passed"),
            "{platform}: {said}"
        );
    }
}

impl Fixture {
    /// Gives the game a number.
    fn give(&self, number: u32) {
        let app_id = library::AppId::parse(&number.to_string());
        let set = library::set_app_id_for(&self.paths, "game", None, app_id);
        assert_eq!(set.unwrap(), Guarded::Set(true));
    }
}

#[test]
fn a_number_you_gave_goes_before_the_match_and_the_title() {
    let pubg = anticheat(Broken, &["Zakynthos", "BattlEye", "UNCHEATER"]);
    for id in ["", "gog_id = \"1\"\n", "epic_id = \"Min\"\n"] {
        let f = Fixture::with_real_list();
        f.game(&format!("{WINE}{id}title = \"Another\"\n"));
        assert_eq!(f.warned(), None, "{id}");
        f.give(578_080);
        let warning = f.warned().unwrap();
        assert_eq!(warning.anticheat, pubg, "{id}");
        // Its match is another game, which is on the list too.
        if id.starts_with("gog") {
            decide(&f.paths, Some(1_172_470));
            assert_eq!(f.warned().unwrap(), warning);
        }
        // A question that's open is about the old number.
        f.give(359_550);
        assert_ne!(f.warned().unwrap().about, warning.about, "{id}");
    }

    // One with nothing wrong on the list says more than the title does.
    let f = Fixture::with_real_list();
    f.game(&titled("Valorant"));
    assert!(f.warned().is_some());
    f.give(976_730);
    assert_eq!(f.warned(), None);
}

#[test]
fn a_game_given_a_number_leaves_the_list_though_its_match_is_not_known() {
    let f = Fixture::new();
    let seven = entry("seven", "Broken", Some(7));
    f.entries(std::slice::from_ref(&seven));
    f.game(&format!("{WINE}gog_id = \"1\"\n"));
    f.give(7);
    f.accept();
    let accepted = || {
        forget_left(&f.paths);
        let library = library::load(&f.paths);
        !library.environments["game"].anticheat_accepted.is_empty()
    };
    assert!(accepted());
    // The entry it was accepted for is still a reason to warn, but not for
    // this game any more.
    f.entries(&[seven, entry("more", "Supported", Some(7))]);
    assert!(!accepted());
}

#[test]
fn a_saved_list_is_cleaned_like_one_that_just_came() {
    let f = Fixture::new();
    f.game(&titled("Game"));
    let long = "x".repeat(300);
    let mut names = vec![
        "A\u{1b}[31m\u{202e}\nB".to_owned(),
        " ".to_owned(),
        long.clone(),
    ];
    names.extend((0..40).map(|n| format!("Guard {n}")));
    let saved = |slug: &str| {
        json!({
            "copy": {"fetched": Timestamp::now(), "etag": null, "entries": [
                {"name": " \u{202e}Game\n", "slug": slug, "status": "Broken", "anticheats": names},
                {"name": "\u{1b}", "status": "Broken"},
            ]},
            "failures": 0, "ask_again": Timestamp::now(),
        })
    };
    let write = |contents: Value| {
        fs::create_dir_all(f.paths.details_dir()).unwrap();
        fs::write(path(&f.paths), contents.to_string()).unwrap();
    };
    write(saved("\u{202e}game "));
    let entries = f.saved().copy.unwrap().entries;
    let [listed] = &entries[..] else {
        panic!("{entries:?}");
    };
    assert_eq!((listed.name.as_str(), listed.id()), ("Game", "game"));
    assert_eq!(listed.anticheats.len(), 20);
    let shown = f.warned().unwrap().anticheat.names;
    assert_eq!(shown[..3], ["A[31m B", &long[..80], "Guard 0"]);
    assert_eq!(shown.len(), 10);

    // One whose id is too long is left out, as from the list.
    write(saved(&long));
    assert_eq!(f.warned(), None);
}
