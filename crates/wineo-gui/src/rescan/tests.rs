use std::fs;

use iced::futures::StreamExt;
use wineo_core::runtime::State;
use wineo_core::trash::{self, PendingEntry};

use super::*;
use crate::App;
use crate::library::load_library;
use crate::sidebar::Section;
use crate::tests::card;

fn fixture() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    (root, App::boot(paths).0)
}

fn native(paths: &Paths, name: &str) {
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, "schema_version = 1\nkind = 'native'\n").unwrap();
}

fn library(paths: &Paths) -> Result<Vec<Card>, Saying> {
    load_library(paths).map_err(|error| Saying::top_of(&error))
}

/// The app after its first library and badge loads.
fn shown(names: &[&str]) -> (tempfile::TempDir, App) {
    let (root, mut app) = fixture();
    for name in names {
        native(&app.paths, name);
    }
    let _ = app.update(Message::Loaded(library(&app.paths)));
    let _ = app.update(Message::TrashBadgeLoaded(TrashBadge::read(&app.paths)));
    (root, app)
}

fn rescan(app: &App, trash_page: bool) -> Scan {
    read(&app.paths, &app.shown, trash_page, app.art_page.as_deref())
}

fn now() -> jiff::Timestamp {
    jiff::Timestamp::now()
}

fn names(app: &App) -> Vec<&str> {
    app.cards.iter().map(|card| card.name.as_str()).collect()
}

#[test]
fn nothing_is_reported_before_the_first_load_is_shown() {
    let (_root, app) = fixture();
    native(&app.paths, "game");
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
    assert!(app.shown.changes(rescan(&app, true), now()).is_none());
}

