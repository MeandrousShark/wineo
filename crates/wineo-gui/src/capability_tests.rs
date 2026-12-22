//! What the app shows and runs on each capability list (plan 0078, step
//! 11): the macOS list hides what it lacks and starts none of its background
//! work, and the Linux list keeps everything.

use iced::keyboard::Modifiers;
use wineo_core::capabilities::Capabilities;
use wineo_core::paths::Paths;
use wineo_core::runtime::State;
use wineo_core::steam::{Discovery, PendingGame};

use crate::language::tr;
use crate::library::CardKind;
use crate::sidebar::Section;
use crate::{App, Message, flow};

fn boot(capabilities: Capabilities) -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    (root, App::boot_on(paths, capabilities).0)
}

fn texts(app: &App) -> Vec<String> {
    crate::layout_probe::texts(app.view(), app.window_size)
}

#[test]
fn the_sidebar_drops_downloads_and_snapshots_on_macos() {
    let (_root, mut mac) = boot(Capabilities::MACOS);
    let shown = texts(&mac);
    for section in [Section::Downloads, Section::Snapshots] {
        assert!(!shown.contains(&section.label()), "{shown:?}");
        let _ = mac.update(Message::Section(section));
        assert_eq!(mac.section, Section::Library);
        let _ = mac.update(Message::SectionClicked(section));
        assert_eq!(mac.section, Section::Library);
    }
    for digit in ["4", "5"] {
        crate::shortcuts::tests::press(&mut mac, digit, Modifiers::COMMAND);
        assert_eq!(mac.section, Section::Library, "Ctrl+{digit}");
    }
    let _ = mac.update(Message::SnapshotsEnvironment("game".into()));
    assert_eq!(mac.section, Section::Library);
    assert!(mac.snapshots_page.is_none());
    // The others still go.
    crate::shortcuts::tests::press(&mut mac, "2", Modifiers::COMMAND);
    assert_eq!(mac.section, Section::Trash);

    let (_root, mut linux) = boot(Capabilities::LINUX);
    let shown = texts(&linux);
    for section in [Section::Downloads, Section::Snapshots] {
        assert!(shown.contains(&section.label()), "{shown:?}");
    }
    crate::shortcuts::tests::press(&mut linux, "4", Modifiers::COMMAND);
    assert_eq!(linux.section, Section::Downloads);
    crate::shortcuts::tests::press(&mut linux, "5", Modifiers::COMMAND);
    assert_eq!(linux.section, Section::Snapshots);
}

fn choices(capabilities: Capabilities) -> (tempfile::TempDir, App, Vec<String>) {
    let (root, mut app) = boot(capabilities);
    let _ = app.update(Message::Add);
    assert!(matches!(app.flow, Some(flow::Page::Choose(_))));
    let shown = texts(&app);
    (root, app, shown)
}

fn stores() -> [String; 5] {
    [
        tr!("flows-add-heroic"),
        tr!("flows-add-steam"),
        tr!("flows-add-gog"),
        tr!("flows-add-epic"),
        tr!("flows-add-emulated"),
    ]
}

#[test]
fn add_offers_only_new_and_prefix_on_macos() {
    let (_root, mut mac, shown) = choices(Capabilities::MACOS);
    for label in stores() {
        assert!(!shown.contains(&label), "{label}: {shown:?}");
    }
    assert!(shown.contains(&tr!("flows-add-new")));
    assert!(shown.contains(&tr!("flows-add-prefix")));
    let rows = mac.flow.as_ref().and_then(flow::Page::rows).unwrap();
    assert_eq!(rows.ids, ["add-new", "add-prefix"]);
    // The hidden choices' digits do nothing.
    for digit in ["3", "4", "5", "6", "7"] {
        crate::shortcuts::tests::press(&mut mac, digit, Modifiers::empty());
        assert!(
            matches!(mac.flow, Some(flow::Page::Choose(_))),
            "{digit} left the choices"
        );
    }
    crate::shortcuts::tests::press(&mut mac, "2", Modifiers::empty());
    assert!(matches!(mac.flow, Some(flow::Page::Prefix(_))));

    let (_root, mut linux, shown) = choices(Capabilities::LINUX);
    for label in stores() {
        assert!(shown.contains(&label), "{label}");
    }
    assert_eq!(
        linux
            .flow
            .as_ref()
            .and_then(flow::Page::rows)
            .unwrap()
            .ids
            .len(),
        7
    );
    crate::shortcuts::tests::press(&mut linux, "4", Modifiers::empty());
    assert!(matches!(linux.flow, Some(flow::Page::Steam(_))));
}

