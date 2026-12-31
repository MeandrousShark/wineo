//! Stop, Force stop, and Cancel ask a controller for a second press.

use std::time::Duration;

use super::*;
use crate::panel_buttons::SURE_FOR;

pub(super) fn starting(app: &mut App) {
    operation(app, OperationKind::Start, false);
}

fn canceling(app: &mut App) {
    operation(app, OperationKind::Start, true);
}

fn fixing(app: &mut App) {
    let scope = Scope::Environment("alpha".into());
    app.change = Some(checkup::Change::for_test(scope, true));
}

/// Its own before hook runs, which Stop cancels.
pub(super) fn hooking(app: &mut App) {
    edit(app, |card| {
        card.busy = true;
        card.busy_holder = Some(CoreOperation::Hook(Phase::Before));
    });
    operation(app, OperationKind::Start, false);
}

/// Its own Stop has gone on long enough to be forced.
pub(super) fn stuck(app: &mut App) {
    running(app);
    operation(app, OperationKind::Stop, false);
    app.force_stop_at = Some(("alpha".into(), app.pad_now()));
}

/// What a press changes: the operation, whether it's canceled, and whether
/// the checkup's fix is.
fn state(app: &App) -> (bool, bool, bool) {
    (
        app.operation.is_some(),
        app.operation.as_ref().is_some_and(|op| op.cancelled),
        app.checkup_change()
            .is_some_and(|change| change.token.is_canceled()),
    )
}

fn cases() -> [(Change, Spot); 6] {
    [
        (running, Spot::Stop),
        (stuck, Spot::Stop),
        (hooking, Spot::Stop),
        (starting, Spot::Cancel),
        (fixing, Spot::CheckCancel),
        (hooking, Spot::Cancel),
    ]
}

fn says_sure(window: &Window) -> bool {
    let card = window.app.panel_card().unwrap();
    crate::layout_probe::texts(window.app.panel(card), Size::new(420.0, 1600.0))
        .iter()
        .any(|text| text == "Sure?")
}

#[test]
fn the_first_press_asks_and_the_second_does_it_once() {
    for (change, spot) in cases() {
        let mut window = window();
        window.app.pad_clock = Some(Instant::now());
        change(&mut window.app);
        window.go(spot);
        let before = state(&window.app);
        assert!(!says_sure(&window), "{spot:?}");
        window.confirm();
        assert_eq!(state(&window.app), before, "{spot:?}");
        assert!(says_sure(&window) && window.app.asks_sure(spot), "{spot:?}");
        assert_eq!(window.at(), Some(spot));
        window.confirm();
        let after = state(&window.app);
        assert_ne!(after, before, "{spot:?}");
        assert!(!says_sure(&window), "{spot:?}");
        // What's there next is Force stop, and mashing never gets to it.
        let now = window.app.pad_now();
        if let Some((_, at)) = &mut window.app.force_stop_at {
            *at = now;
        }
        for _ in 0..4 {
            window.confirm();
            window.key(Named::Enter);
        }
        assert_eq!(window.at(), None, "{spot:?}");
        assert_eq!(state(&window.app), after, "{spot:?}");
    }
}

#[test]
fn a_second_press_too_late_asks_again() {
    let mut window = window();
    let start = Instant::now();
    window.app.pad_clock = Some(start);
    running(&mut window.app);
    window.go(Spot::Stop);
    window.confirm();
    assert_eq!(window.app.sure_wake.due(), Some(start + SURE_FOR));
    window.app.pad_clock = Some(start + SURE_FOR - Duration::from_millis(1));
    window.send(Message::ForceStopDue);
    assert!(window.app.asks_sure(Spot::Stop));
    // Even before the wakeup says so.
    window.app.pad_clock = Some(start + SURE_FOR);
    window.confirm();
    assert!(window.app.operation.is_none());
    assert!(window.app.asks_sure(Spot::Stop));
    // The wakeup puts Stop back.
    window.app.pad_clock = Some(start + SURE_FOR + SURE_FOR);
    window.send(Message::SureOver(window.app.sure_wake.generation()));
    assert!(!window.app.asks_sure(Spot::Stop) && !says_sure(&window));
    assert_eq!(window.app.sure_wake.due(), None);
    assert_eq!(window.at(), Some(Spot::Stop));
}

