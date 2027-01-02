use std::fs;

use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::text_editor::Edit;

use super::*;
use crate::panel_progress::tests::opened;
use crate::sort_control::tests::{answers, focus_after, run_counting};

const ADDED: &str = "2026-11-02T18:04:11Z";

/// `opened`, with `name`'s entry in the file holding `notes` and the card
/// read from it, as a load would leave it.
fn with_notes(name: &str, notes: Option<&str>) -> (tempfile::TempDir, App) {
    let (root, mut app) = opened(name);
    let mut text = format!("[environments.{name}]\nadded = {ADDED}\n");
    if let Some(notes) = notes {
        text.push_str(&format!("notes = {notes:?}\n"));
    }
    fs::write(app.paths.library_file(), text).unwrap();
    let card = app.cards.iter_mut().find(|card| card.name == name).unwrap();
    card.added = Some(ADDED.parse().unwrap());
    card.notes = notes.map(Arc::from);
    (root, app)
}

/// `with_notes` with the dialog open on `name`.
fn editing(name: &str, notes: Option<&str>) -> (tempfile::TempDir, App) {
    let (root, mut app) = with_notes(name, notes);
    let _ = app.update(Message::Notes(Event::Open(name.into())));
    assert!(app.notes.is_some());
    (root, app)
}

fn draft(app: &App) -> &Draft {
    app.notes.as_ref().expect("the dialog is open")
}

fn text_of(app: &App) -> String {
    draft(app).text()
}

/// Types `text` at the end, as the editor would.
fn type_text(app: &mut App, text: &str) {
    let _ = app.update(Message::Notes(Event::Edit(Action::Move(
        iced::widget::text_editor::Motion::DocumentEnd,
    ))));
    let _ = app.update(Message::Notes(Event::Edit(Action::Edit(Edit::Paste(
        Arc::new(text.to_owned()),
    )))));
}

fn stored(app: &App, name: &str) -> Option<Arc<str>> {
    wineo_core::library::load(&app.paths)
        .environments
        .get(name)
        .and_then(|entry| entry.notes.clone())
}

fn is_saved(message: &Message) -> bool {
    matches!(message, Message::Notes(Event::Saved(..)))
}

/// Runs the save `task` started and hands its result back.
fn finish(app: &mut App, task: Task<Message>) {
    for message in run_counting(task, false, 1, is_saved).messages {
        if is_saved(&message) {
            let _ = app.update(message);
        }
    }
}

/// Runs what `task` asks of the window and hands back each message, as the
/// runtime would.
fn settle(app: &mut App, task: Task<Message>) {
    for message in answers(app, task) {
        let next = app.update(message);
        settle(app, next);
    }
}

fn press(app: &mut App, key: Key, modifiers: Modifiers, status: iced::event::Status) {
    let task = app.update(Message::Key(key, modifiers, status));
    settle(app, task);
}

fn press_named(app: &mut App, named: Named, modifiers: Modifiers) {
    press(
        app,
        Key::Named(named),
        modifiers,
        iced::event::Status::Ignored,
    );
}

fn key_event(key: Key, modifiers: Modifiers, text: Option<&str>) -> iced::Event {
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

/// A key press as the window delivers it with `focus` focused: through
/// the widgets first, whose messages run, then to the app's key handler
/// with whether a widget captured it.
fn type_key(
    app: &mut App,
    focus: &'static str,
    key: Key,
    modifiers: Modifiers,
    text: Option<&str>,
) -> Vec<Message> {
    let event = key_event(key.clone(), modifiers, text);
    let (messages, status) = {
        let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
        laid.run(Box::new(
            iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(focus)),
        ));
        laid.event_with_status(&event, iced::mouse::Cursor::Unavailable)
    };
    for message in messages.clone() {
        let task = app.update(message);
        settle(app, task);
    }
    press(app, key, modifiers, status);
    messages
}

fn character(app: &mut App, focus: &'static str, typed: &str, modifiers: Modifiers) {
    let text = (!crate::modifiers::primary(modifiers)).then_some(typed);
    let _ = type_key(app, focus, Key::Character(typed.into()), modifiers, text);
}

/// A removed environment, so there's an Undo toast.
fn with_toast(app: &mut App) {
    let config = app.paths.environment_config("gone");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "kind = 'native'\n").unwrap();
    let entry = wineo_core::trash::remove(&app.paths, "gone", false).unwrap();
    app.toast = Some(crate::removal::Toast::new(entry));
}

fn focused_after(app: &App, task: Task<Message>) -> Vec<iced::widget::Id> {
    let operations = run_counting(task, true, 0, is_saved).operations;
    focus_after(app, operations).focused()
}

fn texts(app: &App) -> Vec<String> {
    crate::layout_probe::texts(app.view(), app.window_size)
}

// The panel's block.

#[test]
fn the_panel_offers_add_notes_or_shows_them_with_edit() {
    let (_root, app) = with_notes("bravo", None);
    let shown = texts(&app);
    assert!(shown.contains(&"Add notes".to_owned()), "{shown:?}");
    assert!(!shown.contains(&"Edit".to_owned()));
    let (_root, app) = with_notes("charlie", Some("Stuck on the third boss.\nTry the shield."));
    let shown = texts(&app);
    assert!(shown.contains(&"Notes".to_owned()), "{shown:?}");
    assert!(shown.contains(&"Edit".to_owned()));
    assert!(shown.contains(&"Stuck on the third boss.\nTry the shield.".to_owned()));
    assert!(!shown.contains(&"Add notes".to_owned()));
}

#[test]
fn long_notes_are_cut_to_about_eight_lines_in_the_panel() {
    let notes = (1..=30)
        .map(|line| format!("Line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (_root, app) = with_notes("bravo", Some(&notes));
    let card = app.cards.iter().find(|card| card.name == "bravo").unwrap();
    let mut block = app.notes_block(card);
    let node = crate::layout_probe::layout(&mut block, iced::Size::new(388.0, 2000.0));
    let notes_box = crate::layout_probe::bounds_at(&node, &[1]);
    assert!(
        notes_box.height <= PANEL_NOTES_HEIGHT + 0.5,
        "{notes_box:?}"
    );
    assert!(
        notes_box.height > PANEL_NOTES_HEIGHT - 20.0,
        "{notes_box:?}"
    );
}

#[test]
fn the_panel_draws_long_notes_cut_with_an_ellipsis() {
    let notes = (1..=30)
        .map(|line| format!("Line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let width = 388.0;
    let cut = crate::tile_title::clamp(&notes, width, 14.0, iced::Font::DEFAULT, PANEL_NOTES_LINES)
        .expect("too long for the panel");
    assert!(cut.ends_with("Line 8..."), "{cut:?}");
    // The cut fits, so a card holding it draws it as it is.
    let draw = |notes: &str| {
        let (_root, app) = with_notes("bravo", Some(notes));
        let card = app.cards.iter().find(|card| card.name == "bravo").unwrap();
        let mut block = app.notes_block(card);
        crate::layout_probe::render(&mut block, iced::Size::new(width, 240.0))
    };
    assert!(draw(&notes) == draw(&cut), "the panel drew the notes uncut");
}

#[test]
fn add_notes_opens_the_dialog_with_the_editor_focused() {
    let (_root, mut app) = with_notes("bravo", None);
    let messages = crate::library_states::tests::press_control(&app, PANEL_BUTTON_ID);
    assert!(matches!(
        messages.as_slice(),
        [Message::Notes(Event::Open(name))] if name == "bravo"
    ));
    let task = app.update(messages.into_iter().next().unwrap());
    assert_eq!(draft(&app).name, "bravo");
    assert_eq!(draft(&app).title, "Bravo");
    assert_eq!(text_of(&app), "");
    assert_eq!(
        focused_after(&app, task),
        [iced::widget::Id::new(EDITOR_ID)]
    );
    // The panel stays behind it.
    assert!(app.panel_open && !app.panel_hidden());
    assert!(texts(&app).contains(&"Bravo".to_owned()));
}

#[test]
fn edit_opens_on_the_stored_notes() {
    let (_root, app) = editing("bravo", Some("one\ntwo"));
    assert_eq!(text_of(&app), "one\ntwo");
    assert_eq!(draft(&app).from.as_deref(), Some("one\ntwo"));
    assert!(!draft(&app).changed());
}

// Keys.

#[test]
fn letters_space_slash_and_undo_change_only_the_text() {
    let (_root, mut app) = editing("bravo", None);
    with_toast(&mut app);
    let selected = app.selected.clone();
    for typed in ["f", "F", "r", "/"] {
        character(&mut app, EDITOR_ID, typed, Modifiers::empty());
    }
    let _ = type_key(
        &mut app,
        EDITOR_ID,
        Key::Named(Named::Space),
        Modifiers::empty(),
        Some(" "),
    );
    character(&mut app, EDITOR_ID, "z", Modifiers::COMMAND);
    assert_eq!(text_of(&app), "fFr/ ");
    // F favorites, R picks at random, Space marks, / focuses search, and
    // Ctrl+Z brings back what the toast names. None of them did.
    assert!(app.cards.iter().all(|card| !card.favorite));
    assert!(!app.tag_writes.pending());
    assert_eq!(app.selected, selected);
    assert!(app.marked.is_empty());
    assert!(!app.search_focused);
    assert!(app.change.is_none());
    assert!(app.toast.as_ref().unwrap().trashed().is_some());
    assert!(app.notes.is_some());
}

#[test]
fn ctrl_digits_delete_and_undo_do_nothing_behind_the_dialog() {
    let (_root, mut app) = editing("bravo", None);
    with_toast(&mut app);
    // The shortcut layer takes Ctrl+2 before the editor and asks for the
    // section, which the dialog refuses.
    let messages = type_key(
        &mut app,
        EDITOR_ID,
        Key::Character("2".into()),
        Modifiers::COMMAND,
        None,
    );
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::Section(_)))
    );
    assert_eq!(app.section, crate::sidebar::Section::Library);
    // Delete with a button focused, which the editor doesn't take.
    let _ = type_key(
        &mut app,
        CANCEL_ID,
        Key::Named(Named::Delete),
        Modifiers::empty(),
        None,
    );
    assert!(app.removal.is_none());
    // Ctrl+Z with the toast up: the shortcut layer leaves it alone.
    let messages = type_key(
        &mut app,
        CANCEL_ID,
        Key::Character("z".into()),
        Modifiers::COMMAND,
        None,
    );
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, Message::Undo)),
        "{messages:?}"
    );
    assert!(app.change.is_none());
    assert!(app.notes.is_some());
    assert_eq!(text_of(&app), "");
}

