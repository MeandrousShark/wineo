use std::fs;

use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::runtime::State;

use super::*;
use crate::library::Card;
use crate::panel_progress::tests::{make_config, paths};
use crate::slot::SectionKey;
use crate::sort_control::tests::{answers, run_counting};
use crate::tests::card;

/// alpha and bravo are games, charlie isn't, and delta, a game, is never
/// marked here. Each starts with a value of its own.
fn library() -> Vec<Card> {
    let mut cards: Vec<Card> = ["alpha", "bravo", "charlie", "delta"]
        .into_iter()
        .map(|name| card(name, State::Inactive, 0))
        .collect();
    for card in &mut cards {
        if card.name != "charlie" {
            card.tags = vec!["game".into()];
        }
    }
    cards[1].display_title = "Bravo".into();
    cards[0].progress = Some(Progress::Playing);
    cards[1].progress = Some(Progress::OnHold);
    cards[3].progress = Some(Progress::Abandoned);
    cards
}

/// An app on its own throwaway HOME with `library()` loaded and stored, and
/// alpha, bravo, and charlie marked.
fn marked() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(&root);
    for card in library() {
        make_config(&paths, &card.name);
        library::set_progress_for(&paths, &card.name, None, card.progress).unwrap();
    }
    let mut app = App::boot(paths).0;
    let _ = app.update(Message::Loaded(Ok(library())));
    for name in ["alpha", "bravo", "charlie"] {
        app.toggle_mark(name);
    }
    assert!(app.action_bar_shown());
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
    library::load(&app.paths)
        .environments
        .get(name)
        .and_then(|entry| entry.progress)
}

fn notice(app: &App) -> Option<&str> {
    app.feature_notice.as_ref().map(|(text, _)| text.as_str())
}

fn is_saved(message: &Message) -> bool {
    matches!(
        message,
        Message::BulkProgress(Event::Saved(_))
            | Message::Progress(crate::panel_progress::Event::Saved(_))
    )
}

/// Runs the writes `task` started, which must be `writes` of them, hands
/// their replies back, and so on for any write a reply starts.
fn finish(app: &mut App, task: Task<Message>, writes: usize) {
    let mut replies: Vec<Message> = run_counting(task, false, writes, is_saved)
        .messages
        .into_iter()
        .filter(is_saved)
        .collect();
    while let Some(reply) = replies.pop() {
        let next = app.update(reply);
        let more = usize::from(app.progress_writes.pending());
        replies.extend(
            run_counting(next, false, more, is_saved)
                .messages
                .into_iter()
                .filter(is_saved),
        );
    }
}

/// The one reply `task`'s batch gives, without handing it back.
fn reply(task: Task<Message>) -> Saved {
    let message = run_counting(task, false, 1, is_saved)
        .messages
        .into_iter()
        .find(is_saved)
        .unwrap();
    match message {
        Message::BulkProgress(Event::Saved(saved)) => saved,
        other => panic!("{other:?}"),
    }
}

/// Asks for the menu the way a click on Progress does, finding the button
/// in the laid out window, and returns the focus the open asks for.
fn try_open(app: &mut App) -> Task<Message> {
    let task = app.update(Message::BulkProgress(Event::ToggleMenu));
    let mut focus = Vec::new();
    for message in answers(app, task) {
        focus.push(app.update(message));
    }
    Task::batch(focus)
}

fn open(app: &mut App) -> Task<Message> {
    let task = try_open(app);
    assert!(app.bulk_progress_menu_shown());
    task
}

fn pick(app: &mut App, progress: Option<Progress>) -> Task<Message> {
    let _ = open(app);
    app.update(Message::BulkProgress(Event::Pick(progress)))
}

fn key(app: &mut App, named: Named, modifiers: Modifiers) -> Task<Message> {
    app.update(Message::Key(
        Key::Named(named),
        modifiers,
        iced::event::Status::Ignored,
    ))
}

/// What has focus once `task`'s widget operations ran in the laid out
/// window.
fn focused_after(app: &App, task: Task<Message>) -> Vec<iced::widget::Id> {
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    crate::test_tasks::each_action(task, |action| {
        if let iced_runtime::Action::Widget(operation) = action {
            laid.run(operation);
        }
    });
    laid.focused()
}

fn sections_of(app: &App, name: &str) -> Vec<SectionKey> {
    app.grid_places()
        .ids
        .iter()
        .filter(|slot| slot.name() == name)
        .map(|slot| slot.section().clone())
        .collect()
}

// The menu.

