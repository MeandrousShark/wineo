use iced::keyboard::key::Named;
use iced::widget::Id;
use iced::{Point, Size};
use wineo_core::steam::AppState;

use super::*;
use crate::library::CardKind;
use crate::panel::PANEL_ACTIONS_ID;
use crate::panel_buttons::tests::{Window, bounds, gog, window};

fn ids(rows: &[Row]) -> Vec<&'static str> {
    rows.iter().map(|row| row.id).collect()
}

fn open_from_panel(window: &mut Window) {
    window.send(Message::PanelContext("alpha".into()));
    assert!(window.app.action_menu_drawn());
}

#[test]
fn the_rows_are_the_menus_buttons_in_order() {
    type Change = fn(&mut crate::library::Card);
    let states: [(Change, &[&str]); 5] = [
        (
            |_| (),
            &[
                "favorite", "hide", "settings", "art", "copy", "check", "clone", "remove",
            ],
        ),
        (
            |card| {
                card.kind = Some(CardKind::Wine);
                card.prefix = Some("/nowhere/prefix".into());
                card.gog = gog(false);
            },
            &[
                "favorite",
                "hide",
                "settings",
                "art",
                "version",
                "snapshots",
                "copy",
                "run",
                "winetricks",
                "check",
                "clone",
                "remove",
            ],
        ),
        (
            |card| {
                card.kind = Some(CardKind::Wine);
                card.prefix = Some("/nowhere/prefix".into());
                card.refused = Some(Feature::Steam);
            },
            &[
                "favorite", "hide", "settings", "art", "copy", "check", "clone", "remove",
            ],
        ),
        (
            |card| {
                card.kind = Some(CardKind::Proxied);
                card.steam = crate::tests::steam_card("", AppState::Installed).steam;
            },
            &[
                "favorite",
                "hide",
                "settings",
                "art",
                "uninstall",
                "check",
                "remove",
            ],
        ),
        // It can't be cloned or removed while it runs, so those rows are no
        // Tab stops.
        (
            |card| card.state = wineo_core::runtime::State::Running,
            &["favorite", "hide", "settings", "art", "copy", "check"],
        ),
    ];
    for (change, rows) in states {
        let mut window = window();
        window.app.window_size = Size::new(1200.0, 900.0);
        window.edit(change);
        let _ = window.app.update(Message::Context("alpha".into()));
        let wanted: Vec<_> = rows
            .iter()
            .chain(&["close"])
            .map(|row| format!("action-menu-{row}"))
            .collect();
        let have = window.app.action_menu_rows();
        assert_eq!(ids(&have), wanted);
        // Every one is in the menu, in that order.
        let drawn: Vec<_> = window
            .laid(crate::focus_button::focusables)
            .into_iter()
            .flatten()
            .filter(|id| id.contains("action-menu"))
            .collect();
        let named: Vec<_> = have
            .iter()
            .map(|row| format!("{:?}", Id::new(row.id)))
            .collect();
        assert_eq!(drawn, named);
        // Remove alone is drawn in red.
        for row in &have {
            assert_eq!(row.danger, row.id == "action-menu-remove", "{}", row.id);
        }
    }
}

#[test]
fn arrows_home_and_end_move_through_the_rows() {
    let mut window = window();
    let _ = window.app.update(Message::Context("alpha".into()));
    assert_eq!(window.focused(), []);
    let steps = [
        (Named::ArrowDown, "favorite"),
        (Named::ArrowDown, "hide"),
        (Named::ArrowDown, "settings"),
        (Named::ArrowUp, "hide"),
        (Named::Tab, "hide"),
        (Named::End, "close"),
        (Named::ArrowUp, "remove"),
        (Named::Home, "favorite"),
        (Named::ArrowUp, "close"),
        (Named::ArrowDown, "favorite"),
    ];
    for (key, row) in steps {
        window.key(key);
        let row = Id::from(format!("action-menu-{row}"));
        assert_eq!(window.focused(), [row], "{key:?}");
    }
    window.key(Named::End);
    // The library behind it heard none of them.
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    window.key(Named::Enter);
    assert!(window.app.action_menu.is_none());
    assert!(window.app.operation.is_none() && window.app.panel_open);

    // Nothing focused, Enter and Space do nothing.
    let _ = window.app.update(Message::Context("alpha".into()));
    window.key(Named::Enter);
    window.key(Named::Space);
    assert!(window.app.action_menu.is_some());
    assert!(window.app.operation.is_none() && window.app.marked.is_empty());
    for _ in 0..3 {
        window.key(Named::ArrowDown);
    }
    window.key(Named::Enter);
    assert!(window.app.settings.is_some());
}

