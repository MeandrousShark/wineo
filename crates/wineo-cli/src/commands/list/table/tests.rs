use jiff::tz::TimeZone;
use wineo_core::config::Launcher;
use wineo_core::report::{KindReport, OverviewEnvironment};
use wineo_core::runtime::{RunMode, RunState, RunStatus, Status};
use wineo_core::source::{Facts, Source};

use super::*;

fn now() -> Timestamp {
    "2026-09-16T12:00:00Z".parse().unwrap()
}

fn ago(hours: i64) -> Timestamp {
    now() - SignedDuration::from_hours(hours)
}

fn game(name: &str, title: &str) -> Game {
    Game {
        environment: OverviewEnvironment {
            name: name.to_owned(),
            title: title.to_owned(),
            kind: Some(KindReport::Native),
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
            source: Some(Source::new(Facts {
                native: true,
                ..Facts::default()
            })),
        },
        seconds: Some(0),
        last_played: None,
        added: None,
        favorite: false,
    }
}

fn run(started_at: Timestamp, ended_at: Option<Timestamp>) -> RunState {
    let mut run = RunState::running(
        RunMode::Detached,
        "game".to_owned(),
        1,
        None,
        &Default::default(),
    );
    run.status = RunStatus::Failed;
    run.started_at = started_at;
    run.ended_at = ended_at;
    run
}

fn in_state(state: State, run: Option<RunState>) -> Game {
    let mut game = game("game", "Game");
    game.environment.status = Status {
        state,
        run,
        lost: false,
    };
    game.last_played = Some(ago(24 * 60));
    game
}

fn steam(state: &'static str, progress: Option<u8>) -> Game {
    let mut game = in_state(State::Inactive, None);
    game.environment.kind = Some(KindReport::Proxied {
        launcher: Launcher::Steam,
        app_id: "1".to_owned(),
        title: None,
        install: InstallReport {
            state,
            problem: None,
            progress,
        },
    });
    game
}

fn table(games: &[Game], favorites_first: bool) -> Table<'_> {
    Table::new(games, favorites_first, now(), &TimeZone::UTC)
}

fn shown(games: &[Game], width: Option<usize>, sort: SortKey) -> Vec<String> {
    table(games, false).shown(Terminal { width }, sort)
}

/// The Last played column of `game`, and what's counted beside it.
fn state_of(game: &Game) -> (String, String) {
    let games = [game.clone()];
    let table = table(&games, false);
    let line = table.piped().remove(0);
    let cell = line.rsplit("  ").next().unwrap().to_owned();
    let count = table.count(None);
    (cell, count.trim_start_matches("1 game").to_owned())
}

#[test]
fn each_state_takes_the_place_of_the_day_when_it_should() {
    for (game, cell, counted) in [
        (in_state(State::Inactive, None), "Jul 18", ""),
        (in_state(State::Exited, None), "Jul 18", ""),
        (in_state(State::Stopped, None), "Jul 18", ""),
        (
            in_state(State::Running, Some(run(ago(1), None))),
            "running, 1 h",
            ", 1 running",
        ),
        (
            in_state(State::Running, Some(run(now(), None))),
            "running, < 1 m",
            ", 1 running",
        ),
        (in_state(State::Running, None), "running", ", 1 running"),
        (
            in_state(State::SteamRunning, None),
            "running (started from Steam)",
            ", 1 running",
        ),
        (in_state(State::Starting, None), "starting", ", 1 starting"),
        // From its end, not its start.
        (
            in_state(State::Failed, Some(run(ago(40), Some(ago(24))))),
            "failed",
            ", 1 failed",
        ),
        (
            in_state(State::Failed, Some(run(ago(26), Some(ago(25))))),
            "Jul 18",
            "",
        ),
        (
            in_state(State::Failed, Some(run(ago(25), None))),
            "Jul 18",
            "",
        ),
        (
            in_state(State::Failed, Some(run(ago(1), None))),
            "failed",
            ", 1 failed",
        ),
        (steam("installed", None), "Jul 18", ""),
        (steam("updating", None), "updating", ", 1 updating"),
        (
            steam("not_installed", None),
            "not installed",
            ", 1 not installed",
        ),
        (
            steam("install_queued", None),
            "install queued",
            ", 1 install queued",
        ),
        (
            steam("installing", Some(42)),
            "installing 42%",
            ", 1 installing",
        ),
        (steam("installing", None), "installing", ", 1 installing"),
        (
            steam("uninstalling", None),
            "uninstalling",
            ", 1 uninstalling",
        ),
        (steam("unavailable", None), "unavailable", ", 1 unavailable"),
        (steam("unknown", None), "unknown", ", 1 unknown"),
    ] {
        let (shown, count) = state_of(&game);
        assert_eq!(shown, cell, "{:?}", game.environment);
        assert_eq!(count, counted, "{:?}", game.environment);
    }
}

