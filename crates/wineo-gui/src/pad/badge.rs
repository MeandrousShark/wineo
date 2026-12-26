//! A controller button's glyph as a badge on a panel button's top left
//! corner, and the ring around one that a controller has highlighted.
//! Neither is in the button's layout, so nothing moves or resizes as they
//! come and go, and the wrapper is there without one too: a click
//! whose press hides the hints would otherwise lose its button before the
//! release.

use iced::advanced::widget::{Operation, tree::Tree};
use iced::advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer};
use iced::{Element, Point, Rectangle, Renderer, Size, Theme};
use wineo_core::library::{PadAction, PadButton};

use super::Style;
use crate::theme::Palette;

/// How far left of its button a badge starts: half a small one's width, so
/// that one is centered on the corner.
const OUTSET: f32 = 10.0;

/// The panel's button for `action`, with `hint`'s badge when there is one,
/// and the ring when `highlighted`.
pub(crate) fn badge<'a, M: 'a>(
    content: Element<'a, M>,
    action: PadAction,
    hint: Option<(Style, PadButton)>,
    highlighted: bool,
    palette: Palette,
) -> Element<'a, M> {
    Element::new(Badge {
        content,
        action,
        highlighted,
        glyph: hint.map(|(style, button)| super::glyph::glyph_view(style, button, palette, 1.0)),
        place: None,
    })
}

struct Badge<'a, M> {
    content: Element<'a, M>,
    action: PadAction,
    highlighted: bool,
    glyph: Option<Element<'a, M>>,
    /// The glyph's layout from the button's corner, kept here so what walks
    /// the panel's layout finds the button alone. None without a glyph, or
    /// when it has no room.
    place: Option<layout::Node>,
}

/// Where a badge `width` wide starts, from the left of `action`'s button. It
/// moves further left when it would pass the panel's edge. None when it
/// would leave the room it has.
pub(crate) fn start(action: PadAction, button: f32, width: f32) -> Option<f32> {
    let edge = match action {
        PadAction::Confirm => return Some(-OUTSET),
        PadAction::Favorite => crate::panel::HEADER_MARGIN,
        _ => crate::panel::CLOSE_MARGIN,
    };
    let start = (button + edge - width).min(-OUTSET);
    // The title is on the star's left.
    (action != PadAction::Favorite || start >= -crate::panel::STAR_GAP).then_some(start)
}

impl<M> Widget<M, Theme, Renderer> for Badge<'_, M> {
    crate::forward::forward_widget! {
        <M, Theme, Renderer> child:
        size, size_hint, update, mouse_interaction, overlay
    }

    fn children(&self) -> Vec<Tree> {
        std::iter::once(&self.content)
            .chain(&self.glyph)
            .map(Tree::new)
            .collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let children: Vec<_> = std::iter::once(&self.content).chain(&self.glyph).collect();
        tree.diff_children(&children);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let button = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        self.place = self.glyph.as_mut().and_then(|glyph| {
            let node = glyph.as_widget_mut().layout(
                &mut tree.children[1],
                renderer,
                &layout::Limits::new(Size::ZERO, Size::INFINITE),
            );
            let size = node.size();
            let x = start(self.action, button.size().width, size.width)?;
            Some(node.move_to(Point::new(x, -size.height / 2.0)))
        });
        button
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
        // So the translation sweep reads a label's word, as in the bar.
        if let (Some(glyph), Some(place)) = (&mut self.glyph, &self.place) {
            let place = Layout::with_offset(layout.position() - Point::ORIGIN, place);
            glyph
                .as_widget_mut()
                .operate(&mut tree.children[1], place, renderer, operation);
        }
    }

    fn draw(
        &self,
        tree: &Tree,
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
        if self.highlighted {
            crate::focus_button::draw_ring(renderer, layout.bounds(), theme);
        }
        let (Some(glyph), Some(place)) = (&self.glyph, &self.place) else {
            return;
        };
        let place = Layout::with_offset(layout.position() - Point::ORIGIN, place);
        // Whole or not at all, and not on a button scrolled partly away.
        if !layout.bounds().union(&place.bounds()).is_within(viewport) {
            return;
        }
        // A layer of its own, since a button's text and icon draw above any
        // quad or icon of the layer they're in.
        renderer.with_layer(*viewport, |renderer| {
            glyph.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                place,
                mouse::Cursor::Unavailable,
                viewport,
            );
        });
    }
}