#[test]
fn an_unchanged_rescan_reports_nothing_and_a_change_is_applied() {
    let (_root, mut app) = shown(&["game", "old"]);
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
    trash::remove(&app.paths, "old", false).unwrap();
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert!(scan.library.is_some());
    assert!(matches!(scan.trash, Some(Trash::Badge(_))));
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    assert_eq!(names(&app), ["game"]);
    assert_eq!(app.trash_badge.count, Some(1));
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn only_the_changed_part_is_reported() {
    let (_root, app) = shown(&["game"]);
    native(&app.paths, "new");
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert!(scan.library.is_some());
    assert!(scan.trash.is_none());
}

#[test]
fn every_card_field_counts_as_a_change() {
    let watch = Watch::default();
    let base = card("game", State::Inactive, 0);
    watch.show_library(Ok(vec![base.clone()]));
    let scan = |cards: Vec<Card>| Scan {
        library: Some(Ok(cards)),
        ..Scan::default()
    };
    assert!(watch.changes(scan(vec![base.clone()]), now()).is_none());
    let mut running = base.clone();
    running.state = State::Running;
    let mut hook = base.clone();
    hook.busy_holder = Some(wineo_core::operation::Operation::Hook(
        wineo_core::hooks::Phase::After,
    ));
    let mut art = base.clone();
    art.art = Some(crate::tests::art_file("/tmp/grid.png", 20));
    let mut renamed = base.clone();
    renamed.display_title = "Game".into();
    for changed in [running, hook, art, renamed] {
        assert!(watch.changes(scan(vec![changed]), now()).is_some());
    }
    assert!(
        watch
            .changes(
                Scan {
                    library: Some(Err("unreadable".into())),
                    ..Scan::default()
                },
                now(),
            )
            .is_some()
    );
}

#[test]
fn a_shown_error_is_replaced_once_the_library_reads_again() {
    let (_root, mut app) = shown(&["game"]);
    let _ = app.update(Message::Loaded(Err("broken".into())));
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    assert!(app.error.is_none());
}

#[test]
fn the_trash_page_compares_its_entries_and_their_age_labels() {
    let (_root, mut app) = shown(&["a", "b"]);
    trash::remove(&app.paths, "a", false).unwrap();
    let _ = app.update(Message::Section(Section::Trash));
    let snapshot = crate::trash_work::read(&app.paths);
    let _ = app.update(Message::Trash(crate::trash_page::Event::Loaded(
        app.trash_generation,
        snapshot.clone(),
    )));
    let page = |snapshot: Result<Snapshot, wineo_core::text::Message>| Scan {
        trash: Some(Trash::Page(snapshot)),
        ..Scan::default()
    };
    let shown_at = now();
    assert!(
        app.shown
            .changes(page(snapshot.clone()), shown_at)
            .is_none()
    );
    let later = shown_at + jiff::SignedDuration::from_secs(120);
    assert!(app.shown.changes(page(snapshot.clone()), later).is_some());

    let pending = |ids: &[&str]| {
        let mut snapshot = snapshot.clone().unwrap();
        snapshot.pending = ids
            .iter()
            .map(|id| PendingEntry {
                id: (*id).into(),
                name: (*id).into(),
                finished: false,
                pruning: false,
            })
            .collect();
        Ok(snapshot)
    };
    app.shown.show_trash(pending(&["x", "y"]), shown_at);
    assert!(
        app.shown
            .changes(page(pending(&["y", "x"])), shown_at)
            .is_none()
    );
    assert!(app.shown.changes(page(pending(&["x"])), shown_at).is_some());

    trash::remove(&app.paths, "b", false).unwrap();
    let scan = app.shown.changes(rescan(&app, true), now()).unwrap();
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    let Some(Ok(snapshot)) = &app.trash_page.snapshot else {
        panic!("the page shows its snapshot");
    };
    assert_eq!(snapshot.entries.len(), 2);
    assert_eq!(app.trash_badge.count, Some(2));
}

#[test]
fn an_explicit_reload_in_flight_wins_and_the_change_is_not_lost() {
    let (_root, mut app) = shown(&["game"]);
    native(&app.paths, "new");
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    let _ = app.update(Message::Refresh);
    let generation = app.library_generation;
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    assert!(app.refreshing, "the explicit reload is still awaited");
    assert_eq!(app.library_generation, generation);
    assert_eq!(names(&app), ["game"]);
    // The dropped result still differs from the screen, so it comes again.
    assert!(app.shown.changes(rescan(&app, false), now()).is_some());
    let _ = app.update(Message::LibraryReloaded(generation, library(&app.paths)));
    assert_eq!(names(&app), ["game", "new"]);
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn unfocused_pauses_the_rescan_and_focus_reloads_at_once() {
    let (_root, mut app) = shown(&["game"]);
    assert!(app.focused, "focused until the window says otherwise");
    let _ = app.update(app.window_event(iced::window::Event::Focused));
    assert!(
        !app.refreshing && !app.trash_refreshing,
        "no reload without a change of focus"
    );
    let _ = app.update(app.window_event(iced::window::Event::Unfocused));
    assert!(!app.focused);
    assert!(!app.refreshing && !app.trash_refreshing);
    let _ = app.update(app.window_event(iced::window::Event::Focused));
    assert!(app.focused);
    assert!(app.refreshing && app.trash_refreshing);
}

#[test]
fn a_scan_read_before_an_explicit_reload_finished_is_dropped() {
    let (_root, mut app) = shown(&["game"]);
    let stale = rescan(&app, false);
    native(&app.paths, "new");
    let _ = app.update(Message::Refresh);
    let _ = app.update(Message::LibraryReloaded(
        app.library_generation,
        library(&app.paths),
    ));
    assert_eq!(names(&app), ["game", "new"]);
    let stale = app.shown.changes(stale, now()).unwrap();
    assert!(!app.refreshing);
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert_eq!(names(&app), ["game", "new"], "the newer reload stays");
    // A change after the dropped scan still arrives with the next one.
    native(&app.paths, "later");
    let next = app.shown.changes(rescan(&app, false), now()).unwrap();
    let _ = app.update(Message::Rescanned(Box::new(next)));
    assert_eq!(names(&app), ["game", "later", "new"]);
}

#[test]
fn any_explicit_reload_makes_earlier_scans_stale_when_it_starts() {
    let (_root, mut app) = shown(&["game"]);
    native(&app.paths, "new");
    let stale = app.shown.changes(rescan(&app, false), now()).unwrap();
    // Like an Art save, which reloads without marking `refreshing`.
    let _ = app.reload_library();
    assert!(!app.refreshing);
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert_eq!(names(&app), ["game"], "the scan predates the reload");

    let (_root, mut app) = shown(&["game", "old"]);
    trash::remove(&app.paths, "old", false).unwrap();
    let stale = app.shown.changes(rescan(&app, false), now()).unwrap();
    let _ = app.reload_badge();
    app.trash_refreshing = false;
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert_eq!(app.trash_badge.count, Some(0));
    let stale = app.shown.changes(rescan(&app, false), now()).unwrap();
    let _ = app.reload_trash_page();
    app.trash_refreshing = false;
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert_eq!(app.trash_badge.count, Some(0));
}

#[test]
fn only_one_scan_reads_at_a_time_and_a_busy_tick_skips() {
    let (_root, app) = shown(&["game"]);
    let guard = app.shown.begin_scan().unwrap();
    assert!(app.shown.begin_scan().is_none());
    let rescan = Rescan {
        paths: app.paths.clone(),
        watch: app.shown.clone(),
        trash_page: false,
        art_page: None,
    };
    paused(async {
        let mut stream = Box::pin(stream(&rescan));
        native(&app.paths, "new");
        let skipped = tokio::time::timeout(INTERVAL * 3, stream.next()).await;
        assert!(skipped.is_err(), "ticks skip while another read runs");
        // The read finishing elsewhere, as a dropped stream's would.
        std::thread::spawn(move || drop(guard)).join().unwrap();
        let message = tokio::time::timeout(INTERVAL * 2, stream.next())
            .await
            .expect("the next tick scans again")
            .unwrap();
        assert!(matches!(message, Message::Rescanned(_)));
    });
    assert!(app.shown.begin_scan().is_some(), "released after the read");
}

fn art_app() -> (tempfile::TempDir, App) {
    let (root, mut app) = fixture();
    wineo_core::environment::Environment::create_native(
        &app.paths,
        &wineo_core::config::GlobalConfig::default(),
        "game",
        None,
        false,
        |_| {},
    )
    .unwrap();
    let _ = app.update(Message::Loaded(library(&app.paths)));
    let _ = app.update(Message::TrashBadgeLoaded(TrashBadge::read(&app.paths)));
    app.selected = Some("game".into());
    let _ = app.update(Message::OpenArt);
    assert_eq!(app.art_page.as_deref(), Some("game"));
    load_art(&mut app);
    (root, app)
}

/// Delivers the Art page's load, as its task would.
fn load_art(app: &mut App) {
    let page = &app.art_pages["game"];
    let event = art_page::Event::Loaded(
        page.load_sequence,
        art_page::load_snapshot(&app.paths, "game"),
    );
    let _ = app.update(Message::ArtPage("game".into(), page.generation, event));
}

#[test]
fn an_open_art_page_sees_icon_and_game_only_changes() {
    let (_root, mut app) = art_app();
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
    fs::create_dir_all(app.paths.art_dir("game")).unwrap();
    let icon = app.paths.art_dir("game").join("icon.png");
    let edits: [&dyn Fn(&App); 3] = [
        &|_| fs::write(&icon, b"one").unwrap(),
        &|_| fs::write(&icon, b"other").unwrap(),
        &|app| wineo_core::art::save_game(&app.paths, "game", 42).unwrap(),
    ];
    for edit in edits {
        edit(&app);
        let changed = app.shown.changes(rescan(&app, false), now()).unwrap();
        assert!(changed.library.is_none(), "only the Art page changed");
        assert!(changed.art.is_some());
        let sequence = app.art_pages["game"].load_sequence;
        let _ = app.update(Message::Rescanned(Box::new(changed)));
        assert_ne!(app.art_pages["game"].load_sequence, sequence, "it reloads");
        load_art(&mut app);
        assert!(app.shown.changes(rescan(&app, false), now()).is_none());
    }
}

/// `art_app` for an environment from before ids, whose page holds the
/// config's fingerprint.
fn legacy_art_app() -> (tempfile::TempDir, App) {
    let (root, mut app) = fixture();
    native(&app.paths, "game");
    let _ = app.update(Message::Loaded(library(&app.paths)));
    let _ = app.update(Message::TrashBadgeLoaded(TrashBadge::read(&app.paths)));
    app.selected = Some("game".into());
    let _ = app.update(Message::OpenArt);
    assert_eq!(app.art_page.as_deref(), Some("game"));
    load_art(&mut app);
    (root, app)
}

/// Applies a rescan, checking it doesn't reload the open Art page, then
/// lets the page check its identity again, as its next event does.
fn rescan_without_an_art_reload(app: &mut App) {
    if let Some(changed) = app.shown.changes(rescan(app, false), now()) {
        assert!(changed.art.is_none(), "the Art page would reload");
        let _ = app.update(Message::Rescanned(Box::new(changed)));
    }
    let _ = app.update(Message::Loaded(library(&app.paths)));
    load_art(app);
}

/// Saves the config through a new file, as every edit does.
fn edit_config(paths: &Paths) {
    let config = paths.environment_config("game");
    let text = fs::read_to_string(&config).unwrap();
    let staged = config.with_extension("saving");
    fs::write(&staged, format!("# edited\n{text}")).unwrap();
    fs::rename(&staged, &config).unwrap();
}

#[test]
fn an_art_page_holding_an_id_stays_open_across_a_config_edit() {
    let (_root, mut app) = art_app();
    let held = app.art_pages["game"].identity;
    assert!(held.id().is_some());
    edit_config(&app.paths);
    rescan_without_an_art_reload(&mut app);
    assert_eq!(app.art_page.as_deref(), Some("game"));
    assert_eq!(app.art_pages["game"].identity, held);
}

#[test]
fn a_page_holding_a_fingerprint_stays_when_another_process_gives_its_environment_an_id() {
    let (_root, mut app) = legacy_art_app();
    let held = app.art_pages["game"].identity;
    assert_eq!(held.id(), None);
    let minted = art_page::EnvironmentIdentity::acquire(&app.paths, "game")
        .unwrap()
        .unwrap();
    assert!(minted.id().is_some());
    rescan_without_an_art_reload(&mut app);
    assert_eq!(app.art_page.as_deref(), Some("game"));
    assert_eq!(app.art_pages["game"].identity, held);
}

#[test]
fn an_old_environments_art_page_never_writes_the_library() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    // A legacy entry, which a mint would add an id to.
    fs::write(
        app.paths.library_file(),
        "schema_version = 1\n[environments.game]\nfavorite = true\n",
    )
    .unwrap();
    let before = fs::read(app.paths.library_file()).unwrap();
    let _ = app.update(Message::Loaded(library(&app.paths)));
    app.selected = Some("game".into());
    let _ = app.update(Message::OpenArt);
    assert_eq!(app.art_page.as_deref(), Some("game"));
    load_art(&mut app);
    rescan_without_an_art_reload(&mut app);
    assert_eq!(app.art_pages["game"].identity.id(), None);
    assert_eq!(fs::read(app.paths.library_file()).unwrap(), before);
}

#[test]
fn a_recreated_environment_closes_its_art_page() {
    let (_root, mut app) = art_app();
    wineo_core::test_support::replace_environment(&app.paths, "game").unwrap();
    let changed = app.shown.changes(rescan(&app, false), now()).unwrap();
    let _ = app.update(Message::Rescanned(Box::new(changed)));
    assert!(app.art_page.is_none());
}

#[test]
fn input_counts_as_focus_when_no_focused_event_comes() {
    use iced::window::Event::{Focused, Unfocused};
    let press = || iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left));
    let key = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
        modified_key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
        physical_key: iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        ),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    let moved = iced::Event::Mouse(iced::mouse::Event::CursorMoved {
        position: iced::Point::ORIGIN,
    });
    assert!(
        crate::window_or_press(moved, iced::window::Id::unique()).is_none(),
        "only presses count"
    );
    assert!(matches!(
        crate::window_or_press(key, iced::window::Id::unique()),
        Some(Message::Pressed)
    ));
    // Events reach update in the order they happened, through one mapping.
    let run = |events: Vec<iced::Event>| {
        let (_root, mut app) = shown(&["game"]);
        for event in events {
            let message = crate::window_or_press(event, app.main_window.unwrap()).unwrap();
            let _ = app.update(message);
        }
        (app.focused, app.refreshing && app.trash_refreshing)
    };
    let window = iced::Event::Window;
    assert_eq!(
        run(vec![window(Focused), window(Unfocused), press()]),
        (true, true),
        "a press after losing focus counts as focus"
    );
    assert_eq!(
        run(vec![window(Focused), press(), window(Unfocused)]),
        (false, false),
        "a press before losing focus doesn't"
    );
}

