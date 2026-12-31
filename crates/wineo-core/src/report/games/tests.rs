use std::ffi::OsString;
use std::fs;
use std::path::Path;

use super::*;
use crate::library::Entry;
use crate::paths::Paths;
use crate::report::{OverviewFilter, overview_from_snapshot};
use crate::runtime::{RunMode, RunState, Runtime, State, Status};
use crate::source::{Integration, Platform, Store};

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(1_700_000_000 + seconds).unwrap()
}

fn game(name: &str, title: &str) -> Game {
    Game {
        environment: OverviewEnvironment {
            name: name.to_owned(),
            title: title.to_owned(),
            kind: None,
            status: Status {
                state: State::Inactive,
                run: None,
                lost: false,
            },
            busy: None,
            unresolved: false,
            tags: Vec::new(),
            hooks: None,
            emulation: None,
            progress: None,
            store_id: None,
            source: None,
        },
        seconds: Some(0),
        last_played: None,
        added: None,
        favorite: false,
    }
}

/// `games` in `order`, by name.
fn sorted(games: &[Game], key: Option<SortKey>, reverse: bool, favorites_first: bool) -> String {
    let mut games = games.to_vec();
    let order = Order {
        key,
        reverse,
        favorites_first,
    };
    sort(&mut games, order, |source| {
        source.label().map(str::to_owned)
    });
    let names: Vec<_> = games.iter().map(|game| &*game.environment.name).collect();
    names.join(" ")
}

/// Titles go the other way from names, two games tie on everything, and one
/// has nothing known about it.
fn library() -> Vec<Game> {
    let mut first = game("a", "Zeta");
    first.seconds = Some(60);
    first.last_played = Some(at(10));
    first.added = Some(at(30));
    first.environment.source = Some(Source {
        store: Some(Store::Steam),
        platform: None,
        integration: Integration::Plain,
        native: false,
    });
    first.environment.tags = vec!["rpg".to_owned()];
    let mut second = game("b", "midway");
    second.seconds = Some(600);
    second.last_played = Some(at(5));
    second.added = Some(at(40));
    second.environment.source = Some(Source {
        store: None,
        platform: Some(Platform::Native),
        integration: Integration::Plain,
        native: true,
    });
    // In whatever order they were added, they sort alphabetically.
    second.environment.tags = vec!["zoo".to_owned(), "Action".to_owned()];
    let mut twin = second.clone();
    twin.environment.name = "c".to_owned();
    let mut unknown = game("d", "Alpha");
    unknown.seconds = None;
    let never = Game {
        added: Some(at(1)),
        ..game("e", "Beta")
    };
    vec![never, twin, unknown, second, first]
}

#[test]
fn every_key_sorts_both_ways_with_ties_by_name_and_unknown_last() {
    let games = library();
    for (key, starting, reversed) in [
        (None, "a b c d e", "e d c b a"),
        (Some(SortKey::Name), "d e b c a", "a b c e d"),
        (Some(SortKey::LastPlayed), "a b c e d", "e b c a d"),
        (Some(SortKey::Playtime), "b c a e d", "e a b c d"),
        (Some(SortKey::Added), "b c a e d", "e a b c d"),
        (Some(SortKey::Source), "b c a d e", "a b c d e"),
        (Some(SortKey::Tags), "b c a d e", "a b c d e"),
    ] {
        assert_eq!(sorted(&games, key, false, false), starting, "{key:?}");
        assert_eq!(sorted(&games, key, true, false), reversed, "{key:?}");
    }
}

#[test]
fn favorites_lead_whatever_the_order_and_each_part_turns_around() {
    let mut games = library();
    for game in &mut games {
        game.favorite = matches!(&*game.environment.name, "a" | "e");
    }
    for (key, starting, reversed) in [
        (None, "a e b c d", "e a d c b"),
        (Some(SortKey::Name), "e a d b c", "a e b c d"),
        (Some(SortKey::LastPlayed), "a e b c d", "e a b c d"),
        (Some(SortKey::Playtime), "a e b c d", "e a b c d"),
        (Some(SortKey::Added), "a e b c d", "e a b c d"),
        (Some(SortKey::Source), "a e b c d", "a e b c d"),
        (Some(SortKey::Tags), "a e b c d", "a e b c d"),
    ] {
        assert_eq!(sorted(&games, key, false, true), starting, "{key:?}");
        assert_eq!(sorted(&games, key, true, true), reversed, "{key:?}");
    }
    // All or none of them favorites is one part.
    for favorite in [true, false] {
        for game in &mut games {
            game.favorite = favorite;
        }
        assert_eq!(sorted(&games, None, false, true), "a b c d e");
    }
}

