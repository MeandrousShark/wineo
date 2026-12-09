//! A live switch of language. The tests that switch through the app run in
//! a test process of their own, since a switch changes the one language
//! every test thread shares; the rest switch this thread only, through
//! `with_language`.

use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use wineo_core::library::{ZOOM_MAX, ZOOM_MIN};
use wineo_core::runtime::State;
use wineo_l10n::with_language;

use super::*;
use crate::grid_motion::{CardText, GridLayout};
use crate::settings::Event as SettingsEvent;
use crate::settings::appearance::Edit;
use crate::tests::card;
use crate::{App, Message};

const CHILD: &str = "WINEO_GUI_LANGUAGE_SWITCH_CHILD";
const PIRATE: &str = "en-x-pirate";

/// A game never played, whose long state word leaves its playtime little
/// room beside it.
fn never_played() -> crate::library::Card {
    crate::tests::steam_card("never", wineo_core::steam::AppState::InstallQueued)
}

/// A zoom where a card that was never played wraps its playtime
/// differently in Pirate English, so its height changes with the language.
fn wrapping_zoom() -> u16 {
    let never = never_played();
    (ZOOM_MIN..=ZOOM_MAX)
        .find(|zoom| {
            // As the app lays it out, with text that compacts when small.
            let layout = GridLayout::new(*zoom).with_text(CardText::of(false, *zoom));
            let english = crate::grid::card_height(&never, layout);
            let pirate = with_language(PIRATE, || crate::grid::card_height(&never, layout));
            pirate != english
        })
        .expect("some zoom wraps the two playtimes differently")
}

/// An app with a never-played card at `wrapping_zoom`, and the order built
/// for this thread's language.
fn wrapping_app() -> App {
    let mut app = crate::tests::app();
    app.cards = vec![never_played(), card("played", State::Stopped, 3600)];
    app.zoom = wrapping_zoom();
    app.reorder();
    app
}

#[test]
fn a_language_switch_puts_the_grid_at_rest_in_its_new_slots() {
    let mut app = wrapping_app();
    app.snap_grid();
    crate::settings::open_global_loaded(&mut app);
    live::take();
    let before = app.grid_motion.generation();
    let _ = app.update(Message::Settings(SettingsEvent::Appearance(
        Edit::Language(Some(PIRATE.to_owned())),
    )));
    assert_eq!(live::take(), [PIRATE]);
    assert_ne!(app.grid_motion.generation(), before, "snapped");
    assert!(!app.grid_motion.active());
}

fn height_of(places: &crate::grid_motion::Places, name: &str) -> f32 {
    let slot = places
        .ids
        .iter()
        .position(|slot| slot.name() == name)
        .unwrap();
    places.slots[slot].height
}

#[test]
fn a_card_whose_playtime_wraps_in_pirate_english_is_measured_again_each_switch() {
    let mut app = wrapping_app();
    let english = app.grid_places();
    assert!(
        Rc::ptr_eq(&english, &app.grid_places()),
        "kept while nothing changed"
    );
    let english_height = height_of(&english, "never");

    let pirate = with_language(PIRATE, || {
        app.reorder();
        let pirate = app.grid_places();
        assert!(
            Rc::ptr_eq(&pirate, &app.grid_places()),
            "kept in Pirate English too"
        );
        pirate
    });
    assert!(!Rc::ptr_eq(&english, &pirate));
    assert_ne!(height_of(&pirate, "never"), english_height);
    assert_eq!(
        height_of(&pirate, "played"),
        height_of(&english, "played"),
        "a duration reads the same"
    );

    app.reorder();
    let back = app.grid_places();
    assert!(!Rc::ptr_eq(&back, &pirate));
    assert_eq!(height_of(&back, "never"), english_height);

    let again = with_language(PIRATE, || {
        app.reorder();
        app.grid_places()
    });
    assert!(!Rc::ptr_eq(&again, &back));
    assert!(
        !Rc::ptr_eq(&again, &pirate),
        "measured again, not the old one"
    );
    assert_eq!(height_of(&again, "never"), height_of(&pirate, "never"));
}

