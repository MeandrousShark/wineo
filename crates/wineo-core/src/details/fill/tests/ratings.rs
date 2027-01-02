//! The fill and the open panel finding numbers and ratings.

use std::collections::BTreeMap;

use super::*;
use crate::capabilities::Feature;
use crate::details::{NumberFrom, Tier};
use crate::steam::appinfo_fixture::{self, App};

/// What the stand-in server knows, by what's asked for: `gog:1` for
/// GamesDB, `item:1` for Steam, and `rating:1` for ProtonDB. Steam doesn't
/// show a number that isn't here, and the others answer 404.
#[derive(Clone, Default)]
struct World(Arc<Mutex<BTreeMap<String, Value>>>);

impl World {
    fn set(&self, key: &str, value: Value) -> &Self {
        self.0.lock().unwrap().insert(key.to_owned(), value);
        self
    }

    /// A GamesDB answer about a game with these Steam numbers.
    fn game(&self, key: &str, title: &str, numbers: &[u32]) -> &Self {
        let (store, id) = key.split_once(':').unwrap();
        let releases: Vec<Value> = numbers
            .iter()
            .map(|id| json!({"platform_id": "steam", "external_id": id.to_string()}))
            .collect();
        self.set(
            key,
            json!({
                "external_id": id,
                "platform_id": store,
                "title": {"*": title},
                "game": {"developers": [{"name": "Them"}], "releases": releases},
            }),
        )
    }

    fn item(&self, number: u32, title: &str) -> &Self {
        self.set(
            &format!("item:{number}"),
            json!({
                "id": number,
                "success": 1,
                "type": 0,
                "name": title,
                "tagids": [19],
                "basic_info": {"developers": [{"name": "Them Ltd."}]},
            }),
        )
    }

    fn rating(&self, number: u32, tier: &str) -> &Self {
        let value = json!({"tier": tier, "total": 9});
        self.set(&format!("rating:{number}"), value)
    }

    /// The server fails whatever request this is in.
    fn fail(&self, key: &str) -> &Self {
        self.set(key, json!("fails"))
    }

    fn reply(&self, target: &str) -> Reply {
        let fails = || Reply::new(500, &[], b"");
        let known = self.0.lock().unwrap();
        let asked = asked_any(target);
        let Some(numbers) = asked.strip_prefix("steam:") else {
            return match known.get(&asked) {
                None => Reply::new(404, &[], b""),
                Some(Value::String(_)) => fails(),
                Some(value) => body(value),
            };
        };
        let mut items = Vec::new();
        for number in numbers.split(',') {
            match known.get(&format!("item:{number}")) {
                None => {
                    let number: u32 = number.parse().unwrap();
                    items.push(json!({"id": number, "success": 15}));
                }
                Some(Value::String(_)) => return fails(),
                Some(value) => items.push(value.clone()),
            }
        }
        body(&json!({"response": {"store_items": items}}))
    }

    fn server(&self) -> Server {
        let world = self.clone();
        Server::start(move |target, _| world.reply(target))
    }
}

fn asked_any(target: &str) -> String {
    match target.strip_prefix("/www.protondb.com/api/v1/reports/summaries/") {
        Some(file) => format!("rating:{}", file.strip_suffix(".json").unwrap()),
        None => asked(target),
    }
}

fn all_requests(server: &Server) -> Vec<String> {
    let seen = server.seen();
    seen.iter().map(|seen| asked_any(&seen.target)).collect()
}

impl Fixture {
    fn add_new(&self, name: &str, id: &str) {
        add_unrated(&self.paths, name, id);
    }

    /// Makes the game one that runs on Linux itself.
    fn make_native(&self, name: &str) {
        let file = self.paths.environment_config(name);
        let text = fs::read_to_string(&file).unwrap();
        let id = text.lines().last().unwrap();
        fs::write(
            file,
            format!("schema_version = 1\nkind = \"native\"\n{id}\n"),
        )
        .unwrap();
    }

    /// The number and the tier that are shown for a game.
    fn shown(&self, name: &str) -> Option<(u32, Option<Tier>)> {
        let config = Environment::load(&self.paths, name).unwrap().config;
        let shown = rating::rated_on(
            Capabilities::LINUX,
            &self.paths,
            GameOf::new(&config, None),
            None,
        )?;
        let tier = shown.rating.and_then(|copy| match copy.rating {
            Rating::Rated { tier, .. } => Some(tier),
            _ => None,
        });
        Some((shown.app_id, tier))
    }

    /// As if the details of `id` were fetched so long ago that the panel
    /// asks for them again.
    fn age(&self, id: &StoreId) {
        let copy = self.saved(id).unwrap().copy.unwrap();
        let said = Said::Known(Box::new(copy.record));
        self.keep(id, EN, said, 24 * 31);
    }

    fn fail_number(&self, number: u32, hours: i64) {
        self.keep(&steam(number), EN, failed(), hours);
    }
}

