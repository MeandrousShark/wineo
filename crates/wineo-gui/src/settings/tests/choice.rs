//! The dropdowns from the keyboard and the mouse, driven through the whole
//! window the way the runtime drives it.

use iced::advanced::renderer::Headless;
use iced::advanced::widget::{Operation, operation::Focusable};
use iced::event::Status;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::mouse::{self, Button, Cursor};
use iced::widget::Id;
use iced::{Point, Rectangle, Size};
use iced_runtime::user_interface::{Cache, UserInterface};
use std::sync::{Arc, Mutex};
use wineo_core::capabilities::Capabilities;
use wineo_core::library::Motion;

use super::*;
use crate::theme::Palette;
use appearance::{Edit, FONT_ID, FONT_SEARCH_ID, MOTION_ID, SIZE_ID};

pub(super) const WINDOW: Size = Size::new(1200.0, 800.0);

/// The app and its window's state from one event to the next.
pub(super) struct Window {
    pub(super) app: App,
    cache: Cache,
    renderer: iced::Renderer,
    pub(super) cursor: Cursor,
    runtime: std::rc::Rc<tokio::runtime::Runtime>,
    /// What the page's widgets sent, as text.
    pub(super) sent: Vec<String>,
}

pub(super) fn key_pressed(key: Key, modifiers: Modifiers, repeat: bool) -> iced::Event {
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        text: match &key {
            Key::Character(text) => Some(text.clone()),
            Key::Named(Named::Space) => Some(" ".into()),
            _ => None,
        },
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        repeat,
    })
}

type Found = Arc<Mutex<Vec<(Option<Id>, Rectangle, bool)>>>;

/// Every focusable, container, and text: its id, or a text's words, its
/// bounds less any scrolling, and whether it has focus.
struct Look {
    found: Found,
    offsets: Vec<f32>,
    entering: Option<f32>,
}

impl Operation for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let entered = self.entering.take();
        self.offsets.extend(entered);
        operate(self);
        if entered.is_some() {
            self.offsets.pop();
        }
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content: Rectangle,
        translation: iced::Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        self.container(id, bounds);
        self.entering = Some(translation.y);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.add(id, bounds, false);
    }
    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.add(Some(&Id::from(text.to_owned())), bounds, false);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.add(id, bounds, state.is_focused());
    }
}

/// Every focusable, as `Look` finds them.
struct Stops(Found);

impl Operation for Stops {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        let stop = (id.cloned(), bounds, state.is_focused());
        self.0.lock().unwrap().push(stop);
    }
}

impl Look {
    fn add(&self, id: Option<&Id>, bounds: Rectangle, focused: bool) {
        let y = bounds.y - self.offsets.iter().sum::<f32>();
        self.found
            .lock()
            .unwrap()
            .push((id.cloned(), Rectangle { y, ..bounds }, focused));
    }
}

impl Window {
    pub(super) fn new(mut app: App, size: Size) -> Self {
        app.window_size = size;
        let mut window = Self {
            app,
            cache: Cache::default(),
            renderer: crate::layout_probe::renderer(),
            cursor: Cursor::Unavailable,
            runtime: std::rc::Rc::new(crate::test_tasks::paused_runtime()),
            sent: Vec::new(),
        };
        window.operate(Box::new(
            iced::advanced::widget::operation::focusable::unfocus::<()>(),
        ));
        window
    }

    pub(super) fn with_ui<T>(
        &mut self,
        act: impl FnOnce(
            &mut UserInterface<'_, Message, iced::Theme, iced::Renderer>,
            &mut iced::Renderer,
        ) -> T,
    ) -> T {
        let mut ui = UserInterface::build(
            self.app.view(),
            self.app.window_size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let answer = act(&mut ui, &mut self.renderer);
        self.cache = ui.into_cache();
        answer
    }

    pub(super) fn operate(&mut self, mut operation: Box<dyn Operation>) {
        self.with_ui(|ui, renderer| {
            loop {
                ui.operate(renderer, operation.as_mut());
                match operation.finish() {
                    iced::advanced::widget::operation::Outcome::Chain(next) => operation = next,
                    _ => break,
                }
            }
        });
    }

    pub(super) fn update(&mut self, message: Message) {
        let task = {
            let _runtime = self.runtime.clone();
            let _entered = _runtime.enter();
            self.app.update(message)
        };
        self.run(task);
    }

    /// Runs a task's widget operations. What saves and loads answer is left
    /// alone, so a test lands its own.
    pub(super) fn run(&mut self, task: Task<Message>) {
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            return;
        };
        let runtime = self.runtime.clone();
        crate::test_tasks::each_ready(&runtime, &mut stream, |action| match action {
            iced_runtime::Action::Widget(operation) => self.operate(operation),
            iced_runtime::Action::Output(message @ Message::Settings(Event::Menu(_))) => {
                self.update(message);
            }
            _ => {}
        });
    }

    pub(super) fn event(&mut self, event: iced::Event) -> Status {
        self.batch(vec![event])[0]
    }