#[test]
fn the_editor_swallows_the_dialog_keys_and_nothing_else() {
    let (_root, app) = editing("bravo", None);
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    laid.run(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(EDITOR_ID)),
    ));
    for (key, modifiers) in [
        (Key::Named(Named::Escape), Modifiers::empty()),
        (Key::Named(Named::Tab), Modifiers::empty()),
        (Key::Named(Named::Tab), Modifiers::SHIFT),
        (Key::Named(Named::Enter), Modifiers::COMMAND),
    ] {
        let event = key_event(key.clone(), modifiers, None);
        let (messages, status) = laid.event_with_status(&event, iced::mouse::Cursor::Unavailable);
        assert!(messages.is_empty(), "{key:?}: {messages:?}");
        assert_eq!(status, iced::event::Status::Captured, "{key:?}");
    }
    // Escape didn't unfocus it.
    assert_eq!(laid.focused(), [iced::widget::Id::new(EDITOR_ID)]);
    // Not focused, it leaves them to whatever is.
    laid.run(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(CANCEL_ID)),
    ));
    let event = key_event(Key::Named(Named::Escape), Modifiers::empty(), None);
    let (_, status) = laid.event_with_status(&event, iced::mouse::Cursor::Unavailable);
    assert_eq!(status, iced::event::Status::Ignored);
    laid.run(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(EDITOR_ID)),
    ));
    // Enter is a new line.
    let event = key_event(Key::Named(Named::Enter), Modifiers::empty(), None);
    let messages = laid.event(&event);
    assert!(matches!(
        messages.as_slice(),
        [Message::Notes(Event::Edit(Action::Edit(Edit::Enter)))]
    ));
}

#[test]
fn ctrl_enter_saves_and_closes() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "Stuck on the third boss.");
    let task = app.update(Message::Key(
        Key::Named(Named::Enter),
        Modifiers::COMMAND,
        iced::event::Status::Captured,
    ));
    assert!(draft(&app).saving.is_some());
    assert!(app.notes_saving());
    finish(&mut app, task);
    assert!(app.notes.is_none());
    assert_eq!(
        stored(&app, "bravo").as_deref(),
        Some("Stuck on the third boss.")
    );
    let card = app.cards.iter().find(|card| card.name == "bravo").unwrap();
    assert_eq!(card.notes.as_deref(), Some("Stuck on the third boss."));
}

#[test]
fn the_save_button_saves() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "Needs the 4 GB patch.");
    let messages = crate::library_states::tests::press_control(&app, SAVE_ID);
    assert!(matches!(messages.as_slice(), [Message::Notes(Event::Save)]));
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(app.notes.is_none());
    assert_eq!(
        stored(&app, "bravo").as_deref(),
        Some("Needs the 4 GB patch.")
    );
}

#[test]
fn the_next_compare_starts_from_the_stored_form() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "\n\n  hello\n\n\n");
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert_eq!(stored(&app, "bravo").as_deref(), Some("  hello"));
    let card = app.cards.iter().find(|card| card.name == "bravo").unwrap();
    assert_eq!(card.notes.as_deref(), Some("  hello"), "not the raw text");
    // Edited again, the save compares against what's stored, so it isn't
    // refused as changed elsewhere.
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    assert_eq!(draft(&app).from.as_deref(), Some("  hello"));
    type_text(&mut app, " again");
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(app.notes.is_none(), "{:?}", app.notes);
    assert_eq!(stored(&app, "bravo").as_deref(), Some("  hello again"));
}

#[test]
fn escape_without_changes_closes_and_with_changes_asks() {
    let (_root, mut app) = editing("bravo", Some("one"));
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(app.notes.is_none());
    assert!(app.panel_open, "Escape closed only the dialog");

    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    type_text(&mut app, " two");
    let task = app.update(Message::Key(
        Key::Named(Named::Escape),
        Modifiers::empty(),
        iced::event::Status::Captured,
    ));
    assert!(draft(&app).asking);
    assert!(texts(&app).contains(&discard_question()));
    // Keep editing is the default.
    assert_eq!(focused_after(&app, task), [iced::widget::Id::new(KEEP_ID)]);
    // Escape there keeps editing.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(!draft(&app).asking);
    assert_eq!(text_of(&app), "one two");
    // So does Keep editing.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    let _ = app.update(Message::Notes(Event::KeepEditing));
    assert!(!draft(&app).asking);
    // Discard throws the text away and writes nothing.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    let _ = app.update(Message::Notes(Event::Discard));
    assert!(app.notes.is_none());
    assert_eq!(stored(&app, "bravo").as_deref(), Some("one"));
    assert!(app.panel_open);
}

#[test]
fn cancel_asks_the_same_way() {
    let (_root, mut app) = editing("bravo", None);
    let _ = app.update(Message::Notes(Event::Cancel));
    assert!(app.notes.is_none());
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    type_text(&mut app, "x");
    let _ = app.update(Message::Notes(Event::Cancel));
    assert!(draft(&app).asking);
}

/// Where focus ends up when `task`'s operations run with `start` focused.
fn focus_from(app: &App, start: &'static str, task: Task<Message>) -> Vec<iced::widget::Id> {
    let operations = run_counting(task, true, 0, is_saved).operations;
    let mut laid = focus_after(app, Vec::new());
    laid.run(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(start)),
    ));
    for operation in operations {
        laid.run(operation);
    }
    laid.focused()
}

#[test]
fn tab_moves_between_the_editor_and_the_buttons() {
    let (_root, mut app) = editing("bravo", None);
    let _ = crate::focus_button::take_cycles();
    let task = app.update(Message::Key(
        Key::Named(Named::Tab),
        Modifiers::empty(),
        iced::event::Status::Captured,
    ));
    assert_eq!(crate::focus_button::take_cycles().len(), 1, "once a press");
    assert_eq!(
        focus_from(&app, EDITOR_ID, task),
        [iced::widget::Id::new(CANCEL_ID)]
    );
    assert_eq!(
        controls(draft(&app)),
        [EDITOR_ID, CANCEL_ID, SAVE_ID],
        "the order Tab walks"
    );
    // Shift+Tab walks back.
    let task = app.update(Message::Key(
        Key::Named(Named::Tab),
        Modifiers::SHIFT,
        iced::event::Status::Ignored,
    ));
    assert_eq!(
        focus_from(&app, EDITOR_ID, task),
        [iced::widget::Id::new(SAVE_ID)]
    );
    // While asking, only the question's buttons.
    type_text(&mut app, "x");
    let _ = app.update(Message::Notes(Event::Cancel));
    assert_eq!(controls(draft(&app)), [KEEP_ID, DISCARD_ID]);
}

fn held_ctrl_enter(app: &mut App, status: iced::event::Status) -> Task<Message> {
    app.update(Message::KeyRepeat(
        Key::Named(Named::Enter),
        Modifiers::COMMAND,
        status,
    ))
}

#[test]
fn a_held_ctrl_enter_saves_once_and_starts_no_game() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "Saved once.");
    // The first save fails, so the dialog stays open under the held key.
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    let save = app.update(Message::Key(
        Key::Named(Named::Enter),
        Modifiers::COMMAND,
        iced::event::Status::Captured,
    ));
    for _ in 0..3 {
        let task = held_ctrl_enter(&mut app, iced::event::Status::Captured);
        assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
    }
    finish(&mut app, save);
    assert!(matches!(draft(&app).problem, Some(Problem::Failed(_))));
    // Fixed, the key still held doesn't save again.
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\n"),
    )
    .unwrap();
    for _ in 0..3 {
        let task = held_ctrl_enter(&mut app, iced::event::Status::Captured);
        assert!(draft(&app).saving.is_none(), "a repeat saved");
        assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
    }
    // A fresh press does, and the key held past the dialog starts nothing,
    // in a library where Enter would start the selected game.
    startable(&mut app, "bravo");
    let save = app.update(Message::Key(
        Key::Named(Named::Enter),
        Modifiers::COMMAND,
        iced::event::Status::Captured,
    ));
    finish(&mut app, save);
    assert!(app.notes.is_none());
    for _ in 0..3 {
        assert!(!starts(&mut app, held_enter(Modifiers::COMMAND)));
    }
    assert_eq!(stored(&app, "bravo").as_deref(), Some("Saved once."));
    // Another key is the Library's again.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(!app.panel_open);
}

#[test]
fn save_is_off_past_the_limit() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, &"x".repeat(3500));
    assert!(!texts(&app).iter().any(|text| text.contains(" / 4,000")));
    type_text(&mut app, &"x".repeat(501));
    assert_eq!(draft(&app).length(), 4001);
    assert!(texts(&app).contains(&"4,001 / 4,000".to_owned()));
    assert!(crate::library_states::tests::press_control(&app, SAVE_ID).is_empty());
    let task = app.update(Message::Key(
        Key::Named(Named::Enter),
        Modifiers::COMMAND,
        iced::event::Status::Captured,
    ));
    assert!(draft(&app).saving.is_none());
    assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
    // Back under it, Save comes back.
    let _ = app.update(Message::Notes(Event::Edit(Action::Edit(Edit::Backspace))));
    assert!(draft(&app).fits());
    assert!(texts(&app).contains(&"4,000 / 4,000".to_owned()));
    assert!(!crate::library_states::tests::press_control(&app, SAVE_ID).is_empty());
}

