//! The toolbar's More button and its menu, which hold the controls a narrow
//! toolbar folds away. Each row sends what its toolbar control sends.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Column, Space, button, column, container, row, text};
use iced::{Center, Element, Fill, Point, Rectangle, Task};

use crate::grid::{ACTION_MENU_DIVIDER, ACTION_MENU_PADDING, ACTION_MENU_SPACING, menu_position};
use crate::grid_motion::ViewLayout;
use crate::language::tr;
use crate::library_menu::{check_box, icon, menu_row};
use crate::toolbar_squeeze::{Control, Fit, Folds};
use crate::{App, Message, focus_button, ui, zoom_control};

pub(crate) const MORE_ID: &str = "library-more";
pub(crate) const FILTERS_ID: &str = "library-more-filters";
pub(crate) const RANDOM_ID: &str = "library-more-random";
pub(crate) const LAYOUT_ID: &str = "library-more-layout";
pub(crate) const ZOOM_ID: &str = "library-more-zoom";
pub(crate) const TITLES_ID: &str = "library-more-titles";
pub(crate) fn label() -> String {
    tr!("toolbar-more")
}
pub(crate) const WIDTH: f32 = crate::grid::ACTION_MENU_WIDTH;

/// Three dots in a row.
const DOTS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="3" cy="8" r="1.4" fill="#000"/><circle cx="8" cy="8" r="1.4" fill="#000"/><circle cx="13" cy="8" r="1.4" fill="#000"/></svg>"##;

#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// A click, Enter, or Space on More, which opens the menu under it once
    /// its bounds are found.
    ToggleMenu,
    /// More's bounds, found for the open request with this number.
    OpenUnder(u64, Option<Rectangle>),
    /// A click outside the menu.
    CloseMenu,
    /// The toolbar's laid out folds and search, when they change.
    Fitted(Fit),
    /// The Filters row, which opens the Filters popup under More.
    OpenFilters,
    /// The Pick one at random row.
    Pick,
    /// The Menu key or Shift+F10 on that row, for the dice's options.
    RandomOptions,
    /// The focused control, found once nothing is folded any more, which
    /// closes the open menu.
    Unfolded(Option<iced::widget::Id>),
}

impl Event {
    /// Input from the controls, which an overlay or dialog blocks.
    pub(crate) fn is_input(&self) -> bool {
        // The reply always arrives so it can clear its request, and the
        // folds follow the layout whatever is open.
        !matches!(
            self,
            Self::OpenUnder(..) | Self::Fitted(_) | Self::Unfolded(_)
        )
    }
}

/// The toolbar focus control a folded control has there.
fn toolbar_id(control: Control) -> &'static str {
    match control {
        Control::Filters => crate::filter_control::FILTER_BUTTON_ID,
        Control::Dice => crate::random_pick::BUTTON_ID,
        Control::Layout => crate::layout_switch::ID,
        Control::Zoom => zoom_control::SLIDER_ID,
        Control::Titles => zoom_control::POSTER_ONLY_ID,
    }
}

/// The point that puts a menu `width` wide a small gap under `button`,
/// right edges aligned. `menu_position` offsets the point by 4 px each way.
pub(crate) fn anchor_under_right(button: Rectangle, width: f32) -> Point {
    Point::new(
        button.x + button.width - width - 4.0,
        button.y + button.height,
    )
}

impl App {
    /// The menu shows only over the Library itself.
    pub(crate) fn more_menu_shown(&self) -> bool {
        self.more_menu
            && self.section == crate::sidebar::Section::Library
            && !self.panel_hidden()
            && self.hook_stop_confirm.is_none()
    }

    /// The More menu is up and takes its rows' input, which the menu guard
    /// on the layout switch and zoom would otherwise refuse.
    pub(crate) fn more_menu_input(&self) -> bool {
        self.more_menu_shown() && !self.exiting && !self.closing
    }

    /// Zoom input the More menu's slider and Hide titles row send. The
    /// zoom keys stay off while it's open, like under any other menu.
    pub(crate) fn more_menu_zoom(&self, event: &crate::zoom::Event) -> bool {
        use crate::zoom::Event as Zoom;
        self.more_menu_input()
            && self.layout == ViewLayout::Grid
            && matches!(
                event,
                Zoom::Step(_)
                    | Zoom::Drag(_)
                    | Zoom::DragEnded
                    | Zoom::Wheel(_)
                    | Zoom::TogglePosterOnly
            )
    }

