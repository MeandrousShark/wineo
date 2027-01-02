//! The anti-cheat warning in `details` and `status`, and the line before a
//! game starts.

use super::ratings::{GITHUB, answer, asked, windows};
use super::*;
use common::closed_pipe;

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

/// What Steam in `root` knows one game to run on.
fn write_appinfo(root: &std::path::Path, id: u32, systems: &str) {
    use wineo_core::steam::appinfo_fixture::{build, game};
    let file = root.join("appcache/appinfo.vdf");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, build(&[game(id, Some(systems))])).unwrap();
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
    fs::write(
        root.join("steamapps/appmanifest_578080.acf"),
        "\"AppState\" { \"appid\" \"578080\" \"name\" \"PUBG\" \"StateFlags\" \"4\" }",
    )
    .unwrap();
    let info = |systems| write_appinfo(&root, 578080, systems);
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
        0,
        "Looked up 0 games.\n",
        "warning: GitHub asked wineo to slow down. It can be asked again at WHEN.\n",
    );
    assert_eq!(asked(&server), ["list"]);
}

/// Nothing can be asked for without a turn, so a game left to look up makes it
/// an error, said once.
#[test]
fn missing_only_warns_without_a_turn_when_just_the_list_was_wanted() {
    let f = Fixture::new();
    windows(&f, "by-hand", "");
    let turns = f.state_dir().join(".locks/details-turns.json");
    fs::create_dir_all(&turns).unwrap();
    let server = Server::start(|target, _| answer(target));
    let missing = &["details", "--missing"];

    let output = run(&f, &server, missing);
    let said = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "{said}");
    assert_eq!(stdout(&output), "Looked up 0 games.\n");
    assert!(said.starts_with("warning: "), "{said}");
    assert!(said.contains("details-turns.json"), "{said}");
    assert_eq!(said.lines().count(), 1, "{said}");

    steam_config(&f, "hades", 1145360);
    let output = run(&f, &server, missing);
    let said = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert_eq!(stdout(&output), "Looked up 0 games.\n");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    assert!(lines[0].starts_with("error: "), "{said}");
    assert!(lines[0].contains("details-turns.json"), "{said}");
    assert_eq!(lines[1], "error: 1 game wasn't looked up.");
    assert_eq!(server.count(), 0);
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

#[cfg(target_os = "linux")]
#[test]
fn a_steam_game_that_runs_natively_starts_without_a_word() {
    for (systems, lines) in [("windows,linux", 0), ("windows", 1)] {
        let s = common::steam::SteamFixture::new();
        s.config("");
        s.add_game("289070", "Civ VI", 4);
        write_appinfo(&s.f.root.path().join(".local/share/Steam"), 289070, systems);
        save_list(&s.f, &[("Other", "Broken", Some(289070))]);
        let started = s.run(&["start", "civ"]);
        assert_success(&started);
        let said = stderr(&started);
        assert_eq!(said.matches("anti-cheat").count(), lines, "{said}");
        wait_until("Steam to start it", || s.dispatch_count() == 1);
        assert_success(&s.run(&["stop", "civ"]));
        s.f.wait_for_run_end("civ", "stopped");
    }
}

/// Puts hooks that leave `before-ran` and `after-ran` on `playable`'s game.
fn hook(f: &Fixture) -> [std::path::PathBuf; 2] {
    let marks = ["before-ran", "after-ran"].map(|name| f.root.path().join(name));
    let [before, after] = &marks;
    let config = f.config_dir().join("environments/game.toml");
    let text = fs::read_to_string(&config).unwrap();
    // The shell that runs `before` is gone once wineo goes on.
    let hooks = format!(
        "[hooks]\nbefore = 'echo $$ > \"{}\"'\nafter = 'touch \"{}\"'\n",
        before.display(),
        after.display()
    );
    fs::write(config, text + &hooks).unwrap();
    marks
}

#[test]
fn a_game_starts_when_nobody_reads_the_line() {
    let f = Fixture::new();
    playable(&f);
    let [before, after] = hook(&f);
    save_list(&f, &[("my game", "Broken", None)]);
    let output = f
        .wineo_at_home()
        .args(["start", "game"])
        .stderr(closed_pipe())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "Started game\n");
    assert!(before.exists() && !after.exists());
    assert_success(&f.run_at_home(&["stop", "game"]));
    wait_until("the after hook", || after.exists());
}

#[test]
fn a_run_goes_on_when_nobody_reads_the_line() {
    for is_listed in [false, true] {
        let f = Fixture::new();
        f.environment("game", "[targets.game]\nexe = \"exit-7\"\n");
        let [_, after] = hook(&f);
        if is_listed {
            save_list(&f, &[("game", "Broken", None)]);
        }
        let output = f
            .wineo_at_home()
            .args(["run", "game"])
            .stderr(closed_pipe())
            .output()
            .unwrap();
        // The game's own code.
        assert_eq!(output.status.code(), Some(7), "listed: {is_listed}");
        assert!(after.exists());
    }
}

