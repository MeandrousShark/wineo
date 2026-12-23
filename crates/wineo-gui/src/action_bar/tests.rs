use std::collections::BTreeSet;
use std::fs;

use iced::Rectangle;
use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::paths::Paths;
use wineo_core::runtime::State;

use super::*;
use crate::bulk_tags::{Change, Saved};
use crate::library::Card;
use crate::sort_control::tests::{answers, run_counting};
use crate::tests::card;

const CONFIG: &str =
    "schema_version = 1\nprefix = \"~/prefixes/game\"\nrunner = \"wine\"\narch = \"win64\"\n";

fn paths(root: &tempfile::TempDir) -> Paths {
    let home = root.path().to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned())).unwrap()
}

fn tagged(name: &str, tags: &[&str]) -> Card {
    let mut card = card(name, State::Inactive, 0);
    card.tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
    card
}

/// alpha and bravo have rpg, charlie doesn't, and delta, never marked here,
/// has solo.
fn library() -> Vec<Card> {
    vec![
        tagged("alpha", &["rpg"]),
        tagged("bravo", &["rpg"]),
        tagged("charlie", &[]),
        tagged("delta", &["solo"]),
    ]
}

fn config_text(tags: &[String]) -> String {
    let tags: Vec<String> = tags.iter().map(|tag| format!("{tag:?}")).collect();
    format!("{CONFIG}tags = [{}]\n", tags.join(", "))
}

fn write_config(paths: &Paths, card: &Card) {
    let path = paths.environment_config(&card.name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, config_text(&card.tags)).unwrap();
}

fn read_config(app: &App, name: &str) -> String {
    fs::read_to_string(app.paths.environment_config(name)).unwrap()
}

/// The tags `name`'s config has now.
fn on_disk(app: &App, name: &str) -> Vec<String> {
    let path = app.paths.environment_config(name);
    wineo_core::config::EnvironmentConfig::parse(&path, &fs::read_to_string(&path).unwrap())
        .unwrap()
        .tags
}

/// An app on its own HOME with `library()` loaded and its configs written,
/// and alpha, bravo, and charlie marked.
fn marked() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(&root);
    for card in library() {
        write_config(&paths, &card);
    }
    let mut app = App::boot(paths).0;
    let _ = app.update(Message::Loaded(Ok(library())));
    for name in ["alpha", "bravo", "charlie"] {
        app.toggle_mark(name);
    }
    (root, app)
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn tags(app: &App, name: &str) -> Vec<String> {
    app.cards
        .iter()
        .find(|card| card.name == name)
        .unwrap()
        .tags
        .clone()
}

fn has(app: &App, name: &str, tag: &str) -> bool {
    tags(app, name).iter().any(|existing| existing == tag)
}

fn notice(app: &App) -> Option<&str> {
    app.feature_notice.as_ref().map(|(text, _)| text.as_str())
}

fn tags_event(app: &mut App, event: Event) -> Task<Message> {
    app.update(Message::Tags(event))
}

/// Opens the popup the way a click on Tags does, finding the button in the
/// laid out window.
fn open(app: &mut App) -> Task<Message> {
    let task = tags_event(app, Event::ToggleMenu);
    let mut focus = Vec::new();
    for message in answers(app, task) {
        focus.push(app.update(message));
    }
    assert!(app.tag_menu_shown());
    Task::batch(focus)
}

fn toggle(app: &mut App, tag: &str) -> Task<Message> {
    tags_event(app, Event::Toggle(tag.into()))
}

fn is_saved(message: &Message) -> bool {
    matches!(message, Message::Tags(Event::Saved(_)))
}

/// Runs `task`, which must finish `writes` batches, and returns their
/// replies.
fn saved(task: Task<Message>, writes: usize) -> Vec<Message> {
    run_counting(task, false, writes, is_saved)
        .messages
        .into_iter()
        .filter(is_saved)
        .collect()
}

/// Runs the batch `task` starts and hands its reply back, and so on for any
/// batch that reply starts.
fn finish(app: &mut App, task: Task<Message>) {
    let mut replies = saved(task, 1);
    while let Some(reply) = replies.pop() {
        let next = app.update(reply);
        replies.extend(
            run_counting(next, false, 0, is_saved)
                .messages
                .into_iter()
                .filter(is_saved),
        );
    }
}

fn key(app: &mut App, named: Named) -> Task<Message> {
    app.update(Message::Key(
        Key::Named(named),
        Modifiers::empty(),
        iced::event::Status::Ignored,
    ))
}

/// The widget operations `task` asks for, run in the laid out window, and
/// what has focus after.
fn focused_after(app: &App, task: Task<Message>) -> Vec<iced::widget::Id> {
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    crate::test_tasks::each_action(task, |action| {
        if let iced_runtime::Action::Widget(operation) = action {
            laid.run(operation);
        }
    });
    laid.focused()
}

// The bar.

#[test]
fn the_bar_shows_while_games_are_marked_and_counts_them() {
    let (_root, mut app) = marked();
    assert!(app.action_bar_shown());
    assert_eq!(count_label(app.marked.len()), "3 selected");
    let _ = app.view();
    app.clear_marks();
    assert!(!app.action_bar_shown());
    // Nothing to press without marks.
    assert!(crate::library_states::tests::press_control(&app, TAGS_BUTTON_ID).is_empty());
    app.toggle_mark("delta");
    assert_eq!(count_label(app.marked.len()), "1 selected");
    assert!(app.action_bar_shown());
    // Off the Library it hides with the marks kept.
    let _ = app.update(Message::Section(crate::sidebar::Section::Trash));
    assert!(!app.action_bar_shown());
    assert_eq!(app.marked, names(&["delta"]));
}

#[test]
fn the_bar_controls_take_keyboard_focus_and_the_x_clears_the_marks() {
    let (_root, mut app) = marked();
    let messages = crate::library_states::tests::press_control(&app, TAGS_BUTTON_ID);
    assert!(matches!(
        messages.as_slice(),
        [Message::Tags(Event::ToggleMenu)]
    ));
    let messages = crate::library_states::tests::press_control(&app, CLEAR_ID);
    assert!(matches!(messages.as_slice(), [Message::Tags(Event::Clear)]));
    for message in messages {
        let _ = app.update(message);
    }
    assert!(app.marked.is_empty());
    assert!(!app.action_bar_shown());
}

#[test]
fn the_bar_sits_at_the_bottom_under_the_notes() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let alone = app.tag_popup.anchor;
    // At the bottom of the window, inside the notes' 16 px padding.
    assert!(alone.y + alone.height <= app.window_size.height - 16.0);
    assert!(alone.y > app.window_size.height - 80.0);
    // A notice stacks above it rather than moving it.
    let _ = key(&mut app, Named::Escape);
    app.flag_notice("Something happened".to_owned());
    let _ = open(&mut app);
    assert_eq!(app.tag_popup.anchor, alone);
}

// The popup.

#[test]
fn the_popup_shows_each_tag_across_the_marked_games() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    assert_eq!(app.tag_rows(), ["rpg", "solo"]);
    assert_eq!(app.tag_share("rpg"), Share::Some);
    assert_eq!(app.tag_share("solo"), Share::None);
    let _ = toggle(&mut app, "rpg");
    assert_eq!(app.tag_share("rpg"), Share::All);
    let _ = app.view();
}

#[test]
fn the_popup_opens_above_the_tags_button_with_focus_on_its_first_row() {
    let (_root, mut app) = marked();
    let focus = open(&mut app);
    assert!(app.tag_popup.anchor.y > 0.0);
    assert_eq!(
        focused_after(&app, focus),
        [iced::widget::Id::from(row_id("rpg"))]
    );
    // The arrows move through the rows and on to the field.
    let down = key(&mut app, Named::ArrowDown);
    assert_eq!(
        focused_after(
            &app,
            crate::library_menu::focus(row_id("rpg"), MENU_SCROLL_ID).chain(down)
        ),
        [iced::widget::Id::from(row_id("solo"))]
    );
}

