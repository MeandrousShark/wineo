//! The chosen controller type and the A and B swap, from the press to the
//! hint that names it.

use wineo_core::library::{PadAction, PadButton, PadType};

use super::*;
use crate::pad::Style;

/// Where a test's own pad sits, beside `ready`'s Xbox one.
const PAD: PadId = PadId::Gilrs(1);

fn playstation() -> PadInfo {
    PadInfo {
        name: "DualSense Wireless Controller".into(),
        vendor: Some(0x054c),
        product: Some(0x0ce6),
    }
}

fn press(app: &mut App, pad: PadId, raw: Raw) {
    let task = app.update(Message::Pad(PadEvent::Pressed(pad, raw)));
    settle(app, task);
    let task = app.update(Message::Pad(PadEvent::Released(pad, raw)));
    settle(app, task);
}

fn connect(app: &mut App, pad: PadId, info: PadInfo) {
    let _ = app.update(Message::Pad(PadEvent::Connected(pad, info)));
}

/// The one button the bar's `word` hint names.
fn named(app: &App, word: &str) -> PadButton {
    let hints = app.pad_hints();
    let hint = hints
        .iter()
        .find(|hint| hint.word == word)
        .unwrap_or_else(|| panic!("no {word} hint: {hints:?}"));
    assert_eq!(hint.buttons.len(), 1);
    hint.buttons[0]
}

/// Where the face button printed `button` sits on a pad of `style`.
fn raw_of(style: Style, button: PadButton) -> Raw {
    [Raw::South, Raw::East, Raw::North, Raw::West]
        .into_iter()
        .find(|raw| crate::pad::label(style, *raw) == Some(button))
        .expect("a face button")
}

#[test]
fn the_hint_names_the_button_that_confirms_for_every_type_and_swap() {
    let pads = [
        (PAD, xbox(), Style::Xbox),
        (PAD, playstation(), Style::PlayStation),
        (PAD, switch_pro(), Style::Nintendo),
        (
            PadId::Adapter(0),
            crate::pad::adapter::port_info(0),
            Style::GameCube,
        ),
    ];
    let types = [
        (None, None),
        (Some(PadType::Xbox), Some(Style::Xbox)),
        (Some(PadType::PlayStation), Some(Style::PlayStation)),
        (Some(PadType::Nintendo), Some(Style::Nintendo)),
    ];
    for (pad, info, detected) in pads {
        for (pad_type, chosen) in types {
            for swap in [false, true] {
                let case = format!("{detected:?} {pad_type:?} swap {swap}");
                let (_home, mut app) = ready();
                // Off, the app drops a port's pad.
                app.input.gamecube_adapter = true;
                app.input.pad_type = pad_type;
                app.input.nintendo_swap_ab = swap;
                connect(&mut app, pad, info.clone());
                press(&mut app, pad, Raw::DPadRight);

                let kind = match detected {
                    Style::GameCube => detected,
                    _ => chosen.unwrap_or(detected),
                };
                let nintendo = kind == Style::Nintendo;
                let (confirm, back) = if nintendo && swap {
                    (PadButton::B, PadButton::A)
                } else {
                    (PadButton::A, PadButton::B)
                };
                // The bottom button, but for Nintendo's own way round.
                let raw = if nintendo && !swap {
                    Raw::East
                } else {
                    Raw::South
                };
                assert_eq!(named(&app, "Open"), confirm, "{case}");
                assert_eq!(named(&app, "Back"), back, "{case}");
                assert_eq!(raw_of(kind, confirm), raw, "{case}");

                press(&mut app, pad, raw_of(kind, back));
                assert!(!app.panel_open, "{case}: Back opened the panel");
                press(&mut app, pad, raw);
                assert!(app.panel_open, "{case}: {raw:?} didn't confirm");
                app.panel_motion.snap(true);
                assert_eq!(named(&app, "Play"), confirm, "{case}");
                assert_eq!(
                    app.panel_hint(PadAction::Confirm),
                    Some((kind, confirm)),
                    "{case}"
                );
                assert_eq!(
                    app.panel_hint(PadAction::Back),
                    Some((kind, back)),
                    "{case}"
                );
                press(&mut app, pad, raw_of(kind, back));
                assert!(!app.panel_open, "{case}: the Back hint didn't close");
            }
        }
    }
}

/// A Nintendo pad's hints up over alpha's open panel, with the swap on and
/// Favorite on B, which the swap moves to the button printed A.
fn swapped_panel() -> (tempfile::TempDir, App) {
    let (home, mut app) = ready();
    app.input.nintendo_swap_ab = true;
    app.input.buttons = [
        (PadAction::Back, PadButton::Y),
        (PadAction::Favorite, PadButton::B),
        // Leaves Panel unbound and RT on nothing.
        (PadAction::Last, PadButton::Rs),
    ]
    .into();
    connect(&mut app, PAD, switch_pro());
    let _ = app.update(Message::OpenCard("alpha".into()));
    app.panel_motion.snap(true);
    press(&mut app, PAD, Raw::RightTrigger);
    (home, app)
}