#[test]
fn a_second_press_counts_only_for_the_same_meaning() {
    // The game ends between them.
    let mut window = window();
    running(&mut window.app);
    window.go(Spot::Stop);
    window.confirm();
    window.edit(|card| card.state = State::Inactive);
    window.confirm();
    assert!(window.idle() && window.at().is_none());
    // Started again, Stop doesn't remember.
    running(&mut window.app);
    window.go(Spot::Stop);
    window.confirm();
    assert!(window.app.operation.is_none());

    // Stop turned into Force stop between them, from the tray say.
    window.app.force_stop_at = Some(("alpha".into(), window.app.pad_now()));
    operation(&mut window.app, OperationKind::Stop, false);
    window.confirm();
    assert_eq!(state(&window.app), (true, false, false));
    assert!(window.app.asks_sure(Spot::Stop));
    window.confirm();
    assert_eq!(state(&window.app), (true, true, false));

    // Canceled some other way, Stop would force the start.
    let mut window = self::window();
    hooking(&mut window.app);
    window.go(Spot::Stop);
    window.confirm();
    window.app.operation.as_mut().unwrap().cancelled = true;
    window.send(Message::ForceStopDue);
    assert!(!window.app.asks_sure(Spot::Stop));
    assert_eq!(window.at(), Some(Spot::Stop));

    // And so would a checkup's Cancel.
    let mut window = self::window();
    fixing(&mut window.app);
    window.go(Spot::CheckCancel);
    window.confirm();
    let token = window.app.checkup_change().unwrap().token.clone();
    token.cancel();
    window.send(Message::ForceStopDue);
    assert!(!window.app.asks_sure(Spot::CheckCancel));

    // An after hook began, which has its own question.
    let mut window = self::window();
    running(&mut window.app);
    window.go(Spot::Stop);
    window.confirm();
    window.edit(|card| {
        card.busy = true;
        card.busy_holder = Some(CoreOperation::Hook(Phase::After));
    });
    assert!(!window.app.asks_sure(Spot::Stop));
}

#[test]
fn moving_leaving_or_a_menu_takes_the_first_press_back() {
    type Away = fn(&mut Window);
    let aways: [Away; 5] = [
        |window| {
            window.push();
            window.right_stick(Axis::Y, 1.0);
        },
        // A push that goes nowhere counts too.
        |window| window.right_stick(Axis::X, 1.0),
        |window| {
            window.tap(Raw::East);
            window.push();
        },
        |window| {
            window.send(Message::PointerMoved);
            window.push();
        },
        |window| {
            window.send(Message::PanelContext("alpha".into()));
            window.send(Message::CloseMenu);
        },
    ];
    for away in aways {
        let mut window = window();
        running(&mut window.app);
        window.push();
        window.confirm();
        assert!(window.app.asks_sure(Spot::Stop));
        away(&mut window);
        assert_eq!(window.at(), Some(Spot::Stop));
        assert!(!window.app.asks_sure(Spot::Stop));
        window.confirm();
        assert!(window.app.operation.is_none());
    }
}

#[test]
fn enter_space_and_a_click_ask_nothing() {
    for asked in [false, true] {
        // Each button without a first press, and Stop with one.
        for (change, spot) in cases().into_iter().take(if asked { 1 } else { 6 }) {
            for key in [Some(Named::Enter), Some(Named::Space), None] {
                let mut window = window();
                change(&mut window.app);
                window.go(spot);
                if asked {
                    window.confirm();
                }
                let before = state(&window.app);
                match key {
                    Some(key) => window.key(key),
                    None => window.click(spot.id("alpha")),
                }
                assert_ne!(state(&window.app), before, "{spot:?} {key:?}");
            }
        }
    }
}

