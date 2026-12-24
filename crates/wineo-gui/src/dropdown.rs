//! A control with a popup that opens under it, for dropdowns a pick list
//! can't draw, such as one with a search field or rows in their own fonts.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::keyboard::{self, key::Named};
use iced::{Color, Element, Event, Length, Point, Rectangle, Size, Vector, touch};

/// Room kept between the popup and the window's edges.
const MARGIN: f32 = 8.0;
/// Between the control and the popup, unless it's `attached`.
const GAP: f32 = 4.0;

/// `underlay`, with `popup` under it while that's Some. A press outside the
/// popup or Escape publishes `on_dismiss`.
pub(crate) fn dropdown<'a, Message: Clone + 'a>(
    underlay: impl Into<Element<'a, Message>>,
    popup: Option<Element<'a, Message>>,
    on_dismiss: Message,
) -> Dropdown<'a, Message> {
    Dropdown {
        underlay: underlay.into(),
        popup,
        on_dismiss,
        on_escape: None,
        on_key: None,
        escape_passes: false,
        popup_min_width: 0.0,
        gap: GAP,
        takes_outside: false,
    }
}

pub(crate) struct Dropdown<'a, Message> {
    underlay: Element<'a, Message>,
    popup: Option<Element<'a, Message>>,
    on_dismiss: Message,
    on_escape: Option<Message>,
    on_key: Option<OnKey<'a, Message>>,
    escape_passes: bool,
    popup_min_width: f32,
    gap: f32,
    takes_outside: bool,
}

/// What a key does while the popup is open, whatever has focus inside it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum KeyUse<Message> {
    Send(Message),
    /// Publishes this, which closes the popup.
    Close(Message),
    /// Left to the page, which closes the popup on it.
    CloseByPage,
    /// Left to the popup and the page.
    Pass,
}

type OnKey<'a, Message> = Box<dyn Fn(&keyboard::Key, keyboard::Modifiers) -> KeyUse<Message> + 'a>;

/// What `on_key` has seen while the popup is open.
#[derive(Default)]
struct State {
    /// The keys pressed since it opened. A repeat of any other is a key held
    /// from before.
    pressed: Vec<keyboard::Key>,
    /// A key has asked to close it, and the view doesn't show that yet. Keys
    /// arriving in the same batch are for whatever comes after.
    closing: bool,
}

impl<'a, Message: Clone + 'a> Dropdown<'a, Message> {
    /// Up and Shift+Tab publish `up`, Down and Tab `down`, and Enter `enter`,
    /// while the popup is open, so a list can keep a highlight while its
    /// search field has focus.
    pub(crate) fn on_keys(self, up: Message, down: Message, enter: Message) -> Self {
        self.on_key(move |key, modifiers| match key {
            keyboard::Key::Named(Named::ArrowUp) => KeyUse::Send(up.clone()),
            keyboard::Key::Named(Named::ArrowDown) => KeyUse::Send(down.clone()),
            // An open menu takes Tab too, so focus can't leave for the
            // controls behind it.
            keyboard::Key::Named(Named::Tab) if modifiers.shift() => KeyUse::Send(up.clone()),
            keyboard::Key::Named(Named::Tab) => KeyUse::Send(down.clone()),
            keyboard::Key::Named(Named::Enter) => KeyUse::Close(enter.clone()),
            _ => KeyUse::Pass,
        })
    }

    /// Does what `on_key` makes of each key while the popup is open. A key
    /// held since before it opened does nothing, and neither does any key
    /// after one that closes it.
    pub(crate) fn on_key(
        mut self,
        on_key: impl Fn(&keyboard::Key, keyboard::Modifiers) -> KeyUse<Message> + 'a,
    ) -> Self {
        self.on_key = Some(Box::new(on_key));
        self
    }

    /// Escape publishes `message` instead of `on_dismiss`, for a control
    /// that takes focus back only from the keyboard.
    pub(crate) fn on_escape(mut self, message: Message) -> Self {
        self.on_escape = Some(message);
        self
    }

    /// The popup touches the control, as a pick list's does.
    pub(crate) fn attached(mut self) -> Self {
        self.gap = 0.0;
        self
    }

    /// A press outside only closes the popup, as a pick list's does, and
    /// doesn't also reach what's under it.
    pub(crate) fn takes_outside(mut self) -> Self {
        self.takes_outside = true;
        self
    }

    /// Escape goes on uncaptured instead of publishing `on_dismiss`, for a
    /// popup whose keys the app handles: closing it here first would leave
    /// the app reading the same Escape as one for whatever is behind it.
    pub(crate) fn escape_passes(mut self) -> Self {
        self.escape_passes = true;
        self
    }

    /// The popup is at least this wide, for a control narrower than its
    /// longest choice. A wider popup lines up with the control's right edge.
    pub(crate) fn popup_min_width(mut self, width: f32) -> Self {
        self.popup_min_width = width;
        self
    }
}