#[test]
fn hand_written_notes_past_the_limit_open_with_save_off() {
    let long = "y".repeat(4100);
    let (_root, app) = editing("bravo", Some(&long));
    assert_eq!(text_of(&app), long);
    assert!(!draft(&app).fits());
    assert!(crate::library_states::tests::press_control(&app, SAVE_ID).is_empty());
}

#[test]
fn the_count_counts_what_would_be_stored() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, &format!("\n\n{}\r\n\n", "z".repeat(3999)));
    assert_eq!(draft(&app).length(), 3999);
    assert!(draft(&app).fits());
    assert_eq!(thousands(0), "0");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(4000), "4,000");
    assert_eq!(thousands(1_234_567), "1,234,567");
}

#[test]
fn the_count_is_written_as_the_language_writes_it() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, &"z".repeat(3999));
    let shown = || crate::layout_probe::texts(app.view(), iced::Size::new(900.0, 720.0));
    assert!(shown().contains(&"3,999 / 4,000".to_owned()));
    let shown = wineo_l10n::with_language("qaa", shown);
    assert!(shown.contains(&"3.999 / 4.000".to_owned()), "{shown:?}");
}

// Rescans, failures, and changes made elsewhere.

#[test]
fn the_draft_survives_a_rescan_and_a_swap_under_the_name_is_gone() {
    let (_root, mut app) = editing("bravo", Some("old"));
    type_text(&mut app, " notes");
    // A rescan that no longer has the game keeps the dialog as it is.
    let without: Vec<Card> = app
        .cards
        .iter()
        .filter(|card| card.name != "bravo")
        .cloned()
        .collect();
    let _ = app.update(Message::Loaded(Ok(without)));
    assert_eq!(text_of(&app), "old notes");
    // The game is removed and made again under the same name.
    let remade = "2026-12-01T00:00:00Z";
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {remade}\nnotes = \"old\"\n"),
    )
    .unwrap();
    let mut cards = app.cards.clone();
    let mut bravo = crate::tests::card("bravo", wineo_core::runtime::State::Inactive, 0);
    bravo.added = Some(remade.parse().unwrap());
    bravo.notes = Some(Arc::from("old"));
    cards.push(bravo);
    let _ = app.update(Message::Loaded(Ok(cards)));
    assert_eq!(draft(&app).added, Some(ADDED.parse().unwrap()));
    assert_eq!(text_of(&app), "old notes");
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert_eq!(draft(&app).problem, Some(Problem::Gone));
    assert_eq!(text_of(&app), "old notes", "the text stays");
    assert_eq!(stored(&app, "bravo").as_deref(), Some("old"));
    assert!(texts(&app).contains(&"Not saved: it's no longer in the library.".to_owned()));
}

#[test]
fn a_failed_save_keeps_the_text_and_says_why() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "kept");
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(matches!(draft(&app).problem, Some(Problem::Failed(_))));
    assert_eq!(text_of(&app), "kept");
    assert!(
        texts(&app)
            .iter()
            .any(|text| text.starts_with("Couldn't save the notes: "))
    );
    // Fixed, the next save goes through.
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\n"),
    )
    .unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(app.notes.is_none());
}

#[test]
fn notes_changed_elsewhere_offer_reload_and_save_anyway() {
    let (_root, mut app) = editing("bravo", Some("one"));
    type_text(&mut app, " mine");
    let elsewhere = |app: &App, notes: &str| {
        fs::write(
            app.paths.library_file(),
            format!("[environments.bravo]\nadded = {ADDED}\nnotes = {notes:?}\n"),
        )
        .unwrap();
    };
    elsewhere(&app, "theirs");
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert_eq!(
        draft(&app).problem,
        Some(Problem::Changed(Some(Arc::from("theirs"))))
    );
    let shown = texts(&app);
    assert!(shown.contains(&"The notes were changed elsewhere.".to_owned()));
    assert!(shown.contains(&"Reload".to_owned()) && shown.contains(&"Save anyway".to_owned()));
    assert_eq!(stored(&app, "bravo").as_deref(), Some("theirs"));
    // Reload takes the stored notes.
    let messages = crate::library_states::tests::press_control(&app, RELOAD_ID);
    assert!(matches!(
        messages.as_slice(),
        [Message::Notes(Event::Reload)]
    ));
    let _ = app.update(Message::Notes(Event::Reload));
    assert_eq!(text_of(&app), "theirs");
    assert_eq!(draft(&app).from.as_deref(), Some("theirs"));
    assert!(draft(&app).problem.is_none());

    // Save anyway writes over them.
    type_text(&mut app, " and mine");
    elsewhere(&app, "third");
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(matches!(draft(&app).problem, Some(Problem::Changed(_))));
    let messages = crate::library_states::tests::press_control(&app, SAVE_ANYWAY_ID);
    assert!(matches!(
        messages.as_slice(),
        [Message::Notes(Event::SaveAnyway)]
    ));
    let task = app.update(Message::Notes(Event::SaveAnyway));
    finish(&mut app, task);
    assert!(app.notes.is_none());
    assert_eq!(stored(&app, "bravo").as_deref(), Some("theirs and mine"));
}

// Quitting.

#[test]
fn quitting_with_changed_notes_asks_first() {
    let (_root, mut app) = editing("bravo", None);
    // Unchanged, nothing is asked.
    assert!(!app.notes_unsaved());
    type_text(&mut app, "typed");
    let task = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt && app.close_notes);
    assert!(!app.closing && !app.exiting);
    assert!(texts(&app).contains(&discard_question()));
    assert!(texts(&app).contains(&"Keep editing".to_owned()));
    assert_eq!(
        focused_after(&app, task),
        [iced::widget::Id::new(QUIT_KEEP_ID)]
    );
    // Escape keeps editing, and goes no further.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(!app.close_prompt && !app.close_notes);
    assert!(!draft(&app).asking);
    assert_eq!(text_of(&app), "typed");
    // Keep editing does the same.
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    let _ = app.update(Message::Notes(Event::QuitKeep));
    assert!(!app.close_prompt && app.notes.is_some());
    // Discard quits.
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    let _ = app.update(Message::Notes(Event::QuitDiscard));
    assert!(app.notes.is_none());
    assert!(app.exiting);
    assert_eq!(stored(&app, "bravo"), None);
}

#[test]
fn quitting_with_unchanged_notes_just_quits() {
    let (_root, mut app) = editing("bravo", Some("same"));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(!app.close_notes);
    assert!(app.exiting);
}

#[test]
fn a_save_in_flight_holds_the_close_and_is_named() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "landing");
    let task = app.update(Message::Notes(Event::Save));
    assert!(app.library_writes_pending());
    assert_eq!(app.abandoned_work(), ["saving notes"]);
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    // The text is being saved, so nothing is asked; the quit waits on it
    // without starting to leave, and takes the input meanwhile.
    assert!(!app.close_notes);
    assert!(app.close_prompt && app.close_quietly && app.input_covered());
    assert!(!app.closing && !app.exiting);
    finish(&mut app, task);
    assert!(!app.library_writes_pending());
    assert_eq!(stored(&app, "bravo").as_deref(), Some("landing"));
    assert!(app.exiting, "stored, so the quit goes on");
}

#[test]
fn the_editor_takes_no_typing_while_saving() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "first");
    let _ = app.update(Message::Notes(Event::Save));
    type_text(&mut app, " late");
    assert_eq!(text_of(&app), "first");
    // Nor do Escape and Cancel throw the save away.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    let _ = app.update(Message::Notes(Event::Cancel));
    assert!(app.notes.is_some() && !draft(&app).asking);
}

// One test per hand-kept gate (plan 0076, "The notes dialog").

#[test]
fn gate_library_keys_and_the_controller() {
    let (_root, mut app) = editing("bravo", None);
    assert!(app.dialog_open());
    let _ = app.handle_key(Key::Character("f".into()), Modifiers::empty(), false, false);
    assert!(!app.cards[1].favorite);
    // Without the dialog the same key favorites.
    app.notes = None;
    let _ = app.handle_key(Key::Character("f".into()), Modifiers::empty(), false, false);
    assert!(app.cards[1].favorite);
}

#[test]
fn gate_the_sidebar_and_ctrl_digits() {
    let (_root, mut app) = editing("bravo", None);
    let _ = app.update(Message::Section(crate::sidebar::Section::Trash));
    assert_eq!(app.section, crate::sidebar::Section::Library);
    app.notes = None;
    let _ = app.update(Message::Section(crate::sidebar::Section::Trash));
    assert_eq!(app.section, crate::sidebar::Section::Trash);
}

#[test]
fn gate_mouse_input_behind_it() {
    let (_root, mut app) = editing("bravo", None);
    assert!(app.input_covered());
    let _ = app.update(Message::Select("alpha".into()));
    assert_eq!(app.selected.as_deref(), Some("bravo"));
    let _ = app.update(Message::Mark(crate::library_actions::Event::Toggle(
        "bravo".into(),
        crate::library_actions::Flag::Favorite,
    )));
    assert!(!app.cards[1].favorite);
    // Nor can the panel open the menu or the dialog again.
    let _ = app.update(Message::Progress(crate::panel_progress::Event::ToggleMenu));
    assert!(app.progress_menu.is_none());
    app.notes = None;
    let _ = app.update(Message::Select("alpha".into()));
    assert_eq!(app.selected.as_deref(), Some("alpha"));
}

