//! The log, the menus, and the after hook's question from a controller.

use super::*;
use crate::panel_buttons::Cover;

/// Where each of the controller's sticks and its D-pad push up and down.
fn pushes(window: &mut Window, down: bool) {
    let value = if down { -1.0 } else { 1.0 };
    window.right_stick(Axis::Y, value);
    window.pad(PadEvent::Stick(PAD, Axis::Y, value));
    window.pad(PadEvent::Stick(PAD, Axis::Y, 0.0));
    window.tap(if down { Raw::DPadDown } else { Raw::DPadUp });
}

fn log_offset(window: &mut Window) -> f32 {
    window.laid(|laid| {
        let found = Arc::new(Mutex::new(0.0));
        laid.run(Box::new(Offset(found.clone(), panel::LOG_ID)));
        *found.lock().unwrap()
    })
}

#[test]
fn the_log_scrolls_with_every_stick_and_back_returns_to_its_button() {
    let fixing: super::Change = |app| {
        let scope = Scope::Environment("alpha".into());
        app.change = Some(checkup::Change::for_test(scope, true));
    };
    for (change, spot) in [
        (running as super::Change, Spot::Log),
        (fixing, Spot::CheckLog),
    ] {
        let mut window = window();
        change(&mut window.app);
        window.go(spot);
        window.confirm();
        assert!(window.app.panel_log_visible(), "{spot:?}");
        let _ = window.app.log_buffer.push(&"A line\n".repeat(400));
        let top = log_offset(&mut window);
        pushes(&mut window, true);
        let down = log_offset(&mut window);
        assert_eq!(down - top, 3.0 * LOG_STEP);
        pushes(&mut window, false);
        assert_eq!(log_offset(&mut window), top);
        window.right_stick(Axis::X, 1.0);
        window.tap(Raw::DPadLeft);
        window.confirm();
        window.tap(Raw::RightStick);
        assert_eq!(log_offset(&mut window), top);
        assert!(window.app.panel_log_visible() && window.app.operation.is_none());
        assert_eq!(window.app.selected.as_deref(), Some("alpha"));
        window.tap(Raw::East);
        assert!(!window.app.panel_log_visible() && window.app.panel_open);
        assert_eq!(window.at(), Some(spot));
    }
}

#[test]
fn a_held_stick_scrolls_the_log_on() {
    let mut window = window();
    window.app.pad_clock = Some(Instant::now());
    running(&mut window.app);
    window.go(Spot::Log);
    window.confirm();
    let _ = window.app.log_buffer.push(&"A line\n".repeat(400));
    window.pad(PadEvent::RightStick(PAD, Axis::Y, -1.0));
    let once = log_offset(&mut window);
    let due = window.app.pads.repeat_due().expect("held");
    let input = window.app.pads.repeat(due).unwrap();
    let task = window.app.pad_input(input);
    window.run(task);
    assert_eq!(log_offset(&mut window), 2.0 * once);
}

fn with_progress(window: &mut Window) {
    window.edit(|card| card.progress = Some(wineo_core::library::Progress::Playing));
}

#[test]
fn progress_opens_moves_and_picks() {
    use wineo_core::library::Progress;
    let row = |value| Id::from(crate::panel_progress::row_id(value));
    let mut window = window();
    with_progress(&mut window);
    window.go(Spot::Progress);
    window.confirm();
    assert_eq!(window.focused(), [row(Some(Progress::Playing))]);
    window.tap(Raw::DPadUp);
    window.right_stick(Axis::X, 1.0);
    let landed = window.focused();
    assert_ne!(landed, [row(Some(Progress::Playing))]);
    window.push();
    window.push();
    let wanted = crate::panel_progress::choices()
        .skip_while(|choice| *choice != Some(Progress::Playing))
        .nth(1)
        .unwrap();
    assert_eq!(window.focused(), [row(wanted)]);
    window.confirm();
    assert!(window.app.progress_menu.is_none());
    assert_eq!(window.app.panel_card().unwrap().progress, wanted);
    assert_eq!(window.at(), Some(Spot::Progress));
    assert!(window.app.operation.is_none());

    // Back picks nothing.
    window.confirm();
    window.push();
    window.tap(Raw::East);
    assert!(window.app.progress_menu.is_none() && window.app.panel_open);
    assert_eq!(window.app.panel_card().unwrap().progress, wanted);
    assert_eq!(window.at(), Some(Spot::Progress));
}