#[test]
fn a_gog_game_gets_its_details_its_number_and_its_rating() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.wants.lock().unwrap().language = Language::German;
    let world = World::default();
    world
        .game("gog:1", "Hades", &[10, 100_004])
        .item(10, "HADES™")
        .rating(10, "gold");
    let server = world.server();
    let mut fill = f.fill(&server);
    for (asked, tried) in [("gog:1", 0), ("steam:10,100004", 0), ("rating:10", 1)] {
        let Next::Again(found) = f.turn(&mut fill) else {
            panic!("{asked}");
        };
        assert!(found.contains(&gog("1")), "{asked} {found:?}");
        assert_eq!(all_requests(&server).last().unwrap(), asked);
        assert_eq!(fill.progress(), Some(count(tried, 1)), "{asked}");
        let list = List::read(&f.paths, &AppInfoCache::new(), Capabilities::LINUX);
        assert_eq!(list.unwrap().progress(), count(tried, 1));
    }
    // Titles are compared in English, whatever wineo speaks.
    assert!(server.seen()[1].target.contains("english"));
    assert_eq!(f.shown("a"), Some((10, Some(Tier::Gold))));
    let config = Environment::load(&f.paths, "a").unwrap().config;
    let game = GameOf::new(&config, None);
    let shown = rating::rated_on(Capabilities::LINUX, &f.paths, game, None);
    assert_eq!(shown.unwrap().from, NumberFrom::Match);
    assert!(matches!(f.run(&mut fill), Next::Wait(_)));
    assert!(matches!(f.run(&mut f.fill(&server)), Next::Wait(_)));
    assert_eq!(server.count(), 3);
}

#[test]
fn steam_games_come_first_and_each_other_gets_all_it_needs_before_the_next() {
    let f = Fixture::new();
    f.add_new("g1", "gog:1");
    f.add_new("s", "steam:5");
    f.add_new("g2", "epic:Min");
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .game("epic:Min", "Two", &[12])
        .item(5, "Five")
        .item(11, "One")
        .item(12, "Two")
        .rating(5, "silver");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(
        all_requests(&server),
        [
            "steam:5",
            "epic:Min",
            "steam:12",
            "rating:12",
            "rating:5",
            "gog:1",
            "steam:11",
            "rating:11"
        ]
    );
    assert_eq!(f.shown("s"), Some((5, Some(Tier::Silver))));
    assert_eq!(fill.progress(), Some(count(3, 3)));
}

#[test]
fn games_with_one_number_share_its_rating() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.add_new("b", "epic:Min");
    f.add_new("c", "gog:1");
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .game("epic:Min", "One", &[11])
        .item(11, "One")
        .rating(11, "gold");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    // The second finds Steam's answer there too.
    assert_eq!(
        all_requests(&server),
        ["gog:1", "steam:11", "rating:11", "epic:Min"]
    );
    assert_eq!(fill.progress(), Some(count(3, 3)));
    for name in ["a", "b", "c"] {
        assert_eq!(f.shown(name), Some((11, Some(Tier::Gold))));
    }
}

#[test]
fn a_game_with_no_number_is_done_without_a_rating() {
    for numbers in [&[][..], &[1, 2, 3, 4, 5, 6]] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        let world = World::default();
        world.game("gog:1", "One", numbers);
        let server = world.server();
        let mut fill = f.fill(&server);
        f.turn(&mut fill);
        assert_eq!(fill.progress(), Some(count(1, 1)));
        f.run(&mut fill);
        assert_eq!(all_requests(&server), ["gog:1"]);
        assert_eq!(f.shown("a"), None);
    }
}

#[test]
fn a_native_gog_game_gets_details_and_nothing_more() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.make_native("a");
    let world = World::default();
    world.game("gog:1", "One", &[11]).item(11, "One");
    let server = world.server();
    for front in [None, Some("a")] {
        f.open(front);
        let mut fill = f.fill(&server);
        f.run(&mut fill);
        assert_eq!(all_requests(&server), ["gog:1"]);
        assert_eq!(fill.progress(), Some(count(1, 1)));
    }
}

#[test]
fn a_steam_game_gets_a_rating_unless_it_runs_natively() {
    // Steam's files are never looked at without it.
    if !Capabilities::current().has(Feature::Steam) {
        return;
    }
    let f = Fixture::new();
    let root = f.root.path().join(".local/share/Steam");
    fs::create_dir_all(root.join("steamapps")).unwrap();
    fs::create_dir_all(root.join("appcache")).unwrap();
    fs::create_dir_all(root.join("config")).unwrap();
    let app = |id, oslist| App {
        id,
        oslist,
        kind: Some("game"),
    };
    let apps = [
        app(1, Some("windows,linux")),
        app(2, Some("windows")),
        app(3, Some("windows,linux")),
        app(4, Some("windows,linux")),
        app(5, None),
    ];
    let info = appinfo_fixture::build(&apps);
    fs::write(root.join("appcache/appinfo.vdf"), info).unwrap();
    // 3 was put on Proton by hand, and 4 isn't installed.
    let tools = "\"InstallConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"CompatToolMapping\" { \"3\" { \"name\" \"GE-Proton\" } } } } } }";
    fs::write(root.join("config/config.vdf"), tools).unwrap();
    for id in [1, 2, 3, 5] {
        let manifest =
            format!("\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"G\" \"StateFlags\" \"4\" }}");
        let file = format!("steamapps/appmanifest_{id}.acf");
        fs::write(root.join(file), manifest).unwrap();
    }
    for id in 1..=5 {
        f.add_new(&format!("s{id}"), &format!("steam:{id}"));
    }
    let world = World::default();
    for id in 1..=5 {
        world.item(id, "G");
    }
    let server = world.server();
    f.open(Some("s1"));
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    let mut ratings = all_requests(&server);
    ratings.retain(|asked| asked.starts_with("rating:"));
    assert_eq!(ratings, ["rating:5", "rating:4", "rating:3", "rating:2"]);
    assert_eq!(fill.progress(), Some(count(5, 5)));
}

