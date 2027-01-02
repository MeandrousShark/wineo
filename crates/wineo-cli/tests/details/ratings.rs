//! ProtonDB's rating in `details`, `details --missing`, and `status`.

use super::*;

const LIST: &[u8] = include_bytes!("../../../wineo-core/tests/anticheat-fixtures/games.json");
const PLATINUM: &[u8] = include_bytes!("../../../wineo-core/tests/protondb-fixtures/1145360.json");

pub const GITHUB: &str = "/raw.githubusercontent.com/";
pub const PROTONDB: &str = "/www.protondb.com/";
const STEAM: &str = "/api.steampowered.com/";
const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";

/// What every source says of Hades, which is GOG's 1 too.
pub fn answer(target: &str) -> Reply {
    if target.starts_with(GITHUB) {
        ok(LIST)
    } else if target.starts_with(PROTONDB) {
        ok(PLATINUM)
    } else if target.starts_with(GAMESDB) {
        on_steam("1", &["1145360"])
    } else {
        ok(HADES)
    }
}

/// GamesDB's answer about a game called Hades with these numbers on Steam.
fn on_steam(id: &str, numbers: &[&str]) -> Reply {
    let release = |number| json!({"platform_id": "steam", "external_id": number});
    let releases: Vec<Value> = numbers.iter().map(release).collect();
    ok(json!({
        "external_id": id, "platform_id": "gog", "title": {"*": "Hades"},
        "summary": {"*": "Words."},
        "game": {"developers": [{"name": "Supergiant Games"}], "releases": releases},
    })
    .to_string()
    .as_bytes())
}

/// A game that runs through Wine, with `more` in its config.
pub fn windows(f: &Fixture, name: &str, more: &str) {
    write(f, name, &format!("{WINE}{more}"));
}

/// Where each request went, in order.
pub fn asked(server: &Server) -> Vec<&'static str> {
    let name = |target: &str| {
        let names = [
            (GITHUB, "list"),
            (PROTONDB, "rating"),
            (GAMESDB, "gamesdb"),
            (STEAM, "steam"),
        ];
        let known = names.iter().find(|(host, _)| target.starts_with(host));
        known.unwrap_or_else(|| panic!("{target}")).1
    };
    server
        .seen()
        .iter()
        .map(|seen| name(&seen.target))
        .collect()
}

fn page(rating: &str) -> String {
    format!(
        "game
Words.

  developer     Supergiant Games
  ProtonDB      {rating}
  PCGamingWiki  {LINK}game
"
    )
}

#[test]
fn a_gog_games_rating_is_found_and_saved() {
    let f = Fixture::new();
    windows(&f, "game", "gog_id = \"1\"\n");
    let server = Server::start(|target, _| answer(target));
    for _ in 0..2 {
        // Its own requests leave gaps, which it says nothing of.
        let output = run(&f, &server, &["details", "game"]);
        check(&output, 0, &page("Platinum, 768 reports"), "");
    }
    assert_eq!(asked(&server), ["gamesdb", "list", "steam", "rating"]);
    server.assert_spaced(Duration::from_secs(2));
    let protondb = json!({
        "tier": "platinum", "recent_tier": "platinum", "reports": 768,
        "app_id": "1145360", "app_id_from": "match",
        "url": "https://www.protondb.com/app/1145360",
    });
    let details = json(&run(&f, &server, &["details", "game", "--json"]));
    let status = json(&run(&f, &server, &["status", "game", "--json"]));
    for shown in [&details, &status] {
        assert_eq!(shown["protondb"], protondb);
        assert_eq!(shown.get("anticheat"), Some(&Value::Null));
    }
    let shown = stdout(&run(&f, &server, &["status", "game"]));
    let row = "  ProtonDB    Platinum, 768 reports\n";
    assert!(shown.ends_with(row), "{shown}");
    let listed = &json(&run(&f, &server, &["list", "--json"]))["environments"][0];
    assert_eq!(listed.get("protondb"), None);
    assert_eq!(server.count(), 4);
}