#[test]
fn the_menu_lists_the_panels_choices_in_order_and_focuses_the_first() {
    let (_root, mut app) = marked();
    let task = open(&mut app);
    // The marked games have three values between them, so none is chosen.
    assert_eq!(app.marked_progress(), None);
    assert_eq!(
        focused_after(&app, task),
        [iced::widget::Id::from(row_id(None))]
    );
    let rows: Vec<String> = choices().map(row_id).collect();
    assert_eq!(
        rows,
        [
            "library-progress-row:none",
            "library-progress-row:playing",
            "library-progress-row:on-hold",
            "library-progress-row:plan-to-play",
            "library-progress-row:beaten",
            "library-progress-row:completed",
            "library-progress-row:abandoned",
        ]
    );
    // Each row is drawn and picks its value.
    for progress in choices() {
        let id = Box::leak(row_id(progress).into_boxed_str());
        let messages = crate::library_states::tests::press_control(&app, id);
        assert!(
            matches!(
                messages.as_slice(),
                [Message::BulkProgress(Event::Pick(picked))] if *picked == progress
            ),
            "{id}: {messages:?}"
        );
    }
}

#[test]
fn the_menu_opens_on_the_value_every_marked_game_shares() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Beaten));
    finish(&mut app, task, 1);
    assert_eq!(app.marked_progress(), Some(Some(Progress::Beaten)));
    let task = open(&mut app);
    assert_eq!(
        focused_after(&app, task),
        [iced::widget::Id::from(row_id(Some(Progress::Beaten)))]
    );
}

#[test]
fn the_button_sits_between_tags_and_favorite() {
    let (_root, app) = marked();
    let messages = crate::library_states::tests::press_control(&app, BUTTON_ID);
    assert!(matches!(
        messages.as_slice(),
        [Message::BulkProgress(Event::ToggleMenu)]
    ));
    let id = iced::widget::Id::new;
    let step = iced::widget::operation::focus(id(crate::action_bar::TAGS_BUTTON_ID))
        .chain(iced::widget::operation::focus_next());
    assert_eq!(focused_after(&app, step), [id(BUTTON_ID)]);
    let step =
        iced::widget::operation::focus(id(BUTTON_ID)).chain(iced::widget::operation::focus_next());
    assert_eq!(
        focused_after(&app, step),
        [id(crate::action_bar::FAVORITE_BUTTON_ID)]
    );
}

// Picking.

#[test]
fn a_pick_sets_every_marked_game_at_once_and_saves_them() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Completed));
    assert!(!app.bulk_progress_menu, "a pick closes the menu");
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(shown(&app, name), Some(Progress::Completed), "{name}");
    }
    assert_eq!(
        stored(&app, "bravo"),
        Some(Progress::OnHold),
        "the writes run off the UI thread"
    );
    for name in ["alpha", "bravo", "charlie"] {
        assert!(app.progress_writes.get(name).is_some(), "{name}");
    }
    finish(&mut app, task, 1);
    assert!(!app.progress_writes.pending());
    // charlie has no `game` tag and still gets the value.
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(stored(&app, name), Some(Progress::Completed), "{name}");
        assert_eq!(shown(&app, name), Some(Progress::Completed), "{name}");
    }
    assert_eq!(
        stored(&app, "delta"),
        Some(Progress::Abandoned),
        "not marked"
    );
    assert_eq!(shown(&app, "delta"), Some(Progress::Abandoned));
    assert_eq!(app.marked.len(), 3, "marks stay");
    assert!(notice(&app).is_none());

    // No progress clears every one of them.
    let task = pick(&mut app, None);
    finish(&mut app, task, 1);
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(stored(&app, name), None, "{name}");
        assert_eq!(shown(&app, name), None, "{name}");
    }
}

#[test]
fn a_batch_rereads_the_rescan_cache_once_however_many_games_it_writes() {
    let (_root, mut app) = marked();
    let reads = app.shown.library_reads();
    let task = pick(&mut app, Some(Progress::Completed));
    assert_eq!(app.shown.library_reads(), reads, "not on the UI thread");
    finish(&mut app, task, 1);
    assert_eq!(app.shown.library_reads(), reads + 1, "one for three games");
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(shown(&app, name), Some(Progress::Completed), "{name}");
    }
}

#[test]
fn a_pick_writes_only_the_games_that_need_it() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Playing));
    // alpha has it already.
    assert!(app.progress_writes.get("alpha").is_none());
    let saved = reply(task);
    assert_eq!(
        saved.games,
        [("bravo".to_owned(), None), ("charlie".to_owned(), None)]
    );
}

#[test]
fn a_pick_hands_focus_back_to_the_button() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = app.update(Message::BulkProgress(Event::Pick(Some(Progress::Beaten))));
    let operations = run_counting(task, true, 1, is_saved).operations;
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    for operation in operations {
        laid.run(operation);
    }
    assert_eq!(laid.focused(), [iced::widget::Id::new(BUTTON_ID)]);
}

