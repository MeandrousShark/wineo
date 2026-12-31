//! The badges on the panel's buttons, by what they change in its pixels
//! and in how it's laid out.

use iced::advanced::Layout;
use iced::advanced::widget::operation::Scrollable;
use iced::mouse::{self, Cursor};
use iced::{Element, Point, Size};
use wineo_core::library::{PadAction, PadButton};

use super::panel_hints::{ACTIONS, open_panel};
use super::*;
use crate::layout_probe::{Laid, lay_out, relay_out};
use crate::pad::Style;

const STYLES: [Style; 4] = [
    Style::Xbox,
    Style::PlayStation,
    Style::Nintendo,
    Style::GameCube,
];
const WIDTH: f32 = 420.0;
const PANEL: Size = Size::new(WIDTH, 800.0);

/// Alpha's open panel, with a title that fills its room.
fn panel_app() -> (tempfile::TempDir, App) {
    let (home, mut app) = open_panel();
    app.pad_text_focused = Some(false);
    let mut cards = app.cards.clone();
    cards[0].display_title = "Wandering Cartographers of the Forgotten Seas".into();
    app.merge(cards);
    (home, app)
}

fn panel(app: &App) -> Element<'_, Message> {
    app.panel(app.panel_card().unwrap())
}

/// The panel's pixels in `size`, scrolled to `scroll`.
fn pixels(app: &App, size: Size, scroll: f32) -> Vec<u8> {
    let mut laid = lay_out(panel(app), size);
    laid.run(Box::new(ScrollTo(scroll)));
    laid.draw_at(Cursor::Unavailable)
}

/// The panel's pixels with `style`'s badges, and with none.
fn both(app: &mut App, style: Style, size: Size, scroll: f32) -> [Vec<u8>; 2] {
    [Some(style), None].map(|hint| {
        app.pad_hint = hint;
        pixels(app, size, scroll)
    })
}

struct ScrollTo(f32);

impl Operation for ScrollTo {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        state.scroll_to(iced::widget::operation::AbsoluteOffset {
            x: None,
            y: Some(self.0),
        });
    }
}

/// Every control's id and bounds, in tree order.
fn controls<M>(laid: &mut Laid<'_, M>) -> Vec<(Id, Rectangle)> {
    use std::sync::{Arc, Mutex};
    struct Controls(Arc<Mutex<Vec<(Id, Rectangle)>>>);
    impl Operation for Controls {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn Focusable) {
            if let Some(id) = id {
                self.0.lock().unwrap().push((id.clone(), bounds));
            }
        }
    }
    let found = Arc::new(Mutex::new(Vec::new()));
    laid.run(Box::new(Controls(found.clone())));
    found.lock().unwrap().clone()
}

fn control<M>(laid: &mut Laid<'_, M>, id: &'static str) -> Rectangle {
    controls(laid)
        .into_iter()
        .find(|(found, _)| *found == Id::new(id))
        .unwrap_or_else(|| panic!("no {id}"))
        .1
}

/// The panel's buttons in the order of `ACTIONS`. The close button has no
/// id, so it's placed by its size and margin.
fn buttons(app: &App, size: Size) -> [Rectangle; 3] {
    let mut laid = lay_out(panel(app), size);
    [
        control(&mut laid, crate::panel::PANEL_PLAY_ID),
        control(&mut laid, crate::library_actions::PANEL_FAVORITE_ID),
        Rectangle::new(Point::new(WIDTH - 40.0, 12.0), Size::new(28.0, 28.0)),
    ]
}

/// The box around what differs between two frames `WIDTH` wide, looking
/// only within 80 px of `near`.
fn changed(frames: &[Vec<u8>; 2], near: Rectangle) -> Option<Rectangle> {
    let near = near.expand(80.0);
    frames[0]
        .as_chunks::<4>()
        .0
        .iter()
        .zip(frames[1].as_chunks::<4>().0)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(index, _)| {
            let width = WIDTH as usize;
            Point::new((index % width) as f32, (index / width) as f32)
        })
        .filter(|point| near.contains(*point))
        .map(|point| Rectangle::new(point, Size::new(1.0, 1.0)))
        .reduce(|a, b| a.union(&b))
}

