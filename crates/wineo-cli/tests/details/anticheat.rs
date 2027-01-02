//! The anti-cheat warning in `details` and `status`, and the line before a
//! game starts.

use super::ratings::{GITHUB, answer, asked, windows};
use super::*;

/// Saves a list with these on it: a title, a status, and a Steam number.
fn save_list(f: &Fixture, games: &[(&str, &str, Option<u32>)]) {
    let now = jiff::Timestamp::now();
    let entry = |(name, status, steam): &(&str, &str, Option<u32>)| json!({"name": name, "status": status, "anticheats": ["Guard", "Shield"], "steam": steam});
    let entries: Vec<Value> = games.iter().map(entry).collect();
    let saved = json!({
        "copy": {"fetched": now, "etag": null, "entries": entries},
        "failures": 0, "ask_again": now + jiff::SignedDuration::from_hours(24),
    });
    let file = f.cache_dir().join("details/anticheat.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, saved.to_string()).unwrap();
}

fn library(f: &Fixture) -> String {
    fs::read_to_string(f.config_dir().join("library.toml")).unwrap_or_default()
}

#[test]
fn a_game_on_the_list_by_title_needs_no_store() {
    let f = Fixture::new();
    windows(&f, "val", "title = \"VALORANT\"\n");
    windows(&f, "other", "");
    let server = Server::start(|target, _| answer(target));
    let page = format!(
        "VALORANT

  anti-cheat    Doesn't work on Linux (Vanguard), according to AreWeAntiCheatYet
  PCGamingWiki  {LINK}VALORANT
"
    );
    for _ in 0..2 {
        check(&run(&f, &server, &["details", "val"]), 0, &page, "");
    }
    let found = json!({
        "status": "denied", "names": ["Vanguard"], "url": "https://areweanticheatyet.com/",
    });
    for command in ["details", "status"] {
        let shown = json(&run(&f, &server, &[command, "val", "--json"]));
        assert_eq!(shown["anticheat"], found);
        assert_eq!(shown["details"], Value::Null);
        assert_eq!(shown["protondb"], Value::Null);
    }
    let shown = stdout(&run(&f, &server, &["status", "val"]));
    let row = "  anti-cheat  Doesn't work on Linux (Vanguard), according to AreWeAntiCheatYet\n";
    assert!(shown.ends_with(row), "{shown}");
    check(
        &run(&f, &server, &["details", "other"]),
        1,
        "",
        "error: other has no store id wineo can look up.\n",
    );
    // Once for both.
    assert_eq!(asked(&server), ["list"]);
}

#[test]
fn a_steam_game_is_warned_about_unless_it_runs_natively() {
    let f = Fixture::new();
    steam(&f, "pubg", 578080);
    save_list(&f, &[("Another name", "Broken", Some(578080))]);
    let server = Server::start(|_, _| status(500));
    let found = || json(&run(&f, &server, &["status", "pubg", "--json"]))["anticheat"].clone();
    assert_eq!(found()["status"], "broken");
    assert_eq!(found()["names"], json!(["Guard", "Shield"]));
    let root = f.root.path().join(".local/share/Steam");
    fs::create_dir_all(root.join("steamapps")).unwrap();
    fs::create_dir_all(root.join("appcache")).unwrap();
    fs::write(
        root.join("steamapps/appmanifest_578080.acf"),
        "\"AppState\" { \"appid\" \"578080\" \"name\" \"PUBG\" \"StateFlags\" \"4\" }",
    )
    .unwrap();
    let info = |systems| {
        use wineo_core::steam::appinfo_fixture::{build, game};
        fs::write(
            root.join("appcache/appinfo.vdf"),
            build(&[game(578080, Some(systems))]),
        )
        .unwrap();
    };
    info("windows");
    assert_eq!(found()["status"], "broken");
    info("windows,linux");
    assert_eq!(found(), Value::Null);
}

#[test]
fn a_list_that_failed_is_a_line_and_isnt_asked_for_again_at_once() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    fs::remove_file(f.cache_dir().join("details/anticheat.json")).unwrap();
    let server = Server::start(|target, _| {
        if target.starts_with(GITHUB) {
            status(500)
        } else {
            answer(target)
        }
    });
    check_when(
        &run(&f, &server, &["details", "hades"]),
        0,
        &hades_page(),
        "warning: The list of anti-cheat problems couldn't be downloaded: the server answered 500 Internal Server Error. It can be tried again at WHEN.\n",
    );
    check(
        &run(&f, &server, &["details", "hades"]),
        0,
        &hades_page(),
        "",
    );
    assert_eq!(asked(&server), ["steam", "list"]);
}

