//! Settings' dropdowns. iced's pick list draws the closed control, but it
//! can't be opened by a message and its list reads no keys, so the list is
//! wineo's own, in `dropdown`'s popup. The page holds which one is open.

use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::operation::{Focusable, Outcome};
use iced::advanced::widget::{Operation, Tree, operate};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer};
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, container, scrollable};
use iced::{Element, Fill, Length, Point, Rectangle, Size, Task, alignment, border, touch};
use wineo_core::paths::Paths;

use super::{Event, Page, Step};
use crate::Message;
use crate::dropdown::{KeyUse, dropdown};
use crate::theme::Palette;
use crate::ui::{
    CONTROL_RADIUS, PICK_LIST_PADDING, PickListStyle, ScrollStyle, accent_ink,
    dropdown_popup_style, pick_list, pick_list_open,
};

const LIST_ID: &str = "settings-choice-list";
const TEXT_SIZE: f32 = 14.0;

/// A dropdown whose list is open, as the page holds it.
#[derive(Debug, Clone)]
pub(crate) struct Menu {
    id: Id,
    /// Each label, with what picking it sends.
    pub(super) options: Vec<(String, Event)>,
    pub(super) highlight: usize,
}

/// What a dropdown's control and list send.
#[derive(Debug, Clone)]
pub(crate) enum MenuEvent {
    Open(Menu),
    Up,
    Down,
    Home,
    End,
    Letter(String),
    /// Picks the highlighted choice from the keyboard.
    Enter,
    /// Closes the list from the keyboard, which keeps focus on the control.
    Escape,
    /// The pointer is over this row.
    Point(usize),
    /// A click on this row, which leaves no focus behind.
    Pick(usize),
    /// A press outside the list.
    Dismiss,
    /// The page doesn't have the dropdown that opened.
    Missing(Id),
}

impl Menu {
    pub(super) fn new(
        id: impl Into<Id>,
        options: Vec<(String, Event)>,
        selected: Option<usize>,
    ) -> Self {
        Self {
            id: id.into(),
            options,
            highlight: selected.unwrap_or(0),
        }
    }

    pub(super) fn into_id(self) -> Id {
        self.id
    }

    /// The next choice starting with `letter`, coming around past the end.
    fn starting_with(&self, letter: &str) -> Option<usize> {
        let letter = letter.to_lowercase();
        let count = self.options.len();
        (1..=count)
            .map(|step| (self.highlight + step) % count)
            .find(|index| self.options[*index].0.to_lowercase().starts_with(&letter))
    }

    fn reveal(&self) -> Task<Message> {
        operate(crate::library_menu::reveal_row(
            LIST_ID,
            row_id(self.highlight),
        ))
        .discard()
    }
}

fn row_id(index: usize) -> Id {
    Id::from(format!("{LIST_ID}-{index}"))
}

/// Sends `MenuEvent::Missing` if the page has no dropdown `id`. A press can
/// wait in line behind what takes its dropdown away, such as a tab change,
/// and the open list would hold Escape and the sidebar without showing.
/// Asking the window itself can't go stale as a list of conditions would.
pub(super) fn close_if_missing(id: impl Into<Id>) -> Task<Message> {
    operate(FindMissing {
        id: id.into(),
        found: false,
    })
    .map(|id| send(MenuEvent::Missing(id)))
}

struct FindMissing {
    id: Id,
    found: bool,
}

impl Operation<Id> for FindMissing {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Id>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
        self.found |= id == Some(&self.id);
    }

    fn finish(&self) -> Outcome<Id> {
        if self.found {
            Outcome::None
        } else {
            Outcome::Some(self.id.clone())
        }
    }
}

impl Page {
    pub(super) fn menu_event(&mut self, paths: &Paths, event: MenuEvent) -> Step {
        if let MenuEvent::Open(menu) = event {
            if self.locked() || self.leave_prompt {
                return Step::none();
            }
            self.close_menu();
            let shown = menu.reveal().chain(close_if_missing(menu.id.clone()));
            self.menu = Some(menu);
            // Focus comes back only if the keyboard closes the list.
            return Step::task(super::unfocus().chain(shown));
        }
        if let MenuEvent::Missing(id) = &event {
            let open = match &self.menu {
                Some(menu) => menu.id == *id,
                None => *id == Id::new(super::appearance::FONT_ID),
            };
            if open {
                self.close_menu();
            }
            return Step::none();
        }
        let Some(menu) = &mut self.menu else {
            return Step::none();
        };
        let last = menu.options.len().saturating_sub(1);
        menu.highlight = match event {
            MenuEvent::Up => menu.highlight.checked_sub(1).unwrap_or(last),
            MenuEvent::Down if menu.highlight >= last => 0,
            MenuEvent::Down => menu.highlight + 1,
            MenuEvent::Home => 0,
            MenuEvent::End => last,
            MenuEvent::Letter(letter) => menu.starting_with(&letter).unwrap_or(menu.highlight),
            MenuEvent::Point(index) => {
                menu.highlight = index;
                return Step::none();
            }
            MenuEvent::Enter => {
                let highlight = menu.highlight;
                return self.pick(paths, highlight, true);
            }
            MenuEvent::Pick(index) => return self.pick(paths, index, false),
            MenuEvent::Escape => {
                let id = menu.id.clone();
                self.menu = None;
                return Step::task(super::focus_shown(id));
            }
            MenuEvent::Dismiss => {
                self.menu = None;
                return Step::none();
            }
            MenuEvent::Open(_) | MenuEvent::Missing(_) => unreachable!("handled above"),
        };
        Step::task(menu.reveal())
    }

