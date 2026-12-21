//! The Dock's side of the app, on any OS: its menu, what its events do, the
//! close that keeps running, and the answers to a quit AppKit waits on.

use iced::window;
use wineo_core::capabilities::Feature;
use wineo_core::launch::StartOutcome;
use wineo_core::library::OnStart;

use super::*;
use crate::sort_control::tests::{Ran, run_counting};
use crate::tray::tests::example;
use crate::{App, Message, OperationKind};

/// The example library with the Dock installed, as macOS's launch leaves it,
/// and an AppKit that waits on every quit and takes every answer.
pub(crate) fn docked() -> App {
    let mut app = example();
    dock(&mut app);
    app
}

pub(crate) fn dock(app: &mut App) {
    app.dock.installed = true;
    app.dock.appkit = AppKit {
        reply: |_| true,
        waiting: || true,
    };
}

/// The un-minimizes and focus requests `task` makes, in order.
pub(crate) fn window_actions(task: iced::Task<Message>) -> Vec<(&'static str, window::Id)> {
    use iced_runtime::window::Action as Window;
    let mut actions = Vec::new();
    crate::test_tasks::each_action(task, |action| match action {
        iced_runtime::Action::Window(Window::Minimize(id, false)) => {
            actions.push(("restore", id));
        }
        iced_runtime::Action::Window(Window::GainFocus(id)) => actions.push(("focus", id)),
        _ => {}
    });
    actions
}

fn unminimizes_then_focuses(actions: &[(&str, window::Id)], id: window::Id) -> bool {
    let at = |wanted: &str| actions.iter().position(|&action| action == (wanted, id));
    matches!((at("restore"), at("focus")), (Some(restore), Some(focus)) if restore < focus)
}

fn ids(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

fn titles(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.title.as_str()).collect()
}

fn run(task: iced::Task<Message>) -> Ran {
    run_counting(task, false, 0, |_| false)
}

fn asks_for_the_exit(ran: &Ran) -> bool {
    ran.messages
        .iter()
        .any(|message| matches!(message, Message::Exit))
}

#[test]
fn the_menu_is_the_trays_three_play_rows_then_add() {
    let app = example();
    let items = items(&app.tray_menu());
    // Old Game is fourth, Hollow Knight runs, and no Stop rows.
    assert_eq!(
        ids(&items),
        ["play:stardew", "play:notepad", "play:celeste", "add"]
    );
    assert_eq!(
        titles(&items),
        [
            "Play Stardew Valley",
            "Play Notepad++",
            "Play Celeste",
            "Add to library..."
        ]
    );
}

#[test]
fn linux_only_games_leave_the_menu_and_the_next_one_moves_up() {
    let mut app = example();
    let card = app
        .cards
        .iter_mut()
        .find(|card| card.name == "stardew")
        .unwrap();
    card.refused = Some(Feature::Steam);
    assert_eq!(
        ids(&items(&app.tray_menu())),
        ["play:notepad", "play:celeste", "play:old", "add"]
    );
}

#[test]
fn titles_are_cut_but_keep_their_underscores() {
    let menu = tray::Menu {
        play: vec![
            tray::Row::play("snake", "snake_case_game"),
            tray::Row::play("long", &"x".repeat(50)),
        ],
        ..tray::Menu::default()
    };
    let items = items(&menu);
    assert_eq!(items[0].title, "Play snake_case_game");
    assert_eq!(items[1].title, format!("Play {}…", "x".repeat(39)));
    assert_eq!(ids(&items), ["play:snake", "play:long", "add"]);
}

#[test]
fn an_empty_library_leaves_only_add() {
    assert_eq!(ids(&items(&tray::Menu::default())), ["add"]);
}

#[test]
fn each_event_is_the_trays() {
    assert_eq!(tray_event(&Event::Reopen), Some(tray::Event::Open));
    assert_eq!(
        tray_event(&Event::Row("add".into())),
        Some(tray::Event::Add)
    );
    assert_eq!(
        tray_event(&Event::Row("play:a:b".into())),
        Some(tray::Event::Play("a:b".into()))
    );
    assert_eq!(tray_event(&Event::Row("stop:a".into())), None);
    assert_eq!(tray_event(&Event::Quit), Some(tray::Event::Quit));
}

