//! The highlight and what it presses in a window too short for the panel,
//! and what a held stick goes on to.

use super::*;

/// How far the scrollable `id` is scrolled.
pub(super) fn scrolled(window: &mut Window, id: &'static str) -> f32 {
    window.laid(|laid| {
        let found = Arc::new(Mutex::new(0.0));
        laid.run(Box::new(Offset(found.clone(), id)));
        *found.lock().unwrap()
    })
}

fn short() -> Window {
    let mut window = window();
    window.app.window_size = Size::new(1200.0, 420.0);
    window
}

/// The wheel over the panel, by `y` pixels, with the pointer left where it
/// is.
pub(super) fn wheel(window: &mut Window, y: f32) {
    let Some(place) = window.laid(|laid| overlaid(laid, panel::PANEL_SCROLL_ID)) else {
        return;
    };
    let event = iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y },
    });
    let cursor = mouse::Cursor::Available(place.center());
    for message in window.laid(|laid| laid.event_at(&event, cursor)) {
        window.send(message);
    }
}

/// Where the scrollable `id` is.
fn overlaid(laid: &mut Laid<'_, Message>, id: &'static str) -> Option<Rectangle> {
    struct Bounds(Arc<Mutex<Option<Rectangle>>>, &'static str);

    impl iced::advanced::widget::Operation for Bounds {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _content_bounds: Rectangle,
            _translation: iced::Vector,
            _state: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            if id == Some(&Id::new(self.1)) {
                *self.0.lock().unwrap() = Some(bounds);
            }
        }
    }

    let found = Arc::new(Mutex::new(None));
    laid.run_everywhere(Box::new(Bounds(found.clone(), id)));
    *found.lock().unwrap()
}

/// Whether the highlighted button is whole inside what the panel shows,
/// worked out from the layout and the scrolling alone.
fn inside(window: &mut Window) -> bool {
    struct Raw(Arc<Mutex<Option<Rectangle>>>, Id);

    impl iced::advanced::widget::Operation for Raw {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn focusable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _state: &mut dyn focusable::Focusable,
        ) {
            if id == Some(&self.1) {
                *self.0.lock().unwrap() = Some(bounds);
            }
        }
    }

    let id = window.at().expect("a highlight").id("alpha");
    let y = scrolled(window, panel::PANEL_SCROLL_ID);
    window.laid(|laid| {
        let found = Arc::new(Mutex::new(None));
        laid.run(Box::new(Raw(found.clone(), id)));
        let button = found.lock().unwrap().expect("drawn");
        let view = overlaid(laid, panel::PANEL_SCROLL_ID).expect("the panel");
        let top = button.y - y;
        top >= view.y && top + button.height <= view.y + view.height
    })
}

#[test]
fn the_highlighted_button_is_whole_in_view_going_down_and_up() {
    let mut window = short();
    window.push();
    assert!(inside(&mut window));
    let mut down = Vec::new();
    for _ in 0..3 {
        window.push();
        assert!(inside(&mut window), "down to {:?}", window.at());
        down.push(scrolled(&mut window, panel::PANEL_SCROLL_ID));
    }
    assert!(down.last().unwrap() > &0.0);
    // The star is over what scrolls, so Notes is the last inside it.
    while window.at() != Some(Spot::Notes) {
        window.right_stick(Axis::Y, 1.0);
        assert!(inside(&mut window), "up to {:?}", window.at());
    }
    assert!(scrolled(&mut window, panel::PANEL_SCROLL_ID) < *down.last().unwrap());
}

#[test]
fn a_press_on_a_button_scrolled_away_only_scrolls_back_to_it() {
    for by_key in [false, true] {
        let mut window = short();
        window.go(Spot::Settings);
        assert!(inside(&mut window));
        wheel(&mut window, 2000.0);
        assert_eq!(window.at(), Some(Spot::Settings));
        assert!(!inside(&mut window), "the wheel moved it out of view");
        let press = |window: &mut Window| {
            if by_key {
                window.key(Named::Enter);
            } else {
                window.confirm();
            }
        };
        press(&mut window);
        assert!(window.app.settings.is_none(), "by key {by_key}");
        assert!(inside(&mut window));
        press(&mut window);
        assert!(window.app.settings.is_some(), "by key {by_key}");
    }
}

/// Two presses before the first scrolled it back. The second was on what
/// nobody saw as well, even if it's in view by its answer.
#[test]
fn a_second_press_waiting_doesnt_act_once_its_scrolled_back() {
    use crate::panel_buttons::Presser;
    for by in [Presser::Pad, Presser::Key] {
        let mut window = short();
        window.go(Spot::Settings);
        wheel(&mut window, 2000.0);
        let turn = window.app.on_panel.as_ref().unwrap().turn;
        window.send(Message::PanelPress(turn, by, None, false));
        assert!(inside(&mut window));
        window.send(Message::PanelPress(turn, by, None, true));
        assert!(window.app.settings.is_none(), "{by:?}");
        assert_eq!(window.at(), Some(Spot::Settings));
    }
}

#[test]
fn stop_scrolled_away_isnt_asked_about_until_its_back() {
    let mut window = short();
    running(&mut window.app);
    window.go(Spot::Stop);
    wheel(&mut window, 2000.0);
    window.confirm();
    assert!(!window.app.asks_sure(Spot::Stop));
    window.confirm();
    assert!(window.app.asks_sure(Spot::Stop));
    assert!(window.app.operation.is_none());
}

