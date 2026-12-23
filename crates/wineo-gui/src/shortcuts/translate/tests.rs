use iced::advanced::clipboard::{self, Kind};
use iced::advanced::widget::Operation;
use iced::keyboard::{Key, key::Named};
use iced::mouse::{Button, Cursor};
use iced::widget::Id;
use iced::{Length, Point, Task};
use iced_runtime::user_interface::{Cache, UserInterface};

use super::*;
use crate::modifiers::tests::pretend;
use crate::more_menu::tests::{library, library_with};
use crate::{App, Message, SEARCH_ID};

#[derive(Default)]
struct Pasteboard(Option<String>);

impl clipboard::Clipboard for Pasteboard {
    fn read(&self, _kind: Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _kind: Kind, contents: String) {
        self.0 = Some(contents);
    }
}

/// The window as iced runs it: overlays hear an event first, then the page
/// unless they took it, then the app with whether either did.
pub(crate) struct Desk {
    cache: Cache,
    renderer: iced::Renderer,
    clipboard: Pasteboard,
}

impl Desk {
    pub(crate) fn new(app: &mut App) -> Self {
        let mut desk = Self {
            cache: Cache::new(),
            renderer: crate::layout_probe::renderer(),
            clipboard: Pasteboard::default(),
        };
        // The toolbar reports what fits it.
        let _ = desk.send(app, crate::more_menu::tests::redraw(), Cursor::Unavailable);
        desk
    }

    fn with<T>(
        &mut self,
        app: &App,
        run: impl FnOnce(
            &mut UserInterface<'_, Message, iced::Theme, iced::Renderer>,
            &mut iced::Renderer,
            &mut Pasteboard,
        ) -> T,
    ) -> T {
        let mut ui = UserInterface::build(
            app.view(),
            app.window_size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let ran = run(&mut ui, &mut self.renderer, &mut self.clipboard);
        self.cache = ui.into_cache();
        ran
    }

    pub(crate) fn operate(&mut self, app: &App, mut operation: Box<dyn Operation>) {
        self.with(app, |ui, renderer, _| {
            loop {
                ui.operate(renderer, operation.as_mut());
                match operation.finish() {
                    iced::advanced::widget::operation::Outcome::Chain(next) => operation = next,
                    _ => break,
                }
            }
        });
    }

    fn run(&mut self, app: &mut App, task: Task<Message>) {
        let mut messages = Vec::new();
        crate::test_tasks::each_action(task, |action| match action {
            iced_runtime::Action::Output(message) => messages.push(message),
            iced_runtime::Action::Widget(operation) => self.operate(app, operation),
            _ => {}
        });
        for message in messages {
            let task = app.update(message);
            self.run(app, task);
        }
    }

    /// Delivers `event`, and returns what the widgets published.
    pub(crate) fn send(&mut self, app: &mut App, event: Event, cursor: Cursor) -> Vec<Message> {
        let mut messages = Vec::new();
        let status = self.with(app, |ui, renderer, clipboard| {
            ui.update(
                std::slice::from_ref(&event),
                cursor,
                renderer,
                clipboard,
                &mut messages,
            )
            .1[0]
        });
        let published = messages.clone();
        messages.extend(crate::event_message(event, status));
        for message in messages {
            let task = app.update(message);
            self.run(app, task);
        }
        published
    }

    pub(crate) fn hold(&mut self, app: &mut App, held: Modifiers) {
        let event = Event::Keyboard(keyboard::Event::ModifiersChanged(held));
        let _ = self.send(app, event, Cursor::Unavailable);
    }

    /// A letter with Cmd held, with the text macOS sends along with it.
    pub(crate) fn cmd(&mut self, app: &mut App, letter: &str) {
        self.hold(app, Modifiers::LOGO);
        self.letter(app, letter, Modifiers::LOGO);
        self.hold(app, Modifiers::empty());
    }

    pub(crate) fn letter(&mut self, app: &mut App, letter: &str, held: Modifiers) {
        let event = pressed(Key::Character(letter.into()), held, Some(letter));
        let _ = self.send(app, event, Cursor::Unavailable);
    }

    pub(crate) fn focus(&mut self, app: &App, id: &'static str) {
        self.operate(
            app,
            Box::new(iced::advanced::widget::operation::focusable::focus(
                Id::new(id),
            )),
        );
    }

    /// The text and bounds of each text field on the page.
    pub(crate) fn fields(&mut self, app: &App) -> Vec<(String, Rectangle)> {
        self.found(app).0
    }

    /// Where the page shows `label`.
    fn label(&mut self, app: &App, label: &str) -> Point {
        let texts = self.found(app).1;
        texts
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("no {label:?} in {texts:?}"))
            .1
            .center()
    }

