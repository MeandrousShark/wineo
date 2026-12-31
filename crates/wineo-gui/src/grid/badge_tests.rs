//! The Update available badge: a press on it opens the update review, as the
//! panel's button does, and never reaches its card.

use iced::mouse::{self, Cursor};
use std::time::Instant;

use iced::{Point, Size, Vector};
use wineo_core::runtime::State;

use super::*;
use crate::grid_motion::ViewLayout;
use crate::layout_probe::{Laid, bounds_at, lay_out, text_and_box};

const LABEL: &str = "Update available";

/// Two games on the grid: `game`, with a GOG or Epic update waiting, and
/// `other`.
fn fixture(epic: bool) -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = wineo_core::paths::Paths::from_lookup(move |key| {
        (key == "HOME").then(|| home.as_os_str().to_owned())
    })
    .unwrap();
    let mut app = App::boot(paths).0;
    let mut card = crate::tests::card("game", State::Inactive, 60);
    if epic {
        card.epic = Some(crate::epic_library::EpicCard {
            app: "AppOffline".into(),
            unfinished: None,
            installed_version: None,
            dlc: Vec::new(),
        });
    } else {
        card.gog = Some(crate::gog_library::GogCard {
            gog_id: Some("1".into()),
            unfinished: false,
            blocked_by: None,
            install: false,
            version: None,
        });
    }
    let other = crate::tests::card("other", State::Inactive, 60);
    let _ = app.update(Message::Loaded(Ok(vec![card, other])));
    if epic {
        use wineo_core::epic::update::UpdateState;
        let status = crate::epic_library::tests::status("game", UpdateState::Available);
        app.epic_updates.insert("game", status);
    } else {
        use wineo_core::gog::update::UpdateState;
        let status = crate::gog_library::tests::status("game", UpdateState::Available, true);
        app.gog_updates.insert("game".into(), status);
    }
    (root, app)
}

/// The middle of the badge's words in `element`.
fn badge_in(element: Element<'_, Message>, size: Size) -> Point {
    let (words, _) = text_and_box(element, size, LABEL).expect("the badge");
    words.center()
}

fn grid_size(app: &App) -> Size {
    Size::new(app.viewport_width, f32::INFINITY)
}

fn move_to(laid: &mut Laid<'_, Message>, at: Point) -> Vec<Message> {
    let moved = iced::Event::Mouse(mouse::Event::CursorMoved { position: at });
    laid.event_at(&moved, Cursor::Available(at))
}

fn click(laid: &mut Laid<'_, Message>, at: Point) -> Vec<Message> {
    let left = mouse::Button::Left;
    let mut messages = Vec::new();
    for event in [
        mouse::Event::ButtonPressed(left),
        mouse::Event::ButtonReleased(left),
    ] {
        messages.extend(laid.event_at(&iced::Event::Mouse(event), Cursor::Available(at)));
    }
    messages
}

/// What two quick clicks at `at` publish, leaving out what moving there does.
fn double_click(laid: &mut Laid<'_, Message>, at: Point) -> Vec<Message> {
    let mut messages = click(laid, at);
    messages.extend(click(laid, at));
    messages.retain(|message| !matches!(message, Message::Hover(_)));
    messages
}

fn reaches_the_card(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|message| matches!(message, Message::Press(_) | Message::DoubleClick(_)))
}

fn assert_opens(messages: &[Message], epic: bool) {
    assert!(!reaches_the_card(messages), "{messages:?}");
    assert_eq!(messages.len(), 2, "{messages:?}");
    for message in messages {
        let name = match message {
            Message::GogUpdate(name) if !epic => name,
            Message::EpicUpdate(name) if epic => name,
            _ => panic!("{messages:?}"),
        };
        assert_eq!(name, "game");
    }
}

#[test]
fn a_press_on_a_posters_badge_opens_the_review_and_never_reaches_the_card() {
    for epic in [false, true] {
        let (_root, mut app) = fixture(epic);
        let size = grid_size(&app);
        let at = badge_in(app.grid(), size);
        let mut laid = lay_out(app.grid(), size);
        let messages = double_click(&mut laid, at);
        assert_opens(&messages, epic);
        drop(laid);
        let _ = app.update(messages[0].clone());
        match &app.flow {
            Some(crate::flow::Page::GogUpdate(_)) if !epic => {}
            Some(crate::flow::Page::EpicUpdate(_)) if epic => {}
            _ => panic!("no update review, epic {epic}"),
        }
        assert!(app.selected.is_none());
        assert!(app.operation.is_none());
    }
}

#[test]
fn a_press_on_a_small_posters_round_badge_opens_the_review() {
    let (_root, mut app) = fixture(false);
    app.zoom = 60;
    app.marked.insert("game".into());
    app.snap_grid();
    let size = grid_size(&app);
    assert!(
        text_and_box(app.grid(), size, LABEL).is_none(),
        "the round badge"
    );
    let mut laid = lay_out(app.grid(), size);
    let card = bounds_at(&laid.node, &[0]);
    // Past the poster's border and the check, 4 px before the badge.
    let badge = Vector::new(2.0 + 8.0 + 24.0 + 4.0 + 12.0, 2.0 + 8.0 + 12.0);
    let at = card.position() + badge;
    assert_opens(&double_click(&mut laid, at), false);
}

#[test]
fn a_press_on_a_list_rows_badge_opens_the_review() {
    let (_root, mut app) = fixture(false);
    app.layout = ViewLayout::List;
    app.snap_grid();
    let size = grid_size(&app);
    let at = badge_in(app.grid(), size);
    let mut laid = lay_out(app.grid(), size);
    assert_opens(&double_click(&mut laid, at), false);
}