#[test]
fn gate_undo_the_toast_and_opening_remove() {
    let (_root, mut app) = editing("bravo", None);
    with_toast(&mut app);
    // The shortcut layer has no Undo to send.
    let messages = type_key(
        &mut app,
        EDITOR_ID,
        Key::Character("z".into()),
        Modifiers::COMMAND,
        None,
    );
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, Message::Undo))
    );
    // Undo itself refuses.
    let _ = app.update(Message::Undo);
    assert!(app.change.is_none());
    // The toast's button is off.
    assert!(crate::library_states::tests::press_control(&app, focus_button::UNDO_ID).is_empty());
    // Remove refuses, from the menu and from Delete.
    let _ = app.update(Message::Remove("bravo".into()));
    assert!(app.removal.is_none());
    let _ = app.update(Message::RemoveFocus(
        iced::event::Status::Ignored,
        false,
        false,
    ));
    assert!(app.removal.is_none());
    assert_eq!(text_of(&app), "");

    // Without the dialog each goes through.
    app.notes = None;
    assert!(!crate::library_states::tests::press_control(&app, focus_button::UNDO_ID).is_empty());
    let _ = app.update(Message::RemoveFocus(
        iced::event::Status::Ignored,
        false,
        false,
    ));
    assert!(app.removal.is_some());
    let _ = app.update(Message::CancelRemove);
    let _ = app.update(Message::Remove("bravo".into()));
    assert!(app.removal.is_some());
    let _ = app.update(Message::CancelRemove);
    let _ = app.update(Message::Undo);
    assert!(app.change.is_some());
}

#[test]
fn gate_library_menus() {
    let (_root, mut app) = editing("bravo", None);
    assert!(!app.library_menu_may_open());
    // A menu's late open, which only that check stops.
    let request = app.random_opening.start();
    let _ = app.update(Message::Random(crate::random_pick::Event::OpenUnder(
        request,
        Some(iced::Rectangle::new(
            iced::Point::new(10.0, 10.0),
            iced::Size::new(32.0, 32.0),
        )),
    )));
    assert!(!app.random_menu);
    app.notes = None;
    let request = app.random_opening.start();
    let _ = app.update(Message::Random(crate::random_pick::Event::OpenUnder(
        request,
        Some(iced::Rectangle::new(
            iced::Point::new(10.0, 10.0),
            iced::Size::new(32.0, 32.0),
        )),
    )));
    assert!(app.random_menu);
}

#[test]
fn gate_art_tools_the_version_picker_and_checkup() {
    let (_root, mut app) = editing("bravo", None);
    let mut gog = crate::tests::card("gog-game", wineo_core::runtime::State::Inactive, 0);
    gog.kind = Some(crate::library::CardKind::Wine);
    gog.gog = Some(crate::gog_library::GogCard {
        gog_id: Some("1".into()),
        unfinished: false,
        blocked_by: None,
        install: false,
        version: None,
    });
    app.cards.push(gog);
    let blocked = |app: &mut App| {
        let _ = app.open_art("bravo".into());
        assert!(app.art_page.is_none(), "art");
        let _ = app.update(Message::SnapshotsEnvironment("bravo".into()));
        assert!(app.snapshots_page.is_none(), "tools");
        let _ = crate::version_picker::update(
            app,
            crate::version_picker::Event::Open("gog-game".into()),
        );
        assert!(app.version.is_none(), "version picker");
        let _ = crate::checkup::update(
            app,
            crate::checkup::Event::Open(crate::checkup::Scope::Environment("bravo".into())),
        );
        assert!(!app.checkup_visible(), "checkup");
        assert!(app.checkup_key_scope().is_none());
    };
    blocked(&mut app);
    assert!(app.notes.is_some());
    // Each opens without the dialog.
    app.notes = None;
    let _ = crate::checkup::update(
        &mut app,
        crate::checkup::Event::Open(crate::checkup::Scope::Environment("bravo".into())),
    );
    assert!(app.checkup_visible(), "checkup");
    app.close_checkup();
    let _ = crate::version_picker::update(
        &mut app,
        crate::version_picker::Event::Open("gog-game".into()),
    );
    assert!(app.version.is_some(), "version picker");
    app.version = None;
    let _ = app.open_art("bravo".into());
    assert!(app.art_page.is_some(), "art");
    app.art_page = None;
    let _ = app.update(Message::SnapshotsEnvironment("bravo".into()));
    assert!(app.snapshots_page.is_some(), "tools");
}

#[test]
fn gate_drags_end() {
    let (_root, mut app) = with_notes("bravo", None);
    let _ = app.update(Message::Zoom(crate::zoom::Event::Drag(150.0)));
    assert!(app.zooming.dragging());
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    assert!(!app.zooming.dragging());
    assert_eq!(app.view_writes.zoom, Some(150));
}

#[test]
fn gate_the_panel_stays_visible() {
    let (_root, app) = editing("bravo", None);
    assert!(app.panel_open);
    assert!(!app.panel_hidden());
    // Drawn under the dialog.
    assert!(texts(&app).contains(&"Last played".to_owned()));
}

#[test]
fn gate_hiding_for_a_start_keeps_the_dialog() {
    let mut app = crate::tray::tests::example();
    crate::tray::tests::with_tray(&mut app);
    app.desktop.on_start = wineo_core::library::OnStart::Hide;
    let _ = app.update(Message::Notes(Event::Open("celeste".into())));
    type_text(&mut app, "mid-run");
    let _ = app.update(Message::Tray(crate::tray::Event::Play("stardew".into())));
    assert!(app.operation.is_some());
    let _ = app.update(Message::StartFinished(
        "stardew".into(),
        Ok(wineo_core::launch::StartOutcome::Started),
    ));
    assert!(app.main_window.is_none(), "hidden");
    assert_eq!(text_of(&app), "mid-run");
    assert_eq!(draft(&app).name, "celeste");
}

#[test]
fn gate_its_key_arm_comes_after_the_close_prompt_and_keeps_every_key() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    // The close prompt's Escape is the prompt's: the dialog doesn't ask.
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(!app.close_prompt);
    assert!(!draft(&app).asking);
    // Nothing falls through to the Library: Enter would play the panel's
    // game, Delete would ask to remove it, Ctrl+N would open Add, and the
    // arrows would move the selection.
    for (key, modifiers) in [
        (Key::Named(Named::Enter), Modifiers::empty()),
        (Key::Named(Named::Delete), Modifiers::empty()),
        (Key::Character("n".into()), Modifiers::COMMAND),
        (Key::Named(Named::ArrowRight), Modifiers::empty()),
        (Key::Character("a".into()), Modifiers::COMMAND),
    ] {
        press(&mut app, key, modifiers, iced::event::Status::Ignored);
    }
    assert!(app.operation.is_none());
    assert!(app.removal.is_none());
    assert!(app.flow.is_none());
    assert_eq!(app.selected.as_deref(), Some("bravo"));
    assert!(app.marked.is_empty());
    assert_eq!(text_of(&app), "x");
}

#[test]
fn gate_add() {
    let (_root, mut app) = editing("bravo", None);
    let _ = app.update(Message::Add);
    assert!(app.flow.is_none());
    let _ = app.update(Message::Tray(crate::tray::Event::Add));
    assert!(app.flow.is_none());
    assert!(app.notes.is_some());
    app.notes = None;
    let _ = app.update(Message::Add);
    assert!(app.flow.is_some());
}

#[test]
fn open_is_refused_behind_a_dialog() {
    let (_root, mut app) = with_notes("bravo", None);
    let _ = app.update(Message::Remove("bravo".into()));
    assert!(app.removal.is_some());
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    assert!(app.notes.is_none());
}

#[test]
fn only_what_a_save_would_change_counts_as_changed() {
    let (_root, mut app) = editing("bravo", Some("one"));
    // Blank lines a save would drop.
    type_text(&mut app, "\n\n");
    assert!(!draft(&app).changed());
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(app.notes.is_none(), "closed without asking");
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "\n  \n");
    assert!(!draft(&app).changed());
    assert!(!app.notes_unsaved());
}

#[test]
fn it_doesnt_open_while_the_window_closes() {
    let (_root, mut app) = with_notes("bravo", None);
    app.closing = true;
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    assert!(app.notes.is_none());
}

#[test]
fn gate_checkup_keys() {
    let (_root, mut app) = with_notes("bravo", None);
    let _ = crate::checkup::update(
        &mut app,
        crate::checkup::Event::Open(crate::checkup::Scope::Environment("bravo".into())),
    );
    assert!(app.checkup_key_scope().is_some());
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    assert!(app.notes.is_some());
    assert!(app.checkup_key_scope().is_none());
}

#[test]
fn gate_delete() {
    let (_root, mut app) = editing("bravo", None);
    // The Delete key's message, which the window sends whatever is over it.
    let _ = crate::removal::update(
        &mut app,
        Message::RemoveFocus(iced::event::Status::Ignored, false, false),
    );
    assert!(app.removal.is_none());
    app.notes = None;
    let _ = crate::removal::update(
        &mut app,
        Message::RemoveFocus(iced::event::Status::Ignored, false, false),
    );
    assert!(app.removal.is_some());
}

#[test]
fn a_held_escape_closes_the_dialog_and_not_the_panel() {
    let (_root, mut app) = editing("bravo", None);
    press_named(&mut app, Named::Escape, Modifiers::empty());
    assert!(app.notes.is_none());
    for _ in 0..3 {
        let task = app.update(Message::KeyRepeat(
            Key::Named(Named::Escape),
            Modifiers::empty(),
            iced::event::Status::Ignored,
        ));
        settle(&mut app, task);
    }
    assert!(app.panel_open);
}