#[test]
fn a_dash_or_empty_row_adds_to_every_marked_game_and_a_checked_one_removes() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let before_alpha = read_config(&app, "alpha");
    // rpg has a dash: only charlie lacks it, so only charlie is written.
    let task = toggle(&mut app, "rpg");
    assert!(has(&app, "charlie", "rpg"), "the card changes at once");
    assert_eq!(on_disk(&app, "charlie"), Vec::<String>::new());
    assert!(app.tag_writes.get("charlie", "rpg").is_some());
    assert!(app.tag_writes.get("alpha", "rpg").is_none());
    finish(&mut app, task);
    assert_eq!(on_disk(&app, "charlie"), ["rpg"]);
    assert_eq!(read_config(&app, "alpha"), before_alpha, "already tagged");
    assert!(!app.tag_writes.pending());
    assert!(app.feature_notice.is_none());

    // Checked: removed from all three.
    let task = toggle(&mut app, "rpg");
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!has(&app, name, "rpg"));
    }
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(on_disk(&app, name), Vec::<String>::new(), "{name}");
    }

    // Empty: added to all three, and delta, unmarked, is never touched.
    let task = toggle(&mut app, "solo");
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(on_disk(&app, name), ["solo"], "{name}");
    }
    assert_eq!(on_disk(&app, "delta"), ["solo"]);
    assert_eq!(app.tag_share("solo"), Share::All);
}

#[test]
fn a_tag_no_game_has_any_more_stays_listed_while_the_popup_is_open() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = toggle(&mut app, "rpg");
    let task = toggle(&mut app, "rpg");
    finish(&mut app, task);
    assert_eq!(app.tag_rows(), ["rpg", "solo"]);
    assert_eq!(app.tag_share("rpg"), Share::None);
    let _ = key(&mut app, Named::Escape);
    let _ = open(&mut app);
    assert_eq!(app.tag_rows(), ["solo"]);
}

#[test]
fn rapid_clicks_end_with_the_last_state_written() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let first = toggle(&mut app, "rpg");
    // Now all have it, so this removes it: charlie's waits behind its add.
    let second = toggle(&mut app, "rpg");
    assert_eq!(
        app.tag_writes
            .get("charlie", "rpg")
            .map(|pending| pending.next),
        Some(Some(false))
    );
    finish(&mut app, first);
    finish(&mut app, second);
    assert!(!app.tag_writes.pending());
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!has(&app, name, "rpg"));
        assert_eq!(on_disk(&app, name), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn enter_in_the_field_adds_a_new_tag_to_every_marked_game() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = tags_event(&mut app, Event::Draft("co-op".into()));
    let task = tags_event(&mut app, Event::Submit);
    assert_eq!(app.tag_draft(), "");
    assert_eq!(app.tag_rows(), ["co-op", "rpg", "solo"]);
    assert_eq!(app.tag_share("co-op"), Share::All);
    finish(&mut app, task);
    assert_eq!(on_disk(&app, "alpha"), ["rpg", "co-op"]);
    assert_eq!(on_disk(&app, "charlie"), ["co-op"]);
    assert!(app.tag_menu_shown(), "the popup stays for more");
    // The order the cards show matches the file, so a quiet rescan has
    // nothing to report.
    assert_eq!(tags(&app, "alpha"), ["rpg", "co-op"]);
}

#[test]
fn a_bad_tag_name_is_refused_before_anything_is_written() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let before: Vec<String> = ["alpha", "bravo", "charlie"]
        .iter()
        .map(|name| read_config(&app, name))
        .collect();
    let _ = tags_event(&mut app, Event::Draft("co op".into()));
    assert_eq!(
        problem(app.tag_draft()).as_deref(),
        Some("Invalid tag \"co op\": spaces not allowed.")
    );
    let _ = app.view();
    let task = tags_event(&mut app, Event::Submit);
    assert!(saved(task, 0).is_empty());
    assert!(!app.tag_writes.pending());
    assert_eq!(app.tag_draft(), "co op", "kept to fix");
    assert!(!has(&app, "alpha", "co op"));
    let after: Vec<String> = ["alpha", "bravo", "charlie"]
        .iter()
        .map(|name| read_config(&app, name))
        .collect();
    assert_eq!(before, after);
    // An empty field adds nothing either.
    let _ = tags_event(&mut app, Event::Draft(String::new()));
    assert!(saved(tags_event(&mut app, Event::Submit), 0).is_empty());
    assert_eq!(problem(""), None);
}

// Pending writes and rescans.

#[test]
fn a_read_from_before_the_write_landed_keeps_the_change_on_screen() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = toggle(&mut app, "rpg");
    // A rescan read the file before the write reached it.
    let _ = app.update(Message::Loaded(Ok(library())));
    assert!(has(&app, "charlie", "rpg"));
    finish(&mut app, task);
    assert!(has(&app, "charlie", "rpg"));
    assert_eq!(on_disk(&app, "charlie"), ["rpg"]);
}

#[test]
fn a_rescan_that_read_before_the_write_finished_is_dropped() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = toggle(&mut app, "rpg");
    let stale = crate::rescan::Scan {
        revisions: app.shown.revisions(),
        library: Some(Ok(library())),
        ..Default::default()
    };
    finish(&mut app, task);
    assert!(app.tag_writes.get("charlie", "rpg").is_none());
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert!(has(&app, "charlie", "rpg"));
}

// Failures.

#[test]
fn a_partial_failure_names_what_failed_and_rolls_back_only_those() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let broken = "schema_version = 1\ntags = [\n";
    fs::write(app.paths.environment_config("bravo"), broken).unwrap();
    let _ = tags_event(&mut app, Event::Draft("co-op".into()));
    let task = tags_event(&mut app, Event::Submit);
    assert!(has(&app, "bravo", "co-op"));
    finish(&mut app, task);
    assert!(has(&app, "alpha", "co-op"));
    assert!(has(&app, "charlie", "co-op"));
    assert!(!has(&app, "bravo", "co-op"), "rolled back");
    assert_eq!(on_disk(&app, "alpha"), ["rpg", "co-op"]);
    assert_eq!(on_disk(&app, "charlie"), ["co-op"]);
    assert_eq!(read_config(&app, "bravo"), broken);
    let text = notice(&app).unwrap();
    assert!(text.starts_with("Couldn't tag 1 of 3 (bravo): "), "{text}");
    assert!(text.contains("bravo.toml"), "{text}");
    assert_eq!(app.marked.len(), 3, "marks stay");

    // Removing says so in its own words.
    let mut cards = library();
    cards[2].tags = vec!["rpg".into()];
    write_config(&app.paths, &cards[2]);
    let _ = app.update(Message::Loaded(Ok(cards)));
    let task = toggle(&mut app, "rpg");
    finish(&mut app, task);
    let text = notice(&app).unwrap();
    assert!(
        text.starts_with("Couldn't untag 1 of 3 (bravo): "),
        "{text}"
    );
    assert!(has(&app, "bravo", "rpg"));
    assert!(!has(&app, "alpha", "rpg"));
    assert!(!has(&app, "charlie", "rpg"));
}

#[test]
fn a_dead_worker_reloads_the_library_rather_than_guess() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = toggle(&mut app, "rpg");
    let _ = app.update(Message::Tags(Event::Saved(Saved {
        change: Change::Tag("rpg".into()),
        value: true,
        games: vec![("charlie".into(), None)],
        results: Err("worker panicked".into()),
    })));
    assert_eq!(notice(&app), Some("Couldn't tag charlie: worker panicked"));
    assert!(app.refreshing, "a reload reads what the file has");
    assert!(!app.tag_writes.pending());
}

// Removals and undo.

#[test]
fn a_game_removed_before_its_write_ran_is_left_gone() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = toggle(&mut app, "rpg");
    // `rm` moved charlie to the trash before the write reached it.
    let config = app.paths.environment_config("charlie");
    fs::remove_file(&config).unwrap();
    finish(&mut app, task);
    assert!(!config.exists(), "nothing recreated");
    assert!(app.feature_notice.is_none());
    assert!(app.refreshing, "a reload shows it gone");
    let without: Vec<Card> = library()
        .into_iter()
        .filter(|card| card.name != "charlie")
        .collect();
    let _ = app.update(Message::LibraryRead(
        app.library_generation,
        Ok(without),
        None,
    ));
    assert_eq!(app.marked, names(&["alpha", "bravo"]));
}