    /// Hands every event to the view as it is before the first of them, the
    /// way the runtime does with events that arrive together.
    pub(super) fn batch(&mut self, events: Vec<iced::Event>) -> Vec<Status> {
        let cursor = self.cursor;
        let (messages, statuses) = self.with_ui(|ui, renderer| {
            let mut messages = Vec::new();
            let (_, statuses) = ui.update(
                &events,
                cursor,
                renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            (messages, statuses)
        });
        // The runtime hands over what the widgets sent before the events.
        for message in messages {
            if let Message::Settings(event) = &message {
                self.sent.push(format!("{event:?}"));
            }
            self.update(message);
        }
        for (event, status) in events.into_iter().zip(&statuses) {
            if let Some(message) = crate::event_message(event, *status) {
                self.update(message);
            }
        }
        statuses
    }

    pub(super) fn key(&mut self, key: Named) -> Status {
        self.event(key_pressed(Key::Named(key), Modifiers::empty(), false))
    }

    pub(super) fn hold(&mut self, key: Named) {
        self.event(key_pressed(Key::Named(key), Modifiers::empty(), true));
    }

    pub(super) fn letter(&mut self, letter: &str, modifiers: Modifiers) -> Status {
        self.event(key_pressed(Key::Character(letter.into()), modifiers, false))
    }

    pub(super) fn click_with(&mut self, at: Point, button: Button) {
        self.cursor = Cursor::Available(at);
        self.event(iced::Event::Mouse(mouse::Event::CursorMoved {
            position: at,
        }));
        self.event(iced::Event::Mouse(mouse::Event::ButtonPressed(button)));
        self.event(iced::Event::Mouse(mouse::Event::ButtonReleased(button)));
    }

    pub(super) fn click(&mut self, at: Point) {
        self.click_with(at, Button::Left);
    }

    pub(super) fn look(&mut self) -> Vec<(Option<Id>, Rectangle, bool)> {
        let found: Found = Arc::default();
        self.operate(Box::new(Look {
            found: found.clone(),
            offsets: Vec::new(),
            entering: None,
        }));
        found.lock().unwrap().clone()
    }

    pub(super) fn bounds(&mut self, id: impl Into<Id>) -> Rectangle {
        let id = Some(id.into());
        self.look()
            .into_iter()
            .find(|(found, ..)| *found == id)
            .unwrap_or_else(|| panic!("{id:?} doesn't show"))
            .1
    }

    pub(super) fn row(&mut self, index: usize) -> Rectangle {
        self.bounds(format!("settings-choice-list-{index}"))
    }

    pub(super) fn focused(&mut self) -> Option<Id> {
        let mut focused = self.look();
        focused.retain(|(.., focused)| *focused);
        assert!(focused.len() <= 1, "{focused:?}");
        focused.pop().and_then(|(id, ..)| id)
    }

    /// Every Tab stop's id and bounds, in order.
    pub(super) fn stops(&mut self) -> Vec<(Option<Id>, Rectangle)> {
        let found: Found = Arc::default();
        self.operate(Box::new(Stops(found.clone())));
        let found = found.lock().unwrap();
        found
            .iter()
            .map(|(id, bounds, _)| (id.clone(), *bounds))
            .collect()
    }

    pub(super) fn focus(&mut self, id: impl Into<Id>) {
        let id = id.into();
        self.operate(Box::new(
            iced::advanced::widget::operation::focusable::focus::<()>(id.clone()),
        ));
        assert_eq!(self.focused(), Some(id));
    }

    pub(super) fn page(&self) -> &Page {
        self.app.settings.as_ref().expect("Settings is open")
    }

    /// The open list's highlighted label.
    pub(super) fn highlighted(&self) -> Option<&str> {
        let menu = self.page().menu.as_ref()?;
        Some(&menu.options[menu.highlight].0)
    }

    pub(super) fn motion(&self) -> Motion {
        self.page().appearance().unwrap().draft.motion
    }
}

/// Appearance, whose Motion dropdown offers three choices.
fn appearance_window(size: Size) -> (tempfile::TempDir, Window) {
    let (root, paths) = setup();
    let mut app = open_global_app(&paths);
    let _ = app.update(Message::Settings(Event::Tab(Tab::Appearance)));
    (root, Window::new(app, size))
}

pub(super) fn environment_window(text: &str, size: Size) -> (tempfile::TempDir, Paths, Window) {
    let (root, paths) = setup();
    fake_runners(&paths);
    write(&paths, text);
    let app = open_app(&paths);
    (root, paths, Window::new(app, size))
}

fn motions() -> Vec<String> {
    crate::motion::Choice::ALL
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// `element` after each of `events`, then drawn with everything over it.
fn drawn<M: Clone>(
    element: iced::Element<'_, M>,
    events: &[iced::Event],
    at: Option<Point>,
) -> Vec<u8> {
    drawn_after(element, events, at, std::time::Duration::ZERO)
}

/// `drawn`, with the pointer left there for `wait` first, which a tooltip
/// with a delay times by the real clock.
fn drawn_after<M: Clone>(
    element: iced::Element<'_, M>,
    events: &[iced::Event],
    at: Option<Point>,
    wait: std::time::Duration,
) -> Vec<u8> {
    let mut renderer = crate::layout_probe::renderer();
    let size = Size::new(400.0, 300.0);
    let cursor = at.map_or(Cursor::Unavailable, Cursor::Available);
    let mut ui = UserInterface::build(element, size, Cache::default(), &mut renderer);
    let redraw = || {
        iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ))
    };
    let moved = at.map(|position| iced::Event::Mouse(mouse::Event::CursorMoved { position }));
    for event in moved.iter().chain(events).chain([&redraw(), &redraw()]) {
        if matches!(event, iced::Event::Window(_)) {
            std::thread::sleep(wait);
        }
        let _ = ui.update(
            std::slice::from_ref(event),
            cursor,
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut Vec::new(),
        );
    }
    ui.draw(
        &mut renderer,
        &iced::Theme::Dark,
        &iced::advanced::renderer::Style {
            text_color: iced::Color::WHITE,
        },
        cursor,
    );
    renderer.screenshot(
        Size::new(size.width as u32, size.height as u32),
        1.0,
        iced::Color::TRANSPARENT,
    )
}

const LABELS: [&str; 3] = [
    "Follow the system",
    "Réduit",
    "GE-Proton10-10 office fi AVATAR",
];

fn iceds(palette: Palette) -> iced::Element<'static, Message> {
    use crate::ui::PickListStyle;
    crate::ui::pick_list(LABELS, Some(LABELS[2]), |_| {
        Message::Settings(Event::Revert)
    })
    .width(view::CONTROL_WIDTH)
    .wineo_style(palette)
    .into()
}

fn ours(open: Option<&Menu>, palette: Palette) -> iced::Element<'static, Message> {
    super::super::choice::choice(
        open,
        "test",
        LABELS,
        Some(&LABELS[2]),
        |_| Event::Revert,
        palette,
    )
}