#[test]
fn closing_to_the_tray_keeps_the_dialog() {
    let mut app = crate::tray::tests::example();
    crate::tray::tests::with_tray(&mut app);
    app.desktop.close = wineo_core::library::CloseWindow::Tray;
    let _ = app.update(Message::Notes(Event::Open("celeste".into())));
    type_text(&mut app, "kept");
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert_eq!(app.main_window, None, "hidden");
    assert!(!app.close_prompt && !app.exiting);
    assert_eq!(text_of(&app), "kept");
}

/// Makes `name` a native game that Play can start.
fn startable(app: &mut App, name: &str) {
    let card = app.cards.iter_mut().find(|card| card.name == name).unwrap();
    card.kind = Some(crate::library::CardKind::Native);
}

fn held_enter(modifiers: Modifiers) -> Message {
    Message::KeyRepeat(
        Key::Named(Named::Enter),
        modifiers,
        iced::event::Status::Ignored,
    )
}

/// Delivers `message` the way the window does, through the focus query the
/// Library's keys wait on, and says whether it started a game. The start's
/// own task never runs, so a start that would fail still shows.
fn starts(app: &mut App, message: Message) -> bool {
    let task = app.update(message);
    for message in answers(app, task) {
        let _ = app.update(message);
    }
    let started = app.operation.is_some();
    assert!(app.panel_error.is_none());
    started
}

#[test]
fn enter_starts_the_selected_game_in_this_fixture() {
    let (_root, mut app) = with_notes("bravo", None);
    startable(&mut app, "bravo");
    assert!(starts(
        &mut app,
        Message::Key(
            Key::Named(Named::Enter),
            Modifiers::empty(),
            iced::event::Status::Ignored
        )
    ));
}

#[test]
fn ctrl_let_go_during_a_held_ctrl_enter_doesnt_leak_enter() {
    let (_root, mut app) = editing("bravo", None);
    startable(&mut app, "bravo");
    type_text(&mut app, "kept");
    let save = app.update(Message::Key(
        Key::Named(Named::Enter),
        Modifiers::COMMAND,
        iced::event::Status::Captured,
    ));
    assert!(!starts(&mut app, held_enter(Modifiers::COMMAND)));
    finish(&mut app, save);
    assert!(app.notes.is_none());
    // Ctrl comes up first; Enter is still held.
    for _ in 0..3 {
        assert!(!starts(&mut app, held_enter(Modifiers::empty())));
    }
    assert_eq!(stored(&app, "bravo").as_deref(), Some("kept"));
}

#[test]
fn ctrl_enter_on_a_focused_button_only_reaches_the_dialog() {
    let ctrl_enter = |app: &mut App, focus: &'static str| {
        type_key(
            app,
            focus,
            Key::Named(Named::Enter),
            Modifiers::COMMAND,
            None,
        )
    };

    // Reload: the typed text isn't replaced; the save is tried once more.
    let (_root, mut app) = editing("bravo", Some("one"));
    type_text(&mut app, " mine");
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\nnotes = \"theirs\"\n"),
    )
    .unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(matches!(draft(&app).problem, Some(Problem::Changed(_))));
    assert!(
        ctrl_enter(&mut app, RELOAD_ID).is_empty(),
        "Reload wasn't pressed"
    );
    assert_eq!(text_of(&app), "one mine");
    assert!(matches!(draft(&app).problem, Some(Problem::Changed(_))));
    assert_eq!(stored(&app, "bravo").as_deref(), Some("theirs"));

    // Cancel with changed text: a save, not the question.
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    assert!(ctrl_enter(&mut app, CANCEL_ID).is_empty());
    assert!(app.notes.is_none());
    assert_eq!(stored(&app, "bravo").as_deref(), Some("x"));

    // Keep editing and Discard under the question: nothing at all, since
    // Save is off while it asks.
    for focus in [KEEP_ID, DISCARD_ID] {
        let (_root, mut app) = editing("bravo", None);
        type_text(&mut app, "x");
        let _ = app.update(Message::Notes(Event::Cancel));
        assert!(ctrl_enter(&mut app, focus).is_empty(), "{focus}");
        assert!(draft(&app).asking, "{focus}");
        assert!(draft(&app).saving.is_none(), "{focus}");
        assert_eq!(text_of(&app), "x", "{focus}");
        assert_eq!(stored(&app, "bravo"), None, "{focus}");
    }

    // The quit prompt's Discard.
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_notes);
    assert!(ctrl_enter(&mut app, QUIT_DISCARD_ID).is_empty());
    assert!(!app.exiting);
    assert_eq!(text_of(&app), "x");
}

/// Makes the next notes save fail one way.
type BreakFile = fn(&App);

#[test]
fn a_save_that_fails_while_a_quit_waits_calls_the_quit_off() {
    let cases: [(&str, BreakFile); 3] = [
        ("changed", |app| {
            fs::write(
                app.paths.library_file(),
                format!("[environments.bravo]\nadded = {ADDED}\nnotes = \"theirs\"\n"),
            )
            .unwrap();
        }),
        ("gone", |app| {
            fs::write(
                app.paths.library_file(),
                "[environments.bravo]\nadded = 2026-12-01T00:00:00Z\n",
            )
            .unwrap();
        }),
        ("failed", |app| {
            fs::write(app.paths.library_file(), "[environments\n").unwrap();
        }),
    ];
    for (case, break_it) in cases {
        let (_root, mut app) = editing("bravo", Some("one"));
        type_text(&mut app, " mine");
        break_it(&app);
        let task = app.update(Message::Notes(Event::Save));
        let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
        assert!(app.close_prompt && !app.closing, "{case}");
        // Asked again, it still waits on the save.
        let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
        assert!(!app.closing && !app.exiting, "{case}");
        finish(&mut app, task);
        assert!(!app.exiting && !app.closing, "{case}");
        assert!(
            !app.close_prompt && !app.close_quietly,
            "{case}: back to the dialog"
        );
        assert_eq!(text_of(&app), "one mine", "{case}");
        assert!(draft(&app).problem.is_some(), "{case}");
        assert!(app.notes_unsaved(), "{case}");
        // The wait's deadline went with it, so the next close asks again.
        assert!(app.close_by.is_none(), "{case}");
        let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
        assert!(app.close_notes && !app.exiting, "{case}");
    }
}

#[test]
fn changed_notes_then_running_work_ask_in_turn() {
    let opened = || {
        let (root, mut app) = editing("bravo", None);
        startable(&mut app, "alpha");
        let _ = app.start_named("alpha".into());
        assert!(app.operation.is_some());
        (root, app)
    };
    let close = |app: &mut App| app.update(app.window_event(iced::window::Event::CloseRequested));

    // The notes first; Keep editing goes back to them.
    let (_root, mut app) = opened();
    type_text(&mut app, "x");
    let _ = close(&mut app);
    assert!(app.close_prompt && app.close_notes);
    let _ = app.update(Message::Notes(Event::QuitKeep));
    assert!(!app.close_prompt && app.notes.is_some());

    // Discard goes on to the running work, which asks too.
    let _ = close(&mut app);
    let _ = app.update(Message::Notes(Event::QuitDiscard));
    assert!(app.notes.is_none());
    assert!(app.close_prompt && !app.close_notes && !app.closing && !app.exiting);
    assert!(
        app.operation
            .as_ref()
            .is_some_and(|operation| !operation.cancelled)
    );
    let _ = app.update(Message::CancelAndClose);
    assert!(app.closing);
}

#[test]
fn the_running_work_prompt_takes_focus_from_the_notes_and_asks_about_them() {
    let (_root, mut app) = editing("bravo", Some("one"));
    startable(&mut app, "alpha");
    let _ = app.start_named("alpha".into());
    // Unchanged notes: only the running work asks.
    let task = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt && !app.close_notes);
    assert!(
        focus_from(&app, EDITOR_ID, task).is_empty(),
        "the editor lost focus"
    );
    // Typing doesn't reach the notes behind it.
    type_text(&mut app, " typed");
    assert_eq!(text_of(&app), "one");
    // Keep working gives the editor its focus back.
    let task = app.update(Message::KeepWorking);
    assert!(!app.close_prompt);
    assert_eq!(
        focus_from(&app, CANCEL_ID, task),
        [iced::widget::Id::new(EDITOR_ID)]
    );

    // The notes changed while the prompt showed, as a save that failed
    // meanwhile leaves them: Cancel and close asks about them first.
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    app.notes.as_mut().unwrap().content = Content::with_text("one changed");
    let task = app.update(Message::CancelAndClose);
    assert!(app.close_prompt && app.close_notes);
    assert!(!app.closing);
    assert!(
        app.operation
            .as_ref()
            .is_some_and(|operation| !operation.cancelled)
    );
    assert_eq!(
        focus_from(&app, EDITOR_ID, task),
        [iced::widget::Id::new(QUIT_KEEP_ID)]
    );
    // Discard comes back to the running work.
    let _ = app.update(Message::Notes(Event::QuitDiscard));
    assert!(app.close_prompt && !app.close_notes && !app.closing);
    let _ = app.update(Message::CancelAndClose);
    assert!(app.closing);
}

