use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use iced::Size;
use iced::advanced::widget::Id;
use iced::futures::StreamExt as _;
use iced::keyboard::key::Named;
use jiff::{SignedDuration, Timestamp};
use serde_json::json;
use wineo_core::details::{Store, load};
use wineo_core::runtime::State;
use wineo_core::text::Text;

use super::*;
use crate::layout_probe::{lay_out, relay_out, shown, texts};
use crate::library::load_library;
use crate::pad::Raw;
use crate::panel_buttons::tests::Window;
use crate::test_tasks::each_action;

#[allow(dead_code)] // Core's tests use the rest.
#[path = "../../../wineo-core/src/details/tests/server.rs"]
pub(crate) mod server;

use server::{Reply, Server};

const LANGUAGES: [&str; 5] = ["en-US", "en-GB", "en-x-pirate", "en-x-engwish", "en-x-bard"];

fn paths_at(root: &std::path::Path) -> Paths {
    Paths::from_lookup(|key| (key == "HOME").then(|| root.into())).unwrap()
}

/// A library of GOG games with these ids, on disk and on screen.
fn library(ids: &[&str]) -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let paths = paths_at(root.path());
    for id in ids {
        add(&paths, &format!("g{id}"), id);
    }
    let app = start(&paths);
    (root, app)
}

/// The app as it opens on what's on disk.
fn start(paths: &Paths) -> App {
    let mut app = App::boot(paths.clone()).0;
    read_again(&mut app);
    app
}

fn read_again(app: &mut App) {
    let cards = load_library(&app.paths).map_err(|error| Saying::top_of(&error));
    let _ = app.update(Message::Loaded(cards));
}

fn add(paths: &Paths, name: &str, id: &str) {
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let text = format!(
        "schema_version = 1\nrunner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\ngog_id = \"{id}\"\n"
    );
    fs::write(config, text).unwrap();
}

/// Applies `event` and everything it leads to.
fn send(app: &mut App, event: Event) {
    let mut waiting = vec![Message::Lookup(event)];
    while let Some(message) = waiting.pop() {
        let task = app.update(message);
        each_action(task, |action| {
            if let iced_runtime::Action::Output(message @ Message::Lookup(_)) = action {
                waiting.push(message);
            }
        });
    }
}

fn rescan(app: &mut App) {
    let scan = rescan::read(&app.paths, &app.shown, false, None);
    if let Some(changes) = app.shown.changes(scan, Timestamp::now()) {
        let _ = app.update(Message::Rescanned(Box::new(changes)));
    }
}

fn on_disk(app: &App) -> saved::Details {
    saved::load(&app.paths).details
}

fn answered(lookup: Option<bool>, strip_done: bool) -> saved::Details {
    saved::Details { lookup, strip_done }
}

fn count(tried: usize, total: usize) -> Progress {
    Progress { tried, total }
}

/// Whether the control `id` is on screen.
fn has(app: &App, id: &'static str) -> bool {
    bounds(app, id).is_some()
}

fn bounds(app: &App, id: &'static str) -> Option<iced::Rectangle> {
    let mut laid = lay_out(app.view(), app.window_size);
    let found = Arc::new(Mutex::new(None));
    let sink = found.clone();
    laid.run(Box::new(iced::advanced::widget::operation::map(
        crate::library_menu::bounds_of(id),
        move |bounds| *sink.lock().unwrap() = bounds,
    )));
    *found.lock().unwrap()
}

fn says(app: &App, words: &str) -> bool {
    texts(app.view(), app.window_size)
        .iter()
        .any(|text| text == words)
}

fn read_only(app: &App, mode: u32) {
    let dir = app.paths.library_file().parent().unwrap().to_owned();
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn the_question_waits_for_a_game_it_could_ask_about() {
    let (root, mut app) = library(&[]);
    assert!(!has(&app, YES_ID));
    add(&app.paths, "a", "1");
    read_again(&mut app);
    assert!(has(&app, YES_ID) && has(&app, NO_ID) && !has(&app, HIDE_ID));
    assert!(says(
        &app,
        "Look up descriptions, genres, and ratings for your games? This sends their store ids to \
         Steam, GOG, and ProtonDB, and gets a list of anti-cheat problems from GitHub."
    ));

    // Not before the library is read, and not when no answer could be saved.
    let first = App::boot(app.paths.clone()).0;
    assert!(!first.lookup_asks());
    fs::write(app.paths.library_file(), "[broken").unwrap();
    rescan(&mut app);
    assert!(!has(&app, YES_ID));

    // A damaged answer is none.
    fs::write(app.paths.library_file(), "[details]\nlookup = \"yes\"\n").unwrap();
    let app = start(&app.paths);
    assert!(has(&app, YES_ID));
    assert!(!app.lookup_runs());

    let portable = root.path().join("portable");
    let paths = Paths::select(
        |key| (key == "HOME").then(|| root.path().into()),
        Some(&portable),
    )
    .unwrap();
    add(&paths, "a", "1");
    fs::write(paths.library_file(), "[details]\nlookup = true\n").unwrap();
    let app = start(&paths);
    assert!(!app.lookup_runs() && !app.lookup_row_shown());
    fs::remove_file(paths.library_file()).unwrap();
    assert!(!start(&paths).lookup_row_shown());
}

#[test]
fn a_yes_turns_the_question_into_the_bar() {
    let (_root, mut app) = library(&["1", "2", "3"]);
    assert!(!app.lookup_runs());
    let _ = app.update(Message::Lookup(Event::Answer(true)));
    // Nothing is looked up before the answer is saved, and it's asked once.
    assert!(app.lookup.writing && !app.lookup_runs() && says(&app, "Look them up"));
    assert!(!has(&app, YES_ID) && !has(&app, NO_ID), "both wait for it");
    assert!(app.library_writes_pending());
    assert_eq!(app.update(Message::Lookup(Event::Answer(false))).units(), 0);
    app.lookup.writing = false;
    send(&mut app, Event::Answer(true));
    assert_eq!(on_disk(&app), answered(Some(true), false));
    assert!(app.lookup_runs() && !app.lookup.writing());
    assert!(!has(&app, YES_ID) && has(&app, HIDE_ID));
    assert!(says(&app, "0 of 3 games"));

    send(&mut app, Event::Counted(count(2, 4), Vec::new()));
    assert!(says(&app, "2 of 4 games"));
    // A source that waits leaves the bar where it is, and Settings says why.
    let waiting = Waiting {
        source: Source::Steam,
        why: Why::SlowDown,
        until: Timestamp::now(),
    };
    send(&mut app, Event::Counted(count(2, 4), vec![waiting]));
    assert!(says(&app, "2 of 4 games") && has(&app, HIDE_ID));
    assert_eq!(app.lookup_status().waiting, [waiting]);
    send(&mut app, Event::Counted(count(1, 1), Vec::new()));
    assert!(!has(&app, HIDE_ID));
    assert_eq!(on_disk(&app), answered(Some(true), true));

    // Finished, it stays away for new games, now and after a restart.
    send(&mut app, Event::Counted(count(1, 2), Vec::new()));
    assert!(!app.lookup_row_shown());
    let mut app = start(&app.paths);
    assert!(app.lookup_runs());
    send(&mut app, Event::Counted(count(1, 2), Vec::new()));
    assert!(!app.lookup_row_shown());
    assert_eq!(app.lookup_status().progress, Some(count(1, 2)));
}

#[test]
fn a_library_that_was_all_tried_gets_no_bar() {
    let (_root, mut app) = library(&["1"]);
    let id = StoreId::new(Store::Gog, "1").unwrap();
    save_copy(&app.paths, &id, 1);
    send(&mut app, Event::Answer(true));
    assert!(!app.lookup_row_shown());
    assert_eq!(on_disk(&app), answered(Some(true), true));
}

/// A file as core saves it, from `hours` ago.
fn save_copy(paths: &Paths, id: &StoreId, hours: i64) {
    use sha2::{Digest as _, Sha256};
    let then = Timestamp::now() - SignedDuration::from_hours(hours);
    let text = json!({
        "store": "gog",
        "id": id.as_str(),
        "language": "en",
        "copy": {"fetched": then, "record": {"summary": "An old one."}},
        "failures": 0,
        "ask_again": then + SignedDuration::from_hours(30 * 24),
    });
    let hash = Sha256::digest(id.as_str().as_bytes());
    let dir = paths.details_dir();
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("gog-{hash:x}.json")), text.to_string()).unwrap();
    assert!(load(paths, id, Language::English).is_some());
}