#[test]
fn a_dropdown_looks_like_iceds_closed_and_open_in_every_kind_of_theme() {
    let over = Point::new(20.0, 10.0);
    let press = iced::Event::Mouse(mouse::Event::ButtonPressed(Button::Left));
    let options = LABELS
        .map(|label| (label.to_owned(), Event::Revert))
        .to_vec();
    for palette in [iced::theme::Mode::Dark, iced::theme::Mode::Light].map(Palette::from_mode) {
        for at in [None, Some(over)] {
            let closed = drawn(iceds(palette), &[], at);
            assert!(closed.iter().any(|byte| *byte != 0));
            assert!(drawn(ours(None, palette), &[], at) == closed, "{at:?}");
        }
        let open = drawn(iceds(palette), std::slice::from_ref(&press), Some(over));
        assert!(open != drawn(iceds(palette), &[], Some(over)), "it opened");
        for highlight in [2, 0] {
            let menu = Menu::new("test", options.clone(), Some(highlight));
            let same = drawn(ours(Some(&menu), palette), &[], Some(over)) == open;
            assert_eq!(same, highlight == 2, "only on the row iced highlights");
        }
    }
}

#[test]
fn a_dropdown_whose_name_fits_has_a_tooltip_that_draws_nothing() {
    use iced::widget::{column, space};
    let at = Point::new(60.0, 120.0);
    let palette = Palette::DARK;
    // Below some room, where a tooltip above it would draw.
    let placed = |control: iced::Element<'static, Message>| column![space().height(100), control];
    let named = |name: &str| {
        let label = name.to_owned();
        crate::zoom_control::with_tooltip_at(
            ours(None, palette),
            label,
            palette,
            iced::widget::tooltip::Position::Top,
        )
    };
    let bare = drawn(placed(ours(None, palette)).into(), &[], Some(at));
    assert!(drawn(placed(named("")).into(), &[], Some(at)) == bare);
    assert!(drawn(placed(named("A name")).into(), &[], Some(at)) != bare);
    let runner = |name: &str| {
        let runners = [RunnerChoice {
            name: name.to_owned(),
            launcher: None,
            proton: None,
        }];
        placed(super::super::runner_picker::picker(
            "test",
            None,
            &runners,
            name,
            Capabilities::LINUX,
            false,
            palette,
            Event::RunnerPicked,
        ))
    };
    // Hovering changes the control's border, so only what's above it counts.
    let above = |name: &str, at| {
        let wait = std::time::Duration::from_millis(400);
        drawn_after(runner(name).into(), &[], at, wait)[..400 * 4 * 100].to_vec()
    };
    // The name itself looks as iced's list drew it.
    use crate::ui::PickListStyle;
    for name in ["Wine office fi AVATAR", "Réduit"] {
        let iceds = crate::ui::pick_list([name], Some(name), |_| Message::Settings(Event::Revert))
            .width(view::CONTROL_WIDTH)
            .text_shaping(iced::widget::text::Shaping::Advanced)
            .wineo_style(palette);
        assert!(
            drawn(runner(name).into(), &[], None) == drawn(placed(iceds.into()).into(), &[], None),
            "{name}"
        );
    }
    let quiet = above("short", None);
    assert!(above("short", Some(at)) == quiet);
    let long = "GE-Proton-with-a-name-too-long-for-the-dropdown-to-show-whole";
    assert!(above(long, Some(at)) != quiet);
}

#[test]
fn each_opening_key_shows_the_list_on_the_current_choice_and_does_no_more_held() {
    for key in [Named::Enter, Named::Space, Named::ArrowUp, Named::ArrowDown] {
        let (_root, mut window) = appearance_window(WINDOW);
        window.update(Message::Settings(Event::Appearance(Edit::Motion(
            Motion::Reduced,
        ))));
        window.focus(MOTION_ID);
        window.hold(key);
        assert_eq!(window.highlighted(), None, "{key:?} held from before");
        let current = crate::motion::Choice(Motion::Reduced).to_string();
        assert_eq!(window.key(key), Status::Captured, "{key:?}");
        assert_eq!(window.highlighted(), Some(current.as_str()), "{key:?}");
        for _ in 0..3 {
            window.hold(key);
        }
        assert_eq!(window.highlighted(), Some(current.as_str()), "{key:?} held");
        assert_eq!(window.motion(), Motion::Reduced);
        // A press of its own moves on, and then holding it repeats.
        window.key(Named::Home);
        window.key(Named::ArrowDown);
        window.hold(Named::ArrowDown);
        assert_eq!(window.highlighted(), Some(motions()[2].as_str()));
    }
}

#[test]
fn keys_move_the_highlight_and_only_enter_or_space_picks() {
    let (_root, mut window) = appearance_window(WINDOW);
    let labels = motions();
    window.focus(MOTION_ID);
    let before = window.motion();
    window.key(Named::Enter);
    let mut moves = |key: Named, expected: usize| {
        assert_eq!(window.key(key), Status::Captured);
        assert_eq!(
            window.highlighted(),
            Some(labels[expected].as_str()),
            "{key:?}"
        );
    };
    moves(Named::Home, 0);
    moves(Named::ArrowDown, 1);
    moves(Named::End, 2);
    moves(Named::ArrowDown, 0);
    moves(Named::ArrowUp, 2);
    assert_eq!(window.motion(), before, "moving picks nothing");
    window.key(Named::Escape);
    assert_eq!(window.highlighted(), None);
    assert_eq!(window.motion(), before);
    assert_eq!(window.focused(), Some(Id::new(MOTION_ID)));
    assert!(!window.page().is_dirty());

    for (key, index) in [(Named::Enter, 1), (Named::Space, 2)] {
        window.key(Named::Enter);
        window.key(Named::Home);
        for _ in 0..index {
            window.key(Named::ArrowDown);
        }
        window.key(key);
        assert_eq!(window.highlighted(), None);
        assert_eq!(window.motion(), crate::motion::Choice::ALL[index].0);
        assert_eq!(window.focused(), Some(Id::new(MOTION_ID)));
        window.hold(key);
        assert_eq!(window.highlighted(), None, "held, it doesn't open again");
    }
}

#[test]
fn a_letter_goes_to_the_next_choice_starting_with_it_but_a_shortcut_doesnt() {
    let event = || Event::Appearance(Edit::KeepTheme);
    let options = ["alpha", "Beta", "bravo", "Émile"]
        .map(|label| (label.to_owned(), event()))
        .to_vec();
    let (_root, mut window) = appearance_window(WINDOW);
    window.update(Message::Settings(Event::Menu(MenuEvent::Open(Menu::new(
        MOTION_ID, options, None,
    )))));
    let none = Modifiers::empty();
    for (letter, expected) in [
        ("b", "Beta"),
        ("B", "bravo"),
        ("b", "Beta"),
        ("é", "Émile"),
        ("z", "Émile"),
        ("a", "alpha"),
    ] {
        assert_eq!(window.letter(letter, none), Status::Captured);
        assert_eq!(window.highlighted(), Some(expected), "{letter}");
    }
    window.letter("b", Modifiers::CTRL);
    window.letter("b", Modifiers::ALT);
    assert_eq!(window.highlighted(), Some("alpha"));
}