    /// Where focus goes back to from the Filters popup: its button, or
    /// More while it's folded.
    pub(crate) fn filters_home(&self) -> &'static str {
        self.home(Control::Filters)
    }

    /// Where focus goes back to from the dice's menu.
    pub(crate) fn dice_home(&self) -> &'static str {
        self.home(Control::Dice)
    }

    fn home(&self, control: Control) -> &'static str {
        if self.toolbar_folds.contains(control) {
            MORE_ID
        } else {
            toolbar_id(control)
        }
    }

    /// The menu's rows, in toolbar order: what's folded, or while it's
    /// open what was folded since it opened, so a row in use never leaves
    /// under the pointer or the keys. Zoom and Hide titles show only in the
    /// grid, as on the toolbar.
    fn more_controls(&self) -> impl Iterator<Item = Control> + '_ {
        let rows = if self.more_menu {
            self.more_rows
        } else {
            self.toolbar_folds
        };
        rows.iter().filter(|control| {
            self.layout == ViewLayout::Grid || !matches!(control, Control::Zoom | Control::Titles)
        })
    }

    /// The menu's focusable rows, in order. A dice row with nothing to pick
    /// from is off, like the dice.
    pub(crate) fn more_ids(&self) -> Vec<&'static str> {
        self.more_controls()
            .filter(|control| *control != Control::Dice || self.random_enabled())
            .map(row_id)
            .collect()
    }
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::ToggleMenu => {
            if app.more_menu || app.more_opening.pending.is_some() {
                app.more_opening.cancel();
                app.more_menu = false;
                return Task::none();
            }
            crate::library_menu::request_bounds(
                &mut app.more_opening,
                MORE_ID,
                |request, bounds| Message::More(Event::OpenUnder(request, bounds)),
            )
        }
        Event::OpenUnder(request, bounds) => {
            if !app.more_opening.answer(request) || !app.library_menu_may_open() {
                return Task::none();
            }
            match bounds {
                Some(bounds) => open_menu(app, anchor_under_right(bounds, WIDTH)),
                None => Task::none(),
            }
        }
        Event::CloseMenu => {
            app.more_opening.cancel();
            app.more_menu = false;
            Task::none()
        }
        Event::Fitted(fit) => {
            // The filter tab reads the folds too, so it can trail this by a
            // frame, which is only cosmetic.
            app.search_icon = fit.search_icon;
            // The field is back in the toolbar, with its text and focus.
            if !fit.search_icon {
                app.search_open = false;
            }
            // A folded slider gets no more events, so a drag on it ends
            // here, saving where it was.
            let ended = if fit.folds.contains(Control::Zoom)
                && !app.toolbar_folds.contains(Control::Zoom)
                && app.zooming.dragging()
            {
                app.end_zoom_drag()
            } else {
                Task::none()
            };
            Task::batch([ended, folded(app, fit.folds)])
        }
        Event::Unfolded(focused) => {
            // Something folded again before the reply, so More is back.
            if !app.more_menu || !app.toolbar_folds.is_empty() {
                return Task::none();
            }
            app.more_menu = false;
            // Focus goes to the control whose row had it, or else the
            // first one back on the toolbar.
            let row = focused.and_then(|focused| {
                app.more_rows
                    .iter()
                    .find(|control| iced::widget::Id::new(row_id(*control)) == focused)
            });
            match row.or_else(|| app.more_rows.iter().next()) {
                Some(control) => {
                    iced::widget::operation::focus(iced::widget::Id::new(toolbar_id(control)))
                }
                None => Task::none(),
            }
        }
        Event::OpenFilters => {
            if !app.more_menu_shown() {
                return Task::none();
            }
            app.more_menu = false;
            crate::filter_control::update(app, crate::filter_control::Event::ToggleMenu)
        }
        Event::Pick => {
            if !app.more_menu_shown() {
                return Task::none();
            }
            app.more_menu = false;
            // The row is gone, so focus goes back to More, as the dice
            // keeps it after its own pick. The pick goes through the app's
            // update, so whatever blocks the dice blocks the row too.
            let focus = iced::widget::operation::focus(iced::widget::Id::new(MORE_ID));
            Task::batch([
                focus,
                app.update(Message::Random(crate::random_pick::Event::Pick)),
            ])
        }
        Event::RandomOptions => {
            if !app.more_menu_shown() {
                return Task::none();
            }
            app.more_menu = false;
            app.update(Message::Random(crate::random_pick::Event::OpenMenu))
        }
    }
}