#[test]
fn another_spelling_of_a_native_games_number_asks_for_nothing() {
    let f = Fixture::new();
    let root = f.root.path().join(".local/share/Steam");
    fs::create_dir_all(root.join("steamapps")).unwrap();
    fs::create_dir_all(root.join("appcache")).unwrap();
    let info = appinfo_fixture::build(&[appinfo_fixture::game(7, Some("linux"))]);
    fs::write(root.join("appcache/appinfo.vdf"), info).unwrap();
    let manifest = "\"AppState\" { \"appid\" \"7\" \"name\" \"G\" \"StateFlags\" \"4\" }";
    fs::write(root.join("steamapps/appmanifest_7.acf"), manifest).unwrap();
    f.add_new("a", "steam:0007");
    f.open(Some("a"));
    let world = World::default();
    world.item(7, "G");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(all_requests(&server), [""; 0]);
    assert_eq!(fill.progress(), Some(count(0, 0)));
}

#[test]
fn on_a_mac_games_get_details_and_nothing_more() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.add_new("s", "steam:5");
    f.open(Some("a"));
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .item(11, "One")
        .item(5, "Five");
    let server = world.server();
    let mut fill = f.fill(&server);
    fill.capabilities = Capabilities::MACOS;
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["gog:1", "steam:5"]);
    assert_eq!(fill.progress(), Some(count(2, 2)));
}

#[test]
fn a_game_that_turns_native_while_its_turn_comes_is_not_asked_about() {
    for is_panel in [false, true] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        let world = World::default();
        world.game("gog:1", "One", &[11]).item(11, "One");
        let server = world.server();
        let mut fill = f.fill(&server);
        f.turn(&mut fill);
        f.open(is_panel.then_some("a"));
        let change = || f.make_native("a");
        let (_, looks) = turn_changing(&f, &mut fill, GAP_OVER, &change);
        assert!(looks >= GAP_OVER);
        f.run(&mut fill);
        assert_eq!(all_requests(&server), ["gog:1"], "{is_panel}");
    }
}

#[test]
fn a_number_that_fails_leaves_no_number_until_it_answers() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    let world = World::default();
    world
        .game("gog:1", "One", &[11, 12])
        .item(11, "Another")
        .item(12, "One")
        .set("item:12", json!({"id": 99, "success": 1}));
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["gog:1", "steam:11,12"]);
    assert_eq!(f.shown("a"), None);
    assert_eq!(fill.progress(), Some(count(1, 1)), "it was tried");

    // Its time comes, and only it is asked about.
    f.fail_number(12, 30);
    world.item(12, "One");
    fill.looked = Instant::now().checked_sub(LOOK_AGAIN);
    f.turn(&mut fill);
    assert_eq!(f.shown("a"), Some((12, None)));
    assert_eq!(fill.progress(), Some(count(1, 1)), "the bar stays away");
    f.run(&mut fill);
    assert_eq!(all_requests(&server)[2..], ["steam:12", "rating:12"]);
}

#[test]
fn numbers_that_fail_together_are_asked_about_alone() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    let world = World::default();
    world
        .game("gog:1", "One", &[11, 12, 13])
        .item(11, "One")
        .fail("item:12");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    let split = ["steam:11,12,13", "steam:11", "steam:12", "steam:13"];
    assert_eq!(all_requests(&server)[1..], split);
    assert_eq!(f.saved(&steam(12)).unwrap().failures, 1);

    // Two that failed before never go together, after a restart too.
    f.fail_number(12, 30);
    f.fail_number(13, 30);
    world.item(12, "Another");
    f.run(&mut f.fill(&server));
    assert_eq!(
        all_requests(&server)[5..],
        ["steam:12", "steam:13", "rating:11"]
    );
}

#[test]
fn a_changed_number_shows_the_old_rating_until_the_new_one_is_decided() {
    // To another number, and to none.
    for (new, decided) in [(Some(12), Some((12, None))), (None, None)] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        let world = World::default();
        world
            .game("gog:1", "One", &[11])
            .item(11, "One")
            .rating(11, "gold")
            .rating(12, "silver");
        let server = world.server();
        f.run(&mut f.fill(&server));
        let old = Some((11, Some(Tier::Gold)));
        assert_eq!(f.shown("a"), old);

        world.game("gog:1", "One", &[12, 13]).fail("item:12");
        if let Some(number) = new {
            world.item(number, "One");
        } else {
            world.item(12, "Another");
        }
        world.set("item:13", json!({"id": 99, "success": 1}));
        f.age(&gog("1"));
        f.open(Some("a"));
        // Stopped after every request.
        let step = || {
            let before = server.count();
            f.turn(&mut f.fill(&server));
            assert_eq!(server.count(), before + 1);
            all_requests(&server).pop().unwrap()
        };
        assert_eq!(f.shown("a"), old);
        assert_eq!(step(), "gog:1");
        assert_eq!(f.shown("a"), old);
        assert_eq!(step(), "steam:12,13");
        assert_eq!(f.shown("a"), old, "13 failed, so nothing is decided");
        f.run(&mut f.fill(&server));
        assert_eq!(f.shown("a"), old);

        world.0.lock().unwrap().remove("item:13");
        f.fail_number(13, 30);
        assert_eq!(step(), "steam:13");
        assert_eq!(f.shown("a"), decided);
        if new.is_some() {
            assert_eq!(step(), "rating:12");
            assert_eq!(f.shown("a"), Some((12, Some(Tier::Silver))));
        }
        let before = server.count();
        f.run(&mut f.fill(&server));
        assert_eq!(server.count(), before);
    }
}

