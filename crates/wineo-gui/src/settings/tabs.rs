//! The global page's tabs: a bar under the title, and the arrow keys that
//! move along it and between it and the page.

use iced::advanced::widget::operation::{Focusable, focusable};
use iced::advanced::widget::{Operation, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, mouse};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{Id, Space, button, container, row, stack, text};
use iced::{Bottom, Color, Element, Fill, Rectangle};

use super::{Event, Page};
use crate::language::tr;
use crate::theme::Palette;
use crate::ui::{BUTTON_HEIGHT, list_row_style};
use crate::{Message, focus_button};

/// The space on each side of a tab's label, which its underline keeps too.
pub(super) const LABEL_PADDING: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tab {
    #[default]
    General,
    Appearance,
    Controller,
    Stores,
    Advanced,
}

impl Tab {
    pub(crate) const ALL: [Self; 5] = [
        Self::General,
        Self::Appearance,
        Self::Controller,
        Self::Stores,
        Self::Advanced,
    ];

    pub(super) fn index(self) -> usize {
        match self {
            Self::General => 0,
            Self::Appearance => 1,
            Self::Controller => 2,
            Self::Stores => 3,
            Self::Advanced => 4,
        }
    }

    pub(crate) fn label(self) -> String {
        match self {
            Self::General => tr!("settings-tab-general"),
            Self::Appearance => tr!("settings-tab-appearance"),
            Self::Controller => tr!("settings-tab-controller"),
            Self::Stores => tr!("settings-tab-stores"),
            Self::Advanced => tr!("settings-tab-advanced"),
        }
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::General => "settings-tab-general",
            Self::Appearance => "settings-tab-appearance",
            Self::Controller => "settings-tab-controller",
            Self::Stores => "settings-tab-stores",
            Self::Advanced => "settings-tab-advanced",
        }
    }
}

impl Page {
    /// Whether the global page has `tab` on this platform.
    pub(crate) fn tab_shown(&self, tab: Tab) -> bool {
        tab != Tab::Stores || self.stores_shown()
    }

    pub(crate) fn shown_tabs(&self) -> Vec<Tab> {
        Tab::ALL
            .into_iter()
            .filter(|tab| self.tab_shown(*tab))
            .collect()
    }

    /// Remembers where `tab` is scrolled to. The view names the tab it was
    /// built for, since a switch can be handled before a scroll queued
    /// against the earlier view.
    pub(super) fn scrolled(&mut self, tab: Tab, offset: f32) {
        if self.global {
            self.scroll[tab.index()] = offset;
        }
    }

    /// Switching only changes what shows, so the draft and its count stay.
    pub(super) fn select_tab(&mut self, tab: Tab) -> super::Step {
        if !self.global || self.leave_prompt || self.tab == tab || !self.tab_shown(tab) {
            return super::Step::none();
        }
        self.tab = tab;
        self.close_menu();
        // The tabs share one scroll area, so each gets back where it was left.
        super::Step::task(iced::widget::operation::scroll_to(
            Id::new(super::view::SCROLL_ID),
            iced::widget::scrollable::AbsoluteOffset {
                x: 0.0,
                y: self.scroll[tab.index()],
            },
        ))
    }
}

/// The tab buttons, each with a 2 px underline along its bottom edge, as
/// wide as the label, that is primary on the selected tab and clear on the
/// others, so nothing shifts when it moves. They wrap onto more lines in a narrow window rather than
/// cutting a label short.
/// `active` is false while a prompt covers the page.
#[cfg(test)]
pub(super) fn bar(selected: Tab, active: bool, palette: Palette) -> Element<'static, Message> {
    bar_of(&Tab::ALL, selected, active, palette)
}

/// `bar` with only `shown`, the tabs this platform has.
pub(super) fn bar_of(
    shown: &[Tab],
    selected: Tab,
    active: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let mut tabs = row![].spacing(4);
    let mut ids = Vec::new();
    for &tab in shown {
        let on = tab == selected;
        let press = Message::Settings(Event::Tab(tab));
        let label = button(
            text(tab.label())
                .size(14)
                .center()
                .wrapping(text::Wrapping::None),
        )
        .height(BUTTON_HEIGHT)
        .padding([0.0, LABEL_PADDING])
        .on_press(press.clone())
        .style(move |_, status| {
            let mut style = list_row_style(palette, status);
            if !on && status == button::Status::Active {
                style.text_color = palette.muted;
            }
            style
        });
        // Laid over the button's bottom edge, since a fill-width bar in a
        // shrink-wide column would stretch to the whole row. It stops at the
        // label's padding: at full width its square ends ran into the
        // rounded corners of the focus ring.
        let underline = container(
            container(Space::new())
                .width(Fill)
                .height(2)
                .style(move |_| {
                    container::Style::default().background(if on {
                        palette.primary
                    } else {
                        Color::TRANSPARENT
                    })
                }),
        )
        .width(Fill)
        .height(Fill)
        .padding([0.0, LABEL_PADDING])
        .align_y(Bottom);
        tabs = tabs.push(focus_button::control(
            stack![label, underline].into(),
            true,
            tab.id(),
            press.clone(),
        ));
        ids.push((Id::new(tab.id()), press));
    }
    Element::new(Arrows {
        content: tabs.wrap().into(),
        active,
        tabs: ids,
    })
}