fn paused<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
fn the_stream_stays_silent_until_something_changes() {
    let (_root, app) = shown(&["game"]);
    let rescan = Rescan {
        paths: app.paths.clone(),
        watch: app.shown.clone(),
        trash_page: false,
        art_page: None,
    };
    paused(async {
        let mut stream = Box::pin(stream(&rescan));
        let quiet = tokio::time::timeout(INTERVAL * 5, stream.next()).await;
        assert!(quiet.is_err(), "unchanged rescans send nothing");
        native(&app.paths, "new");
        let message = tokio::time::timeout(INTERVAL * 2, stream.next())
            .await
            .expect("a change arrives within one interval")
            .unwrap();
        let Message::Rescanned(scan) = message else {
            panic!("unexpected message");
        };
        assert!(scan.library.is_some() && scan.trash.is_none());
    });
}

#[test]
fn every_sort_field_counts_as_a_change() {
    use wineo_core::source::{Facts, Source};

    let watch = Watch::default();
    let base = card("game", State::Inactive, 0);
    watch.show_library(Ok(vec![base.clone()]));
    let scan = |cards: Vec<Card>| Scan {
        library: Some(Ok(cards)),
        ..Scan::default()
    };
    assert!(watch.changes(scan(vec![base.clone()]), now()).is_none());
    let when: jiff::Timestamp = "2026-10-01T12:00:00Z".parse().unwrap();
    let changes: [fn(&mut Card, jiff::Timestamp); 7] = [
        |card, _| card.seconds = 60,
        |card, _| card.playtime_unknown = true,
        |card, when| card.last_played_at = Some(when),
        |card, when| card.added = Some(when),
        |card, _| card.favorite = true,
        |card, _| card.hidden = true,
        |card, _| {
            card.source = Source::new(Facts {
                native: true,
                ..Facts::default()
            })
        },
    ];
    for change in changes {
        let mut changed = base.clone();
        change(&mut changed, when);
        assert!(watch.changes(scan(vec![changed]), now()).is_some());
    }
}