#[test]
fn a_game_gamesdb_says_nothing_about_any_more_loses_its_rating() {
    let only_a_title = json!({
        "external_id": "1",
        "platform_id": "gog",
        "title": {"*": "One"},
        "game": {},
    });
    // In the open panel, and in the fill after a run that was stopped.
    for is_panel in [true, false] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        let world = World::default();
        world
            .game("gog:1", "One", &[11])
            .item(11, "One")
            .rating(11, "gold");
        let server = world.server();
        f.run(&mut f.fill(&server));
        let old = Some((11, Some(Tier::Gold)));
        assert_eq!(f.shown("a"), old);

        f.open(is_panel.then_some("a"));
        if is_panel {
            f.age(&gog("1"));
            world.fail("gog:1");
            f.run(&mut f.fill(&server));
            assert_eq!(server.count(), 4);
            assert_eq!(f.shown("a"), old, "a failure");
            f.age(&gog("1"));
            world.set("gog:1", only_a_title.clone());
        } else {
            f.keep(&gog("1"), EN, Said::Unknown, 1);
            assert_eq!(f.shown("a"), old, "until it's decided");
        }
        let before = server.count();
        f.turn(&mut f.fill(&server));
        assert_eq!(server.count() - before, usize::from(is_panel));
        assert!(f.saved(&gog("1")).unwrap().is_unknown);
        assert_eq!(f.shown("a"), None);

        // Its numbers are back.
        f.keep(&gog("1"), EN, Said::Unknown, 24 * 31);
        world.game("gog:1", "One", &[11]);
        f.open(Some("a"));
        f.run(&mut f.fill(&server));
        assert_eq!(f.shown("a"), old);
    }
}

#[test]
fn answers_saved_by_a_run_that_was_stopped_only_have_to_be_gone_by() {
    for is_panel in [false, true] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        f.open(is_panel.then_some("a"));
        let world = World::default();
        world
            .game("gog:1", "One", &[11])
            .item(11, "One")
            .rating(11, "gold");
        let server = world.server();
        f.run(&mut f.fill(&server));
        let numbers = fs::read_dir(f.paths.details_dir()).unwrap();
        let file = numbers
            .map(|file| file.unwrap().path())
            .find(|file| file.to_str().unwrap().contains("number-"));
        fs::remove_file(file.unwrap()).unwrap();
        assert_eq!(f.shown("a"), None);
        let mut fill = f.fill(&server);
        fill.refresh();
        assert_eq!(fill.progress(), Some(count(1, 1)));
        f.run(&mut fill);
        assert_eq!(f.shown("a"), Some((11, Some(Tier::Gold))));
        assert_eq!(server.count(), 3);
    }
}

#[test]
fn only_the_panel_asks_for_a_newer_rating() {
    let f = Fixture::new();
    f.add_new("a", "steam:5");
    f.keep(&steam(5), EN, known(), 1);
    let day = SignedDuration::from_hours(24);
    let gold = Rating::Rated {
        tier: Tier::Gold,
        recent: None,
        reports: 1,
    };
    let world = World::default();
    world.fail("rating:5");
    let server = world.server();
    for (rating, days) in [(gold, 6), (gold, 8), (Rating::NoReports, 8)] {
        rating::keep(&f.paths, 5, Ok(rating), Timestamp::now() - day * days);
        f.open(None);
        let before = server.count();
        f.run(&mut f.fill(&server));
        assert_eq!(server.count(), before);
        f.open(Some("a"));
        f.run(&mut f.fill(&server));
        assert_eq!(server.count() - before, usize::from(days == 8));
    }
    rating::keep(&f.paths, 5, Ok(gold), Timestamp::now() - day * 8);
    f.run(&mut f.fill(&server));
    assert_eq!(f.shown("a"), Some((5, Some(Tier::Gold))), "a failure");
    world.rating(5, "silver");
    rating::keep(&f.paths, 5, Ok(gold), Timestamp::now() - day * 8);
    f.run(&mut f.fill(&server));
    assert_eq!(f.shown("a"), Some((5, Some(Tier::Silver))));
}

#[test]
fn a_rating_that_failed_is_tried_and_asked_for_again_later() {
    let f = Fixture::new();
    f.add_new("a", "steam:5");
    f.add_new("b", "steam:6");
    let world = World::default();
    world.item(5, "A").item(6, "B").fail("rating:6");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["steam:6,5", "rating:6", "rating:5"]);
    assert_eq!(fill.progress(), Some(count(2, 2)));
    let failed = Err(Text::plain("before"));
    let (_, unsaved) = rating::keep(
        &f.paths,
        6,
        failed,
        Timestamp::now() - SignedDuration::from_hours(30),
    );
    assert_eq!(unsaved, None);
    // With a new game there, the one that failed goes last.
    f.add_new("c", "steam:7");
    world.item(7, "C");
    fill.look_again();
    f.run(&mut fill);
    assert_eq!(
        all_requests(&server)[3..],
        ["steam:7", "rating:7", "rating:6"]
    );
}

#[test]
fn details_that_recover_do_not_bring_the_bar_back() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    let world = World::default();
    world.fail("gog:1").item(11, "One");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(fill.progress(), Some(count(1, 1)));
    world.game("gog:1", "One", &[11]);
    f.keep(&gog("1"), EN, failed(), 30);
    fill.look_again();
    while !matches!(f.turn(&mut fill), Next::Wait(_)) {
        assert_eq!(fill.progress(), Some(count(1, 1)));
    }
    assert_eq!(server.count(), 4);

    // A cleared cache is a new start.
    fs::remove_dir_all(f.paths.details_dir()).unwrap();
    crate::details::keep_fresh_anticheat_list(&f.paths);
    fill.look_again();
    fill.refresh();
    assert_eq!(fill.progress(), Some(count(0, 1)));
    f.turn(&mut fill);
    assert_eq!(fill.progress(), Some(count(0, 1)), "only the details");
    f.run(&mut fill);
    assert_eq!(fill.progress(), Some(count(1, 1)));
}