#[test]
fn the_order_counts_the_language_it_was_built_in() {
    let mut app = wrapping_app();
    assert!(app.order.revision(app.order_inputs()).is_some());
    with_language(PIRATE, || {
        assert_eq!(app.order.revision(app.order_inputs()), None);
        app.reorder();
        assert!(app.order.revision(app.order_inputs()).is_some());
    });
    assert_eq!(app.order.revision(app.order_inputs()), None);
}

#[test]
fn the_tray_menu_changes_with_the_language_with_nothing_playing() {
    let mut app = crate::tests::app();
    app.cards.clear();
    let english = app.tray_menu();
    assert!(english.play.is_empty() && english.stop.is_empty());
    assert_eq!(
        english.labels(),
        ["Open wineo", "Add to library...", "-", "Quit"]
    );
    app.sync_tray_menu();
    let mut host = app.tray.menu.subscribe();
    host.mark_unchanged();

    with_language(PIRATE, || {
        let pirate = app.tray_menu();
        assert_ne!(
            pirate, english,
            "a changed menu is what the host redraws on"
        );
        assert_eq!(
            pirate.labels(),
            [
                "Board wineo",
                "Bring aboard yer library...",
                "-",
                "Abandon ship"
            ]
        );
        app.sync_tray_menu();
    });
    assert!(
        host.has_changed().unwrap(),
        "sent with no Play or Stop rows"
    );
}

#[test]
fn a_switch_through_appearance_runs_in_a_process_of_its_own() {
    run_child("appearance");
}

#[test]
fn child_process_scenario() {
    let Ok(scenario) = std::env::var(CHILD) else {
        return;
    };
    live::turn_on();
    match scenario.as_str() {
        "appearance" => switch_through_appearance(),
        other => panic!("unknown scenario {other}"),
    }
}

/// Picks Pirate English on Appearance, which switches the whole process at
/// once, then reverts it.
fn switch_through_appearance() {
    let mut app = wrapping_app();
    let english_height = height_of(&app.grid_places(), "never");
    // The tray's up, so each update pushes the menu its host shows.
    app.tray.service = true;
    app.desktop.tray = true;
    crate::settings::open_global_loaded(&mut app);
    app.sync_tray_menu();
    let mut host = app.tray.menu.subscribe();
    host.mark_unchanged();
    let _ = app.update(Message::Settings(SettingsEvent::Appearance(
        Edit::Language(Some(PIRATE.to_owned())),
    )));
    assert_eq!(wineo_l10n::active().tag, PIRATE);
    assert_eq!(key(), PIRATE);
    // The switch rebuilt the order, so nothing sorts on the spot.
    let misses = app.order.misses.get();
    let pirate = app.grid_places();
    assert_eq!(app.order.misses.get(), misses);
    assert_ne!(height_of(&pirate, "never"), english_height);
    assert_eq!(app.cards[0].playtime(), "ne'er set sail");
    assert!(host.has_changed().unwrap(), "the switch pushed the menu");
    assert_eq!(
        host.borrow_and_update().labels().last().map(String::as_str),
        Some("Abandon ship")
    );

    // Text made on another thread, as the tray's host and a launch's
    // progress make it, follows the process.
    let menu = app.tray_menu();
    let from_tray = std::thread::spawn(move || menu.labels()).join().unwrap();
    assert_eq!(from_tray.last().map(String::as_str), Some("Abandon ship"));
    let from_launch = std::thread::spawn(|| {
        crate::panel::event_status(&wineo_core::launch::LaunchEvent::Starting)
    })
    .join()
    .unwrap();
    assert_eq!(from_launch.as_deref(), Some("Hoisting the sails..."));

    let _ = app.update(Message::Settings(SettingsEvent::Revert));
    assert_eq!(wineo_l10n::active().tag, "en-US");
    assert_eq!(height_of(&app.grid_places(), "never"), english_height);
    assert_eq!(app.cards[0].playtime(), "never played");
    assert!(host.has_changed().unwrap(), "Revert pushed the menu");
    assert_eq!(
        host.borrow_and_update().labels().last().map(String::as_str),
        Some("Quit")
    );
}

fn run_child(scenario: &str) {
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "language::switch_tests::child_process_scenario",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, scenario)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = crate::test_script::KillOnDrop::new(child);
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the child never ended"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{scenario}: {}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