#[test]
fn control_s_with_a_list_open_saves_and_closes_it() {
    let (_root, mut window) = appearance_window(WINDOW);
    window.focus(MOTION_ID);
    window.key(Named::Enter);
    window.letter("s", Modifiers::COMMAND);
    assert!(window.highlighted().is_some(), "nothing to save");
    window.update(Message::Settings(Event::Appearance(Edit::InterfaceSize(
        110,
    ))));
    window.letter("s", Modifiers::COMMAND);
    assert!(window.page().saving);
    assert_eq!(window.highlighted(), None);
}

#[test]
fn tab_closes_the_list_and_moves_on_once_from_its_control() {
    let before = Id::new("appearance-language");
    // The page's last stop, so Tab leaves the page's controls.
    for (shift, control, expected) in [
        (true, MOTION_ID, Some(before)),
        (false, MOTION_ID, None),
        (false, "appearance-size", Some(Id::new(FONT_ID))),
    ] {
        for by_mouse in [false, true] {
            let (_root, mut window) = appearance_window(WINDOW);
            show(&mut window, control);
            if by_mouse {
                let at = window.bounds(control).center();
                window.click(at);
                assert_eq!(window.focused(), None);
            } else {
                window.key(Named::Enter);
            }
            assert!(window.highlighted().is_some());
            let modifiers = if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            };
            window.event(key_pressed(Key::Named(Named::Tab), modifiers, false));
            assert_eq!(window.highlighted(), None);
            assert_eq!(window.focused(), expected, "{control} mouse {by_mouse}");
        }
    }
}

/// Scrolls `id` into view, which leaves it focused.
fn show(window: &mut Window, id: &'static str) {
    window.focus(id);
    window.run(reveal_page());
}

#[test]
fn the_mouse_opens_points_picks_and_leaves_no_ring() {
    let (_root, mut window) = appearance_window(WINDOW);
    show(&mut window, MOTION_ID);
    let control = window.bounds(MOTION_ID).center();
    // Opened from the keyboard first, then with the mouse.
    for by_mouse in [false, true] {
        for index in [2, 1] {
            if by_mouse {
                window.click(control);
            } else {
                window.focus(MOTION_ID);
                window.key(Named::Enter);
            }
            assert!(window.highlighted().is_some());
            let row = window.row(index).center();
            window.cursor = Cursor::Available(row);
            window.event(iced::Event::Mouse(mouse::Event::CursorMoved {
                position: row,
            }));
            assert_eq!(window.highlighted(), Some(motions()[index].as_str()));
            window.click(row);
            assert_eq!(window.highlighted(), None);
            assert_eq!(window.motion(), crate::motion::Choice::ALL[index].0);
            assert_eq!(window.focused(), None, "by mouse {by_mouse}");
        }
        // The control again, and a press elsewhere, only close it.
        for at in [control, Point::new(1190.0, 300.0)] {
            if by_mouse {
                window.click(control);
            } else {
                window.focus(MOTION_ID);
                window.key(Named::Enter);
            }
            assert!(window.highlighted().is_some());
            window.click(at);
            assert_eq!(window.highlighted(), None);
            assert_eq!(window.focused(), None, "by mouse {by_mouse}");
        }
    }
    // Finished with the keyboard, the control takes focus back.
    window.click(control);
    window.key(Named::Enter);
    assert_eq!(window.focused(), Some(Id::new(MOTION_ID)));
}

#[test]
fn a_click_outside_the_list_only_closes_it() {
    let (_root, mut window) = appearance_window(WINDOW);
    window.update(Message::Settings(Event::Appearance(Edit::InterfaceSize(
        110,
    ))));
    show(&mut window, MOTION_ID);
    let motion = window.bounds(MOTION_ID).center();
    let revert = window.bounds(tr!("pages-revert")).center();
    window.click(motion);
    assert!(window.highlighted().is_some());
    window.click(revert);
    assert_eq!(window.highlighted(), None);
    assert!(window.page().is_dirty(), "the draft is kept");
    window.click(revert);
    assert!(!window.page().is_dirty(), "the next click reverts");
}

fn pressed(key: Named) -> iced::Event {
    key_pressed(Key::Named(key), Modifiers::empty(), false)
}

#[test]
fn a_key_after_one_that_closes_the_list_in_the_same_batch_isnt_the_lists() {
    // Each second key would pick a choice other than the current one.
    for (keys, focused) in [
        ([Named::End, Named::Tab, Named::Enter], FONT_ID),
        ([Named::End, Named::Escape, Named::Enter], SIZE_ID),
    ] {
        let (_root, mut window) = appearance_window(WINDOW);
        window.focus(SIZE_ID);
        window.key(Named::Enter);
        let statuses = window.batch(keys.map(pressed).to_vec());
        assert_eq!(statuses[2], Status::Ignored, "{keys:?}");
        assert_eq!(window.highlighted(), None);
        assert!(!window.page().is_dirty(), "{keys:?}");
        assert_eq!(window.focused(), Some(Id::new(focused)), "{keys:?}");
    }
    // The second Enter finds the list closed, and the page has it.
    let (_root, mut window) = appearance_window(WINDOW);
    for id in [MOTION_ID, FONT_ID] {
        window.focus(id);
        window.key(Named::Enter);
        assert_eq!(
            window.batch(vec![pressed(Named::Enter), pressed(Named::Enter)]),
            [Status::Captured, Status::Ignored]
        );
        assert!(!window.page().any_menu_open());
        // And the next list takes keys again.
        window.key(Named::Enter);
        assert_eq!(window.key(Named::ArrowDown), Status::Captured);
        window.key(Named::Escape);
        assert!(!window.page().any_menu_open());
    }
}