#[test]
fn a_no_is_kept_and_looks_nothing_up() {
    let (_root, mut app) = library(&["1"]);
    send(&mut app, Event::Answer(false));
    assert_eq!(on_disk(&app), answered(Some(false), false));
    assert!(!app.lookup_row_shown() && !app.lookup_runs());
    assert!(!start(&app.paths).lookup_row_shown());
}

#[test]
fn an_answer_that_cannot_be_saved_leaves_the_question() {
    let (_root, mut app) = library(&["1"]);
    fs::create_dir_all(app.paths.library_file().parent().unwrap()).unwrap();
    read_only(&app, 0o500);
    send(&mut app, Event::Answer(true));
    read_only(&app, 0o700);
    assert!(has(&app, YES_ID) && !app.lookup_runs() && !app.lookup.writing);
    let notice = app.feature_notice.take().expect("the failure shows");
    assert!(
        notice.0.contains("Couldn't save your answer"),
        "{}",
        notice.0
    );
    assert_eq!(on_disk(&app), answered(None, false));
}

#[test]
fn hide_lasts_and_a_failed_one_lasts_until_a_restart() {
    let (_root, mut app) = library(&["1", "2"]);
    send(&mut app, Event::Answer(true));
    read_only(&app, 0o500);
    send(&mut app, Event::Hide);
    read_only(&app, 0o700);
    assert!(!app.lookup_row_shown() && !app.library_writes_pending());
    send(&mut app, Event::Counted(count(1, 2), Vec::new()));
    assert!(!app.lookup_row_shown());
    assert!(app.lookup_runs(), "hiding it stops nothing");

    let mut app = start(&app.paths);
    send(&mut app, Event::Counted(count(1, 2), Vec::new()));
    assert!(has(&app, HIDE_ID));
    send(&mut app, Event::Hide);
    assert!(!app.lookup_row_shown());
    assert_eq!(on_disk(&app), answered(Some(true), true));
    let mut app = start(&app.paths);
    send(&mut app, Event::Counted(count(1, 2), Vec::new()));
    assert!(!app.lookup_row_shown());
}

#[test]
fn an_answer_from_another_window_counts_here() {
    let (_root, mut app) = library(&["1"]);
    saved::set_details_lookup(&app.paths, true).unwrap();
    rescan(&mut app);
    assert!(app.lookup_runs() && !has(&app, YES_ID));
    send(&mut app, Event::Counted(count(0, 1), Vec::new()));
    assert!(has(&app, HIDE_ID));
    saved::set_details_lookup(&app.paths, false).unwrap();
    rescan(&mut app);
    assert!(!app.lookup_runs() && !app.lookup_row_shown());
    assert_eq!(app.lookup_status(), Status::default());
    // The last words of work that was stopped say nothing.
    send(&mut app, Event::Counted(count(0, 1), Vec::new()));
    assert_eq!(app.lookup_status(), Status::default());

    // A scan from before an answer given here can't take it back.
    fs::remove_file(app.paths.library_file()).unwrap();
    let mut app = start(&app.paths);
    let stale = rescan::read(&app.paths, &app.shown, false, None);
    send(&mut app, Event::Answer(false));
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert_eq!(app.lookup.saved().lookup, Some(false));
}

#[test]
fn a_cache_that_cannot_be_written_stops_it_until_a_restart() {
    let (_root, mut app) = library(&["1", "2"]);
    send(&mut app, Event::Answer(true));
    let reason = CoreMessage::from(Text::plain("no room"));
    send(&mut app, Event::Stuck(reason.clone()));
    assert!(!app.lookup_runs() && !app.lookup_row_shown());
    assert_eq!(app.lookup_status().stuck, Some(reason));
    assert!(start(&app.paths).lookup_runs());
}

#[test]
fn work_nobody_listens_to_ends() {
    let desk = Desk::default();
    let running = desk.begin();
    let token = running.0.clone();
    assert!(!token.is_canceled());
    drop(running);
    assert!(token.is_canceled());
}