#[test]
fn a_reply_for_a_game_that_left_is_ignored_and_undo_brings_it_back_unmarked() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = tags_event(&mut app, Event::Draft("co-op".into()));
    let task = tags_event(&mut app, Event::Submit);
    // The window saw charlie leave before the write's reply came back.
    let without: Vec<Card> = library()
        .into_iter()
        .filter(|card| card.name != "charlie")
        .collect();
    let _ = app.update(Message::Loaded(Ok(without)));
    assert!(app.tag_writes.get("charlie", "co-op").is_none());
    assert_eq!(app.marked, names(&["alpha", "bravo"]));
    let replies = saved(task, 1);
    for reply in replies {
        let _ = app.update(reply);
    }
    assert!(!app.tag_writes.pending());
    assert!(app.feature_notice.is_none());

    // Undo puts the environment back as it was, with no mark and none of
    // the change shown over it.
    let mut restored = library();
    for card in &mut restored[..2] {
        card.tags.push("co-op".into());
    }
    let _ = app.update(Message::Loaded(Ok(restored)));
    assert_eq!(app.marked, names(&["alpha", "bravo"]));
    assert!(!has(&app, "charlie", "co-op"));
    assert!(has(&app, "alpha", "co-op"));
}

#[test]
fn a_late_reply_for_a_recreated_game_changes_nothing() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = toggle(&mut app, "rpg");
    let late = Message::Tags(Event::Saved(Saved {
        change: Change::Tag("rpg".into()),
        value: true,
        games: vec![("charlie".into(), Some(jiff::Timestamp::UNIX_EPOCH))],
        results: Ok(vec![Err("failed".into())]),
    }));
    let _ = app.update(late);
    assert!(app.tag_writes.get("charlie", "rpg").is_some());
    assert!(has(&app, "charlie", "rpg"));
    assert!(app.feature_notice.is_none());
}

// Keys.

#[test]
fn esc_closes_the_popup_first_then_clears_the_marks() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = key(&mut app, Named::Escape);
    assert!(!app.tag_menu);
    assert_eq!(app.marked.len(), 3);
    assert_eq!(
        focused_after(&app, task),
        [iced::widget::Id::new(TAGS_BUTTON_ID)]
    );
    let _ = app.update(Message::KeyWithFocus(
        Key::Named(Named::Escape),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        false,
    ));
    assert!(app.marked.is_empty());
}

#[test]
fn the_popup_takes_every_key_while_open() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    // Ctrl+A would mark delta too, and R would pick at random.
    let _ = app.update(Message::KeyWithFocus(
        Key::Character("a".into()),
        Modifiers::COMMAND,
        iced::event::Status::Ignored,
        false,
    ));
    let _ = app.update(Message::Key(
        Key::Character("r".into()),
        Modifiers::empty(),
        iced::event::Status::Ignored,
    ));
    assert_eq!(app.marked.len(), 3);
    assert!(app.selected.is_none());
    assert!(app.tag_menu_shown());
}

#[test]
fn marks_stay_through_a_tag_change_and_the_popup_closes_with_them() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = toggle(&mut app, "solo");
    finish(&mut app, task);
    assert_eq!(app.marked, names(&["alpha", "bravo", "charlie"]));
    // Clearing the marks takes the bar and its popup away.
    app.clear_marks();
    let _ = app.update(Message::Modifiers(Modifiers::empty()));
    assert!(!app.tag_menu);
}

#[test]
fn enter_on_a_focused_row_toggles_its_tag() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let row = Box::leak(row_id("solo").into_boxed_str());
    let messages = crate::library_states::tests::press_control(&app, row);
    assert!(matches!(
        messages.as_slice(),
        [Message::Tags(Event::Toggle(tag))] if tag == "solo"
    ));
    for message in messages {
        let _ = app.update(message);
    }
    assert_eq!(app.tag_share("solo"), Share::All);
}

// Room for the bar under the grid.

/// What the layout says about the grid, a card in it, and the bar.
#[derive(Debug, Default, Clone, Copy)]
struct Measured {
    viewport: Rectangle,
    content: Rectangle,
    card: Rectangle,
    tags: Option<Rectangle>,
}

struct Measure {
    card: iced::widget::Id,
    out: std::sync::Arc<std::sync::Mutex<Measured>>,
}

impl iced::advanced::widget::Operation for Measure {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&iced::widget::Id>, bounds: Rectangle) {
        if id == Some(&self.card) {
            self.out.lock().unwrap().card = bounds;
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&iced::widget::Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        _translation: iced::Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        if id == Some(&iced::widget::Id::new(crate::SCROLL_ID)) {
            let mut out = self.out.lock().unwrap();
            out.viewport = bounds;
            out.content = content_bounds;
        }
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        bounds: Rectangle,
        _state: &mut dyn iced::advanced::widget::operation::Focusable,
    ) {
        if id == Some(&iced::widget::Id::new(TAGS_BUTTON_ID)) {
            self.out.lock().unwrap().tags = Some(bounds);
        }
    }
}

fn measure(app: &App, card: &str) -> Measured {
    let out = std::sync::Arc::default();
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    laid.run(Box::new(Measure {
        card: iced::widget::Id::from(format!("library-card:{card}")),
        out: std::sync::Arc::clone(&out),
    }));
    *out.lock().unwrap()
}

/// More games than one screen holds at any zoom, configs not needed.
fn crowded() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::boot(paths(&root)).0;
    let cards = (0..80)
        .map(|index| tagged(&format!("game-{index:02}"), &[]))
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    (root, app)
}

fn last_shown(app: &App) -> String {
    app.filtered().last().unwrap().name.clone()
}

#[test]
fn the_last_row_scrolls_clear_of_the_bar_at_every_zoom() {
    for (zoom, poster_only) in [
        (60, false),
        (100, false),
        (200, false),
        (60, true),
        (150, true),
    ] {
        let case = format!("zoom {zoom}, poster-only {poster_only}");
        let (_root, mut app) = crowded();
        app.zoom = zoom;
        app.poster_only = poster_only;
        let last = last_shown(&app);
        let without = measure(&app, &last);
        assert!(without.tags.is_none(), "{case}");
        app.toggle_mark("game-00");
        let with = measure(&app, &last);
        assert!(with.content.height > with.viewport.height, "{case}");
        // Only the bar's room is added, and only while it shows.
        assert_eq!(
            with.content.height - without.content.height,
            BAR_ROOM,
            "{case}"
        );
        assert_eq!(with.card, without.card, "{case}");
        // Scrolled to the end, the last row's bottom sits above the bar.
        let end = with.content.height - with.viewport.height;
        let bottom = with.viewport.y + (with.card.y + with.card.height - with.content.y) - end;
        let bar_top = with.tags.unwrap().y - BAR_PADDING;
        assert!(
            bottom + BAR_CLEARANCE <= bar_top + 0.5,
            "{case}: bottom {bottom}, bar {bar_top}"
        );
    }
}

#[test]
fn the_last_list_row_scrolls_clear_of_the_bar() {
    let (_root, mut app) = crowded();
    app.layout = crate::grid_motion::ViewLayout::List;
    app.snap_grid();
    let last = last_shown(&app);
    let without = measure(&app, &last);
    app.toggle_mark("game-00");
    let with = measure(&app, &last);
    assert!(with.content.height > with.viewport.height);
    assert_eq!(with.content.height - without.content.height, BAR_ROOM);
    assert_eq!(with.card, without.card);
    assert_eq!(with.card.height, crate::list_view::ROW_HEIGHT);
    let end = with.content.height - with.viewport.height;
    let bottom = with.viewport.y + (with.card.y + with.card.height - with.content.y) - end;
    let bar_top = with.tags.unwrap().y - BAR_PADDING;
    assert!(
        bottom + BAR_CLEARANCE <= bar_top + 0.5,
        "bottom {bottom}, bar {bar_top}"
    );

    // Scrolling the selection into view keeps it clear of the bar too.
    app.selected = Some(last.clone());
    app.scroll_offset = 0.0;
    app.viewport_height = with.viewport.height;
    let _ = app.scroll_to_landing();
    let places = app.grid_places();
    let slot = places.slots[places.index(&(&last).into()).unwrap()];
    let visible = with.viewport.height - BAR_ROOM;
    let bottom = slot.y + slot.height - app.scroll_offset;
    assert!(
        bottom <= visible + 0.5,
        "bottom {bottom}, visible {visible}"
    );
    assert!(bottom > visible - 1.0, "only as far as needed");
}

