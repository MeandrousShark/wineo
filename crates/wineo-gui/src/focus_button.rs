use iced::advanced::widget::operation::Focusable;
use iced::advanced::{
    Clipboard, Layout, Renderer as AdvancedRenderer, Shell, Widget, mouse, renderer, widget::tree,
};
use iced::{Element, Event, Rectangle};

mod rows;

#[cfg(test)]
pub(crate) use rows::tests::{focusables, landed, press, press_key, run_task, walk_rows};
pub(crate) use rows::{ListRows, focus_if_idle, land, reveal, rows};

pub(crate) const UNDO_ID: &str = "trash-undo";

/// The keyboard focus outline around `bounds`, outside it so the control's
/// geometry stays put. Also for a row that shows the keyboard's place
/// without holding focus, like the Font dropdown's highlight.
pub(crate) fn draw_ring<R: AdvancedRenderer>(
    renderer: &mut R,
    bounds: Rectangle,
    theme: &iced::Theme,
) {
    renderer.fill_quad(
        renderer::Quad {
            bounds: bounds.expand(2.0),
            border: iced::border::rounded(crate::ui::CONTROL_RADIUS + 2.0)
                .width(2)
                .color(theme.palette().primary),
            shadow: iced::Shadow::default(),
            snap: false,
        },
        iced::Color::TRANSPARENT,
    );
}

pub(crate) fn undo<'a>(
    content: Element<'a, crate::Message>,
    enabled: bool,
) -> Element<'a, crate::Message> {
    control(content, enabled, UNDO_ID, crate::Message::Undo)
}

pub(crate) fn control<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    Element::new(FocusControl::new(content, enabled, id, on_press))
}

/// A control that also takes X while focused, sending `on_exclude`, for a
/// row that can be excluded as well as chosen.
pub(crate) fn excludable<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    id: impl Into<iced::widget::Id>,
    on_press: M,
    on_exclude: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        exclude: Some(on_exclude),
        ..FocusControl::new(content, true, id, on_press)
    })
}

/// A control that also opens a menu: a right-click on it, or Shift+F10 or
/// the Menu key while it has focus, sends `on_menu`. The right-click works
/// only while the control is enabled, since a disabled one has no place to
/// open the menu from.
pub(crate) fn with_menu<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
    on_menu: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        menu: Some(on_menu),
        ..FocusControl::new(content, enabled, id, on_press)
    })
}

/// A row of a saved list that can also be renamed and deleted: R sends
/// `on_rename` and Delete `on_delete` while it has focus, and a right-click,
/// Shift+F10, or the Menu key sends `on_menu`, as `with_menu` does.
pub(crate) fn editable_row<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    id: impl Into<iced::widget::Id>,
    on_press: M,
    on_menu: M,
    on_rename: M,
    on_delete: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        menu: Some(on_menu),
        rename: Some(on_rename),
        delete: Some(on_delete),
        ..FocusControl::new(content, true, id, on_press)
    })
}

/// A row of a choice list, for `rows`. It leaves Ctrl+Enter alone, so the
/// flow's submit never also chooses the focused row.
pub(crate) fn row<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    leaves_submit(content, enabled, id, on_press)
}

/// A button that answers a question inside a flow. Like a row it leaves
/// Ctrl+Enter alone, so submitting never also answers the question. This is
/// not the default for every control: an uncaptured Ctrl+Enter also reaches
/// the Library's Enter binding, which could start the selected game.
pub(crate) fn answer<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    leaves_submit(content, enabled, id, on_press)
}

fn leaves_submit<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        leaves_submit: true,
        ..FocusControl::new(content, enabled, id, on_press)
    })
}

/// An `answer` that takes focus only from the keyboard, for a control that
/// Settings shares with the flows.
pub(crate) fn quiet_answer<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        mouse_focus: false,
        leaves_submit: true,
        ..FocusControl::new(content, enabled, id, on_press)
    })
}