#[test]
fn each_rating_has_its_words_and_its_json() {
    let f = Fixture::new();
    steam(&f, "game", 7);
    let server = Server::start(|_, _| status(500));
    let rated = |tier: &str, recent: Option<&str>, reports: u64| json!({"rated": {"tier": tier, "recent": recent, "reports": reports}});
    let pending = |reports: u64| json!({"pending": {"reports": reports}});
    for (saved, words, tier, recent, reports) in [
        (
            rated("gold", Some("platinum"), 2839),
            "Gold, lately Platinum, 2,839 reports",
            "gold",
            json!("platinum"),
            2839,
        ),
        (
            rated("silver", None, 1),
            "Silver, 1 report",
            "silver",
            Value::Null,
            1,
        ),
        (
            rated("bronze", Some("borked"), 1),
            "Bronze, lately Borked, 1 report",
            "bronze",
            json!("borked"),
            1,
        ),
        (
            pending(3),
            "Not enough reports yet",
            "pending",
            Value::Null,
            3,
        ),
        (json!("no-reports"), "No reports", "pending", Value::Null, 0),
    ] {
        rate(&f, 7, saved);
        let shown = stdout(&run(&f, &server, &["status", "game"]));
        assert!(
            shown.ends_with(&format!("  ProtonDB    {words}\n")),
            "{shown}"
        );
        let shown = json(&run(&f, &server, &["status", "game", "--json"]));
        assert_eq!(
            shown["protondb"],
            json!({
                "tier": tier, "recent_tier": recent, "reports": reports, "app_id": "7",
                "app_id_from": "steam", "url": "https://www.protondb.com/app/7",
            })
        );
    }
    rate(&f, 7, json!("other-tier"));
    assert!(!stdout(&run(&f, &server, &["status", "game"])).contains("ProtonDB"));
    let shown = json(&run(&f, &server, &["status", "game", "--json"]));
    assert_eq!(shown.get("protondb"), Some(&Value::Null));
    assert_eq!(server.count(), 0);
}

/// Dead Island has left the store, and people still rate it.
#[test]
fn a_rating_alone_is_something_to_show() {
    let f = Fixture::new();
    steam(&f, "game", 91310);
    rate(&f, 91310, json!("no-reports"));
    let server = Server::start(|_, _| items(&[json!({"id": 91310, "success": 15})]));
    let page = format!(
        "game title

  ProtonDB      No reports
  store page    https://store.steampowered.com/app/91310
  PCGamingWiki  {LINK}game+title
"
    );
    check(&run(&f, &server, &["details", "game"]), 0, &page, "");
    let shown = json(&run(&f, &server, &["details", "game", "--json"]));
    assert_eq!(shown["details"], Value::Null);
    assert_eq!(shown["protondb"]["tier"], "pending");
}

#[test]
fn a_rating_that_failed_is_a_line_of_its_own() {
    let f = Fixture::new();
    steam_config(&f, "hades", 1145360);
    keep_fresh_anticheat_list(&f.paths());
    let server = Server::start(|target, before| {
        if target.starts_with(PROTONDB) && before < 2 {
            status(500)
        } else {
            answer(target)
        }
    });
    let failed = "The rating of hades couldn't be looked up";
    check_when(
        &run(&f, &server, &["details", "hades"]),
        0,
        &hades_page(),
        &format!(
            "warning: {failed}: the server answered 500 Internal Server Error. It can be tried again at WHEN.\n"
        ),
    );
    check_when(
        &run(&f, &server, &["details", "hades"]),
        0,
        &hades_page(),
        &format!(
            "warning: {failed} last time. It can be tried again at WHEN, or now with --refresh.\n"
        ),
    );
    assert_eq!(asked(&server), ["steam", "rating"]);
    let output = run(&f, &server, &["details", "hades", "--refresh"]);
    assert!(stdout(&output).contains("  ProtonDB      Platinum, 768 reports\n"));
    assert_eq!(asked(&server)[2..], ["steam", "rating"]);
}

#[test]
fn with_nothing_to_show_a_rating_that_failed_is_the_error() {
    let f = Fixture::new();
    steam_config(&f, "game", 7);
    keep_fresh_anticheat_list(&f.paths());
    let server = Server::start(|target, _| {
        if target.starts_with(PROTONDB) {
            status(429)
        } else {
            items(&[json!({"id": 7, "success": 15})])
        }
    });
    check_when(
        &run(&f, &server, &["details", "game"]),
        1,
        "",
        "error: ProtonDB asked wineo to slow down. It can be asked again at WHEN.\n",
    );
}

#[test]
fn a_refresh_that_fails_keeps_the_rating() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    rate(&f, 1145360, json!({"pending": {"reports": 3}}));
    let server = Server::start(|target, _| {
        if target.starts_with(PROTONDB) {
            status(500)
        } else {
            answer(target)
        }
    });
    let output = run(&f, &server, &["details", "hades", "--refresh"]);
    assert!(stdout(&output).contains("Not enough reports yet"));
    assert!(stderr(&output).contains("The rating of hades couldn't be looked up: "));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn ctrl_c_during_the_rating_keeps_the_details() {
    let f = Fixture::new();
    steam_config(&f, "hades", 1145360);
    keep_fresh_anticheat_list(&f.paths());
    let server = Server::start(|target, _| {
        let wait = if target.starts_with(PROTONDB) { 30 } else { 0 };
        answer(target).after(Duration::from_secs(wait))
    });
    let child = spawn(&f, &server, &["details", "hades"]);
    server.wait_for(2);
    interrupt(&child);
    check(&child.wait_with_output().unwrap(), 130, "", "");
    let shown = json(&run(&f, &server, &["status", "hades", "--json"]));
    assert_eq!(shown["details"]["source"], "steam");
    assert_eq!(shown["protondb"], Value::Null);
}