fn write_library(app: &App, text: &str) {
    let path = app.paths.library_file();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_library_problem_appearing_and_clearing_is_reported() {
    let (_root, mut app) = shown(&["game"]);
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());

    write_library(&app, "[environments.game\n");
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    // The cards read the same with the file unusable.
    assert!(scan.library.is_none());
    assert!(matches!(scan.problem, Some(Some(_))));
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    assert!(app.library_problem.is_some());
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());

    write_library(&app, "[environments.game]\nfavorite = true\n");
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert_eq!(scan.problem, Some(None));
    assert!(scan.library.is_some());
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    assert_eq!(app.library_problem, None);
    assert!(app.cards[0].favorite);
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn a_problem_waits_for_the_first_load_to_be_shown() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    write_library(&app, "[environments.game\n");
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
    let _ = app.update(Message::Loaded(library(&app.paths)));
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert!(scan.library.is_none());
    assert!(matches!(scan.problem, Some(Some(_))));
}

#[test]
fn a_problem_read_before_a_reload_started_is_dropped() {
    let (_root, app) = shown(&["game"]);
    write_library(&app, "[environments.game\n");
    let scan = rescan(&app, false);
    app.shown.reloading_library();
    let scan = app.shown.current(scan);
    assert!(scan.library.is_none());
    assert!(scan.problem.is_none());
}