    fn pick(&mut self, paths: &Paths, index: usize, keyboard: bool) -> Step {
        let Some(menu) = self.menu.take() else {
            return Step::none();
        };
        let Some((_, event)) = menu.options.into_iter().nth(index) else {
            return Step::none();
        };
        let mut step = self.update(paths, event);
        if keyboard {
            step.task = Task::batch([step.task, super::focus_shown(menu.id)]);
        }
        step
    }
}

/// A dropdown of `options` under `id`, showing `selected` whether it's one
/// of them or not. `open` is the page's open list, which may be another's.
pub(super) fn choice<T: ToString + PartialEq>(
    open: Option<&Menu>,
    id: impl Into<Id>,
    options: impl IntoIterator<Item = T>,
    selected: Option<&T>,
    on_pick: impl Fn(T) -> Event,
    palette: Palette,
) -> Element<'static, Message> {
    let shaping = text::Shaping::default();
    shaped_choice(open, id, options, selected, on_pick, shaping, palette)
}

/// `choice` with its text shaped by `shaping`, for the runner names, which
/// are measured that way to fit.
pub(super) fn shaped_choice<T: ToString + PartialEq>(
    open: Option<&Menu>,
    id: impl Into<Id>,
    options: impl IntoIterator<Item = T>,
    selected: Option<&T>,
    on_pick: impl Fn(T) -> Event,
    shaping: text::Shaping,
    palette: Palette,
) -> Element<'static, Message> {
    let id = id.into();
    let open = open.filter(|menu| menu.id == id);
    let mut chosen = None;
    let options: Vec<_> = options
        .into_iter()
        .enumerate()
        .map(|(index, option)| {
            if Some(&option) == selected {
                chosen = Some(index);
            }
            (option.to_string(), on_pick(option))
        })
        .collect();
    let labels: Vec<_> = options.iter().map(|(label, _)| label.clone()).collect();
    let press = send(MenuEvent::Open(Menu::new(id.clone(), options, chosen)));
    let control = pick_list(labels, selected.map(ToString::to_string), {
        let press = press.clone();
        move |_| press.clone()
    })
    .width(super::view::CONTROL_WIDTH)
    .text_shaping(shaping);
    let control = if open.is_some() {
        pick_list_open(control, palette)
    } else {
        control.wineo_style(palette)
    };
    let control = Closed {
        content: control.into(),
        press: press.clone(),
    };
    dropdown(
        crate::focus_button::opener(Element::new(control), id, press),
        open.map(|menu| list(menu, shaping, palette)),
        send(MenuEvent::Dismiss),
    )
    .attached()
    .on_escape(send(MenuEvent::Escape))
    .on_key(key_use)
    .takes_outside()
    .into()
}

fn send(event: MenuEvent) -> Message {
    Message::Settings(Event::Menu(event))
}

/// What a key does to the open list. Tab is left to the page, which closes
/// the list and moves focus on, and so is anything held with a modifier.
fn key_use(key: &Key, modifiers: Modifiers) -> KeyUse<Message> {
    if *key == Key::Named(Named::Tab) {
        return KeyUse::CloseByPage;
    }
    if modifiers.control() || modifiers.alt() || modifiers.logo() {
        return KeyUse::Pass;
    }
    KeyUse::Send(send(match key.as_ref() {
        Key::Named(Named::ArrowUp) => MenuEvent::Up,
        Key::Named(Named::ArrowDown) => MenuEvent::Down,
        Key::Named(Named::Home) => MenuEvent::Home,
        Key::Named(Named::End) => MenuEvent::End,
        Key::Named(Named::Enter | Named::Space) | Key::Character(" ") => {
            return KeyUse::Close(send(MenuEvent::Enter));
        }
        Key::Character(letter) => MenuEvent::Letter(letter.to_owned()),
        _ => return KeyUse::Pass,
    }))
}