#[test]
fn the_editor_is_read_only_while_the_question_shows() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    let _ = app.update(Message::Notes(Event::Cancel));
    assert!(draft(&app).asking);
    type_text(&mut app, "y");
    let _ = app.update(Message::Notes(Event::Edit(Action::SelectAll)));
    assert_eq!(text_of(&app), "x");
    assert!(
        draft(&app).content.selection().is_none(),
        "a click or select did nothing"
    );
    // The editor itself sends nothing.
    let messages = type_key(
        &mut app,
        EDITOR_ID,
        Key::Character("z".into()),
        Modifiers::empty(),
        Some("z"),
    );
    assert!(messages.is_empty(), "{messages:?}");
    assert_eq!(text_of(&app), "x");
    // Keep editing clears the question and gives the editor focus.
    let task = app.update(Message::Notes(Event::KeepEditing));
    assert!(!draft(&app).asking);
    assert_eq!(
        focus_from(&app, KEEP_ID, task),
        [iced::widget::Id::new(EDITOR_ID)]
    );
    type_text(&mut app, "y");
    assert_eq!(text_of(&app), "xy");
}

#[test]
fn keep_editing_on_the_quit_prompt_clears_the_question_too() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    let _ = app.update(Message::Notes(Event::Cancel));
    assert!(draft(&app).asking);
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    let task = app.update(Message::Notes(Event::QuitKeep));
    assert!(!draft(&app).asking);
    assert_eq!(
        focus_from(&app, QUIT_KEEP_ID, task),
        [iced::widget::Id::new(EDITOR_ID)]
    );
}

fn bounds(laid: &mut crate::layout_probe::Laid<'_, Message>, id: &'static str) -> iced::Rectangle {
    let found = Arc::new(std::sync::Mutex::new(None));
    let sink = found.clone();
    laid.run(Box::new(iced::advanced::widget::operation::map(
        crate::library_menu::bounds_of(id),
        move |bounds| *sink.lock().unwrap() = bounds,
    )));
    found.lock().unwrap().expect(id)
}

#[test]
fn the_editor_keeps_its_height_so_it_scrolls_to_the_caret() {
    let (_root, mut app) = editing("bravo", None);
    let height = |app: &App| {
        let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
        bounds(&mut laid, EDITOR_ID).height
    };
    let fixed = height(&app);
    assert_eq!(fixed, app.notes_editor_height(draft(&app)));
    let long = (1..=60)
        .map(|line| format!("Line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    type_text(&mut app, &long);
    assert_eq!(height(&app), fixed, "it doesn't grow past the view");
}

/// The notes view's scrolling area, which fills the view, and its content.
fn view_frame(
    laid: &mut crate::layout_probe::Laid<'_, Message>,
) -> (iced::Rectangle, iced::Rectangle) {
    struct Frame(Arc<std::sync::Mutex<Option<(iced::Rectangle, iced::Rectangle)>>>);
    impl iced::advanced::widget::Operation for Frame {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&iced::widget::Id>,
            bounds: iced::Rectangle,
            content: iced::Rectangle,
            _translation: iced::Vector,
            _state: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            if id == Some(&iced::widget::Id::new(SCROLL_ID)) {
                *self.0.lock().unwrap() = Some((bounds, content));
            }
        }
    }
    let found = Arc::new(std::sync::Mutex::new(None));
    laid.run(Box::new(Frame(found.clone())));
    found.lock().unwrap().expect("the notes view")
}

fn docked(window: iced::Size) -> iced::Rectangle {
    let width = crate::grid_motion::PANEL_WIDTH + crate::grid_motion::RAIL_WIDTH;
    iced::Rectangle::new(
        iced::Point::new(window.width - width, 0.0),
        iced::Size::new(width, window.height),
    )
}

/// The view is docked and fits the window exactly, with the control
/// `last` at the bottom.
fn assert_docked_and_filled(app: &App, last: &'static str, case: &str) {
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let (view, content) = view_frame(&mut laid);
    assert_eq!(view, docked(app.window_size), "{case}");
    assert!(
        content.height <= view.height + 0.01,
        "{case}: {content:?} in {view:?}"
    );
    let last = bounds(&mut laid, last);
    let bottom = view.height - (last.y + last.height);
    assert!(
        (16.0..17.0).contains(&bottom),
        "{case}: {bottom} below {last:?}"
    );
    let editor = bounds(&mut laid, EDITOR_ID);
    assert!(
        crate::layout_probe::within(editor, view),
        "{case}: {editor:?} in {view:?}"
    );
}

#[test]
fn the_view_docks_over_the_panel_at_the_windows_full_height() {
    let (_root, mut app) = with_notes("bravo", Some("one"));
    // The panel's button sits where the view will be.
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let button = bounds(&mut laid, PANEL_BUTTON_ID);
    drop(laid);
    assert!(crate::layout_probe::within(button, docked(app.window_size)));
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    for size in [(1200.0, 800.0), (1100.0, 800.0), (500.0, 800.0)] {
        app.window_size = iced::Size::new(size.0, size.1);
        assert_docked_and_filled(&app, SAVE_ID, &format!("{size:?}"));
    }
    // Every row the view can add still fits.
    type_text(&mut app, &"x".repeat(3600));
    assert_docked_and_filled(&app, SAVE_ID, "the count");
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\nnotes = \"theirs\"\n"),
    )
    .unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(matches!(draft(&app).problem, Some(Problem::Changed(_))));
    assert_docked_and_filled(&app, SAVE_ID, "changed elsewhere");
    let _ = app.update(Message::Notes(Event::Cancel));
    assert!(draft(&app).asking);
    assert_docked_and_filled(&app, DISCARD_ID, "the discard question");
}

#[test]
fn the_editor_takes_the_height_left_but_never_less_than_its_minimum() {
    let (_root, mut app) = editing("bravo", Some("one"));
    // At the smallest window the title and buttons alone leave it room.
    app.window_size = iced::Size::new(500.0, 300.0);
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let editor = bounds(&mut laid, EDITOR_ID);
    assert!(editor.height > 180.0, "{editor:?}");
    assert_eq!(editor.height, app.notes_editor_height(draft(&app)));
    let (view, content) = view_frame(&mut laid);
    assert_eq!(view, docked(app.window_size));
    assert!(content.height <= view.height + 0.01, "{content:?}");
    drop(laid);
    // The count, a save problem, and Reload take the rest, so the editor
    // stops at its minimum and the view scrolls.
    type_text(&mut app, &"x".repeat(3600));
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\nnotes = \"theirs\"\n"),
    )
    .unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    assert_eq!(bounds(&mut laid, EDITOR_ID).height, EDITOR_MIN_HEIGHT);
    let (view, content) = view_frame(&mut laid);
    assert!(content.height > view.height, "the rest scrolls");
    drop(laid);
    // A tall window gives it all but the rows around it.
    app.window_size = iced::Size::new(1100.0, 1400.0);
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let editor = bounds(&mut laid, EDITOR_ID);
    assert!(editor.height > 1400.0 - 220.0, "{editor:?}");
    assert_eq!(editor.height, app.notes_editor_height(draft(&app)));
    let (view, content) = view_frame(&mut laid);
    assert!(content.height <= view.height + 0.01, "{content:?}");
}

#[test]
fn a_game_removed_mid_edit_leaves_the_view_drawn() {
    let (_root, mut app) = editing("bravo", Some("old"));
    type_text(&mut app, " notes");
    let without: Vec<Card> = app
        .cards
        .iter()
        .filter(|card| card.name != "bravo")
        .cloned()
        .collect();
    let _ = app.update(Message::Loaded(Ok(without)));
    assert!(!app.panel_open);
    fs::write(app.paths.library_file(), "").unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert_eq!(draft(&app).problem, Some(Problem::Gone));
    let shown = texts(&app);
    assert!(shown.contains(&"Bravo".to_owned()), "{shown:?}");
    assert!(shown.contains(&"Not saved: it's no longer in the library.".to_owned()));
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    assert_eq!(view_frame(&mut laid).0, docked(app.window_size));
}

#[test]
fn a_game_broken_mid_edit_leaves_the_view_drawn() {
    let (_root, mut app) = editing("bravo", Some("old"));
    type_text(&mut app, " notes");
    let mut cards = app.cards.clone();
    let bravo = cards.iter_mut().find(|card| card.name == "bravo").unwrap();
    bravo.error = Some("Couldn't read its config.".into());
    let _ = app.update(Message::Loaded(Ok(cards)));
    assert!(app.panel_open);
    let shown = texts(&app);
    assert!(shown.contains(&"Couldn't read its config.".to_owned()));
    assert!(shown.contains(&"Save".to_owned()), "{shown:?}");
    assert_eq!(text_of(&app), "old notes");
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    assert_eq!(view_frame(&mut laid).0, docked(app.window_size));
    drop(laid);
    fs::write(app.paths.library_file(), "").unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert_eq!(text_of(&app), "old notes");
    assert!(texts(&app).contains(&"Not saved: it's no longer in the library.".to_owned()));
}

/// Everything a left click at each point of `area`, every 10 px, publishes,
/// but the press position the window always tracks for menus.
fn clicks_in(app: &App, area: iced::Rectangle) -> Vec<Message> {
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let left = iced::mouse::Button::Left;
    let mut messages = Vec::new();
    let mut y = area.y + 5.0;
    while y < area.y + area.height {
        let mut x = area.x + 5.0;
        while x < area.x + area.width {
            let cursor = iced::mouse::Cursor::Available(iced::Point::new(x, y));
            for event in [
                iced::mouse::Event::ButtonPressed(left),
                iced::mouse::Event::ButtonReleased(left),
            ] {
                messages.extend(laid.event_at(&iced::Event::Mouse(event), cursor));
            }
            x += 10.0;
        }
        y += 10.0;
    }
    messages.retain(|message| !matches!(message, Message::MenuAnchor(_)));
    messages
}

#[test]
fn nothing_behind_the_view_can_be_reached() {
    let (_root, mut app) = with_notes("bravo", Some("one"));
    let area = docked(app.window_size);
    // Without the view the panel and the top bar answer there.
    assert!(
        clicks_in(&app, area)
            .iter()
            .any(|message| !matches!(message, Message::Notes(_)))
    );
    let _ = app.update(Message::Notes(Event::Open("bravo".into())));
    let leaked: Vec<String> = clicks_in(&app, area)
        .iter()
        .filter(|message| !matches!(message, Message::Notes(_)))
        .map(|message| format!("{message:?}"))
        .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}