/// The action menu for a Wine game with a prefix.
fn menu_texts(capabilities: Capabilities) -> Vec<String> {
    let (_root, mut app) = boot(capabilities);
    let mut card = crate::tests::card("game", State::Inactive, 0);
    card.kind = Some(CardKind::Wine);
    card.prefix = Some("/tmp/prefix".into());
    app.merge(vec![card]);
    let _ = app.update(Message::Context("game".into()));
    texts(&app)
}

#[test]
fn the_action_menu_drops_snapshots_and_winetricks_on_macos() {
    let mac = menu_texts(Capabilities::MACOS);
    let linux = menu_texts(Capabilities::LINUX);
    for label in [tr!("menu-snapshots"), tr!("menu-winetricks")] {
        assert!(!mac.contains(&label), "{label}: {mac:?}");
        assert!(linux.contains(&label), "{label}: {linux:?}");
    }
    assert!(mac.contains(&tr!("menu-run-program")));
}

#[test]
fn winetricks_never_opens_on_macos() {
    for (capabilities, opens) in [(Capabilities::MACOS, false), (Capabilities::LINUX, true)] {
        let (_root, mut app) = boot(capabilities);
        let mut card = crate::tests::card("game", State::Inactive, 0);
        card.kind = Some(CardKind::Wine);
        card.prefix = Some("/tmp/prefix".into());
        app.merge(vec![card]);
        let _ = app.update(Message::OpenTool(
            "game".into(),
            crate::tools_page::Kind::Winetricks,
        ));
        assert_eq!(app.tool_page.is_some(), opens);
    }
}

#[test]
fn store_checks_start_only_on_linux() {
    let (_root, mut mac) = boot(Capabilities::MACOS);
    assert_eq!(mac.store_checks().units(), 0);
    assert_eq!(
        crate::gog_library::recheck(&mut mac, "game".into()).units(),
        0
    );
    assert_eq!(
        crate::epic_library::recheck(&mut mac, "game".into()).units(),
        0
    );
    assert!(!mac.epic_calls.running());

    let (_root, mut linux) = boot(Capabilities::LINUX);
    assert!(linux.store_checks().units() > 0);
    assert!(crate::gog_library::recheck(&mut linux, "game".into()).units() > 0);
    assert!(crate::epic_library::recheck(&mut linux, "game".into()).units() > 0);
}

fn discovery(auto_import: bool) -> Discovery {
    Discovery {
        pending: vec![PendingGame {
            app_id: "10".into(),
            title: "Counter-Strike".into(),
        }],
        auto_import,
        ..Discovery::default()
    }
}

#[test]
fn steam_discovery_offers_and_imports_nothing_on_macos() {
    let (_root, mut mac) = boot(Capabilities::MACOS);
    assert_eq!(mac.discovery_read(discovery(true)).units(), 0);
    let _ = mac.discovery_read(discovery(false));
    assert!(mac.steam_nudge.pending().is_empty());
    assert!(mac.steam_offer().is_none());

    let (_root, mut linux) = boot(Capabilities::LINUX);
    assert!(linux.discovery_read(discovery(true)).units() > 0);
    let (_root, mut linux) = boot(Capabilities::LINUX);
    let _ = linux.discovery_read(discovery(false));
    assert_eq!(linux.steam_nudge.pending().len(), 1);
}

#[test]
fn the_gamecube_adapter_never_subscribes_on_macos() {
    for (capabilities, subscribed) in [(Capabilities::MACOS, false), (Capabilities::LINUX, true)] {
        let (_root, mut app) = boot(capabilities);
        app.input.controller = true;
        app.input.gamecube_adapter = true;
        assert_eq!(app.adapter_subscribed(), subscribed);
    }
}

#[test]
fn other_launchers_are_offered_only_where_the_platform_has_them() {
    let (_root, app) = boot(Capabilities::LINUX);
    let global = wineo_core::config::GlobalConfig::default();
    assert!(crate::runner_label::offer(
        &app.paths,
        &global,
        Capabilities::LINUX
    ));
    assert!(!crate::runner_label::offer(
        &app.paths,
        &global,
        Capabilities::MACOS
    ));
}
