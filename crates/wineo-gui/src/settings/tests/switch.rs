//! The switches from the keyboard and the mouse, driven through the whole
//! window as the dropdowns are.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::mouse::Cursor;
use iced::widget::Id;
use iced::{Rectangle, Size};
use wineo_core::capabilities::Capabilities;

use super::choice::{WINDOW, Window, busy, environment_window, key_pressed};
use super::*;
use view::ADVANCED_SWITCH_ID;

/// Tall enough to show a whole page, so a click reaches every switch.
const TALL: Size = Size::new(1200.0, 4000.0);
const EXTERNAL_ID: &str = "settings-external-runners";

const TARGETS: &str = "\n[targets.game]\nexe = \"/bin/game\"\ndefault = true\n[targets.game.gamescope]\nwidth = 5\n\n[targets.other]\nexe = \"/bin/other\"\n[targets.other.gamescope]\nwidth = 6\n";

/// The ids and bounds of the page's Tab stops as large as a switch.
fn switches(window: &mut Window) -> Vec<(Id, Rectangle)> {
    window
        .stops()
        .into_iter()
        .filter(|(_, bounds)| bounds.size() == Size::new(32.0, 16.0))
        .map(|(id, bounds)| (id.expect("a switch has an id"), bounds))
        .collect()
}

/// Flips every switch showing with Space, Enter, and a click, and checks
/// they're `expected`, in order.
fn flips_each(window: &mut Window, expected: &[&str]) {
    let ids: Vec<_> = window
        .stops()
        .into_iter()
        .filter_map(|(id, _)| id)
        .collect();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    let found: Vec<_> = switches(window).into_iter().map(|(id, _)| id).collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|id| Id::from((*id).to_owned()))
        .collect();
    assert_eq!(found, expected);
    for id in found {
        window.focus(id.clone());
        let focused = Some(id.clone());
        window.sent.clear();
        window.key(Named::Space);
        let first = std::mem::take(&mut window.sent);
        assert_eq!(first.len(), 1, "{id:?}: {first:?}");
        assert_eq!(window.focused(), focused, "after Space");
        window.hold(Named::Space);
        assert_eq!(window.sent, [""; 0], "{id:?} held");
        window.key(Named::Enter);
        let second = std::mem::take(&mut window.sent);
        assert_eq!(second.len(), 1, "{id:?}: {second:?}");
        assert_eq!(window.focused(), focused, "after Enter");
        window.hold(Named::Enter);
        assert_eq!(window.sent, [""; 0], "{id:?} held");
        // The keys sent opposite values, so the switch took the first.
        let flipped = if first[0].contains("true") {
            first[0].replace("true", "false")
        } else {
            first[0].replace("false", "true")
        };
        assert_ne!(first[0], flipped, "{id:?}");
        assert_eq!(second[0], flipped, "{id:?}");
        for sent in [&first, &second] {
            let bounds = switches(window)
                .into_iter()
                .find(|(found, _)| *found == id)
                .unwrap()
                .1;
            window.click(bounds.center());
            assert_eq!(std::mem::take(&mut window.sent), *sent, "{id:?} clicked");
            assert_eq!(window.focused(), None, "{id:?} clicked");
        }
        window.cursor = Cursor::Unavailable;
    }
}

fn global_window(capabilities: Capabilities) -> (tempfile::TempDir, Window) {
    let (root, paths) = setup();
    steam_install(&root);
    let mut app = open_global_app(&paths);
    let page = app.settings.as_mut().unwrap();
    page.capabilities = capabilities;
    let _ = show_advanced(page, &paths);
    app.advanced_settings = true;
    (root, Window::new(app, TALL))
}