#[test]
fn every_control_stays_reachable_in_a_short_window() {
    let (_root, mut app) = editing("bravo", Some("one"));
    type_text(&mut app, " mine");
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\nnotes = \"theirs\"\n"),
    )
    .unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    type_text(&mut app, &"x".repeat(3600));
    // Shorter than a window can be, so Save starts out of view even with
    // the editor at its minimum.
    app.window_size = iced::Size::new(500.0, 240.0);
    // The view scrolls as a whole, so nothing is cut off.
    let mut dialog = app.notes_view().unwrap();
    let probe = crate::layout_probe::probe(&mut dialog, app.window_size);
    assert!(probe.node.size().height <= 240.0, "{:?}", probe.node.size());
    assert!(
        probe
            .scrollables
            .iter()
            .any(|(viewport, content)| content.height > viewport.height),
        "{:?}",
        probe.scrollables
    );
    drop(dialog);
    // Tab to Save, the last control, scrolls it into view.
    let task = app.update(Message::Key(
        Key::Named(Named::Tab),
        Modifiers::SHIFT,
        iced::event::Status::Captured,
    ));
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    laid.run(Box::new(
        iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(EDITOR_ID)),
    ));
    // Each operation answered as it comes, so the reveal chained after the
    // focus move runs too.
    crate::test_tasks::each_action(task, |action| {
        if let iced_runtime::Action::Widget(operation) = action {
            laid.run(operation);
        }
    });
    assert_eq!(laid.focused(), [iced::widget::Id::new(SAVE_ID)]);
    assert!(
        laid.offsets().iter().any(|offset| *offset > 0.0),
        "{:?}",
        laid.offsets()
    );
}

#[test]
fn the_discard_question_sits_in_the_button_row_unsqueezed() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    let _ = app.update(Message::Notes(Event::Cancel));
    app.window_size = iced::Size::new(500.0, 800.0);
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let keep = bounds(&mut laid, KEEP_ID);
    let discard = bounds(&mut laid, DISCARD_ID);
    let editor = bounds(&mut laid, EDITOR_ID);
    // The buttons sit under the editor, at their own widths, inside the
    // view.
    assert!(
        keep.width > 80.0 && discard.width > 60.0,
        "{keep:?} {discard:?}"
    );
    assert!(discard.x + discard.width <= editor.x + editor.width + 0.5);
    assert!(keep.y > editor.y + editor.height, "{keep:?}");
    // One row: the question level with its buttons, not above them.
    let question = text_bounds(&mut laid, "Discard changes to notes?");
    let middle = |bounds: iced::Rectangle| bounds.y + bounds.height / 2.0;
    assert!(
        (middle(question) - middle(keep)).abs() < 2.0,
        "{question:?} {keep:?}"
    );
    assert!(
        question.x + question.width < keep.x,
        "{question:?} {keep:?}"
    );
}

/// Where the text widget showing `content` is laid out.
fn text_bounds(
    laid: &mut crate::layout_probe::Laid<'_, Message>,
    content: &'static str,
) -> iced::Rectangle {
    struct Find(&'static str, Arc<std::sync::Mutex<Option<iced::Rectangle>>>);
    impl iced::advanced::widget::Operation for Find {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn text(&mut self, _id: Option<&iced::widget::Id>, bounds: iced::Rectangle, text: &str) {
            if text == self.0 {
                *self.1.lock().unwrap() = Some(bounds);
            }
        }
    }
    let found = Arc::new(std::sync::Mutex::new(None));
    laid.run(Box::new(Find(content, found.clone())));
    found.lock().unwrap().expect(content)
}

#[test]
fn a_long_error_with_nowhere_to_break_still_fits() {
    let (_root, mut app) = editing("bravo", None);
    let path = format!("/{}", "a".repeat(119));
    app.notes.as_mut().unwrap().problem = Some(Problem::Failed(path.into()));
    assert_docked_and_filled(&app, SAVE_ID, "a long path");
}

#[test]
fn a_long_title_with_nowhere_to_break_wraps_inside_the_view() {
    let (_root, mut app) = editing("bravo", None);
    let title: &'static str = "T".repeat(200).leak();
    app.notes.as_mut().unwrap().title = title.to_owned();
    assert_docked_and_filled(&app, SAVE_ID, "a long title");
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    let (view, _) = view_frame(&mut laid);
    let shown = text_bounds(&mut laid, title);
    assert!(shown.height > 3.0 * 16.0, "wrapped: {shown:?}");
    assert!(
        shown.x + shown.width <= view.x + view.width - 16.0 + 0.5,
        "{shown:?} in {view:?}"
    );
}

#[test]
fn the_question_rows_height_matches_its_layout_in_each_arrangement() {
    let (_root, app) = with_notes("bravo", None);
    let palette = app.palette;
    let long = "Discard the changes you made to these notes and close the editor now?";
    // Beside the buttons, wrapped beside them, and above them.
    let discard = discard_question();
    for (question, inner, lines) in [
        (discard.as_str(), 398.0, 1),
        (long, 470.0, 2),
        (discard.as_str(), 300.0, 1),
    ] {
        let mut row = question_row(question.to_owned(), palette);
        let laid = crate::layout_probe::layout(&mut row, iced::Size::new(inner, 1000.0));
        let height = question_height(question, inner);
        assert!(
            (laid.size().height - height).abs() < 0.5,
            "{question} in {inner}: {:?} vs {height}",
            laid.size()
        );
        if lines > 1 {
            assert!(height > ui::BUTTON_HEIGHT, "{question} wraps beside");
        }
        if inner < 350.0 {
            assert!(height > ui::BUTTON_HEIGHT + BUTTON_SPACING, "stacked");
        }
    }
}

#[test]
fn the_editor_shows_keyboard_focus() {
    let (_root, app) = with_notes("bravo", None);
    let palette = app.palette;
    let focused = editor_style(palette, text_editor::Status::Focused { is_hovered: false });
    let idle = editor_style(palette, text_editor::Status::Active);
    assert_eq!(focused.border.color, palette.primary);
    assert_eq!(idle.border.color, palette.border);
}

#[test]
fn a_rescan_that_drops_the_card_keeps_focus_in_the_editor() {
    let (_root, mut app) = editing("bravo", None);
    let without: Vec<Card> = app
        .cards
        .iter()
        .filter(|card| card.name != "bravo")
        .cloned()
        .collect();
    let task = app.update(Message::Loaded(Ok(without)));
    assert!(!app.panel_open);
    assert_eq!(
        focus_from(&app, EDITOR_ID, task),
        [iced::widget::Id::new(EDITOR_ID)]
    );
}

#[test]
fn a_save_in_flight_says_so() {
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    assert!(!texts(&app).contains(&"Saving...".to_owned()));
    let task = app.update(Message::Notes(Event::Save));
    assert!(texts(&app).contains(&"Saving...".to_owned()));
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    finish(&mut app, task);
    assert!(!texts(&app).contains(&"Saving...".to_owned()));
}

/// `editing` with a save of changed text started and a quit waiting on it.
/// Returns the save's task, not yet run.
fn quit_waiting_on_a_save() -> (tempfile::TempDir, App, Task<Message>) {
    let (root, mut app) = editing("bravo", Some("one"));
    type_text(&mut app, " mine");
    let save = app.update(Message::Notes(Event::Save));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt && app.close_quietly && app.close_by.is_some());
    (root, app, save)
}

/// The quit's deadline passes with the save still out.
fn deadline_passes(app: &mut App) {
    let over = app.update(Message::CloseWaitOver(app.close_wake.generation()));
    assert!(!run_counting(over, false, 0, is_saved).exits);
}

#[test]
fn a_quit_waiting_on_a_stuck_save_asks_once_its_deadline_passes() {
    let (_root, mut app, _save) = quit_waiting_on_a_save();
    deadline_passes(&mut app);
    assert!(!app.exiting && !app.closing);
    assert!(app.close_prompt && !app.close_quietly);
    let shown = texts(&app);
    assert!(
        shown.contains(&crate::grid::notes_still_saving()),
        "{shown:?}"
    );
    assert!(shown.contains(&"Force stop".to_owned()));
    assert_eq!(app.abandoned_work(), ["saving notes"]);
    // Escape and another close leave the question up.
    press_named(&mut app, Named::Escape, Modifiers::empty());
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
    // Force stop closes without the notes.
    let _ = app.update(Message::ForceCloseWork);
    assert!(app.exiting);
}

#[test]
fn a_late_save_result_still_decides_the_quit() {
    // Stored: the quit goes on.
    let (_root, mut app, save) = quit_waiting_on_a_save();
    deadline_passes(&mut app);
    finish(&mut app, save);
    assert!(app.exiting);
    assert_eq!(stored(&app, "bravo").as_deref(), Some("one mine"));

    // Failed: the quit is called off and the dialog says why.
    let (_root, mut app, save) = quit_waiting_on_a_save();
    deadline_passes(&mut app);
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    finish(&mut app, save);
    assert!(!app.exiting && !app.closing && !app.close_prompt);
    assert!(app.close_by.is_none());
    assert!(matches!(draft(&app).problem, Some(Problem::Failed(_))));
    assert_eq!(text_of(&app), "one mine");
}

/// The tray example with the notes dialog open on celeste and a save of
/// changed text started; returns the save's task, not yet run. Celeste has
/// no config there, so the save never stores.
fn tray_saving() -> (App, Task<Message>) {
    let mut app = crate::tray::tests::example();
    crate::tray::tests::with_tray(&mut app);
    let _ = app.update(Message::Notes(Event::Open("celeste".into())));
    type_text(&mut app, "mine");
    let save = app.update(Message::Notes(Event::Save));
    (app, save)
}