#[test]
fn it_opens_under_the_panels_button_and_at_a_right_click() {
    let mut window = window();
    let pointer = Point::new(300.0, 200.0);
    window.send(Message::MenuAnchor(pointer));
    let button = window
        .laid(|laid| bounds(laid, Id::new(PANEL_ACTIONS_ID)))
        .unwrap();
    for by_click in [true, false] {
        if by_click {
            window.click(Id::new(PANEL_ACTIONS_ID));
        } else {
            let focus = iced::widget::operation::focus::<Message>(Id::new(PANEL_ACTIONS_ID));
            window.run(focus);
            window.key(Named::Enter);
        }
        assert!(window.app.action_menu_drawn());
        let anchor = crate::library_menu::anchor_under(button);
        assert_eq!(window.app.action_menu_position, anchor);
        assert_eq!(window.focused(), [Id::new("action-menu-favorite")]);
        window.key(Named::Escape);
        assert!(window.app.action_menu.is_none() && window.app.panel_open);
        assert_eq!(window.focused(), [Id::new(PANEL_ACTIONS_ID)]);
    }
    window.send(Message::MenuAnchor(pointer));
    window.send(Message::Context("alpha".into()));
    assert_eq!(window.app.action_menu_position, pointer);
    assert_eq!(window.focused(), []);
}

#[test]
fn it_isnt_drawn_until_its_button_is_found_and_a_late_answer_does_nothing() {
    let mut window = window();
    let row = Id::new("action-menu-favorite");
    let opening = window.app.update(Message::PanelContext("alpha".into()));
    assert!(window.app.action_menu.is_some());
    assert!(window.laid(|laid| bounds(laid, row.clone())).is_none());
    // Pressed again before the answer, it closes and stays closed.
    let _ = window.app.update(Message::PanelContext("alpha".into()));
    window.run(opening);
    assert!(window.app.action_menu.is_none());

    // A right-click elsewhere meanwhile keeps its own place.
    let opening = window.app.update(Message::PanelContext("alpha".into()));
    let pointer = Point::new(300.0, 200.0);
    let _ = window.app.update(Message::CloseMenu);
    let _ = window.app.update(Message::MenuAnchor(pointer));
    let _ = window.app.update(Message::Context("beta".into()));
    assert!(window.app.action_menu_drawn());
    window.run(opening);
    assert_eq!(window.app.action_menu_position, pointer);

    // A button that's gone leaves the menu at the pointer.
    let _ = window.app.update(Message::CloseMenu);
    let _ = window.app.update(Message::PanelContext("alpha".into()));
    let request = window.app.action_opening.pending.unwrap();
    window.send(Message::ActionsUnder(request, None));
    assert!(window.app.action_menu_drawn());
    assert_eq!(window.app.action_menu_position, pointer);
}

#[test]
fn a_short_window_scrolls_the_menu_to_the_focused_row() {
    let mut window = window();
    window.app.window_size = Size::new(1200.0, 260.0);
    open_from_panel(&mut window);
    let offset = |window: &mut Window| {
        let ops = std::sync::Arc::new(std::sync::Mutex::new(0.0));
        window.laid(|laid| laid.run(Box::new(Offset(ops.clone()))));
        *ops.lock().unwrap()
    };
    assert_eq!(offset(&mut window), 0.0);
    window.key(Named::End);
    window.key(Named::ArrowUp);
    assert_eq!(window.focused(), [Id::new("action-menu-remove")]);
    assert!(offset(&mut window) > 0.0);
    window.key(Named::Home);
    assert_eq!(offset(&mut window), 0.0);
}

/// How far the menu is scrolled.
struct Offset(std::sync::Arc<std::sync::Mutex<f32>>);

impl iced::advanced::widget::Operation for Offset {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: iced::Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        if id == Some(&Id::new(SCROLL_ID)) {
            *self.0.lock().unwrap() = translation.y;
        }
    }
}
