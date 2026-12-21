use std::fs;

use iced::event::Status;
use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::paths::Paths;

use crate::language::tr;
use crate::library::load_read_on;
use crate::{App, Message};

const WINE: &str = "prefix = '/tmp/p'\narch = 'win64'\n\
    [targets.game]\nexe = 'game.exe'\ndefault = true\n";

/// A library a portable root could bring from Linux: a Steam game, a
/// Proton game, and a native one.
fn library(capabilities: Capabilities) -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for (name, text) in [
        (
            "steam-game",
            "kind = 'proxied'\nlauncher = 'steam'\napp_id = '10'\n".to_owned(),
        ),
        ("proton-game", format!("runner = 'GE-Proton10-1'\n{WINE}")),
        (
            "native-game",
            "kind = 'native'\n[targets.game]\nexe = '/bin/true'\ndefault = true\n".to_owned(),
        ),
    ] {
        fs::write(paths.environment_config(name), text).unwrap();
    }
    let mut app = App::boot_on(paths.clone(), capabilities).0;
    let cards = load_read_on(&paths, capabilities).unwrap().cards;
    app.merge(cards);
    (root, app)
}

fn refused(app: &App, name: &str) -> Option<Feature> {
    app.cards
        .iter()
        .find(|card| card.name == name)
        .unwrap()
        .refused
}

#[test]
fn the_macos_list_marks_what_portable_roots_bring_from_linux() {
    let (_root, mac) = library(Capabilities::MACOS);
    assert_eq!(refused(&mac, "steam-game"), Some(Feature::Steam));
    assert_eq!(refused(&mac, "proton-game"), Some(Feature::LinuxRunners));
    assert_eq!(refused(&mac, "native-game"), None);
    let card = mac.cards.iter().find(|card| card.name == "proton-game");
    assert_eq!(card.unwrap().state_word(), super::label());

    let (_root, linux) = library(Capabilities::LINUX);
    for name in ["steam-game", "proton-game", "native-game"] {
        assert_eq!(refused(&linux, name), None, "{name}");
    }
}

fn shown(app: &App) -> Vec<String> {
    crate::layout_probe::texts(app.view(), app.window_size)
}

/// Every way in that starts the selected game: Play, a double click, Enter
/// with the panel open, and the controller's press of it.
fn try_every_start(app: &mut App, name: &str) {
    let _ = app.update(Message::OpenCard(name.into()));
    // A panel still sliding in takes no input.
    app.panel_motion.snap(true);
    assert!(app.panel_open);
    let _ = app.update(Message::Play);
    let _ = app.update(Message::DoubleClick(name.into()));
    let _ = app.update(Message::Key(
        Key::Named(Named::Enter),
        Modifiers::empty(),
        Status::Ignored,
    ));
    let _ = app.update(Message::PadKey(
        Key::Named(Named::Enter),
        Modifiers::empty(),
        false,
    ));
}

#[test]
fn a_linux_only_game_shows_the_label_and_nothing_starts_it() {
    for name in ["steam-game", "proton-game"] {
        let (_root, mut mac) = library(Capabilities::MACOS);
        try_every_start(&mut mac, name);
        assert!(mac.operation.is_none(), "{name} started");
        let texts = shown(&mac);
        // In the panel, where Play would be, just before Stop.
        let stop = texts.iter().position(|text| *text == tr!("panel-stop"));
        assert_eq!(
            texts.get(stop.unwrap() - 1),
            Some(&super::label()),
            "{name}: {texts:?}"
        );
        for play in [tr!("panel-play"), tr!("panel-launch")] {
            assert!(!texts.contains(&play), "{texts:?}");
        }
        assert!(!texts.contains(&tr!("panel-install")), "{texts:?}");
        // The tray's Play goes through the same check.
        let _ = mac.start_named(name.to_owned());
        assert!(mac.operation.is_none(), "{name} started from the tray");
    }
}

#[test]
fn a_linux_only_game_keeps_its_settings_and_notes() {
    let (_root, mut mac) = library(Capabilities::MACOS);
    let _ = mac.update(Message::OpenCard("proton-game".into()));
    mac.panel_motion.snap(true);
    let _ = mac.update(Message::Notes(crate::notes_dialog::Event::Open(
        "proton-game".into(),
    )));
    assert!(mac.notes.is_some());
    mac.notes = None;
    let _ = mac.update(Message::Context("proton-game".into()));
    let texts = shown(&mac);
    for label in [tr!("menu-settings"), tr!("menu-remove")] {
        assert!(texts.contains(&label), "{label}: {texts:?}");
    }
    // Nothing that runs in its prefix.
    assert!(!texts.contains(&tr!("menu-run-program")), "{texts:?}");
    let _ = mac.update(Message::ContextSettings("proton-game".into()));
    assert!(mac.settings.is_some());
}

#[test]
fn on_linux_the_same_game_starts() {
    let (_root, mut linux) = library(Capabilities::LINUX);
    let _ = linux.update(Message::OpenCard("proton-game".into()));
    linux.panel_motion.snap(true);
    let texts = shown(&linux);
    assert!(!texts.contains(&super::label()), "{texts:?}");
    assert!(texts.contains(&tr!("panel-launch")), "{texts:?}");
    let _ = linux.update(Message::Play);
    assert!(linux.operation.is_some());
}

#[test]
fn a_linux_only_steam_game_offers_no_install() {
    let mut card = crate::tests::steam_card("owned", wineo_core::steam::AppState::NotInstalled);
    assert!(crate::panel::install_enabled(&card, false));
    card.refused = Some(Feature::Steam);
    assert!(!crate::panel::install_enabled(&card, false));
}

#[test]
fn only_the_refused_game_is_linux_only() {
    let (_root, mac) = library(Capabilities::MACOS);
    assert!(mac.linux_only("proton-game"));
    assert!(!mac.linux_only("native-game"));
}

/// Loads a CrossOver environment with a setting CrossOver lacks on each
/// list, in a child where the name means CrossOver.
#[test]
fn a_crossover_setting_is_linux_only_just_on_the_macos_list() {
    let test = "linux_only::tests::a_crossover_setting_is_linux_only_just_on_the_macos_list";
    if !crate::test_child::is(test) {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("CrossOver.app");
        crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
        for platform in ["linux", "macos"] {
            crate::test_child::run(test, platform, &app);
        }
        return;
    }
    let capabilities = Capabilities::current();
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for (name, setting) in [("plain", ""), ("tuned", "gamemode = true\n")] {
        fs::write(
            paths.environment_config(name),
            format!("{setting}runner = 'crossover'\n{WINE}"),
        )
        .unwrap();
    }
    let mut app = App::boot_on(paths.clone(), capabilities).0;
    app.merge(load_read_on(&paths, capabilities).unwrap().cards);
    assert_eq!(refused(&app, "plain"), None);
    let wanted = capabilities.is_macos().then_some(Feature::Gamemode);
    assert_eq!(refused(&app, "tuned"), wanted);
}