#[test]
fn missing_gets_the_list_and_each_rating_once() {
    let f = Fixture::new();
    windows(&f, "a-match", "gog_id = \"1\"\n");
    windows(&f, "b-none", "gog_id = \"2\"\n");
    windows(&f, "c-by-hand", "");
    steam_config(&f, "d-steam", 1145360);
    steam_config(&f, "e-unrated", 7);
    let server = Server::start(|target, _| {
        if target.starts_with(GAMESDB) && target.ends_with("/2") {
            on_steam("2", &[])
        } else if target.ends_with("/7.json") {
            status(404)
        } else if target.starts_with(STEAM) && target.contains("%3A7%7D") {
            let mut both: Value = serde_json::from_slice(HADES).unwrap();
            let games = both["response"]["store_items"].as_array_mut().unwrap();
            games.push(tagged(7, &[19]));
            ok(both.to_string().as_bytes())
        } else {
            answer(target)
        }
    });
    let missing = &["details", "--missing"];
    check(&run(&f, &server, missing), 0, "Looked up 4 games.\n", "");
    // The number a-match may have is d-steam's too, so Steam has said what
    // it is, and its rating is asked for once.
    assert_eq!(
        asked(&server),
        ["list", "steam", "gamesdb", "rating", "gamesdb", "rating"]
    );
    let tier = |name| {
        let shown = json(&run(&f, &server, &["status", name, "--json"]));
        shown["protondb"]["tier"].clone()
    };
    assert_eq!(tier("a-match"), "platinum");
    assert_eq!(tier("b-none"), Value::Null);
    assert_eq!(tier("d-steam"), "platinum");
    assert_eq!(tier("e-unrated"), "pending");
    check(&run(&f, &server, missing), 0, "Looked up 0 games.\n", "");
    assert_eq!(server.count(), 6);
}

#[test]
fn missing_gets_ratings_for_games_with_details() {
    let f = Fixture::new();
    steam(&f, "a", 1145360);
    steam(&f, "b", 1145360);
    let server = Server::start(|target, _| answer(target));
    assert_success(&run(&f, &server, &["details", "a"]));
    fs::remove_file(f.cache_dir().join("details/protondb-1145360.json")).unwrap();
    let output = run(&f, &server, &["details", "--missing"]);
    assert_eq!(stdout(&output), "Looked up 2 games.\n");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(asked(&server), ["steam", "rating"]);
}

#[test]
fn missing_goes_on_without_protondb_and_says_which_ratings_failed() {
    let f = Fixture::new();
    for (name, id) in [("a", 1), ("b", 2), ("c", 3)] {
        steam_config(&f, name, id);
    }
    windows(&f, "d", "gog_id = \"5\"\n");
    keep_fresh_anticheat_list(&f.paths());
    let server = Server::start(|target, _| {
        if target.ends_with("/1.json") {
            status(500)
        } else if target.ends_with("/2.json") {
            status(429)
        } else if target.starts_with(GAMESDB) {
            on_steam("5", &[])
        } else {
            items(&[tagged(1, &[19]), tagged(2, &[19]), tagged(3, &[19])])
        }
    });
    let missing = &["details", "--missing"];
    check_when(
        &run(&f, &server, missing),
        1,
        "Looked up 1 game.\n",
        "error: The rating of a couldn't be looked up: the server answered 500 Internal Server Error. It can be tried again at WHEN.
error: ProtonDB asked wineo to slow down. It can be asked again at WHEN.
error: 2 games weren't looked up.
",
    );
    assert_eq!(asked(&server), ["steam", "rating", "rating", "gamesdb"]);
    check_when(
        &run(&f, &server, missing),
        1,
        "Looked up 0 games.\n",
        "error: wineo isn't asking ProtonDB anything for now. It can be asked again at WHEN.
error: 1 game failed before, and it's too soon to try it again.
error: 2 games weren't looked up.
",
    );
    assert_eq!(server.count(), 4);
}

#[test]
fn missing_stops_at_a_rating_it_cant_save() {
    let f = Fixture::new();
    steam_config(&f, "a", 1);
    steam_config(&f, "b", 2);
    keep_fresh_anticheat_list(&f.paths());
    fs::create_dir_all(f.cache_dir().join("details/protondb-1.json")).unwrap();
    let server = Server::start(|target, _| {
        if target.starts_with(PROTONDB) {
            ok(PLATINUM)
        } else {
            items(&[tagged(1, &[19]), tagged(2, &[19])])
        }
    });
    let output = run(&f, &server, &["details", "--missing"]);
    let said = stderr(&output);
    let lines: Vec<&str> = said.lines().collect();
    let first = "error: the rating of a couldn't be saved: ";
    assert!(lines[0].starts_with(first), "{said}");
    assert_eq!(lines[1..], ["error: 1 game wasn't looked up."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(asked(&server), ["steam", "rating"]);
}