#[test]
fn enter_with_no_font_found_leaves_the_list_taking_keys() {
    let (_root, mut window) = appearance_window(WINDOW);
    window.focus(FONT_ID);
    window.key(Named::Enter);
    window.update(Message::Settings(Event::Appearance(Edit::FontQuery(
        "no such family".to_owned(),
    ))));
    window.key(Named::Enter);
    assert!(window.page().font_open());
    assert_eq!(window.key(Named::ArrowDown), Status::Captured);
}

#[test]
fn a_press_queued_behind_a_tab_change_opens_nothing() {
    for id in [MOTION_ID, FONT_ID] {
        let (_root, mut window) = appearance_window(WINDOW);
        show(&mut window, id);
        window.cursor = Cursor::Available(window.bounds(id).center());
        window.focus(Tab::General.id());
        window.batch(vec![
            pressed(Named::Enter),
            iced::Event::Mouse(mouse::Event::ButtonPressed(Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        ]);
        assert_eq!(window.page().tab, Tab::General);
        assert!(!window.page().navigation_blocked(), "{id}");
    }
}

#[test]
fn font_stays_closed_behind_the_leave_prompt() {
    let (_root, mut window) = appearance_window(WINDOW);
    window.app.settings.as_mut().unwrap().leave_prompt = true;
    window.update(Message::Settings(Event::Appearance(Edit::FontOpen)));
    assert!(!window.page().font_open());
}

#[test]
fn a_key_held_since_before_the_list_opened_never_acts_on_it() {
    let (_root, mut window) = appearance_window(WINDOW);
    for id in [MOTION_ID, FONT_ID] {
        window.focus(id);
        window.key(Named::Enter);
        window.key(Named::ArrowDown);
        window.hold(Named::Enter);
        assert!(window.page().any_menu_open(), "{id}");
        assert!(!window.page().is_dirty(), "{id}");
        window.key(Named::Escape);
    }
}

#[test]
fn a_space_that_arrives_as_text_opens_and_picks() {
    let (_root, mut window) = appearance_window(WINDOW);
    let none = Modifiers::empty();
    window.focus(MOTION_ID);
    window.letter(" ", none);
    window.key(Named::End);
    window.letter(" ", none);
    assert_eq!(window.highlighted(), None);
    assert_eq!(window.motion(), crate::motion::Choice::ALL[2].0);
    window.focus(FONT_ID);
    window.letter(" ", none);
    assert!(window.page().font_open());
}

#[test]
fn control_and_the_wheel_over_a_closed_dropdown_change_nothing() {
    let (_root, mut window) = appearance_window(WINDOW);
    show(&mut window, MOTION_ID);
    window.cursor = Cursor::Available(window.bounds(MOTION_ID).center());
    window.event(iced::Event::Keyboard(keyboard::Event::ModifiersChanged(
        Modifiers::COMMAND,
    )));
    for y in [-1.0, 1.0] {
        window.event(iced::Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y },
        }));
    }
    assert_eq!(window.highlighted(), None);
    assert!(!window.page().is_dirty());
}

#[test]
fn a_saved_choice_that_isnt_offered_stays_until_another_is_picked() {
    let (_root, paths) = setup();
    write_global(&paths, "schema_version = 1\n[defaults]\narch = \"win32\"\n");
    let mut app = App::boot(paths.clone()).0;
    app.capabilities = Capabilities::MACOS;
    open_global_loaded(&mut app);
    app.settings.as_mut().unwrap().advanced_settings = true;
    let mut window = Window::new(app, WINDOW);
    window.update(Message::Settings(Event::Tab(Tab::Advanced)));
    let arch = |window: &Window| global_editor(window.page()).form.draft.arch;
    assert_eq!(arch(&window), Arch::Win32);
    window.focus(view::DEFAULT_ARCH_ID);
    for leave in [Named::Escape, Named::Tab] {
        window.focus(view::DEFAULT_ARCH_ID);
        window.key(Named::Enter);
        assert_eq!(window.highlighted(), Some("win64"));
        window.key(leave);
        assert_eq!(arch(&window), Arch::Win32);
        assert!(!window.page().is_dirty());
    }
    window.focus(view::DEFAULT_ARCH_ID);
    window.key(Named::Enter);
    window.key(Named::Enter);
    assert_eq!(arch(&window), Arch::Win64);
}

#[test]
fn the_mouses_back_button_only_closes_the_list_wherever_the_pointer_is() {
    for dirty in [false, true] {
        for inside in [false, true] {
            let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
            if dirty {
                window.update(Message::Settings(Event::Switch(Switch::Wayland, true)));
            }
            window.focus(view::RUNNER_ID);
            window.key(Named::Enter);
            let at = if inside {
                window.row(0).center()
            } else {
                Point::new(1190.0, 300.0)
            };
            window.click_with(at, Button::Back);
            assert_eq!(window.highlighted(), None);
            assert!(!window.page().leave_prompt);
            assert_eq!(window.focused(), None);
            // The next one leaves, or asks to.
            window.click_with(at, Button::Back);
            assert_eq!(window.app.settings.is_some(), dirty);
        }
    }
}

#[test]
fn a_held_escape_closes_the_list_and_stays_on_the_page() {
    let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
    window.focus(view::RUNNER_ID);
    window.key(Named::Enter);
    window.key(Named::Escape);
    window.hold(Named::Escape);
    assert_eq!(window.highlighted(), None);
    assert_eq!(window.focused(), Some(Id::new(view::RUNNER_ID)));
    window.key(Named::Escape);
    assert!(window.app.settings.is_none(), "a press of its own leaves");
}

