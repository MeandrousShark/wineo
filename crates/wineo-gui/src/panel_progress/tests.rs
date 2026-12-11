use std::fs;

use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::runtime::State;

use super::*;
use crate::sort_control::tests::{focus_after, run_counting};
use crate::tests::card;

pub(crate) fn paths(root: &tempfile::TempDir) -> Paths {
    let home = root.path().to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned())).unwrap()
}

/// Gives `name` a config, as an environment has.
pub(crate) fn make_config(paths: &Paths, name: &str) {
    let path = paths.environment_config(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

/// Three environments, two of them games, each with a config.
pub(crate) fn library() -> Vec<Card> {
    let mut cards: Vec<Card> = ["alpha", "bravo", "charlie"]
        .into_iter()
        .map(|name| card(name, State::Inactive, 0))
        .collect();
    cards[0].tags = vec!["game".into()];
    cards[1].tags = vec!["game".into()];
    cards[1].display_title = "Bravo".into();
    cards
}

/// An app on its own throwaway HOME with `library()` loaded and `name`'s
/// panel open.
pub(crate) fn opened(name: &str) -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(&root);
    for card in library() {
        make_config(&paths, &card.name);
    }
    let mut app = App::boot(paths).0;
    let _ = app.update(Message::Loaded(Ok(library())));
    let _ = app.update(Message::Select(name.into()));
    // A panel still sliding in takes no input.
    app.panel_motion.snap(true);
    assert!(app.panel_open);
    (root, app)
}

fn shown(app: &App, name: &str) -> Option<Progress> {
    app.cards
        .iter()
        .find(|card| card.name == name)
        .unwrap()
        .progress
}

fn stored(app: &App, name: &str) -> Option<Progress> {
    wineo_core::library::load(&app.paths)
        .environments
        .get(name)
        .and_then(|entry| entry.progress)
}

fn is_saved(message: &Message) -> bool {
    matches!(message, Message::Progress(Event::Saved(..)))
}

/// Runs the writes `task` started and hands their results back, and any
/// write a result starts in turn.
fn finish(app: &mut App, task: Task<Message>, writes: usize) {
    for message in run_counting(task, false, writes, is_saved).messages {
        if is_saved(&message) {
            let next = app.update(message);
            if app.progress_writes.pending() {
                finish(app, next, 1);
            }
        }
    }
}

fn open_menu(app: &mut App) -> Task<Message> {
    app.update(Message::Progress(Event::ToggleMenu))
}

fn key(app: &mut App, named: Named, modifiers: Modifiers) -> Task<Message> {
    app.update(Message::Key(
        Key::Named(named),
        modifiers,
        iced::event::Status::Ignored,
    ))
}

/// The ids focused in the window's overlays once `task`'s operations ran,
/// which is where the open menu's rows are.
fn focused_in_menu(app: &App, task: Task<Message>) -> Vec<iced::widget::Id> {
    let operations = run_counting(task, true, 0, is_saved).operations;
    let mut laid = focus_after(app, Vec::new());
    for operation in operations {
        laid.run_in_overlay(operation);
    }
    let found = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    laid.run_in_overlay(Box::new(FocusedIds(found.clone())));
    found.lock().unwrap().clone()
}

struct FocusedIds(std::sync::Arc<std::sync::Mutex<Vec<iced::widget::Id>>>);

impl iced::advanced::widget::Operation for FocusedIds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        _bounds: iced::Rectangle,
        state: &mut dyn iced::advanced::widget::operation::Focusable,
    ) {
        if state.is_focused()
            && let Some(id) = id
        {
            self.0.lock().unwrap().push(id.clone());
        }
    }
}

#[test]
fn the_labels_and_their_order() {
    let labels: Vec<_> = choices().map(label).collect();
    assert_eq!(
        labels,
        [
            "No progress",
            "Playing",
            "On hold",
            "Plan to play",
            "Beaten",
            "Completed",
            "Abandoned"
        ]
    );
}

#[test]
fn pirate_english_names_every_value_in_its_own_words() {
    let labels: Vec<_> =
        wineo_l10n::with_language("en-x-pirate", || choices().map(label).collect());
    assert_eq!(
        labels,
        [
            "Uncharted",
            "Underway",
            "Becalmed",
            "On the horizon",
            "Vanquished",
            "Plundered dry",
            "Marooned"
        ]
    );
}