#[test]
fn a_called_off_quit_shows_the_hidden_window() {
    // Hidden on close, then Quit from the tray.
    let (mut app, save) = tray_saving();
    app.desktop.close = wineo_core::library::CloseWindow::Tray;
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    let _ = app.update(Message::Tray(crate::tray::Event::Quit));
    assert!(app.close_prompt && app.close_quietly && app.main_window.is_none());
    finish(&mut app, save);
    assert!(!app.exiting && !app.close_prompt);
    assert!(app.main_window.is_some(), "shown to say why");
    assert!(draft(&app).problem.is_some());

    // Hidden for a game start, then Quit from the tray.
    let (mut app, save) = tray_saving();
    app.desktop.on_start = wineo_core::library::OnStart::Hide;
    let _ = app.update(Message::Tray(crate::tray::Event::Play("stardew".into())));
    let _ = app.update(Message::StartFinished(
        "stardew".into(),
        Ok(wineo_core::launch::StartOutcome::Started),
    ));
    assert_eq!(app.main_window, None);
    let _ = app.update(Message::Tray(crate::tray::Event::Quit));
    assert!(app.close_prompt && app.main_window.is_none());
    finish(&mut app, save);
    assert!(!app.exiting);
    assert!(app.main_window.is_some(), "shown to say why");
}

#[test]
fn a_deadline_passing_with_the_window_hidden_shows_it() {
    let (mut app, _save) = tray_saving();
    app.desktop.close = wineo_core::library::CloseWindow::Tray;
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    let _ = app.update(Message::Tray(crate::tray::Event::Quit));
    assert!(app.main_window.is_none());
    deadline_passes(&mut app);
    assert!(app.main_window.is_some());
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
}

#[test]
fn ctrl_enter_on_save_save_anyway_and_the_quit_prompts_keep_editing() {
    let ctrl_enter = |app: &mut App, focus: &'static str| {
        type_key(
            app,
            focus,
            Key::Named(Named::Enter),
            Modifiers::COMMAND,
            None,
        )
    };

    // Save: saved once, by the key arm, not also by the button.
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    assert!(ctrl_enter(&mut app, SAVE_ID).is_empty());
    assert!(app.notes.is_none());
    assert_eq!(stored(&app, "bravo").as_deref(), Some("x"));

    // Save anyway: Ctrl+Enter is a plain save, which still finds the notes
    // changed; it doesn't also write over them.
    let (_root, mut app) = editing("bravo", Some("one"));
    type_text(&mut app, " mine");
    fs::write(
        app.paths.library_file(),
        format!("[environments.bravo]\nadded = {ADDED}\nnotes = \"theirs\"\n"),
    )
    .unwrap();
    let task = app.update(Message::Notes(Event::Save));
    finish(&mut app, task);
    assert!(ctrl_enter(&mut app, SAVE_ANYWAY_ID).is_empty());
    assert!(matches!(draft(&app).problem, Some(Problem::Changed(_))));
    assert_eq!(stored(&app, "bravo").as_deref(), Some("theirs"));
    assert_eq!(text_of(&app), "one mine");

    // The quit prompt's Keep editing: the prompt takes the key and does
    // nothing with it.
    let (_root, mut app) = editing("bravo", None);
    type_text(&mut app, "x");
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(ctrl_enter(&mut app, QUIT_KEEP_ID).is_empty());
    assert!(app.close_prompt && app.close_notes && !app.exiting);
    assert!(draft(&app).saving.is_none());
    assert_eq!(text_of(&app), "x");
    assert_eq!(stored(&app, "bravo"), None);
}

#[test]
fn a_quit_waiting_on_a_save_shows_its_prompt_in_a_closed_window() {
    let (_root, mut app) = editing("bravo", None);
    crate::dock::tests::dock(&mut app);
    type_text(&mut app, "x");
    let save = app.update(Message::Notes(Event::Save));
    app.operation = Some(crate::Operation {
        name: "game".into(),
        kind: crate::OperationKind::Start,
        token: Some(wineo_core::cancel::Token::new()),
        cancelled: false,
        status: "Working...".into(),
        install_done: None,
        installing: false,
        after_hook: false,
    });
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    let _ = app.update(Message::Dock(crate::dock::Event::Quit));
    assert!(app.close_prompt && app.close_quietly && app.main_window.is_none());
    finish(&mut app, save);
    assert_eq!(stored(&app, "bravo").as_deref(), Some("x"));
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
    assert!(app.main_window.is_some(), "the question needs the window");
}

/// Foreground work running, which a quit asks about.
fn work_running(app: &mut App) {
    app.operation = Some(crate::Operation {
        name: "game".into(),
        kind: crate::OperationKind::Start,
        token: Some(wineo_core::cancel::Token::new()),
        cancelled: false,
        status: "Working...".into(),
        install_done: None,
        installing: false,
        after_hook: false,
    });
}

/// The result of the save `task` started, not yet handed to the app.
fn saved(task: Task<Message>) -> Message {
    run_counting(task, false, 1, is_saved)
        .messages
        .into_iter()
        .find(is_saved)
        .expect("the save answers")
}

/// The Dock's quit waiting on a save of changed text, the window still open.
fn dock_quit_on_a_save() -> (tempfile::TempDir, App, Task<Message>) {
    let (root, mut app) = editing("bravo", Some("one"));
    crate::dock::tests::dock(&mut app);
    type_text(&mut app, " mine");
    let save = app.update(Message::Notes(Event::Save));
    let _ = app.update(Message::Dock(crate::dock::Event::Quit));
    assert!(app.close_prompt && app.close_quietly && app.close_by.is_some());
    (root, app, save)
}

/// `dock_quit_on_a_save` with the window then closed, which answers nothing:
/// the quit still goes on.
fn dock_quit_hidden_over_a_save() -> (tempfile::TempDir, App, Task<Message>) {
    let (root, mut app, save) = dock_quit_on_a_save();
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    assert!(app.dock.quit_asked, "AppKit still waits");
    assert!(app.dock.answers.is_empty());
    (root, app, save)
}

#[test]
fn a_save_that_finishes_after_a_hide_answers_the_quit_yes() {
    let (_root, mut app, save) = dock_quit_hidden_over_a_save();
    let done = app.update(saved(save));
    assert!(app.exiting);
    let ran = run_counting(done, false, 0, |_| false);
    assert!(ran.messages.iter().any(|m| matches!(m, Message::Exit)));
    let _ = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
    assert_eq!(stored(&app, "bravo").as_deref(), Some("one mine"));
}

#[test]
fn a_save_that_fails_after_a_hide_answers_the_quit_no() {
    let (_root, mut app, save) = dock_quit_hidden_over_a_save();
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    finish(&mut app, save);
    assert!(app.main_window.is_some(), "the dialog says why");
    assert!(!app.exiting && !app.closing && !app.close_prompt);
    assert_eq!(app.dock.answers, [false]);
    let _ = app.update(Message::Pressed);
    assert_eq!(app.dock.answers, [false]);
}

#[test]
fn a_deadline_that_passes_after_a_hide_asks_and_then_answers() {
    let (_root, mut app, _save) = dock_quit_hidden_over_a_save();
    deadline_passes(&mut app);
    assert!(app.main_window.is_some());
    assert!(app.close_prompt && !app.close_quietly);
    assert!(app.dock.quit_asked && app.dock.answers.is_empty());
    let _ = app.update(Message::ForceCloseWork);
    let _ = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
}

#[test]
fn a_prompt_a_finished_save_raises_brings_back_a_minimized_window() {
    let (_root, mut app, save) = dock_quit_on_a_save();
    work_running(&mut app);
    let id = app.main_window.unwrap();
    let message = saved(save);
    let asked = app.update(message);
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
    assert_eq!(
        crate::dock::tests::window_actions(asked),
        [("restore", id), ("focus", id)]
    );
    // Only as it comes up: a later message leaves the window where it is.
    let next = app.update(Message::Pressed);
    assert!(crate::dock::tests::window_actions(next).is_empty());
}

#[test]
fn the_deadlines_prompt_brings_back_a_minimized_window_once() {
    let (_root, mut app, _save) = dock_quit_on_a_save();
    let id = app.main_window.unwrap();
    let over = app.update(Message::CloseWaitOver(app.close_wake.generation()));
    assert!(app.close_prompt && !app.close_quietly);
    assert_eq!(
        crate::dock::tests::window_actions(over),
        [("restore", id), ("focus", id)]
    );
}

#[test]
fn a_prompt_a_finished_save_raises_shows_a_window_hidden_in_the_tray() {
    let (_root, mut app) = editing("bravo", None);
    crate::tray::tests::with_tray(&mut app);
    app.desktop.close = wineo_core::library::CloseWindow::Tray;
    type_text(&mut app, "x");
    let save = app.update(Message::Notes(Event::Save));
    work_running(&mut app);
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    let _ = app.update(Message::Tray(crate::tray::Event::Quit));
    assert!(app.close_prompt && app.close_quietly && app.main_window.is_none());
    finish(&mut app, save);
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
    assert!(app.main_window.is_some(), "the question needs the window");
}

#[test]
fn a_prompt_a_finished_save_raises_leaves_an_open_window_alone_without_the_dock() {
    let (_root, mut app, save) = quit_waiting_on_a_save();
    work_running(&mut app);
    let id = app.main_window;
    let message = saved(save);
    let asked = app.update(message);
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
    assert_eq!(app.main_window, id);
    assert!(crate::dock::tests::window_actions(asked).is_empty());
}