#[test]
fn font_opens_and_closes_from_the_keyboard_and_the_mouse_like_the_others() {
    let (_root, mut window) = appearance_window(WINDOW);
    let open = |window: &Window| window.page().font_open();
    let query = |window: &Window| {
        let form = window.page().appearance().unwrap();
        form.font_picker.as_ref().unwrap().query.clone()
    };
    for key in [Named::Enter, Named::Space, Named::ArrowUp, Named::ArrowDown] {
        window.focus(FONT_ID);
        window.key(key);
        assert!(open(&window), "{key:?}");
        assert_eq!(window.focused(), Some(Id::new(FONT_SEARCH_ID)));
        window.hold(key);
        assert!(open(&window), "{key:?} held");
        assert_eq!(query(&window), "", "{key:?} held");
        window.key(Named::Space);
        assert_eq!(query(&window), " ", "Space types");
        window.key(Named::Escape);
        assert!(!open(&window));
        assert_eq!(window.focused(), Some(Id::new(FONT_ID)));
    }
    window.key(Named::Enter);
    window.key(Named::Enter);
    assert!(!open(&window));
    assert_eq!(window.focused(), Some(Id::new(FONT_ID)), "after a pick");

    show(&mut window, FONT_ID);
    let control = window.bounds(FONT_ID).center();
    for at in [control, Point::new(1190.0, 300.0)] {
        window.focus(FONT_ID);
        window.key(Named::Enter);
        window.click(at);
        assert!(!open(&window));
        assert_eq!(window.focused(), None);
    }
    // A click on a family.
    window.focus(FONT_ID);
    window.key(Named::Enter);
    let row = window
        .bounds(appearance::font_row_id(&appearance::built_in_label()))
        .center();
    window.click(row);
    assert!(!open(&window));
    assert_eq!(window.focused(), None);

    for at in [row, Point::new(1190.0, 300.0)] {
        window.focus(FONT_ID);
        window.key(Named::Enter);
        window.click_with(at, Button::Back);
        assert!(!open(&window), "Back at {at:?}");
        assert!(window.app.settings.is_some());
        assert_eq!(window.focused(), None);
    }
}

#[test]
fn only_one_list_is_open() {
    let (_root, mut window) = appearance_window(WINDOW);
    window.update(Message::Settings(Event::Appearance(Edit::FontOpen)));
    let menu = Menu::new(MOTION_ID, Vec::new(), None);
    window.update(Message::Settings(Event::Menu(MenuEvent::Open(menu))));
    assert!(!window.page().font_open() && window.page().menu.is_some());
    window.update(Message::Settings(Event::Appearance(Edit::FontOpen)));
    assert!(window.page().font_open() && window.page().menu.is_none());
}

#[test]
fn picking_a_runner_keeps_focus_as_the_page_changes_around_it() {
    let long = "GE-Proton-with-a-name-too-long-for-the-dropdown-to-show-whole";
    let (_root, paths) = setup();
    fake_runners(&paths);
    let runners = GlobalConfig::default().runner_root(&paths).unwrap();
    for program in ["wine", "wineserver"] {
        executable(&runners.join(long).join("files/bin").join(program));
    }
    executable(&runners.join(long).join("proton"));
    fs::write(runners.join(long).join("version"), format!("1 {long}\n")).unwrap();
    write(&paths, &GAME.replace("\"missing\"", "\"GE-Proton9-20\""));
    let mut window = Window::new(open_app(&paths), WINDOW);
    let runner = |window: &Window| editor(window.page()).form.draft.runner.clone();
    window.focus(view::RUNNER_ID);
    // To the long name, which adds the tooltip, and back.
    for wanted in [long, "GE-Proton9-20"] {
        window.key(Named::Enter);
        let menu = window.page().menu.as_ref().unwrap();
        let index = menu
            .options
            .iter()
            .position(
                |(_, event)| matches!(event, Event::RunnerPicked(choice) if choice.name == wanted),
            )
            .unwrap();
        window.key(Named::Home);
        for _ in 0..index {
            window.key(Named::ArrowDown);
        }
        window.key(Named::Enter);
        assert_eq!(runner(&window).as_deref(), Some(wanted));
        assert_eq!(window.focused(), Some(Id::new(view::RUNNER_ID)));
        // And with no help from the pick, as after a reload.
        window.update(Message::Settings(Event::Revert));
        assert_eq!(window.focused(), Some(Id::new(view::RUNNER_ID)));
        window.update(Message::Settings(Event::RunnerPicked(RunnerChoice {
            name: wanted.to_owned(),
            launcher: None,
            proton: Some(true),
        })));
        assert_eq!(window.focused(), Some(Id::new(view::RUNNER_ID)));
    }
}

#[test]
fn a_sidebar_shortcut_waits_while_a_list_is_open() {
    let (_root, mut window) = appearance_window(WINDOW);
    window.focus(MOTION_ID);
    window.key(Named::Enter);
    window.letter("2", Modifiers::COMMAND);
    assert!(window.highlighted().is_some());
    assert_eq!(window.app.section, crate::sidebar::Section::Library);
    window.key(Named::Escape);
    window.letter("2", Modifiers::COMMAND);
    assert_eq!(window.app.section, crate::sidebar::Section::Trash);
}

/// The Motion list opened and then closed by `close`.
fn closed_by(close: impl FnOnce(&mut Window)) {
    let (_root, mut window) = appearance_window(WINDOW);
    window.update(Message::Settings(Event::Appearance(Edit::InterfaceSize(
        110,
    ))));
    window.focus(MOTION_ID);
    window.key(Named::Enter);
    assert!(window.page().navigation_blocked());
    close(&mut window);
    assert!(window.page().menu.is_none());
}

#[test]
fn what_replaces_the_page_under_a_list_closes_it() {
    for event in [Event::Save, Event::Revert, Event::Tab(Tab::General)] {
        let name = format!("{event:?}");
        closed_by(|window| {
            window.update(Message::Settings(event));
            assert_eq!(window.focused(), None, "{name}");
        });
    }
    closed_by(|window| {
        window.update(Message::Settings(Event::Back));
        assert!(window.page().leave_prompt);
    });
}

#[test]
fn a_reload_closes_the_list_at_both_ends() {
    let (_root, paths, mut window) = environment_window(GAME, WINDOW);
    let open = |window: &mut Window| {
        window.focus(view::RUNNER_ID);
        window.key(Named::Enter);
        assert!(window.highlighted().is_some());
    };
    open(&mut window);
    write(&paths, &GAME.replace("gamemode = false", "gamemode = true"));
    let page = window.app.settings.as_mut().unwrap();
    let (sequence, generation) = (start_check(page), page.generation);
    let texts = Texts::read(&paths, "game");
    window.update(Message::Settings(Event::Checked(
        generation, sequence, texts,
    )));
    assert!(window.page().loading());
    assert_eq!(window.highlighted(), None);
    open(&mut window);
    window.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot(&paths, "game"),
    )));
    assert!(!window.page().loading());
    assert_eq!(window.highlighted(), None);
    window.key(Named::Escape);
    assert!(window.app.settings.is_none(), "Escape leaves again");
}