#[test]
fn a_source_that_waits_leaves_the_others_going() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.add_new("b", "gog:2");
    f.add_new("s", "steam:5");
    let world = World::default();
    world
        .game("gog:1", "One", &[])
        .game("gog:2", "Two", &[12])
        .item(12, "Two")
        .item(5, "Five");
    let asked = world.clone();
    let server = Server::start(move |target, _| {
        if asked_any(target).starts_with("rating:") {
            return Reply::new(403, &[], b"");
        }
        asked.reply(target)
    });
    let mut fill = f.fill(&server);
    f.open(Some("s"));
    f.run(&mut fill);
    let mut all = all_requests(&server);
    all.sort();
    assert_eq!(all, ["gog:1", "gog:2", "rating:5", "steam:12", "steam:5"]);
    let [waiting] = fill.waiting()[..] else {
        panic!("{:?}", fill.waiting());
    };
    assert_eq!(
        (waiting.source, waiting.why),
        (Source::ProtonDb, Why::SlowDown)
    );
    assert_eq!(fill.progress(), Some(count(1, 3)));
}

#[test]
fn a_no_stops_numbers_and_ratings_too() {
    // Each with how many requests come before the one that's stopped.
    for before in [1, 2] {
        for is_panel in [false, true] {
            let setup = || {
                let f = Fixture::new();
                f.add_new("a", "gog:1");
                f
            };
            let world = World::default();
            world
                .game("gog:1", "One", &[11])
                .item(11, "One")
                .rating(11, "gold");
            // At every look while it's prepared.
            for after in 1.. {
                let f = setup();
                let server = world.server();
                let mut fill = f.fill(&server);
                for _ in 0..before {
                    f.turn(&mut fill);
                }
                f.open(is_panel.then_some("a"));
                let off = || {
                    library::set_details_lookup(&f.paths, false).unwrap();
                };
                let (_, looks) = turn_changing(&f, &mut fill, after, &off);
                if looks < after {
                    assert!(after > GAP_OVER);
                    break;
                }
                assert_eq!(server.count(), before, "{is_panel} {after}");
                assert_eq!(f.turn(&mut fill), Next::Off);
            }
            // And while the answer is on its way.
            let f = setup();
            let (answers, paths) = (world.clone(), f.paths.clone());
            let server = Server::start(move |target, seen| {
                if seen == before {
                    library::set_details_lookup(&paths, false).unwrap();
                }
                answers.reply(target)
            });
            let mut fill = f.fill(&server);
            for _ in 0..before {
                f.turn(&mut fill);
            }
            f.open(is_panel.then_some("a"));
            f.turn(&mut fill);
            assert_eq!(server.count(), before + 1);
            assert_eq!(f.turn(&mut fill), Next::Off);
            assert_eq!(f.saved(&steam(11)).is_some(), before == 2);
            assert_eq!(rating::load(&f.paths, 11), None);
            assert_eq!(f.shown("a"), (before == 2).then_some((11, None)));
        }
    }
}

#[test]
fn a_rating_or_number_that_cannot_be_saved_stops_it() {
    let number = |f: &Fixture| number::path(&f.paths, &gog("1"));
    let rating = |f: &Fixture| rating::path(&f.paths, 11);
    // Each with the request whose answer can't be saved. With no numbers,
    // GamesDB's answer decides at once.
    let cases: [(&[u32], usize); 3] = [(&[], 1), (&[11], 2), (&[11], 3)];
    for (numbers, last) in cases {
        let f = Fixture::new();
        let file = if last == 3 { rating(&f) } else { number(&f) };
        f.add_new("a", "gog:1");
        let world = World::default();
        world
            .game("gog:1", "One", numbers)
            .item(11, "One")
            .rating(11, "gold");
        let server = world.server();
        let mut fill = f.fill(&server);
        for _ in 1..last {
            let next = f.turn(&mut fill);
            assert!(matches!(next, Next::Again(_)), "{last} {next:?}");
        }
        // Not even root can put a file in the place of a folder.
        fs::create_dir_all(file.join("in the way")).unwrap();
        let next = f.turn(&mut fill);
        assert!(matches!(next, Next::Stuck(_)), "{last} {next:?}");
        assert_eq!(server.count(), last);
        // Everything else was saved.
        assert!(f.saved(&gog("1")).unwrap().copy.is_some());
        assert_eq!(f.saved(&steam(11)).is_some(), last > 1);
    }
}

#[test]
fn a_panel_that_opens_goes_ahead_of_a_rating() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.add_new("b", "gog:2");
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .game("gog:2", "Two", &[12])
        .item(11, "One")
        .item(12, "Two");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.turn(&mut fill);
    f.turn(&mut fill);
    turn_changing(&f, &mut fill, GAP_OVER, &|| f.open(Some("a")));
    f.run(&mut fill);
    assert_eq!(
        all_requests(&server),
        [
            "gog:2",
            "steam:12",
            "gog:1",
            "rating:12",
            "steam:11",
            "rating:11"
        ]
    );
}