#[test]
fn leaving_ends_the_work() {
    let (_root, mut app) = library(&["1"]);
    send(&mut app, Event::Answer(true));
    let running = app.lookup.desk.begin();
    app.start_leaving();
    assert!(running.0.is_canceled() && !app.lookup_runs());
}

fn front(app: &App) -> Option<String> {
    app.lookup.desk.wants().front
}

/// Opens `name`'s panel as a click would.
fn open(app: &mut App, name: &str) {
    let _ = app.update(Message::OpenCard(name.into()));
    assert_eq!(app.panel_card().map(|card| card.name.as_str()), Some(name));
}

#[test]
fn walking_through_fifty_games_puts_only_the_ones_it_rests_on_first() {
    let mut clock = clock::Fake::start();
    let ids: Vec<String> = (10..60).map(|id| id.to_string()).collect();
    let (_root, mut app) = library(&ids.iter().map(String::as_str).collect::<Vec<_>>());
    let _ = app.update(Message::Lookup(Event::Answered(Ok((
        answered(Some(true), true),
        None,
    )))));
    let mut went_first = Vec::new();
    for id in &ids {
        open(&mut app, &format!("g{id}"));
        assert_eq!(front(&app), None, "{id}");
        let rests = id == "20" || id == "59";
        clock.advance(if rests { REST } else { REST / 2 });
        let generation = app.lookup.wake.generation();
        let _ = app.update(Message::Lookup(Event::Rested(generation)));
        went_first.extend(front(&app));
    }
    assert_eq!(went_first, ["g20", "g59"]);

    // Closing the panel, or anything over it, takes it back at once.
    let _ = app.update(Message::ClosePanel);
    assert_eq!(front(&app), None);
    open(&mut app, "g59");
    clock.advance(REST);
    let _ = app.update(Message::OverlayInput);
    assert_eq!(front(&app).as_deref(), Some("g59"));
    let _ = app.update(Message::OpenSettings);
    assert_eq!(front(&app), None);
}

#[test]
fn the_panel_goes_first_only_while_its_shown_and_lookup_is_on() {
    let mut clock = clock::Fake::start();
    let (_root, mut app) = library(&["1"]);
    open(&mut app, "g1");
    clock.advance(REST * 2);
    let _ = app.update(Message::OverlayInput);
    assert_eq!(front(&app), None);
    assert_eq!(app.lookup.wake.due(), None);
    send(&mut app, Event::Answer(true));
    clock.advance(REST);
    let _ = app.update(Message::OverlayInput);
    assert_eq!(front(&app).as_deref(), Some("g1"));
    // In the tray there's no panel to look at.
    app.main_window = None;
    let _ = app.update(Message::OverlayInput);
    assert_eq!(front(&app), None);
}

#[test]
fn another_id_or_a_new_game_has_the_library_looked_through_again() {
    let (_root, mut app) = library(&["1"]);
    send(&mut app, Event::Answer(true));
    assert!(!app.lookup.desk.take_look_again());
    read_again(&mut app);
    assert!(!app.lookup.desk.take_look_again(), "nothing changed");
    add(&app.paths, "g1", "2");
    read_again(&mut app);
    assert!(app.lookup.desk.take_look_again());
    add(&app.paths, "new", "3");
    read_again(&mut app);
    assert!(app.lookup.desk.take_look_again());
    fs::remove_file(app.paths.environment_config("new")).unwrap();
    read_again(&mut app);
    assert!(app.lookup.desk.take_look_again());
}

#[test]
fn another_number_for_a_game_has_the_library_looked_through_again() {
    let (_root, mut app) = library(&["1"]);
    send(&mut app, Event::Answer(true));
    for number in [Some("620"), Some("621"), None] {
        let number = number.and_then(saved::AppId::parse);
        saved::set_app_id_for(&app.paths, "g1", None, number).unwrap();
        read_again(&mut app);
        assert!(app.lookup.desk.take_look_again(), "{number:?}");
        read_again(&mut app);
        assert!(!app.lookup.desk.take_look_again(), "nothing changed");
    }
}

#[test]
fn news_about_the_open_game_is_read_at_once_and_other_news_isnt() {
    let (_root, mut app) = library(&["1", "2"]);
    send(&mut app, Event::Answer(true));
    open(&mut app, "g1");
    let id = |id| StoreId::new(Store::Gog, id).unwrap();
    let asks = |app: &mut App, found: StoreId| {
        let task = app.update(Message::Lookup(Event::Found(vec![found])));
        let mut reads = 0;
        each_action(task, |action| {
            if matches!(
                action,
                iced_runtime::Action::Output(Message::GameDetails(_))
            ) {
                reads += 1;
            }
        });
        reads
    };
    assert_eq!(asks(&mut app, id("2")), 0);
    assert_eq!(asks(&mut app, id("1")), 1);
    // The id changes while an answer for the old one is due, then goes.
    add(&app.paths, "g1", "9");
    read_again(&mut app);
    assert_eq!(asks(&mut app, id("1")), 0);
    assert_eq!(asks(&mut app, id("9")), 1);
    let config = app.paths.environment_config("g1");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace("gog_id = \"9\"\n", "")).unwrap();
    read_again(&mut app);
    assert_eq!(asks(&mut app, id("9")), 0);
}

fn steam_offer() -> wineo_core::steam::PendingGame {
    wineo_core::steam::PendingGame {
        app_id: "2".into(),
        title: "Hades".into(),
    }
}