    #[allow(clippy::type_complexity)]
    fn found(&mut self, app: &App) -> (Vec<(String, Rectangle)>, Vec<(String, Rectangle)>) {
        use std::sync::{Arc, Mutex};
        #[derive(Default, Clone)]
        struct Found(Arc<Mutex<(Vec<(String, Rectangle)>, Vec<(String, Rectangle)>)>>);
        impl Operation for Found {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn text_input(
                &mut self,
                _id: Option<&Id>,
                bounds: Rectangle,
                state: &mut dyn iced::advanced::widget::operation::TextInput,
            ) {
                let mut found = self.0.lock().unwrap();
                found.0.push((state.text().to_owned(), bounds));
            }

            fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
                self.0.lock().unwrap().1.push((text.to_owned(), bounds));
            }
        }
        let found = Found::default();
        self.operate(app, Box::new(found.clone()));
        let found = found.0.lock().unwrap();
        found.clone()
    }
}

fn pressed(key: Key, modifiers: Modifiers, text: Option<&str>) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

fn mouse_event(event: mouse::Event) -> Event {
    Event::Mouse(event)
}

#[test]
fn cmd_letters_in_search_run_their_shortcut_and_type_nothing() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library(100);
    let mut desk = Desk::new(&mut app);
    desk.focus(&app, SEARCH_ID);
    for letter in ["g", "a"] {
        desk.letter(&mut app, letter, Modifiers::empty());
    }
    assert_eq!(app.search, "ga", "a plain letter still types");

    desk.cmd(&mut app, "f");
    assert_eq!(app.search, "ga");
    let layout = app.layout;
    desk.cmd(&mut app, "l");
    assert_eq!(app.search, "ga");
    assert_ne!(app.layout, layout, "Cmd+L switches the layout");
    desk.focus(&app, SEARCH_ID);
    desk.cmd(&mut app, "n");
    assert_eq!(app.search, "ga");
    assert!(app.flow.is_some(), "Cmd+N opens Add");
}

/// At 200% the field sits in a drop-down, an overlay, which hears keys
/// before the root does.
#[test]
fn cmd_letters_in_the_search_drop_down_type_nothing() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library(200);
    let mut desk = Desk::new(&mut app);
    let open = app.update(Message::Search(crate::search_drop::Event::Toggle));
    desk.run(&mut app, open);
    assert!(app.search_dropdown_shown());
    desk.letter(&mut app, "g", Modifiers::empty());
    assert_eq!(app.search, "g");
    for letter in ["f", "l", "z"] {
        desk.cmd(&mut app, letter);
        assert_eq!(app.search, "g", "Cmd+{letter}");
    }
}

#[test]
fn cmd_z_types_nothing_into_notes() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library_with(
        Some("[environments.game-000]\nadded = 2026-11-02T18:04:11Z\n"),
        100,
    );
    let mut desk = Desk::new(&mut app);
    let _ = app.update(Message::Notes(crate::notes_dialog::Event::Open(
        "game-000".into(),
    )));
    assert!(app.notes.is_some());
    desk.focus(&app, crate::notes_dialog::EDITOR_ID);
    desk.letter(&mut app, "a", Modifiers::empty());
    desk.cmd(&mut app, "z");
    assert_eq!(app.notes.as_ref().unwrap().text().trim_end(), "a");
}

#[test]
fn cmd_letters_type_nothing_into_a_flow() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library(100);
    let mut desk = Desk::new(&mut app);
    let _ = app.update(Message::Add);
    let _ = app.update(Message::Flow(
        app.flow_generation,
        crate::flow::Event::Prefix,
    ));
    let field = desk.fields(&app).last().expect("a text field").1.center();
    for event in [
        mouse::Event::ButtonPressed(Button::Left),
        mouse::Event::ButtonReleased(Button::Left),
    ] {
        let _ = desk.send(&mut app, mouse_event(event), Cursor::Available(field));
    }
    let texts = |desk: &mut Desk, app: &App| -> Vec<String> {
        desk.fields(app).into_iter().map(|(text, _)| text).collect()
    };
    let before = texts(&mut desk, &app);
    desk.cmd(&mut app, "k");
    assert_eq!(texts(&mut desk, &app), before);
    desk.letter(&mut app, "k", Modifiers::empty());
    assert_ne!(texts(&mut desk, &app), before, "the field had focus");
}