impl Fixture {
    /// Gives a game a number, or takes it back.
    fn give(&self, name: &str, number: Option<u32>) {
        let added = library::load(&self.paths).environments[name].added;
        let app_id = number.and_then(|number| library::AppId::parse(&number.to_string()));
        let set = library::set_app_id_for(&self.paths, name, added, app_id);
        assert_eq!(set.unwrap(), library::Guarded::Set(true));
    }

    /// A game added by hand, with no store's id.
    fn add_plain(&self, name: &str) {
        self.add_new(name, "gog:1");
        let file = self.paths.environment_config(name);
        let text = fs::read_to_string(&file).unwrap();
        fs::write(file, text.replace("gog_id = \"1\"\n", "")).unwrap();
    }

    /// The number, tier, and where the number is from, as a front end shows
    /// them.
    fn shown_given(&self, name: &str) -> Option<(u32, Option<Tier>, NumberFrom)> {
        let config = Environment::load(&self.paths, name).unwrap().config;
        let app_id = library::load(&self.paths).environments[name].app_id;
        let game = GameOf::new(&config, app_id);
        let shown = rating::rated_on(Capabilities::LINUX, &self.paths, game, None)?;
        let tier = shown.rating.and_then(|copy| match copy.rating {
            Rating::Rated { tier, .. } => Some(tier),
            _ => None,
        });
        Some((shown.app_id, tier, shown.from))
    }
}

#[test]
fn a_game_added_by_hand_gets_details_and_a_rating_by_its_number() {
    for is_panel in [false, true] {
        let f = Fixture::new();
        f.add_plain("a");
        f.open(is_panel.then_some("a"));
        let world = World::default();
        world.item(8, "Hades").rating(8, "gold");
        let server = world.server();
        let mut fill = f.fill(&server);
        f.run(&mut fill);
        assert_eq!(server.count(), 0, "no number, nothing to ask");
        assert_eq!(fill.progress(), Some(count(0, 0)));
        f.give("a", Some(8));
        if !is_panel {
            fill.look_again();
        }
        f.run(&mut fill);
        assert_eq!(all_requests(&server), ["steam:8", "rating:8"], "{is_panel}");
        assert!(f.saved(&steam(8)).unwrap().copy.is_some());
        let expected = (8, Some(Tier::Gold), NumberFrom::You);
        assert_eq!(f.shown_given("a"), Some(expected));
        fill.look_again();
        f.run(&mut fill);
        assert_eq!(fill.progress(), Some(count(1, 1)));
        assert_eq!(server.count(), 2);
    }
}

#[test]
fn on_a_mac_a_number_brings_details_and_no_rating() {
    let f = Fixture::new();
    f.add_plain("a");
    f.give("a", Some(8));
    let world = World::default();
    world.item(8, "Hades").rating(8, "gold");
    let server = world.server();
    let mut fill = f.fill(&server);
    fill.capabilities = Capabilities::MACOS;
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["steam:8"]);
    assert_eq!(fill.progress(), Some(count(1, 1)));
}

#[test]
fn two_copies_with_different_numbers_each_have_their_own_rating() {
    let f = Fixture::new();
    for name in ["match", "one", "two"] {
        f.add_new(name, "gog:1");
    }
    f.give("one", Some(21));
    // Another game's, which a person may want all the same.
    f.give("two", Some(5));
    f.add_new("other", "steam:5");
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .item(5, "Five")
        .item(11, "One")
        .item(21, "One Remastered")
        .rating(5, "bronze")
        .rating(11, "gold")
        .rating(21, "silver");
    let server = world.server();
    let mut fill = f.fill(&server);
    assert_eq!(f.turn(&mut fill), Next::Again(vec![steam(5), gog("1")]));
    f.run(&mut fill);
    for (name, number, tier, from) in [
        ("match", 11, Tier::Gold, NumberFrom::Match),
        ("one", 21, Tier::Silver, NumberFrom::You),
        ("two", 5, Tier::Bronze, NumberFrom::You),
        ("other", 5, Tier::Bronze, NumberFrom::Steam),
    ] {
        assert_eq!(f.shown_given(name), Some((number, Some(tier), from)));
    }
    let mut asked = all_requests(&server);
    asked.sort();
    assert_eq!(
        asked,
        [
            "gog:1",
            "rating:11",
            "rating:21",
            "rating:5",
            "steam:11",
            // What it's called, which its own details don't say.
            "steam:21",
            "steam:5"
        ]
    );
    assert_eq!(fill.progress(), Some(count(4, 4)));
}

#[test]
fn a_cleared_number_goes_back_to_the_match_and_neither_brings_the_bar_back() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .item(11, "One")
        .item(21, "Two")
        .rating(11, "gold")
        .rating(21, "silver");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    let matched = (11, Some(Tier::Gold), NumberFrom::Match);
    assert_eq!(f.shown_given("a"), Some(matched));
    f.give("a", Some(21));
    assert_eq!(f.shown_given("a"), Some((21, None, NumberFrom::You)));
    fill.look_again();
    fill.refresh();
    assert_eq!(fill.progress(), Some(count(1, 1)));
    while !matches!(f.turn(&mut fill), Next::Wait(_)) {
        assert_eq!(fill.progress(), Some(count(1, 1)));
    }
    let given = (21, Some(Tier::Silver), NumberFrom::You);
    assert_eq!(f.shown_given("a"), Some(given));
    let asked = server.count();
    f.give("a", None);
    assert_eq!(f.shown_given("a"), Some(matched));
    fill.look_again();
    f.run(&mut fill);
    assert_eq!(fill.progress(), Some(count(1, 1)));
    assert_eq!(server.count(), asked, "the match is still there");
}