#[test]
fn the_row_shows_for_a_game_or_a_value() {
    let mut card = card("app", State::Inactive, 0);
    assert!(!progress_row_shown(&card));
    card.progress = Some(Progress::Beaten);
    assert!(progress_row_shown(&card), "a value set another way");
    card.progress = None;
    card.tags = vec!["game".into()];
    assert!(progress_row_shown(&card));
    // Not a tag that merely contains the word.
    card.tags = vec!["games".into()];
    assert!(!progress_row_shown(&card));
}

#[test]
fn the_row_shows_for_a_store_a_heroic_import_or_an_emulator_without_the_tag() {
    use wineo_core::source::{Facts, Source};
    let heroic = |hint| Facts {
        heroic_id: Some("abc"),
        store_hint: hint,
        ..Facts::default()
    };
    for (name, facts, shown) in [
        (
            "steam",
            Facts {
                steam: true,
                ..Facts::default()
            },
            true,
        ),
        (
            "gog",
            Facts {
                gog_id: Some("1207658924"),
                ..Facts::default()
            },
            true,
        ),
        (
            "epic",
            Facts {
                epic_id: Some("Sugar"),
                ..Facts::default()
            },
            true,
        ),
        ("heroic sideload", heroic(None), true),
        ("heroic amazon", heroic(Some("amazon")), true),
        (
            "emulated",
            Facts {
                emulator: Some("dolphin"),
                native: true,
                ..Facts::default()
            },
            true,
        ),
        ("plain windows", Facts::default(), false),
        (
            "plain native",
            Facts {
                native: true,
                ..Facts::default()
            },
            false,
        ),
    ] {
        let mut card = card("app", State::Inactive, 0);
        card.source = Source::new(facts);
        assert!(card.tags.is_empty(), "{name}");
        assert_eq!(progress_row_shown(&card), shown, "{name}");
    }
}

#[test]
fn the_panel_draws_the_row_only_where_it_shows() {
    let texts = |app: &App| crate::layout_probe::texts(app.view(), app.window_size);
    let (_root, mut app) = opened("alpha");
    assert!(texts(&app).contains(&"Progress".to_owned()));
    assert!(texts(&app).contains(&"No progress".to_owned()));
    let _ = app.update(Message::Select("charlie".into()));
    app.panel_motion.snap(true);
    assert_eq!(app.selected.as_deref(), Some("charlie"));
    assert!(!texts(&app).contains(&"Progress".to_owned()));
    // Nor does the button's message open a menu for it.
    let _ = open_menu(&mut app);
    assert!(app.progress_menu.is_none());
}

#[test]
fn the_button_takes_focus_and_opens_on_the_value_shown() {
    let (_root, mut app) = opened("bravo");
    app.cards[1].progress = Some(Progress::Beaten);
    let messages = crate::library_states::tests::press_control(&app, BUTTON_ID);
    assert!(matches!(
        messages.as_slice(),
        [Message::Progress(Event::ToggleMenu)]
    ));
    let task = app.update(messages.into_iter().next().unwrap());
    assert!(app.progress_menu_shown());
    assert_eq!(
        focused_in_menu(&app, task),
        [iced::widget::Id::from(row_id(Some(Progress::Beaten)))]
    );
    // The button again closes it.
    let _ = open_menu(&mut app);
    assert!(app.progress_menu.is_none());
}

#[test]
fn a_row_picks_its_value() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    // Enter on a row, in the popup.
    let mut laid = focus_after(&app, Vec::new());
    laid.run_in_overlay(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::from(row_id(Some(
            Progress::PlanToPlay,
        )))),
    ));
    let enter = crate::sort_control::tests::press(Named::Enter);
    let messages = laid.overlay_event_at(&enter, iced::mouse::Cursor::Unavailable);
    drop(laid);
    assert!(matches!(
        messages.as_slice(),
        [Message::Progress(Event::Pick(Some(Progress::PlanToPlay)))]
    ));
}

#[test]
fn a_pick_shows_at_once_and_saves() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Playing))));
    assert!(app.progress_menu.is_none(), "a pick closes the menu");
    assert_eq!(shown(&app, "bravo"), Some(Progress::Playing));
    assert_eq!(
        stored(&app, "bravo"),
        None,
        "the write runs off the UI thread"
    );
    assert!(app.progress_writes.get("bravo").is_some());
    finish(&mut app, task, 1);
    assert!(!app.progress_writes.pending());
    assert_eq!(stored(&app, "bravo"), Some(Progress::Playing));
    assert_eq!(shown(&app, "bravo"), Some(Progress::Playing));

    // And back to none, which removes the key.
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(None)));
    finish(&mut app, task, 1);
    assert_eq!(stored(&app, "bravo"), None);
    assert_eq!(shown(&app, "bravo"), None);
    let text = fs::read_to_string(app.paths.library_file()).unwrap();
    assert!(!text.contains("progress"), "{text}");
}