#[test]
fn every_global_switch_flips_from_the_keyboard_and_the_mouse() {
    let shared = [
        "settings-coverflow-fullscreen",
        "settings-gamemode",
        "settings-mangohud",
        "settings-wayland",
        "settings-art-icon",
        "settings-art-grid",
        "settings-art-hero",
        "settings-art-logo",
        "settings-lookup",
        "settings-retroarch-quit",
    ];
    let mut general = vec!["settings-tray"];
    general.extend(shared);
    let (_root, mut window) = global_window(Capabilities::LINUX);
    for (tab, expected) in [
        (Tab::General, general.as_slice()),
        (
            Tab::Controller,
            &[
                "settings-controller",
                "settings-hint-bar",
                "settings-gamecube-adapter",
                "settings-nintendo-swap",
            ],
        ),
        (Tab::Stores, &["settings-auto-import"]),
        (Tab::Advanced, &[ADVANCED_SWITCH_ID, EXTERNAL_ID]),
    ] {
        window.update(Message::Settings(Event::Tab(tab)));
        flips_each(&mut window, expected);
        window.update(Message::Settings(Event::Revert));
    }
    let (_root, mut window) = global_window(Capabilities::MACOS);
    for (tab, expected) in [
        (
            Tab::General,
            &[
                "settings-coverflow-fullscreen",
                "settings-art-icon",
                "settings-art-grid",
                "settings-art-hero",
                "settings-art-logo",
                "settings-lookup",
            ][..],
        ),
        (
            Tab::Controller,
            &[
                "settings-controller",
                "settings-hint-bar",
                "settings-nintendo-swap",
            ],
        ),
        (Tab::Advanced, &[ADVANCED_SWITCH_ID]),
    ] {
        window.update(Message::Settings(Event::Tab(tab)));
        flips_each(&mut window, expected);
        window.update(Message::Settings(Event::Revert));
    }
}

#[test]
fn every_environment_switch_flips_from_the_keyboard_and_the_mouse() {
    let card = |target: &str| {
        [
            "default",
            "desktop",
            "gamemode",
            "mangohud",
            "wayland",
            "gamescope",
            "gamescope-grab_cursor",
        ]
        .map(|setting| format!("settings-target-{target}-{setting}"))
    };
    let mut expected: Vec<String> = [
        "gamemode",
        "mangohud",
        "wayland",
        "gamescope",
        "gamescope-grab_cursor",
    ]
    .map(|setting| format!("settings-{setting}"))
    .into();
    expected.extend(card("game"));
    expected.extend(card("other"));
    let (_root, _paths, mut window) = environment_window(&format!("{GAME}{TARGETS}"), TALL);
    for target in ["game", "other"] {
        window.update(Message::Settings(Event::Card(target.to_owned(), true)));
    }
    flips_each(
        &mut window,
        &expected.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let (_root, _paths, mut window) = environment_window(NATIVE_GAME, TALL);
    flips_each(
        &mut window,
        &[
            "settings-gamemode",
            "settings-mangohud",
            "settings-gamescope",
        ],
    );
    let proxied = "kind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\n";
    let (_root, _paths, mut window) = environment_window(proxied, TALL);
    flips_each(&mut window, &["settings-desktop"]);
}

#[test]
fn a_locked_switch_is_not_a_stop() {
    let (_root, _paths, mut window) = environment_window(&format!("{GAME}{TARGETS}"), TALL);
    window.update(Message::Settings(Event::Card("game".to_owned(), true)));
    window.focus("settings-gamemode");
    window.app.settings.as_mut().unwrap().saving = true;
    assert_eq!(switches(&mut window), []);
    window.key(Named::Space);
    window.app.settings.as_mut().unwrap().saving = false;
    assert_eq!(window.focused(), None);
    assert!(!window.page().is_dirty());

    // One that waits for another switch is skipped until that's on.
    let (_root, mut window) = global_window(Capabilities::LINUX);
    window.update(Message::Settings(Event::Tab(Tab::Controller)));
    window.focus("settings-controller");
    if global_editor(window.page()).form.draft.input.controller {
        window.key(Named::Space);
    }
    assert_eq!(switches(&mut window).len(), 1);
    window.key(Named::Space);
    assert_eq!(switches(&mut window).len(), 4);
}

#[test]
fn a_space_that_arrives_as_text_flips_a_switch() {
    let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
    window.focus("settings-gamemode");
    window.letter(" ", Modifiers::empty());
    assert_eq!(editor(window.page()).form.draft.gamemode, Some(true));
}

#[test]
fn escape_and_control_s_on_a_switch_do_what_they_do_without_it() {
    let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
    window.focus("settings-gamemode");
    window.key(Named::Space);
    window.key(Named::Escape);
    assert!(window.page().leave_prompt);
    // The switch behind the prompt has let go of the keys.
    assert_eq!(window.focused(), Some(Id::new(press::KEEP_EDITING_ID)));
    window.key(Named::Space);
    assert!(!window.page().leave_prompt);
    assert_eq!(editor(window.page()).form.draft.gamemode, Some(true));
    window.focus("settings-gamemode");
    window.event(key_pressed(
        Key::Character("s".into()),
        Modifiers::COMMAND,
        false,
    ));
    assert!(window.page().saving);
}

#[test]
fn the_quit_prompt_takes_the_keys_from_a_switch() {
    let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
    busy(&mut window.app);
    window.focus("settings-gamemode");
    let close = window.app.window_event(iced::window::Event::CloseRequested);
    window.update(close);
    assert_eq!(window.focused(), None);
    window.key(Named::Space);
    assert!(!window.page().is_dirty());
}

#[test]
fn a_problem_above_a_switch_leaves_its_focus_alone() {
    let (_root, mut window) = global_window(Capabilities::LINUX);
    window.update(Message::Settings(Event::Tab(Tab::Advanced)));
    window.focus(EXTERNAL_ID);
    for (path, shown) in [("games", true), ("~/games", false)] {
        for field in [global::Field::PrefixRoot, global::Field::RunnerRoot] {
            window.update(Message::Settings(Event::GlobalField(field, path.into())));
        }
        let problem = Some(Id::from(tr!("settings-path-relative")));
        let problems = window.look().into_iter().filter(|(id, ..)| *id == problem);
        assert_eq!(problems.count(), if shown { 2 } else { 0 });
        assert_eq!(window.focused(), Some(Id::new(EXTERNAL_ID)), "{path}");
    }
}

/// Another window writes `text`, and the page reloads from it.
fn rewritten(window: &mut Window, paths: &Paths, text: &str) {
    write(paths, text);
    let page = window.app.settings.as_mut().unwrap();
    let (sequence, generation) = (start_check(page), page.generation);
    window.update(Message::Settings(Event::Checked(
        generation,
        sequence,
        Texts::read(paths, "game"),
    )));
    window.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot(paths, "game"),
    )));
}

