use crate::common;

use std::fs;
use std::io::Read;
use std::process::{Command, Output, Stdio};

use jiff::{SignedDuration, Timestamp};
use rustix::termios::{Winsize, tcsetwinsize};
use serde_json::Value;
use wineo_core::operation::{Locks, Operation};
use wineo_core::runtime::{RunMode, RunState, Runtime};

use common::{Fixture, assert_success, pty, stderr, stdout};

const NATIVE: &str = "kind = \"native\"\n";

fn write(f: &Fixture, name: &str, text: &str) {
    let folder = f.config_dir().join("environments");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(format!("{name}.toml")), text).unwrap();
}

fn write_library(f: &Fixture, text: &str) {
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(
        f.config_dir().join("library.toml"),
        format!("schema_version = 1\n{text}"),
    )
    .unwrap();
}

fn read_library(f: &Fixture) -> String {
    fs::read_to_string(f.config_dir().join("library.toml")).unwrap()
}

fn session(started_at: &str, seconds: i64) -> String {
    format!(
        "{{\"target\":\"game\",\"started_at\":\"{started_at}\",\"ended_at\":\"{started_at}\",\"seconds\":{seconds},\"end\":\"exited\"}}\n"
    )
}

/// Three games whose titles, names, playtimes, last days, and added times each
/// put them in another order.
fn library() -> Fixture {
    let f = Fixture::new();
    write(
        &f,
        "a",
        "kind = \"native\"\ntitle = \"Zork\"\ntags = [\"old\"]\n",
    );
    write(
        &f,
        "b",
        "kind = \"native\"\ntitle = \"Myst\"\ngog_id = \"1\"\n",
    );
    write(
        &f,
        "c",
        "kind = \"native\"\ntitle = \"Abzu\"\ntags = [\"calm\"]\n",
    );
    f.write_stats_log("a", &session("2024-03-01T12:00:00Z", 60));
    f.write_stats_log("b", &session("2024-02-01T12:00:00Z", 7200));
    write_library(
        &f,
        "[environments.a]\nadded = 2026-01-02T00:00:00Z\n\
         [environments.b]\nadded = 2026-01-01T00:00:00Z\nfavorite = true\n",
    );
    f
}

fn list(f: &Fixture, args: &[&str]) -> Output {
    let mut all = vec!["list"];
    all.extend(args);
    f.run_at_home(&all)
}

/// The environment names `list` gives, as a table and as JSON, which list
/// games in the same order when it's asked for one.
fn table_names(f: &Fixture, args: &[&str]) -> String {
    let out = list(f, args);
    assert_success(&out);
    let names: Vec<_> = stdout(&out)
        .lines()
        .map(|line| line.split("  ").filter(|cell| !cell.is_empty()).nth(1))
        .map(|name| name.unwrap().trim().to_owned())
        .collect();
    names.join(" ")
}

fn json(f: &Fixture, args: &[&str]) -> Value {
    let mut all = args.to_vec();
    all.push("--json");
    let out = list(f, &all);
    assert_success(&out);
    serde_json::from_slice(&out.stdout).unwrap()
}