#[test]
fn scrolling_a_last_row_card_into_view_clears_the_bar() {
    let (_root, mut app) = crowded();
    let last = last_shown(&app);
    app.selected = Some(last.clone());
    app.toggle_mark("game-00");
    // Arrow keys and clicks find the card where it's laid out.
    let task = app.scroll_selection();
    let located = answers(&app, task);
    assert!(matches!(located.as_slice(), [Message::GridCardLocated(..)]));
    for message in located {
        let _ = app.update(message);
    }
    let laid = measure(&app, &last);
    let visible = laid.viewport.height - BAR_ROOM;
    let bottom = laid.card.y + laid.card.height - laid.content.y - app.scroll_offset;
    assert!(
        bottom <= visible + 0.5,
        "bottom {bottom}, visible {visible}"
    );
    assert!(bottom > visible - 1.0, "only as far as needed");

    // The random pick and a new order go by the places instead.
    app.scroll_offset = 0.0;
    app.viewport_height = laid.viewport.height;
    let _ = app.scroll_to_landing();
    let places = app.grid_places();
    let slot = places.slots[places.index(&(&last).into()).unwrap()];
    let bottom = slot.y + slot.height - app.scroll_offset;
    assert!(
        bottom <= visible + 0.5,
        "bottom {bottom}, visible {visible}"
    );
    assert!(bottom > visible - 1.0, "only as far as needed");
}

#[test]
fn with_no_tags_the_keys_keep_the_new_tag_field_focused() {
    let (_root, mut app) = marked();
    let untagged: Vec<Card> = library()
        .into_iter()
        .map(|mut card| {
            card.tags.clear();
            card
        })
        .collect();
    let _ = app.update(Message::Loaded(Ok(untagged)));
    let focus = open(&mut app);
    assert!(app.tag_rows().is_empty());
    assert_eq!(
        focused_after(&app, focus),
        [iced::widget::Id::new(NEW_TAG_ID)]
    );
    for named in [Named::Tab, Named::ArrowDown, Named::ArrowUp] {
        let pressed = key(&mut app, named);
        let field = crate::library_menu::focus(NEW_TAG_ID, MENU_SCROLL_ID);
        assert_eq!(
            focused_after(&app, field.chain(pressed)),
            [iced::widget::Id::new(NEW_TAG_ID)],
            "{named:?}"
        );
    }
    let pressed = app.update(Message::Key(
        Key::Named(Named::Tab),
        Modifiers::SHIFT,
        iced::event::Status::Ignored,
    ));
    let field = crate::library_menu::focus(NEW_TAG_ID, MENU_SCROLL_ID);
    assert_eq!(
        focused_after(&app, field.chain(pressed)),
        [iced::widget::Id::new(NEW_TAG_ID)]
    );
}

#[test]
fn a_failed_game_rolls_back_even_when_another_was_gone() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    fs::write(
        app.paths.environment_config("bravo"),
        "schema_version = 1\ntags = [\n",
    )
    .unwrap();
    fs::remove_file(app.paths.environment_config("charlie")).unwrap();
    let _ = tags_event(&mut app, Event::Draft("co-op".into()));
    let task = tags_event(&mut app, Event::Submit);
    finish(&mut app, task);
    // Before the reload lands, bravo already shows what its file has.
    assert!(app.refreshing, "a reload shows charlie gone");
    assert!(!has(&app, "bravo", "co-op"));
    assert!(has(&app, "alpha", "co-op"));
    let text = notice(&app).unwrap();
    assert!(text.starts_with("Couldn't tag 1 of 3 (bravo): "), "{text}");
}

#[test]
fn a_dead_worker_rolls_back_before_the_reload() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = toggle(&mut app, "rpg");
    assert!(has(&app, "charlie", "rpg"));
    let _ = app.update(Message::Tags(Event::Saved(Saved {
        change: Change::Tag("rpg".into()),
        value: true,
        games: vec![("charlie".into(), None)],
        results: Err("worker panicked".into()),
    })));
    assert!(app.refreshing);
    assert!(!has(&app, "charlie", "rpg"));
}

// Favorite and hide.

fn flag_event(app: &mut App, flag: Flag) -> Task<Message> {
    tags_event(app, Event::ToggleFlag(flag))
}

fn flagged(app: &App, name: &str, flag: Flag) -> bool {
    flag.of(app.cards.iter().find(|card| card.name == name).unwrap())
}

fn entry(app: &App, name: &str) -> wineo_core::library::Entry {
    wineo_core::library::load(&app.paths)
        .environments
        .get(name)
        .cloned()
        .unwrap_or_default()
}

/// `marked()` with `favorites` and `hidden` set on the cards and in the
/// file, and the same three games marked afterward, since a hidden game
/// can't be marked while hidden games aren't shown.
fn flagged_library(favorites: &[&str], hidden: &[&str]) -> (tempfile::TempDir, App) {
    let (root, mut app) = marked();
    app.clear_marks();
    let mut cards = library();
    for card in &mut cards {
        card.favorite = favorites.contains(&card.name.as_str());
        card.hidden = hidden.contains(&card.name.as_str());
    }
    for name in favorites {
        wineo_core::library::set_favorite_for(&app.paths, name, None, true).unwrap();
    }
    for name in hidden {
        wineo_core::library::set_hidden_for(&app.paths, name, None, true).unwrap();
    }
    let _ = app.update(Message::Loaded(Ok(cards)));
    for name in ["alpha", "bravo", "charlie"] {
        app.toggle_mark(name);
    }
    (root, app)
}

fn show_hidden(app: &mut App) {
    let _ = app.update(Message::Filter(
        crate::filter_control::Event::ToggleShowHidden,
    ));
}

fn shown(app: &App) -> Vec<&str> {
    app.filtered()
        .iter()
        .map(|card| card.name.as_str())
        .collect()
}

#[test]
fn the_favorite_button_favorites_all_marked_unless_all_are_then_unfavorites() {
    let (_root, mut app) = flagged_library(&["alpha"], &[]);
    // Mixed: it reads Favorite and favorites the rest.
    assert!(!app.flag_all(Flag::Favorite));
    assert_eq!(
        flag_label(Flag::Favorite, app.flag_all(Flag::Favorite)),
        "Favorite"
    );
    let task = flag_event(&mut app, Flag::Favorite);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(flagged(&app, name, Flag::Favorite), "{name} at once");
    }
    assert!(!flagged(&app, "delta", Flag::Favorite));
    assert!(!entry(&app, "bravo").favorite, "written off the UI thread");
    // Only the games that lacked it are written.
    assert!(app.tag_writes.get_flag("alpha", Flag::Favorite).is_none());
    assert!(app.tag_writes.get_flag("bravo", Flag::Favorite).is_some());
    finish(&mut app, task);
    assert!(!app.tag_writes.pending());
    for name in ["alpha", "bravo", "charlie"] {
        assert!(entry(&app, name).favorite, "{name}");
    }
    assert!(!entry(&app, "delta").favorite);
    assert!(app.feature_notice.is_none());

    // All of them: it reads Unfavorite and clears them all.
    assert!(app.flag_all(Flag::Favorite));
    assert_eq!(
        flag_label(Flag::Favorite, app.flag_all(Flag::Favorite)),
        "Unfavorite"
    );
    let task = flag_event(&mut app, Flag::Favorite);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!flagged(&app, name, Flag::Favorite), "{name} at once");
    }
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!entry(&app, name).favorite, "{name}");
    }
    assert_eq!(app.marked, names(&["alpha", "bravo", "charlie"]));
}