#[test]
fn a_closed_dropdown_keeps_focus_through_a_reload_that_changes_the_page() {
    // Another window stops following the system, which leaves one theme list.
    let (_root, mut window) = appearance_window(WINDOW);
    let paths = window.app.paths.clone();
    window.focus(MOTION_ID);
    let file = paths.library_file();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "[appearance]\nfollow_system = false\n").unwrap();
    let page = window.app.settings.as_mut().unwrap();
    let (sequence, generation) = (start_check(page), page.generation);
    window.update(Message::Settings(Event::Checked(
        generation,
        sequence,
        Texts::read_global(&paths),
    )));
    window.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot_global(&paths),
    )));
    let form = window.page().appearance().unwrap();
    assert!(!form.draft.follow_system);
    assert_eq!(window.focused(), Some(Id::new(MOTION_ID)));
}

const CARDS: &str =
    "\n[targets.game]\nexe = \"/bin/game\"\ndefault = true\n[targets.game.gamescope]\nwidth = 5\n";

#[test]
fn a_target_cards_dropdowns_are_its_own_and_keep_focus_as_rows_come_and_go() {
    let two = format!(
        "{GAME}{CARDS}{}",
        CARDS
            .replace("targets.game", "targets.other")
            .replace("default = true\n", "")
    );
    let (_root, paths, mut window) = environment_window(&two, Size::new(1200.0, 3000.0));
    for target in ["game", "other"] {
        window.update(Message::Settings(Event::Card(target.to_owned(), true)));
    }
    window.update(Message::Settings(Event::Gamescope(true)));
    let filter = "settings-target-game-gamescope-filter";
    window.focus(filter);
    window.key(Named::ArrowDown);
    // One popup, under this card's control and no other's.
    let list = window.bounds("settings-choice-list");
    let control = window.bounds(filter);
    assert!((list.y - control.y - control.height).abs() < 0.01);
    window.key(Named::End);
    window.key(Named::Enter);
    let draft = &editor(window.page()).form.draft;
    let picked = |fields: &form::GamescopeFields| fields.choice(form::Field::Filter).0;
    assert!(picked(editor(window.page()).form.target_fields("game").unwrap()).is_some());
    assert!(picked(editor(window.page()).form.target_fields("other").unwrap()).is_none());
    assert!(picked(&draft.fields).is_none());
    assert_eq!(window.focused(), Some(Id::new(filter)));
    window.update(Message::Settings(Event::Revert));

    // Another window removes the second target, and Default goes with it.
    window.focus(filter);
    write(&paths, &format!("{GAME}{CARDS}"));
    let page = window.app.settings.as_mut().unwrap();
    let (sequence, generation) = (start_check(page), page.generation);
    window.update(Message::Settings(Event::Checked(
        generation,
        sequence,
        Texts::read(&paths, "game"),
    )));
    window.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot(&paths, "game"),
    )));
    assert_eq!(editor(window.page()).form.draft.targets.len(), 1);
    window.update(Message::Settings(Event::Card("game".to_owned(), true)));
    assert_eq!(window.focused(), Some(Id::new(filter)));
}

#[test]
fn a_list_taller_than_the_window_stays_in_it_and_follows_the_highlight() {
    let options: Vec<_> = (0..40)
        .map(|index| (format!("Choice {index}"), Event::Revert))
        .collect();
    let (_root, mut window) = appearance_window(Size::new(900.0, 420.0));
    // The page's last control, near the bottom, so the list opens upward.
    show(&mut window, MOTION_ID);
    window.update(Message::Settings(Event::Menu(MenuEvent::Open(Menu::new(
        MOTION_ID,
        options,
        Some(30),
    )))));
    let control = window.bounds(MOTION_ID);
    let list = window.bounds("settings-choice-list");
    assert!(list.y >= 0.0 && list.height > 100.0);
    assert!((list.y + list.height - control.y).abs() < 0.01, "{list:?}");
    // A pointer resting on the list doesn't take the highlight as it scrolls.
    window.cursor = Cursor::Available(list.center());
    let shows = |window: &mut Window, index: usize| {
        let row = window.row(index);
        assert!(
            crate::layout_probe::within(row, list.expand(1.0)),
            "{index}: {row:?} in {list:?}"
        );
        assert_eq!(
            window.highlighted(),
            Some(format!("Choice {index}").as_str())
        );
    };
    shows(&mut window, 30);
    for (key, index) in [
        (Named::Home, 0),
        (Named::End, 39),
        (Named::ArrowUp, 38),
        (Named::Home, 0),
        (Named::ArrowUp, 39),
    ] {
        window.key(key);
        window.event(iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        )));
        shows(&mut window, index);
    }
}

#[test]
fn tab_shows_each_control_it_lands_on_with_its_ring() {
    let (_root, paths) = setup();
    let mut app = open_global_app(&paths);
    let _ = app.update(Message::Settings(Event::Tab(Tab::Appearance)));
    let _ = show_advanced(app.settings.as_mut().unwrap(), &paths);
    let mut window = Window::new(app, Size::new(900.0, 420.0));
    for tab in [Tab::General, Tab::Appearance, Tab::Advanced] {
        window.update(Message::Settings(Event::Tab(tab)));
        let viewport = window.bounds(view::SCROLL_ID);
        for shift in [false, true] {
            let modifiers = if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            };
            let mut seen = 0;
            loop {
                window.event(key_pressed(Key::Named(Named::Tab), modifiers, false));
                let Some((id, bounds, _)) = window.look().into_iter().find(|found| found.2) else {
                    break;
                };
                seen += 1;
                // The tab bar is above what scrolls.
                if Tab::ALL.iter().any(|tab| id == Some(Id::new(tab.id()))) {
                    continue;
                }
                assert!(
                    crate::layout_probe::within(bounds.expand(2.0), viewport.expand(0.5)),
                    "{tab:?} {seen}: {bounds:?} in {viewport:?}"
                );
            }
            assert!(seen > Tab::ALL.len(), "{tab:?}: {seen}");
        }
    }
}