fn glyph_size(style: Style, button: PadButton) -> Size {
    let mut glyph: Element<'_, Message> =
        crate::pad::glyph::glyph_view(style, button, crate::theme::Palette::DARK, 1.0);
    crate::layout_probe::layout(&mut glyph, Size::INFINITE).size()
}

/// `style`'s buttons by their glyphs' widths, widest first.
fn widest(style: Style) -> Vec<PadButton> {
    let mut buttons = PadButton::ALL.to_vec();
    buttons.retain(|button| style.has(*button));
    buttons.sort_by_cached_key(|button| {
        std::cmp::Reverse((glyph_size(style, *button).width * 100.0) as u32)
    });
    buttons
}

fn remap(app: &mut App, buttons: [PadButton; 3]) {
    app.input.buttons.clear();
    app.input.buttons.extend(ACTIONS.into_iter().zip(buttons));
}

/// Each badge is drawn whole at its button's top edge, and where it should
/// be along it.
fn check_badges(app: &mut App, style: Style, glyphs: [PadButton; 3]) {
    remap(app, glyphs);
    let frames = both(app, style, PANEL, 0.0);
    app.pad_hint = Some(style);
    let buttons = buttons(app, PANEL);
    for ((action, glyph), button) in ACTIONS.into_iter().zip(glyphs).zip(buttons) {
        let name = format!("{style:?} {glyph:?} on {action:?}");
        assert_eq!(app.panel_hint(action), Some((style, glyph)), "{name}");
        let size = glyph_size(style, glyph);
        let drawn = changed(&frames, button).unwrap_or_else(|| panic!("no {name}"));
        // An edge that isn't on a whole pixel tints the pixel it's in.
        let near = |a: f32, b: f32| (a - b).abs() <= 1.5;
        let whole = |drawn: f32, size: f32| drawn > size - 1.0 && drawn <= size + 2.0;
        assert!(
            whole(drawn.width, size.width) && whole(drawn.height, size.height),
            "{name} is cut: {drawn:?}, not {size:?}"
        );
        assert!(near(drawn.center_y(), button.y), "{name}: {drawn:?}");
        let (left, right) = (drawn.x, drawn.x + drawn.width);
        // Only a wide one on the close button starts further left.
        if action != PadAction::Back || size.width <= 50.0 {
            assert!(near(left, button.x - 10.0), "{name}: {drawn:?}");
        }
        assert!(left < button.x && right <= WIDTH, "{name}: {drawn:?}");
    }
}

#[test]
fn every_badge_is_whole_and_off_the_title() {
    let (_home, mut app) = panel_app();
    check_badges(
        &mut app,
        Style::Xbox,
        [PadButton::A, PadButton::Y, PadButton::B],
    );
    for style in STYLES {
        let [a, b, c, ..] = widest(style)[..] else {
            panic!("{style:?} has three buttons");
        };
        // The widest label on each button in turn.
        for glyphs in [[a, b, c], [b, a, c], [c, b, a]] {
            check_badges(&mut app, style, glyphs);
        }
    }
}

#[test]
fn a_wide_badge_stays_in_the_panel_and_off_the_title() {
    use crate::pad::badge::start;
    let star = |width| start(PadAction::Favorite, 32.0, width);
    assert_eq!(star(20.0), Some(-10.0));
    assert_eq!(star(58.0), Some(-10.0), "it ends at the panel's edge");
    assert_eq!(star(60.0), Some(-12.0), "it fills the room");
    assert_eq!(star(60.5), None, "it would touch the title");
    let close = |width| start(PadAction::Back, 28.0, width);
    assert_eq!(close(20.0), Some(-10.0));
    assert_eq!(close(54.0), Some(-14.0), "it ends at the panel's edge");
}