#[test]
fn the_hide_button_hides_all_marked_unless_all_are_then_shows_them() {
    let (_root, mut app) = flagged_library(&[], &[]);
    show_hidden(&mut app);
    assert_eq!(flag_label(Flag::Hidden, app.flag_all(Flag::Hidden)), "Hide");
    let task = flag_event(&mut app, Flag::Hidden);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(flagged(&app, name, Flag::Hidden), "{name} at once");
    }
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(entry(&app, name).hidden, "{name}");
    }
    assert!(!entry(&app, "delta").hidden);
    // Hidden games are shown, so the marks stay and the label flips.
    assert_eq!(app.marked, names(&["alpha", "bravo", "charlie"]));
    assert_eq!(flag_label(Flag::Hidden, app.flag_all(Flag::Hidden)), "Show");
    let task = flag_event(&mut app, Flag::Hidden);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!flagged(&app, name, Flag::Hidden), "{name} at once");
    }
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!entry(&app, name).hidden, "{name}");
    }
}

#[test]
fn a_mixed_hidden_set_reads_hide_and_hides_the_rest() {
    let (_root, mut app) = flagged_library(&[], &["bravo"]);
    show_hidden(&mut app);
    app.toggle_mark("delta");
    assert!(!app.flag_all(Flag::Hidden));
    assert_eq!(flag_label(Flag::Hidden, false), "Hide");
    let task = flag_event(&mut app, Flag::Hidden);
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie", "delta"] {
        assert!(entry(&app, name).hidden, "{name}");
    }
}

#[test]
fn hiding_marked_games_that_are_then_out_of_view_drops_their_marks() {
    let (_root, mut app) = flagged_library(&[], &[]);
    app.toggle_mark("delta");
    assert!(!app.filters.show_hidden);
    let task = flag_event(&mut app, Flag::Hidden);
    // Every marked game left the shown order, so every mark went with it.
    assert_eq!(shown(&app), Vec::<&str>::new());
    assert!(app.marked.is_empty());
    assert!(!app.action_bar_shown());
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie", "delta"] {
        assert!(entry(&app, name).hidden, "{name}");
    }
}

#[test]
fn favoriting_with_favorites_first_resorts_and_the_marks_survive() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let _ = app.update(Message::Sort(
        crate::sort_control::Event::ToggleFavoritesFirst,
    ));
    assert!(app.query.favorites_first);
    app.clear_marks();
    app.toggle_mark("charlie");
    app.toggle_mark("delta");
    assert_eq!(shown(&app), ["alpha", "bravo", "charlie", "delta"]);
    let task = flag_event(&mut app, Flag::Favorite);
    assert_eq!(shown(&app), ["charlie", "delta", "alpha", "bravo"]);
    assert_eq!(app.marked, names(&["charlie", "delta"]));
    assert!(app.action_bar_shown());
    finish(&mut app, task);
    assert_eq!(app.marked, names(&["charlie", "delta"]));
    assert_eq!(shown(&app), ["charlie", "delta", "alpha", "bravo"]);
}

#[test]
fn a_read_from_before_a_flag_write_landed_keeps_the_change_on_screen() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let task = flag_event(&mut app, Flag::Favorite);
    assert!(app.tag_writes.get_flag("charlie", Flag::Favorite).is_some());
    // A rescan read the file before the write reached it.
    let _ = app.update(Message::Loaded(Ok(library())));
    for name in ["alpha", "bravo", "charlie"] {
        assert!(flagged(&app, name, Flag::Favorite), "{name}");
    }
    assert!(app.tag_writes.get_flag("charlie", Flag::Favorite).is_some());
    finish(&mut app, task);
    assert!(flagged(&app, "charlie", Flag::Favorite));
    assert!(entry(&app, "charlie").favorite);

    // A rescan that read before the batch finished is dropped.
    let (_root, mut app) = flagged_library(&[], &[]);
    let task = flag_event(&mut app, Flag::Favorite);
    let stale = crate::rescan::Scan {
        revisions: app.shown.revisions(),
        library: Some(Ok(library())),
        ..Default::default()
    };
    finish(&mut app, task);
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    assert!(flagged(&app, "charlie", Flag::Favorite));
}

#[test]
fn a_failed_flag_batch_rolls_back_and_names_the_games() {
    let (_root, mut app) = flagged_library(&[], &[]);
    // A directory where the file should be fails every write.
    fs::create_dir_all(app.paths.library_file()).unwrap();
    let reason = crate::tests::unreadable_library();
    let task = flag_event(&mut app, Flag::Favorite);
    assert!(flagged(&app, "bravo", Flag::Favorite));
    finish(&mut app, task);
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!flagged(&app, name, Flag::Favorite), "{name} rolled back");
    }
    assert_eq!(
        notice(&app),
        Some(format!("Couldn't favorite 3 of 3 (alpha, bravo, charlie): {reason}").as_str())
    );
    assert!(!app.tag_writes.pending());
    assert_eq!(app.marked.len(), 3, "marks stay");

    // A hide that fails puts the games back in view.
    let task = flag_event(&mut app, Flag::Hidden);
    assert!(app.marked.is_empty());
    finish(&mut app, task);
    assert_eq!(shown(&app), ["alpha", "bravo", "charlie", "delta"]);
    assert_eq!(
        notice(&app),
        Some(format!("Couldn't hide 3 of 3 (alpha, bravo, charlie): {reason}").as_str())
    );
}

#[test]
fn undoing_a_flag_batch_that_fails_says_unfavorite_and_show() {
    let (_root, mut app) = flagged_library(&["alpha", "bravo", "charlie"], &[]);
    fs::remove_file(app.paths.library_file()).unwrap();
    fs::create_dir_all(app.paths.library_file()).unwrap();
    let task = flag_event(&mut app, Flag::Favorite);
    finish(&mut app, task);
    let text = notice(&app).unwrap();
    assert!(
        text.starts_with("Couldn't unfavorite 3 of 3 (alpha, bravo, charlie): "),
        "{text}"
    );
    for name in ["alpha", "bravo", "charlie"] {
        assert!(flagged(&app, name, Flag::Favorite), "{name} rolled back");
    }

    let (_root, mut app) = flagged_library(&[], &["alpha", "bravo", "charlie"]);
    show_hidden(&mut app);
    for name in ["alpha", "bravo", "charlie"] {
        app.toggle_mark(name);
    }
    fs::remove_file(app.paths.library_file()).unwrap();
    fs::create_dir_all(app.paths.library_file()).unwrap();
    assert!(app.flag_all(Flag::Hidden));
    let task = flag_event(&mut app, Flag::Hidden);
    finish(&mut app, task);
    let text = notice(&app).unwrap();
    assert!(
        text.starts_with("Couldn't show 3 of 3 (alpha, bravo, charlie): "),
        "{text}"
    );
    assert!(flagged(&app, "alpha", Flag::Hidden));
}

#[test]
fn a_flag_batch_with_the_library_file_unreadable_is_refused_up_front() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let broken = "[environments.alpha\nfavorite = true\n";
    fs::write(app.paths.library_file(), broken).unwrap();
    app.problem_read(wineo_core::library::load(&app.paths).problem);
    let task = flag_event(&mut app, Flag::Favorite);
    assert!(saved(task, 0).is_empty());
    let refused = "Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup.";
    assert_eq!(
        notice(&app),
        Some(format!("Couldn't favorite 3 of 3 (alpha, bravo, charlie): {refused}").as_str())
    );
    assert!(!app.tag_writes.pending());
    assert!(app.cards.iter().all(|card| !card.favorite));
    assert_eq!(
        fs::read_to_string(app.paths.library_file()).unwrap(),
        broken
    );
}

#[test]
fn a_game_removed_before_its_flag_write_ran_is_left_gone() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let task = flag_event(&mut app, Flag::Favorite);
    // `rm` moved charlie to the trash before the write reached it.
    let config = app.paths.environment_config("charlie");
    fs::remove_file(&config).unwrap();
    finish(&mut app, task);
    assert!(!config.exists(), "nothing recreated");
    assert!(app.feature_notice.is_none());
    assert!(app.refreshing, "a reload shows it gone");
    assert!(entry(&app, "alpha").favorite);
    assert!(entry(&app, "bravo").favorite);
    assert!(
        !wineo_core::library::load(&app.paths)
            .environments
            .contains_key("charlie")
    );
}