#[test]
fn a_strip_coming_and_going_keeps_the_scroll_and_the_offers_focus() {
    use iced::advanced::widget::operation::{focusable, scrollable};
    let (_root, mut app) = library(&["1"]);
    let mut cards: Vec<Card> = (0..200)
        .map(|n| crate::tests::card(&format!("game-{n:03}"), State::Inactive, 0))
        .collect();
    cards[0].store_id = StoreId::new(Store::Gog, "1");
    let _ = app.update(Message::Loaded(Ok(cards)));
    app.steam_nudge.show(vec![steam_offer()]);
    let mut laid = lay_out(app.view(), app.window_size);
    laid.run(Box::new(scrollable::scroll_to::<()>(
        Id::new(crate::SCROLL_ID),
        scrollable::AbsoluteOffset {
            x: None,
            y: Some(700.0),
        },
    )));
    let import = Id::new(crate::steam_nudge::IMPORT_ID);
    laid.run(Box::new(focusable::focus::<()>(import.clone())));
    let before = laid.offsets();
    assert!(before.contains(&700.0), "{before:?}");
    let mut tree = laid.into_tree();
    for (details, progress) in [
        (answered(Some(true), false), Some(count(0, 2))),
        (answered(Some(true), true), None),
        (answered(None, false), None),
    ] {
        app.set_lookup(details);
        app.lookup.progress = progress;
        let mut laid = relay_out(app.view(), tree, app.window_size);
        assert_eq!(laid.offsets(), before, "{details:?}");
        assert_eq!(laid.focused(), std::slice::from_ref(&import), "{details:?}");
        tree = laid.into_tree();
    }
}

/// The window laid out, once the toolbar has said where Filters is and what
/// it folded.
fn settle(app: &mut App) {
    for _ in 0..3 {
        let redraw = iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ));
        let messages = lay_out(app.view(), app.window_size).event(&redraw);
        for message in messages {
            let _ = app.update(message);
        }
    }
}

#[test]
fn the_filter_tab_is_away_for_the_question_and_back_for_the_bar() {
    let (_root, mut app) = library(&["1"]);
    app.filters.tags.insert("rpg".into());
    let mut card = crate::tests::card("g1", State::Inactive, 0);
    card.store_id = StoreId::new(Store::Gog, "1");
    card.tags = vec!["rpg".into()];
    let _ = app.update(Message::Loaded(Ok(vec![card])));
    let clear = "library-filter-tab-clear";
    let mut has_shown = [false; 2];
    for tag in LANGUAGES {
        wineo_l10n::with_language(tag, || {
            for size in [
                Size::new(500.0, 300.0),
                Size::new(400.0, 300.0),
                Size::new(1000.0, 300.0),
                Size::new(1200.0, 800.0),
            ] {
                app.window_size = size;
                app.set_lookup(answered(None, false));
                settle(&mut app);
                assert!(app.filter_tab().is_none() && !has(&app, clear), "{size:?}");
                app.set_lookup(answered(Some(true), false));
                app.lookup.progress = Some(count(1999, 2000));
                settle(&mut app);
                let words = words(count(1999, 2000));
                check_strip(&app, &words, &[HIDE_ID], tag);
                // Filters is in More in a small window, and has no tab there.
                let folds = app.toolbar_folds;
                let is_folded = folds.contains(crate::toolbar_squeeze::Control::Filters);
                assert_eq!(app.filter_tab().is_none(), is_folded, "{tag} {size:?}");
                has_shown[usize::from(is_folded)] = true;
                assert_eq!(has(&app, clear), !is_folded, "{tag} {size:?}");
                let before = bounds(&app, HIDE_ID).unwrap();
                if let Some(tab) = app.filter_tab_bounds() {
                    let bar = strip_bounds(&app, &words);
                    assert_eq!(bar.y - (tab.y + tab.height), 3.0, "{tag} {size:?}");
                }
                // The bar stays put when the last filter goes.
                let tags = std::mem::take(&mut app.filters.tags);
                assert!(app.filter_tab().is_none());
                assert_eq!(bounds(&app, HIDE_ID), Some(before));
                app.filters.tags = tags;
            }
        });
    }
    assert_eq!(has_shown, [true; 2], "both were looked at");

    // Once it's over, the tab is as it was before any of this.
    app.set_lookup(answered(Some(true), true));
    assert!(app.filter_tab().is_some());
}

/// The bar's tinted box, which starts its padding above Hide or the words,
/// whichever is higher.
fn strip_bounds(app: &App, words: &str) -> iced::Rectangle {
    let (text, _) = crate::layout_probe::text_and_box(app.view(), app.window_size, words).unwrap();
    let hide = bounds(app, HIDE_ID).unwrap();
    let both = text.union(&hide);
    iced::Rectangle {
        y: both.y - 8.0,
        height: both.height + 16.0,
        ..both
    }
}

/// A window with Alpha's panel open and a game to ask about in it.
fn window() -> Window {
    let mut window = crate::panel_buttons::tests::window();
    for card in &mut window.app.cards {
        card.store_id = StoreId::new(Store::Gog, &card.name);
    }
    // On disk too, or a yes would find nothing to look up.
    add(&window.app.paths, "on-disk", "1");
    assert!(window.app.lookup_asks());
    window
}

/// Runs the write a button started.
fn write_answer(window: &mut Window, yes: bool) {
    assert!(window.app.lookup.writing, "the button was pressed");
    let answer = answer(&window.app.paths, &window.app.shown, yes);
    window.send(Message::Lookup(Event::Answered(answer)));
}

#[test]
fn the_keyboard_answers_and_a_held_enter_hides_nothing() {
    let mut window = window();
    let tab_to = |window: &mut Window, id: &'static str| {
        for _ in 0..60 {
            if window.focused() == [Id::new(id)] {
                return;
            }
            window.key(Named::Tab);
        }
        panic!("Tab never reached {id}");
    };
    tab_to(&mut window, NO_ID);
    tab_to(&mut window, YES_ID);
    window.key(Named::Enter);
    write_answer(&mut window, true);
    window.app.lookup.progress = Some(count(0, 3));
    assert!(window.app.lookup_strip().is_some());
    assert_eq!(window.focused(), []);
    tab_to(&mut window, HIDE_ID);
    window.key(Named::Space);
    assert!(window.app.lookup.hidden);
    assert_eq!(window.app.lookup_strip(), None);
}

#[test]
fn each_button_gives_its_own_answer() {
    let (_root, mut app) = library(&["1"]);
    let press = |app: &App, id| crate::library_states::tests::press_control(app, id);
    for (id, yes) in [(YES_ID, true), (NO_ID, false)] {
        let pressed = press(&app, id);
        assert!(
            matches!(pressed[..], [Message::Lookup(Event::Answer(answer))] if answer == yes),
            "{pressed:?}"
        );
    }
    app.set_lookup(answered(Some(true), false));
    app.lookup.progress = Some(count(0, 2));
    let pressed = press(&app, HIDE_ID);
    assert!(
        matches!(pressed[..], [Message::Lookup(Event::Hide)]),
        "{pressed:?}"
    );
}