#[test]
fn a_row_appearing_above_scrolls_on_to_the_highlighted_button() {
    let mut window = short();
    window.go(Spot::Settings);
    window.edit(|card| {
        card.progress = Some(wineo_core::library::Progress::Playing);
        card.tags = vec!["rpg".into()];
        card.notes = Some("One\nTwo\nThree\nFour\nFive".into());
    });
    window.send(Message::ForceStopDue);
    assert_eq!(window.at(), Some(Spot::Settings));
    assert!(inside(&mut window));
    // And a shorter window.
    window.app.window_size.height = 400.0;
    window.send(Message::ForceStopDue);
    assert!(inside(&mut window));
    // What didn't move it leaves the wheel's scrolling alone.
    wheel(&mut window, 2000.0);
    let there = scrolled(&mut window, panel::PANEL_SCROLL_ID);
    window.send(Message::ForceStopDue);
    assert_eq!(scrolled(&mut window, panel::PANEL_SCROLL_ID), there);
}

#[test]
fn the_menus_open_at_their_button_on_a_scrolled_panel() {
    let mut window = short();
    window.edit(|card| card.progress = Some(wineo_core::library::Progress::Playing));
    window.app.window_size.height = 520.0;
    window.go(Spot::Actions);
    let y = scrolled(&mut window, panel::PANEL_SCROLL_ID);
    assert!(y > 0.0);
    // Where the layout has it, before scrolling.
    let mut still = lay_out(window.app.view(), window.app.window_size);
    let laid_at = bounds(&mut still, Spot::Actions.id("alpha")).unwrap();
    drop(still);
    let on_screen = laid_at - iced::Vector::new(0.0, y);
    window.confirm();
    assert_eq!(
        window.app.action_menu_position,
        crate::library_menu::anchor_under(on_screen)
    );
    window.tap(Raw::East);

    window.go(Spot::Progress);
    wheel(&mut window, -40.0);
    let y = scrolled(&mut window, panel::PANEL_SCROLL_ID);
    assert!(y > 0.0);
    let mut still = lay_out(window.app.view(), window.app.window_size);
    let laid_at = bounds(&mut still, Spot::Progress.id("alpha")).unwrap();
    drop(still);
    let button = laid_at - iced::Vector::new(0.0, y);
    assert!(inside(&mut window), "still whole in view");
    window.confirm();
    assert!(window.app.progress_menu.is_some());
    let menu = window
        .laid(|laid| overlaid(laid, "panel-progress-scroll"))
        .expect("the menu");
    let under = menu.y - (button.y + button.height);
    let over = button.y - (menu.y + menu.height);
    assert!(
        (0.0..20.0).contains(&under) || (0.0..20.0).contains(&over),
        "{menu:?} at {button:?}"
    );
}

/// Held from before the highlight started or ended, a direction would go on
/// by itself to something else.
#[test]
fn a_held_direction_never_outlives_the_highlight() {
    type End = fn(&mut Window);
    let ends: [(&str, End); 6] = [
        ("Back", |window| window.tap(Raw::East)),
        ("the mouse", |window| window.send(Message::PointerMoved)),
        ("Tab", |window| window.key(Named::Tab)),
        ("a key", |window| {
            window.key_with(Key::Character("f".into()), Modifiers::empty());
        }),
        ("another game", |window| {
            window.send(Message::Select("beta".into()));
        }),
        ("the panel closing", |window| {
            window.send(Message::ClosePanel);
        }),
    ];
    let holds = [
        PadEvent::RightStick(PAD, Axis::Y, -1.0),
        PadEvent::Stick(PAD, Axis::Y, -1.0),
        PadEvent::Pressed(PAD, Raw::DPadDown),
    ];
    for (name, end) in ends {
        for hold in &holds {
            let mut window = window();
            window.go(Spot::Play);
            window.pad(hold.clone());
            assert!(window.app.pads.repeat_due().is_some(), "{name}: held");
            end(&mut window);
            assert!(window.app.on_panel.is_none(), "{name}");
            assert_eq!(window.app.pads.repeat_due(), None, "{name}: {hold:?}");
        }
    }
    // Held in the library, it stops once the panel has the highlight.
    let mut window = window();
    window.pad(PadEvent::Stick(PAD, Axis::X, 1.0));
    window.send(Message::OpenCard("alpha".into()));
    window.app.panel_motion.snap(true);
    assert!(window.app.pads.repeat_due().is_some());
    window.tap(Raw::RightStick);
    assert!(window.app.on_panel.is_some());
    assert_eq!(window.app.pads.repeat_due(), None);
}

/// Every control with an id that can have the keyboard's focus, the menus'
/// too, and where it is.
pub(super) fn controls(laid: &mut Laid<'_, Message>) -> Vec<(Id, Rectangle)> {
    struct Controls(Arc<Mutex<Vec<(Id, Rectangle)>>>);

    impl iced::advanced::widget::Operation for Controls {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn focusable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _state: &mut dyn focusable::Focusable,
        ) {
            let id = id.cloned();
            self.0.lock().unwrap().extend(id.map(|id| (id, bounds)));
        }
    }

    let found = Arc::new(Mutex::new(Vec::new()));
    laid.run_everywhere(Box::new(Controls(found.clone())));
    std::mem::take(&mut *found.lock().unwrap())
}