#[test]
fn a_pick_regroups_and_refilters_the_view_at_once() {
    let (_root, mut app) = marked();
    app.viewport_width = 1000.0;
    app.viewport_height = 800.0;
    app.group = library::GroupBy::Progress;
    app.reorder();
    assert_eq!(sections_of(&app, "charlie"), [SectionKey::NoProgress]);

    // Before the writes land, the cards are already in their new section.
    let task = pick(&mut app, Some(Progress::Beaten));
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(
            sections_of(&app, name),
            [SectionKey::Progress(Progress::Beaten)],
            "{name}"
        );
    }
    finish(&mut app, task, 1);

    // An excluded value takes them out at once, with their marks.
    app.filters.not_progress = [Some(Progress::Completed)].into();
    app.reorder();
    let task = pick(&mut app, Some(Progress::Completed));
    let shown: Vec<&str> = app
        .filtered()
        .iter()
        .map(|card| card.name.as_str())
        .collect();
    assert_eq!(shown, ["delta"]);
    assert!(app.marked.is_empty());
    finish(&mut app, task, 1);
    assert_eq!(stored(&app, "charlie"), Some(Progress::Completed));
}

#[test]
fn a_read_before_the_writes_land_keeps_the_pick() {
    let (_root, mut app) = marked();
    let _ = pick(&mut app, Some(Progress::PlanToPlay));
    let _ = app.update(Message::Loaded(Ok(library())));
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(shown(&app, name), Some(Progress::PlanToPlay), "{name}");
    }
}

#[test]
fn a_pick_made_while_a_batch_runs_is_written_after_it() {
    let (_root, mut app) = marked();
    let first = pick(&mut app, Some(Progress::Beaten));
    let queued = pick(&mut app, Some(Progress::Completed));
    assert!(
        run_counting(queued, false, 0, is_saved).messages.is_empty(),
        "queued behind the first"
    );
    finish(&mut app, first, 1);
    assert!(!app.progress_writes.pending());
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(stored(&app, name), Some(Progress::Completed), "{name}");
        assert_eq!(shown(&app, name), Some(Progress::Completed), "{name}");
    }
}

// Failures.

#[test]
fn one_failed_write_puts_back_only_that_game_and_names_it() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Beaten));
    let saved = reply(task);
    assert_eq!(saved.games.len(), 3);
    // bravo's write fails; the others land.
    let _ = app.update(Message::BulkProgress(Event::Saved(Saved {
        games: saved.games,
        results: Ok(vec![
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
            (Err("disk full".into()), Some(Progress::OnHold)),
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
        ]),
    })));
    assert_eq!(shown(&app, "alpha"), Some(Progress::Beaten));
    assert_eq!(
        shown(&app, "bravo"),
        Some(Progress::OnHold),
        "its own value"
    );
    assert_eq!(shown(&app, "charlie"), Some(Progress::Beaten));
    assert_eq!(
        notice(&app),
        Some("Couldn't change the progress of 1 of 3 (Bravo): disk full")
    );
    assert!(!app.progress_writes.pending());
    assert_eq!(app.marked.len(), 3, "marks stay");
    assert!(!app.refreshing, "no reload for a failure the batch named");
}

#[test]
fn a_batch_that_fails_puts_each_game_back_to_its_own_value() {
    let (_root, mut app) = marked();
    fs::remove_file(app.paths.library_file()).unwrap();
    // A directory where the file should be fails every write.
    fs::create_dir_all(app.paths.library_file()).unwrap();
    let task = pick(&mut app, Some(Progress::Abandoned));
    finish(&mut app, task, 1);
    assert_eq!(shown(&app, "alpha"), Some(Progress::Playing));
    assert_eq!(shown(&app, "bravo"), Some(Progress::OnHold));
    assert_eq!(shown(&app, "charlie"), None);
    let reason = "failed to read ~/.config/wineo/library.toml: Is a directory (os error 21)";
    assert_eq!(
        notice(&app),
        Some(
            format!("Couldn't change the progress of 3 of 3 (alpha, Bravo, charlie): {reason}")
                .as_str()
        )
    );
    assert!(!app.progress_writes.pending());
}

#[test]
fn a_notice_names_three_counts_the_rest_and_gives_the_first_reason() {
    let failed: Vec<(String, String)> = [
        ("Hades", "disk full"),
        ("Celeste", "permission denied"),
        ("Tunic", "disk full"),
        ("Inside", "read-only file system"),
        ("Limbo", "no space"),
    ]
    .into_iter()
    .map(|(title, reason)| (title.to_owned(), reason.to_owned()))
    .collect();
    assert_eq!(
        failure_notice(&failed, 6),
        "Couldn't change the progress of 5 of 6 (Hades, Celeste, Tunic, and 2 more): disk full"
    );
    assert_eq!(
        failure_notice(&failed[1..2], 6),
        "Couldn't change the progress of 1 of 6 (Celeste): permission denied"
    );
}