#[test]
fn a_controller_gets_to_the_strip_from_the_top_of_the_panel() {
    for yes in [true, false] {
        let mut window = window();
        window.push();
        for _ in 0..20 {
            window.tap(Raw::DPadUp);
        }
        assert_eq!(window.app.highlighted(), Some(Spot::LookUp));
        window.tap(Raw::DPadRight);
        assert_eq!(window.app.highlighted(), Some(Spot::NoLookup));
        if yes {
            window.tap(Raw::DPadLeft);
        }
        let card = window.app.panel_card().unwrap();
        let spot = window.app.highlighted().unwrap();
        let buttons = window.app.panel_buttons(card);
        let button = buttons.iter().find(|button| button.spot == spot).unwrap();
        assert!(matches!(
            button.message,
            Message::Lookup(Event::Answer(answer)) if answer == yes
        ));
        window.confirm();
        write_answer(&mut window, yes);
        assert_eq!(window.app.lookup.saved.lookup, Some(yes));
        // Its button went, so the next press does nothing.
        assert_eq!(window.app.highlighted(), None);
        window.app.lookup.progress = Some(count(0, 3));
        window.confirm();
        assert!(!window.app.lookup.hidden);
        window.tap(Raw::DPadUp);
        let next = if yes { Spot::HideLookup } else { Spot::Star };
        assert_eq!(window.app.highlighted(), Some(next));
        if yes {
            window.confirm();
            assert!(window.app.lookup.hidden);
        }
    }
}

#[test]
fn the_strips_fit_small_windows_in_every_language() {
    let (_root, mut app) = library(&["1"]);
    for tag in LANGUAGES {
        wineo_l10n::with_language(tag, || {
            for size in [
                Size::new(500.0, 300.0),
                Size::new(400.0, 300.0),
                Size::new(1200.0, 800.0),
            ] {
                app.window_size = size;
                let _ = app.update(Message::OverlayInput);
                app.set_lookup(answered(None, false));
                check_strip(&app, &question(), &[YES_ID, NO_ID], tag);
                app.set_lookup(answered(Some(true), false));
                app.lookup.progress = Some(count(1999, 2000));
                check_strip(&app, &words(count(1999, 2000)), &[HIDE_ID], tag);
            }
        });
    }
}

