//! Other sections and places the panel isn't in, which it comes back from
//! with the controller still on it.

use super::*;
use crate::sidebar::Section;

/// Every section, so a new one has to say how it's opened.
fn sections() -> Vec<(Section, &'static str)> {
    let key = |section| match section {
        Section::Library => "1",
        Section::Trash => "2",
        Section::Checkup => "3",
        Section::Downloads => "4",
        Section::Snapshots => "5",
        Section::Settings => ",",
    };
    [
        Section::Library,
        Section::Trash,
        Section::Checkup,
        Section::Downloads,
        Section::Snapshots,
        Section::Settings,
    ]
    .map(|section| (section, key(section)))
    .to_vec()
}

fn shortcut(window: &mut Window, key: &str) {
    window.key_with(Key::Character(key.into()), crate::modifiers::primary_key());
}

/// On Snapshots from alpha's Actions menu, where a shortcut goes on to the
/// other sections.
fn on_snapshots() -> Window {
    let mut window = window();
    let prefix = std::path::PathBuf::from("/games/alpha-prefix");
    window.edit(|card| {
        card.kind = Some(CardKind::Wine);
        card.prefix = Some(prefix.clone());
    });
    window.go(Spot::Actions);
    window.confirm();
    window.run(iced::widget::operation::focus(Id::new(
        "action-menu-snapshots",
    )));
    window.confirm();
    assert_eq!(window.app.section, Section::Snapshots);
    window
}

/// A press opens Actions again, and starts nothing.
fn still_on_actions(window: &mut Window, name: &str) {
    assert_eq!(window.at(), Some(Spot::Actions), "{name}");
    window.confirm();
    assert!(window.app.action_menu.is_some(), "{name}: A");
    assert!(window.idle(), "{name}: A");
}

#[test]
fn every_section_gives_the_highlight_back() {
    for (section, key) in sections() {
        let name = format!("{section:?}");
        let mut window = on_snapshots();
        shortcut(&mut window, key);
        if section != Section::Library {
            assert!(window.app.library_covered(), "{name}");
            assert_eq!(window.at(), None, "{name}");
            // Nothing there takes a press meant for the panel.
            window.confirm();
            window.push();
            window.tap(Raw::DPadRight);
            window.send(Message::PointerMoved);
            assert!(window.app.library_covered(), "{name}");
            assert!(window.idle(), "{name}");
            shortcut(&mut window, "1");
        }
        still_on_actions(&mut window, &name);
    }
}

/// The page left a section up, and Back closes both.
#[test]
fn back_from_snapshots_doesnt_play() {
    let mut window = on_snapshots();
    window.tap(Raw::East);
    still_on_actions(&mut window, "Back");
}

#[test]
fn a_section_left_with_the_mouse_ends_it() {
    let mut window = on_snapshots();
    for message in [
        Message::PointerClick(true),
        Message::SectionClicked(Section::Library),
        Message::PointerClick(false),
    ] {
        window.send(message);
    }
    assert!(!window.app.library_covered());
    assert!(window.app.on_panel.is_none());
}

/// Its button went away while it was covered. Nothing is highlighted, and a
/// press does nothing.
#[test]
fn a_button_gone_under_a_section_leaves_nothing_highlighted() {
    let mut window = on_snapshots();
    window.app.on_panel.as_mut().unwrap().at = Some(Spot::GogUpdate);
    window.tap(Raw::East);
    assert!(window.app.on_panel.is_some());
    for _ in 0..2 {
        assert_eq!(window.at(), None);
        window.confirm();
        window.key(Named::Enter);
        assert!(window.idle() && !window.app.library_covered());
    }
}

/// These never reach the app as keys of its own, so what they send ends it.
#[test]
fn a_shortcut_over_the_library_ends_it() {
    for (section, key) in sections() {
        let mut window = window();
        window.go(Spot::Settings);
        shortcut(&mut window, key);
        assert!(window.app.on_panel.is_none(), "{section:?}");
    }
    let zoom = crate::zoom::Event::Key(crate::zoom::Key::In);
    for message in [Message::Undo, Message::Zoom(zoom)] {
        let mut window = window();
        window.go(Spot::Settings);
        window.send(message);
        assert!(window.app.on_panel.is_none());
    }
}

/// Coverflow with a-1's panel open and the controller on it. It's in b too,
/// which is collapsed, so b's card right after it stands for the same game.
fn beside_a_card() -> Window {
    let (home, mut app) = crate::app_pad::tests::coverflow_ready();
    let mut cards = app.cards.clone();
    cards.retain(|card| card.name.starts_with("a-"));
    cards[1].tags.push("b".into());
    let _ = app.update(Message::Loaded(Ok(cards)));
    let _ = app.update(Message::OpenCard("a-1".into()));
    app.panel_motion.snap(true);
    app.pad_clock = Some(Instant::now());
    let mut window = Window {
        _home: home,
        app,
        tree: None,
        waiting: None,
    };
    window.go(Spot::Settings);
    window
}