#[test]
fn a_one_game_batch_says_so_like_the_panel() {
    let (_root, mut app) = marked();
    app.clear_marks();
    app.toggle_mark("bravo");
    let task = pick(&mut app, Some(Progress::Beaten));
    let saved = reply(task);
    let _ = app.update(Message::BulkProgress(Event::Saved(Saved {
        games: saved.games,
        results: Ok(vec![(Err("disk full".into()), None)]),
    })));
    assert_eq!(
        notice(&app),
        Some("Couldn't change the progress of Bravo: disk full")
    );
    assert_eq!(shown(&app, "bravo"), Some(Progress::OnHold));
}

#[test]
fn a_dead_worker_puts_the_games_back_and_reloads() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Beaten));
    let saved = reply(task);
    app.refreshing = false;
    let _ = app.update(Message::BulkProgress(Event::Saved(Saved {
        games: saved.games,
        results: Err("worker panicked".into()),
    })));
    assert_eq!(shown(&app, "alpha"), Some(Progress::Playing));
    assert_eq!(shown(&app, "bravo"), Some(Progress::OnHold));
    assert_eq!(shown(&app, "charlie"), None);
    assert!(app.refreshing, "a reload reads what the file has");
    assert!(!app.progress_writes.pending());
}

#[test]
fn a_file_the_banner_refuses_changes_nothing() {
    let (_root, mut app) = marked();
    fs::write(app.paths.library_file(), "[environments\n").unwrap();
    app.library_problem = library::load(&app.paths).problem;
    assert!(app.library_problem.is_some());
    let task = pick(&mut app, Some(Progress::Beaten));
    assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
    assert_eq!(shown(&app, "alpha"), Some(Progress::Playing));
    assert!(!app.progress_writes.pending());
    let text = notice(&app).unwrap();
    assert!(
        text.starts_with("Couldn't change the progress of 3 of 3 (alpha, Bravo, charlie): "),
        "{text}"
    );
}

#[test]
fn a_game_remade_before_its_write_ran_is_gone_and_reloads_quietly() {
    let (_root, mut app) = marked();
    // bravo was made again since the card was read: the file's `added` is
    // newer.
    let text = fs::read_to_string(app.paths.library_file()).unwrap();
    assert!(text.contains("[environments.bravo]\n"), "{text}");
    let text = text.replace(
        "[environments.bravo]\n",
        "[environments.bravo]\nadded = 2026-12-01T00:00:00Z\n",
    );
    fs::write(app.paths.library_file(), text).unwrap();
    let task = pick(&mut app, Some(Progress::Beaten));
    let saved = reply(task);
    assert!(matches!(
        saved.results.as_ref().unwrap()[1].0,
        Ok(Guarded::Gone)
    ));
    app.refreshing = false;
    let _ = app.update(Message::BulkProgress(Event::Saved(saved)));
    assert!(app.refreshing, "a reload");
    assert!(notice(&app).is_none(), "and nothing said");
    assert_eq!(stored(&app, "bravo"), Some(Progress::OnHold));
    assert_eq!(stored(&app, "alpha"), Some(Progress::Beaten));
    assert_eq!(stored(&app, "charlie"), Some(Progress::Beaten));
    assert!(!app.progress_writes.pending());
}

#[test]
fn a_late_reply_for_a_remade_game_changes_nothing() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Beaten));
    let saved = reply(task);
    // charlie was removed and made again meanwhile.
    let mut cards = library();
    cards[2].added = Some("2026-12-01T00:00:00Z".parse().unwrap());
    let _ = app.update(Message::Loaded(Ok(cards)));
    assert!(app.progress_writes.get("charlie").is_none());
    let _ = app.update(Message::BulkProgress(Event::Saved(Saved {
        games: saved.games,
        results: Ok(vec![
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
            (Err("stale".into()), None),
        ]),
    })));
    assert_eq!(shown(&app, "charlie"), None);
    assert!(notice(&app).is_none(), "{:?}", notice(&app));
}

// Pending writes at quit.

#[test]
fn writes_in_flight_hold_the_close_and_are_named() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Completed));
    assert!(app.library_writes_pending());
    assert!(app.abandoned_work().contains(&"a library write".to_owned()));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.closing && app.close_quietly && !app.exiting);
    finish(&mut app, task, 1);
    assert!(!app.library_writes_pending());
    assert!(!app.abandoned_work().contains(&"a library write".to_owned()));
}