#[test]
fn a_badge_is_drawn_over_what_its_button_shows() {
    // An image draws above a pill's fill when they share a layer.
    let red = iced::widget::image::Handle::from_rgba(80, 32, [255, 0, 0, 255].repeat(80 * 32));
    let button = iced::widget::image(red);
    let badge: Element<'_, Message> = crate::pad::badge::badge(
        button.into(),
        PadAction::Confirm,
        Some((Style::Xbox, PadButton::Start)),
        false,
        crate::theme::Palette::DARK,
    );
    let mut view = iced::widget::container(badge).padding(20).into();
    let pixels = crate::layout_probe::render(&mut view, Size::new(120.0, 72.0));
    let at = |x: usize, y: usize| &pixels[(y * 120 + x) * 4..][..4];
    assert_eq!(at(60, 40), [255, 0, 0, 255]);
    // Under the label's word, inside the button.
    assert_eq!(at(30, 27), [0x1f, 0x20, 0x24, 255]);
}

#[test]
fn badges_move_and_resize_nothing() {
    fn walk(layout: Layout<'_>, found: &mut Vec<Rectangle>) {
        found.push(layout.bounds());
        layout.children().for_each(|child| walk(child, found));
    }
    let laid = |app: &App| {
        let mut laid = lay_out(panel(app), PANEL);
        let mut nodes = Vec::new();
        walk(Layout::new(&laid.node), &mut nodes);
        (controls(&mut laid), nodes)
    };
    for language in wineo_l10n::listed() {
        let tag = language.tag;
        wineo_l10n::with_language(tag, || {
            let (_home, mut app) = panel_app();
            remap(&mut app, [PadButton::Start, PadButton::View, PadButton::Lb]);
            let without = laid(&app);
            assert!(without.0.len() >= 6, "{tag}: {:?}", without.0);
            app.pad_hint = Some(Style::PlayStation);
            assert!(
                ACTIONS
                    .into_iter()
                    .all(|action| app.panel_hint(action).is_some())
            );
            assert_eq!(laid(&app), without, "{tag}");
        });
    }
}

#[test]
fn no_badge_is_drawn_while_the_panel_slides() {
    let (_home, mut app) = panel_app();
    app.panel_motion.snap(false);
    let start = Instant::now();
    app.panel_motion.open(start);
    for (after, badges) in [(0, false), (80, false), (159, false), (160, true)] {
        let generation = app.panel_motion.generation();
        app.panel_motion
            .tick(generation, start + Duration::from_millis(after));
        let [with, without] = both(&mut app, Style::Xbox, PANEL, 0.0);
        app.pad_hint = Some(Style::Xbox);
        assert!(app.panel_hint(PadAction::Confirm).is_some());
        assert_eq!(with != without, badges, "{after} ms in");
    }
}

#[test]
fn play_scrolled_partly_out_of_view_has_no_badge() {
    // Leaves the details little more than Play's height, so Play can scroll
    // past either end.
    let short = Size::new(WIDTH, 400.0);
    let (_home, mut app) = panel_app();
    let [play, ..] = buttons(&app, short);
    let (view, content) = crate::layout_probe::probe(&mut panel(&app), short).scrollables[0];
    // Where the scroll puts the top of the button: from the view's top, and
    // from its bottom.
    let at_top = |y: f32| play.y - view.y - y;
    let at_bottom = |y: f32| play.y + play.height - view.y - view.height + y;
    for (scroll, whole) in [
        (at_top(11.0), true),
        (at_top(5.0), false),
        (at_top(0.0), false),
        (at_top(-10.0), false),
        (at_bottom(1.0), true),
        (at_bottom(-5.0), false),
    ] {
        assert!(
            (0.0..=content.height - view.height).contains(&scroll),
            "{scroll}"
        );
        let frames = both(&mut app, Style::Xbox, short, scroll);
        let shown = Rectangle {
            y: play.y - scroll,
            ..play
        };
        let drawn = changed(&frames, shown);
        assert_eq!(drawn.is_some(), whole, "scrolled {scroll}: {drawn:?}");
        if let Some(drawn) = drawn {
            assert!((drawn.height - 20.0).abs() <= 1.5, "{drawn:?}");
        }
    }
}