#[test]
fn the_most_important_of_several_states_shows() {
    // A lost run is unresolved however long ago it was.
    let mut lost = in_state(State::Running, Some(run(ago(24 * 7), None)));
    lost.environment.status.lost = true;
    assert_eq!(state_of(&lost).0, "unresolved");
    lost.environment.unresolved = true;
    assert_eq!(
        state_of(&lost),
        ("unresolved".into(), ", 1 unresolved".into())
    );
    lost.environment.busy = Some(Operation::Snapshot);
    assert_eq!(
        state_of(&lost),
        (words::operation(Operation::Snapshot), ", 1 busy".into())
    );

    let mut game = steam("not_installed", None);
    game.environment.unresolved = true;
    assert_eq!(state_of(&game).0, "unresolved");
    // A run says more than the install does.
    let mut game = steam("updating", None);
    game.environment.status.state = State::SteamRunning;
    assert_eq!(state_of(&game).0, "running (started from Steam)");
}

#[test]
fn played_and_source_say_what_is_not_known() {
    let mut unreadable = game("broken", "broken");
    unreadable.seconds = None;
    unreadable.environment.source = None;
    let mut played = game("dusk", "Dusk");
    played.seconds = Some(3 * 3600 + 300);
    played.last_played = Some(now());
    let games = [unreadable, played, game("new", "New")];
    assert_eq!(
        table(&games, false).piped(),
        [
            "broken  broken  -       ?        -",
            "Dusk    dusk    Native  3 h 5 m  today",
            "New     new     Native  -        -",
        ]
    );
}

fn library() -> Vec<Game> {
    let mut long = game(
        "a-long-environment-name",
        "The Longest Title Anyone Ever Gave a Game: Definitive Edition",
    );
    long.seconds = Some(3600);
    long.last_played = Some(now());
    let mut wide = game("wide", &"\u{539f}\u{795e}".repeat(12));
    wide.seconds = Some(60);
    vec![long, wide, game("symbols", "*** !!! ***")]
}

#[test]
fn a_table_gives_up_only_what_it_must() {
    let games = library();
    let header = |width| shown(&games, Some(width), SortKey::Name).remove(0);
    let columns = |width| header(width).split_whitespace().count();
    // `Last played` is two words.
    for (width, words) in [
        (200, 6),
        (100, 6),
        (80, 6),
        (62, 5),
        (60, 4),
        (50, 2),
        (30, 2),
    ] {
        assert_eq!(columns(width), words, "{width}: {}", header(width));
    }
    for width in [200, 100, 80, 62, 60, 50, 41] {
        for line in shown(&games, Some(width), SortKey::Name) {
            assert!(text::width(&line) <= width, "{width}: {line}");
        }
    }
    // Names are never cut, so this one is as wide as it has to be.
    for line in shown(&games, Some(30), SortKey::Name).iter().skip(1) {
        assert!(text::width(line) <= 16 + 2 + 23, "{line}");
    }
    assert_eq!(
        shown(&games, Some(80), SortKey::Name),
        [
            "Title                       Name                     Source  Played  Last played",
            "The Longest Title Anyon...  a-long-environment-name  Native  1 h     today",
            "\u{539f}\u{795e}\u{539f}\u{795e}\u{539f}\u{795e}\u{539f}\u{795e}\u{539f}\u{795e}\u{539f}...   wide                     Native  1 m     -",
            "*** !!! ***                 symbols                  Native  -       -",
        ]
    );
    assert_eq!(
        shown(&games, Some(30), SortKey::Name),
        [
            "Title             Name",
            "The Longest T...  a-long-environment-name",
            "\u{539f}\u{795e}\u{539f}\u{795e}\u{539f}\u{795e}...   wide",
            "*** !!! ***       symbols",
        ]
    );
}

#[test]
fn a_dropped_column_gives_its_room_back_to_titles() {
    let games = library();
    let widest = |width| {
        let lines = shown(&games, Some(width), SortKey::Name);
        lines[0].find("Name").unwrap() - GAP.len()
    };
    let full = (30..120)
        .find(|width| shown(&games, Some(*width), SortKey::Name)[0].contains("Source"))
        .unwrap();
    assert_eq!(widest(full), TITLE_MIN);
    assert_eq!(widest(full - 1), TITLE_MIN + "Native".len() + GAP.len() - 1);
}