#[test]
fn the_menu_reaches_the_dock_only_once_installed_and_follows_the_tray() {
    let mut app = example();
    let _ = app.update(Message::Pressed);
    assert!(app.dock.items.is_empty(), "not installed");

    app.dock.installed = true;
    let _ = app.update(Message::Pressed);
    assert_eq!(app.dock.items, items(&app.tray_menu()));

    // A game the poll saw stop moves up, as in the tray.
    let played = jiff::Timestamp::from_second(1000).unwrap();
    let _ = app.update(Message::TrayPlayed("old".into(), Some(played)));
    assert_eq!(
        ids(&app.dock.items),
        ["play:old", "play:stardew", "play:notepad", "add"]
    );
}

#[test]
fn closing_the_window_keeps_running_whatever_the_tray_settings_say() {
    let mut app = docked();
    // Quit is the default close, and no tray shows.
    assert_eq!(app.desktop.close, wineo_core::library::CloseWindow::Quit);
    assert!(!app.tray_shown());
    let close = app.update(app.window_event(window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    assert!(!app.exiting && !app.closing && !app.close_prompt);
    let ran = run(close);
    assert!(!ran.exits && !asks_for_the_exit(&ran));
}

#[test]
fn closing_over_foreground_work_keeps_running_without_asking() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    assert!(app.foreground_busy());
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    assert!(!app.close_prompt && !app.closing);
}

#[test]
fn without_the_dock_closing_quits() {
    let mut app = example();
    let close = app.update(app.window_event(window::Event::CloseRequested));
    assert!(app.exiting);
    let ran = run(close);
    assert!(ran.exits && !asks_for_the_exit(&ran));
}

#[test]
fn a_dock_click_reopens_the_window() {
    let mut app = docked();
    let _ = app.update(Message::OpenCard("celeste".into()));
    let first = app.main_window.unwrap();
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    let _ = app.update(Message::Dock(Event::Reopen));
    assert!(app.main_window.is_some_and(|second| second != first));
    assert!(app.focused);
    assert_eq!(app.selected.as_deref(), Some("celeste"));
}

#[test]
fn a_play_row_starts_like_the_trays() {
    let mut app = docked();
    let _ = app.update(Message::Dock(Event::Row("play:stardew".into())));
    assert!(app.operation.as_ref().is_some_and(|operation| {
        operation.name == "stardew" && operation.kind == OperationKind::Start
    }));
}

#[test]
fn add_opens_the_chooser_in_a_closed_window() {
    let mut app = docked();
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    let _ = app.update(Message::Dock(Event::Row("add".into())));
    assert!(app.main_window.is_some());
    assert!(matches!(app.flow, Some(ref page) if page.rows().is_some()));
}

#[test]
fn a_start_hides_the_window_and_its_end_brings_it_back() {
    let mut app = docked();
    app.desktop.on_start = OnStart::Hide;
    let _ = app.update(Message::Dock(Event::Row("play:stardew".into())));
    let _ = app.update(Message::StartFinished(
        "stardew".into(),
        Ok(StartOutcome::Started),
    ));
    assert_eq!(app.main_window, None);
    let generation = app.tray.poll_generation;
    let _ = app.update(Message::TrayPolled(generation, Default::default()));
    assert!(app.main_window.is_some());
}

#[test]
fn quitting_with_nothing_running_answers_yes_at_the_exits_last_step() {
    let mut app = docked();
    let quit = app.update(Message::Dock(Event::Quit));
    assert!(app.exiting && !app.close_prompt);
    // Not before the window is gone and the exit's waits are over.
    assert!(app.dock.answers.is_empty());
    let ran = run(quit);
    assert!(asks_for_the_exit(&ran));
    assert!(!ran.exits, "the exit waits for its last step");
    let exit = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
    assert!(!app.dock.quit_asked);
    // AppKit took the yes and ends the process itself.
    assert!(!run(exit).exits);
}

#[test]
fn a_yes_appkit_doesnt_take_exits_through_iced() {
    let mut app = docked();
    app.dock.appkit.reply = |_| false;
    let _ = app.update(Message::Dock(Event::Quit));
    let exit = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
    assert!(run(exit).exits);
}

#[test]
fn a_cancelled_close_prompt_answers_no() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    let _ = app.update(Message::Dock(Event::Quit));
    assert!(app.close_prompt);
    assert!(app.main_window.is_some(), "the question needs the window");
    assert!(app.dock.answers.is_empty(), "still deciding");
    let _ = app.update(Message::KeepWorking);
    assert_eq!(app.dock.answers, [false]);
    assert!(!app.dock.quit_asked);
    // Nothing more to answer.
    let _ = app.update(Message::Pressed);
    assert_eq!(app.dock.answers, [false]);
}