#[test]
fn a_card_added_above_doesnt_take_a_switchs_focus() {
    let text = format!("{GAME}{TARGETS}");
    let (_root, paths, mut window) = environment_window(&text, TALL);
    window.update(Message::Settings(Event::Card("game".to_owned(), true)));
    let focused = "settings-target-game-gamemode";
    window.focus(focused);
    // A reload that leaves the cards where they are keeps it.
    rewritten(&mut window, &paths, &text.replace("width = 6", "width = 7"));
    assert_eq!(window.focused(), Some(Id::new(focused)));
    window.update(Message::Settings(Event::Card("early".to_owned(), true)));
    let added = format!("{text}\n[targets.early]\nexe = \"/bin/early\"\n");
    rewritten(&mut window, &paths, &added);
    window.update(Message::Settings(Event::Card("early".to_owned(), true)));
    let above = window.bounds("settings-target-early-gamemode");
    assert!(above.y < window.bounds(focused).y);
    assert_eq!(window.focused(), None);
    window.key(Named::Space);
    assert!(!window.page().is_dirty());
}

#[test]
fn a_controller_connecting_leaves_a_remap_buttons_focus_alone() {
    let (_root, mut window) = global_window(Capabilities::LINUX);
    window.update(Message::Settings(Event::Tab(Tab::Controller)));
    window.focus("settings-controller");
    if !global_editor(window.page()).form.draft.input.controller {
        window.key(Named::Space);
    }
    let favorite = view::remap_id(wineo_core::library::PadAction::Favorite);
    window.focus(favorite.clone());
    for pads in [&["One"][..], &["One", "Two"], &[]] {
        window.app.settings.as_mut().unwrap().pads = pads.iter().map(|pad| (*pad).into()).collect();
        assert_eq!(
            window.focused(),
            Some(Id::from(favorite.clone())),
            "{pads:?}"
        );
    }
}
