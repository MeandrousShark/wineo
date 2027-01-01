//! The lookup bar's strip: the dot, bar, count, and Hide on one line when
//! they fit, and otherwise no dot, the count and Hide on a line, and the bar
//! across the whole line under them. Like the toolbar's fold, it's decided at
//! layout from what the parts measure, so the language and the count both
//! move the switch.

use iced::advanced::{
    Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer,
    widget::{Operation, tree::Tree},
};
use iced::{Element, Event, Length, Rectangle, Size, Vector};

use crate::Message;

const DOT_GAP: f32 = 10.0;
const COUNT_GAP: f32 = 8.0;
const HIDE_GAP: f32 = 12.0;
const LINE_GAP: f32 = 8.0;

/// `track` has to fill the width it's given.
pub(super) fn row<'a>(
    mark: Element<'a, Message>,
    track: Element<'a, Message>,
    count: Element<'a, Message>,
    hide: Element<'a, Message>,
) -> Element<'a, Message> {
    Element::new(Bar {
        children: [mark, track, count, hide],
    })
}

struct Bar<'a> {
    children: [Element<'a, Message>; 4],
}

impl Widget<Message, iced::Theme, iced::Renderer> for Bar<'_> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let room = limits.max().width;
        let height = limits.max().height;
        let up_to = |width| layout::Limits::new(Size::ZERO, Size::new(width, height));
        let [mark, track, count, hide] = &mut self.children;
        let [mark_tree, track_tree, count_tree, hide_tree] = &mut tree.children[..] else {
            unreachable!("four children")
        };
        let mut dot = |limits| mark.as_widget_mut().layout(mark_tree, renderer, &limits);
        let full_dot = dot(up_to(room));
        // Unbounded, so it measures as one line, and never wraps.
        let count = count
            .as_widget_mut()
            .layout(count_tree, renderer, &up_to(f32::INFINITY));
        let hide = hide
            .as_widget_mut()
            .layout(hide_tree, renderer, &up_to(room));
        let (mark_size, count_size, hide_size) = (full_dot.size(), count.size(), hide.size());
        let words = count_size.width + HIDE_GAP + hide_size.width;
        let before_count = mark_size.width + DOT_GAP + crate::progress::LENGTH + COUNT_GAP;
        let one_line = before_count + words <= room + 0.01;
        // Laid out in no room, so it has no size and isn't drawn.
        let mark = if one_line {
            full_dot
        } else {
            dot(layout::Limits::new(Size::ZERO, Size::ZERO))
        };
        let track_room = if one_line {
            crate::progress::LENGTH
        } else {
            room
        };
        let track = track
            .as_widget_mut()
            .layout(track_tree, renderer, &up_to(track_room));
        let track_size = track.size();
        let end = room - hide_size.width;
        let (total, nodes) = if one_line {
            let total = [mark_size, track_size, count_size, hide_size]
                .iter()
                .fold(0.0, |tallest: f32, size| tallest.max(size.height));
            let middle = |size: Size| (total - size.height) / 2.0;
            let nodes = vec![
                mark.move_to((0.0, middle(mark_size))),
                track.move_to((mark_size.width + DOT_GAP, middle(track_size))),
                count.move_to((before_count, middle(count_size))),
                hide.move_to((end, middle(hide_size))),
            ];
            (total, nodes)
        } else {
            // Below the minimum window size, as a tiling compositor can force,
            // the longest translations can't keep Hide beside the count.
            let (count_y, track_y, hide_y, total) = if words <= room + 0.01 {
                let line = count_size.height.max(hide_size.height);
                let track_y = line + LINE_GAP;
                (
                    (line - count_size.height) / 2.0,
                    track_y,
                    (line - hide_size.height) / 2.0,
                    track_y + track_size.height,
                )
            } else {
                let track_y = count_size.height + LINE_GAP;
                let hide_y = track_y + track_size.height + LINE_GAP;
                (0.0, track_y, hide_y, hide_y + hide_size.height)
            };
            let nodes = vec![
                mark,
                track.move_to((0.0, track_y)),
                count.move_to((0.0, count_y)),
                hide.move_to((end, hide_y)),
            ];
            (total, nodes)
        };
        layout::Node::with_children(Size::new(room, total), nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, state), layout)| {
                    child
                        .as_widget_mut()
                        .operate(state, layout, renderer, operation);
                });
        });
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
        for ((child, tree), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, tree), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((child, tree), layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            // Leaves out the narrow layout's dot.
            .filter(|(_, layout)| layout.bounds().intersects(viewport))
        {
            child
                .as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