/// The words and the buttons are whole, inside the window, and apart.
fn check_strip(app: &App, words: &str, ids: &[&'static str], tag: &str) {
    let size = app.window_size;
    let window = iced::Rectangle::with_size(size);
    let (text, _) = crate::layout_probe::text_and_box(app.view(), size, words)
        .unwrap_or_else(|| panic!("{tag} {size:?}: {words}"));
    let room = Size::new(size.width - crate::sidebar::WIDTH, size.height);
    for shown in shown(app.lookup_row(), room) {
        assert!(
            shown.line <= shown.bounds.width + 0.5,
            "{tag} {size:?}: {shown:?}"
        );
    }
    let mut boxes = vec![text];
    boxes.extend(ids.iter().map(|id| bounds(app, id).unwrap()));
    for (index, one) in boxes.iter().enumerate() {
        assert!(
            crate::layout_probe::within(*one, window),
            "{tag} {size:?} {index}: {one:?}"
        );
        for other in &boxes[..index] {
            assert_eq!(one.intersection(other), None, "{tag} {size:?}");
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// The dot, bar, count, and Hide.
    OneLine,
    /// The count and Hide, then the bar.
    TwoLines,
    /// The count, then the bar, then Hide.
    HideUnder,
}

/// The room the strips have in a window this wide.
fn strip_room(app: &App) -> Size {
    let size = app.window_size;
    Size::new(size.width - crate::sidebar::WIDTH, size.height)
}

/// Where the bar's dot, bar, count, and Hide are, among the strips.
fn parts(app: &App) -> [iced::Rectangle; 4] {
    let laid = lay_out(app.lookup_row(), strip_room(app));
    let strip = iced::advanced::Layout::new(&laid.node).child(1);
    let found: Vec<_> = strip
        .child(0)
        .child(0)
        .children()
        .map(|part| part.bounds())
        .collect();
    found.try_into().unwrap()
}

fn shape(app: &App) -> Shape {
    let [dot, bar, count, hide] = parts(app);
    // Inside the padding around the strip and inside its box.
    let left = 28.0;
    let right = strip_room(app).width - 28.0;
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    // One line of 12 px words.
    assert!(count.height < 20.0, "{count:?}");
    assert!(near(hide.x + hide.width, right), "{hide:?}");
    if dot.width > 0.0 {
        assert_eq!((dot.x, dot.size()), (left, Size::new(8.0, 8.0)));
        assert!(
            near(bar.x, dot.x + 18.0) && near(bar.width, 120.0),
            "{bar:?}"
        );
        assert!(near(count.x, bar.x + 128.0), "{count:?}");
        assert!(count.x + count.width + 12.0 <= hide.x + 0.01, "{count:?}");
        for part in [dot, bar, count] {
            assert!(near(part.center_y(), hide.center_y()), "{part:?}");
        }
        return Shape::OneLine;
    }
    assert_eq!(dot.size(), Size::ZERO);
    assert!(
        near(bar.x, left) && near(bar.x + bar.width, right),
        "{bar:?}"
    );
    assert!(near(count.x, left) && count.x + count.width <= right);
    if hide.y < bar.y {
        assert!(
            near(count.center_y(), hide.center_y()),
            "{count:?} {hide:?}"
        );
        assert!(count.x + count.width + 12.0 <= hide.x + 0.01, "{count:?}");
        assert!(near(bar.y, hide.y + hide.height + 8.0), "{bar:?}");
        Shape::TwoLines
    } else {
        assert!(near(bar.y, count.y + count.height + 8.0), "{bar:?}");
        assert!(near(hide.y, bar.y + bar.height + 8.0), "{hide:?}");
        Shape::HideUnder
    }
}

/// The width `element` has with all the room it likes.
fn natural(element: iced::Element<'_, Message>) -> f32 {
    let mut element = element;
    crate::layout_probe::layout(&mut element, Size::new(2000.0, 100.0))
        .size()
        .width
}

#[test]
fn the_bar_takes_two_lines_where_one_cant_hold_the_count() {
    let (_root, mut app) = library(&["1"]);
    app.set_lookup(answered(Some(true), false));
    for tag in LANGUAGES {
        wineo_l10n::with_language(tag, || {
            // These two can't keep Hide beside the count below the smallest
            // window, as a tiling compositor can force.
            let tightest = if matches!(tag, "en-x-engwish" | "en-x-bard") {
                Shape::HideUnder
            } else {
                Shape::TwoLines
            };
            for (width, expected) in [
                (1200.0, Shape::OneLine),
                (500.0, Shape::TwoLines),
                (400.0, tightest),
            ] {
                for progress in [count(212, 300), count(1999, 2000)] {
                    app.window_size = Size::new(width, 300.0);
                    app.lookup.progress = Some(progress);
                    assert_eq!(shape(&app), expected, "{tag} {width} {progress:?}");
                    // Never cut short either.
                    let words = iced::widget::text(words(progress)).size(12);
                    assert_eq!(parts(&app)[2].width, natural(words.into()), "{tag}");
                }
            }
            // Not even with less room than the words, where the window can't go.
            app.window_size = Size::new(250.0, 300.0);
            let count = parts(&app)[2];
            assert!(count.height < 20.0, "{tag}: {count:?}");
        });
    }
}

#[test]
fn the_bar_changes_exactly_where_the_parts_stop_fitting() {
    let (_root, mut app) = library(&["1"]);
    app.set_lookup(answered(Some(true), false));
    for tag in LANGUAGES {
        wineo_l10n::with_language(tag, || {
            for progress in [count(212, 300), count(1999, 2000)] {
                app.lookup.progress = Some(progress);
                let words = iced::widget::text(words(progress)).size(12);
                let hide = ui::secondary_button(tr!("lookup-hide"), app.palette);
                let beside = natural(words.into()) + 12.0 + natural(hide.into());
                // The sidebar, then the padding on both sides of the box.
                let around = crate::sidebar::WIDTH + 56.0;
                for (needed, fits, folds) in [
                    // The dot, the bar, and the gaps after them.
                    (beside + 146.0, Shape::OneLine, Shape::TwoLines),
                    (beside, Shape::TwoLines, Shape::HideUnder),
                ] {
                    for (spare, expected) in [(0.5, fits), (-0.5, folds)] {
                        app.window_size = Size::new(needed + around + spare, 300.0);
                        assert_eq!(shape(&app), expected, "{tag} {progress:?} {spare}");
                    }
                }
            }
        });
    }
}

#[test]
fn the_bars_parts_are_drawn_in_both_layouts() {
    let (_root, mut app) = library(&["1"]);
    app.set_lookup(answered(Some(true), false));
    app.lookup.progress = Some(count(212, 300));
    let primary = app.palette.primary.into_rgba8();
    for width in [1200.0, 500.0] {
        app.window_size = Size::new(width, 300.0);
        let [dot, bar, words, hide] = parts(&app);
        let room = strip_room(&app);
        let mut row = app.lookup_row();
        let pixels = crate::layout_probe::render(&mut row, room);
        let at = |x: f32, y: f32| {
            let start = (y as usize * room.width as usize + x as usize) * 4;
            <[u8; 4]>::try_from(&pixels[start..start + 4]).unwrap()
        };
        let colors = |area: iced::Rectangle| {
            let columns = area.x as usize..(area.x + area.width) as usize;
            columns
                .flat_map(|x| {
                    let rows = area.y as usize..(area.y + area.height) as usize;
                    rows.map(move |y| (x, y))
                })
                .map(|(x, y)| at(x as f32, y as f32))
                .collect::<std::collections::HashSet<_>>()
                .len()
        };
        assert_eq!(at(bar.x + 10.0, bar.center_y()), primary, "{width}");
        assert!(colors(words) > 1 && colors(hide) > 1, "{width}");
        if dot.width > 0.0 {
            assert_eq!(at(dot.center_x(), dot.center_y()), primary);
        }
    }
}

#[test]
fn hide_works_and_keeps_focus_in_the_narrow_bar() {
    let (_root, mut app) = library(&["1"]);
    app.set_lookup(answered(Some(true), false));
    app.lookup.progress = Some(count(212, 300));

    // A click.
    app.window_size = Size::new(500.0, 300.0);
    assert_eq!(shape(&app), Shape::TwoLines);
    let pressed = crate::library_states::tests::press_control(&app, HIDE_ID);
    assert!(
        matches!(pressed[..], [Message::Lookup(Event::Hide)]),
        "{pressed:?}"
    );
    let over = bounds(&app, HIDE_ID).unwrap().center();
    let laid = lay_out(app.view(), app.window_size);
    assert_eq!(
        laid.interaction_at(iced::mouse::Cursor::Available(over)),
        iced::mouse::Interaction::Pointer
    );
    drop(laid);

    let _ = app.window_resized(Size::new(1200.0, 300.0));
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    for _ in 0..60 {
        if window.focused(&app) == [Id::new(HIDE_ID)] {
            break;
        }
        window.key(&mut app, Named::Tab, Default::default());
    }
    // It stays on Hide as the window narrows and the bar folds.
    for width in [500.0, 400.0] {
        let _ = app.window_resized(Size::new(width, 300.0));
        window.frame(&mut app);
        assert_eq!(window.focused(&app), [Id::new(HIDE_ID)], "{width}");
    }
    window.key(&mut app, Named::Space, Default::default());
    assert!(app.lookup.hidden);
}

#[test]
fn words_for_one_game_and_for_several() {
    assert_eq!(words(count(212, 300)), "212 of 300 games");
    assert_eq!(words(count(0, 1)), "0 of 1 game");
}

/// What a request was for.
fn asked(target: &str) -> String {
    target.rsplit('/').next().unwrap().to_owned()
}

fn finds(target: &str) -> Reply {
    let id = asked(target);
    let answer = json!({
        "external_id": id,
        "platform_id": "gog",
        "summary": {"en-US": format!("About {id}.")},
        "game": {},
    });
    Reply::new(200, &[], answer.to_string().as_bytes())
}

/// The app with its lookup running, as the runtime runs it.
struct Live {
    app: App,
    runtime: tokio::runtime::Runtime,
    stream: Option<std::pin::Pin<Box<dyn Stream<Item = Message>>>>,
}

impl Live {
    /// The anti-cheat list is there already, so only games are asked about.
    fn new(app: App) -> Self {
        details::keep_fresh_anticheat_list(&app.paths);
        Self::with_no_list(app)
    }

    fn with_no_list(app: App) -> Self {
        let mut live = Self {
            app,
            runtime: tokio::runtime::Runtime::new().unwrap(),
            stream: None,
        };
        live.follow();
        live
    }

    fn follow(&mut self) {
        if !self.app.lookup_runs() {
            self.stream = None;
        } else if self.stream.is_none() {
            self.stream = Some(Box::pin(stream(&Filling {
                paths: self.app.paths.clone(),
                desk: self.app.lookup.desk.clone(),
            })));
        }
    }

    fn send(&mut self, event: Event) {
        send(&mut self.app, event);
        self.follow();
    }

    /// What the lookup says next, if it does soon.
    fn next(&mut self) -> Option<Event> {
        let stream = self.stream.as_mut().expect("it's running");
        let next = self.runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(50), stream.next()).await
        });
        if let Ok(Some(Message::Lookup(event))) = next {
            self.send(event.clone());
            return Some(event);
        }
        // A panel that has rested says so through a wakeup.
        let _ = self.app.update(Message::OverlayInput);
        None
    }

    /// Runs until `until`, and gives back what the lookup said meanwhile.
    fn run(&mut self, until: impl Fn(&App) -> bool) -> Vec<Event> {
        let deadline = Instant::now() + PATIENCE;
        let mut said = Vec::new();
        while !until(&self.app) {
            assert!(Instant::now() < deadline, "{said:?}");
            said.extend(self.next());
        }
        said
    }
}