/// The keys iced's fields handle themselves. They go by the modifier state,
/// which is this platform's own Cmd or Ctrl, while the press carries macOS's.
#[test]
fn copy_cut_paste_select_all_and_editing_keys_still_work() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library(100);
    let mut desk = Desk::new(&mut app);
    desk.focus(&app, SEARCH_ID);
    for letter in ["g", "a", "m", "e"] {
        desk.letter(&mut app, letter, Modifiers::empty());
    }
    let command = |desk: &mut Desk, app: &mut App, letter: &str| {
        desk.hold(app, Modifiers::COMMAND);
        desk.letter(app, letter, Modifiers::LOGO);
        desk.hold(app, Modifiers::empty());
    };
    command(&mut desk, &mut app, "a");
    command(&mut desk, &mut app, "c");
    assert_eq!(desk.clipboard.0.as_deref(), Some("game"));
    assert_eq!(app.search, "game");
    command(&mut desk, &mut app, "x");
    assert_eq!(app.search, "");
    command(&mut desk, &mut app, "v");
    assert_eq!(app.search, "game");

    // To the start of the line with Cmd, or of the word with Ctrl, which is
    // the same place here.
    let named = |desk: &mut Desk, app: &mut App, key: Named, text: Option<&str>| {
        desk.hold(app, Modifiers::COMMAND);
        let event = pressed(Key::Named(key), Modifiers::LOGO, text);
        let _ = desk.send(app, event, Cursor::Unavailable);
        desk.hold(app, Modifiers::empty());
    };
    named(&mut desk, &mut app, Named::Backspace, Some("\u{7f}"));
    assert_eq!(app.search, "");
    for letter in ["a", "m"] {
        desk.letter(&mut app, letter, Modifiers::empty());
    }
    named(&mut desk, &mut app, Named::ArrowLeft, None);
    desk.letter(&mut app, "g", Modifiers::empty());
    assert_eq!(app.search, "gam");
}

#[test]
fn only_the_text_of_a_cmd_press_changes() {
    let mut state = State::default();
    for (held, text) in [
        (Modifiers::LOGO, None),
        (Modifiers::LOGO | Modifiers::SHIFT, None),
        (Modifiers::LOGO | Modifiers::CTRL, None),
        (Modifiers::empty(), Some("s")),
        (Modifiers::SHIFT, Some("s")),
        (Modifiers::ALT, Some("s")),
        (Modifiers::CTRL, Some("s")),
    ] {
        let event = pressed(Key::Character("s".into()), held, Some("s"));
        let seen = translate(Keys::MACOS, &mut state, &event).unwrap_or(event);
        let expected = pressed(Key::Character("s".into()), held, text);
        assert_eq!(seen, expected, "{held:?}");
    }
}

#[test]
fn linux_passes_every_event_through() {
    let _linux = pretend(Keys::LINUX);
    let (_root, mut app) = library(100);
    let mut desk = Desk::new(&mut app);
    desk.focus(&app, SEARCH_ID);
    // Linux sends a control character as Ctrl+letter's text; a plain one
    // here shows that nothing takes it away.
    desk.letter(&mut app, "s", Modifiers::CTRL);
    assert_eq!(app.search, "s");
    desk.letter(&mut app, "s", Modifiers::LOGO);
    assert_eq!(app.search, "ss");

    let _ = app.update(Message::SearchChanged(String::new()));
    let card = desk.label(&app, "game-001");
    desk.hold(&mut app, Modifiers::CTRL);
    let press = mouse_event(mouse::Event::ButtonPressed(Button::Left));
    let _ = desk.send(&mut app, press, Cursor::Available(card));
    assert!(app.marked.contains("game-001"), "Ctrl-click marks");
    assert_eq!(app.action_menu, None);
}