#[test]
fn a_badge_whose_update_cant_start_does_nothing_and_keeps_the_press() {
    for layout in [ViewLayout::Grid, ViewLayout::List] {
        let (_root, mut app) = fixture(false);
        app.layout = layout;
        app.snap_grid();
        app.cards[0].state = State::Running;
        let size = grid_size(&app);
        let at = badge_in(app.grid(), size);

        // Under the pointer it's no button: no hand, and nothing happens.
        app.hovered = Some("game".into());
        let mut laid = lay_out(app.grid(), size);
        let _ = move_to(&mut laid, at);
        assert_eq!(
            laid.interaction_at(Cursor::Available(at)),
            mouse::Interaction::Idle,
            "{layout:?}"
        );
        let messages = double_click(&mut laid, at);
        assert!(
            matches!(
                messages.as_slice(),
                [Message::OverlayInput, Message::OverlayInput]
            ),
            "{layout:?}: {messages:?}"
        );
        drop(laid);

        // A press with no hover first is refused where the panel's is.
        app.hovered = None;
        let mut laid = lay_out(app.grid(), size);
        let messages = click(&mut laid, at);
        assert!(!reaches_the_card(&messages), "{layout:?}: {messages:?}");
        drop(laid);
        for message in messages {
            let _ = app.update(message);
        }
        assert!(app.flow.is_none(), "{layout:?}");
    }
}

#[test]
fn the_badge_under_the_pointer_lights_up_with_a_hand() {
    let (_root, mut app) = fixture(false);
    let size = Size::new(app.viewport_width, 600.0);
    let at = badge_in(app.grid(), size);
    app.hovered = Some("game".into());
    // Inside the pill, above its words.
    let pixel = (at.y as usize - 7) * size.width as usize + at.x as usize;
    let drawn = |laid: &mut Laid<'_, Message>, cursor| {
        let pixels = laid.draw_at(cursor);
        pixels[pixel * 4..][..4].to_vec()
    };
    let redraw = iced::Event::Window(iced::window::Event::RedrawRequested(Instant::now()));
    let mut laid = lay_out(app.grid(), size);
    // As a card on its way out is drawn, before any event.
    let unseen = drawn(&mut laid, Cursor::Unavailable);
    let _ = laid.event_at(&redraw, Cursor::Unavailable);
    let away = drawn(&mut laid, Cursor::Unavailable);
    let _ = move_to(&mut laid, at);
    let _ = laid.event_at(&redraw, Cursor::Available(at));
    assert_eq!(
        laid.interaction_at(Cursor::Available(at)),
        mouse::Interaction::Pointer
    );
    let over = drawn(&mut laid, Cursor::Available(at));
    assert_eq!(unseen, away);
    assert_ne!(away, over);
}

#[test]
fn a_badge_to_finish_an_update_stays_the_cards() {
    let (_root, mut app) = fixture(false);
    app.cards[0].gog.as_mut().unwrap().unfinished = true;
    let size = grid_size(&app);
    let (words, _) = text_and_box(app.grid(), size, "Finish update").expect("the badge");
    let mut laid = lay_out(app.grid(), size);
    let messages = click(&mut laid, words.center());
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::Press(slot) if slot.name() == "game")),
        "{messages:?}"
    );
}

#[test]
fn menus_dialogs_and_pages_stop_the_badge() {
    let (_root, mut app) = fixture(false);
    let at = badge_in(app.view(), app.window_size);
    let opens = |messages: &[Message]| {
        messages
            .iter()
            .any(|message| matches!(message, Message::GogUpdate(_)))
    };
    let mut laid = lay_out(app.view(), app.window_size);
    assert!(opens(&click(&mut laid, at)));
    drop(laid);
    let opened: [fn(&mut App); 3] = [
        |app| app.close_prompt = true,
        |app| app.hook_stop_confirm = Some("game".into()),
        |app| app.action_menu = Some("other".into()),
    ];
    for open in opened {
        open(&mut app);
        let mut laid = lay_out(app.view(), app.window_size);
        let messages = click(&mut laid, at);
        assert!(!opens(&messages), "{messages:?}");
        drop(laid);
        // The message itself is stopped under a dialog too.
        if app.input_covered() {
            let _ = app.update(Message::GogUpdate("game".into()));
            assert!(app.flow.is_none());
        }
        app.close_prompt = false;
        app.hook_stop_confirm = None;
        app.action_menu = None;
    }
}

#[test]
fn a_right_click_on_the_badge_opens_the_cards_menu() {
    for layout in [ViewLayout::Grid, ViewLayout::List] {
        // As a button, and as what stands in while the update can't start.
        for state in [State::Inactive, State::Running] {
            let (_root, mut app) = fixture(false);
            app.layout = layout;
            app.snap_grid();
            app.cards[0].state = state;
            app.hovered = Some("game".into());
            let size = grid_size(&app);
            let at = badge_in(app.grid(), size);
            let mut laid = lay_out(app.grid(), size);
            let mut messages = Vec::new();
            for event in [
                mouse::Event::ButtonPressed(mouse::Button::Right),
                mouse::Event::ButtonReleased(mouse::Button::Right),
            ] {
                messages.extend(laid.event_at(&iced::Event::Mouse(event), Cursor::Available(at)));
            }
            drop(laid);
            for message in messages {
                let _ = app.update(message);
            }
            assert_eq!(
                app.action_menu.as_deref(),
                Some("game"),
                "{layout:?} {state:?}"
            );
        }
    }
}