/// Longer than anything here takes, however busy the machine is.
const PATIENCE: Duration = Duration::from_secs(90);

fn wait_until(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_so() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Runs the test named `name` in a child that can only reach the server this
/// gives back, or None in that child. The server holds its first answer until
/// the child calls `let_go`.
fn is_child(name: &str) -> Option<Server> {
    let test = format!("game_lookup::tests::{name}");
    if crate::test_child::is(&test) {
        return None;
    }
    let gate = tempfile::tempdir().unwrap();
    let held = gate.path().to_owned();
    let server = Server::start(move |target, before| {
        if before == 0 {
            fs::write(held.join("asked"), "").unwrap();
            wait_until("the child lets go", || held.join("go").exists());
        }
        finds(target)
    });
    crate::test_child::run_online(&test, &server.base, gate.path());
    Some(server)
}

/// Runs until the first request is out. Its answer waits for `let_go`.
fn run_into_the_first_request(live: &mut Live) {
    let asked = crate::test_child::gate().join("asked");
    live.run(|_| asked.exists());
}

fn let_go() {
    fs::write(crate::test_child::gate().join("go"), "").unwrap();
}

#[test]
fn from_the_answer_to_the_last_game_with_the_open_one_ahead() {
    let parent = is_child("from_the_answer_to_the_last_game_with_the_open_one_ahead");
    if let Some(server) = parent {
        let seen: Vec<String> = server
            .seen()
            .iter()
            .map(|seen| asked(&seen.target))
            .collect();
        assert_eq!(seen.len(), 5, "{seen:?}");
        // The first was on its way when the panel opened.
        assert_eq!(seen[1], "4", "{seen:?}");
        assert_eq!(seen[4], "1000", "{seen:?}");
        server.assert_spaced(Duration::from_secs(2));
        return;
    }
    let (_root, app) = library(&["1", "2", "3", "4"]);
    let mut live = Live::new(app);
    assert!(live.stream.is_none(), "nothing before the answer");
    live.send(Event::Answer(true));
    assert!(says(&live.app, "0 of 4 games"));
    let mut said = live.run(|_| crate::test_child::gate().join("asked").exists());
    open(&mut live.app, "g4");
    said.extend(live.run(|app| front(app).as_deref() == Some("g4")));
    let_go();
    said.extend(live.run(|app| app.lookup.saved.strip_done));
    let counts: Vec<usize> = said
        .iter()
        .filter_map(|event| match event {
            Event::Counted(progress, _) => Some(progress.tried),
            _ => None,
        })
        .collect();
    assert_eq!(counts, [0, 1, 2, 3, 4]);
    assert!(!live.app.lookup_row_shown());
    for id in ["1", "2", "3", "4"] {
        let id = StoreId::new(Store::Gog, id).unwrap();
        assert!(load(&live.app.paths, &id, Language::English).is_some());
    }

    // A game added later gets its details with no strip.
    add(&live.app.paths, "new", "1000");
    read_again(&mut live.app);
    let began = Instant::now();
    let said = live.run(|app| app.lookup.progress == Some(count(5, 5)));
    // Sooner than the 30 seconds after which it looks by itself.
    assert!(began.elapsed() < Duration::from_secs(25));
    assert!(!said.is_empty());
    assert!(!live.app.lookup_row_shown());
}

#[test]
fn a_list_that_arrives_is_news_of_no_one_game() {
    const LIST: &[u8] = include_bytes!("../../../wineo-core/tests/anticheat-fixtures/games.json");
    let test = "game_lookup::tests::a_list_that_arrives_is_news_of_no_one_game";
    if !crate::test_child::is(test) {
        let server = Server::start(|target, _| {
            if target.ends_with("/games.json") {
                Reply::new(200, &[], LIST)
            } else {
                finds(target)
            }
        });
        let gate = tempfile::tempdir().unwrap();
        crate::test_child::run_online(test, &server.base, gate.path());
        assert_eq!(server.count(), 2, "the list and the game");
        return;
    }
    let (_root, app) = library(&["1"]);
    let list = app.paths.details_dir().join("anticheat.json");
    let mut live = Live::with_no_list(app);
    live.send(Event::Answer(true));
    assert!(!list.exists());
    let said = live.run(|app| app.lookup.saved.strip_done);
    assert!(list.exists());
    let turned = said.iter().filter(|event| matches!(event, Event::Turned));
    assert_eq!(turned.count(), 1, "{said:?}");
}

#[test]
fn an_import_during_the_last_request_keeps_the_bar() {
    let parent = is_child("an_import_during_the_last_request_keeps_the_bar");
    if let Some(server) = parent {
        assert_eq!(server.count(), 2);
        return;
    }
    let (_root, app) = library(&["1"]);
    let mut live = Live::new(app);
    live.send(Event::Answer(true));
    run_into_the_first_request(&mut live);
    add(&live.app.paths, "g2", "2");
    let_go();
    let said = live.run(|app| app.lookup.progress != Some(count(0, 1)));
    assert!(says(&live.app, "1 of 2 games"), "{said:?}");
    assert_eq!(on_disk(&live.app), answered(Some(true), false));
    live.run(|app| app.lookup.saved.strip_done);
    assert_eq!(live.app.lookup.progress, Some(count(2, 2)));
}

#[test]
fn a_turn_that_panics_stops_the_lookup_and_says_so() {
    let parent = is_child("a_turn_that_panics_stops_the_lookup_and_says_so");
    if let Some(server) = parent {
        assert_eq!(server.count(), 1);
        return;
    }
    let (_root, app) = library(&["1", "2"]);
    let mut live = Live::new(app);
    live.send(Event::Answer(true));
    run_into_the_first_request(&mut live);
    assert!(live.app.lookup_strip().is_some());
    let desk = &live.app.lookup.desk;
    desk.0
        .breaks
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let_go();
    live.run(|app| app.lookup.stuck.is_some());
    assert!(!live.app.lookup_row_shown() && !live.app.lookup_runs());
    let status = live.app.lookup_status();
    assert_eq!(status.progress, None);
    let reason = status.stuck.unwrap().to_string();
    assert!(reason.contains("a turn broke"), "{reason}");
}

#[test]
fn removing_every_game_ends_the_strip_for_good() {
    let parent = is_child("removing_every_game_ends_the_strip_for_good");
    if let Some(server) = parent {
        assert_eq!(server.count(), 1);
        return;
    }
    let (_root, app) = library(&["1", "2"]);
    let mut live = Live::new(app);
    live.send(Event::Answer(true));
    run_into_the_first_request(&mut live);
    for name in ["g1", "g2"] {
        fs::remove_file(live.app.paths.environment_config(name)).unwrap();
    }
    read_again(&mut live.app);
    let_go();
    live.run(|app| app.lookup.saved.strip_done);
    assert_eq!(live.app.lookup.progress, Some(count(0, 0)));
    assert_eq!(on_disk(&live.app), answered(Some(true), true));

    add(&live.app.paths, "new", "3");
    let mut app = start(&live.app.paths);
    send(&mut app, Event::Counted(count(0, 1), Vec::new()));
    assert!(app.lookup_runs() && !app.lookup_row_shown());
}

#[test]
fn a_library_that_cant_be_read_doesnt_end_the_strip() {
    let parent = is_child("a_library_that_cant_be_read_doesnt_end_the_strip");
    if let Some(server) = parent {
        assert_eq!(server.count(), 1);
        return;
    }
    let (root, app) = library(&["1"]);
    let mut live = Live::new(app);
    live.send(Event::Answer(true));
    run_into_the_first_request(&mut live);
    let folder = live.app.paths.environments_dir();
    let aside = root.path().join("aside");
    fs::rename(&folder, &aside).unwrap();
    fs::write(&folder, "not a folder").unwrap();
    let_go();
    let deadline = Instant::now() + PATIENCE;
    let mut said = Vec::new();
    while !said.iter().any(|event| matches!(event, Event::Found(_))) {
        assert!(Instant::now() < deadline, "{said:?}");
        said.extend(live.next());
    }
    assert!(says(&live.app, "0 of 1 game"), "{said:?}");
    assert_eq!(on_disk(&live.app), answered(Some(true), false));
    // An answer given now has no count to start from either.
    let (_, progress) = answer(&live.app.paths, &live.app.shown, true).unwrap();
    assert_eq!(progress, None);

    fs::remove_file(&folder).unwrap();
    fs::rename(&aside, &folder).unwrap();
    live.app.lookup.desk.look_again();
    live.run(|app| app.lookup.saved.strip_done);
    assert_eq!(live.app.lookup.progress, Some(count(1, 1)));
}

#[test]
fn turning_it_off_drops_the_answer_on_its_way() {
    let parent = is_child("turning_it_off_drops_the_answer_on_its_way");
    if let Some(server) = parent {
        assert_eq!(server.count(), 1);
        return;
    }
    let (_root, app) = library(&["1", "2"]);
    let mut live = Live::new(app);
    live.send(Event::Answer(true));
    run_into_the_first_request(&mut live);
    saved::set_details_lookup(&live.app.paths, false).unwrap();
    rescan(&mut live.app);
    live.follow();
    assert!(live.stream.is_none());
    let_go();
    // Nothing is saved once the request is on record as over.
    let turns = live.app.paths.details_turns();
    wait_until("the request ends", || {
        fs::read_to_string(&turns).is_ok_and(|state| state.contains("\"sending\":false"))
    });
    for id in ["1", "2"] {
        let id = StoreId::new(Store::Gog, id).unwrap();
        assert_eq!(load(&live.app.paths, &id, Language::English), None);
    }
}

#[test]
fn the_settings_lines_say_who_is_waited_for() {
    let waiting = |source, why| Waiting {
        source,
        why,
        until: Timestamp::now(),
    };
    for (waiting, expected) in [
        (
            waiting(Source::Steam, Why::SlowDown),
            "Steam asked wineo to slow down. It's asked again at ",
        ),
        (
            waiting(Source::GamesDb, Why::NoConnection),
            "GOG can't be reached. It's asked again at ",
        ),
        (
            waiting(Source::Steam, Why::Paused),
            "wineo isn't asking Steam anything for now. It's asked again at ",
        ),
    ] {
        let line = waiting_line(&waiting);
        assert!(line.starts_with(expected), "{line}");
    }
}