#[test]
fn a_ctrl_click_opens_the_cards_menu_and_leaves_the_marks() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library(100);
    let mut desk = Desk::new(&mut app);
    let marked = desk.label(&app, "game-000");
    let press = || mouse_event(mouse::Event::ButtonPressed(Button::Left));
    let release = || mouse_event(mouse::Event::ButtonReleased(Button::Left));
    desk.hold(&mut app, Modifiers::LOGO);
    let _ = desk.send(&mut app, press(), Cursor::Available(marked));
    let _ = desk.send(&mut app, release(), Cursor::Available(marked));
    assert!(app.marked.contains("game-000"), "Cmd-click marks");
    let marks = app.marked.clone();
    let selected = app.selected.clone();

    let card = desk.label(&app, "game-001");
    desk.hold(&mut app, Modifiers::CTRL);
    let mut sent = desk.send(&mut app, press(), Cursor::Available(card));
    sent.retain(|message| !matches!(message, Message::Hover(_)));
    assert!(
        matches!(
            sent.as_slice(),
            [Message::MenuAnchor(at), Message::Context(name)]
                if *at == card && name == "game-001"
        ),
        "{sent:?}"
    );
    assert_eq!(app.action_menu.as_deref(), Some("game-001"));
    // Ctrl comes up before the button, and the release is still a right one:
    // a left one would anchor again and press what's under it.
    desk.hold(&mut app, Modifiers::empty());
    let mut sent = desk.send(&mut app, release(), Cursor::Available(card));
    sent.retain(|message| !matches!(message, Message::Hover(_)));
    assert!(sent.is_empty(), "{sent:?}");
    assert_eq!(app.action_menu.as_deref(), Some("game-001"));
    assert_eq!(app.marked, marks);
    assert_eq!(app.selected, selected);
}

#[test]
fn a_double_ctrl_click_never_launches() {
    let _macos = pretend(Keys::MACOS);
    let (_root, mut app) = library(100);
    let mut desk = Desk::new(&mut app);
    let card = desk.label(&app, "game-001");
    desk.hold(&mut app, Modifiers::CTRL);
    for _ in 0..2 {
        for event in [
            mouse::Event::ButtonPressed(Button::Left),
            mouse::Event::ButtonReleased(Button::Left),
        ] {
            let sent = desk.send(&mut app, mouse_event(event), Cursor::Available(card));
            assert!(
                !sent
                    .iter()
                    .any(|message| matches!(message, Message::DoubleClick(_) | Message::Press(_))),
                "{sent:?}"
            );
        }
    }
    assert!(app.operation.is_none());
    assert_eq!(app.selected, None);
}

#[test]
fn the_next_plain_click_is_a_left_one_again() {
    let mut state = State::default();
    let mut seen = |event: Event| translate(Keys::MACOS, &mut state, &event).unwrap_or(event);
    let press = |button| mouse_event(mouse::Event::ButtonPressed(button));
    let release = |button| mouse_event(mouse::Event::ButtonReleased(button));
    let hold = |held| Event::Keyboard(keyboard::Event::ModifiersChanged(held));
    let _ = seen(hold(Modifiers::CTRL));
    assert_eq!(seen(press(Button::Left)), press(Button::Right));
    let _ = seen(hold(Modifiers::empty()));
    // An overlay and the page can both hear the one release.
    for _ in 0..2 {
        assert_eq!(seen(release(Button::Left)), release(Button::Right));
    }
    assert_eq!(seen(press(Button::Left)), press(Button::Left));
    assert_eq!(seen(release(Button::Left)), release(Button::Left));
    // Ctrl pressed only after the button doesn't change the click.
    let _ = seen(press(Button::Left));
    let _ = seen(hold(Modifiers::CTRL));
    assert_eq!(seen(release(Button::Left)), release(Button::Left));
    // Other buttons keep their own meaning.
    assert_eq!(seen(press(Button::Middle)), press(Button::Middle));
    assert_eq!(seen(press(Button::Right)), press(Button::Right));
}

type Heard = std::sync::Arc<std::sync::Mutex<Vec<Event>>>;

/// The overlay over the card.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Up {
    No,
    /// It takes nothing, as a tooltip does.
    Hears,
    /// It takes the mouse, as a menu does.
    Takes,
}

struct UnderOverlay {
    card: Element<'static, Message, iced::Theme, ()>,
    up: Up,
    heard: Heard,
}

impl Widget<Message, iced::Theme, ()> for UnderOverlay {
    fn children(&self) -> Vec<tree::Tree> {
        vec![tree::Tree::new(&self.card)]
    }

    fn diff(&self, tree: &mut tree::Tree) {
        tree.diff_children(std::slice::from_ref(&self.card));
    }

    fn size(&self) -> Size<Length> {
        self.card.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut tree::Tree,
        renderer: &(),
        limits: &layout::Limits,
    ) -> layout::Node {
        self.card
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &(),
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.card.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        _tree: &tree::Tree,
        _renderer: &mut (),
        _theme: &iced::Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: Cursor,
        _viewport: &Rectangle,
    ) {
    }