/// A control that takes focus only from the keyboard. For a layer over the
/// page, whose press never reaches the controls beneath, so taking focus on
/// one would leave theirs showing too, and for one that shows no ring after
/// a click, like a switch.
pub(crate) fn keyboard_control<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    enabled: bool,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        mouse_focus: false,
        ..FocusControl::new(content, enabled, id, on_press)
    })
}

/// A closed dropdown, which Up and Down press as well as Enter and Space.
/// Like `keyboard_control` it takes focus only from the keyboard.
pub(crate) fn opener<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    id: impl Into<iced::widget::Id>,
    on_press: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        mouse_focus: false,
        opens: true,
        ..FocusControl::new(content, true, id, on_press)
    })
}

/// A segment of three or more choices in a row, which Left steps back
/// through and Right steps forward through, sending `on_back` and
/// `on_forward`. Enter and Space send `on_forward` too. Like `segment` it
/// takes focus only from the keyboard and captures Left and Right.
pub(crate) fn ordered_segment<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    id: impl Into<iced::widget::Id>,
    on_back: M,
    on_forward: M,
) -> Element<'a, M> {
    Element::new(FocusControl {
        mouse_focus: false,
        arrows: true,
        back: Some(on_back),
        ..FocusControl::new(content, true, id, on_forward)
    })
}

/// Asks whether the control with `id` has focus. Unlike iced's `is_focused`,
/// which says nothing when the id is not in the tree, this always answers,
/// with false for one that is absent or disabled (a disabled one does not
/// register).
pub(crate) fn has_focus(id: &'static str) -> impl iced::advanced::widget::Operation<bool> {
    HasFocus {
        id: iced::widget::Id::new(id),
        focused: false,
    }
}

struct HasFocus {
    id: iced::widget::Id,
    focused: bool,
}