#[test]
fn show_advanced_settings_scrolls_to_prefix() {
    let (_root, _paths, mut window) = environment_window(GAME, Size::new(900.0, 420.0));
    window.focus(view::SHOW_ADVANCED_ID);
    window.key(Named::Enter);
    assert_eq!(window.focused(), Some(Id::new(view::PREFIX_ID)));
    let viewport = window.bounds(view::SCROLL_ID);
    let prefix = window.bounds(view::PREFIX_ID);
    assert!(
        crate::layout_probe::within(prefix.expand(2.0), viewport),
        "{prefix:?} in {viewport:?}"
    );
}

/// Something running, which quitting asks about first.
pub(super) fn busy(app: &mut App) {
    app.operation = Some(crate::tests::installing_start("game", false));
}

#[test]
fn the_quit_prompt_takes_the_keys_from_a_dropdown_open_or_closed() {
    for open in [false, true] {
        for id in [MOTION_ID, FONT_ID] {
            let (_root, mut window) = appearance_window(WINDOW);
            busy(&mut window.app);
            window.focus(id);
            if open {
                window.key(Named::Enter);
                assert!(window.page().any_menu_open());
            }
            let close = window.app.window_event(iced::window::Event::CloseRequested);
            window.update(close);
            assert!(window.app.close_prompt);
            assert!(!window.page().any_menu_open(), "{id} open {open}");
            assert_eq!(window.focused(), None, "{id} open {open}");
            for key in [Named::Enter, Named::Space, Named::ArrowDown] {
                window.key(key);
                assert!(!window.page().any_menu_open(), "{key:?}");
            }
            window.key(Named::Escape);
            assert!(!window.app.close_prompt);
        }
    }
}

#[test]
fn the_quit_prompt_takes_the_keys_from_a_button_and_a_field() {
    let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
    busy(&mut window.app);
    window.focus(view::SHOW_ADVANCED_ID);
    let close = window.app.window_event(iced::window::Event::CloseRequested);
    window.update(close.clone());
    assert_eq!(window.focused(), None);
    window.key(Named::Enter);
    assert!(!window.page().advanced_settings);
    window.key(Named::Escape);
    window.focus(view::SHOW_ADVANCED_ID);
    window.key(Named::Enter);
    window.focus(view::PREFIX_ID);
    window.update(close);
    window.letter("x", Modifiers::empty());
    assert!(!window.page().is_dirty());
}

#[test]
fn the_quit_prompt_leaves_focus_alone_outside_settings() {
    let (_root, paths) = setup();
    let mut window = Window::new(App::boot(paths).0, WINDOW);
    busy(&mut window.app);
    window.focus(crate::SEARCH_ID);
    let close = window.app.window_event(iced::window::Event::CloseRequested);
    window.update(close);
    assert!(window.app.close_prompt);
    window.update(Message::KeepWorking);
    assert!(!window.app.close_prompt);
    assert_eq!(window.focused(), Some(Id::new(crate::SEARCH_ID)));
}

/// Plain widgets Settings may only build in the file that gives them keys,
/// so one added later can't be a control Tab passes by. Text naming one in
/// a comment is fine.
const OWNED: [(&str, &[&str]); 4] = [
    (
        "press.rs",
        &[
            "button(",
            "Button::new",
            "accent_control(",
            "accent_base(",
            "mouse_area",
        ],
    ),
    (
        "choice.rs",
        &["pick_list", "PickList", "combo_box", "ComboBox"],
    ),
    ("switch.rs", &["toggler", "Toggler", "checkbox", "Checkbox"]),
    // No file here builds these its own way: each goes through `tab_field`.
    (FIELDS, &["text_input(", "TextInput", "text_editor("]),
];

const FIELDS: &str = "a text field";

/// How many of a kind each file builds itself. Buttons are the older ones,
/// which a click rings too, Font's, which its dropdown gives keys, and a
/// target card's header, which `press` wraps. Text fields all go through
/// `tab_field` but Font's search, which is never locked.
const WRAPPED: [(&str, &str, usize); 9] = [
    ("press.rs", "view.rs", 4),
    ("press.rs", "tabs.rs", 1),
    ("press.rs", "theme_colors.rs", 3),
    ("press.rs", "appearance.rs", 2),
    (FIELDS, "view.rs", 9),
    (FIELDS, "emulator.rs", 1),
    (FIELDS, "theme_colors.rs", 2),
    (FIELDS, "appearance.rs", 1),
    (FIELDS, "steam_number.rs", 1),
];

#[test]
fn settings_builds_its_controls_only_through_their_helpers() {
    fn sources(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap();
            if name == "tests" {
                continue;
            } else if path.is_dir() {
                sources(&path, found);
            } else {
                found.push(path);
            }
        }
    }
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/settings"),
        &mut files,
    );
    let mut owners = [0; OWNED.len()];
    let mut wrapped = [0; WRAPPED.len()];
    let mut problems = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        for ((owner, names), built) in OWNED.into_iter().zip(&mut owners) {
            let owns = file.file_name().unwrap() == owner;
            for (number, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap();
                // A method, like a pad binding's `.button(`, isn't a widget.
                let builds = |name: &&str| {
                    code.match_indices(*name).any(|(at, _)| {
                        !code[..at]
                            .trim_end_matches(|letter: char| {
                                letter.is_alphanumeric() || letter == '_'
                            })
                            .ends_with('.')
                    })
                };
                if !names.iter().any(builds) {
                    continue;
                }
                let name = file.file_name().unwrap();
                if owns {
                    *built += 1;
                } else if let Some(index) = WRAPPED
                    .iter()
                    .position(|(kind, file, _)| owner == *kind && name == *file)
                {
                    wrapped[index] += 1;
                } else {
                    problems.push(format!("{}:{}: {line}", file.display(), number + 1));
                }
            }
        }
    }
    // Text fields have no file of their own.
    let (fields, owners) = owners.split_last().unwrap();
    assert_eq!(*fields, 0);
    assert!(owners.iter().all(|built| *built > 0), "{owners:?}");
    assert_eq!(wrapped, WRAPPED.map(|(.., count)| count), "{WRAPPED:?}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