#[test]
fn a_game_recreated_before_its_flag_write_ran_is_left_alone() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let task = flag_event(&mut app, Flag::Hidden);
    // Removed and made again: the new entry carries a fresh `added` the
    // window's card doesn't.
    wineo_core::library::fresh(&app.paths, "charlie").unwrap();
    let fresh = entry(&app, "charlie");
    assert!(fresh.added.is_some());
    finish(&mut app, task);
    assert_eq!(entry(&app, "charlie"), fresh, "the new one is untouched");
    assert!(entry(&app, "alpha").hidden);
    assert!(app.feature_notice.is_none());
    assert!(app.refreshing);
}

#[test]
fn a_late_flag_reply_for_a_recreated_game_changes_nothing() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let _ = flag_event(&mut app, Flag::Favorite);
    let late = Message::Tags(Event::Saved(Saved {
        change: Change::Flag(Flag::Favorite),
        value: true,
        games: vec![("charlie".into(), Some(jiff::Timestamp::UNIX_EPOCH))],
        results: Ok(vec![Err("failed".into())]),
    }));
    let _ = app.update(late);
    assert!(app.tag_writes.get_flag("charlie", Flag::Favorite).is_some());
    assert!(flagged(&app, "charlie", Flag::Favorite));
    assert!(app.feature_notice.is_none());
}

#[test]
fn rapid_flag_presses_end_with_the_last_state_written() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let first = flag_event(&mut app, Flag::Favorite);
    // All have it now, so this clears it: each write waits behind its add.
    let second = flag_event(&mut app, Flag::Favorite);
    assert_eq!(
        app.tag_writes
            .get_flag("charlie", Flag::Favorite)
            .map(|pending| pending.next),
        Some(Some(false))
    );
    // Every write is queued behind an add in flight, so the second press
    // starts none of its own.
    assert!(saved(second, 0).is_empty());
    finish(&mut app, first);
    assert!(!app.tag_writes.pending());
    for name in ["alpha", "bravo", "charlie"] {
        assert!(!flagged(&app, name, Flag::Favorite), "{name}");
        assert!(!entry(&app, name).favorite, "{name}");
    }
}

#[test]
fn a_tag_and_a_flag_change_of_one_game_do_not_share_a_write() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let _ = open(&mut app);
    let tag_task = toggle(&mut app, "rpg");
    let flag_task = flag_event(&mut app, Flag::Favorite);
    assert!(app.tag_writes.get("charlie", "rpg").is_some());
    assert!(app.tag_writes.get_flag("charlie", Flag::Favorite).is_some());
    finish(&mut app, tag_task);
    finish(&mut app, flag_task);
    assert!(!app.tag_writes.pending());
    assert_eq!(on_disk(&app, "charlie"), ["rpg"]);
    assert!(entry(&app, "charlie").favorite);
}

#[test]
fn the_flag_buttons_press_through_their_ids_and_are_tab_stops_after_tags() {
    let (_root, app) = flagged_library(&[], &[]);
    for (id, flag) in [
        (FAVORITE_BUTTON_ID, Flag::Favorite),
        (HIDE_BUTTON_ID, Flag::Hidden),
    ] {
        let messages = crate::library_states::tests::press_control(&app, id);
        assert!(
            matches!(
                messages.as_slice(),
                [Message::Tags(Event::ToggleFlag(pressed))] if *pressed == flag
            ),
            "{id}"
        );
    }
    let id = iced::widget::Id::new;
    let forward = [
        (TAGS_BUTTON_ID, crate::bulk_progress::BUTTON_ID),
        (crate::bulk_progress::BUTTON_ID, FAVORITE_BUTTON_ID),
        (FAVORITE_BUTTON_ID, HIDE_BUTTON_ID),
        (HIDE_BUTTON_ID, CLEAR_ID),
    ];
    for (from, to) in forward {
        let step =
            iced::widget::operation::focus(id(from)).chain(iced::widget::operation::focus_next());
        assert_eq!(focused_after(&app, step), [id(to)], "Tab from {from}");
        let back =
            iced::widget::operation::focus(id(to)).chain(iced::widget::operation::focus_previous());
        assert_eq!(focused_after(&app, back), [id(from)], "Shift+Tab from {to}");
    }
}

#[test]
fn the_flag_buttons_do_nothing_without_the_bar() {
    let (_root, mut app) = flagged_library(&[], &[]);
    app.clear_marks();
    let task = flag_event(&mut app, Flag::Favorite);
    assert!(saved(task, 0).is_empty());
    assert!(app.cards.iter().all(|card| !card.favorite));
}

#[test]
fn the_bar_fits_the_narrowest_window_with_its_widest_labels() {
    let all = ["alpha", "bravo", "charlie"];
    // Unfavorite and Show are the widest labels.
    for (favorites, hidden) in [(&[][..], &[][..]), (&all[..], &all[..])] {
        let (_root, mut app) = flagged_library(favorites, hidden);
        show_hidden(&mut app);
        app.clear_marks();
        for name in all {
            app.toggle_mark(name);
        }
        assert_eq!(app.flag_all(Flag::Favorite), !favorites.is_empty());
        for width in [480.0, 720.0, 1200.0] {
            app.window_size = iced::Size::new(width, 500.0);
            let found = bar_bounds(&app);
            let order = [
                TAGS_BUTTON_ID,
                crate::bulk_progress::BUTTON_ID,
                FAVORITE_BUTTON_ID,
                HIDE_BUTTON_ID,
                CLEAR_ID,
            ];
            for pair in order.windows(2) {
                let (left, right) = (found[pair[0]], found[pair[1]]);
                // The bar's 8 px spacing.
                assert!(
                    (right.x - (left.x + left.width) - 8.0).abs() < 0.5,
                    "{} then {} at {width}",
                    pair[0],
                    pair[1]
                );
            }
            let clear = found[CLEAR_ID];
            let right = clear.x + clear.width + BAR_PADDING;
            let left = found[TAGS_BUTTON_ID].x - 12.0;
            // Inside the notes' 16 px margin on both sides.
            assert!(
                left >= 16.0 && right <= width - 16.0,
                "{left}..{right} in {width}"
            );
            for bounds in found.values() {
                assert_eq!(bounds.height, ui::BUTTON_HEIGHT);
            }
        }
    }
}

#[test]
fn the_count_shortens_to_a_number_only_when_the_whole_bar_does_not_fit() {
    let all = ["alpha", "bravo", "charlie"];
    // Unfavorite and Show are the widest labels.
    for (favorites, hidden) in [(&[][..], &[][..]), (&all[..], &all[..])] {
        let (_root, mut app) = flagged_library(favorites, hidden);
        show_hidden(&mut app);
        app.clear_marks();
        for name in all {
            app.toggle_mark(name);
        }
        let favorite = flag_label(Flag::Favorite, !favorites.is_empty());
        let hide = flag_label(Flag::Hidden, !hidden.is_empty());
        let full = bar_width("3 selected", &favorite, &hide);
        let short = bar_width("3", &favorite, &hide);
        for (width, label, expected) in [(1200.0, "3 selected", full), (480.0, "3", short)] {
            app.window_size = iced::Size::new(width, 500.0);
            assert_eq!(app.bar_count_label(&favorite, &hide), label, "at {width}");
            // The bar is centered, so its laid out width shows whether the
            // estimate the label is chosen by is right.
            let clear = bar_bounds(&app)[CLEAR_ID];
            let laid_out = 2.0 * (clear.x + clear.width + BAR_PADDING - width / 2.0);
            assert!(
                (laid_out - expected).abs() < 1.0,
                "{laid_out} laid out, {expected} estimated, at {width}"
            );
        }
        // The edge: the whole label as long as the bar fits inside the
        // notes' 16 px margins.
        app.window_size = iced::Size::new(full + 32.0, 500.0);
        assert_eq!(app.bar_count_label(&favorite, &hide), "3 selected");
        app.window_size = iced::Size::new(full + 31.0, 500.0);
        assert_eq!(app.bar_count_label(&favorite, &hide), "3");
    }
}

