//! The methods a wrapper widget passes straight to the one it wraps.

/// Inside a wrapper's `impl Widget`, writes the listed methods as plain
/// forwards to `self.content`. `shared` hands the content the wrapper's own
/// tree, for a wrapper with no state of its own; `child` hands it
/// `tree.children[0]`.
///
/// Every method is listed because iced has a default for most of them: one
/// that's neither listed nor written out compiles and takes iced's. A
/// wrapper without `size_hint`, for one, hints its `size`, not its content's
/// hint. `child` has no `tag` or `state`, which are the wrapper's to say.
macro_rules! forward_widget {
    (<$message:ty, $theme:ty, $renderer:ty> $tree:ident: $($method:ident),+ $(,)?) => {
        $($crate::forward::forward_widget! {
            @$method $tree <$message, $theme, $renderer>
        })+
    };

    (@tree shared $tree:ident) => { $tree };
    (@tree child $tree:ident) => { &$tree.children[0] };
    (@tree_mut shared $tree:ident) => { $tree };
    (@tree_mut child $tree:ident) => { &mut $tree.children[0] };

    (@tag shared $($types:tt)*) => {
        fn tag(&self) -> iced::advanced::widget::tree::Tag {
            self.content.as_widget().tag()
        }
    };
    (@state shared $($types:tt)*) => {
        fn state(&self) -> iced::advanced::widget::tree::State {
            self.content.as_widget().state()
        }
    };
    (@children shared $($types:tt)*) => {
        fn children(&self) -> Vec<iced::advanced::widget::Tree> {
            self.content.as_widget().children()
        }
    };
    (@children child $($types:tt)*) => {
        fn children(&self) -> Vec<iced::advanced::widget::Tree> {
            vec![iced::advanced::widget::Tree::new(&self.content)]
        }
    };
    (@diff shared $($types:tt)*) => {
        fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
            self.content.as_widget().diff(tree);
        }
    };
    (@diff child $($types:tt)*) => {
        fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
            tree.diff_children(std::slice::from_ref(&self.content));
        }
    };
    (@size $tree:ident $($types:tt)*) => {
        fn size(&self) -> iced::Size<iced::Length> {
            self.content.as_widget().size()
        }
    };
    (@size_hint $tree:ident $($types:tt)*) => {
        fn size_hint(&self) -> iced::Size<iced::Length> {
            self.content.as_widget().size_hint()
        }
    };
    (@layout $tree:ident <$message:ty, $theme:ty, $renderer:ty>) => {
        fn layout(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            renderer: &$renderer,
            limits: &iced::advanced::layout::Limits,
        ) -> iced::advanced::layout::Node {
            self.content.as_widget_mut().layout(
                $crate::forward::forward_widget!(@tree_mut $tree tree),
                renderer,
                limits,
            )
        }
    };
    (@operate $tree:ident <$message:ty, $theme:ty, $renderer:ty>) => {
        fn operate(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            renderer: &$renderer,
            operation: &mut dyn iced::advanced::widget::Operation,
        ) {
            self.content.as_widget_mut().operate(
                $crate::forward::forward_widget!(@tree_mut $tree tree),
                layout,
                renderer,
                operation,
            );
        }
    };
    (@update $tree:ident <$message:ty, $theme:ty, $renderer:ty>) => {
        fn update(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            event: &iced::Event,
            layout: iced::advanced::Layout<'_>,
            cursor: iced::advanced::mouse::Cursor,
            renderer: &$renderer,
            clipboard: &mut dyn iced::advanced::Clipboard,
            shell: &mut iced::advanced::Shell<'_, $message>,
            viewport: &iced::Rectangle,
        ) {
            self.content.as_widget_mut().update(
                $crate::forward::forward_widget!(@tree_mut $tree tree),
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    };
    (@draw $tree:ident <$message:ty, $theme:ty, $renderer:ty>) => {
        fn draw(
            &self,
            tree: &iced::advanced::widget::Tree,
            renderer: &mut $renderer,
            theme: &$theme,
            style: &iced::advanced::renderer::Style,
            layout: iced::advanced::Layout<'_>,
            cursor: iced::advanced::mouse::Cursor,
            viewport: &iced::Rectangle,
        ) {
            self.content.as_widget().draw(
                $crate::forward::forward_widget!(@tree $tree tree),
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        }
    };
    (@mouse_interaction $tree:ident <$message:ty, $theme:ty, $renderer:ty>) => {
        fn mouse_interaction(
            &self,
            tree: &iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'_>,
            cursor: iced::advanced::mouse::Cursor,
            viewport: &iced::Rectangle,
            renderer: &$renderer,
        ) -> iced::advanced::mouse::Interaction {
            self.content.as_widget().mouse_interaction(
                $crate::forward::forward_widget!(@tree $tree tree),
                layout,
                cursor,
                viewport,
                renderer,
            )
        }
    };
    (@overlay $tree:ident <$message:ty, $theme:ty, $renderer:ty>) => {
        fn overlay<'a>(
            &'a mut self,
            tree: &'a mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout<'a>,
            renderer: &$renderer,
            viewport: &iced::Rectangle,
            translation: iced::Vector,
        ) -> Option<iced::advanced::overlay::Element<'a, $message, $theme, $renderer>> {
            self.content.as_widget_mut().overlay(
                $crate::forward::forward_widget!(@tree_mut $tree tree),
                layout,
                renderer,
                viewport,
                translation,
            )
        }
    };
}
pub(crate) use forward_widget;