/// Left and Right on a focused tab select and focus its neighbor, stopping
/// at the ends like the choice lists, so the arrow never reaches the page.
struct Arrows<'a> {
    content: Element<'a, Message>,
    active: bool,
    /// The tabs in order: their ids and what selecting each sends.
    tabs: Vec<(Id, Message)>,
}

struct FocusedTab<'a> {
    tabs: &'a [(Id, Message)],
    found: Option<usize>,
}

impl Operation for FocusedTab<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused()
            && let Some(index) = self.tabs.iter().position(|(tab, _)| Some(tab) == id)
        {
            self.found = Some(index);
        }
    }
}

impl Widget<Message, iced::Theme, iced::Renderer> for Arrows<'_> {
    crate::forward::forward_widget! {
        <Message, iced::Theme, iced::Renderer> child:
        children, diff, size, size_hint, layout, operate, draw, mouse_interaction, overlay
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.active
            && let iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(named @ (Named::ArrowLeft | Named::ArrowRight)),
                modifiers,
                ..
            }) = event
            && !(modifiers.control() || modifiers.alt() || modifiers.logo())
        {
            let mut focused = FocusedTab {
                tabs: &self.tabs,
                found: None,
            };
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                layout,
                renderer,
                &mut focused,
            );
            if let Some(index) = focused.found {
                let next = if *named == Named::ArrowLeft {
                    index.checked_sub(1)
                } else {
                    Some(index + 1).filter(|next| *next < self.tabs.len())
                };
                if let Some(next) = next {
                    let (id, select) = &self.tabs[next];
                    self.content.as_widget_mut().operate(
                        &mut tree.children[0],
                        layout,
                        renderer,
                        &mut focusable::focus::<()>(id.clone()),
                    );
                    shell.publish(select.clone());
                    shell.request_redraw();
                }
                shell.capture_event();
                return;
            }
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
}

/// The page with its tabs. Down on a focused tab goes to the first control
/// after them, and Up on that control goes back to the selected tab, even
/// from a dropdown, which Up opens anywhere else. `tabs` is empty when the
/// page has none or a prompt covers it.
pub(super) fn with_page<'a>(
    page: Element<'a, Message>,
    tabs: &[Tab],
    selected: Tab,
) -> Element<'a, Message> {
    Element::new(TabsAndPage {
        content: page,
        tabs: tabs.iter().map(|tab| Id::new(tab.id())).collect(),
        selected: Id::new(selected.id()),
    })
}

struct TabsAndPage<'a> {
    content: Element<'a, Message>,
    tabs: Vec<Id>,
    selected: Id,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Tabs,
    /// The first control after the tabs.
    First,
}

/// Finds whether focus is on a tab or on the first control after them, and
/// whether there is such a control.
struct FindPlace<'a> {
    tabs: &'a [Id],
    focused: Option<Place>,
    has_first: bool,
}

impl Operation for FindPlace<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        let place = if id.is_some_and(|id| self.tabs.contains(id)) {
            Place::Tabs
        } else if !std::mem::replace(&mut self.has_first, true) {
            Place::First
        } else {
            return;
        };
        if state.is_focused() {
            self.focused = Some(place);
        }
    }
}

/// Focuses the first control after the tabs, which may have no id.
struct FocusFirst<'a> {
    tabs: &'a [Id],
    done: bool,
}

impl Operation for FocusFirst<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        let tab = id.is_some_and(|id| self.tabs.contains(id));
        if tab || std::mem::replace(&mut self.done, true) {
            state.unfocus();
        } else {
            state.focus();
        }
    }
}

impl Widget<Message, iced::Theme, iced::Renderer> for TabsAndPage<'_> {
    crate::forward::forward_widget! {
        <Message, iced::Theme, iced::Renderer> child:
        children, diff, size, size_hint, layout, operate, draw, mouse_interaction, overlay
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if !self.tabs.is_empty()
            && let iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(named @ (Named::ArrowUp | Named::ArrowDown)),
                modifiers,
                // A key held from an open list isn't for its control.
                repeat: false,
                ..
            }) = event
            && !(modifiers.control() || modifiers.alt() || modifiers.logo())
        {
            let content = self.content.as_widget_mut();
            let tree = &mut tree.children[0];
            let mut place = FindPlace {
                tabs: &self.tabs,
                focused: None,
                has_first: false,
            };
            content.operate(tree, layout, renderer, &mut place);
            let moved = match (named, place.focused) {
                (Named::ArrowDown, Some(Place::Tabs)) if place.has_first => {
                    let mut first = FocusFirst {
                        tabs: &self.tabs,
                        done: false,
                    };
                    content.operate(tree, layout, renderer, &mut first);
                    // The page may be scrolled past it.
                    shell.publish(Message::Settings(Event::ShowFocus));
                    true
                }
                (Named::ArrowUp, Some(Place::First)) => {
                    let mut tab = focusable::focus::<()>(self.selected.clone());
                    content.operate(tree, layout, renderer, &mut tab);
                    true
                }
                _ => false,
            };
            if moved {
                shell.request_redraw();
                shell.capture_event();
                return;
            }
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
}