impl iced::advanced::widget::Operation<bool> for HasFocus {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<bool>),
    ) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn Focusable,
    ) {
        if id == Some(&self.id) && state.is_focused() {
            self.focused = true;
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<bool> {
        iced::advanced::widget::operation::Outcome::Some(self.focused)
    }
}

pub(crate) fn cycle<S: AsRef<str>>(
    ids: &[S],
    reverse: bool,
) -> impl iced::advanced::widget::Operation + use<S> {
    let cycle = Cycle {
        ids: ids
            .iter()
            .map(|id| iced::widget::Id::from(id.as_ref().to_owned()))
            .collect(),
        focused: None,
        reverse,
    };
    #[cfg(test)]
    CYCLES.with_borrow_mut(|cycles| cycles.push(cycle.clone()));
    cycle
}

#[cfg(test)]
// Tests inspect emitted focus operations without starting a GUI runtime.
thread_local! {
    static CYCLES: std::cell::RefCell<Vec<Cycle>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn take_cycles() -> Vec<impl iced::advanced::widget::Operation> {
    CYCLES.with_borrow_mut(std::mem::take)
}

#[cfg_attr(test, derive(Clone))]
struct Cycle {
    ids: Vec<iced::widget::Id>,
    focused: Option<usize>,
    reverse: bool,
}

impl iced::advanced::widget::Operation for Cycle {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn Focusable,
    ) {
        if state.is_focused() {
            self.focused = self.ids.iter().position(|target| Some(target) == id);
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<()> {
        use iced::advanced::widget::operation::{Outcome, focusable};
        if self.ids.is_empty() {
            return Outcome::None;
        }
        // A lone control toggles, so Tab can leave the toast's Undo and let
        // its timer run again.
        if self.ids.len() == 1 && self.focused.is_some() {
            return Outcome::Chain(Box::new(focusable::unfocus()));
        }
        let next = match (self.focused, self.reverse) {
            (Some(index), true) => (index + self.ids.len() - 1) % self.ids.len(),
            (Some(index), false) => (index + 1) % self.ids.len(),
            (None, true) => self.ids.len() - 1,
            (None, false) => 0,
        };
        Outcome::Chain(Box::new(focusable::focus(self.ids[next].clone())))
    }
}

/// Focuses the first of `ids` unless one of them has the focus already.
pub(crate) fn hold(ids: [&'static str; 2]) -> impl iced::advanced::widget::Operation {
    Hold {
        ids: ids.map(iced::widget::Id::new),
        held: false,
    }
}

struct Hold {
    ids: [iced::widget::Id; 2],
    held: bool,
}

impl iced::advanced::widget::Operation for Hold {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn Focusable,
    ) {
        self.held |= state.is_focused() && id.is_some_and(|id| self.ids.contains(id));
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<()> {
        use iced::advanced::widget::operation::{Outcome, focusable};
        if self.held {
            Outcome::None
        } else {
            Outcome::Chain(Box::new(focusable::focus(self.ids[0].clone())))
        }
    }
}

struct FocusControl<'a, M, R: AdvancedRenderer = iced::Renderer> {
    content: Element<'a, M, iced::Theme, R>,
    enabled: bool,
    id: iced::widget::Id,
    on_press: M,
    mouse_focus: bool,
    leaves_submit: bool,
    /// Sent when X is pressed while this control has focus. The control
    /// owns the key, since a popup's own key handler can't tell which row
    /// is focused.
    exclude: Option<M>,
    /// Sent for the keys and click that open a context menu.
    menu: Option<M>,
    /// Left and Right press it as well, for a segment of two choices.
    arrows: bool,
    /// Up and Down press it as well, for a closed dropdown.
    opens: bool,
    /// With `arrows`, what Left sends instead of `on_press`, for a segment
    /// whose choices have an order.
    back: Option<M>,
    /// Sent for R while focused, and `delete` for Delete, for a row that
    /// can be renamed or deleted from the keyboard. Like `exclude`, the
    /// control owns the keys, since its popup can't tell which row is
    /// focused.
    rename: Option<M>,
    delete: Option<M>,
}

impl<'a, M, R: AdvancedRenderer> FocusControl<'a, M, R> {
    /// A control with no extra keys, arrows, or menu, which a click
    /// focuses too. Each constructor changes only what it adds.
    fn new(
        content: Element<'a, M, iced::Theme, R>,
        enabled: bool,
        id: impl Into<iced::widget::Id>,
        on_press: M,
    ) -> Self {
        Self {
            content,
            enabled,
            id: id.into(),
            on_press,
            mouse_focus: true,
            leaves_submit: false,
            exclude: None,
            menu: None,
            arrows: false,
            opens: false,
            back: None,
            rename: None,
            delete: None,
        }
    }
}

#[derive(Default)]
struct State {
    focused: bool,
    /// The control's id at the last diff. iced keeps state by place, so
    /// this tells when another control has taken the place.
    id: Option<iced::widget::Id>,
}

impl iced::advanced::widget::operation::Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<M, R> Widget<M, iced::Theme, R> for FocusControl<'_, M, R>
where
    M: Clone,
    R: AdvancedRenderer,
{
    crate::forward::forward_widget! {
        <M, iced::Theme, R> child:
        children, size, size_hint, layout, mouse_interaction, overlay
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            focused: false,
            id: Some(self.id.clone()),
        })
    }

    fn diff(&self, tree: &mut tree::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
        let state = tree.state.downcast_mut::<State>();
        if state.id.as_ref() != Some(&self.id) {
            // The next Enter would press a button nobody moved to.
            state.unfocus();
            state.id = Some(self.id.clone());
        }
        if !self.enabled {
            state.unfocus();
        }
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout<'_>,
        renderer: &R,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        if self.enabled {
            operation.focusable(
                Some(&self.id),
                layout.bounds(),
                tree.state.downcast_mut::<State>(),
            );
        } else {
            tree.state.downcast_mut::<State>().unfocus();
        }

        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(iced::touch::Event::FingerPressed { .. }) => {
                let focused = self.enabled && self.mouse_focus && cursor.is_over(layout.bounds());
                if state.focused != focused {
                    state.focused = focused;
                    shell.request_redraw();
                }
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key:
                    key @ iced::keyboard::Key::Named(
                        iced::keyboard::key::Named::Enter | iced::keyboard::key::Named::Space,
                    ),
                modifiers,
                repeat: false,
                ..
            }) if self.enabled
                && state.focused
                && !(self.leaves_submit
                    && crate::modifiers::primary(*modifiers)
                    && *key == iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)) =>
            {
                shell.publish(self.on_press.clone());
                shell.capture_event();
                return;
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key:
                    iced::keyboard::Key::Named(
                        named @ (iced::keyboard::key::Named::ArrowLeft
                        | iced::keyboard::key::Named::ArrowRight),
                    ),
                modifiers,
                repeat,
                ..
            }) if self.arrows
                && self.enabled
                && state.focused
                && !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
            {
                // A held key repeats, and a repeat must not slip through to
                // the library's selection, nor flip the layout back and forth.
                if !repeat {
                    let left = *named == iced::keyboard::key::Named::ArrowLeft;
                    shell.publish(match &self.back {
                        Some(back) if left => back.clone(),
                        _ => self.on_press.clone(),
                    });
                }
                shell.capture_event();
                return;
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key,
                modifiers,
                repeat: false,
                ..
            }) if match key.as_ref() {
                iced::keyboard::Key::Named(
                    iced::keyboard::key::Named::ArrowUp | iced::keyboard::key::Named::ArrowDown,
                ) => self.opens,
                // Space can arrive as text.
                iced::keyboard::Key::Character(" ") => true,
                _ => false,
            } && self.enabled
                && state.focused
                && !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
            {
                shell.publish(self.on_press.clone());
                shell.capture_event();
                return;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
                if self.enabled && cursor.is_over(layout.bounds()) =>
            {
                if let Some(menu) = &self.menu {
                    shell.publish(menu.clone());
                    shell.capture_event();
                    return;
                }
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(named),
                modifiers,
                repeat: false,
                ..
            }) if self.enabled
                && state.focused
                && !(modifiers.control() || modifiers.alt() || modifiers.logo())
                && match named {
                    iced::keyboard::key::Named::ContextMenu => true,
                    iced::keyboard::key::Named::F10 => modifiers.shift(),
                    _ => false,
                } =>
            {
                if let Some(menu) = &self.menu {
                    shell.publish(menu.clone());
                    shell.capture_event();
                    return;
                }
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Character(character),
                modifiers,
                repeat: false,
                ..
            }) if self.enabled
                && state.focused
                && character.eq_ignore_ascii_case("x")
                && !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
            {
                if let Some(exclude) = &self.exclude {
                    shell.publish(exclude.clone());
                    shell.capture_event();
                    return;
                }
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Character(character),
                modifiers,
                repeat: false,
                ..
            }) if self.enabled
                && state.focused
                && character.eq_ignore_ascii_case("r")
                && !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
            {
                if let Some(rename) = &self.rename {
                    shell.publish(rename.clone());
                    shell.capture_event();
                    return;
                }
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Delete),
                modifiers,
                repeat: false,
                ..
            }) if self.enabled
                && state.focused
                && !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
            {
                if let Some(delete) = &self.delete {
                    shell.publish(delete.clone());
                    shell.capture_event();
                    return;
                }
            }
            _ => {}
        }

        self.content.as_widget_mut().update(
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
        tree: &tree::Tree,
        renderer: &mut R,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let focused = self.enabled && tree.state.downcast_ref::<State>().focused;
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );

        if focused {
            draw_ring(renderer, layout.bounds(), theme);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Size;
    use iced::advanced::layout;
    use iced::keyboard::{self, Key, key::Named};

    /// Runs the real query the way the runtime does and returns every
    /// answer it gave.
    fn run_undo_focused(enabled: bool, focus: bool) -> Vec<bool> {
        let button = iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("Undo");
        let mut widget: Element<'_, crate::Message, iced::Theme, ()> = Element::new(
            FocusControl::new(button.into(), enabled, UNDO_ID, crate::Message::Undo),
        );
        let mut tree = tree::Tree::new(widget.as_widget());
        let bounds = Size::new(100.0, 32.0);
        let node =
            widget
                .as_widget_mut()
                .layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, bounds));
        if focus {
            tree.state.downcast_mut::<State>().focused = true;
        }
        let answers = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = answers.clone();
        let mut operation =
            iced::advanced::widget::operation::map(has_focus(UNDO_ID), move |value| {
                sink.lock().unwrap().push(value);
            });
        widget
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &(), &mut operation);
        let _ = iced::advanced::widget::Operation::finish(&operation);
        answers.lock().unwrap().to_vec()
    }

    #[test]
    fn the_undo_focus_query_answers_for_focused_unfocused_and_disabled() {
        assert_eq!(run_undo_focused(true, true), [true]);
        assert_eq!(run_undo_focused(true, false), [false]);
        // A disabled control does not register, and still gets an answer.
        assert_eq!(run_undo_focused(false, true), [false]);
    }

    #[test]
    fn focus_operation_registers_the_undo_id_and_enter_activates_it() {
        let button = iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("Undo")
            .on_press(crate::Message::Undo);
        let mut widget: Element<'_, crate::Message, iced::Theme, ()> = Element::new(
            FocusControl::new(button.into(), true, UNDO_ID, crate::Message::Undo),
        );
        let mut tree = tree::Tree::new(widget.as_widget());
        let bounds = Size::new(100.0, 32.0);
        let node =
            widget
                .as_widget_mut()
                .layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, bounds));
        let mut operation =
            iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new(UNDO_ID));
        widget
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &(), &mut operation);

        let event = key_event(Named::Enter);
        let mut messages = Vec::new();
        let status = {
            let mut shell = Shell::new(&mut messages);
            widget.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &(),
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &Rectangle::with_size(bounds),
            );
            shell.event_status()
        };

        assert!(matches!(messages.as_slice(), [crate::Message::Undo]));
        assert_eq!(status, iced::event::Status::Captured);
    }

    #[test]
    fn focused_space_activates_but_unfocused_space_does_not() {
        let button = iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("Undo")
            .on_press(crate::Message::Undo);
        let mut widget: Element<'_, crate::Message, iced::Theme, ()> = Element::new(
            FocusControl::new(button.into(), true, UNDO_ID, crate::Message::Undo),
        );
        let mut tree = tree::Tree::new(widget.as_widget());
        let bounds = Size::new(100.0, 32.0);
        let node =
            widget
                .as_widget_mut()
                .layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, bounds));
        let mut messages = Vec::new();
        {
            let mut shell = Shell::new(&mut messages);
            widget.as_widget_mut().update(
                &mut tree,
                &key_event(Named::Space),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &(),
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &Rectangle::with_size(bounds),
            );
        }
        assert!(messages.is_empty());

        tree.state.downcast_mut::<State>().focus();
        {
            let mut shell = Shell::new(&mut messages);
            widget.as_widget_mut().update(
                &mut tree,
                &key_event(Named::Space),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &(),
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &Rectangle::with_size(bounds),
            );
        }

        assert!(matches!(messages.as_slice(), [crate::Message::Undo]));
    }

    #[test]
    fn tab_cycles_only_dialog_controls_and_can_reach_undo() {
        use iced::advanced::widget::{Operation, operation::Outcome};
        let ids = [
            crate::SEARCH_ID,
            "remove-prefix",
            "remove-cancel",
            "remove-confirm",
            UNDO_ID,
        ];
        let mut states = ids.map(|_| State::default());
        states[0].focus();
        for (reverse, expected) in [
            (false, 1),
            (false, 2),
            (false, 3),
            (false, 1),
            (true, 3),
            (true, 2),
            (true, 1),
        ] {
            let mut operation = cycle(
                &["remove-prefix", "remove-cancel", "remove-confirm"],
                reverse,
            );
            for (id, state) in ids.iter().zip(&mut states) {
                operation.focusable(
                    Some(&iced::widget::Id::new(id)),
                    Rectangle::default(),
                    state,
                );
            }
            let Outcome::Chain(mut focus) = operation.finish() else {
                panic!("missing focus operation")
            };
            for (id, state) in ids.iter().zip(&mut states) {
                focus.focusable(
                    Some(&iced::widget::Id::new(id)),
                    Rectangle::default(),
                    state,
                );
            }
            assert_eq!(
                states.iter().position(Focusable::is_focused),
                Some(expected)
            );
        }
        let operation = cycle(&[UNDO_ID], false);
        let Outcome::Chain(mut focus) = operation.finish() else {
            panic!("missing Undo focus")
        };
        for (id, state) in ids.iter().zip(&mut states) {
            focus.focusable(
                Some(&iced::widget::Id::new(id)),
                Rectangle::default(),
                state,
            );
        }
        assert_eq!(states.iter().position(Focusable::is_focused), Some(4));
        let mut operation = cycle(&[UNDO_ID], false);
        for (id, state) in ids.iter().zip(&mut states) {
            operation.focusable(
                Some(&iced::widget::Id::new(id)),
                Rectangle::default(),
                state,
            );
        }
        let Outcome::Chain(mut unfocus) = operation.finish() else {
            panic!("missing Undo unfocus")
        };
        for (id, state) in ids.iter().zip(&mut states) {
            unfocus.focusable(
                Some(&iced::widget::Id::new(id)),
                Rectangle::default(),
                state,
            );
        }
        assert_eq!(states.iter().position(Focusable::is_focused), None);
    }

    #[test]
    fn dialog_controls_activate_their_own_messages_with_enter_and_space() {
        for (id, on_press) in [
            ("remove-prefix", crate::Message::RemovePrefix(true)),
            ("remove-cancel", crate::Message::CancelRemove),
            ("remove-confirm", crate::Message::ConfirmRemove),
            (
                "trash-cancel",
                crate::Message::Trash(crate::trash_page::Event::Dismiss),
            ),
            (
                "trash-confirm",
                crate::Message::Trash(crate::trash_page::Event::Confirm),
            ),
        ] {
            for key in [Named::Enter, Named::Space] {
                let button =
                    iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("control");
                let mut widget: Element<'_, crate::Message, iced::Theme, ()> =
                    Element::new(FocusControl::new(button.into(), true, id, on_press.clone()));
                let mut tree = tree::Tree::new(widget.as_widget());
                tree.state.downcast_mut::<State>().focus();
                let bounds = Size::new(100.0, 32.0);
                let node = widget.as_widget_mut().layout(
                    &mut tree,
                    &(),
                    &layout::Limits::new(Size::ZERO, bounds),
                );
                let mut messages = Vec::new();
                let mut shell = Shell::new(&mut messages);
                widget.as_widget_mut().update(
                    &mut tree,
                    &key_event(key),
                    Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &(),
                    &mut iced::advanced::clipboard::Null,
                    &mut shell,
                    &Rectangle::with_size(bounds),
                );
                assert_eq!(shell.event_status(), iced::event::Status::Captured);
                assert_eq!(format!("{messages:?}"), format!("[{on_press:?}]"));
            }
        }
    }

    fn key_event(key: Named) -> Event {
        key_with(key, keyboard::Modifiers::empty(), false)
    }

    fn key_with(key: Named, modifiers: keyboard::Modifiers, repeat: bool) -> Event {
        let key = Key::Named(key);
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat,
        })
    }

    /// A segment around a button, laid out in 64 x 32.
    fn segment_fixture() -> (
        Element<'static, crate::Message, iced::Theme, ()>,
        tree::Tree,
        layout::Node,
    ) {
        let button = iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("List")
            .on_press(crate::Message::Undo);
        let mut widget: Element<'_, crate::Message, iced::Theme, ()> = Element::new(FocusControl {
            mouse_focus: false,
            arrows: true,
            ..FocusControl::new(button.into(), true, "segment", crate::Message::Undo)
        });
        let mut tree = tree::Tree::new(widget.as_widget());
        let node = widget.as_widget_mut().layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, Size::new(64.0, 32.0)),
        );
        (widget, tree, node)
    }

    fn send(
        widget: &mut Element<'_, crate::Message, iced::Theme, ()>,
        tree: &mut tree::Tree,
        node: &layout::Node,
        cursor: mouse::Cursor,
        event: Event,
    ) -> (Vec<crate::Message>, iced::event::Status) {
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        widget.as_widget_mut().update(
            tree,
            &event,
            Layout::new(node),
            cursor,
            &(),
            &mut iced::advanced::clipboard::Null,
            &mut shell,
            &Rectangle::with_size(Size::new(64.0, 32.0)),
        );
        let status = shell.event_status();
        (messages, status)
    }

    #[test]
    fn a_focused_segment_presses_on_enter_space_left_and_right_and_keeps_them() {
        let (mut widget, mut tree, node) = segment_fixture();
        let none = mouse::Cursor::Unavailable;
        for key in [Named::ArrowLeft, Named::ArrowRight] {
            let (messages, status) = send(&mut widget, &mut tree, &node, none, key_event(key));
            assert!(messages.is_empty(), "unfocused, {key:?} is not its");
            assert_eq!(status, iced::event::Status::Ignored);
        }
        tree.state.downcast_mut::<State>().focus();
        for key in [
            Named::Enter,
            Named::Space,
            Named::ArrowLeft,
            Named::ArrowRight,
        ] {
            let (messages, status) = send(&mut widget, &mut tree, &node, none, key_event(key));
            assert!(
                matches!(messages.as_slice(), [crate::Message::Undo]),
                "{key:?}"
            );
            assert_eq!(status, iced::event::Status::Captured, "{key:?}");
        }
        // Up and Down are not the segment's.
        for key in [Named::ArrowUp, Named::ArrowDown] {
            let (messages, status) = send(&mut widget, &mut tree, &node, none, key_event(key));
            assert!(messages.is_empty());
            assert_eq!(status, iced::event::Status::Ignored);
        }
        // A held arrow is kept from the library but flips only once.
        let held = key_with(Named::ArrowRight, keyboard::Modifiers::empty(), true);
        let (messages, status) = send(&mut widget, &mut tree, &node, none, held);
        assert!(messages.is_empty());
        assert_eq!(status, iced::event::Status::Captured);
        // A shortcut with Ctrl is left to the app.
        let ctrl = key_with(Named::ArrowLeft, keyboard::Modifiers::CTRL, false);
        let (messages, status) = send(&mut widget, &mut tree, &node, none, ctrl);
        assert!(messages.is_empty());
        assert_eq!(status, iced::event::Status::Ignored);
    }

    #[test]
    fn an_ordered_segment_sends_back_for_left_and_forward_for_the_rest() {
        let button = iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("Side");
        let mut widget: Element<'_, crate::Message, iced::Theme, ()> = Element::new(FocusControl {
            mouse_focus: false,
            arrows: true,
            back: Some(crate::Message::Rebuild),
            ..FocusControl::new(button.into(), true, "ordered", crate::Message::Undo)
        });
        let mut tree = tree::Tree::new(widget.as_widget());
        tree.state.downcast_mut::<State>().focus();
        let node = widget.as_widget_mut().layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, Size::new(96.0, 32.0)),
        );
        let none = mouse::Cursor::Unavailable;
        for (named, expected) in [
            (Named::ArrowLeft, "[Rebuild]"),
            (Named::ArrowRight, "[Undo]"),
            (Named::Space, "[Undo]"),
            (Named::Enter, "[Undo]"),
        ] {
            let (messages, status) = send(&mut widget, &mut tree, &node, none, key_event(named));
            assert_eq!(format!("{messages:?}"), expected, "{named:?}");
            assert_eq!(status, iced::event::Status::Captured, "{named:?}");
        }
        // A held key sends nothing but is still kept from the library.
        let held = key_with(Named::ArrowLeft, keyboard::Modifiers::empty(), true);
        let (messages, status) = send(&mut widget, &mut tree, &node, none, held);
        assert!(messages.is_empty());
        assert_eq!(status, iced::event::Status::Captured);
    }

    #[test]
    fn a_plain_focus_control_leaves_the_arrows_alone() {
        let button = iced::widget::button::Button::<crate::Message, iced::Theme, ()>::new("Undo");
        let mut widget: Element<'_, crate::Message, iced::Theme, ()> = Element::new(FocusControl {
            mouse_focus: false,
            ..FocusControl::new(button.into(), true, "plain", crate::Message::Undo)
        });
        let mut tree = tree::Tree::new(widget.as_widget());
        tree.state.downcast_mut::<State>().focus();
        let node = widget.as_widget_mut().layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, Size::new(64.0, 32.0)),
        );
        let (messages, status) = send(
            &mut widget,
            &mut tree,
            &node,
            mouse::Cursor::Unavailable,
            key_event(Named::ArrowRight),
        );
        assert!(messages.is_empty());
        assert_eq!(status, iced::event::Status::Ignored);
    }

    #[test]
    fn a_click_presses_a_segment_but_never_focuses_it() {
        let (mut widget, mut tree, node) = segment_fixture();
        let mut operation =
            iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new("segment"));
        widget
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &(), &mut operation);
        assert!(tree.state.downcast_ref::<State>().focused, "Tab focuses it");

        // Text has no size without a real renderer, so aim at the laid-out
        // control rather than a fixed point.
        let over = mouse::Cursor::Available(Layout::new(&node).bounds().center());
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        for _ in 0..2 {
            let (mut messages, _) = send(&mut widget, &mut tree, &node, over, press.clone());
            assert!(!tree.state.downcast_ref::<State>().focused);
            messages.extend(send(&mut widget, &mut tree, &node, over, release.clone()).0);
            assert!(
                matches!(messages.as_slice(), [crate::Message::Undo]),
                "the click still reaches the segment"
            );
        }

        // Tab back to it, and Enter presses it.
        widget
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &(), &mut operation);
        assert!(tree.state.downcast_ref::<State>().focused);
        let (messages, _) = send(&mut widget, &mut tree, &node, over, key_event(Named::Enter));
        assert!(matches!(messages.as_slice(), [crate::Message::Undo]));
    }

    /// Focuses a control, puts one with `id` in its place, and says whether
    /// that has focus, then whether Enter presses it.
    fn replaced_by(id: &'static str, enabled: bool) -> (bool, bool) {
        let view = |id: &'static str, enabled, message| -> Element<'static, crate::Message> {
            control(iced::widget::button("Button").into(), enabled, id, message)
        };
        let size = Size::new(100.0, 40.0);
        let mut laid = crate::layout_probe::lay_out(view("save", true, crate::Message::Undo), size);
        laid.run(Box::new(
            iced::advanced::widget::operation::focusable::focus::<()>("save".into()),
        ));
        assert_eq!(laid.focused(), ["save".into()]);
        let next = view(id, enabled, crate::Message::Rebuild);
        let mut laid = crate::layout_probe::relay_out(next, laid.into_tree(), size);
        let focused = !laid.focused().is_empty();
        let (messages, _) = press(&mut laid, Named::Enter, keyboard::Modifiers::empty());
        (focused, !messages.is_empty())
    }

    #[test]
    fn a_control_that_takes_anothers_place_doesnt_take_its_focus() {
        assert_eq!(replaced_by("reload", true), (false, false));
        assert_eq!(replaced_by("reload", false), (false, false));
        // The same control with something else to send keeps it.
        assert_eq!(replaced_by("save", true), (true, true));
        assert_eq!(replaced_by("save", false), (false, false));
    }
}