#[test]
fn a_shown_title_stays_on_one_line_with_single_spaces() {
    for (title, shown) in [
        ("Dusk", "Dusk"),
        ("Two\nlines", "Two lines"),
        ("Tab\tand  spaces ", "Tab and spaces"),
        ("\u{1b}[31mred", "[31mred"),
        ("Wide\u{3000}\u{a0}gap", "Wide gap"),
        ("***", "***"),
        ("", "game"),
        ("\n\t", "game"),
    ] {
        assert_eq!(shown_title(title, "game"), shown, "{title:?}");
    }
}

fn test_paths(root: &Path) -> Paths {
    let home = root.join("home");
    Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
        .unwrap()
}

fn write_native(paths: &Paths, names: &[&str]) {
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for name in names {
        fs::write(paths.environment_config(name), "kind = 'native'\n").unwrap();
    }
}

fn write_log(paths: &Paths, name: &str, sessions: &[(i64, i64)]) {
    let path = paths.stats_log(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let lines: String = sessions
        .iter()
        .map(|(start, seconds)| {
            let (start, end) = (at(*start), at(start + seconds));
            format!(
                "{{\"target\":\"game\",\"started_at\":\"{start}\",\"ended_at\":\"{end}\",\"seconds\":{seconds},\"end\":\"exited\"}}\n"
            )
        })
        .collect();
    fs::write(path, lines).unwrap();
}

fn read(paths: &Paths, library: &Library, now: Timestamp) -> (Vec<Game>, Vec<Message>) {
    let snapshot = RefreshSnapshot::read(paths).unwrap();
    let overview = overview_from_snapshot(&snapshot, OverviewFilter::default(), library);
    games(&snapshot, overview.environments, library, now)
}

#[test]
fn games_have_their_playtime_and_what_the_library_knows() {
    let root = tempfile::tempdir().unwrap();
    let paths = test_paths(root.path());
    write_native(&paths, &["broken-log", "never", "played"]);
    write_log(&paths, "played", &[(0, 100), (500, 50)]);
    // A folder where the log goes can't be read as one.
    fs::create_dir_all(paths.stats_log("broken-log")).unwrap();
    let mut library = Library::default();
    library.environments.insert(
        "played".to_owned(),
        Entry {
            favorite: true,
            added: Some(at(1)),
            ..Entry::default()
        },
    );

    let (games, warnings) = read(&paths, &library, at(1000));

    let known: Vec<_> = games
        .iter()
        .map(|game| {
            (
                &*game.environment.name,
                game.seconds,
                game.last_played,
                game.added,
                game.favorite,
            )
        })
        .collect();
    assert_eq!(
        known,
        [
            ("broken-log", None, None, None, false),
            ("never", Some(0), None, None, false),
            ("played", Some(150), Some(at(500)), Some(at(1)), true),
        ]
    );
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0].to_string().contains("broken-log"),
        "{}",
        warnings[0]
    );
}

#[test]
fn a_live_run_counts_until_its_session_is_logged() {
    let root = tempfile::tempdir().unwrap();
    let paths = test_paths(root.path());
    write_native(&paths, &["game"]);
    let runtime = Runtime::new(&paths, "game");
    let _lock = runtime.try_lock().unwrap().unwrap();
    let mut run = RunState::running(
        RunMode::Detached,
        "game".to_owned(),
        1,
        None,
        &Default::default(),
    );
    run.started_at = at(500);
    runtime.write_state(&run).unwrap();
    write_log(&paths, "game", &[(0, 100)]);
    let library = Library::default();
    let (games, _) = read(&paths, &library, at(530));
    assert_eq!(games[0].seconds, Some(130));
    assert_eq!(games[0].last_played, Some(at(500)));

    // It ended after its state was read and before its log was.
    write_log(&paths, "game", &[(0, 100), (500, 30)]);
    let (games, _) = read(&paths, &library, at(530));
    assert_eq!(games[0].seconds, Some(130));
}

#[test]
fn only_the_games_passed_have_their_files_read_and_once_each() {
    let root = tempfile::tempdir().unwrap();
    let paths = test_paths(root.path());
    let names: Vec<String> = (0..40).map(|number| format!("game-{number:02}")).collect();
    write_native(
        &paths,
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    for (number, name) in names.iter().enumerate() {
        write_log(&paths, name, &[(0, number as i64)]);
    }
    let library = Library::default();
    crate::read_log::clear();
    let snapshot = RefreshSnapshot::read(&paths).unwrap();
    let mut environments =
        overview_from_snapshot(&snapshot, OverviewFilter::default(), &library).environments;
    environments.retain(|environment| environment.name != "game-07");
    let (games, warnings) = games(&snapshot, environments, &library, at(0));
    assert!(warnings.is_empty());
    assert_eq!(crate::read_log::count("game-08.toml"), 1);
    // More than one thread's share, and each game still gets its own.
    assert_eq!(games.len(), 39);
    for game in games {
        let number: i64 = game.environment.name["game-".len()..].parse().unwrap();
        assert_eq!(game.seconds, Some(number));
    }
}