#[test]
fn a_pick_made_while_a_write_runs_is_written_after_it() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let first = app.update(Message::Progress(Event::Pick(Some(Progress::Playing))));
    let _ = open_menu(&mut app);
    let queued = app.update(Message::Progress(Event::Pick(Some(Progress::Beaten))));
    assert!(
        run_counting(queued, false, 0, is_saved).messages.is_empty(),
        "queued behind the first"
    );
    assert_eq!(shown(&app, "bravo"), Some(Progress::Beaten));
    finish(&mut app, first, 1);
    assert!(!app.progress_writes.pending());
    assert_eq!(stored(&app, "bravo"), Some(Progress::Beaten));
    assert_eq!(shown(&app, "bravo"), Some(Progress::Beaten));
}

#[test]
fn a_failed_write_puts_the_old_value_back() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Beaten))));
    finish(&mut app, task, 1);
    assert_eq!(stored(&app, "bravo"), Some(Progress::Beaten));

    // The file breaks behind the window's back, so the next write fails.
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Playing))));
    assert_eq!(shown(&app, "bravo"), Some(Progress::Playing));
    finish(&mut app, task, 1);
    assert_eq!(shown(&app, "bravo"), Some(Progress::Beaten), "undone");
    assert!(!app.progress_writes.pending());
    let notice = app.feature_notice.as_ref().map(|(text, _)| text.as_str());
    assert!(
        notice.is_some_and(|text| text.starts_with("Couldn't change the progress of Bravo: ")),
        "{notice:?}"
    );
}

#[test]
fn a_file_the_banner_refuses_changes_nothing() {
    let (_root, mut app) = opened("bravo");
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    app.library_problem = wineo_core::library::load(&app.paths).problem;
    assert!(app.library_problem.is_some());
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Playing))));
    assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
    assert_eq!(shown(&app, "bravo"), None);
    assert!(!app.progress_writes.pending());
    assert!(app.feature_notice.is_some());
}

#[test]
fn a_write_for_a_remade_environment_is_gone_and_reloads_quietly() {
    let (_root, mut app) = opened("bravo");
    // Made again since the card was read: the file's `added` is newer.
    fs::write(
        app.paths.library_file(),
        "[environments.bravo]\nadded = 2026-12-01T00:00:00Z\n",
    )
    .unwrap();
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Playing))));
    let saved = run_counting(task, false, 1, is_saved)
        .messages
        .into_iter()
        .find(is_saved)
        .unwrap();
    assert!(matches!(
        &saved,
        Message::Progress(Event::Saved(Saved {
            result: Ok(library::Guarded::Gone),
            ..
        }))
    ));
    app.refreshing = false;
    let _ = app.update(saved);
    assert!(app.refreshing, "a reload");
    assert!(app.feature_notice.is_none(), "and nothing said");
    assert_eq!(stored(&app, "bravo"), None);
}

#[test]
fn a_read_before_the_write_lands_keeps_the_pick() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let _ = app.update(Message::Progress(Event::Pick(Some(Progress::OnHold))));
    let _ = app.update(Message::Loaded(Ok(library())));
    assert_eq!(shown(&app, "bravo"), Some(Progress::OnHold));
}

#[test]
fn escape_closes_the_menu_and_leaves_the_panel_open() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    assert!(app.progress_menu_shown());
    // The popup lets Escape go on, rather than closing itself first and
    // leaving this Escape to close the panel.
    let mut laid = focus_after(&app, Vec::new());
    let escape = crate::sort_control::tests::press(Named::Escape);
    assert!(
        laid.overlay_event_at(&escape, iced::mouse::Cursor::Unavailable)
            .is_empty()
    );
    drop(laid);
    let task = key(&mut app, Named::Escape, Modifiers::empty());
    assert!(app.progress_menu.is_none());
    assert!(app.panel_open);
    let operations = run_counting(task, true, 0, is_saved).operations;
    let focused = focus_after(&app, operations).focused();
    assert_eq!(focused, [iced::widget::Id::new(BUTTON_ID)]);
}

#[test]
fn tab_and_the_arrows_stay_in_the_menu() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let _ = crate::focus_button::take_cycles();
    for (named, modifiers) in [
        (Named::Tab, Modifiers::empty()),
        (Named::Tab, Modifiers::SHIFT),
        (Named::ArrowDown, Modifiers::empty()),
        (Named::ArrowUp, Modifiers::empty()),
    ] {
        let _ = key(&mut app, named, modifiers);
    }
    assert_eq!(crate::focus_button::take_cycles().len(), 4);
    assert!(app.progress_menu_shown());
    // Letters don't reach the Library behind it.
    let _ = app.update(Message::Key(
        Key::Character("f".into()),
        Modifiers::empty(),
        iced::event::Status::Ignored,
    ));
    assert!(!app.cards[1].favorite);
    assert!(app.progress_menu_shown());
}

