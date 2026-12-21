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
    // Laid out, since the keys only act on a card the grid shows.
    app.viewport_width = 1000.0;
    app.reorder();
    app.snap_grid();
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
const STARTS: [fn(&mut App, &str); 4] = [
    |app, _| {
        let _ = app.update(Message::Play);
    },
    |app, name| {
        let _ = app.update(Message::DoubleClick(name.into()));
    },
    |app, _| {
        let task = app.update(Message::Key(
            Key::Named(Named::Enter),
            Modifiers::empty(),
            Status::Ignored,
        ));
        crate::app_pad::tests::settle(app, task);
    },
    |app, _| pad_press(app),
];

fn open_panel(app: &mut App, name: &str) {
    let _ = app.update(Message::OpenCard(name.into()));
    // A panel still sliding in takes no input.
    app.panel_motion.snap(true);
    assert!(app.panel_open);
}

/// Focuses the window, which opens the controller's gate, and presses A.
fn pad_press(app: &mut App) {
    use crate::pad::{PadEvent, PadId, Raw};
    let id = iced::window::Id::unique();
    app.main_window = Some(id);
    let _ = app.update(Message::Window(id, iced::window::Event::Focused));
    assert!(app.pad_gate_open());
    let connected = PadEvent::Connected(PadId::Gilrs(0), crate::app_pad::tests::xbox());
    let _ = app.update(Message::Pad(connected));
    crate::app_pad::tests::tap(app, Raw::South);
}