/// iced's pick list as a picture of the closed control: a press sends
/// `press` instead of opening iced's own list, and the wheel, which steps
/// through iced's choices with Ctrl held, goes past it.
struct Closed {
    content: Element<'static, Message>,
    press: Message,
}

impl Widget<Message, iced::Theme, iced::Renderer> for Closed {
    crate::forward::forward_widget! {
        <Message, iced::Theme, iced::Renderer> shared:
        tag, state, children, diff, size, size_hint, layout, operate, draw, mouse_interaction,
        overlay
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | iced::Event::Touch(touch::Event::FingerPressed { .. }) => {
                if cursor.is_over(layout.bounds()) {
                    shell.publish(self.press.clone());
                    shell.capture_event();
                }
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { .. }) => {}
            _ => self.content.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            ),
        }
    }
}

fn list(menu: &Menu, shaping: text::Shaping, palette: Palette) -> Element<'static, Message> {
    let rows = Element::new(Rows {
        labels: menu
            .options
            .iter()
            .map(|(label, _)| label.clone())
            .collect(),
        highlight: menu.highlight,
        shaping,
        palette,
    });
    container(
        scrollable(rows)
            .id(Id::new(LIST_ID))
            .width(Fill)
            .wineo_style(palette),
    )
    .style(move |_| dropdown_popup_style(palette))
    .into()
}

/// The rows of the open list, drawn as iced's menu draws its own.
struct Rows {
    labels: Vec<String>,
    highlight: usize,
    shaping: text::Shaping,
    palette: Palette,
}

fn line_height() -> f32 {
    text::LineHeight::default().to_absolute(TEXT_SIZE.into()).0
}

fn row_height() -> f32 {
    line_height() + 2.0 * f32::from(PICK_LIST_PADDING[0])
}

fn row_bounds(list: Rectangle, index: usize) -> Rectangle {
    Rectangle {
        y: list.y + row_height() * index as f32,
        height: row_height(),
        ..list
    }
}

impl Rows {
    fn row_at(&self, cursor: mouse::Cursor, bounds: Rectangle) -> Option<usize> {
        let at = cursor.position_in(bounds)?;
        Some((at.y / row_height()) as usize).filter(|index| *index < self.labels.len())
    }
}

impl Widget<Message, iced::Theme, iced::Renderer> for Rows {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let height = row_height() * self.labels.len() as f32;
        layout::Node::new(limits.resolve(Fill, Length::Shrink, Size::new(0.0, height)))
    }

    /// Each row as a container, for `library_menu::reveal_row`.
    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for index in 0..self.labels.len() {
            operation.container(Some(&row_id(index)), row_bounds(layout.bounds(), index));
        }
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Some(row) = self.row_at(cursor, layout.bounds()) else {
            return;
        };
        match event {
            // Only a real move, so a list scrolling to the keyboard's
            // highlight under a still pointer doesn't lose it.
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if row != self.highlight => {
                shell.publish(send(MenuEvent::Point(row)));
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | iced::Event::Touch(touch::Event::FingerPressed { .. }) => {
                shell.publish(send(MenuEvent::Pick(row)));
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        for (index, label) in self.labels.iter().enumerate() {
            let bounds = row_bounds(layout.bounds(), index);
            if !bounds.intersects(viewport) {
                continue;
            }
            let highlighted = index == self.highlight;
            if highlighted {
                renderer.fill_quad(
                    renderer::Quad {
                        // Inside the list's border.
                        bounds: Rectangle {
                            x: bounds.x + 1.0,
                            width: bounds.width - 2.0,
                            ..bounds
                        },
                        border: border::rounded(CONTROL_RADIUS),
                        ..renderer::Quad::default()
                    },
                    self.palette.primary,
                );
            }
            renderer.fill_text(
                text::Text {
                    content: label.clone(),
                    bounds: Size::new(f32::INFINITY, bounds.height),
                    size: TEXT_SIZE.into(),
                    line_height: text::LineHeight::default(),
                    font: crate::fonts::named(),
                    align_x: text::Alignment::Default,
                    align_y: alignment::Vertical::Center,
                    shaping: self.shaping,
                    wrapping: text::Wrapping::default(),
                },
                Point::new(
                    bounds.x + f32::from(PICK_LIST_PADDING[1]),
                    bounds.center_y(),
                ),
                if highlighted {
                    accent_ink(self.palette.primary)
                } else {
                    self.palette.foreground
                },
                *viewport,
            );
        }
    }
}