    fn overlay<'a>(
        &'a mut self,
        _tree: &'a mut tree::Tree,
        _layout: Layout<'a>,
        _renderer: &(),
        _viewport: &Rectangle,
        _translation: Vector,
    ) -> Option<overlay::Element<'a, Message, iced::Theme, ()>> {
        (self.up != Up::No)
            .then(|| overlay::Element::new(Box::new(Listening(self.heard.clone(), self.up))))
    }
}

struct Listening(Heard, Up);

impl overlay::Overlay<Message, iced::Theme, ()> for Listening {
    fn layout(&mut self, _renderer: &(), _bounds: Size) -> layout::Node {
        layout::Node::new(Size::ZERO)
    }

    fn draw(
        &self,
        _renderer: &mut (),
        _theme: &iced::Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: Cursor,
    ) {
    }

    fn update(
        &mut self,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: Cursor,
        _renderer: &(),
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        self.0.lock().unwrap().push(event.clone());
        if self.1 == Up::Takes && matches!(event, Event::Mouse(_)) {
            shell.capture_event();
        }
    }
}

/// Runs each batch in one update of its own, with that overlay up, and
/// returns what the card sent and what the overlay heard in the last.
fn batches(steps: &[(Up, &[Event])]) -> (Vec<Message>, Vec<Event>) {
    let mut cache = Cache::new();
    let mut last = (Vec::new(), Vec::new());
    for (up, events) in steps {
        let heard = Heard::default();
        let card = iced::widget::mouse_area(iced::widget::Space::new().width(100).height(100))
            .on_press(Message::Select("game".into()))
            .on_release(Message::Rebuild)
            .on_right_press(Message::Context("game".into()));
        let page = Element::new(UnderOverlay {
            card: card.into(),
            up: *up,
            heard: heard.clone(),
        });
        let mut ui = UserInterface::build(
            for_platform(page, Keys::MACOS),
            Size::new(100.0, 100.0),
            cache,
            &mut (),
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            events,
            Cursor::Available(Point::new(50.0, 50.0)),
            &mut (),
            &mut Pasteboard::default(),
            &mut messages,
        );
        cache = ui.into_cache();
        let heard = heard.lock().unwrap().clone();
        last = (messages, heard);
    }
    last
}

fn held(held: Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::ModifiersChanged(held))
}

/// The overlay hears the whole batch before the page does, so the page's
/// press must not go by what the batch ends with.
#[test]
fn ctrl_let_go_in_the_same_batch_still_right_clicks_under_an_overlay() {
    let press = |button| mouse_event(mouse::Event::ButtonPressed(button));
    let release = |button| mouse_event(mouse::Event::ButtonReleased(button));
    let click = [
        press(Button::Left),
        held(Modifiers::empty()),
        release(Button::Left),
    ];
    let seen = [
        press(Button::Right),
        held(Modifiers::empty()),
        release(Button::Right),
    ];
    // Ctrl goes down before the overlay comes up, or while it is.
    for up in [Up::No, Up::Hears] {
        let (sent, heard) = batches(&[(up, &[held(Modifiers::CTRL)]), (Up::Hears, &click)]);
        assert!(
            matches!(sent.as_slice(), [Message::Context(_)]),
            "{up:?}: {sent:?}"
        );
        assert_eq!(heard, seen, "{up:?}");
    }
    // The other way around, Ctrl pressed after a plain click.
    let (sent, heard) = batches(&[(
        Up::Hears,
        &[
            press(Button::Left),
            held(Modifiers::CTRL),
            release(Button::Left),
        ],
    )]);
    assert!(
        matches!(sent.as_slice(), [Message::Select(_), Message::Rebuild]),
        "{sent:?}"
    );
    assert_eq!(heard[0], press(Button::Left));
    assert_eq!(heard[2], release(Button::Left));
}

#[test]
fn a_ctrl_clicks_release_is_a_right_one_when_the_overlay_comes_or_goes_between() {
    let press = mouse_event(mouse::Event::ButtonPressed(Button::Left));
    let release = mouse_event(mouse::Event::ButtonReleased(Button::Left));
    for (before, after) in [
        (Up::No, Up::Hears),
        (Up::Hears, Up::No),
        (Up::Takes, Up::No),
    ] {
        let (sent, heard) = batches(&[
            (before, &[held(Modifiers::CTRL), press.clone()]),
            (after, &[held(Modifiers::empty()), release.clone()]),
        ]);
        assert!(sent.is_empty(), "{before:?}: {sent:?}");
        if after == Up::Hears {
            assert_eq!(
                heard[1],
                mouse_event(mouse::Event::ButtonReleased(Button::Right))
            );
        }
    }
}