#[test]
fn a_number_saved_offline_gets_its_title_later_and_only_once() {
    for shows in [true, false] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        f.give("a", Some(21));
        let world = World::default();
        world.game("gog:1", "One", &[11]).rating(21, "gold");
        if shows {
            world.item(21, "Two");
        }
        let server = world.server();
        let mut fill = f.fill(&server);
        f.run(&mut fill);
        // The rating doesn't wait for it, and the match isn't looked for.
        assert_eq!(
            all_requests(&server),
            ["gog:1", "rating:21", "steam:21"],
            "{shows}"
        );
        for front in [None, Some("a")] {
            f.open(front);
            f.run(&mut f.fill(&server));
        }
        let titles = all_requests(&server);
        let titles = titles.iter().filter(|asked| *asked == "steam:21");
        assert_eq!(titles.count(), 1);
        let number = library::AppId::parse("21").unwrap();
        let title = crate::details::steam_title(&f.paths, number, EN);
        assert_eq!(title.as_deref(), shows.then_some("Two"));
    }
}

#[test]
fn a_number_that_changes_while_its_turn_comes_is_not_asked_about() {
    for is_panel in [false, true] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        f.give("a", Some(21));
        let world = World::default();
        world
            .game("gog:1", "One", &[])
            .item(22, "Two")
            .rating(22, "gold");
        let server = world.server();
        let mut fill = f.fill(&server);
        f.turn(&mut fill);
        f.open(is_panel.then_some("a"));
        let change = || f.give("a", Some(22));
        let (_, looks) = turn_changing(&f, &mut fill, GAP_OVER, &change);
        assert!(looks >= GAP_OVER);
        f.run(&mut fill);
        let asked = all_requests(&server);
        assert_eq!(asked, ["gog:1", "rating:22", "steam:22"], "{is_panel}");
    }
}

#[test]
fn a_damaged_number_or_one_on_a_game_that_cannot_have_it_changes_nothing() {
    let f = Fixture::new();
    f.add_new("gog", "gog:1");
    f.add_plain("plain");
    f.add_new("native", "gog:2");
    f.make_native("native");
    f.add_new("steam", "steam:5");
    let text = fs::read_to_string(f.paths.library_file()).unwrap();
    let mut given = String::new();
    for line in text.lines() {
        given += line;
        given += "\n";
        match line {
            "[environments.gog]" | "[environments.plain]" => given += "app_id = \"0021\"\n",
            "[environments.native]" | "[environments.steam]" => given += "app_id = \"21\"\n",
            _ => {}
        }
    }
    fs::write(f.paths.library_file(), given).unwrap();
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .game("gog:2", "Two", &[])
        .item(5, "Five")
        .item(11, "One");
    let server = world.server();
    f.open(Some("plain"));
    f.run(&mut f.fill(&server));
    let mut asked = all_requests(&server);
    asked.sort();
    assert_eq!(
        asked,
        [
            "gog:1",
            "gog:2",
            "rating:11",
            "rating:5",
            "steam:11",
            "steam:5"
        ]
    );
    let from = |name| f.shown_given(name).map(|(number, _, from)| (number, from));
    assert_eq!(from("gog"), Some((11, NumberFrom::Match)));
    assert_eq!(from("steam"), Some((5, NumberFrom::Steam)));
    assert_eq!(from("plain"), None);
}

#[test]
fn a_rating_is_news_for_every_game_given_its_number() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.add_new("b", "epic:Min");
    f.give("a", Some(21));
    f.give("b", Some(21));
    let world = World::default();
    world
        .game("gog:1", "One", &[])
        .game("epic:Min", "Two", &[])
        .item(21, "Three")
        .rating(21, "gold");
    // So that the rating is all that's left for either.
    for id in [gog("1"), StoreId::new(Store::Epic, "Min").unwrap()] {
        f.keep(&id, EN, known(), 1);
    }
    let server = world.server();
    let mut fill = f.fill(&server);
    let Next::Again(mut found) = f.turn(&mut fill) else {
        panic!("nothing was asked");
    };
    assert_eq!(all_requests(&server), ["rating:21"]);
    found.sort_by_key(|id| id.as_str().to_owned());
    let min = StoreId::new(Store::Epic, "Min").unwrap();
    assert_eq!(found, [gog("1"), min]);
    assert_eq!(fill.progress(), Some(count(2, 2)));
}

#[test]
fn a_steam_game_and_one_given_its_number_are_asked_about_once() {
    let f = Fixture::new();
    f.add_new("own", "steam:5");
    f.add_plain("given");
    f.give("given", Some(5));
    let world = World::default();
    world.item(5, "Five").rating(5, "gold");
    let server = world.server();
    let mut fill = f.fill(&server);
    f.run(&mut fill);
    assert_eq!(all_requests(&server), ["steam:5", "rating:5"]);
    assert_eq!(fill.progress(), Some(count(2, 2)));
}

#[test]
fn a_title_does_not_wait_for_a_source_that_is_left_alone() {
    for is_panel in [false, true] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        f.give("a", Some(21));
        f.open(is_panel.then_some("a"));
        let world = World::default();
        world.game("gog:1", "One", &[]).item(21, "Two");
        let server = Server::start(move |target, _| {
            if asked_any(target).starts_with("rating:") {
                return Reply::new(403, &[], b"");
            }
            world.reply(target)
        });
        let mut fill = f.fill(&server);
        f.run(&mut fill);
        assert_eq!(
            all_requests(&server),
            ["gog:1", "rating:21", "steam:21"],
            "{is_panel}"
        );
        assert_eq!(fill.waiting()[0].source, Source::ProtonDb);
        // And it's asked for only once while the rating still waits.
        fill.look_again();
        f.run(&mut fill);
        assert_eq!(server.count(), 3);
    }
}