// With the panel.

fn panel_pick(app: &mut App, progress: Option<Progress>) -> Task<Message> {
    let _ = app.update(Message::Progress(crate::panel_progress::Event::ToggleMenu));
    assert!(app.progress_menu_shown());
    app.update(Message::Progress(crate::panel_progress::Event::Pick(
        progress,
    )))
}

/// Opens bravo's panel, which a plain select does by clearing the marks,
/// then marks the three again.
fn panel_on_bravo(app: &mut App) {
    let _ = app.update(Message::Select("bravo".into()));
    app.panel_motion.snap(true);
    assert!(app.panel_open);
    for name in ["alpha", "bravo", "charlie"] {
        if !app.marked.contains(name) {
            app.toggle_mark(name);
        }
    }
    assert_eq!(app.marked.len(), 3);
}

#[test]
fn a_bar_pick_queues_behind_the_panels_write_and_the_panel_shows_it() {
    let (_root, mut app) = marked();
    panel_on_bravo(&mut app);
    let panel = panel_pick(&mut app, Some(Progress::Playing));
    let bar = pick(&mut app, Some(Progress::Beaten));
    // bravo waits for the panel's write; the batch has the other two.
    let pending = app.progress_writes.get("bravo").unwrap();
    assert_eq!(pending.writing, Some(Progress::Playing));
    assert_eq!(pending.next, Some(Some(Progress::Beaten)));
    assert!(
        app.panel_card()
            .is_some_and(|card| card.name == "bravo" && card.progress == Some(Progress::Beaten)),
        "the panel's row shows the bar's pick"
    );
    let saved = reply(bar);
    assert_eq!(
        saved.games,
        [("alpha".to_owned(), None), ("charlie".to_owned(), None)]
    );
    let _ = app.update(Message::BulkProgress(Event::Saved(saved)));
    finish(&mut app, panel, 1);
    assert!(!app.progress_writes.pending());
    for name in ["alpha", "bravo", "charlie"] {
        assert_eq!(stored(&app, name), Some(Progress::Beaten), "{name}");
        assert_eq!(shown(&app, name), Some(Progress::Beaten), "{name}");
    }
}

#[test]
fn a_panel_pick_queues_behind_the_bars_write() {
    let (_root, mut app) = marked();
    panel_on_bravo(&mut app);
    let bar = pick(&mut app, Some(Progress::Beaten));
    let panel = panel_pick(&mut app, Some(Progress::Completed));
    assert!(
        run_counting(panel, false, 0, is_saved).messages.is_empty(),
        "queued behind the batch"
    );
    assert_eq!(shown(&app, "bravo"), Some(Progress::Completed));
    finish(&mut app, bar, 1);
    assert!(!app.progress_writes.pending());
    assert_eq!(stored(&app, "bravo"), Some(Progress::Completed));
    assert_eq!(shown(&app, "bravo"), Some(Progress::Completed));
    assert_eq!(stored(&app, "alpha"), Some(Progress::Beaten));
}

#[test]
fn a_failed_batch_write_drops_the_panel_pick_behind_it() {
    let (_root, mut app) = marked();
    panel_on_bravo(&mut app);
    let bar = pick(&mut app, Some(Progress::Beaten));
    let _ = panel_pick(&mut app, Some(Progress::Completed));
    let saved = reply(bar);
    let _ = app.update(Message::BulkProgress(Event::Saved(Saved {
        games: saved.games,
        results: Ok(vec![
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
            (Err("disk full".into()), None),
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
        ]),
    })));
    assert_eq!(shown(&app, "bravo"), Some(Progress::OnHold));
    assert!(!app.progress_writes.pending(), "the queued pick goes too");
}

// Keys and the other menus.

#[test]
fn escape_closes_the_menu_and_keeps_the_marks() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let task = key(&mut app, Named::Escape, Modifiers::empty());
    assert!(!app.bulk_progress_menu);
    assert_eq!(app.marked.len(), 3);
    assert_eq!(
        focused_after(&app, task),
        [iced::widget::Id::new(BUTTON_ID)]
    );
    // The same press as `handle_key` gets it.
    let _ = open(&mut app);
    let _ = app.update(Message::KeyWithFocus(
        Key::Named(Named::Escape),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        false,
    ));
    assert!(!app.bulk_progress_menu);
    assert_eq!(app.marked.len(), 3);
    // A second Esc clears the marks, as with the tag popup.
    let _ = app.update(Message::KeyWithFocus(
        Key::Named(Named::Escape),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        false,
    ));
    assert!(app.marked.is_empty());
}