fn json_names(f: &Fixture, args: &[&str]) -> String {
    let listed = json(f, args);
    let names: Vec<_> = listed["environments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|game| game["name"].as_str().unwrap().to_owned())
        .collect();
    names.join(" ")
}

/// Runs `command` with stdout on a terminal `columns` wide, and gives what it
/// printed there, colors and all.
fn on_terminal(mut command: Command, columns: u16) -> String {
    let (mut master, slave) = pty::open_terminal();
    let size = Winsize {
        ws_row: 24,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(&slave, size).unwrap();
    let mut child = command
        .env("TERM", "xterm-256color")
        .stdin(Stdio::null())
        .stdout(slave)
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // It holds the terminal's other end, which has to close for the read to
    // finish.
    drop(command);
    let mut printed = Vec::new();
    // Linux says a closed terminal is an error.
    let _ = master.read_to_end(&mut printed);
    assert!(child.wait().unwrap().success());
    String::from_utf8(printed).unwrap().replace('\r', "")
}

fn terminal(f: &Fixture, args: &[&str], columns: u16) -> String {
    let mut command = f.wineo_at_home();
    command.env_remove("NO_COLOR").arg("list").args(args);
    on_terminal(command, columns)
}

/// Writes `name` a run that started `ago`.
fn write_run(f: &Fixture, name: &str, ago: SignedDuration, change: impl FnOnce(&mut RunState)) {
    let mut run = RunState::running(
        RunMode::Detached,
        "game".to_owned(),
        1,
        None,
        &Default::default(),
    );
    run.native = true;
    run.started_at = Timestamp::now() - ago;
    change(&mut run);
    Runtime::new(&f.paths(), name).write_state(&run).unwrap();
}

#[test]
fn a_terminal_gets_a_header_and_a_count_and_a_pipe_only_the_games() {
    let f = library();
    assert_eq!(
        terminal(&f, &[], 80),
        "Title  Name  Source  Played  Last played\n\
         Abzu   c     Native  -       -\n\
         Myst   b     GOG     2 h     Feb 1, 2024\n\
         Zork   a     Native  1 m     Mar 1, 2024\n\
         \n3 games\n"
    );
    let piped = list(&f, &[]);
    assert_success(&piped);
    assert_eq!(
        stdout(&piped),
        "Abzu  c  Native  -    -\n\
         Myst  b  GOG     2 h  Feb 1, 2024\n\
         Zork  a  Native  1 m  Mar 1, 2024\n"
    );
    assert_eq!(stderr(&piped), "");
    assert!(terminal(&f, &["--tag", "old"], 80).ends_with("\n\n1 of 3 games\n"));
    assert!(terminal(&f, &["zork"], 80).ends_with("\n\n1 of 3 games\n"));
}

#[test]
fn a_running_game_is_green_and_an_unresolved_one_red_unless_colors_are_off() {
    let f = library();
    let paths = f.paths();
    let runtime = Runtime::new(&paths, "a");
    let _lock = runtime.try_lock().unwrap().unwrap();
    write_run(&f, "a", SignedDuration::from_mins(65), |_| {});
    // Nothing holds its lock, so it's lost, and stays so however old.
    write_run(&f, "b", SignedDuration::from_hours(24 * 7), |_| {});
    let shown = terminal(&f, &[], 80);
    assert!(
        shown.contains("\u{1b}[32mrunning, 1 h 5 m\u{1b}[0m\n"),
        "{shown:?}"
    );
    assert!(shown.contains("unresolved\u{1b}[0m\n"), "{shown:?}");
    assert!(shown.contains("\u{1b}[31m") || shown.contains("\u{1b}[1m\u{1b}[31m"));
    assert!(shown.ends_with("\n\n3 games, 1 running, 1 unresolved\n"));

    let mut plain = f.wineo_at_home();
    plain.env("NO_COLOR", "1").arg("list");
    let plain = on_terminal(plain, 80);
    assert!(!plain.contains('\u{1b}'), "{plain:?}");
    assert!(plain.starts_with("Title "), "{plain}");
    assert!(plain.ends_with("\n\n3 games, 1 running, 1 unresolved\n"));
    assert!(!stdout(&list(&f, &[])).contains('\u{1b}'));
}

#[test]
fn the_table_fits_the_window_it_is_told_about() {
    let f = Fixture::new();
    write(
        &f,
        "game",
        "kind = \"native\"\ntitle = \"A Title That Goes On for Far Longer Than It Has To\"\n",
    );
    let whole = terminal(&f, &[], 200);
    assert!(whole.contains("Longer Than It Has To  game"), "{whole}");
    // One that doesn't say how wide it is.
    assert_eq!(terminal(&f, &[], 0), whole);
    let narrow = terminal(&f, &[], 60);
    assert!(narrow.contains("...  game  Native"), "{narrow}");
    let narrower = terminal(&f, &[], 30);
    assert!(
        narrower.starts_with("Title                     Name\n"),
        "{narrower}"
    );
    let kept = terminal(&f, &["--sort", "playtime"], 30);
    assert!(
        kept.starts_with("Title             Name  Played\n"),
        "{kept}"
    );
    assert!(stdout(&list(&f, &[])).contains("Longer Than It Has To  game"));
}

#[test]
fn sort_and_reverse_order_the_table_and_json_alike() {
    let f = library();
    for (args, names) in [
        (&["--sort", "name"][..], "c b a"),
        (&["--sort", "name", "--reverse"], "a b c"),
        (&["--sort", "last-played"], "a b c"),
        (&["--sort", "last-played", "--reverse"], "c b a"),
        (&["--sort", "playtime"], "b a c"),
        (&["--sort", "playtime", "--reverse"], "c a b"),
        (&["--sort", "added"], "a b c"),
        (&["--sort", "added", "--reverse"], "b a c"),
        (&["--sort", "source"], "b c a"),
        (&["--sort", "source", "--reverse"], "c a b"),
        (&["--sort", "tags"], "c a b"),
        (&["--sort", "tags", "--reverse"], "a c b"),
    ] {
        assert_eq!(table_names(&f, args), names, "{args:?}");
        assert_eq!(json_names(&f, args), names, "{args:?} --json");
    }
    // Without a key, the table goes by title and JSON by name.
    assert_eq!(table_names(&f, &[]), "c b a");
    assert_eq!(table_names(&f, &["--reverse"]), "a b c");
    assert_eq!(json_names(&f, &[]), "a b c");
    assert_eq!(json_names(&f, &["--reverse"]), "c b a");

    let out = list(&f, &["--sort", "size"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "");
    assert_eq!(
        stderr(&out),
        "error: unknown sort key `size`: use one of name, last-played, playtime, added, source, tags\n"
    );
}

#[test]
fn a_saved_sort_changes_the_table_and_nothing_else() {
    let f = library();
    let status = |f: &Fixture| stdout(&f.run_at_home(&["status", "--json"]));
    let (before, table) = (status(&f), stdout(&f.run_at_home(&["status"])));
    assert_success(&f.run_at_home(&["set", "--global", "list.sort=playtime"]));
    assert!(read_library(&f).contains("[list]\nsort = \"playtime\"\n"));
    assert!(!f.config_dir().join("config.toml").exists());
    assert_eq!(table_names(&f, &[]), "b a c");
    assert_eq!(table_names(&f, &["--reverse"]), "c a b");
    assert_eq!(table_names(&f, &["--sort", "name"]), "c b a");
    assert_eq!(json_names(&f, &[]), "a b c");
    assert_eq!(status(&f), before);
    assert_eq!(stdout(&f.run_at_home(&["status"])), table);
    // The column it goes by stays, as with `--sort`.
    assert!(terminal(&f, &[], 10).starts_with("Title  Name  Played\n"));

    assert_success(&f.run_at_home(&["set", "--global", "--unset", "list.sort"]));
    assert_eq!(table_names(&f, &[]), "c b a");
    let again = f.run_at_home(&["set", "--global", "--unset", "list.sort"]);
    assert_success(&again);
    assert_eq!(stderr(&again), "`list.sort` was not set\n");
}

#[test]
fn list_settings_refuse_what_they_cannot_be() {
    let f = library();
    let before = read_library(&f);
    for (args, said) in [
        (
            &["list.sort=size"][..],
            "error: expected one of name, last-played, playtime, added, source, tags for list.sort, found \"size\"\n",
        ),
        (
            &["list.favorites_first=yes"],
            "error: expected true or false for list.favorites_first, found \"yes\"\n",
        ),
        (
            &["list.sort=added", "--unset", "list.sort"],
            "error: set list.sort or unset it, not both\n",
        ),
        // One bad setting keeps the rest from being written.
        (
            &["list.sort=added", "list.favorites_first=1"],
            "error: expected true or false for list.favorites_first, found \"1\"\n",
        ),
    ] {
        let mut all = vec!["set", "--global"];
        all.extend(args);
        let out = f.run_at_home(&all);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(stderr(&out), said);
        assert_eq!(read_library(&f), before, "{args:?}");
    }
    // They're wineo's, not an environment's.
    assert!(
        !f.run_at_home(&["set", "a", "list.sort=added"])
            .status
            .success()
    );
}

#[test]
fn a_damaged_or_unknown_saved_sort_is_by_name_until_it_is_changed() {
    let f = library();
    let entries = read_library(&f);
    let entries = entries.strip_prefix("schema_version = 1\n").unwrap();
    for value in ["3", "\"size\""] {
        write_library(&f, &format!("[list]\nsort = {value}\n{entries}"));
        assert_eq!(table_names(&f, &[]), "c b a");
        let checked = f.run_at_home(&["validate"]);
        let said = stdout(&checked) + &stderr(&checked);
        assert!(said.contains("list.sort"), "{said}");
        assert_success(&f.run_at_home(&["set", "--global", "--unset", "list.sort"]));
        assert!(!read_library(&f).contains("sort"), "{value}");
    }
}

#[test]
fn a_portable_folder_has_its_own_list_settings() {
    let f = library();
    let folder = f.root.path().join("usb");
    fs::create_dir_all(&folder).unwrap();
    let folder = folder.to_str().unwrap();
    let setting = [
        "--portable",
        folder,
        "set",
        "--global",
        "list.sort=playtime",
        "list.favorites_first=true",
    ];
    assert_success(&f.run_at_home(&setting));
    assert!(!read_library(&f).contains("[list]"));
    let own = fs::read_to_string(format!("{folder}/config/library.toml")).unwrap();
    assert!(own.contains("[list]\nsort = \"playtime\"\nfavorites_first = true\n"));
}

#[test]
fn favorites_lead_when_asked_or_saved_and_not_in_json_unless_asked() {
    let f = library();
    assert_eq!(table_names(&f, &["--favorites-first"]), "b c a");
    assert_eq!(
        table_names(&f, &["--favorites-first", "--reverse"]),
        "b a c"
    );
    assert_eq!(
        table_names(&f, &["--favorites-first", "--sort", "added"]),
        "b a c"
    );
    assert_eq!(json_names(&f, &["--favorites-first"]), "b a c");
    // The word after it is a search, not its value.
    assert_eq!(table_names(&f, &["--favorites-first", "zork"]), "a");

    let parted = terminal(&f, &["--favorites-first"], 80);
    let blank = |shown: &str| shown.lines().position(str::is_empty);
    assert_eq!(blank(&parted), Some(2), "{parted}");
    assert!(parted.ends_with("\n\n3 games\n"));
    // Only the one before the count, with no favorite left.
    let filtered = terminal(&f, &["--favorites-first", "--tag", "old"], 80);
    assert_eq!(blank(&filtered), Some(2), "{filtered}");
    assert!(filtered.ends_with("\n\n1 of 3 games\n"));

    assert_success(&f.run_at_home(&["set", "--global", "list.favorites_first=true"]));
    assert_eq!(table_names(&f, &[]), "b c a");
    assert_eq!(json_names(&f, &[]), "a b c");
    assert_eq!(table_names(&f, &["--favorites-first=false"]), "c b a");
    let off = terminal(&f, &["--favorites-first=false"], 80);
    assert_eq!(blank(&off), Some(4), "{off}");
    assert_success(&f.run_at_home(&["set", "--global", "--unset", "list.favorites_first"]));
    assert_eq!(table_names(&f, &[]), "c b a");
}

#[test]
fn what_only_the_library_knows_needs_it_readable() {
    let f = library();
    write_library(&f, "[environments.a]\nnotes = \n");
    for args in [
        &["--sort", "added"][..],
        &["--favorites-first"],
        &["--favorites-first=true", "--json"],
    ] {
        let out = list(&f, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(stdout(&out), "", "{args:?}");
        assert!(stderr(&out).contains("library.toml"), "{}", stderr(&out));
    }
    for args in [
        &["--sort", "playtime"][..],
        &["--favorites-first=false"],
        &["--reverse"],
    ] {
        let out = list(&f, args);
        assert_success(&out);
        assert_eq!(stdout(&out).lines().count(), 3, "{args:?}");
        assert!(stderr(&out).starts_with("warning: "), "{}", stderr(&out));
    }
}

#[test]
fn source_takes_any_of_the_ones_given_by_what_the_list_shows() {
    let f = library();
    f.environment("wine", "");
    assert_eq!(table_names(&f, &["--source", "native"]), "c a");
    // It runs natively, but the list says GOG.
    assert_eq!(table_names(&f, &["--source", "gog"]), "b");
    assert_eq!(
        table_names(&f, &["--source", "gog", "--source", "windows"]),
        "b wine"
    );
    assert_eq!(json_names(&f, &["--source", "native", "--tag", "old"]), "a");

    let out = list(&f, &["--source", "gogg"]);
    assert_eq!(out.status.code(), Some(1));
    let said = stderr(&out);
    assert!(
        said.starts_with("error: unknown source `gogg`: use one of steam, "),
        "{said}"
    );
    assert!(said.contains("gog") && said.contains("native"), "{said}");
}

#[test]
fn running_leaves_out_what_is_only_busy_or_unresolved() {
    let f = library();
    let paths = f.paths();
    let runtime = Runtime::new(&paths, "a");
    let _run = runtime.try_lock().unwrap().unwrap();
    write_run(&f, "a", SignedDuration::from_mins(5), |_| {});
    write_run(&f, "b", SignedDuration::from_hours(1), |_| {});
    let _busy = Locks::new(&paths)
        .acquire(Operation::Snapshot, "c", &[])
        .unwrap();
    assert_eq!(table_names(&f, &["--running"]), "a");
    assert_eq!(json_names(&f, &["--running"]), "a");
    assert_eq!(table_names(&f, &["--running", "--source", "native"]), "a");
    let all = stdout(&list(&f, &[]));
    assert!(all.contains("unresolved"), "{all}");
    assert!(all.lines().next().unwrap().starts_with("Abzu"), "{all}");
    assert!(!all.lines().next().unwrap().ends_with("  -"), "{all}");
}

#[test]
fn filters_that_match_nothing_say_so_where_a_person_reads_it() {
    let f = Fixture::new();
    f.environment("wine", "");
    for (args, said) in [
        (&["--source", "gog"][..], "No environments are from gog.\n"),
        (
            &["--source", "steam", "--source", "gog", "--source", "gog"],
            "No environments are from gog or steam.\n",
        ),
        (&["--running"], "No environments are running.\n"),
        (
            &["--running", "--installed"],
            "No environments match all of these filters.\n",
        ),
        (
            &["--running", "zork"],
            "No environments match all of these filters.\n",
        ),
        (
            &["--source", "gog", "--tag", "x"],
            "No environments match all of these filters.\n",
        ),
    ] {
        let out = list(&f, args);
        assert_success(&out);
        assert_eq!(stdout(&out), "", "{args:?}");
        assert_eq!(stderr(&out), said, "{args:?}");
        assert_eq!(terminal(&f, args, 80), said, "{args:?}");
        assert_eq!(json_names(&f, args), "", "{args:?}");
    }
}

#[test]
fn a_broken_config_is_listed_unless_a_filter_needs_it() {
    let f = Fixture::new();
    write(&f, "broken", "nope = [\n");
    for args in [&[][..], &["brok"], &["--sort", "source"]] {
        let out = list(&f, args);
        assert_success(&out);
        assert_eq!(stdout(&out), "broken  broken  -  -  -\n", "{args:?}");
    }
    let shown = &json(&f, &[])["environments"][0];
    assert_eq!(shown["title"], "broken");
    assert_eq!(shown["source"], Value::Null);
    let out = list(&f, &["--running"]);
    assert_success(&out);
    for args in [&["--source", "gog"][..], &["--installed"]] {
        let out = list(&f, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(stdout(&out), "", "{args:?}");
        assert!(
            stderr(&out).starts_with("error: invalid config "),
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn an_unreadable_play_log_is_a_warning_and_the_game_still_lists() {
    let f = library();
    fs::remove_file(f.stats_log("b")).unwrap();
    fs::create_dir(f.stats_log("b")).unwrap();
    let out = list(&f, &[]);
    assert_success(&out);
    assert!(
        stdout(&out).contains("Myst  b  GOG     ?    -\n"),
        "{}",
        stdout(&out)
    );
    let warned = stderr(&out);
    assert!(warned.starts_with("warning: "), "{warned}");
    assert_eq!(warned.lines().count(), 1, "{warned}");
    let out = list(&f, &["--json"]);
    assert_success(&out);
    assert_eq!(stderr(&out), warned);
    let shown: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(shown["errors"], serde_json::json!([]));
    assert_eq!(shown["environments"][1]["playtime_seconds"], Value::Null);
    // One that isn't listed isn't read.
    assert_eq!(stderr(&list(&f, &["zork"])), "");
}

#[test]
fn json_has_what_the_table_shows_as_data() {
    let f = library();
    write(
        &f,
        "d",
        "kind = \"native\"\ntitle = \"Two\\nlines  \\u001b[31m\"\n",
    );
    let shown = json(&f, &[]);
    let game = &shown["environments"][1];
    assert_eq!(game["title"], "Myst");
    assert_eq!(game["source"], "gog");
    assert_eq!(game["playtime_seconds"], 7200);
    assert_eq!(game["last_played"], "2024-02-01T12:00:00Z");
    assert_eq!(game["added"], "2026-01-01T00:00:00Z");
    let never = &shown["environments"][2];
    assert_eq!(never["playtime_seconds"], 0);
    assert_eq!(never["last_played"], Value::Null);
    assert_eq!(never["added"], Value::Null);
    // As it's written here, and on one line in the table.
    assert_eq!(shown["environments"][3]["title"], "Two\nlines  \u{1b}[31m");
    let table = stdout(&list(&f, &[]));
    assert!(table.contains("Two lines [31m  d  Native"), "{table}");
    assert_eq!(table.lines().count(), 4);
}

// Steam games aren't supported off Linux.
#[cfg(target_os = "linux")]
mod steam {
    use super::*;
    use common::steam::SteamFixture;
    use common::wait_for;
    use wineo_core::config::Launcher;

    #[test]
    fn installed_leaves_out_only_steam_games_that_are_not_ready() {
        let f = Fixture::new();
        write(&f, "native", NATIVE);
        let apps = f.root.path().join(".local/share/Steam/steamapps");
        fs::create_dir_all(&apps).unwrap();
        for (name, id, flags) in [
            ("ready", 1, 4),
            ("updating", 2, 1030),
            ("queued", 3, 2),
            ("installing", 4, 1026),
            ("leaving", 5, 4 | 2048),
            ("gone", 6, 0),
        ] {
            write(
                &f,
                name,
                &format!("kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"{id}\"\n"),
            );
            fs::write(
                apps.join(format!("appmanifest_{id}.acf")),
                format!(
                    "\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"StateFlags\" \"{flags}\" }}"
                ),
            )
            .unwrap();
        }
        assert_eq!(table_names(&f, &["--installed"]), "native ready updating");
        assert_eq!(
            table_names(&f, &["--installed", "--source", "steam"]),
            "ready updating"
        );
        assert!(
            terminal(&f, &["--source", "steam"], 0).ends_with(
                "\n\n6 of 7 games, 1 install queued, 1 installing, 1 not installed, 1 uninstalling, 1 updating\n"
            )
        );
        for name in ["native", "ready", "updating"] {
            fs::remove_file(f.config_dir().join(format!("environments/{name}.toml"))).unwrap();
        }
        let none = list(&f, &["--installed"]);
        assert_success(&none);
        assert_eq!(stderr(&none), "No environments are installed.\n");
    }

    #[test]
    fn running_has_a_game_started_from_steam_without_how_long() {
        let s = SteamFixture::new();
        s.config("");
        s.launch_from_steam("289070");
        wait_for("the game to show as running", || {
            stdout(&s.run(&["list", "--running"])).contains("running")
        });
        let listed = stdout(&s.run(&["list", "--running"]));
        assert!(
            listed.ends_with("running (started from Steam)\n"),
            "{listed}"
        );
    }

    #[test]
    fn a_lost_steam_run_wineo_cleans_up_is_not_unresolved() {
        let f = Fixture::new();
        write(
            &f,
            "civ",
            "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"1\"\n",
        );
        let apps = f.root.path().join(".local/share/Steam/steamapps");
        fs::create_dir_all(&apps).unwrap();
        fs::write(
            apps.join("appmanifest_1.acf"),
            "\"AppState\" { \"appid\" \"1\" \"name\" \"Civ\" \"StateFlags\" \"4\" }",
        )
        .unwrap();
        write_run(&f, "civ", SignedDuration::from_hours(24 * 7), |run| {
            run.native = false;
            run.launcher = Some(Launcher::Steam);
        });
        let listed = list(&f, &[]);
        assert_success(&listed);
        assert!(stdout(&listed).ends_with("  -\n"), "{}", stdout(&listed));
    }

    /// Which files under `folder` a `list` opens, by how many times.
    fn opened(f: &Fixture, folder: &std::path::Path, args: &[&str]) -> Vec<(String, usize)> {
        use rustix::fs::inotify;
        let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
        // Closes too, since two opens in a row would be told as one.
        let flags = inotify::WatchFlags::OPEN | inotify::WatchFlags::CLOSE;
        inotify::add_watch(&watch, folder, flags).unwrap();
        assert_success(&list(f, args));
        let mut buffer = [std::mem::MaybeUninit::uninit(); 16384];
        let mut events = inotify::Reader::new(&watch, &mut buffer);
        let mut opened = std::collections::BTreeMap::<String, usize>::new();
        while let Ok(event) = events.next() {
            if event.events().contains(inotify::ReadFlags::OPEN)
                && let Some(name) = event.file_name()
            {
                *opened.entry(name.to_str().unwrap().to_owned()).or_default() += 1;
            }
        }
        opened.into_iter().collect()
    }

    #[test]
    fn only_what_is_needed_is_read_and_once() {
        let f = Fixture::new();
        // Two environments of one game, and one the search leaves out.
        for (name, id) in [("zork-one", 1), ("zork-two", 1), ("myst", 2)] {
            write(&f, name, &format!("kind = \"native\"\ngog_id = \"{id}\"\n"));
            f.write_stats_log(name, &session("2026-01-01T00:00:00Z", 60));
        }
        let paths = f.paths();
        let details = paths.details_dir();
        fs::create_dir_all(&details).unwrap();
        for hash in [
            "6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b",
            "d4735e3a265e16eee03f59718b9b5d03019c07d8b6c51f90da3a666eec13ab35",
        ] {
            fs::write(details.join(format!("gog-{hash}.json")), "{}").unwrap();
        }
        let genre_reads = |args: &[&str]| -> Vec<usize> {
            opened(&f, &details, args)
                .into_iter()
                .map(|(_, times)| times)
                .collect()
        };
        assert_eq!(genre_reads(&["zork"]), Vec::<usize>::new());
        assert_eq!(genre_reads(&["zork", "--json"]), [1]);
        assert_eq!(genre_reads(&["zork", "--genre", "none"]), [1]);
        assert_eq!(genre_reads(&["--json"]), [1, 1]);

        let logs = f.stats_log("myst").parent().unwrap().to_owned();
        let once = |names: &[&str]| -> Vec<(String, usize)> {
            names
                .iter()
                .map(|name| (format!("{name}.jsonl"), 1))
                .collect()
        };
        assert_eq!(
            opened(&f, &logs, &["zork"]),
            once(&["zork-one", "zork-two"])
        );
        assert_eq!(
            opened(&f, &logs, &[]),
            once(&["myst", "zork-one", "zork-two"])
        );
    }
}

/// Only a release build's time means anything, so it's run by hand:
/// `cargo test --profile release-fast -p wineo-cli --test integration
/// list::a_thousand -- --ignored --nocapture`.
#[test]
#[ignore = "measures a release build"]
fn a_thousand_games_with_long_histories_list_in_half_a_second() {
    let f = Fixture::new();
    let log: String = (0..1000)
        .map(|n| {
            let start = Timestamp::from_second(1_600_000_000 + n * 86_400).unwrap();
            session(&start.to_string(), 3600)
        })
        .collect();
    for number in 0..1000 {
        let name = format!("game-{number:04}");
        write(
            &f,
            &name,
            &format!("kind = \"native\"\ntitle = \"Game {number}\"\ntags = [\"game\"]\n"),
        );
        f.write_stats_log(&name, &log);
    }
    // The best of a few, so something else the machine does isn't measured.
    let best = (0..5)
        .map(|_| {
            let start = std::time::Instant::now();
            let out = list(&f, &["--sort", "playtime"]);
            let took = start.elapsed();
            assert_success(&out);
            assert_eq!(stdout(&out).lines().count(), 1000);
            took
        })
        .min()
        .unwrap();
    println!("1,000 games with 1,000 sessions each: {best:?}");
    assert!(best.as_millis() < 500, "{best:?}");
}