#[test]
fn moving_onto_a_coverflow_card_ends_it_though_its_the_same_game() {
    let mut window = beside_a_card();
    window
        .app
        .input
        .buttons
        .insert(PadAction::Last, PadButton::Rb);
    window.tap(Raw::RightBumper);
    assert!(window.app.panel_hidden_by_card());
    assert_eq!(window.app.selected.as_deref(), Some("a-1"));
    assert!(window.app.on_panel.is_none());
}

/// Nobody moved there, so a press doesn't open the card.
#[test]
fn a_card_taking_the_panels_place_leaves_nothing_highlighted() {
    let mut window = beside_a_card();
    let b = crate::slot::SectionKey::Tag("b".into());
    window.app.cursor = Some(crate::app_selection::Cursor::Header(b.clone()));
    window.send(Message::ForceStopDue);
    assert!(window.app.panel_hidden_by_card());
    assert!(window.app.on_panel.is_some());
    assert_eq!(window.at(), None);
    window.confirm();
    window.key(Named::Enter);
    assert!(window.app.collapsed.contains(&b) && window.idle());
    window.tap(Raw::East);
    window.confirm();
    assert!(
        !window.app.collapsed.contains(&b),
        "the library has it again"
    );
}

/// The library read again from disk, with `keep` of its games.
fn reload(window: &mut Window, keep: impl Fn(&str) -> bool) {
    let mut cards = window.app.cards.clone();
    cards.retain(|card| keep(&card.name));
    window.send(Message::Loaded(Ok(cards)));
}

/// Nothing is highlighted, and a press starts and opens nothing.
fn does_nothing(window: &mut Window, name: &str) {
    let selected = window.app.selected.clone();
    let open = window.app.panel_open;
    for _ in 0..3 {
        assert!(window.app.on_panel.is_some(), "{name}");
        assert_eq!(window.at(), None, "{name}");
        window.confirm();
        window.key(Named::Enter);
        assert!(window.idle() && !window.app.library_covered(), "{name}");
        assert_eq!(window.app.selected, selected, "{name}");
        assert_eq!(window.app.panel_open, open, "{name}");
    }
}

/// Removed outside wineo, the game takes its panel along. The next push is
/// the library's.
#[test]
fn a_game_removed_outside_wineo_leaves_a_press_doing_nothing() {
    for coverflow in [false, true] {
        for under_a_page in [false, true] {
            let name = format!("coverflow {coverflow}, page {under_a_page}");
            let (mut window, game) = if coverflow {
                (beside_a_card(), "a-1")
            } else {
                (window(), "alpha")
            };
            window.go(Spot::Settings);
            if under_a_page {
                window.confirm();
                assert!(window.app.settings.is_some(), "{name}");
            }
            reload(&mut window, |card| card != game);
            if under_a_page {
                window.tap(Raw::East);
            }
            assert_ne!(window.app.selected.as_deref(), Some(game), "{name}");
            does_nothing(&mut window, &name);
            window.tap(Raw::DPadRight);
            assert!(window.app.on_panel.is_none(), "{name}");
            assert!(window.app.selected.is_some(), "{name}");
        }
    }
}

/// Filtered out in coverflow, the panel goes on to the game selected in its
/// place, and the next push lands on that one's buttons.
#[test]
fn a_game_filtered_out_leaves_a_press_doing_nothing() {
    let mut window = beside_a_card();
    window.send(Message::SearchChanged("a-0".into()));
    assert_eq!(window.app.selected.as_deref(), Some("a-0"));
    assert!(window.app.panel_open);
    does_nothing(&mut window, "filtered");
    window.push();
    assert_eq!(window.at(), Some(Spot::Play));
    assert_eq!(window.app.on_panel.as_ref().unwrap().name, "a-0");
}

/// Hiding a game from its Actions menu selects the next one.
#[test]
fn a_game_hidden_from_actions_leaves_a_press_doing_nothing() {
    let mut window = window();
    window.go(Spot::Actions);
    window.confirm();
    window.run(iced::widget::operation::focus(Id::new("action-menu-hide")));
    window.confirm();
    assert_eq!(window.app.selected.as_deref(), Some("beta"));
    does_nothing(&mut window, "hidden");
    window.push();
    assert_eq!(window.app.on_panel.as_ref().unwrap().name, "beta");
    assert!(window.at().is_some());
}