#[test]
fn the_menu_takes_every_key_while_open() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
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
    assert!(app.bulk_progress_menu_shown());
}

fn open_tags(app: &mut App) {
    let task = app.update(Message::Tags(crate::action_bar::Event::ToggleMenu));
    for message in answers(app, task) {
        let _ = app.update(message);
    }
}

#[test]
fn only_one_of_the_bars_menus_is_open_at_a_time() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    assert!(app.library_menu_open() && app.library_menu_shown());
    assert!(!app.library_menu_may_open());
    // Tags can't open over it.
    open_tags(&mut app);
    assert!(!app.tag_menu);
    assert!(app.bulk_progress_menu_shown());

    // Nor it over Tags.
    let _ = key(&mut app, Named::Escape, Modifiers::empty());
    open_tags(&mut app);
    assert!(app.tag_menu_shown());
    let _ = try_open(&mut app);
    assert!(!app.bulk_progress_menu);
    assert!(app.tag_menu_shown());

    // Closing every menu closes it too, and drops an open still waiting.
    app.close_library_menus();
    let _ = open(&mut app);
    app.close_library_menus();
    assert!(!app.bulk_progress_menu);
    let request = app.bulk_progress_opening.start();
    app.close_library_menus();
    let _ = app.update(Message::BulkProgress(Event::OpenAbove(
        request,
        Some(iced::Rectangle::new(
            iced::Point::new(100.0, 400.0),
            iced::Size::new(100.0, 32.0),
        )),
    )));
    assert!(!app.bulk_progress_menu);
}

#[test]
fn the_panels_menu_and_the_bars_exclude_each_other() {
    let (_root, mut app) = marked();
    panel_on_bravo(&mut app);
    let _ = app.update(Message::Progress(crate::panel_progress::Event::ToggleMenu));
    assert!(app.progress_menu_shown());
    let _ = try_open(&mut app);
    assert!(!app.bulk_progress_menu);
    app.close_library_menus();
    let _ = open(&mut app);
    let _ = app.update(Message::Progress(crate::panel_progress::Event::ToggleMenu));
    assert!(app.progress_menu.is_none());
    assert!(app.bulk_progress_menu_shown());
}

#[test]
fn a_pick_with_the_menu_closed_changes_nothing() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = key(&mut app, Named::Escape, Modifiers::empty());
    assert_eq!(app.marked.len(), 3);
    let task = app.update(Message::BulkProgress(Event::Pick(Some(Progress::Beaten))));
    assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
    assert_eq!(shown(&app, "charlie"), None);
    assert!(!app.progress_writes.pending());
}

#[test]
fn the_menu_closes_with_the_marks() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    app.clear_marks();
    let _ = app.update(Message::Modifiers(Modifiers::empty()));
    assert!(!app.bulk_progress_menu);
    let task = app.update(Message::BulkProgress(Event::Pick(Some(Progress::Beaten))));
    assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
}

// Held keys.

/// Delivers `message` the way the window does, through the focus query the
/// Library's keys wait on, and anything those start in turn.
fn settle(app: &mut App, message: Message) {
    let task = app.update(message);
    for message in answers(app, task) {
        settle(app, message);
    }
}

fn held(named: Named) -> Message {
    Message::KeyRepeat(
        Key::Named(named),
        Modifiers::empty(),
        iced::event::Status::Ignored,
    )
}

fn pressed(named: Named, status: iced::event::Status) -> Message {
    Message::Key(Key::Named(named), Modifiers::empty(), status)
}

#[test]
fn a_held_escape_that_closed_the_menu_keeps_the_marks() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    settle(
        &mut app,
        pressed(Named::Escape, iced::event::Status::Ignored),
    );
    assert!(!app.bulk_progress_menu);
    for _ in 0..3 {
        settle(&mut app, held(Named::Escape));
    }
    assert_eq!(app.marked.len(), 3);
    // A fresh press still clears them.
    settle(
        &mut app,
        pressed(Named::Escape, iced::event::Status::Ignored),
    );
    assert!(app.marked.is_empty());
}

/// delta selected with its panel closed, so Enter in the Library would
/// open it, and the three marked again.
fn selected_and_marked() -> (tempfile::TempDir, App) {
    let (root, mut app) = marked();
    let _ = app.update(Message::Select("delta".into()));
    let _ = app.update(Message::ClosePanel);
    app.panel_motion.snap(false);
    for name in ["alpha", "bravo", "charlie"] {
        app.toggle_mark(name);
    }
    assert!(!app.panel_open);
    assert_eq!(app.selected.as_deref(), Some("delta"));
    (root, app)
}