#[test]
fn actions_opens_at_its_button_moves_and_picks() {
    let mut window = window();
    window.go(Spot::Actions);
    let button = window
        .laid(|laid| bounds(laid, Spot::Actions.id("alpha")))
        .unwrap();
    window.confirm();
    let under = crate::library_menu::anchor_under(button);
    assert_eq!(window.app.action_menu_position, under);
    assert_eq!(window.focused(), [Id::new("action-menu-favorite")]);
    window.push();
    window.tap(Raw::DPadDown);
    window.tap(Raw::DPadUp);
    window.right_stick(Axis::X, 1.0);
    assert_eq!(window.focused(), [Id::new("action-menu-hide")]);
    window.tap(Raw::DPadUp);
    window.confirm();
    assert!(window.app.panel_card().unwrap().favorite);
    assert!(window.app.action_menu.is_none());
    assert_eq!(window.at(), Some(Spot::Actions));

    // Back closes it.
    window.confirm();
    window.tap(Raw::East);
    assert!(window.app.action_menu.is_none() && window.app.panel_open);
    assert_eq!(window.at(), Some(Spot::Actions));

    // A page opened from it comes back to the button too.
    window.confirm();
    window.push();
    window.push();
    window.confirm();
    assert!(window.app.settings.is_some() && window.at().is_none());
    window.tap(Raw::East);
    assert_eq!(window.at(), Some(Spot::Actions));

    // Remove's question waits for a keyboard, or Back.
    window.confirm();
    for _ in 0..2 {
        window.right_stick(Axis::Y, 1.0);
    }
    assert_eq!(window.focused(), [Id::new("action-menu-remove")]);
    window.confirm();
    assert!(window.app.removal.is_some());
    for _ in 0..3 {
        window.confirm();
        window.push();
    }
    assert!(window.app.removal.is_some());
    window.tap(Raw::East);
    assert!(window.app.removal.is_none());
    assert_eq!(window.app.cards.len(), 3);
    assert_eq!(window.at(), Some(Spot::Actions));
}

#[test]
fn a_choice_that_comes_too_late_does_nothing() {
    let favorite = || Some(Id::new("action-menu-favorite"));
    let mut window = window();
    window.go(Spot::Actions);
    window.confirm();
    // Pressed twice before the first answer.
    window.send(Message::PadChose(Cover::Actions, favorite()));
    window.send(Message::PadChose(Cover::Actions, favorite()));
    assert!(window.app.panel_card().unwrap().favorite);
    // Its row can't be chosen any more.
    window.confirm();
    running(&mut window.app);
    let remove = Some(Id::new("action-menu-remove"));
    window.send(Message::PadChose(Cover::Actions, remove));
    assert!(window.app.removal.is_none());
    // Nothing has the focus.
    window.send(Message::PadChose(Cover::Actions, None));
    assert!(window.app.action_menu.is_some());

    // The window lost its focus with the choice on its way.
    focus_shut(&mut window.app);
    let hide = Some(Id::new("action-menu-hide"));
    window.send(Message::PadChose(Cover::Actions, hide));
    assert!(window.app.action_menu.is_some());
    assert!(!window.app.panel_card().unwrap().hidden);

    let confirm = Some(Id::new(panel::HOOK_CONFIRM_ID));
    window.send(Message::PadChose(Cover::Question, confirm));
    assert!(window.app.panel_note.is_none());
}

pub(super) fn after_hook(app: &mut App) {
    edit(app, |card| {
        card.busy = true;
        card.busy_holder = Some(CoreOperation::Hook(Phase::After));
    });
}