#[test]
fn a_library_toml_change_reaches_the_cards_once() {
    let (_root, mut app) = shown(&["game", "other"]);
    write_library(
        &app,
        "[environments.game]\nfavorite = true\n[environments.other]\nhidden = true\n",
    );
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert_eq!(scan.problem, None);
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    let card = |name: &str| app.cards.iter().find(|card| card.name == name).unwrap();
    assert!(card("game").favorite && !card("game").hidden);
    assert!(card("other").hidden && !card("other").favorite);
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn the_caches_survive_a_subscription_restart() {
    use wineo_core::stats::{self, End, Session};

    let (_root, app) = shown(&["game"]);
    write_library(&app, "[environments.game]\nfavorite = true\n");
    let ended = jiff::Timestamp::now();
    stats::append(
        &app.paths.stats_log("game"),
        &Session::new(
            "game".into(),
            ended - jiff::SignedDuration::from_secs(60),
            ended,
            End::Exited,
        ),
    )
    .unwrap();
    let counts = || {
        let caches = app.shown.0.caches.lock().unwrap();
        (caches.scans, caches.library.reads(), caches.stats.parses())
    };
    let run = |trash_page: bool, art_page: Option<&str>| {
        let rescan = Rescan {
            paths: app.paths.clone(),
            watch: app.shown.clone(),
            trash_page,
            art_page: art_page.map(str::to_owned),
        };
        paused(async {
            let mut stream = Box::pin(stream(&rescan));
            let _ = tokio::time::timeout(INTERVAL * 3, stream.next()).await;
        });
    };
    run(false, None);
    let (scans, reads, parses) = counts();
    assert!(scans > 0);
    assert_eq!((reads, parses), (1, 1));
    // Opening the trash page, then an Art page, restarts the subscription.
    run(true, None);
    run(false, Some("game"));
    let (after, reads, parses) = counts();
    assert!(after > scans, "the restarted streams scanned");
    assert_eq!((reads, parses), (1, 1), "nothing unchanged was read again");
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_rescan_parses_appinfo_once_and_sees_it_change() {
    use wineo_core::source::Platform;
    use wineo_core::steam::appinfo_fixture::{build, game};

    let (root, mut app) = shown(&[]);
    let steam = root.path().join(".local/share/Steam");
    fs::create_dir_all(steam.join("steamapps")).unwrap();
    fs::create_dir_all(steam.join("appcache")).unwrap();
    fs::write(
        steam.join("steamapps/appmanifest_5.acf"),
        r#""AppState" { "appid" "5" "name" "G" "installdir" "G" "StateFlags" "4" }"#,
    )
    .unwrap();
    fs::create_dir_all(app.paths.environments_dir()).unwrap();
    fs::write(
        app.paths.environment_config("steamy"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '5'\n",
    )
    .unwrap();
    let appinfo = steam.join("appcache/appinfo.vdf");
    fs::write(&appinfo, build(&[game(5, Some("windows,linux"))])).unwrap();
    let reads = |app: &App| app.shown.0.caches.lock().unwrap().appinfo.reads();
    let platform = |scan: &Scan| {
        let cards = scan.library.as_ref().unwrap().as_ref().unwrap();
        cards
            .iter()
            .find(|card| card.name == "steamy")
            .unwrap()
            .source
            .platform
    };

    let scan = rescan(&app, false);
    assert_eq!(platform(&scan), Some(Platform::Native));
    let scan = app.shown.changes(scan, now()).unwrap();
    let _ = app.update(Message::Rescanned(Box::new(scan)));
    assert_eq!(platform(&rescan(&app, false)), Some(Platform::Native));
    assert_eq!(reads(&app), 1, "an unchanged file isn't parsed again");

    fs::write(&appinfo, build(&[game(5, Some("windows"))])).unwrap();
    let scan = rescan(&app, false);
    assert_eq!(platform(&scan), Some(Platform::Windows));
    assert!(
        app.shown
            .changes(scan, now())
            .is_some_and(|scan| scan.library.is_some())
    );
    assert_eq!(reads(&app), 2);
}

fn steam_game(root: &tempfile::TempDir, id: &str) {
    let steamapps = root.path().join(".local/share/Steam/steamapps");
    fs::create_dir_all(&steamapps).unwrap();
    fs::write(
        steamapps.join(format!("appmanifest_{id}.acf")),
        format!(r#""AppState" {{ "appid" "{id}" "name" "Game {id}" "StateFlags" "4" }}"#),
    )
    .unwrap();
}

fn pending(scan: &Scan) -> Vec<&str> {
    scan.discovery
        .iter()
        .flat_map(|discovery| &discovery.pending)
        .map(|game| game.app_id.as_str())
        .collect()
}

/// The app with one native card and Steam already baselined.
fn baselined() -> (tempfile::TempDir, App) {
    let (root, app) = shown(&["game"]);
    steam_game(&root, "1");
    let scan = rescan(&app, false);
    let proposed = &scan.discovery.as_ref().unwrap().proposed;
    saved::apply_changes(&app.paths, proposed).unwrap();
    app.shown.refresh_library(&app.paths);
    let settled = rescan(&app, false);
    app.shown.show_discovery(settled.discovery.unwrap());
    (root, app)
}

#[test]
fn a_new_install_with_identical_cards_reaches_the_app() {
    let (root, mut app) = baselined();
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());

    steam_game(&root, "2");
    let changes = app.shown.changes(rescan(&app, false), now()).unwrap();

    assert_eq!(pending(&changes), ["2"]);
    assert!(changes.library.is_none());
    let _ = app.update(Message::Rescanned(Box::new(changes)));
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn a_stale_discovery_is_dropped_by_revision() {
    let (root, app) = baselined();
    steam_game(&root, "2");
    let scan = rescan(&app, false);

    app.shown.reloading_library();

    assert_eq!(pending(&scan), ["2"]);
    assert!(app.shown.current(scan).discovery.is_none());
}

#[test]
fn a_stale_reload_doesnt_apply_its_discovery() {
    let (root, mut app) = baselined();
    steam_game(&root, "2");
    let discovery = rescan(&app, false).discovery.unwrap();
    let stale = app.library_generation;
    let _ = app.reload_library();

    let _ = app.update(Message::LibraryScanned(
        stale,
        Box::new(discovery.clone()),
        library(&app.paths),
        None,
    ));
    let changes = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert_eq!(pending(&changes), ["2"]);

    // The current reload's does apply, so the rescan has nothing to add.
    let _ = app.update(Message::LibraryScanned(
        app.library_generation,
        Box::new(discovery),
        library(&app.paths),
        None,
    ));
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn a_flow_coming_back_carries_its_discovery() {
    let (root, mut app) = baselined();
    steam_game(&root, "2");
    let discovery = rescan(&app, false).discovery.unwrap();

    let _ = app.update(Message::FlowRead(
        app.flow_generation.wrapping_add(1),
        crate::flow::Action::Choose,
        Box::new(discovery.clone()),
        library(&app.paths),
    ));
    assert!(app.shown.changes(rescan(&app, false), now()).is_some());

    let _ = app.update(Message::FlowRead(
        app.flow_generation,
        crate::flow::Action::Choose,
        Box::new(discovery),
        library(&app.paths),
    ));
    assert!(app.shown.changes(rescan(&app, false), now()).is_none());
}

#[test]
fn a_flow_coming_back_during_a_close_records_nothing() {
    for closing in [false, true] {
        let (root, mut app) = shown(&["game"]);
        steam_game(&root, "1");
        let discovery = rescan(&app, false).discovery.unwrap();
        assert!(!discovery.proposed.baseline.is_empty());

        app.closing = closing;
        let _ = app.update(Message::FlowRead(
            app.flow_generation,
            crate::flow::Action::Choose,
            Box::new(discovery),
            library(&app.paths),
        ));
        assert_eq!(app.steam_record.writing(), !closing, "closing: {closing}");
    }
}

#[test]
fn a_scan_never_writes_and_the_app_applies_what_it_proposed() {
    let (root, mut app) = shown(&["game"]);
    steam_game(&root, "1");

    let changes = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert!(!app.paths.library_file().exists());
    let proposed = changes.discovery.as_ref().unwrap().proposed.clone();
    assert_eq!(proposed.baseline, ["1"]);

    // Run by hand, since a test doesn't run the task.
    let _ = app.update(Message::Rescanned(Box::new(changes)));
    let before = app.shown.revisions();
    let result = crate::app_library::write_steam_record(&app.paths, &app.shown, &proposed);
    let _ = app.update(Message::SteamRecorded(result));

    assert!(wineo_core::library::load(&app.paths).steam.contains("1"));
    assert_ne!(
        app.shown.revisions(),
        before,
        "reads from before it are old"
    );
    let changes = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert!(changes.discovery.unwrap().proposed.is_empty());
}

#[test]
fn a_failed_write_stays_pending_retries_and_warns_once() {
    use std::os::unix::fs::PermissionsExt;

    let (root, mut app) = shown(&["game"]);
    steam_game(&root, "1");
    let scan = app.shown.changes(rescan(&app, false), now()).unwrap();
    let proposed = scan.discovery.as_ref().unwrap().proposed.clone();
    let _ = app.update(Message::Rescanned(Box::new(scan)));

    let dir = app.paths.library_file().parent().unwrap().to_owned();
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    let failed = crate::app_library::write_steam_record(&app.paths, &app.shown, &proposed);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(failed.is_err());

    let _ = app.update(Message::SteamRecorded(failed.clone()));
    let notice = app.feature_notice.take().expect("the failure shows");
    assert!(notice.0.contains("Steam game record"), "{}", notice.0);

    // The same discovery comes back, to try again, with nothing new to show.
    let retry = app.shown.changes(rescan(&app, false), now()).unwrap();
    assert_eq!(retry.discovery.as_ref().unwrap().proposed, proposed);
    assert!(retry.library.is_none());
    let _ = app.update(Message::Rescanned(Box::new(retry)));
    let _ = app.update(Message::SteamRecorded(failed));
    assert!(app.feature_notice.is_none(), "one failure, one notice");

    // A success rearms the warning, for a later failure.
    let _ = app.update(Message::SteamRecorded(Ok(())));
    let _ = app.update(Message::SteamRecorded(Err("again".to_owned().into())));
    assert!(app.feature_notice.is_some());
}

#[test]
fn an_unreadable_library_toml_stops_discovery() {
    let (root, app) = baselined();
    steam_game(&root, "2");
    write_library(&app, "not toml [");
    assert_eq!(rescan(&app, false).discovery, Some(Default::default()));
}