/// The toolbar laid out with new folds. An open menu gains the rows of
/// controls that just folded and keeps the rest; once nothing is folded
/// More is gone, so the menu closes once it's found which row had focus.
fn folded(app: &mut App, folds: Folds) -> Task<Message> {
    app.toolbar_folds = folds;
    if !app.more_menu {
        return Task::none();
    }
    for control in folds.iter() {
        app.more_rows = app.more_rows.with(control);
    }
    if !folds.is_empty() {
        return Task::none();
    }
    iced::advanced::widget::operate(focused_id())
        .map(|focused| Message::More(Event::Unfolded(focused)))
}

/// The id of the focused control, or None, always answering.
pub(crate) fn focused_id() -> impl iced::advanced::widget::Operation<Option<iced::widget::Id>> {
    struct Focused(Option<iced::widget::Id>);

    impl iced::advanced::widget::Operation<Option<iced::widget::Id>> for Focused {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(
                &mut dyn iced::advanced::widget::Operation<Option<iced::widget::Id>>,
            ),
        ) {
            operate(self);
        }

        fn focusable(
            &mut self,
            id: Option<&iced::widget::Id>,
            _bounds: Rectangle,
            state: &mut dyn iced::advanced::widget::operation::Focusable,
        ) {
            if state.is_focused() {
                self.0 = id.cloned();
            }
        }

        fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<iced::widget::Id>> {
            iced::advanced::widget::operation::Outcome::Some(self.0.clone())
        }
    }

    Focused(None)
}

/// The menu row a folded control has.
fn row_id(control: Control) -> &'static str {
    match control {
        Control::Filters => FILTERS_ID,
        Control::Dice => RANDOM_ID,
        Control::Layout => LAYOUT_ID,
        Control::Zoom => ZOOM_ID,
        Control::Titles => TITLES_ID,
    }
}

fn open_menu(app: &mut App, position: Point) -> Task<Message> {
    app.close_library_menus();
    app.more_menu = true;
    app.more_rows = app.toolbar_folds;
    app.more_menu_position = position;
    // Focus moves into the menu, so a second Enter or Space acts on a row
    // instead of closing it again.
    match app.more_ids().first() {
        Some(first) => iced::widget::operation::focus(iced::widget::Id::new(first)),
        None => Task::none(),
    }
}

/// Keys while the menu is open: Escape closes it and gives More its focus
/// back, Tab and the up and down arrows move through its rows, and the rows
/// take Enter, Space, Left, and Right themselves. Nothing else reaches the
/// grid behind it.
pub(crate) fn key(app: &mut App, key: &Key, modifiers: Modifiers) -> Task<Message> {
    match key {
        Key::Named(Named::Escape) => {
            app.more_menu = false;
            iced::widget::operation::focus(iced::widget::Id::new(MORE_ID))
        }
        Key::Named(Named::Tab | Named::ArrowDown | Named::ArrowUp) => {
            let reverse = *key == Key::Named(Named::ArrowUp)
                || (*key == Key::Named(Named::Tab) && modifiers.shift());
            iced::advanced::widget::operate(focus_button::cycle(&app.more_ids(), reverse)).discard()
        }
        _ => Task::none(),
    }
}

/// The More button, at the end of the toolbar while anything is folded. It
/// shows the selected look while its menu is open.
pub(crate) fn toolbar(app: &App) -> Element<'_, Message> {
    let palette = app.palette;
    let open = app.more_menu;
    let more = button(container(icon(DOTS, palette.foreground, 16.0)).center(Fill))
        .width(ui::BUTTON_HEIGHT)
        .height(ui::BUTTON_HEIGHT)
        .padding(0)
        .on_press(Message::More(Event::ToggleMenu))
        .style(move |_, status| {
            let mut style = ui::secondary_style(palette, status);
            if open {
                style.background = Some(
                    palette
                        .primary
                        .scale_alpha(zoom_control::selected_tint(status))
                        .into(),
                );
                style.border = style.border.color(palette.primary);
            }
            style
        });
    focus_button::control(
        zoom_control::with_tooltip(more.into(), label(), palette),
        true,
        MORE_ID,
        Message::More(Event::ToggleMenu),
    )
}