#[test]
fn it_joins_the_library_menus() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    assert!(app.library_menu_open() && app.library_menu_shown());
    assert!(!app.library_menu_may_open());
    // Another menu closes it.
    app.close_library_menus();
    assert!(app.progress_menu.is_none());
    // It can't open over another one.
    app.sort_menu = true;
    let _ = open_menu(&mut app);
    assert!(app.progress_menu.is_none());
    app.sort_menu = false;
    // Selecting another card drops it.
    let _ = open_menu(&mut app);
    assert!(app.progress_menu.is_some());
    let _ = app.update(Message::Select("alpha".into()));
    assert!(app.progress_menu.is_none());
}

#[test]
fn a_write_in_flight_holds_the_close_and_is_named() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Completed))));
    assert!(app.library_writes_pending());
    assert!(app.abandoned_work().contains(&"a library write".to_owned()));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.closing && app.close_quietly && !app.exiting);
    finish(&mut app, task, 1);
    assert!(!app.library_writes_pending());
}

/// The row focused in the menu after `task`'s operations run with `start`
/// focused there, as the window would carry focus from key to key.
fn menu_focus_from(
    app: &App,
    start: Option<Progress>,
    task: Task<Message>,
) -> Vec<iced::widget::Id> {
    let operations = run_counting(task, true, 0, is_saved).operations;
    let mut laid = focus_after(app, Vec::new());
    laid.run_in_overlay(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::from(row_id(start))),
    ));
    for operation in operations {
        laid.run_in_overlay(operation);
    }
    let found = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    laid.run_in_overlay(Box::new(FocusedIds(found.clone())));
    found.lock().unwrap().clone()
}

#[test]
fn tab_and_the_arrows_move_focus_between_the_rows() {
    let (_root, mut app) = opened("bravo");
    let _ = open_menu(&mut app);
    let row = |progress| vec![iced::widget::Id::from(row_id(progress))];
    for (from, named, modifiers, to) in [
        (
            None,
            Named::Tab,
            Modifiers::empty(),
            Some(Progress::Playing),
        ),
        (
            None,
            Named::ArrowDown,
            Modifiers::empty(),
            Some(Progress::Playing),
        ),
        (
            Some(Progress::Playing),
            Named::ArrowUp,
            Modifiers::empty(),
            None,
        ),
        (
            Some(Progress::Beaten),
            Named::Tab,
            Modifiers::SHIFT,
            Some(Progress::PlanToPlay),
        ),
        (
            Some(Progress::Completed),
            Named::ArrowDown,
            Modifiers::empty(),
            Some(Progress::Abandoned),
        ),
    ] {
        let task = key(&mut app, named, modifiers);
        assert_eq!(
            menu_focus_from(&app, from, task),
            row(to),
            "{named:?} from {from:?}"
        );
    }
}

/// `opened` on charlie, which isn't a game, with a value so the row shows,
/// and its menu open.
fn menu_on_a_non_game() -> (tempfile::TempDir, App) {
    let (root, mut app) = opened("charlie");
    let charlie = app
        .cards
        .iter_mut()
        .find(|card| card.name == "charlie")
        .unwrap();
    charlie.progress = Some(Progress::Beaten);
    let _ = open_menu(&mut app);
    assert!(app.progress_menu_shown());
    (root, app)
}

/// The menu went with its row: it's closed, and Escape is the panel's again.
fn assert_closed_with_its_row(mut app: App, case: &str) {
    assert!(!app.progress_menu_shown(), "{case}");
    // Any update drops a menu that no longer shows.
    let _ = app.update(Message::Modifiers(Modifiers::empty()));
    assert!(app.progress_menu.is_none(), "{case}");
}