#[test]
fn a_title_is_news_for_every_game_given_its_number() {
    let min = || StoreId::new(Store::Epic, "Min").unwrap();
    for has_own in [false, true] {
        let f = Fixture::new();
        f.add_new("a", "gog:1");
        f.add_new("b", "epic:Min");
        f.give("a", Some(21));
        f.give("b", Some(21));
        let mut expected = vec![min(), gog("1")];
        if has_own {
            f.add_new("own", "steam:21");
            expected.push(steam(21));
        }
        // So that the title is all that's left for any of them.
        for id in [gog("1"), min()] {
            f.keep(&id, EN, known(), 1);
        }
        rating::keep(&f.paths, 21, Ok(Rating::NoReports), Timestamp::now());
        let world = World::default();
        world.item(21, "Three");
        let server = world.server();
        let mut fill = f.fill(&server);
        let Next::Again(found) = f.turn(&mut fill) else {
            panic!("nothing was asked");
        };
        assert_eq!(all_requests(&server), ["steam:21"]);
        for id in &expected {
            let times = found.iter().filter(|it| *it == id).count();
            assert_eq!(times, 1, "{has_own} {id:?} {found:?}");
        }
    }
}

#[test]
fn a_number_that_changes_while_its_answer_is_on_the_way_gets_its_own() {
    for at in ["rating:21", "steam:21"] {
        for is_panel in [false, true] {
            let f = Fixture::new();
            f.add_new("a", "gog:1");
            f.give("a", Some(21));
            f.open(is_panel.then_some("a"));
            let world = World::default();
            world
                .game("gog:1", "One", &[])
                .item(21, "Old")
                .item(22, "New")
                .rating(21, "bronze")
                .rating(22, "gold");
            let paths = f.paths.clone();
            let added = library::load(&paths).environments["a"].added;
            let server = Server::start(move |target, _| {
                if asked_any(target) == at {
                    let app_id = library::AppId::parse("22");
                    library::set_app_id_for(&paths, "a", added, app_id).unwrap();
                }
                world.reply(target)
            });
            let mut fill = f.fill(&server);
            while all_requests(&server).last().is_none_or(|last| last != at) {
                f.turn(&mut fill);
            }
            // What came was about the old number, and isn't shown for the new.
            let given = |tier| Some((22, tier, NumberFrom::You));
            assert_eq!(f.shown_given("a"), given(None), "{at}");
            let title = |number| {
                let number = library::AppId::parse(number).unwrap();
                crate::details::steam_title(&f.paths, number, EN)
            };
            assert_eq!(title("22"), None);
            // As the app does once the library has changed.
            fill.look_again();
            f.run(&mut fill);
            assert_eq!(f.shown_given("a"), given(Some(Tier::Gold)), "{at}");
            assert_eq!(title("22").as_deref(), Some("New"));
            let asked = all_requests(&server);
            assert_eq!(asked[asked.len() - 2..], ["rating:22", "steam:22"]);
        }
    }
}

#[test]
fn on_a_mac_a_stores_game_with_a_number_gets_only_its_own_details() {
    let f = Fixture::new();
    f.add_new("a", "gog:1");
    f.add_new("b", "epic:Min");
    f.give("a", Some(21));
    f.give("b", Some(21));
    let world = World::default();
    world
        .game("gog:1", "One", &[11])
        .game("epic:Min", "Two", &[12])
        .item(21, "Three")
        .rating(21, "gold");
    let server = world.server();
    for front in [None, Some("a"), Some("b")] {
        f.open(front);
        let mut fill = f.fill(&server);
        fill.capabilities = Capabilities::MACOS;
        f.run(&mut fill);
        assert_eq!(all_requests(&server), ["epic:Min", "gog:1"]);
        assert_eq!(fill.progress(), Some(count(2, 2)));
    }
    rating::keep(&f.paths, 21, Ok(Rating::NoReports), Timestamp::now());
    for name in ["a", "b"] {
        let config = Environment::load(&f.paths, name).unwrap().config;
        let game = GameOf::new(&config, library::AppId::parse("21"));
        let on_linux = rating::rated_on(Capabilities::LINUX, &f.paths, game, None);
        assert_eq!(on_linux.unwrap().from, NumberFrom::You);
        let on_a_mac = rating::rated_on(Capabilities::MACOS, &f.paths, game, None);
        assert_eq!(on_a_mac, None);
    }
}

#[test]
fn the_open_panels_title_goes_first_while_its_rating_waits() {
    let f = Fixture::new();
    let world = World::default();
    for (name, number) in [("a", 21), ("b", 22), ("c", 23)] {
        let id = format!("gog:{number}");
        f.add_new(name, &id);
        f.give(name, Some(number));
        world.item(number, name);
        // So that only the title and the rating are left.
        f.keep(&gog(&number.to_string()), EN, known(), 1);
    }
    f.open(Some("a"));
    let server = Server::start(move |target, _| {
        if asked_any(target).starts_with("rating:") {
            return Reply::new(403, &[], b"");
        }
        world.reply(target)
    });
    f.run(&mut f.fill(&server));
    // Every other turn is the fill's.
    assert_eq!(
        all_requests(&server),
        ["rating:21", "steam:23", "steam:21", "steam:22"]
    );
}