#[test]
fn quitting_at_the_close_prompt_answers_yes() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    let _ = app.update(Message::Dock(Event::Quit));
    assert!(app.close_prompt);
    let force = app.update(Message::ForceCloseWork);
    assert!(app.dock.answers.is_empty());
    assert!(asks_for_the_exit(&run(force)));
    let _ = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
}

#[test]
fn an_exit_nobody_asked_about_answers_nothing() {
    let mut app = docked();
    let exit = app.update(Message::Exit);
    assert!(app.dock.answers.is_empty());
    assert!(run(exit).exits);
}

#[test]
fn only_a_quit_puts_appkit_waiting() {
    let mut app = docked();
    let _ = app.update(Message::Dock(Event::Reopen));
    let _ = app.update(Message::Dock(Event::Row("add".into())));
    assert!(!app.dock.quit_asked);
    assert!(app.dock.answers.is_empty());
}

#[test]
fn deciding_against_needs_every_way_out_gone() {
    assert!(decided_against(false, false, false));
    assert!(!decided_against(true, false, false));
    assert!(!decided_against(false, true, false));
    assert!(!decided_against(false, false, true));
}

#[test]
fn closing_the_window_at_the_prompt_answers_no_and_keeps_the_prompt() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    let _ = app.update(Message::Dock(Event::Quit));
    assert!(app.close_prompt && app.main_window.is_some());
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    assert_eq!(app.main_window, None);
    assert_eq!(app.dock.answers, [false], "AppKit isn't left waiting");
    assert!(
        app.close_prompt && !app.closing && !app.exiting,
        "as on Linux"
    );
}

#[test]
fn the_prompt_brings_back_a_minimized_window() {
    let mut app = docked();
    let id = app.main_window.unwrap();
    let _ = app.start_named("stardew".into());
    let quit = app.update(Message::Dock(Event::Quit));
    assert!(app.close_prompt);
    assert!(unminimizes_then_focuses(&window_actions(quit), id));
}

#[test]
fn a_dock_click_brings_back_a_minimized_window() {
    let mut app = docked();
    let id = app.main_window.unwrap();
    let reopen = app.update(Message::Dock(Event::Reopen));
    assert!(unminimizes_then_focuses(&window_actions(reopen), id));
}

#[test]
fn a_quit_appkit_isnt_waiting_on_does_nothing() {
    let mut app = docked();
    app.dock.appkit.waiting = || false;
    let _ = app.start_named("stardew".into());
    let quit = app.update(Message::Dock(Event::Quit));
    assert!(!app.close_prompt && !app.closing && !app.exiting);
    assert!(!app.dock.quit_asked);
    assert!(app.dock.answers.is_empty());
    assert!(!asks_for_the_exit(&run(quit)));
}

#[test]
fn while_closing_the_dock_starts_and_shows_nothing() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    let _ = app.update(Message::Dock(Event::Quit));
    let _ = app.update(Message::CancelAndClose);
    assert!(app.closing && !app.exiting);
    let _ = app.hide_window();
    for event in [
        Event::Reopen,
        Event::Row("add".into()),
        Event::Row("play:notepad".into()),
    ] {
        let _ = app.update(Message::Dock(event));
        assert_eq!(app.main_window, None);
        assert!(app.flow.is_none());
        assert!(
            app.operation
                .as_ref()
                .is_some_and(|operation| operation.name == "stardew")
        );
    }
}