/// The count's bounds in the laid out window.
fn count_bounds(app: &App) -> Rectangle {
    struct Count(std::sync::Arc<std::sync::Mutex<Option<Rectangle>>>);
    impl iced::advanced::widget::Operation for Count {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn container(&mut self, id: Option<&iced::widget::Id>, bounds: Rectangle) {
            if id == Some(&iced::widget::Id::new(COUNT_ID)) {
                *self.0.lock().unwrap() = Some(bounds);
            }
        }
    }
    let seen = std::sync::Arc::default();
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    laid.run(Box::new(Count(std::sync::Arc::clone(&seen))));
    let found = *seen.lock().unwrap();
    found.expect("the count is drawn")
}

/// Whether the bar's controls are laid out at their own sizes, 8 px apart,
/// inside the notes' 16 px margins, with the count on one line and 8 px
/// before Tags, in a window `width` wide.
fn bar_whole(app: &mut App, width: f32) -> bool {
    // Each control's own size, as it lays out with room to spare.
    app.window_size = iced::Size::new(4000.0, 500.0);
    let own_count = count_bounds(app);
    let own = bar_bounds(app);
    app.window_size = iced::Size::new(width, 500.0);
    let count = count_bounds(app);
    let found = bar_bounds(app);
    let same = |a: Rectangle, b: Rectangle| {
        (a.width - b.width).abs() < 0.5 && (a.height - b.height).abs() < 0.5
    };
    // The count's text changes with the width, so its own width comes from
    // the label shown; its height is one line at any width.
    let label = app.bar_count_label(
        &flag_label(Flag::Favorite, app.flag_all(Flag::Favorite)),
        &flag_label(Flag::Hidden, app.flag_all(Flag::Hidden)),
    );
    let count_whole = (count.height - own_count.height).abs() < 0.5
        && (count.width - (label_width(&label) + 2.0 * COUNT_PADDING)).abs() < 0.5;
    let sized = count_whole && found.iter().all(|(id, bounds)| same(*bounds, own[id]));
    let order = [
        TAGS_BUTTON_ID,
        crate::bulk_progress::BUTTON_ID,
        FAVORITE_BUTTON_ID,
        HIDE_BUTTON_ID,
        CLEAR_ID,
    ];
    let spaced = (found[TAGS_BUTTON_ID].x - (count.x + count.width) - 8.0).abs() < 0.5
        && order.windows(2).all(|pair| {
            let (left, right) = (found[pair[0]], found[pair[1]]);
            (right.x - (left.x + left.width) - 8.0).abs() < 0.5
        });
    let clear = found[CLEAR_ID];
    sized && spaced && clear.x + clear.width + BAR_PADDING <= width - 16.0
}

#[test]
fn the_bar_fits_the_minimum_window_with_its_widest_labels_and_four_digits() {
    let minimum = crate::app_window::live_min_size().width;
    // Every marked game favorited and hidden, so the bar reads Unfavorite
    // and Show, its widest labels.
    let all = ["alpha", "bravo", "charlie"];
    let (_root, mut app) = flagged_library(&all, &all);
    show_hidden(&mut app);
    for count in [10, 100, 1000, 9999] {
        app.marked = (3..count).map(|index| format!("game-{index:04}")).collect();
        for name in ["alpha", "bravo", "charlie"] {
            app.marked.insert(name.into());
        }
        let marked = app.marked.len();
        assert_eq!(marked, count);
        assert!(app.flag_all(Flag::Favorite) && app.flag_all(Flag::Hidden));
        let width = bar_width(&marked.to_string(), "Unfavorite", "Show");
        assert!(
            bar_whole(&mut app, minimum),
            "{marked} marked, {width} wide"
        );
        assert_eq!(
            app.bar_count_label("Unfavorite", "Show"),
            marked.to_string()
        );
    }
}

#[test]
fn the_count_switches_at_the_width_where_the_whole_label_fits() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let full = bar_width("3 selected", "Favorite", "Hide");
    // Exactly the bar and the two margins, and a hundredth less.
    let edge = full + 32.0;
    for (width, label) in [(edge, "3 selected"), (edge - 0.01, "3")] {
        app.window_size = iced::Size::new(width, 500.0);
        assert_eq!(app.bar_count_label("Favorite", "Hide"), label, "at {width}");
        assert!(bar_whole(&mut app, width), "at {width}");
    }
}

/// The bounds of each of the bar's focusable controls in the laid out window.
fn bar_bounds(app: &App) -> std::collections::BTreeMap<&'static str, Rectangle> {
    struct Bounds(std::sync::Arc<std::sync::Mutex<Vec<(iced::widget::Id, Rectangle)>>>);
    impl iced::advanced::widget::Operation for Bounds {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn focusable(
            &mut self,
            id: Option<&iced::widget::Id>,
            bounds: Rectangle,
            _state: &mut dyn iced::advanced::widget::operation::Focusable,
        ) {
            if let Some(id) = id {
                self.0.lock().unwrap().push((id.clone(), bounds));
            }
        }
    }
    let seen = std::sync::Arc::default();
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    laid.run(Box::new(Bounds(std::sync::Arc::clone(&seen))));
    let seen = seen.lock().unwrap();
    [
        TAGS_BUTTON_ID,
        crate::bulk_progress::BUTTON_ID,
        FAVORITE_BUTTON_ID,
        HIDE_BUTTON_ID,
        CLEAR_ID,
    ]
    .into_iter()
    .map(|name| {
        let id = iced::widget::Id::new(name);
        let bounds = seen
            .iter()
            .find(|(seen, _)| *seen == id)
            .unwrap_or_else(|| panic!("{name} is drawn"))
            .1;
        (name, bounds)
    })
    .collect()
}

// Selection when a batch hides the selected card.

#[test]
fn hiding_the_selected_marked_card_hands_the_panel_to_the_next_one_that_stays() {
    let (_root, mut app) = flagged_library(&[], &[]);
    app.clear_marks();
    app.toggle_mark("alpha");
    app.toggle_mark("bravo");
    let _ = app.select_card("bravo".into());
    assert!(app.panel_open);
    let task = flag_event(&mut app, Flag::Hidden);
    // alpha went too, so the card after bravo that stays is charlie.
    assert_eq!(shown(&app), ["charlie", "delta"]);
    assert_eq!(app.selected.as_deref(), Some("charlie"));
    assert!(app.panel_open);
    finish(&mut app, task);
    assert_eq!(app.selected.as_deref(), Some("charlie"));
}

#[test]
fn hiding_the_last_cards_selection_falls_back_to_the_last_one_shown() {
    let (_root, mut app) = flagged_library(&[], &[]);
    app.clear_marks();
    app.toggle_mark("charlie");
    app.toggle_mark("delta");
    let _ = app.select_card("charlie".into());
    let _ = flag_event(&mut app, Flag::Hidden);
    assert_eq!(shown(&app), ["alpha", "bravo"]);
    assert_eq!(app.selected.as_deref(), Some("bravo"));
}

#[test]
fn hiding_marked_cards_leaves_a_selection_outside_the_batch_alone() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let _ = app.select_card("delta".into());
    let _ = flag_event(&mut app, Flag::Hidden);
    assert_eq!(shown(&app), ["delta"]);
    assert_eq!(app.selected.as_deref(), Some("delta"));
    assert!(app.panel_open);
}

#[test]
fn hiding_every_shown_card_closes_the_panel() {
    let (_root, mut app) = flagged_library(&[], &[]);
    app.toggle_mark("delta");
    let _ = app.select_card("bravo".into());
    let _ = flag_event(&mut app, Flag::Hidden);
    assert!(shown(&app).is_empty());
    assert!(app.selected.is_none());
    assert!(!app.panel_open);
}