/// The filter took it while the text field was still being asked about.
#[test]
fn a_game_gone_before_the_highlight_lands_waits_for_a_push() {
    let mut window = beside_a_card();
    window.tap(Raw::East);
    let pushed = Message::Pad(PadEvent::RightStick(PAD, Axis::Y, -1.0));
    let entering = window.app.update(pushed);
    window.run(iced::widget::operation::focus(Id::new(crate::SEARCH_ID)));
    assert_eq!(window.focused(), [Id::new(crate::SEARCH_ID)]);
    window.send(Message::SearchChanged("a-0".into()));
    assert_eq!(window.focused(), []);
    window.run(entering);
    window.pad(PadEvent::RightStick(PAD, Axis::Y, 0.0));
    does_nothing(&mut window, "entering");
    window.push();
    assert_eq!(window.at(), Some(Spot::Play));
}

fn returned(app: &App, name: &str) -> Message {
    let action = crate::flow::Action::Library {
        name: Some(name.into()),
        launch: false,
    };
    Message::FlowReturned(app.flow_generation, action, Ok(app.cards.clone()))
}

/// Clone's done page closes, and the library it read again selects the
/// clone a moment later.
#[test]
fn a_clone_selected_after_its_page_closed_isnt_played() {
    let mut window = window();
    window.go(Spot::Actions);
    window.confirm();
    window.run(iced::widget::operation::focus(Id::new("action-menu-clone")));
    window.confirm();
    assert!(window.app.flow.is_some());
    window.tap(Raw::East);
    assert_eq!(window.at(), Some(Spot::Actions));
    let returned = returned(&window.app, "beta");
    window.send(returned);
    assert_eq!(window.app.selected.as_deref(), Some("beta"));
    does_nothing(&mut window, "the clone");
    window.app.panel_motion.snap(true);
    window.push();
    assert_eq!(window.app.on_panel.as_ref().unwrap().name, "beta");
    assert!(window.at().is_some());
}

/// Each of these opens something for a game and selects it on the way,
/// which nobody pressed.
#[test]
fn a_page_for_another_game_leaves_a_press_doing_nothing() {
    let environment = |name: &str| Scope::Environment(name.into());
    let open = |name: &str| crate::version_picker::Event::Open(name.into());
    let messages = |name: &str| {
        [
            ("Settings", Message::ContextSettings(name.into())),
            ("Art", Message::ContextArt(name.into())),
            ("Version", Message::Version(open(name))),
            (
                "Checkup",
                Message::Checkup(checkup::Event::Open(environment(name))),
            ),
            (
                "Checkup's own row",
                Message::Checkup(checkup::Event::Environment(name.into())),
            ),
            ("Snapshots", Message::SnapshotsEnvironment(name.into())),
            ("Copy to portable", Message::CopyPortable(name.into())),
            ("the tray or Uninstall", Message::OpenCard(name.into())),
        ]
    };
    for at in 0..messages("beta").len() {
        let (name, message) = messages("beta")[at].clone();
        let mut window = window();
        let mut cards = window.app.cards.clone();
        for card in &mut cards {
            card.kind = Some(CardKind::Wine);
            card.prefix = Some(std::path::PathBuf::from("/games").join(&card.name));
            card.gog = gog(false);
        }
        window.app.cards = cards;
        let config = window.app.paths.environment_config("beta");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(config, "schema_version = 1\nkind = 'native'\n").unwrap();
        window.go(Spot::Settings);
        window.send(message);
        assert_eq!(window.app.selected.as_deref(), Some("beta"), "{name}");
        if window.app.library_covered() {
            window.tap(Raw::East);
        }
        does_nothing(&mut window, name);
    }
}

/// With nothing highlighted Tab is the library's, whether the panel is
/// still there or went with its game.
#[test]
fn tab_with_nothing_highlighted_leaves_and_goes_on() {
    for gone in [false, true] {
        for modifiers in [Modifiers::empty(), Modifiers::SHIFT] {
            let mut plain = window();
            let mut window = window();
            window.go(Spot::Settings);
            if gone {
                reload(&mut window, |card| card != "alpha");
                reload(&mut plain, |card| card != "alpha");
            } else {
                window.app.on_panel.as_mut().unwrap().at = None;
            }
            for window in [&mut window, &mut plain] {
                window.key_with(Key::Named(Named::Tab), modifiers);
            }
            assert!(window.app.on_panel.is_none(), "gone {gone}");
            assert_eq!(window.focused().len(), 1, "gone {gone}");
            assert_eq!(window.focused(), plain.focused(), "gone {gone}");
        }
    }
}
