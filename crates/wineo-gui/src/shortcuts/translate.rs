//! What macOS sends that iced's widgets would misread, put right before any
//! of them sees it.

use iced::advanced::{
    Clipboard, Layout, Renderer as AdvancedRenderer, Shell, Widget, layout, mouse, overlay,
    renderer, widget::tree,
};
use iced::keyboard::{self, Modifiers};
use iced::{Element, Event, Length, Rectangle, Size, Vector};

use crate::modifiers::Keys;

/// The window's root. macOS reports the plain letter as the text of a press
/// with Cmd held, which a focused field would type, and a Ctrl-click as a
/// left press. Everywhere else `content` is left as it is.
pub(crate) fn for_platform<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    keys: Keys,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: AdvancedRenderer + 'a,
{
    if keys.macos() {
        Element::new(Translated { content, keys })
    } else {
        content
    }
}

#[derive(Debug, Default)]
struct State {
    held: Modifiers,
    /// The last left press was a Ctrl-click, so its release is a right one
    /// even if Ctrl came up first. An overlay and the page under it can both
    /// see one release, so only the next press clears this.
    secondary: bool,
}

/// `event` as the widgets should see it, or None to pass it on as it is.
fn translate(keys: Keys, state: &mut State, event: &Event) -> Option<Event> {
    match event {
        Event::Keyboard(keyboard::Event::ModifiersChanged(held)) => {
            state.held = *held;
            None
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers,
            text: Some(_),
            repeat,
        }) if keys.primary(*modifiers) => Some(Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: modified_key.clone(),
            physical_key: *physical_key,
            location: *location,
            modifiers: *modifiers,
            text: None,
            repeat: *repeat,
        })),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            state.secondary = state.held.control();
            state
                .secondary
                .then_some(Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Right,
                )))
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.secondary => Some(
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
        ),
        _ => None,
    }
}

struct Translated<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    keys: Keys,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Translated<'_, Message, Theme, Renderer>
where
    Renderer: AdvancedRenderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<tree::Tree> {
        vec![tree::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut tree::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut tree::Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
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
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let translated = translate(self.keys, tree.state.downcast_mut(), event);
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            translated.as_ref().unwrap_or(event),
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
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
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
        tree: &tree::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut tree::Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        let state = tree.state.downcast_mut();
        let content = self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )?;
        Some(overlay::Element::new(Box::new(Overlaid {
            content,
            keys: self.keys,
            state,
        })))
    }
}

/// An overlay hears events before the root widget does and without passing
/// through it, and one of them holds the search field.
struct Overlaid<'a, Message, Theme, Renderer> {
    content: overlay::Element<'a, Message, Theme, Renderer>,
    keys: Keys,
    state: &'a mut State,
}

impl<Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for Overlaid<'_, Message, Theme, Renderer>
where
    Renderer: AdvancedRenderer,
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.content.as_overlay_mut().layout(renderer, bounds)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.content
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_overlay_mut()
            .operate(layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let translated = translate(self.keys, self.state, event);
        self.content.as_overlay_mut().update(
            translated.as_ref().unwrap_or(event),
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
        );
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }

    // A nested overlay is hosted by iced itself, so it needs its own wrapper.
    fn overlay<'b>(
        &'b mut self,
        layout: Layout<'b>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let content = self.content.as_overlay_mut().overlay(layout, renderer)?;
        Some(overlay::Element::new(Box::new(Overlaid {
            content,
            keys: self.keys,
            state: self.state,
        })))
    }

    fn index(&self) -> f32 {
        self.content.as_overlay().index()
    }
}

#[cfg(test)]
pub(crate) mod tests;