/// Where the popup starts and how wide it is: the control's width or
/// `min_width`, ending at the control's right edge, and kept in the window.
fn popup_span(anchor: Rectangle, min_width: f32, window_width: f32) -> (f32, f32) {
    let width = anchor.width.max(min_width);
    let x = (anchor.x + anchor.width - width)
        .min(window_width - width - MARGIN)
        .max(MARGIN.min(anchor.x));
    (x, width)
}

impl<'a, Message: Clone + 'a> From<Dropdown<'a, Message>> for Element<'a, Message> {
    fn from(dropdown: Dropdown<'a, Message>) -> Self {
        Element::new(dropdown)
    }
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for Dropdown<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        let mut children = vec![Tree::new(&self.underlay)];
        children.extend(self.popup.as_ref().map(Tree::new));
        children
    }

    fn diff(&self, tree: &mut Tree) {
        match &self.popup {
            Some(popup) => {
                tree.diff_children(&[&self.underlay, popup]);
                tree.state.downcast_mut::<State>().closing = false;
            }
            None => {
                tree.diff_children(std::slice::from_ref(&self.underlay));
                *tree.state.downcast_mut() = State::default();
            }
        }
    }

    fn size(&self) -> Size<Length> {
        self.underlay.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.underlay.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.underlay
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.underlay
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.underlay.as_widget_mut().update(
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
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.underlay.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.underlay.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &iced::Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        let popup = self.popup.as_mut()?;
        Some(overlay::Element::new(Box::new(Popup {
            popup,
            tree: &mut tree.children[1],
            anchor: layout.bounds() + translation,
            state: tree.state.downcast_mut(),
            on_dismiss: self.on_dismiss.clone(),
            on_escape: self.on_escape.clone(),
            on_key: self.on_key.as_ref(),
            escape_passes: self.escape_passes,
            min_width: self.popup_min_width,
            gap: self.gap,
            takes_outside: self.takes_outside,
        })))
    }
}

struct Popup<'a, 'b, Message> {
    popup: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    /// The control's bounds in the window.
    anchor: Rectangle,
    state: &'b mut State,
    on_dismiss: Message,
    on_escape: Option<Message>,
    on_key: Option<&'b OnKey<'a, Message>>,
    escape_passes: bool,
    min_width: f32,
    gap: f32,
    takes_outside: bool,
}