#[test]
fn play_and_favorite_hints_follow_their_own_action_with_the_swap_on() {
    let (_home, app) = swapped_panel();
    assert_eq!(named(&app, "Play"), PadButton::B);
    assert_eq!(named(&app, "Favorite"), PadButton::A);
    assert_eq!(named(&app, "Back"), PadButton::Y);

    // A running game has no Play, and the star stays.
    let (_home, mut app) = swapped_panel();
    let mut cards = app.cards.clone();
    for card in &mut cards {
        card.state = State::Running;
    }
    app.merge(cards);
    let shown = words(&app.pad_hints());
    assert!(!shown.contains(&"Play"), "{shown:?}");
    assert_eq!(app.panel_hint(PadAction::Confirm), None);
    assert_eq!(named(&app, "Favorite"), PadButton::A);
    assert_eq!(
        app.panel_hint(PadAction::Favorite),
        Some((Style::Nintendo, PadButton::A))
    );
    assert!(!favorite(&app, "alpha"));
    press(&mut app, PAD, raw_of(Style::Nintendo, PadButton::A));
    assert!(favorite(&app, "alpha"));
}

#[test]
fn a_gamecube_port_beside_a_switch_pro_keeps_its_own_buttons() {
    let port = PadId::Adapter(0);
    for pad_type in [None, Some(PadType::PlayStation), Some(PadType::Nintendo)] {
        let (_home, mut app) = ready();
        app.input.gamecube_adapter = true;
        app.input.pad_type = pad_type;
        app.input.nintendo_swap_ab = true;
        connect(&mut app, PAD, switch_pro());
        connect(&mut app, port, crate::pad::adapter::port_info(0));
        for _ in 0..2 {
            // The port's big A is the bottom of the reader's layout.
            press(&mut app, port, Raw::DPadRight);
            assert_eq!(named(&app, "Open"), PadButton::A, "{pad_type:?}");
            press(&mut app, port, Raw::East);
            assert!(!app.panel_open, "{pad_type:?}");
            press(&mut app, port, Raw::South);
            assert!(app.panel_open, "{pad_type:?}");
            press(&mut app, port, Raw::East);
            assert!(!app.panel_open, "{pad_type:?}");

            press(&mut app, PAD, Raw::DPadRight);
            let expected = if pad_type == Some(PadType::PlayStation) {
                PadButton::A
            } else {
                PadButton::B
            };
            assert_eq!(named(&app, "Open"), expected, "{pad_type:?}");
            press(&mut app, PAD, Raw::South);
            assert!(app.panel_open, "{pad_type:?}");
            press(&mut app, PAD, Raw::East);
            assert!(!app.panel_open, "{pad_type:?}");
        }
    }
}

#[test]
fn the_bar_takes_a_new_type_without_another_press() {
    let (_home, mut app) = ready();
    press(&mut app, PadId::Gilrs(0), Raw::DPadRight);
    let shown = |app: &App| {
        let bar = app.pad_hint_view().expect("the bar");
        crate::layout_probe::texts(bar, iced::Size::new(2000.0, 100.0))
    };
    assert!(shown(&app).iter().any(|text| text == "LB"));
    for (pad_type, bumper) in [(PadType::PlayStation, "L1"), (PadType::Nintendo, "L")] {
        app.input.pad_type = Some(pad_type);
        let texts = shown(&app);
        assert!(texts.iter().any(|text| text == bumper), "{texts:?}");
        assert!(!texts.iter().any(|text| text == "LB"), "{texts:?}");
    }
}

fn leave(app: &mut App, pad: PadId) {
    let _ = app.update(Message::Pad(PadEvent::Disconnected(pad)));
}

#[test]
fn the_hints_follow_on_when_the_pad_pressed_last_leaves() {
    let xbox_pad = PadId::Gilrs(0);
    for (last, other, kind, confirm) in [
        (PAD, xbox_pad, Style::Xbox, PadButton::A),
        (xbox_pad, PAD, Style::Nintendo, PadButton::B),
        (PadId::Adapter(0), PAD, Style::Nintendo, PadButton::B),
        (PadId::Adapter(0), xbox_pad, Style::Xbox, PadButton::A),
    ] {
        let case = format!("{last:?} leaves {other:?}");
        let (_home, mut app) = ready();
        app.input.nintendo_swap_ab = true;
        app.input.gamecube_adapter = true;
        connect(&mut app, PAD, switch_pro());
        connect(
            &mut app,
            PadId::Adapter(0),
            crate::pad::adapter::port_info(0),
        );
        // Of the three, only the two in the case stay.
        for pad in [xbox_pad, PAD, PadId::Adapter(0)] {
            if pad != last && pad != other {
                leave(&mut app, pad);
            }
        }
        press(&mut app, last, Raw::DPadRight);

        leave(&mut app, last);
        assert_eq!(app.pad_hint, Some(kind), "{case}");
        assert_eq!(named(&app, "Open"), confirm, "{case}");
        assert_eq!(
            app.pad_button(PadAction::Confirm),
            Some((kind, confirm)),
            "{case}"
        );
        // The last one takes the bar with it.
        leave(&mut app, other);
        assert_eq!(app.pad_hint, None, "{case}");
        assert!(app.pad_hint_view().is_none(), "{case}");
    }
}