#[test]
fn stop_during_an_after_hook_asks_with_its_question() {
    let [cancel, end] = [panel::HOOK_CANCEL_ID, panel::HOOK_CONFIRM_ID].map(Id::new);
    let mut window = window();
    after_hook(&mut window.app);
    window.push();
    assert_eq!(window.at(), Some(Spot::Stop));
    window.confirm();
    assert!(window.app.hook_stop_confirm.is_some());
    assert_eq!(window.focused(), std::slice::from_ref(&cancel));
    // Up and down have nowhere to go, and it stops at the ends.
    window.push();
    window.tap(Raw::DPadLeft);
    assert_eq!(window.focused(), std::slice::from_ref(&cancel));
    window.tap(Raw::DPadRight);
    window.right_stick(Axis::X, 1.0);
    assert_eq!(window.focused(), [end]);
    window.tap(Raw::DPadLeft);
    assert_eq!(window.focused(), [cancel]);
    // On Cancel, and with Back, nothing ends.
    window.confirm();
    assert!(window.app.hook_stop_confirm.is_none());
    assert!(window.app.operation.is_none() && window.app.panel_note.is_none());
    assert_eq!(window.at(), Some(Spot::Stop));
    window.confirm();
    window.tap(Raw::DPadRight);
    window.tap(Raw::East);
    assert!(window.app.hook_stop_confirm.is_none());
    assert!(window.app.operation.is_none() && window.app.panel_note.is_none());
    assert_eq!(window.at(), Some(Spot::Stop));
    // On End, it's answered. No hook really runs here, and it says so.
    window.confirm();
    window.tap(Raw::DPadRight);
    window.confirm();
    assert!(window.app.hook_stop_confirm.is_none());
    assert!(window.app.panel_note.is_some());
}

/// Opened with the mouse, a menu or the log stays the mouse's.
#[test]
fn what_the_controller_didnt_open_ignores_it() {
    let mut window = window();
    with_progress(&mut window);
    running(&mut window.app);
    let opens = [
        Message::PanelContext("alpha".into()),
        Message::Progress(crate::panel_progress::Event::ToggleMenu),
        Message::OpenLog,
    ];
    for open in opens {
        window.send(open);
        assert!(window.app.library_overlay_open());
        let focused = window.focused();
        window.push();
        window.tap(Raw::DPadDown);
        window.confirm();
        assert_eq!(window.focused(), focused);
        assert!(window.app.library_overlay_open());
        window.tap(Raw::East);
        assert!(!window.app.library_overlay_open());
        assert!(window.app.on_panel.is_none() && window.app.panel_open);
    }
}

/// The runtime has every scrollable say where it is at each redraw.
fn redraw(window: &mut Window) {
    let event = iced::Event::Window(iced::window::Event::RedrawRequested(Instant::now()));
    for message in window.laid(|laid| laid.event(&event)) {
        if matches!(message, Message::LogScrolled(_)) {
            window.send(message);
        }
    }
}

#[test]
fn a_log_scrolled_up_stays_there_and_follows_again_at_the_bottom() {
    let fixing: super::Change = |app| {
        let scope = Scope::Environment("alpha".into());
        app.change = Some(checkup::Change::for_test(scope, true));
    };
    for (change, spot) in [
        (running as super::Change, Spot::Log),
        (fixing, Spot::CheckLog),
    ] {
        let mut window = window();
        change(&mut window.app);
        window.go(spot);
        window.confirm();
        let generation = window.app.log_generation;
        let line = |window: &mut Window, lines: usize| {
            window.send(Message::LogChunk(generation, "A line\n".repeat(lines)));
        };
        line(&mut window, 400);
        redraw(&mut window);
        let bottom = log_offset(&mut window);
        assert!(bottom > 0.0, "{spot:?}: it follows");
        // The next line comes before the window is drawn again.
        window.right_stick(Axis::Y, 1.0);
        window.right_stick(Axis::Y, 1.0);
        line(&mut window, 1);
        let up = log_offset(&mut window);
        assert_eq!(up, bottom - 2.0 * LOG_STEP, "{spot:?}");
        redraw(&mut window);
        line(&mut window, 5);
        assert_eq!(log_offset(&mut window), up, "{spot:?}");
        // Down again, past the end.
        for _ in 0..4 {
            window.push();
        }
        let end = log_offset(&mut window);
        assert!(end >= bottom, "{spot:?}");
        line(&mut window, 5);
        redraw(&mut window);
        assert!(log_offset(&mut window) > end, "{spot:?}: it follows again");
    }
}