#[test]
fn showing_and_favoriting_never_move_the_selection() {
    let (_root, mut app) = flagged_library(&[], &["alpha", "bravo", "charlie"]);
    show_hidden(&mut app);
    for name in ["alpha", "bravo", "charlie"] {
        app.toggle_mark(name);
    }
    let _ = app.select_card("bravo".into());
    assert!(app.flag_all(Flag::Hidden));
    // All three start hidden, so this press is Show.
    let _ = flag_event(&mut app, Flag::Hidden);
    assert_eq!(app.selected.as_deref(), Some("bravo"));
    let _ = flag_event(&mut app, Flag::Hidden);
    // Hidden again with hidden games shown: still in view, still selected.
    assert_eq!(app.selected.as_deref(), Some("bravo"));
    let _ = flag_event(&mut app, Flag::Favorite);
    assert_eq!(app.selected.as_deref(), Some("bravo"));
    assert!(app.panel_open);
}

// Failures, pending maps, the cache, and labels.

#[test]
fn a_mixed_failure_rolls_back_only_the_games_written_and_counts_them() {
    let (_root, mut app) = flagged_library(&["alpha"], &[]);
    fs::remove_file(app.paths.library_file()).unwrap();
    fs::create_dir_all(app.paths.library_file()).unwrap();
    let task = flag_event(&mut app, Flag::Favorite);
    finish(&mut app, task);
    assert!(flagged(&app, "alpha", Flag::Favorite), "was one already");
    assert!(!flagged(&app, "bravo", Flag::Favorite));
    assert!(!flagged(&app, "charlie", Flag::Favorite));
    // As with tags, the count is of the games the batch wrote, not of the
    // marked ones: alpha needed nothing.
    let text = notice(&app).unwrap();
    assert!(
        text.starts_with("Couldn't favorite 2 of 2 (bravo, charlie): "),
        "{text}"
    );
    assert_eq!(app.marked.len(), 3);
}

/// Runs the single-game write `task` starts and hands the reply back.
fn finish_single(app: &mut App, task: Task<Message>) {
    let is_single = |message: &Message| {
        matches!(
            message,
            Message::Mark(crate::library_actions::Event::Saved(_))
        )
    };
    for reply in run_counting(task, false, 1, is_single)
        .messages
        .into_iter()
        .filter(is_single)
    {
        let _ = app.update(reply);
    }
}

#[test]
fn a_batch_and_a_single_toggle_pending_together_both_survive_a_rescan() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let batch = flag_event(&mut app, Flag::Favorite);
    let single = app.update(Message::Mark(crate::library_actions::Event::Toggle(
        "delta".into(),
        Flag::Hidden,
    )));
    assert!(app.tag_writes.get_flag("alpha", Flag::Favorite).is_some());
    assert!(app.tag_writes.get_flag("delta", Flag::Hidden).is_some());
    // A read from before either write landed.
    let _ = app.update(Message::Loaded(Ok(library())));
    for name in ["alpha", "bravo", "charlie"] {
        assert!(flagged(&app, name, Flag::Favorite), "{name}");
    }
    assert!(flagged(&app, "delta", Flag::Hidden));
    // And a rescan that started before both finished.
    let stale = crate::rescan::Scan {
        revisions: app.shown.revisions(),
        library: Some(Ok(library())),
        ..Default::default()
    };
    finish(&mut app, batch);
    finish_single(&mut app, single);
    assert!(!app.tag_writes.pending());
    let _ = app.update(Message::Rescanned(Box::new(stale)));
    for name in ["alpha", "bravo", "charlie"] {
        assert!(flagged(&app, name, Flag::Favorite), "{name}");
        assert!(entry(&app, name).favorite, "{name}");
    }
    assert!(flagged(&app, "delta", Flag::Hidden));
    assert!(entry(&app, "delta").hidden);
}

/// The replies of the writes `task` started, from a card or the bar, once
/// they've run.
fn replies(task: Task<Message>) -> Vec<Message> {
    let is_reply = |message: &Message| {
        is_saved(message)
            || matches!(
                message,
                Message::Mark(crate::library_actions::Event::Saved(_))
            )
    };
    run_counting(task, false, 0, is_reply)
        .messages
        .into_iter()
        .filter(is_reply)
        .collect()
}

#[test]
fn the_last_choice_wins_when_a_card_and_the_bar_change_one_game() {
    for flag in [Flag::Favorite, Flag::Hidden] {
        for bar_last in [true, false] {
            let (_root, mut app) = flagged_library(&[], &[]);
            show_hidden(&mut app);
            app.clear_marks();
            app.toggle_mark("alpha");
            let press = |app: &mut App, bar: bool| {
                if bar {
                    flag_event(app, flag)
                } else {
                    app.update(Message::Mark(crate::library_actions::Event::Toggle(
                        "alpha".into(),
                        flag,
                    )))
                }
            };
            // On from one, then off from the other before the first landed.
            let first = press(&mut app, !bar_last);
            assert!(flagged(&app, "alpha", flag));
            let last = press(&mut app, bar_last);
            assert!(!flagged(&app, "alpha", flag));
            assert!(
                replies(last).is_empty(),
                "{flag:?}, bar last: {bar_last}: it waits for the first write"
            );
            let mut waiting = replies(first);
            assert_eq!(waiting.len(), 1);
            while let Some(reply) = waiting.pop() {
                let next = app.update(reply);
                waiting.extend(replies(next));
            }
            assert!(!app.tag_writes.pending());
            let entry = entry(&app, "alpha");
            let on_disk = match flag {
                Flag::Favorite => entry.favorite,
                Flag::Hidden => entry.hidden,
            };
            assert!(!on_disk, "{flag:?}, bar last: {bar_last}");
            assert!(
                !flagged(&app, "alpha", flag),
                "{flag:?}, bar last: {bar_last}"
            );
        }
    }
}

#[test]
fn a_flag_batch_rereads_the_rescan_cache_once_whether_it_saved_or_not() {
    let (_root, mut app) = flagged_library(&[], &[]);
    let reads = app.shown.library_reads();
    let task = flag_event(&mut app, Flag::Favorite);
    assert_eq!(app.shown.library_reads(), reads, "not on the UI thread");
    finish(&mut app, task);
    assert_eq!(app.shown.library_reads(), reads + 1, "one per batch");

    let reads = app.shown.library_reads();
    fs::remove_file(app.paths.library_file()).unwrap();
    fs::create_dir_all(app.paths.library_file()).unwrap();
    let task = flag_event(&mut app, Flag::Favorite);
    finish(&mut app, task);
    assert!(notice(&app).is_some());
    assert_eq!(app.shown.library_reads(), reads + 1);

    // A tag batch doesn't touch library.toml's cache.
    let reads = app.shown.library_reads();
    let _ = open(&mut app);
    let task = toggle(&mut app, "rpg");
    finish(&mut app, task);
    assert_eq!(app.shown.library_reads(), reads);
}

#[test]
fn the_button_reads_unfavorite_as_soon_as_the_press_changes_the_cards() {
    let (_root, mut app) = flagged_library(&["alpha"], &[]);
    let width = |app: &App| bar_bounds(app)[FAVORITE_BUTTON_ID].width;
    let before = width(&app);
    assert_eq!(
        flag_label(Flag::Favorite, app.flag_all(Flag::Favorite)),
        "Favorite"
    );
    let task = flag_event(&mut app, Flag::Favorite);
    // The reply hasn't come back.
    assert!(app.tag_writes.get_flag("bravo", Flag::Favorite).is_some());
    assert!(app.flag_all(Flag::Favorite));
    assert_eq!(
        flag_label(Flag::Favorite, app.flag_all(Flag::Favorite)),
        "Unfavorite"
    );
    assert!(width(&app) > before, "the drawn label is the longer one");
    finish(&mut app, task);
    assert!(app.flag_all(Flag::Favorite));
}

#[test]
fn the_marked_cards_come_in_name_order_whatever_order_the_cards_are_in() {
    let mut app = crate::tests::app();
    app.cards = ["delta", "alpha", "charlie", "bravo"]
        .into_iter()
        .map(|name| tagged(name, &[]))
        .collect();
    app.marked = names(&["delta", "bravo", "alpha"]);
    let marked: Vec<&str> = app
        .marked_cards()
        .iter()
        .map(|card| card.name.as_str())
        .collect();
    assert_eq!(marked, ["alpha", "bravo", "delta"]);
}