#[test]
fn the_menu_closes_when_its_row_goes() {
    // A rescan clears the value on a non-game, so the row goes.
    let (_root, mut app) = menu_on_a_non_game();
    let mut cards = library();
    cards[2].progress = None;
    let _ = app.update(Message::Loaded(Ok(cards)));
    assert!(app.progress_menu.is_none(), "the rescan closes it");
    assert_closed_with_its_row(app, "value cleared");

    // An error takes the details' place.
    let (_root, mut app) = menu_on_a_non_game();
    let charlie = app
        .cards
        .iter_mut()
        .find(|card| card.name == "charlie")
        .unwrap();
    charlie.error = Some("broken config".into());
    assert_closed_with_its_row(app, "error");

    // The log.
    let (_root, mut app) = menu_on_a_non_game();
    app.log_view = true;
    assert!(app.panel_log_visible());
    assert_closed_with_its_row(app, "log");

    // The version picker.
    let (_root, mut app) = menu_on_a_non_game();
    app.version = Some(crate::version_picker::Picker::for_test("charlie".into()));
    assert!(app.version_visible());
    assert_closed_with_its_row(app, "version picker");

    // Checkup.
    let (_root, mut app) = menu_on_a_non_game();
    app.progress_menu = None;
    let _ = crate::checkup::update(
        &mut app,
        crate::checkup::Event::Open(crate::checkup::Scope::Environment("charlie".into())),
    );
    assert!(app.checkup_visible());
    app.progress_menu = Some("charlie".into());
    assert_closed_with_its_row(app, "checkup");
}

#[test]
fn a_menu_whose_row_went_leaves_keys_to_the_library() {
    let (_root, mut app) = menu_on_a_non_game();
    app.log_view = true;
    // Escape closes the log, not a menu nobody can see.
    let task = key(&mut app, Named::Escape, Modifiers::empty());
    for message in crate::sort_control::tests::answers(&app, task) {
        let _ = app.update(message);
    }
    assert!(!app.log_view);
}

#[test]
fn the_menu_scrolls_when_there_isnt_room_for_every_row() {
    let (_root, app) = opened("bravo");
    let mut popup = app.progress_popup(None);
    let short = crate::layout_probe::layout(&mut popup, iced::Size::new(160.0, 120.0));
    assert!(short.size().height <= 120.0, "{:?}", short.size());
    let mut laid =
        crate::layout_probe::lay_out(app.progress_popup(None), iced::Size::new(160.0, 120.0));
    let found = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    laid.run(Box::new(Scrolls(found.clone())));
    let scrolls = found.lock().unwrap().clone();
    assert!(
        scrolls
            .iter()
            .any(|(viewport, content)| content.height > viewport.height),
        "{scrolls:?}"
    );
    // With room, every row shows and nothing scrolls.
    let mut popup = app.progress_popup(None);
    let tall = crate::layout_probe::layout(&mut popup, iced::Size::new(160.0, 800.0));
    assert!(tall.size().height < 800.0 && tall.size().height > 200.0);
}

struct Scrolls(std::sync::Arc<std::sync::Mutex<Vec<(iced::Rectangle, iced::Rectangle)>>>);

impl iced::advanced::widget::Operation for Scrolls {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&iced::widget::Id>,
        bounds: iced::Rectangle,
        content_bounds: iced::Rectangle,
        _translation: iced::Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        self.0.lock().unwrap().push((bounds, content_bounds));
    }
}

/// The sections that hold `name` in the laid out grid.
fn sections_of(app: &App, name: &str) -> Vec<crate::slot::SectionKey> {
    app.grid_places()
        .ids
        .iter()
        .filter(|slot| slot.name() == name)
        .map(|slot| slot.section().clone())
        .collect()
}

#[test]
fn a_pick_regroups_and_refilters_the_view_at_once_and_a_failure_puts_it_back() {
    use crate::slot::SectionKey;
    let (_root, mut app) = opened("bravo");
    app.viewport_width = 1000.0;
    app.viewport_height = 800.0;
    app.group = wineo_core::library::GroupBy::Progress;
    app.filters.not_progress = [Some(Progress::Abandoned)].into();
    app.reorder();
    assert_eq!(sections_of(&app, "bravo"), [SectionKey::NoProgress]);

    // Before the write lands, the card is already in its new section.
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Beaten))));
    assert_eq!(
        sections_of(&app, "bravo"),
        [SectionKey::Progress(Progress::Beaten)]
    );
    finish(&mut app, task, 1);
    assert_eq!(stored(&app, "bravo"), Some(Progress::Beaten));

    // An excluded value takes the card out at once, and a failed write
    // brings it back where it was.
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    let _ = open_menu(&mut app);
    let task = app.update(Message::Progress(Event::Pick(Some(Progress::Abandoned))));
    assert!(sections_of(&app, "bravo").is_empty());
    assert!(!app.filtered().iter().any(|card| card.name == "bravo"));
    finish(&mut app, task, 1);
    assert_eq!(shown(&app, "bravo"), Some(Progress::Beaten), "undone");
    assert_eq!(
        sections_of(&app, "bravo"),
        [SectionKey::Progress(Progress::Beaten)]
    );
}