/// A press that a menu row took: the row's message reaches `update` first,
/// as iced sends a widget's messages before the window's key events, then
/// the key itself, captured.
fn row_takes(app: &mut App, row: Message, key: Key) {
    settle(app, row);
    settle(
        app,
        Message::Key(key, Modifiers::empty(), iced::event::Status::Captured),
    );
}

fn repeats(app: &mut App, key: &Key) {
    for _ in 0..3 {
        settle(
            app,
            Message::KeyRepeat(
                key.clone(),
                Modifiers::empty(),
                iced::event::Status::Ignored,
            ),
        );
    }
}

#[test]
fn the_fixture_opens_the_panel_on_enter_and_marks_on_space() {
    let (_root, mut app) = selected_and_marked();
    settle(
        &mut app,
        pressed(Named::Enter, iced::event::Status::Ignored),
    );
    assert!(app.panel_open);
    let (_root, mut app) = selected_and_marked();
    settle(
        &mut app,
        pressed(Named::Space, iced::event::Status::Ignored),
    );
    assert!(app.marked.contains("delta"));
}

#[test]
fn a_held_key_that_picked_a_row_does_nothing_after() {
    let keys = [
        Key::Named(Named::Enter),
        Key::Named(Named::Space),
        Key::Character(" ".into()),
    ];
    for key in keys {
        let (_root, mut app) = selected_and_marked();
        let _ = open(&mut app);
        row_takes(
            &mut app,
            Message::BulkProgress(Event::Pick(Some(Progress::Beaten))),
            key.clone(),
        );
        assert!(!app.bulk_progress_menu, "{key:?}");
        repeats(&mut app, &key);
        assert!(!app.panel_open, "{key:?}");
        assert!(app.operation.is_none(), "{key:?}");
        assert_eq!(app.marked.len(), 3, "{key:?}");
        assert!(!app.marked.contains("delta"), "{key:?}");
    }
}

#[test]
fn a_held_space_whose_pick_hid_every_marked_game_does_nothing_after() {
    for key in [Key::Named(Named::Space), Key::Character(" ".into())] {
        let (_root, mut app) = selected_and_marked();
        app.filters.not_progress = [Some(Progress::Beaten)].into();
        app.reorder();
        assert_eq!(app.marked.len(), 3);
        let _ = open(&mut app);
        row_takes(
            &mut app,
            Message::BulkProgress(Event::Pick(Some(Progress::Beaten))),
            key.clone(),
        );
        assert!(app.marked.is_empty(), "the bar is gone");
        assert!(!app.action_bar_shown());
        repeats(&mut app, &key);
        assert!(app.marked.is_empty(), "{key:?}: delta was marked");
    }
}

#[test]
fn a_held_enter_that_picked_a_sort_opens_nothing() {
    let (_root, mut app) = selected_and_marked();
    let task = app.update(Message::Sort(crate::sort_control::Event::ToggleMenu));
    for message in answers(&app, task) {
        let _ = app.update(message);
    }
    assert!(app.sort_menu_shown());
    row_takes(
        &mut app,
        Message::Sort(crate::sort_control::Event::Pick(library::SortKey::Playtime)),
        Key::Named(Named::Enter),
    );
    assert!(!app.sort_menu);
    repeats(&mut app, &Key::Named(Named::Enter));
    assert!(!app.panel_open);
}

#[test]
fn a_key_already_repeating_when_the_menu_opened_leaves_it_and_the_marks() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    assert!(app.flow_held_key.is_none());
    repeats(&mut app, &Key::Named(Named::Escape));
    assert!(app.bulk_progress_menu_shown());
    assert_eq!(app.marked.len(), 3);
}

#[test]
fn another_key_ends_a_menus_hold() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    settle(
        &mut app,
        pressed(Named::Escape, iced::event::Status::Ignored),
    );
    assert_eq!(app.flow_held_key, Some(Key::Named(Named::Escape)));
    settle(&mut app, held(Named::Escape));
    assert_eq!(app.marked.len(), 3, "held");
    settle(
        &mut app,
        Message::Key(
            Key::Character("x".into()),
            Modifiers::empty(),
            iced::event::Status::Ignored,
        ),
    );
    assert_eq!(app.flow_held_key, None);
    settle(&mut app, held(Named::Escape));
    assert!(
        app.marked.is_empty(),
        "an Escape repeat after another press acts"
    );
}

#[test]
fn a_captured_enter_outside_the_library_holds_nothing() {
    let (_root, mut app) = marked();
    let _ = app.update(Message::Section(crate::sidebar::Section::Settings));
    assert!(app.settings.is_some());
    settle(
        &mut app,
        pressed(Named::Enter, iced::event::Status::Captured),
    );
    assert_eq!(app.flow_held_key, None);
}

