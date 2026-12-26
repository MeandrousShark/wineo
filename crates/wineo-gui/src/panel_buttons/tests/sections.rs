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