#[test]
fn behind_the_prompt_the_dock_does_what_the_tray_does() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    let _ = app.update(Message::Dock(Event::Quit));
    assert!(app.close_prompt && !app.closing);
    let _ = app.update(Message::Dock(Event::Row("add".into())));
    let mut tray = docked();
    tray.dock.installed = false;
    let _ = tray.start_named("stardew".into());
    let _ = tray.update(Message::Tray(tray::Event::Quit));
    let _ = tray.update(Message::Tray(tray::Event::Add));
    assert_eq!(app.flow.is_some(), tray.flow.is_some());
    assert_eq!(app.close_prompt, tray.close_prompt);
}

#[test]
fn a_stale_row_for_a_linux_only_game_starts_nothing() {
    let mut app = docked();
    let _ = app.update(Message::Pressed);
    assert!(ids(&app.dock.items).contains(&"play:stardew"));
    let card = app
        .cards
        .iter_mut()
        .find(|card| card.name == "stardew")
        .unwrap();
    card.refused = Some(Feature::Steam);
    let _ = app.update(Message::Dock(Event::Row("play:stardew".into())));
    assert!(app.operation.is_none());
    assert!(app.main_window.is_some());
}

#[test]
fn a_stale_row_for_a_game_thats_gone_only_shows_the_window() {
    let mut app = docked();
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    let _ = app.update(Message::Dock(Event::Row("play:removed-since".into())));
    assert!(app.operation.is_none());
    assert!(app.main_window.is_some());
}

#[test]
fn the_dock_listens_once_installed_and_polls_while_the_window_is_away() {
    let mut app = example();
    assert!(!app.dock_listens());
    app.focused = false;
    assert!(!app.light_poll_runs(), "no tray and no Dock");
    dock(&mut app);
    assert!(app.dock_listens());
    assert!(app.light_poll_runs());
    app.focused = true;
    assert!(!app.light_poll_runs(), "the rescan runs instead");
    app.focused = false;
    app.closing = true;
    assert!(!app.light_poll_runs());
    assert!(app.dock_listens(), "the exit still answers a quit");
}

/// What iced tells recipes apart by.
fn recipes(subscription: iced::Subscription<Message>) -> Vec<u64> {
    use std::hash::Hasher as _;

    use iced::advanced::subscription::{Hasher, into_recipes};

    into_recipes(subscription)
        .iter()
        .map(|recipe| {
            let mut hasher = Hasher::default();
            recipe.hash(&mut hasher);
            hasher.finish()
        })
        .collect()
}

#[test]
fn the_app_subscribes_to_the_dock_once_installed() {
    let events = recipes(subscription());
    assert_eq!(events.len(), 1);
    let mut app = example();
    assert!(!recipes(app.subscription()).contains(&events[0]));
    dock(&mut app);
    assert!(recipes(app.subscription()).contains(&events[0]));
}

#[test]
fn a_close_that_arrives_after_the_exit_began_leaves_the_yes() {
    let mut app = docked();
    let _ = app.update(Message::Dock(Event::Quit));
    assert!(app.exiting);
    let _ = app.update(app.window_event(window::Event::CloseRequested));
    assert!(app.dock.answers.is_empty());
    let _ = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
}

#[test]
fn a_hide_once_the_exit_began_answers_nothing_even_with_a_prompt_up() {
    let mut app = docked();
    let _ = app.start_named("stardew".into());
    let _ = app.update(Message::Dock(Event::Quit));
    let _ = app.update(Message::ForceCloseWork);
    assert!(app.exiting && app.prompt_showing());
    let _ = app.hide_window();
    assert!(app.dock.answers.is_empty());
    let _ = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
}

#[test]
fn the_dock_quit_raises_its_prompt_once() {
    let mut app = docked();
    let id = app.main_window.unwrap();
    let _ = app.start_named("stardew".into());
    let quit = app.update(Message::Dock(Event::Quit));
    assert!(app.close_prompt);
    assert_eq!(window_actions(quit), [("restore", id), ("focus", id)]);
}

#[test]
fn only_linux_has_the_tray_service() {
    assert_eq!(crate::tray_service(), cfg!(target_os = "linux"));
}