#[test]
fn a_held_escape_that_closed_the_sort_menu_keeps_the_marks() {
    let (_root, mut app) = marked();
    let task = app.update(Message::Sort(crate::sort_control::Event::ToggleMenu));
    for message in answers(&app, task) {
        let _ = app.update(message);
    }
    assert!(app.sort_menu_shown());
    settle(
        &mut app,
        pressed(Named::Escape, iced::event::Status::Ignored),
    );
    assert!(!app.sort_menu);
    for _ in 0..3 {
        settle(&mut app, held(Named::Escape));
    }
    assert_eq!(app.marked.len(), 3);
}

// Dialogs.

type Dialog = (&'static str, fn(&mut App));

fn dialogs() -> [Dialog; 4] {
    [
        ("close prompt", |app| app.close_prompt = true),
        ("hook stop", |app| {
            app.hook_stop_confirm = Some("alpha".into());
        }),
        ("remove", |app| {
            let _ = app.update(Message::Remove("delta".into()));
            assert!(app.removal.is_some());
        }),
        ("notes", |app| {
            let _ = app.update(Message::Notes(crate::notes_dialog::Event::Open(
                "alpha".into(),
            )));
            assert!(app.notes.is_some());
        }),
    ]
}

#[test]
fn every_dialog_blocks_the_menu_and_its_picks() {
    for (name, dialog) in dialogs() {
        // The button does nothing behind it, not even look for itself.
        let (_root, mut app) = marked();
        dialog(&mut app);
        let task = app.update(Message::BulkProgress(Event::ToggleMenu));
        assert!(answers(&app, task).is_empty(), "{name}: asked");
        let _ = try_open(&mut app);
        assert!(!app.bulk_progress_menu, "{name}: opened");

        // A late open, which only `library_menu_may_open` stops.
        let (_root, mut app) = marked();
        let task = app.update(Message::BulkProgress(Event::ToggleMenu));
        let replies = answers(&app, task);
        assert!(!replies.is_empty(), "{name}");
        dialog(&mut app);
        for message in replies {
            let _ = app.update(message);
        }
        assert!(!app.bulk_progress_menu, "{name}: opened late");

        // A menu that was open stops showing, and its rows pick nothing.
        let (_root, mut app) = marked();
        let _ = open(&mut app);
        dialog(&mut app);
        assert!(!app.bulk_progress_menu_shown(), "{name}: still shown");
        // Nor would one whatever closed it missed.
        app.bulk_progress_menu = true;
        assert!(!app.bulk_progress_menu_shown(), "{name}: shown over it");
        // The pick comes with the flag still set, so only the dialog stops it.
        let task = app.update(Message::BulkProgress(Event::Pick(Some(Progress::Beaten))));
        assert!(
            run_counting(task, false, 0, is_saved).messages.is_empty(),
            "{name}: wrote"
        );
        assert_eq!(shown(&app, "charlie"), None, "{name}");
        assert!(!app.progress_writes.pending(), "{name}");
        assert!(app.dialog_open(), "{name}: the dialog stays");
    }
}

#[test]
fn a_rescan_that_drops_every_marked_game_closes_the_menu() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let left: Vec<Card> = library()
        .into_iter()
        .filter(|card| card.name == "delta")
        .collect();
    let _ = app.update(Message::Loaded(Ok(left)));
    assert!(app.marked.is_empty());
    assert!(!app.bulk_progress_menu);
}

#[test]
fn a_search_that_hides_every_marked_game_closes_the_menu() {
    let (_root, mut app) = marked();
    let _ = open(&mut app);
    let _ = app.update(Message::SearchChanged("delta".into()));
    assert!(app.marked.is_empty());
    assert!(!app.bulk_progress_menu);
}

#[test]
fn a_reply_after_the_app_began_exiting_only_ends_its_writes() {
    let (_root, mut app) = marked();
    let task = pick(&mut app, Some(Progress::Beaten));
    let saved = reply(task);
    app.exiting = true;
    app.refreshing = false;
    let task = app.update(Message::BulkProgress(Event::Saved(Saved {
        games: saved.games,
        results: Ok(vec![
            (Err("disk full".into()), None),
            (Ok(Guarded::Gone), None),
            (Ok(Guarded::Set(true)), Some(Progress::Beaten)),
        ]),
    })));
    assert!(!app.progress_writes.pending(), "the close stops waiting");
    assert!(notice(&app).is_none());
    assert!(!app.refreshing, "no reload");
    assert_eq!(shown(&app, "alpha"), Some(Progress::Beaten), "not put back");
    assert!(run_counting(task, false, 0, is_saved).messages.is_empty());
}