/// Every thread of it waits for something, so it has taken whatever signal
/// it was sent.
#[cfg(target_os = "linux")]
fn is_idle(pid: u32) -> bool {
    let tasks = fs::read_dir(format!("/proc/{pid}/task")).unwrap();
    tasks.flatten().all(|task| {
        let stat = fs::read_to_string(task.path().join("stat")).unwrap_or_default();
        stat.rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('S'))
    })
}

#[cfg(target_os = "linux")]
#[test]
fn ctrl_c_while_the_line_is_written_starts_nothing_and_runs_the_after_hook() {
    let f = Fixture::new();
    playable(&f);
    let [before, after] = hook(&f);
    save_list(&f, &[("my game", "Broken", None)]);
    let (mut read, write) = std::io::pipe().unwrap();
    // Full, so the line waits until this is read.
    fill(&write);
    let child = KillOnDrop::new(
        f.wineo_at_home()
            .args(["start", "game"])
            .stdout(Stdio::piped())
            .stderr(write)
            .spawn()
            .unwrap(),
    );
    wait_until("the before hook to end", || {
        let text = fs::read_to_string(&before).unwrap_or_default();
        let pid = text.trim().parse::<u32>();
        pid.is_ok_and(|pid| !fs::exists(format!("/proc/{pid}")).unwrap())
    });
    let settle = || {
        let mut times = 0;
        wait_until("wineo to wait", || {
            times = if is_idle(child.id()) { times + 1 } else { 0 };
            times == 10
        });
    };
    settle();
    interrupt(&child);
    settle();
    let reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        read.read_to_end(&mut all).unwrap();
        String::from_utf8(all).unwrap()
    });
    let output = finished(child);
    assert_eq!(output.status.code(), Some(130));
    assert_eq!(stdout(&output), "");
    let said = reader.join().unwrap();
    assert!(said.contains(LINE), "{said}");
    assert!(after.exists());
    assert_eq!(f.state("game"), "");
}

#[test]
fn a_listed_game_is_started_from_a_terminal_without_a_question() {
    let f = Fixture::new();
    playable(&f);
    save_list(&f, &[("my game", "Broken", None)]);
    let mut command = f.wineo_at_home();
    command.args(["start", "game"]);
    let mut pty = Pty::spawn(command);
    pty.expect("according to AreWeAntiCheatYet.\n");
    // With nothing typed.
    pty.expect("Started game\n");
    let (status, seen) = pty.finish();
    assert!(status.success());
    assert_eq!(
        seen.raw().replace("\r\n", "\n"),
        format!("{LINE}Started game\n")
    );
    assert_success(&f.run_at_home(&["stop", "game"]));
}

/// CrossOver is the one thing that runs Windows games on a Mac.
#[test]
fn a_mac_gets_no_rating_no_warning_and_no_line() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let exe = f.root.path().join("game.exe");
    fs::write(&exe, "a game").unwrap();
    f.environment_with_runner(
        "game",
        "crossover",
        &format!("[targets.game]\nexe = \"{}\"\n", exe.display()),
    );
    fs::write(
        f.config_dir().join("library.toml"),
        "schema_version = 1\n[environments.game]\napp_id = \"7\"\n",
    )
    .unwrap();
    save_list(&f, &[("Other", "Broken", Some(7))]);
    rate(&f, 7, json!("no-reports"));
    let on = |platform: &str, args: &[&str]| {
        let server = Server::start(|_, _| items(&[tagged(7, &[19])]));
        let mut command = command(&f, &server.base, args);
        command
            .env("WINEO_TEST_PLATFORM", platform)
            .env_remove("WINEO_TEST_LINUX_RUNNERS")
            .env(common::CROSSOVER_SWITCH, &app);
        command.output().unwrap()
    };
    // The same files say both on Linux.
    let linux = json(&on("linux", &["status", "game", "--json"]));
    assert!(linux["protondb"].is_object() && linux["anticheat"].is_object());
    for args in [["details", "game"], ["status", "game"]] {
        let shown = json(&on("macos", &[args[0], args[1], "--json"]));
        assert_eq!(shown.get("protondb"), Some(&Value::Null));
        assert_eq!(shown.get("anticheat"), Some(&Value::Null));
        let shown = on("macos", &args);
        assert_success(&shown);
        for word in ["ProtonDB", "anti-cheat"] {
            assert!(!stdout(&shown).contains(word), "{}", stdout(&shown));
        }
    }
    check(&on("macos", &["start", "game"]), 0, "Started game\n", "");
    assert_success(&on("macos", &["stop", "game"]));
}
