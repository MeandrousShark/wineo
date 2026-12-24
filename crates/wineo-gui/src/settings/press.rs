//! Settings' buttons. iced's takes no focus, so these wrap it for Tab. A
//! click leaves no ring on one, and a disabled one isn't a stop.

use iced::advanced::widget::Tree;
use iced::advanced::{Clipboard, Layout, Shell, Widget, mouse};
use iced::widget::{Button, Id};
use iced::{Color, Element, Rectangle, Task};

use super::Event;
use crate::theme::Palette;
use crate::{App, Message, focus_button, ui};

pub(super) const KEEP_EDITING_ID: &str = "settings-keep-editing";
pub(super) const DISCARD_ID: &str = "settings-discard";

/// What a button sends when it's clicked, and when a key presses it.
pub(super) struct Press {
    click: Message,
    key: Message,
}

impl From<Message> for Press {
    fn from(message: Message) -> Self {
        Self {
            key: message.clone(),
            click: message,
        }
    }
}

impl Press {
    /// For a button that goes away: a key press moves focus to `focus`, or
    /// to nothing.
    pub(super) fn then(message: Message, focus: Option<Id>) -> Self {
        Self {
            key: keyed(message.clone(), focus),
            click: message,
        }
    }
}

/// `message` as a key sends it, with where focus goes after.
pub(super) fn keyed(message: Message, focus: Option<Id>) -> Message {
    match message {
        Message::Settings(event) => Message::Settings(Event::Keyed(Box::new(event), focus)),
        other => other,
    }
}

/// `button` as a Tab stop under `id`.
pub(super) fn stop<'a>(
    id: impl Into<Id>,
    button: Button<'a, Message>,
    enabled: bool,
    press: impl Into<Press>,
) -> Element<'a, Message> {
    let press = press.into();
    focus_button::keyboard_control(
        button.on_press_maybe(enabled.then_some(press.click)).into(),
        enabled,
        id,
        press.key,
    )
}

pub(super) fn secondary<'a>(
    id: impl Into<Id>,
    label: impl iced::widget::text::IntoFragment<'a>,
    enabled: bool,
    press: impl Into<Press>,
    palette: Palette,
) -> Element<'a, Message> {
    stop(id, ui::secondary_button(label, palette), enabled, press)
}

pub(super) fn accent(
    id: impl Into<Id>,
    label: String,
    color: Color,
    enabled: bool,
    press: impl Into<Press>,
) -> Element<'static, Message> {
    stop(id, ui::accent_base(label, color), enabled, press)
}

/// The page, telling the mouse's Back button from the Escape that the app
/// turns it into, which comes after what the widgets send.
pub(super) fn mouse_back(content: Element<'_, Message>) -> Element<'_, Message> {
    Element::new(MouseBack { content })
}

struct MouseBack<'a> {
    content: Element<'a, Message>,
}

impl Widget<Message, iced::Theme, iced::Renderer> for MouseBack<'_> {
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
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) = event {
            shell.publish(Message::Settings(Event::MouseBack));
        }
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }
}

impl App {
    /// Runs `act` for a key. A leave prompt it opens starts on its safe
    /// answer, where one the mouse opens shows no ring.
    pub(crate) fn by_key(&mut self, act: impl FnOnce(&mut Self) -> Task<Message>) -> Task<Message> {
        let prompted = |app: &Self| app.settings.as_ref().is_some_and(|page| page.leave_prompt);
        let before = prompted(self);
        let task = act(self);
        if before || !prompted(self) {
            return task;
        }
        task.chain(iced::widget::operation::focus(KEEP_EDITING_ID))
    }

    /// A key's press of a Settings button, then focus to where it goes.
    pub(super) fn settings_keyed(&mut self, event: Event, focus: Option<Id>) -> Task<Message> {
        self.by_key(|app| {
            let task = app.settings_update(event);
            let focus = focus.map_or_else(super::unfocus, super::focus_shown);
            // Together, since a save's task lasts as long as the save.
            Task::batch([task, focus])
        })
    }
}