/// The question waits under the prompt to close the window, which only takes
/// a keyboard or a mouse.
#[test]
fn a_question_under_another_ignores_the_controller() {
    let mut window = window();
    after_hook(&mut window.app);
    window.go(Spot::Stop);
    window.confirm();
    assert_eq!(window.app.cover(), Some(Cover::Question));
    window.app.close_prompt = true;
    let before = window.focused();
    window.tap(Raw::DPadRight);
    assert_eq!(window.focused(), before);
    let confirm = Some(Id::new(panel::HOOK_CONFIRM_ID));
    window.send(Message::PadChose(Cover::Question, confirm.clone()));
    assert!(window.app.hook_stop_confirm.is_some() && window.app.panel_note.is_none());
    window.app.close_prompt = false;
    window.send(Message::PadChose(Cover::Question, confirm));
    assert!(window.app.hook_stop_confirm.is_none());
}

/// A menu for another game, opened with the mouse, isn't this panel's.
#[test]
fn another_games_menu_ignores_the_controller() {
    let mut window = window();
    window.go(Spot::Actions);
    window.send(Message::Context("beta".into()));
    assert_eq!(window.app.action_menu.as_deref(), Some("beta"));
    assert!(window.app.on_panel.is_some());
    window.push();
    assert_eq!(window.focused(), []);
    let hide = Some(Id::new("action-menu-hide"));
    window.send(Message::PadChose(Cover::Actions, hide));
    assert!(window.app.cards.iter().all(|card| !card.hidden));
    assert!(window.app.action_menu.is_some());
}

/// The page came from elsewhere, so the highlight has no button to go back
/// to.
#[test]
fn a_page_opening_before_the_highlight_lands_gives_it_back() {
    let mut window = window();
    let pushed = || PadEvent::RightStick(PAD, Axis::Y, -1.0);
    let entering = window.app.update(Message::Pad(pushed()));
    window.send(Message::OpenSettings);
    let field = Id::new("settings-back");
    window.run(iced::widget::operation::focus(field.clone()));
    window.run(entering);
    // The page keeps the focus.
    assert_eq!(window.focused(), [field]);
    assert_eq!(window.at(), None);
    window.tap(Raw::East);
    assert!(window.app.settings.is_none() && window.app.panel_open);
    assert_eq!(window.at(), Some(Spot::Play));

    let mut window = self::window();
    let _ = window.app.update(Message::Pad(pushed()));
    window.send(Message::OpenSettings);
    window.send(Message::PadPanel(window.app.panel_turns, true));
    window.tap(Raw::East);
    assert_eq!(window.at(), Some(Spot::Play), "a field in the page");
}

/// Left and entered again before the first answer came, which said that no
/// text field had focus. By now one has.
#[test]
fn an_answer_for_an_earlier_push_lands_nothing() {
    let mut window = window();
    let push = || Message::Pad(PadEvent::RightStick(PAD, Axis::Y, -1.0));
    let _ = window.app.update(push());
    let first = window.app.panel_turns;
    window.tap(Raw::East);
    window.pad(PadEvent::RightStick(PAD, Axis::Y, 0.0));
    let _ = window.app.update(push());
    window.send(Message::PadPanel(first, false));
    assert!(window.app.on_panel.as_ref().unwrap().entering);
    assert_eq!(window.at(), None);
    window.send(Message::PadPanel(window.app.panel_turns, true));
    assert!(window.app.on_panel.is_none());

    // Nor does a press that was for another button.
    window.push();
    window.go(Spot::Art);
    let turn = window.app.on_panel.as_ref().unwrap().turn;
    window.go(Spot::Settings);
    let press = Message::PanelPress(turn, crate::panel_buttons::Presser::Pad, None, true);
    window.send(press);
    assert!(!window.app.library_overlay_open());
}