#[test]
fn a_day_from_another_year_keeps_the_columns_in_line_in_every_language() {
    let mut games = library();
    // The longest form a day takes.
    games[0].last_played = Some("2024-09-28T12:00:00Z".parse().unwrap());
    games[1].last_played = Some(ago(24 * 60));
    let tags = wineo_l10n::listed()
        .map(|language| language.tag)
        .chain(["en-x-pseudo"]);
    for tag in tags {
        wineo_l10n::with_language(tag, || {
            let old = day_label_with_year(now(), games[0].last_played.unwrap(), &TimeZone::UTC);
            assert!(old.contains("2024"), "{tag}: {old}");
            for width in [200, 100, 80, 62] {
                let lines = shown(&games, Some(width), SortKey::LastPlayed);
                for line in &lines {
                    assert!(text::width(line) <= width, "{tag} {width}: {line}");
                }
                // The column starts at one place in the header and each row.
                let start = |line: &str, cell: &str| {
                    let before = line.strip_suffix(cell);
                    text::width(before.unwrap_or_else(|| panic!("{tag} {width}: {line}")))
                };
                let column = start(&lines[0], &tr!("list-column-last-played"));
                assert_eq!(start(&lines[1], &old), column, "{tag} {width}");
                assert_eq!(start(&lines[3], NOTHING), column, "{tag} {width}");
            }
        });
    }
}

#[test]
fn a_terminal_without_a_width_gets_everything() {
    let games = library();
    let lines = shown(&games, None, SortKey::Name);
    assert!(
        lines[1].starts_with("The Longest Title Anyone Ever Gave a Game: Definitive Edition  ")
    );
    assert!(lines[0].ends_with("Last played"));
}

#[test]
fn the_column_it_is_sorted_by_and_a_state_stay() {
    let mut games = library();
    for (sort, words) in [
        (SortKey::Source, "Title Name Source"),
        (SortKey::Playtime, "Title Name Played"),
        (SortKey::LastPlayed, "Title Name Last played"),
        (SortKey::Name, "Title Name"),
        (SortKey::Added, "Title Name"),
        (SortKey::Tags, "Title Name"),
    ] {
        let header = shown(&games, Some(30), sort).remove(0);
        let header: Vec<_> = header.split_whitespace().collect();
        assert_eq!(header.join(" "), words, "{sort:?}");
    }
    games[2].environment.unresolved = true;
    let lines = shown(&games, Some(30), SortKey::Playtime);
    let header: Vec<_> = lines[0].split_whitespace().collect();
    assert_eq!(header.join(" "), "Title Name Played Last played");
    assert!(lines[3].ends_with("unresolved"), "{lines:?}");
}

#[test]
fn an_empty_line_parts_favorites_from_the_rest_in_a_terminal() {
    let mut games = library();
    let terminal = Terminal { width: None };
    let blank = |games: &[Game], favorites_first| {
        let lines = table(games, favorites_first).shown(terminal, SortKey::Name);
        let blank = lines.iter().position(String::is_empty);
        assert!(lines.iter().filter(|line| line.is_empty()).count() <= 1);
        blank
    };
    assert_eq!(blank(&games, true), None);
    games[0].favorite = true;
    assert_eq!(blank(&games, true), Some(2));
    assert_eq!(blank(&games, false), None);
    let piped = table(&games, true).piped();
    assert_eq!(piped.len(), 3);
    assert!(piped.iter().all(|line| !line.is_empty()));
    for game in &mut games {
        game.favorite = true;
    }
    assert_eq!(blank(&games, true), None);
}

#[test]
fn the_last_line_counts_games_and_only_the_states_they_have() {
    let games = [
        in_state(State::Inactive, None),
        in_state(State::Running, Some(run(ago(1), None))),
        in_state(State::SteamRunning, None),
        steam("not_installed", None),
        steam("installing", Some(1)),
        steam("installing", Some(90)),
    ];
    assert_eq!(
        table(&games, false).count(None),
        "6 games, 2 running, 2 installing, 1 not installed"
    );
    assert_eq!(table(&games[..1], false).count(None), "1 game");
    assert_eq!(table(&games[..1], false).count(Some(118)), "1 of 118 games");
    assert_eq!(table(&games[..1], false).count(Some(1)), "1 of 1 game");
}

#[test]
fn big_counts_are_grouped() {
    let games = vec![in_state(State::SteamRunning, None); 1_234];
    assert_eq!(
        table(&games, false).count(None),
        "1,234 games, 1,234 running"
    );
    assert_eq!(
        table(&games, false).count(Some(5_678)),
        "1,234 of 5,678 games, 1,234 running"
    );
}