#[test]
fn missing_gets_the_list_for_games_without_an_id() {
    let f = Fixture::new();
    native(&f, "plain");
    let server = Server::start(|_, _| status(429));
    let missing = &["details", "--missing"];
    check(&run(&f, &server, missing), 0, "Looked up 0 games.\n", "");
    assert_eq!(server.count(), 0);
    windows(&f, "by-hand", "");
    check_when(
        &run(&f, &server, missing),
        1,
        "Looked up 0 games.\n",
        "error: GitHub asked wineo to slow down. It can be asked again at WHEN.\n",
    );
    assert_eq!(asked(&server), ["list"]);
}

const LINE: &str = "warning: My Game may not work online. Its anti-cheat (Guard, Shield) doesn't work on Linux, according to AreWeAntiCheatYet.\n";

fn playable(f: &Fixture) {
    f.environment("game", "[targets.game]\nexe = \"game.exe\"\n");
    let config = f.config_dir().join("environments/game.toml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(config, format!("title = \"My Game\"\n{text}")).unwrap();
}

#[test]
fn start_says_it_in_one_line_and_starts_the_game() {
    let f = Fixture::new();
    playable(&f);
    save_list(&f, &[("my game", "Denied", None)]);
    // "Start anyway" in the app is about its question.
    let accepted = "schema_version = 1\n[environments.game]\nanticheat_accepted = [\"my game\"]\n";
    for saved in ["", accepted] {
        if !saved.is_empty() {
            fs::write(f.config_dir().join("library.toml"), saved).unwrap();
        }
        let before = library(&f);
        let output = f.run_at_home(&["start", "game"]);
        check(&output, 0, "Started game\n", LINE);
        // Nothing starts, so there's nothing to say.
        let again = stderr(&f.run_at_home(&["start", "game"]));
        assert!(!again.contains("anti-cheat"), "{again}");
        assert_success(&f.run_at_home(&["stop", "game"]));
        assert_eq!(library(&f), before);
    }
}

#[test]
fn run_says_it_before_the_game() {
    let f = Fixture::new();
    playable(&f);
    save_list(&f, &[("my game", "Broken", None)]);
    let child = KillOnDrop::new(
        f.wineo_at_home()
            .args(["run", "game"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until("the game to run", || f.state("game").contains("running"));
    assert_success(&f.run_at_home(&["stop", "game"]));
    let output = finished(child);
    assert!(stderr(&output).starts_with(LINE), "{}", stderr(&output));
    assert_eq!(stderr(&output).matches("anti-cheat").count(), 1);
}

#[test]
fn a_game_that_isnt_on_the_list_starts_without_a_word() {
    let f = Fixture::new();
    playable(&f);
    for list in [None, Some("Running")] {
        if let Some(status) = list {
            save_list(&f, &[("My Game", status, None)]);
        }
        check(&f.run_at_home(&["start", "game"]), 0, "Started game\n", "");
        assert_success(&f.run_at_home(&["stop", "game"]));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_steam_game_on_the_list_is_said_to_be_when_steam_is_asked_to_start_it() {
    let s = common::steam::SteamFixture::new();
    s.config("");
    s.add_game("289070", "Civ\u{202e} VI", 4);
    save_list(&s.f, &[("Other", "Broken", Some(289070))]);
    let started = s.run(&["start", "civ"]);
    assert_success(&started);
    let said = stderr(&started);
    let line = "warning: Civ VI may not work online. Its anti-cheat (Guard, Shield) doesn't work on Linux, according to AreWeAntiCheatYet.\n";
    assert_eq!(said.matches("anti-cheat").count(), 1, "{said}");
    assert!(said.contains(line), "{said}");
    assert!(stdout(&started).contains("Asked Steam to start civ."));
    wait_until("Steam to start it", || s.dispatch_count() == 1);
    assert_success(&s.run(&["stop", "civ"]));
    s.f.wait_for_run_end("civ", "stopped");
}

#[test]
fn restart_says_it_too() {
    let f = Fixture::new();
    playable(&f);
    save_list(&f, &[("my game", "Broken", None)]);
    let output = f.run_at_home(&["restart", "game"]);
    assert_success(&output);
    assert!(stderr(&output).ends_with(LINE), "{}", stderr(&output));
    assert_success(&f.run_at_home(&["stop", "game"]));
}
