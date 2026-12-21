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

/// The example library with the Dock installed, as macOS's launch leaves it.
fn docked() -> App {
    let mut app = example();
    app.dock.installed = true;
    app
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
    assert!(!ran.exits, "AppKit ends the process, not iced");
    let exit = app.update(Message::Exit);
    assert_eq!(app.dock.answers, [true]);
    assert!(!app.dock.quit_asked);
    // Off macOS, and off the main thread, no answer reaches AppKit, so
    // iced exits as usual.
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