/// Whether `message` is more than the pointer's place, which any press sends.
fn presses(message: &Message) -> bool {
    !matches!(message, Message::MenuAnchor(_))
}

#[test]
fn a_click_that_hides_the_hints_still_presses_the_button() {
    let left = mouse::Button::Left;
    let (_home, mut app) = panel_app();
    app.pad_hint = Some(Style::Xbox);
    let mut laid = lay_out(app.view(), app.window_size);
    let play = control(&mut laid, crate::panel::PANEL_PLAY_ID);
    // On the half of the badge that covers the button.
    let cursor = Cursor::Available(Point::new(play.x + 2.0, play.y + 4.0));
    let pressed = iced::Event::Mouse(mouse::Event::ButtonPressed(left));
    let mut messages = laid.event_at(&pressed, cursor);
    let tree = laid.into_tree();
    let _ = app.update(Message::Pressed);
    assert!(app.pad_hint.is_none());

    let mut laid = relay_out(app.view(), tree, app.window_size);
    assert_eq!(laid.focused(), [Id::new(crate::panel::PANEL_PLAY_ID)]);
    let released = iced::Event::Mouse(mouse::Event::ButtonReleased(left));
    messages.extend(laid.event_at(&released, cursor));
    messages.extend(laid.event_at(&released, cursor));
    drop(laid);
    messages.retain(presses);
    assert!(
        matches!(messages[..], [Message::Play]),
        "played once: {messages:?}"
    );
    let _ = app.update(Message::Play);
    assert_eq!(app.operation.as_ref().unwrap().name, "alpha");
}

#[test]
fn a_badge_takes_no_clicks_and_keeps_the_stars_tooltip() {
    let (_home, mut app) = panel_app();
    app.pad_hint = Some(Style::Xbox);
    let mut laid = lay_out(app.view(), app.window_size);
    let play = control(&mut laid, crate::panel::PANEL_PLAY_ID);
    // On the half of the badge above the button.
    let above = Cursor::Available(Point::new(play.x + 2.0, play.y - 5.0));
    assert_ne!(laid.interaction_at(above), mouse::Interaction::Pointer);
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let mut sent = laid.event_at(&iced::Event::Mouse(event), above);
        sent.retain(presses);
        assert!(sent.is_empty(), "{sent:?}");
    }

    let star = control(&mut laid, crate::library_actions::PANEL_FAVORITE_ID);
    let moved = iced::Event::Mouse(mouse::Event::CursorMoved {
        position: star.center(),
    });
    assert!(laid.overlay_bounds().is_empty());
    let _ = laid.event_at(&moved, Cursor::Available(star.center()));
    assert!(!laid.overlay_bounds().is_empty(), "the tooltip");
}

#[test]
fn the_translation_sweep_reads_a_badges_label() {
    wineo_l10n::with_language("en-x-pseudo", || {
        let (_home, mut app) = panel_app();
        remap(&mut app, [PadButton::Start, PadButton::View, PadButton::Lb]);
        app.pad_hint = Some(Style::PlayStation);
        let texts = crate::layout_probe::texts(panel(&app), PANEL);
        for label in ["Options", "Create", "L1"] {
            assert!(texts.iter().any(|text| text == label), "{label}: {texts:?}");
        }
        let title = app.cards[0].display_title.clone();
        let mut sweep = crate::language::sweep::Sweep::default();
        sweep.look("the badges", panel(&app), PANEL, &[&title, "alpha", "x"]);
        sweep.done();
    });
}