#[test]
fn a_linux_only_game_shows_the_label_and_nothing_starts_it() {
    for name in ["steam-game", "proton-game"] {
        let (_root, mut mac) = library(Capabilities::MACOS);
        open_panel(&mut mac, name);
        for (way, start) in STARTS.iter().enumerate() {
            start(&mut mac, name);
            assert!(mac.operation.is_none(), "{name} started by way {way}");
        }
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
fn the_hint_bar_names_no_play_over_a_linux_only_games_panel() {
    let words = |capabilities, open: bool| -> Vec<String> {
        let (_root, mut app) = library(capabilities);
        pad_press(&mut app);
        app.close_panel();
        app.selected = Some("proton-game".into());
        if open {
            open_panel(&mut app, "proton-game");
        }
        app.pad_hints().into_iter().map(|hint| hint.word).collect()
    };
    let play = tr!("hint-play");
    let linux = words(Capabilities::LINUX, true);
    assert!(linux.contains(&play), "{linux:?}");
    let mac = words(Capabilities::MACOS, true);
    let rest: Vec<_> = linux.into_iter().filter(|word| *word != play).collect();
    assert_eq!(mac, rest);
    // Closed, A still opens the panel.
    assert!(words(Capabilities::MACOS, false).contains(&tr!("hint-open")));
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

    // Each way the test above tries works here, so it tries them for real.
    for (way, start) in STARTS.iter().enumerate() {
        let (_root, mut linux) = library(Capabilities::LINUX);
        open_panel(&mut linux, "proton-game");
        start(&mut linux, "proton-game");
        assert!(linux.operation.is_some(), "way {way} starts nothing");
    }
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

/// GOG and Epic games with an update waiting or one cut short, a clone of
/// one, and an installed Steam game, as a portable root could bring them.
/// `refused` marks them Linux only.
fn store_app(refused: bool) -> (tempfile::TempDir, App) {
    use crate::epic_library::EpicCard;
    use crate::gog_library::GogCard;
    use crate::library::CardKind;
    use wineo_core::gog::update::UpdateState;
    let (root, mut app) = library(Capabilities::MACOS);
    let gog = |unfinished, blocked_by: Option<&str>| {
        Some(GogCard {
            gog_id: Some("1094900565".into()),
            unfinished,
            blocked_by: blocked_by.map(str::to_owned),
            install: false,
            version: Some("1.0".into()),
        })
    };
    let epic = |unfinished| {
        Some(EpicCard {
            app: "Anemone".into(),
            unfinished,
            installed_version: None,
            dlc: Vec::new(),
        })
    };
    let store = |name: &str, feature| {
        let mut card = crate::tests::card(name, wineo_core::runtime::State::Inactive, 0);
        card.kind = Some(CardKind::Wine);
        card.refused = refused.then_some(feature);
        card
    };
    let mut cards = Vec::new();
    for (name, unfinished, blocked) in [
        ("gog", false, None),
        ("gog-cut", true, None),
        ("gog-copy", false, Some("gog-cut")),
    ] {
        let mut card = store(name, Feature::Gog);
        card.gog = gog(unfinished, blocked);
        cards.push(card);
    }
    for (name, unfinished) in [
        ("epic", None),
        ("epic-cut", Some(wineo_core::epic::game::Work::Install)),
    ] {
        let mut card = store(name, Feature::Epic);
        card.epic = epic(unfinished);
        cards.push(card);
    }
    let mut steam = crate::tests::steam_card("steam", wineo_core::steam::AppState::Installed);
    steam.refused = refused.then_some(Feature::Steam);
    cards.push(steam);
    app.cards = cards;
    app.gog_updates.insert(
        "gog".into(),
        crate::gog_library::tests::status("gog", UpdateState::Available, true),
    );
    app.epic_updates.insert(
        "epic",
        crate::epic_library::tests::status(
            "epic",
            wineo_core::epic::update::UpdateState::Available,
        ),
    );
    (root, app)
}

/// What the grid, the list, the panel, and the menu say about store work.
fn store_words() -> [String; 9] {
    use crate::gog_library::{Badge, finish_label, interrupted_note};
    [
        Badge::UpdateAvailable.label(),
        finish_label(false),
        finish_label(true),
        interrupted_note(false),
        interrupted_note(true),
        crate::gog_library::blocked_note("gog-cut"),
        tr!("menu-update"),
        tr!("menu-version"),
        tr!("menu-uninstall"),
    ]
}

/// Every text the store cards show anywhere.
fn store_texts(app: &mut App) -> Vec<String> {
    let mut texts = Vec::new();
    for layout in [
        crate::grid_motion::ViewLayout::Grid,
        crate::grid_motion::ViewLayout::List,
    ] {
        app.layout = layout;
        app.reorder();
        app.snap_grid();
        texts.extend(shown(app));
    }
    for name in STORE_CARDS {
        let _ = app.update(Message::OpenCard(name.into()));
        app.panel_motion.snap(true);
        assert!(app.panel_open);
        texts.extend(shown(app));
        let _ = app.update(Message::Context(name.into()));
        assert!(app.action_menu.is_some());
        texts.extend(shown(app));
        app.action_menu = None;
        app.close_panel();
    }
    texts
}

const STORE_CARDS: [&str; 6] = ["gog", "gog-cut", "gog-copy", "epic", "epic-cut", "steam"];

#[test]
fn a_linux_only_store_game_shows_no_store_action() {
    let (_root, mut linux) = store_app(false);
    let shows = store_texts(&mut linux);
    let (_root, mut mac) = store_app(true);
    let hides = store_texts(&mut mac);
    for word in store_words() {
        assert!(shows.contains(&word), "{word} never shows: {shows:?}");
        assert!(!hides.contains(&word), "{word} on a Linux-only game");
    }
    // What it is and what's left to do with it stay.
    for label in [super::label(), tr!("menu-settings"), tr!("menu-remove")] {
        assert!(hides.contains(&label), "{label}: {hides:?}");
    }
}

/// Whether a message did its work.
type Check = fn(&App) -> bool;

#[test]
fn a_linux_only_store_game_runs_no_store_action() {
    let version = |name: &str| Message::Version(crate::version_picker::Event::Open(name.into()));
    let ways: [(Message, Check); 6] = [
        (Message::GogUpdate("gog".into()), |app| app.flow.is_some()),
        (Message::GogUpdate("gog-cut".into()), |app| {
            app.flow.is_some()
        }),
        (Message::EpicUpdate("epic".into()), |app| app.flow.is_some()),
        (Message::EpicUpdate("epic-cut".into()), |app| {
            app.flow.is_some()
        }),
        (version("gog"), |app| app.version.is_some()),
        (Message::Uninstall("steam".into()), |app| {
            app.steam_request.is_some()
        }),
    ];
    for (message, ran) in ways {
        let (_root, mut linux) = store_app(false);
        let _ = linux.update(message.clone());
        assert!(ran(&linux), "{message:?} does nothing on Linux");
        let (_root, mut mac) = store_app(true);
        let _ = mac.update(message.clone());
        assert!(!ran(&mac), "{message:?} ran on a Linux-only game");
    }
    // What an open version picker asks before it updates.
    let (_root, linux) = store_app(false);
    let (_root, mac) = store_app(true);
    assert!(linux.gog_update_enabled(&linux.cards[0]));
    assert!(!mac.gog_update_enabled(&mac.cards[0]));
}