impl<Message: Clone> overlay::Overlay<Message, iced::Theme, iced::Renderer>
    for Popup<'_, '_, Message>
{
    /// As wide as the control unless `min_width` is more, under it, or over
    /// it when there's more room above.
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        let below = bounds.height - (self.anchor.y + self.anchor.height + self.gap) - MARGIN;
        let above = self.anchor.y - self.gap - MARGIN;
        let room = below.max(above).max(0.0);
        let (x, width) = popup_span(self.anchor, self.min_width, bounds.width);
        let node = self.popup.as_widget_mut().layout(
            self.tree,
            renderer,
            &layout::Limits::new(Size::new(width, 0.0), Size::new(width, room)),
        );
        let height = node.size().height;
        let y = if height <= below || below >= above {
            self.anchor.y + self.anchor.height + self.gap
        } else {
            self.anchor.y - self.gap - height
        };
        node.move_to(Point::new(x, y))
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let bounds = layout.bounds();
        self.popup
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &bounds);
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.popup
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();
        if let Some(on_key) = self.on_key
            && let Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                repeat,
                ..
            }) = event
        {
            if self.state.closing {
                return;
            }
            if !self.state.pressed.contains(key) {
                if *repeat {
                    shell.capture_event();
                    return;
                }
                self.state.pressed.push(key.clone());
            }
            let answer = on_key(key, *modifiers);
            self.state.closing = matches!(answer, KeyUse::Close(_) | KeyUse::CloseByPage)
                || (*key == keyboard::Key::Named(Named::Escape) && !self.escape_passes);
            match answer {
                KeyUse::Send(message) | KeyUse::Close(message) => {
                    shell.publish(message);
                    shell.capture_event();
                    return;
                }
                KeyUse::CloseByPage => return,
                KeyUse::Pass => {}
            }
        }
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(Named::Escape),
                ..
            }) if !self.escape_passes => {
                shell.publish(self.on_escape.as_ref().unwrap_or(&self.on_dismiss).clone());
                shell.capture_event();
                return;
            }
            // The app reads Back as Escape and closes the popup itself.
            // Dismissing it first would let the same press leave the page.
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => {}
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerPressed { .. })
                if !cursor.is_over(bounds) =>
            {
                shell.publish(self.on_dismiss.clone());
                // The control's own press would open it again on release.
                if self.takes_outside || cursor.is_over(self.anchor) {
                    shell.capture_event();
                }
                return;
            }
            _ => {}
        }
        self.popup.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds,
        );
        // Nothing under the popup takes input meant for it.
        if cursor.is_over(bounds) && matches!(event, Event::Mouse(_) | Event::Touch(_)) {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let interaction = self.popup.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        );
        // Anything but None keeps the cursor from the widgets under it.
        if interaction == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Idle
        } else {
            interaction
        }
    }
}

/// A pick list's arrow, drawn over a control the way iced's pick list draws
/// its own: right-aligned inside `right` padding and centered on the
/// control's middle, so the two line up to the pixel.
pub(crate) fn arrow<'a, Message: 'a>(color: Color, right: f32) -> Element<'a, Message> {
    Element::new(Arrow { color, right })
}

struct Arrow {
    color: Color,
    right: f32,
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Arrow {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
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
        use iced::advanced::text::{self, Renderer as _};
        let bounds = layout.bounds();
        let size = renderer.default_size();
        let line_height = text::LineHeight::default();
        renderer.fill_text(
            text::Text {
                content: iced::Renderer::ARROW_DOWN_ICON.to_string(),
                bounds: Size::new(bounds.width, f32::from(line_height.to_absolute(size))),
                size,
                line_height,
                font: iced::Renderer::ICON_FONT,
                align_x: text::Alignment::Right,
                align_y: iced::alignment::Vertical::Center,
                shaping: text::Shaping::Basic,
                wrapping: text::Wrapping::default(),
            },
            Point::new(bounds.x + bounds.width - self.right, bounds.center_y()),
            self.color,
            *viewport,
        );
    }
}

/// A popup row under `id` for operations that find a container, like
/// `library_menu::reveal_row`, without a layout level of its own, so the
/// layout tree is the same as without it. A `highlighted` row draws the
/// focus outline, since the keyboard's place in the list isn't focus.
pub(crate) fn tagged<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    id: iced::widget::Id,
    highlighted: bool,
) -> Element<'a, Message> {
    Element::new(Tagged {
        content: content.into(),
        id,
        highlighted,
    })
}

struct Tagged<'a, Message> {
    content: Element<'a, Message>,
    id: iced::widget::Id,
    highlighted: bool,
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Tagged<'_, Message> {
    crate::forward::forward_widget! {
        <Message, iced::Theme, iced::Renderer> shared:
        tag, state, children, diff, size, size_hint, layout, update, mouse_interaction, overlay
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(Some(&self.id), layout.bounds());
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
        if self.highlighted {
            crate::focus_button::draw_ring(renderer, layout.bounds(), theme);
        }
    }
}

#[cfg(test)]
mod tests;