#[test]
fn a_real_pad_silencing_steams_takes_over_the_hints() {
    let (_home, mut app) = ready();
    leave(&mut app, PadId::Gilrs(0));
    let steam = PadInfo {
        name: "Steam Virtual Gamepad".into(),
        vendor: Some(0x28de),
        product: Some(0x11ff),
    };
    connect(&mut app, PadId::Gilrs(0), steam);
    press(&mut app, PadId::Gilrs(0), Raw::DPadRight);
    assert_eq!(app.pad_hint, Some(Style::Xbox));
    connect(&mut app, PAD, switch_pro());
    assert_eq!(app.pad_hint, Some(Style::Nintendo));
}

#[test]
fn a_port_let_go_for_focus_stays_until_something_says_it_left() {
    use crate::pad::adapter::{Report, State, port_info};
    let port = PadId::Adapter(0);
    let report = |app: &mut App, report| {
        let _ = app.update(Message::Adapter(report));
    };
    // Pulled with the window focused, it has left.
    let (_home, mut app) = ready();
    app.input.gamecube_adapter = true;
    leave(&mut app, PadId::Gilrs(0));
    report(
        &mut app,
        Report::Pad(PadEvent::Connected(port, port_info(0))),
    );
    report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
    assert_eq!(app.pads.shown_style(), None);

    // Busy is another program in the way, not an unplug.
    for (end, stays) in [
        ("busy", true),
        ("no access", false),
        ("absent", false),
        ("kernel", false),
        ("switch off", false),
        ("gone", false),
    ] {
        let (_home, mut app) = ready();
        app.input.gamecube_adapter = true;
        leave(&mut app, PadId::Gilrs(0));
        report(&mut app, Report::State(State::Held));
        report(
            &mut app,
            Report::Pad(PadEvent::Connected(port, port_info(0))),
        );
        report(
            &mut app,
            Report::Pad(PadEvent::Pressed(port, Raw::DPadRight)),
        );
        assert_eq!(app.pad_hint, Some(Style::GameCube));

        let id = app.main_window.unwrap();
        let _ = app.update(Message::Window(id, window::Event::Unfocused));
        report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
        report(&mut app, Report::State(State::Free));
        assert_eq!(app.pads.shown_style(), Some(Style::GameCube), "{end}");
        focus(&mut app);
        assert_eq!(app.pads.shown_style(), Some(Style::GameCube), "{end}");
        assert_eq!(app.pad_hint, None, "gone with the focus, like any pad's");

        match end {
            "busy" => report(&mut app, Report::State(State::Busy)),
            "no access" => report(&mut app, Report::State(State::NoAccess)),
            "absent" => report(&mut app, Report::State(State::Absent)),
            "kernel" => report(&mut app, Report::State(State::Kernel)),
            "switch off" => {
                app.input.gamecube_adapter = false;
                let _ = app.update(Message::PointerMoved);
            }
            // A second disconnect, even with the window away again.
            _ => {
                let _ = app.update(Message::Window(id, window::Event::Unfocused));
                report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
            }
        }
        let expected = stays.then_some(Style::GameCube);
        assert_eq!(app.pads.shown_style(), expected, "{end}");
    }
}

#[test]
fn a_busy_adapter_gives_way_to_a_pad_being_read() {
    use crate::pad::adapter::{Report, State, port_info};
    let port = PadId::Adapter(0);
    let report = |app: &mut App, report| {
        let _ = app.update(Message::Adapter(report));
    };
    let (_home, mut app) = ready();
    app.input.gamecube_adapter = true;
    leave(&mut app, PadId::Gilrs(0));
    connect(&mut app, PAD, switch_pro());
    report(
        &mut app,
        Report::Pad(PadEvent::Connected(port, port_info(0))),
    );
    report(
        &mut app,
        Report::Pad(PadEvent::Pressed(port, Raw::DPadRight)),
    );
    let id = app.main_window.unwrap();
    let _ = app.update(Message::Window(id, window::Event::Unfocused));
    report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
    focus(&mut app);
    assert_eq!(app.pads.shown_style(), Some(Style::GameCube));

    report(&mut app, Report::State(State::Busy));
    assert_eq!(app.pads.shown_style(), Some(Style::Nintendo));
    // Held again, the port pressed last counts until a report says more.
    report(&mut app, Report::State(State::Held));
    assert_eq!(app.pads.shown_style(), Some(Style::GameCube));

    // A bar whose pad leaves doesn't move to the port, busy or not.
    for state in [State::Held, State::Busy] {
        report(&mut app, Report::State(state));
        connect(&mut app, PAD, switch_pro());
        press(&mut app, PAD, Raw::DPadRight);
        assert_eq!(app.pad_hint, Some(Style::Nintendo), "{state:?}");
        leave(&mut app, PAD);
        assert_eq!(app.pad_hint, None, "{state:?}");
        assert_eq!(app.pads.shown_style(), Some(Style::GameCube), "{state:?}");
    }
}
