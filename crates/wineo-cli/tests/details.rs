//! `wineo details`, and what `status` and `list` show of what it saved,
//! against a server standing in for every source.

use crate::common;

use std::fs;
use std::io::{Read, Write};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use rustix::fs::{FlockOperation, OFlags, fcntl_getfl, fcntl_setfl, flock};
use rustix::process::{Pid, Signal, kill_process};
use serde_json::{Value, json};
use wineo_core::details::{TEST_ADDRESS, is_test_address, keep_fresh_anticheat_list};

use common::details_server::{Reply, Server};
use common::pty::Pty;
use common::{Fixture, KillOnDrop, assert_success, stderr, stdout};

mod anticheat;
mod app_id;
mod ratings;

const HADES: &[u8] = include_bytes!("../../wineo-core/tests/steam-fixtures/english.json");
const GOG: &[u8] = include_bytes!("../../wineo-gog/tests/gamesdb-fixtures/gog-1441704920.json");
const EPIC: &[u8] = include_bytes!("../../wineo-gog/tests/gamesdb-fixtures/epic-Min.json");

const GAMESDB: &str = "/gamesdb.gog.com/";
const LINK: &str = "https://www.pcgamingwiki.com/w/index.php?search=";

fn write(f: &Fixture, name: &str, text: &str) {
    let path = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Saves ProtonDB's answer about a number as if it had just come.
fn rate(f: &Fixture, id: u32, rating: Value) {
    let now = jiff::Timestamp::now();
    let day = jiff::SignedDuration::from_hours(24);
    let saved = json!({
        "app_id": id, "copy": {"fetched": now, "rating": rating},
        "failures": 0, "ask_again": now + day,
    });
    let file = f.cache_dir().join(format!("details/protondb-{id}.json"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, saved.to_string()).unwrap();
}

/// Leaves only a game's details to ask for. A tier wineo doesn't know is an
/// answer that shows nothing.
fn settle_the_rest(f: &Fixture, id: u32) {
    keep_fresh_anticheat_list(&f.paths());
    rate(f, id, json!("other-tier"));
}

fn steam(f: &Fixture, name: &str, id: u32) {
    settle_the_rest(f, id);
    steam_config(f, name, id);
}

fn steam_config(f: &Fixture, name: &str, id: u32) {
    write(
        f,
        name,
        &format!(
            "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"{id}\"\ntitle = \"{name} title\"\n"
        ),
    );
}

fn gog(f: &Fixture, name: &str, id: &str) {
    write(f, name, &format!("kind = \"native\"\ngog_id = \"{id}\"\n"));
}

fn native(f: &Fixture, name: &str) {
    write(f, name, "kind = \"native\"\n");
}

fn command(f: &Fixture, base: &str, args: &[&str]) -> Command {
    // The binary's core is built the way this test's is, and one without debug
    // assertions would ask the real stores.
    assert!(
        is_test_address(Some(base)),
        "wineo would ask the real stores"
    );
    let mut command = f.wineo_at_home();
    command.env(TEST_ADDRESS, base).args(args);
    command
}

fn run(f: &Fixture, server: &Server, args: &[&str]) -> Output {
    command(f, &server.base, args).output().unwrap()
}

#[track_caller]
fn check(output: &Output, code: i32, out: &str, err: &str) {
    assert_eq!(stderr(output), err, "stderr");
    assert_eq!(stdout(output), out, "stdout");
    assert_eq!(output.status.code(), Some(code));
}

/// `text` with each time of day or date and time as `WHEN`.
fn timeless(text: &str) -> String {
    let mut rest = text;
    let mut said = String::new();
    while let Some(at) = rest.find(" again at ") {
        let at = at + " again at ".len();
        said.push_str(&rest[..at]);
        said.push_str("WHEN");
        let after =
            rest[at..].trim_start_matches(|c: char| c.is_ascii_digit() || " -:".contains(c));
        let when = &rest[at..rest.len() - after.len()];
        assert!(when.contains(':'), "no time in {text}");
        rest = after;
    }
    said + rest
}

/// Like `check`, for messages that say when to try again.
#[track_caller]
fn check_when(output: &Output, code: i32, out: &str, err: &str) {
    assert_eq!(timeless(&stderr(output)), err, "stderr");
    assert_eq!(stdout(output), out, "stdout");
    assert_eq!(output.status.code(), Some(code));
}

fn ok(body: &[u8]) -> Reply {
    Reply::new(200, &[], body)
}

fn status(code: u16) -> Reply {
    Reply::new(code, &[], b"no")
}

fn items(items: &[Value]) -> Reply {
    ok(json!({"response": {"store_items": items}})
        .to_string()
        .as_bytes())
}

/// A game on Steam with the tags of its genres.
fn tagged(id: u32, tags: &[u32]) -> Value {
    json!({"id": id, "success": 1, "tagids": tags})
}

fn release(id: &str, summary: &str) -> Reply {
    let mut answer: Value = serde_json::from_slice(GOG).unwrap();
    answer["external_id"] = json!(id);
    let text = &mut answer["summary"];
    if text.is_object() {
        *text = json!({"*": summary});
    } else {
        answer["game"]["summary"] = json!({"*": summary});
    }
    ok(answer.to_string().as_bytes())
}

fn json(output: &Output) -> Value {
    assert_success(output);
    serde_json::from_slice(&output.stdout).unwrap()
}

fn hades_page() -> String {
    format!(
        "hades title
Defy the god of the dead as you hack and slash out of the Underworld in this rogue-like dungeon crawler from the creators of Bastion, Transistor, and Pyre.

  developer     Supergiant Games
  publisher     Supergiant Games
  genres        Action, Role-playing, Indie, Hack and slash
  on Steam      since 2019-12-10
  store page    https://store.steampowered.com/app/1145360
  PCGamingWiki  {LINK}hades+title
"
    )
}

#[test]
fn a_game_is_looked_up_once_and_then_shown_from_whats_saved() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    let server = Server::start(|_, _| ok(HADES));
    for _ in 0..2 {
        check(
            &run(&f, &server, &["details", "hades"]),
            0,
            &hades_page(),
            "",
        );
    }
    assert_eq!(server.count(), 1);
    assert!(
        server.seen()[0]
            .target
            .starts_with("/api.steampowered.com/")
    );
    let details = json!({
        "summary": "Defy the god of the dead as you hack and slash out of the Underworld in this rogue-like dungeon crawler from the creators of Bastion, Transistor, and Pyre.",
        "genres": ["action", "rpg", "indie", "hack-and-slash"],
        "other_genres": [],
        "developers": ["Supergiant Games"],
        "publishers": ["Supergiant Games"],
        "released": null,
        "on_steam_since": "2019-12-10",
        "store_url": "https://store.steampowered.com/app/1145360",
        "source": "steam",
        "language": "en",
    });
    assert_eq!(
        json(&run(&f, &server, &["details", "hades", "--json"])),
        json!({"name": "hades", "details": details, "protondb": null, "anticheat": null})
    );
    let status = json(&run(&f, &server, &["status", "hades", "--json"]));
    assert_eq!(status["details"], details);
    // A list has the genres and nothing else, and one status the other way
    // around.
    assert_eq!(status.get("genres"), None);
    let listed = &json(&run(&f, &server, &["list", "--json"]))["environments"][0];
    assert_eq!(listed["genres"], details["genres"]);
    assert_eq!(listed.get("details"), None);
    let shown = stdout(&run(&f, &server, &["status", "hades"]));
    let saved = "
  about       Defy the god of the dead as you hack and slash out of the Un...
  developer   Supergiant Games
  publisher   Supergiant Games
  genres      Action, Role-playing, Indie, Hack and slash
  on Steam    since 2019-12-10
";
    assert!(shown.ends_with(saved), "{shown}");
    assert_eq!(server.count(), 1);
}

#[test]
fn gog_and_epic_games_are_looked_up_on_gamesdb() {
    let f = Fixture::new();
    gog(&f, "one", "1441704920");
    write(
        &f,
        "two",
        "prefix = \"/p\"\nrunner = \"wine\"\narch = \"win64\"\nepic_id = \"Min\"\n",
    );
    let server = Server::start(|target, _| ok(if target.contains("/epic/") { EPIC } else { GOG }));
    for (name, target) in [
        ("one", "gog/external_releases/1441704920"),
        ("two", "epic/external_releases/Min"),
    ] {
        let details = &json(&run(&f, &server, &["details", name, "--json"]))["details"];
        assert_eq!(details["source"], "gamesdb");
        assert_eq!(details["on_steam_since"], Value::Null);
        assert_eq!(details["store_url"], Value::Null);
        assert!(details["summary"].is_string(), "{details}");
        // The Epic one has a rating to look for too.
        let mut seen = server.seen();
        seen.retain(|seen| seen.target.starts_with(GAMESDB));
        let asked = &seen.last().unwrap().target;
        assert_eq!(*asked, format!("{GAMESDB}platforms/{target}"));
    }
    server.assert_spaced(Duration::from_secs(2));
}

#[test]
fn a_game_with_little_known_has_nulls_and_no_empty_rows() {
    let f = Fixture::new();
    steam(&f, "old", 70);
    // Before Steam opened, so it's when the game came out.
    let server = Server::start(|_, _| {
        items(&[json!({
            "id": 70, "success": 1, "release": {"steam_release_date": 911520000},
        })])
    });
    assert_eq!(
        json(&run(&f, &server, &["details", "old", "--json"]))["details"],
        json!({
            "summary": null, "genres": [], "other_genres": [], "developers": [],
            "publishers": [], "released": "1998-11-20", "on_steam_since": null,
            "store_url": "https://store.steampowered.com/app/70",
            "source": "steam", "language": "en",
        })
    );
    let page = format!(
        "old title

  released      1998-11-20
  store page    https://store.steampowered.com/app/70
  PCGamingWiki  {LINK}old+title
"
    );
    check(&run(&f, &server, &["details", "old"]), 0, &page, "");
}

#[test]
fn a_game_without_an_id_isnt_looked_up() {
    let f = Fixture::new();
    native(&f, "plain");
    let server = Server::start(|_, _| ok(HADES));
    for args in [&["details", "plain"][..], &["details", "plain", "--json"]] {
        check(
            &run(&f, &server, args),
            1,
            "",
            "error: plain has no store id wineo can look up.\n",
        );
    }
    let status = json(&run(&f, &server, &["status", "plain", "--json"]));
    assert_eq!(status.get("details"), Some(&Value::Null));
    assert_eq!(server.count(), 0);
}

#[test]
fn a_game_the_source_doesnt_know_isnt_asked_about_again_by_itself() {
    let f = Fixture::new();
    gog(&f, "gone", "1");
    let server = Server::start(|_, _| status(404));
    for args in [
        &["details", "gone"][..],
        &["details", "gone", "--json"],
        &["details", "gone", "--refresh"],
    ] {
        check(
            &run(&f, &server, args),
            1,
            "",
            &format!(
                "{}error: No details found for gone.\n",
                // Right after the first request, so it waits for the gap.
                if server.count() == 2 {
                    "Waiting for a turn to go online...\n"
                } else {
                    ""
                }
            ),
        );
    }
    assert_eq!(server.count(), 2);
}

#[test]
fn an_answer_with_nothing_to_show_is_none() {
    let f = Fixture::new();
    steam(&f, "odd", 7);
    // A tag that's no genre is kept, but there's nothing in it to show.
    let server = Server::start(|_, _| items(&[tagged(7, &[1])]));
    check(
        &run(&f, &server, &["details", "odd"]),
        1,
        "",
        "error: No details found for odd.\n",
    );
    let status = json(&run(&f, &server, &["status", "odd", "--json"]));
    assert_eq!(status["details"], Value::Null);
}

#[test]
fn what_cant_be_saved_is_shown_all_the_same() {
    let f = Fixture::new();
    steam_config(&f, "hades", 1145360);
    fs::create_dir_all(f.cache_dir()).unwrap();
    fs::write(f.cache_dir().join("details"), "not a folder").unwrap();
    let server = Server::start(|target, _| ratings::answer(target));
    let output = run(&f, &server, &["details", "hades"]);
    let row = "  ProtonDB      Platinum, 768 reports\n  store page";
    assert_eq!(stdout(&output), hades_page().replace("  store page", row));
    let said = stderr(&output);
    let parts = [
        "the details of hades",
        "the rating of hades",
        "The list of anti-cheat problems",
    ];
    assert_eq!(said.lines().count(), parts.len(), "{said}");
    for (line, part) in said.lines().zip(parts) {
        let start = format!("warning: {part} couldn't be saved: ");
        assert!(line.starts_with(&start), "{said}");
    }
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_refresh_shows_the_new_answer_or_the_saved_copy() {
    let f = Fixture::new();
    gog(&f, "game", "1");
    let server = Server::start(|_, before| match before {
        0 => release("1", "First words."),
        1 => release("1", "Second words."),
        2 => status(500),
        _ => status(429),
    });
    let summary = |args: &[&str]| {
        let output = run(&f, &server, args);
        assert_success(&output);
        let words = stdout(&output).lines().nth(1).unwrap().to_owned();
        let said = timeless(&stderr(&output));
        (
            words,
            said.replace("Waiting for a turn to go online...\n", ""),
        )
    };
    let plain = &["details", "game"];
    let refresh = &["details", "game", "--refresh"];
    let clean = |words: &str| (words.to_owned(), String::new());
    assert_eq!(summary(plain), clean("First words."));
    assert_eq!(summary(refresh), clean("Second words."));
    let kept = |why: &str| {
        (
            "Second words.".to_owned(),
            format!("warning: this is the saved copy, which couldn't be refreshed: {why}\n"),
        )
    };
    assert_eq!(
        summary(refresh),
        kept(
            "game couldn't be looked up: the server answered 500 Internal Server Error. It can be tried again at WHEN."
        )
    );
    // The failure isn't the saved copy's.
    assert_eq!(summary(plain), clean("Second words."));
    assert_eq!(
        summary(refresh),
        kept("GOG asked wineo to slow down. It can be asked again at WHEN.")
    );
    assert_eq!(server.count(), 4);
    // A refresh doesn't get past a pause.
    assert_eq!(
        summary(refresh),
        kept("wineo isn't asking GOG anything for now. It can be asked again at WHEN.")
    );
    assert_eq!(server.count(), 4);
}

#[test]
fn a_failure_with_nothing_saved_says_when_to_try_again() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    let server = Server::start(|target, before| {
        if target.starts_with(ratings::PROTONDB) {
            ok(br#"{"tier": "new", "total": 1}"#)
        } else {
            status(if before == 0 { 500 } else { 429 })
        }
    });
    let failed = "error: hades couldn't be looked up: the server answered 500 Internal Server Error. It can be tried again at WHEN.\n";
    check_when(&run(&f, &server, &["details", "hades"]), 1, "", failed);
    check_when(
        &run(&f, &server, &["details", "hades", "--json"]),
        1,
        "",
        "error: hades couldn't be looked up last time. It can be tried again at WHEN, or now with --refresh.\n",
    );
    assert_eq!(server.count(), 1);
    std::thread::sleep(Duration::from_secs(2));
    check_when(
        &run(&f, &server, &["details", "hades", "--refresh"]),
        1,
        "",
        "error: Steam asked wineo to slow down. It can be asked again at WHEN.\n",
    );
    check_when(
        &run(&f, &server, &["details", "hades", "--refresh"]),
        1,
        "",
        "error: wineo isn't asking Steam anything for now. It can be asked again at WHEN.\n",
    );
    // A refresh asks for the rating too, each time.
    assert_eq!(
        ratings::asked(&server),
        ["steam", "steam", "rating", "rating"]
    );
}

#[test]
fn a_source_that_cant_be_reached_is_an_error() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    let refused = wineo_gog::fake::refused();
    check_when(
        &command(&f, &refused, &["details", "hades"])
            .output()
            .unwrap(),
        1,
        "",
        "error: Steam can't be reached. It can be asked again at WHEN.\n",
    );
}

#[test]
fn a_portable_folder_goes_online_too_and_saves_on_the_host() {
    let f = Fixture::new();
    let root = f.root.path().join("stick");
    let environments = root.join("config/environments");
    fs::create_dir_all(&environments).unwrap();
    fs::write(
        environments.join("game.toml"),
        "kind = \"native\"\ngog_id = \"1\"\n",
    )
    .unwrap();
    let server = Server::start(|_, _| release("1", "Words."));
    let portable = root.to_str().unwrap();
    assert_success(&run(
        &f,
        &server,
        &["--portable", portable, "details", "game"],
    ));
    assert_eq!(
        fs::read_dir(f.cache_dir().join("details")).unwrap().count(),
        1
    );
    assert_eq!(server.count(), 1);
}

#[test]
fn missing_refuses_a_name_json_and_refresh() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    let server = Server::start(|_, _| ok(HADES));
    for args in [
        &["details", "--missing", "hades"][..],
        &["details", "--missing", "--json"],
        &["details", "--missing", "--refresh"],
        &["details"],
        &["details", "--refresh"],
    ] {
        let output = run(&f, &server, args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert_eq!(stdout(&output), "", "{args:?}");
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn missing_looks_up_what_isnt_saved_with_steam_first() {
    let f = Fixture::new();
    gog(&f, "a-gog", "1");
    gog(&f, "b-same", "1");
    gog(&f, "c-gone", "2");
    steam(&f, "d-steam", 10);
    steam(&f, "e-steam", 20);
    native(&f, "f-plain");
    let server = Server::start(|target, _| {
        if !target.starts_with(GAMESDB) {
            items(&[tagged(10, &[19]), tagged(20, &[122])])
        } else if target.ends_with("/2") {
            status(404)
        } else {
            release("1", "Words.")
        }
    });
    check(
        &run(&f, &server, &["details", "--missing"]),
        0,
        "Looked up 5 games.\nNo details were found for 1 of them.\n",
        "",
    );
    let steam: Vec<bool> = server
        .seen()
        .iter()
        .map(|seen| !seen.target.starts_with(GAMESDB))
        .collect();
    assert_eq!(steam, [true, false, false]);
    server.assert_spaced(Duration::from_secs(2));
    check(
        &run(&f, &server, &["details", "--missing"]),
        0,
        "Looked up 0 games.\n",
        "",
    );
    assert_eq!(server.count(), 3);
}

#[test]
fn missing_shows_a_count_on_a_terminal() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    gog(&f, "b", "2");
    let server = Server::start(|target, _| release(target.rsplit('/').next().unwrap(), "Words."));
    assert_success(&run(&f, &server, &["details", "a"]));
    gog(&f, "c", "3");
    let mut pty = Pty::spawn(command(&f, &server.base, &["details", "--missing"]));
    // What's saved already counts, as it does in the app.
    pty.expect("1 of 3 games");
    pty.expect("2 of 3 games");
    pty.expect("3 of 3 games");
    pty.expect("Looked up 2 games.\n");
    assert!(pty.finish().0.success());
}

#[test]
fn missing_goes_on_with_another_source_and_says_what_failed() {
    let f = Fixture::new();
    steam(&f, "s-one", 10);
    steam(&f, "s-two", 20);
    gog(&f, "bad", "1");
    gog(&f, "good", "2");
    write(&f, "broken", "nope = [\n");
    let server = Server::start(|target, _| {
        if !target.starts_with(GAMESDB) {
            status(429)
        } else if target.ends_with("/1") {
            status(500)
        } else {
            release("2", "Words.")
        }
    });
    let output = run(&f, &server, &["details", "--missing"]);
    let said = timeless(&stderr(&output));
    let (config, said) = said.split_once("\n\n").unwrap();
    assert!(config.starts_with("error: invalid config "), "{config}");
    assert_eq!(
        said,
        "error: Steam asked wineo to slow down. It can be asked again at WHEN.
error: bad couldn't be looked up: the server answered 500 Internal Server Error. It can be tried again at WHEN.
error: 2 games weren't looked up.
"
    );
    assert_eq!(stdout(&output), "Looked up 1 game.\n");
    assert_eq!(output.status.code(), Some(1));
    fs::remove_file(f.config_dir().join("environments/broken.toml")).unwrap();
    // The failed game waits its hour, and Steam its own.
    check_when(
        &run(&f, &server, &["details", "--missing"]),
        1,
        "Looked up 0 games.\n",
        "error: wineo isn't asking Steam anything for now. It can be asked again at WHEN.
error: 1 game failed before, and it's too soon to try it again.
error: 2 games weren't looked up.
",
    );
    assert_eq!(server.count(), 3);
}

#[test]
fn missing_stops_when_nothing_can_be_saved() {
    let f = Fixture::new();
    for (name, id) in [("a", "1"), ("b", "2"), ("c", "3")] {
        gog(&f, name, id);
    }
    fs::create_dir_all(f.cache_dir()).unwrap();
    fs::write(f.cache_dir().join("details"), "not a folder").unwrap();
    let server = Server::start(|_, _| release("1", "Words."));
    let output = run(&f, &server, &["details", "--missing"]);
    let said = stderr(&output);
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with("error: the details of a couldn't be saved: "),
        "{said}"
    );
    assert_eq!(lines[1..], ["error: 2 games weren't looked up."]);
    assert_eq!(stdout(&output), "Looked up 0 games.\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(server.count(), 1);
}

fn interrupt(child: &KillOnDrop) {
    kill_process(Pid::from_raw(child.id() as i32).unwrap(), Signal::INT).unwrap();
}

fn spawn(f: &Fixture, server: &Server, args: &[&str]) -> KillOnDrop {
    KillOnDrop::new(
        command(f, &server.base, args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}

/// Leaves no room in a pipe, so the next write to it waits.
fn fill(mut write: &std::io::PipeWriter) {
    let flags = fcntl_getfl(write).unwrap();
    fcntl_setfl(write, flags | OFlags::NONBLOCK).unwrap();
    while write.write(&[b'x'; 4096]).is_ok() {}
    while write.write(b"x").is_ok() {}
    fcntl_setfl(write, flags).unwrap();
}

/// What a lookup holds while its request is out.
fn hold_lookups(f: &Fixture) -> fs::File {
    let locks = f.state_dir().join(".locks");
    fs::create_dir_all(&locks).unwrap();
    let lock = fs::File::create(locks.join("details.lock")).unwrap();
    flock(&lock, FlockOperation::LockExclusive).unwrap();
    lock
}

#[track_caller]
fn wait_until(what: &str, mut is_so: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is_so() {
        assert!(Instant::now() < end, "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The output of a child that has to end by itself soon.
#[track_caller]
fn finished(mut child: KillOnDrop) -> Output {
    wait_until("wineo to end", || child.try_wait().unwrap().is_some());
    child.wait_with_output().unwrap()
}

/// The names `list` finds.
#[track_caller]
fn listed(f: &Fixture, server: &Server, args: &[&str]) -> Vec<String> {
    let mut all = vec!["list", "--json"];
    all.extend(args);
    let listed = json(&run(f, server, &all));
    let found = listed["environments"].as_array().unwrap();
    let name = |game: &Value| game["name"].as_str().unwrap().to_owned();
    found.iter().map(name).collect()
}

#[test]
fn ctrl_c_during_missing_keeps_what_was_done() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    gog(&f, "b", "2");
    // Its own answer, which would be saved if it were still waited for.
    let server = Server::start(|target, before| {
        let wait = if before == 0 { 0 } else { 5 };
        release(target.rsplit('/').next().unwrap(), "Words.").after(Duration::from_secs(wait))
    });
    let child = spawn(&f, &server, &["details", "--missing"]);
    server.wait_for(2);
    interrupt(&child);
    check(&child.wait_with_output().unwrap(), 130, "", "");
    let about = |name| {
        let status = json(&run(&f, &server, &["status", name, "--json"]));
        status["details"]["summary"].clone()
    };
    assert_eq!(about("a"), "Words.");
    assert_eq!(about("b"), Value::Null);
}

#[test]
fn ctrl_c_during_one_lookup_exits_130() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    let server = Server::start(|_, _| release("1", "Words.").after(Duration::from_secs(30)));
    let child = spawn(&f, &server, &["details", "a"]);
    server.wait_for(1);
    interrupt(&child);
    check(&child.wait_with_output().unwrap(), 130, "", "");
}

#[test]
fn a_lookup_says_when_it_waits_for_another_and_asks_nothing_twice() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    let server = Server::start(|_, _| release("1", "Words.").after(Duration::from_millis(1500)));
    let first = spawn(&f, &server, &["details", "a"]);
    server.wait_for(1);
    let second = run(&f, &server, &["details", "a"]);
    assert_eq!(stderr(&second), "Waiting for a turn to go online...\n");
    assert!(stdout(&second).contains("Words."));
    assert_success(&second);
    assert_success(&first.wait_with_output().unwrap());
    assert_eq!(server.count(), 1);
}

#[test]
fn two_at_once_share_what_is_missing() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    gog(&f, "b", "2");
    let server = Server::start(|target, _| {
        release(target.rsplit('/').next().unwrap(), "Words.").after(Duration::from_millis(500))
    });
    let first = spawn(&f, &server, &["details", "--missing"]);
    let second = spawn(&f, &server, &["details", "--missing"]);
    for child in [first, second] {
        let output = child.wait_with_output().unwrap();
        assert_success(&output);
        assert_eq!(stdout(&output), "Looked up 2 games.\n");
    }
    assert_eq!(server.count(), 2);
    server.assert_spaced(Duration::from_secs(2));
}

#[test]
fn status_and_list_never_go_online() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    gog(&f, "game", "1");
    let server = Server::start(|_, _| ok(HADES));
    // Nor do they wait for whoever does.
    let _lock = hold_lookups(&f);
    for args in [
        &["status"][..],
        &["status", "--json"],
        &["status", "hades"],
        &["status", "game", "--json"],
        &["list"],
        &["list", "--json"],
        &["list", "--genre", "none"],
        &["list", "--genre", "rpg", "--json"],
    ] {
        let child = spawn(&f, &server, args);
        assert_success(&finished(child));
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn missing_says_once_when_it_waits_for_another_lookup() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    gog(&f, "b", "2");
    let server = Server::start(|target, _| release(target.rsplit('/').next().unwrap(), "Words."));
    let lock = hold_lookups(&f);
    let err = f.root.path().join("stderr");
    let child = KillOnDrop::new(
        command(&f, &server.base, &["details", "--missing"])
            .stdout(Stdio::piped())
            .stderr(fs::File::create(&err).unwrap())
            .spawn()
            .unwrap(),
    );
    let said = || fs::read_to_string(&err).unwrap();
    wait_until("the line about waiting", || said().ends_with('\n'));
    drop(lock);
    let output = finished(child);
    assert_success(&output);
    assert_eq!(stdout(&output), "Looked up 2 games.\n");
    // The gap between its own two isn't worth a line.
    assert_eq!(said(), "Waiting for a turn to go online...\n");
}

#[test]
fn ctrl_c_after_the_last_answer_exits_130_too() {
    let f = Fixture::new();
    gog(&f, "a", "1");
    let server = Server::start(|_, _| status(500));
    let (read, write) = std::io::pipe().unwrap();
    // Full, so what's said of the failure waits until this is read.
    fill(&write);
    let child = KillOnDrop::new(
        command(&f, &server.base, &["details", "--missing"])
            .stdout(Stdio::piped())
            .stderr(write)
            .spawn()
            .unwrap(),
    );
    let turns = f.state_dir().join(".locks/details-turns.json");
    wait_until("the lookup to end", || {
        fs::read(&turns).is_ok_and(|text| {
            let turns: Value = serde_json::from_slice(&text).unwrap();
            turns["sending"] == false
        })
    });
    interrupt(&child);
    // For its signal thread, which nothing outside can see.
    std::thread::sleep(Duration::from_millis(500));
    let reader = std::thread::spawn(move || {
        let mut said = Vec::new();
        let mut read = read;
        read.read_to_end(&mut said).unwrap();
        String::from_utf8(said).unwrap()
    });
    let output = finished(child);
    let said = reader.join().unwrap();
    assert!(said.contains("error: a couldn't be looked up: "), "{said}");
    assert_eq!(stdout(&output), "");
    assert_eq!(output.status.code(), Some(130));
}

#[test]
fn missing_stops_after_the_request_with_an_answer_it_cant_save() {
    let f = Fixture::new();
    steam(&f, "a", 10);
    steam(&f, "b", 20);
    gog(&f, "c", "1");
    // A folder where a's file goes.
    let hash = "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5";
    fs::create_dir_all(f.cache_dir().join(format!("details/steam-{hash}-en.json"))).unwrap();
    let server = Server::start(|_, _| items(&[tagged(10, &[19]), tagged(20, &[122])]));
    let output = run(&f, &server, &["details", "--missing"]);
    let said = stderr(&output);
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with("error: the details of a couldn't be saved: "),
        "{said}"
    );
    assert_eq!(lines[1..], ["error: 1 game wasn't looked up."]);
    assert_eq!(stdout(&output), "Looked up 1 game.\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(server.count(), 1);
    assert_eq!(listed(&f, &server, &["--genre", "rpg"]), ["b"]);
}

#[test]
fn a_title_is_printed_without_what_a_terminal_acts_on() {
    let f = Fixture::new();
    let titled = |name: &str, title: &str| {
        let text = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"1145360\"\n";
        write(&f, name, &format!("{text}title = \"{title}\"\n"));
    };
    titled("loud", "Red\\u001b[31m\\u202e\\nGame");
    titled("blank", "\\u001b \\u202e");
    let server = Server::start(|_, _| ok(HADES));
    for (name, shown) in [("loud", "Red[31m Game"), ("blank", "blank")] {
        let page = stdout(&run(&f, &server, &["details", name]));
        assert_eq!(page.lines().next(), Some(shown));
        let status = stdout(&run(&f, &server, &["status", name]));
        let line = format!("  title       {shown}\n");
        assert!(status.contains(&line), "{status}");
    }
}

#[test]
fn a_genre_and_a_theme_of_the_same_name_show_once() {
    let f = Fixture::new();
    gog(&f, "game", "1441704920");
    let server = Server::start(|_, _| {
        let mut answer: Value = serde_json::from_slice(GOG).unwrap();
        let named = json!([{"id": "1", "name": {"*": "ACTION", "en-US": "ACTION"}, "slug": "x"}]);
        answer["game"]["genres"] = named;
        ok(answer.to_string().as_bytes())
    });
    let page = stdout(&run(&f, &server, &["details", "game"]));
    assert!(page.contains("\n  genres        Action\n"), "{page}");
    let details = &json(&run(&f, &server, &["details", "game", "--json"]))["details"];
    assert_eq!(details["genres"], json!(["action"]));
    assert_eq!(details["other_genres"], json!(["ACTION"]));
}

#[test]
fn genres_saved_only_in_another_language_show_and_the_wanted_one_is_asked_for() {
    let f = Fixture::new();
    steam(&f, "hades", 1145360);
    let server = Server::start(|_, before| if before == 0 { ok(HADES) } else { status(500) });
    assert_success(&run(&f, &server, &["details", "hades"]));
    // The copy a wineo in German would have saved.
    let hash = "710a20befe2db40c39830a83304b3231d1edc5486612774443fc56b6d23846bd";
    let path = |tag: &str| {
        f.cache_dir()
            .join(format!("details/steam-{hash}-{tag}.json"))
    };
    let mut saved: Value = serde_json::from_slice(&fs::read(path("en")).unwrap()).unwrap();
    saved["language"] = json!("de");
    fs::write(path("de"), saved.to_string()).unwrap();
    fs::remove_file(path("en")).unwrap();

    let genres = json!(["action", "rpg", "indie", "hack-and-slash"]);
    let details = json!({
        "summary": null, "genres": genres, "other_genres": [], "developers": [],
        "publishers": [], "released": null, "on_steam_since": null,
        "store_url": "https://store.steampowered.com/app/1145360",
        "source": "steam", "language": "de",
    });
    let shown = json(&run(&f, &server, &["status", "hades", "--json"]));
    assert_eq!(shown["details"], details);
    let shown = stdout(&run(&f, &server, &["status", "hades"]));
    let line = "\n  genres      Action, Role-playing, Indie, Hack and slash\n";
    assert!(shown.ends_with(line), "{shown}");
    assert!(!shown.contains("developer"), "{shown}");
    assert_eq!(listed(&f, &server, &["--genre", "rpg"]), ["hades"]);
    assert_eq!(server.count(), 1);

    let page = format!(
        "hades title

  genres        Action, Role-playing, Indie, Hack and slash
  store page    https://store.steampowered.com/app/1145360
  PCGamingWiki  {LINK}hades+title
"
    );
    std::thread::sleep(Duration::from_secs(2));
    let kept =
        "warning: this is the saved copy, which couldn't be refreshed: hades couldn't be looked up";
    check_when(
        &run(&f, &server, &["details", "hades"]),
        0,
        &page,
        &format!(
            "{kept}: the server answered 500 Internal Server Error. It can be tried again at WHEN.\n"
        ),
    );
    // It failed and has to wait, which is said each time.
    let later =
        format!("{kept} last time. It can be tried again at WHEN, or now with --refresh.\n");
    check_when(&run(&f, &server, &["details", "hades"]), 0, &page, &later);
    let output = run(&f, &server, &["details", "hades", "--json"]);
    assert_eq!(timeless(&stderr(&output)), later);
    assert_eq!(json(&output)["details"], details);
    assert_eq!(server.count(), 2);
}

#[test]
fn a_running_games_status_lists_its_genres() {
    let f = Fixture::new();
    f.environment("game", "[targets.game]\nexe = \"game.exe\"\n");
    assert_success(&f.run_at_home(&["start", "game"]));
    let shown = json(&f.run_at_home(&["status", "--json"]));
    assert_eq!(shown["environments"][0]["genres"], json!([]));
}

#[test]
fn list_filters_by_genre() {
    let f = Fixture::new();
    steam(&f, "both", 10);
    steam(&f, "action", 20);
    steam(&f, "unsorted", 30);
    native(&f, "plain");
    let server =
        Server::start(|_, _| items(&[tagged(10, &[122, 19]), tagged(20, &[19]), tagged(30, &[1])]));
    assert_success(&run(&f, &server, &["details", "--missing"]));
    assert_success(&f.run_at_home(&["tag", "add", "co-op", "both"]));
    let names = |args: &[&str]| listed(&f, &server, args);
    assert_eq!(names(&["--genre", "action"]), ["action", "both"]);
    assert_eq!(names(&["--genre", "action", "--genre", "rpg"]), ["both"]);
    assert_eq!(names(&["--genre", "none"]), ["plain", "unsorted"]);
    assert_eq!(names(&["--genre", "action", "--tag", "co-op"]), ["both"]);
    assert_eq!(names(&["--genre", "action", "action"]), ["action"]);
    for (args, said) in [
        (
            &["--genre", "racing", "--genre", "rpg", "--genre", "rpg"][..],
            "No environments with genre racing and rpg.\n",
        ),
        (
            &["--genre", "none", "--genre", "action"],
            "No environments match all of these filters.\n",
        ),
        (
            &["--genre", "rpg", "--tag", "nope"],
            "No environments match all of these filters.\n",
        ),
        (
            &["--genre", "rpg", "--progress", "beaten"],
            "No environments match all of these filters.\n",
        ),
        (
            &["--genre", "rpg", "nope"],
            "No environments match all of these filters.\n",
        ),
    ] {
        assert_eq!(names(args), Vec::<String>::new(), "{args:?}");
        let mut all = vec!["list"];
        all.extend(args);
        check(&run(&f, &server, &all), 0, "", said);
    }
    for args in [
        &["list", "--genre", "nope"][..],
        &["list", "--genre", "nope", "--json"],
    ] {
        check(
            &run(&f, &server, args),
            1,
            "",
            "error: unknown genre `nope`: use action, adventure, rpg, strategy, simulation, sports, racing, casual, indie, mmo, shooter, platformer, puzzle, fighting, hack-and-slash, arcade, music, visual-novel, horror, survival, or none\n",
        );
    }
    for name in ["plain", "unsorted"] {
        fs::remove_file(f.config_dir().join(format!("environments/{name}.toml"))).unwrap();
    }
    check(
        &run(&f, &server, &["list", "--genre", "none"]),
        0,
        "",
        "No environments without a genre.\n",
    );
    // As with a tag, there's no telling whether it has the genre.
    write(&f, "broken", "nope = [\n");
    let output = run(&f, &server, &["list", "--genre", "rpg", "--json"]);
    let listed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(listed["environments"][0]["name"], "both");
    assert_eq!(listed["errors"][0]["name"], "broken");
    assert_eq!(output.status.code(), Some(1));
    // Without a filter it's there, with no genres.
    let listed = json(&run(&f, &server, &["list", "--json"]));
    assert_eq!(listed["environments"][2]["name"], "broken");
    assert_eq!(listed["environments"][2]["genres"], json!([]));
}

/// A Windows game with `more` in its config, given the number of Hades.
fn given(f: &Fixture, name: &str, more: &str) {
    settle_the_rest(f, 1145360);
    let wine = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";
    write(f, name, &format!("{wine}{more}"));
    let library = f.config_dir().join("library.toml");
    let mut text = fs::read_to_string(&library).unwrap_or("schema_version = 1\n".to_owned());
    text += &format!("[environments.{name}]\napp_id = \"1145360\"\n");
    fs::write(library, text).unwrap();
}

#[test]
fn a_game_added_by_hand_is_looked_up_by_the_number_it_was_given() {
    let f = Fixture::new();
    given(&f, "plain", "");
    let server = Server::start(|_, _| ok(HADES));
    // It has no title but its name.
    let page = hades_page()
        .replace("hades title", "plain")
        .replace("hades+title", "plain");
    for _ in 0..2 {
        check(&run(&f, &server, &["details", "plain"]), 0, &page, "");
    }
    assert_eq!(server.count(), 1);
    assert!(server.seen()[0].target.contains("1145360"));
}

#[test]
fn status_shows_the_details_of_the_number_a_game_was_given() {
    let f = Fixture::new();
    given(&f, "plain", "");
    steam(&f, "hades", 1145360);
    let server = Server::start(|_, _| ok(HADES));
    // Saved for the other game, and the same number.
    assert_success(&run(&f, &server, &["details", "hades"]));
    let shown = json(&run(&f, &server, &["status", "plain", "--json"]));
    assert_eq!(shown["details"]["developers"], json!(["Supergiant Games"]));
    let shown = stdout(&run(&f, &server, &["status", "plain"]));
    assert!(shown.contains("Supergiant Games"), "{shown}");
    assert_eq!(server.count(), 1);
}

#[test]
fn a_stores_game_given_a_number_keeps_its_own_details() {
    let f = Fixture::new();
    given(&f, "game", "gog_id = \"1\"\n");
    let server = Server::start(|_, _| release("1", "Words."));
    let shown = json(&run(&f, &server, &["details", "game", "--json"]));
    assert_eq!(shown["details"]["source"], "gamesdb");
    assert_eq!(shown["details"]["summary"], "Words.");
    assert!(server.seen()[0].target.starts_with(GAMESDB));
    assert_eq!(server.count(), 1);
}

#[test]
fn missing_looks_up_games_by_the_number_they_were_given() {
    let f = Fixture::new();
    given(&f, "plain", "");
    given(&f, "store", "gog_id = \"1\"\n");
    steam(&f, "hades", 1145360);
    let server = Server::start(|target, _| {
        if target.starts_with(GAMESDB) {
            release("1", "Words.")
        } else {
            ok(HADES)
        }
    });
    let output = run(&f, &server, &["details", "--missing"]);
    check(&output, 0, "Looked up 3 games.\n", "");
    // Two of them are one game on Steam, and the third keeps its own store.
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen[0].target.contains("1145360"));
    assert!(seen[1].target.starts_with(GAMESDB));
    let shown = json(&run(&f, &server, &["status", "plain", "--json"]));
    assert_eq!(shown["details"]["developers"], json!(["Supergiant Games"]));
    assert_eq!(server.count(), 2);
}

#[test]
fn missing_groups_big_counts() {
    let f = Fixture::new();
    // All one game, so each request is about every one of them.
    for at in 0..1_000 {
        gog(&f, &format!("g{at}"), "7");
    }
    let missing = &["details", "--missing"];
    let server = Server::start(|_, before| match before {
        0 => Reply::new(429, &[("Retry-After", "1")], b""),
        1 => status(404),
        _ => panic!("nothing is left to ask"),
    });
    let (status, seen) = {
        let mut pty = Pty::spawn(command(&f, &server.base, missing));
        pty.expect("0 of 1,000 games");
        pty.finish()
    };
    assert_eq!(status.code(), Some(1), "{seen}");
    assert!(seen.contains("Looked up 0 games."), "{seen}");
    assert!(seen.contains("1,000 games weren't looked up."), "{seen}");

    std::thread::sleep(Duration::from_millis(1_100));
    let (status, seen) = {
        let mut pty = Pty::spawn(command(&f, &server.base, missing));
        pty.expect("1,000 of 1,000 games");
        pty.finish()
    };
    assert_eq!(status.code(), Some(0), "{seen}");
    assert!(seen.contains("Looked up 1,000 games."), "{seen}");
    let unknown = "No details were found for 1,000 of them.";
    assert!(seen.contains(unknown), "{seen}");

    let folder = f.cache_dir().join("details");
    let saved = fs::read_dir(folder).unwrap().map(|it| it.unwrap().path());
    let failed: Vec<_> = saved
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("gog-")
        })
        .collect();
    let [file] = &failed[..] else {
        panic!("{failed:?}");
    };
    let mut contents: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    let hour = jiff::SignedDuration::from_mins(59);
    contents["failures"] = json!(1);
    contents["ask_again"] = json!(jiff::Timestamp::now() + hour);
    fs::write(file, contents.to_string()).unwrap();
    check(
        &run(&f, &server, missing),
        1,
        "Looked up 0 games.\n",
        "error: 1,000 games failed before, and it's too soon to try them again.\n",
    );
}