/// "Sure?" fits on one line in every button it stands in, which keeps its
/// size, so nothing else moves either.
#[test]
fn sure_fits_and_moves_nothing_in_any_language() {
    let size = Size::new(420.0, 1600.0);
    let languages = [
        "en-US",
        "en-x-pirate",
        "en-x-bard",
        "en-x-engwish",
        "en-x-pseudo",
    ];
    let line = crate::tile_title::wrapped_size("Sure?", 999.0, 14.0, iced::Font::DEFAULT).height;
    let mut all = cases().to_vec();
    all.push((canceling, Spot::ForceCancel));
    all.push((
        |app| {
            fixing(app);
            let change = app.checkup_change().unwrap();
            change.token.cancel();
        },
        Spot::CheckCancel,
    ));
    for language in languages {
        wineo_l10n::with_language(language, || {
            for (change, spot) in &all {
                let mut window = window();
                change(&mut window.app);
                window.go(*spot);
                let places = |app: &App| {
                    let mut laid = lay_out(app.panel(app.panel_card().unwrap()), size);
                    app.working_buttons()
                        .into_iter()
                        .map(|spot| (spot, bounds(&mut laid, spot.id("alpha")).unwrap()))
                        .collect::<Vec<_>>()
                };
                let before = places(&window.app);
                window.confirm();
                assert!(window.app.asks_sure(*spot), "{language} {spot:?}");
                let after = places(&window.app);
                for ((spot, was), (_, is)) in before.iter().zip(&after) {
                    let moved = (was.x - is.x).abs() + (was.y - is.y).abs();
                    let grown = (was.width - is.width).abs() + (was.height - is.height).abs();
                    assert!(moved + grown < 0.01, "{language} {spot:?}: {was:?} {is:?}");
                }
                let room = before.iter().find(|(at, _)| at == spot).unwrap().1.width;
                let padding = if *spot == Spot::Stop { 32.0 } else { 24.0 };
                let sure = crate::language::tr!("panel-sure");
                let font = iced::Font::DEFAULT;
                let text = crate::tile_title::wrapped_size(&sure, room - padding, 14.0, font);
                assert!(text.height < line + 0.5, "{language} {spot:?}: {sure}");
            }
        });
    }
}

/// What each of these means changes between the press and its answer, on
/// the same button. The press was for what it said then.
#[test]
fn a_press_doesnt_do_what_its_button_came_to_mean() {
    let cancel = |app: &mut App| {
        if let Some(change) = app.checkup_change() {
            change.token.cancel();
        }
    };
    let cases: [(&str, Change, Spot, Change); 4] = [
        ("Stop to Force stop", running, Spot::Stop, stuck),
        ("Cancel to Force stop", hooking, Spot::Stop, stuck),
        (
            "Stop to the after hook's question",
            running,
            Spot::Stop,
            over::after_hook,
        ),
        ("Cancel to forcing it", fixing, Spot::CheckCancel, cancel),
    ];
    for (name, before, spot, after) in cases {
        for armed in [false, true] {
            for by_key in [false, true] {
                let name = format!("{name}, armed {armed}, key {by_key}");
                let mut window = window();
                before(&mut window.app);
                window.go(spot);
                if armed {
                    window.confirm();
                    assert!(window.app.asks_sure(spot), "{name}");
                }
                window.waiting = Some(std::collections::VecDeque::new());
                if by_key {
                    window.key(Named::Enter);
                } else {
                    window.confirm();
                }
                after(&mut window.app);
                let was = state(&window.app);
                let answers = window.waiting.take().unwrap();
                assert!(
                    answers
                        .iter()
                        .any(|message| matches!(message, Message::PanelPress(..))),
                    "{name}"
                );
                for message in answers {
                    window.send(message);
                }
                assert_eq!(state(&window.app), was, "{name}");
                assert!(window.app.hook_stop_confirm.is_none(), "{name}");
                assert!(!window.app.asks_sure(spot), "{name}");
                assert_eq!(window.at(), Some(spot), "{name}");
            }
        }
    }
}