/// A row that isn't a button: its label, with its control at the right.
fn control_row(label: String, control: Element<'_, Message>) -> Element<'_, Message> {
    container(
        row![text(label).size(14).width(Fill), control]
            .spacing(8)
            .align_y(Center),
    )
    .height(ui::BUTTON_HEIGHT)
    .center_y(ui::BUTTON_HEIGHT)
    .padding([0, 10])
    .into()
}

impl App {
    /// The open More menu over the page, under More with right edges
    /// aligned.
    pub(crate) fn more_menu_view(&self) -> [Element<'_, Message>; 2] {
        let palette = self.palette;
        let shown: Vec<Control> = self.more_controls().collect();
        let mut dividers = 0;
        // A slot for every control, empty when it isn't folded, so a row
        // keeps its focus when another folds in above it.
        let rows = Control::ALL.map(|control| -> Element<'_, Message> {
            let Some(place) = shown.iter().position(|found| *found == control) else {
                return Space::new().into();
            };
            let item = match control {
                Control::Filters => menu_row(
                    row![
                        text(crate::filter_control::button_label(self))
                            .size(14)
                            .width(Fill),
                        icon(crate::sections::CHEVRON_RIGHT, palette.muted, 16.0),
                    ]
                    .spacing(6)
                    .align_y(Center)
                    .into(),
                    palette,
                    false,
                    FILTERS_ID,
                    Message::More(Event::OpenFilters),
                ),
                Control::Dice => self.random_row(),
                Control::Layout => control_row(
                    tr!("toolbar-more-layout"),
                    crate::layout_switch::segment(self, LAYOUT_ID),
                ),
                Control::Zoom => {
                    control_row(tr!("toolbar-zoom"), zoom_control::slider(self, ZOOM_ID))
                }
                // A check row like the dice menu's, checked while titles
                // are hidden.
                Control::Titles => menu_row(
                    row![
                        check_box(self.poster_only, palette),
                        text(tr!("toolbar-hide-titles")).size(14),
                    ]
                    .spacing(8)
                    .align_y(Center)
                    .into(),
                    palette,
                    false,
                    TITLES_ID,
                    Message::Zoom(crate::zoom::Event::TogglePosterOnly),
                ),
            };
            let divider = control == Control::Titles && place > 0;
            dividers += usize::from(divider);
            let gap = |present: bool| if present { ACTION_MENU_SPACING } else { 0.0 };
            column![divider.then(|| ui::separator(palette)), item]
                .spacing(gap(divider))
                .padding(iced::Padding::ZERO.top(gap(place > 0)))
                .into()
        });
        let buttons = shown.len();
        let count = buttons + dividers;
        let height = 2.0 * ACTION_MENU_PADDING
            + buttons as f32 * ui::BUTTON_HEIGHT
            + dividers as f32 * ACTION_MENU_DIVIDER
            + count.saturating_sub(1) as f32 * ACTION_MENU_SPACING;
        let position = menu_position(self.more_menu_position, self.window_size, height);
        let menu = container(Column::with_children(rows))
            .padding(ACTION_MENU_PADDING)
            .width(WIDTH)
            .height(height)
            .style(move |_| crate::library_menu::surface_style(palette));
        crate::library_menu::layers(menu.into(), position, Message::More(Event::CloseMenu))
    }

    /// The Pick one at random row: the die, muted with nothing to pick
    /// from, and the dice's options on the Menu key or Shift+F10.
    fn random_row(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let enabled = self.random_enabled();
        let ink = if enabled {
            palette.foreground
        } else {
            palette.muted
        };
        let message = Message::More(Event::Pick);
        let row = button(
            container(
                row![
                    icon(crate::random_pick::DICE, ink, 16.0),
                    text(tr!("toolbar-more-random")).size(14).color(ink),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .height(Fill)
            .center_y(Fill),
        )
        .width(Fill)
        .height(ui::BUTTON_HEIGHT)
        .padding([0, 10])
        .on_press_maybe(enabled.then(|| message.clone()))
        .style(move |_, status| crate::grid::context_menu_style(palette, false, status));
        focus_button::with_menu(
            row.into(),
            enabled,
            RANDOM_ID,
            message,
            Message::More(Event::RandomOptions),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests;
