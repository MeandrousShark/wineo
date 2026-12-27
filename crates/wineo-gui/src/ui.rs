use std::borrow::Borrow;

use iced::widget::{Button, Column, Container, Space, Text, button, container, scrollable, text};
use iced::{Color, Element, Fill, Theme, border};

use crate::theme::{Palette, luminance};

pub(crate) const BUTTON_HEIGHT: f32 = 32.0;
pub(crate) const CONTROL_RADIUS: f32 = 8.0;
pub(crate) const SECTION_RADIUS: f32 = 12.0;

/// Vertical and horizontal.
pub(crate) const PICK_LIST_PADDING: [u16; 2] = [8, 10];

#[cfg(test)]
thread_local! {
    static NOTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Keeps `text` for the pseudo sweep, which can't reach a tooltip, a
/// placeholder, a pick list's labels, or text a widget draws itself
/// through a layout.
pub(crate) fn note(text: &str) {
    #[cfg(test)]
    NOTED.with(|noted| noted.borrow_mut().push(text.to_owned()));
    #[cfg(not(test))]
    let _ = text;
}

#[cfg(test)]
thread_local! {
    static GLYPHS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Keeps a word a controller glyph draws, which the pseudo sweep lets
/// stand only as that glyph's own text.
pub(crate) fn note_glyph(label: &str) {
    #[cfg(test)]
    GLYPHS.with(|glyphs| glyphs.borrow_mut().push(label.to_owned()));
    #[cfg(not(test))]
    let _ = label;
}

/// The glyph words the views built since the last call drew, on this
/// thread.
#[cfg(test)]
pub(crate) fn take_glyphs() -> Vec<String> {
    GLYPHS.with(|glyphs| std::mem::take(&mut *glyphs.borrow_mut()))
}

/// What the views built since the last call noted, on this thread.
#[cfg(test)]
pub(crate) fn take_noted() -> Vec<String> {
    NOTED.with(|noted| std::mem::take(&mut *noted.borrow_mut()))
}

/// iced's `text_input`, with its placeholder noted. Every view uses this
/// one, which `language::tests` checks.
pub(crate) fn text_input<'a, M: Clone>(
    placeholder: &str,
    value: &str,
) -> iced::widget::TextInput<'a, M> {
    note(placeholder);
    iced::widget::text_input(placeholder, value)
}

/// `input` without its Tab stop while it's disabled, which iced's keeps. One
/// that has focus stays known until Tab or a press moves focus off it. A held
/// Enter doesn't submit it: the press that opened its form may still be down.
pub(crate) fn tab_field<'a, M: Clone + 'a>(
    input: iced::widget::TextInput<'a, M>,
    enabled: bool,
) -> Element<'a, M> {
    Element::new(TabField {
        content: input.into(),
        enabled,
    })
}

struct TabField<'a, M> {
    content: Element<'a, M>,
    enabled: bool,
}

impl<M> iced::advanced::Widget<M, iced::Theme, iced::Renderer> for TabField<'_, M> {
    crate::forward::forward_widget! {
        <M, iced::Theme, iced::Renderer> shared:
        tag, state, children, diff, size, size_hint, layout, draw, mouse_interaction, overlay
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, M>,
        viewport: &iced::Rectangle,
    ) {
        use iced::keyboard::{Event::KeyPressed, Key, key::Named};
        if let iced::Event::Keyboard(KeyPressed {
            key: Key::Named(Named::Enter),
            repeat: true,
            ..
        }) = event
        {
            return;
        }
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        type Paragraph = <iced::Renderer as iced::advanced::text::Renderer>::Paragraph;
        let state = tree
            .state
            .downcast_ref::<iced::widget::text_input::State<Paragraph>>();
        if self.enabled || state.is_focused() {
            self.content
                .as_widget_mut()
                .operate(tree, layout, renderer, operation);
        }
    }
}

/// iced's `pick_list`, with the shown choice and every option noted.
pub(crate) fn pick_list<'a, T, L, V, M>(
    options: L,
    selected: Option<V>,
    on_select: impl Fn(T) -> M + 'a,
) -> iced::widget::PickList<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    for option in options.borrow() {
        note(&option.to_string());
    }
    if let Some(selected) = &selected {
        note(&selected.borrow().to_string());
    }
    iced::widget::pick_list(options, selected, on_select)
}

/// iced's `tooltip`, with `label` noted and shown the way `tip` lays it
/// out.
pub(crate) fn tooltip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    label: String,
    tip: impl FnOnce(String) -> Element<'a, M>,
    position: iced::widget::tooltip::Position,
) -> iced::widget::Tooltip<'a, M> {
    note(&label);
    iced::widget::tooltip(content, tip(label), position)
}

/// A pick list's placeholder, noted.
pub(crate) trait NotedPlaceholder {
    fn noted_placeholder(self, placeholder: String) -> Self;
}

impl<'a, T, L, V, M> NotedPlaceholder for iced::widget::PickList<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    fn noted_placeholder(self, placeholder: String) -> Self {
        note(&placeholder);
        self.placeholder(placeholder)
    }
}

pub(crate) trait PickListStyle<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    fn wineo_style(self, palette: Palette) -> Self;
}

impl<'a, T, L, V, M> PickListStyle<'a, T, L, V, M> for iced::widget::PickList<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    fn wineo_style(self, palette: Palette) -> Self {
        self.padding(PICK_LIST_PADDING)
            .text_size(14)
            .font(crate::fonts::named())
            .style(move |_, status| pick_list_style(palette, status))
            .menu_style(move |_| pick_menu_style(palette))
    }
}

/// `list` in `wineo_style`, drawn as it looks open. iced only draws it so
/// while its own list shows.
pub(crate) fn pick_list_open<'a, T, L, V, M>(
    list: iced::widget::PickList<'a, T, L, V, M>,
    palette: Palette,
) -> iced::widget::PickList<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    use iced::widget::pick_list::Status;
    list.wineo_style(palette)
        .style(move |_, _| pick_list_style(palette, Status::Opened { is_hovered: false }))
}

fn pick_list_style(
    palette: Palette,
    status: iced::widget::pick_list::Status,
) -> iced::widget::pick_list::Style {
    use iced::widget::pick_list::Status;

    let (background, border_color) = match status {
        Status::Active => (palette.surface, palette.border),
        Status::Hovered => (
            blend(palette.surface, palette.foreground, 0.06),
            blend(palette.border, palette.primary, 0.55),
        ),
        Status::Opened { .. } => (
            blend(palette.surface, palette.primary, 0.12),
            palette.primary,
        ),
    };
    iced::widget::pick_list::Style {
        text_color: palette.foreground,
        placeholder_color: palette.muted,
        handle_color: if matches!(status, Status::Opened { .. }) {
            palette.primary
        } else {
            palette.muted
        },
        background: background.into(),
        border: border::rounded(CONTROL_RADIUS).width(1).color(border_color),
    }
}

/// A button made to look like a pick list, for dropdowns iced's can't draw.
pub(crate) fn dropdown_style(
    palette: Palette,
    open: bool,
    status: button::Status,
) -> button::Style {
    use iced::widget::pick_list::Status;
    let status = match status {
        _ if open => Status::Opened { is_hovered: false },
        button::Status::Hovered | button::Status::Pressed => Status::Hovered,
        button::Status::Active | button::Status::Disabled => Status::Active,
    };
    let style = pick_list_style(palette, status);
    button::Style {
        background: Some(style.background),
        text_color: style.text_color,
        border: style.border,
        ..button::Style::default()
    }
}

/// The arrow a pick list draws, in its handle color, to lay over a
/// `dropdown_style` control with `PICK_LIST_PADDING`.
pub(crate) fn dropdown_arrow<'a, M: 'a>(palette: Palette, open: bool) -> Element<'a, M> {
    use iced::widget::pick_list::Status;
    let status = if open {
        Status::Opened { is_hovered: false }
    } else {
        Status::Active
    };
    crate::dropdown::arrow(
        pick_list_style(palette, status).handle_color,
        f32::from(PICK_LIST_PADDING[1]),
    )
}

/// The popup of a `dropdown_style` control, in the pick lists' menu chrome.
pub(crate) fn dropdown_popup_style(palette: Palette) -> container::Style {
    let menu = pick_menu_style(palette);
    container::Style {
        background: Some(menu.background),
        border: menu.border,
        shadow: menu.shadow,
        ..container::Style::default()
    }
}

fn pick_menu_style(palette: Palette) -> iced::overlay::menu::Style {
    iced::overlay::menu::Style {
        background: palette.surface.into(),
        border: border::rounded(CONTROL_RADIUS)
            .width(1)
            .color(palette.border),
        text_color: palette.foreground,
        selected_text_color: accent_ink(palette.primary),
        selected_background: palette.primary.into(),
        shadow: iced::Shadow {
            color: Color::BLACK.scale_alpha(0.16),
            offset: iced::Vector::new(0.0, 3.0),
            blur_radius: 8.0,
        },
    }
}

/// Thin scrollbar geometry shared by every scrollable in the app.
pub(crate) const SCROLLBAR_WIDTH: f32 = 6.0;
pub(crate) const SCROLLER_WIDTH: f32 = 4.0;

pub(crate) trait ScrollStyle {
    /// Vertical scrolling with the shared thin scrollbar, thumb always shown.
    fn wineo_style(self, palette: Palette) -> Self;
}

fn thin_scrollbar() -> scrollable::Scrollbar {
    scrollable::Scrollbar::new()
        .width(SCROLLBAR_WIDTH)
        .scroller_width(SCROLLER_WIDTH)
}

impl<'a, M: 'a> ScrollStyle for scrollable::Scrollable<'a, M> {
    fn wineo_style(self, palette: Palette) -> Self {
        self.direction(scrollable::Direction::Vertical(thin_scrollbar()))
            .style(move |theme, status| scroll_style(theme, status, palette, true))
    }
}

pub(crate) fn scroll_style(
    theme: &Theme,
    status: scrollable::Status,
    palette: Palette,
    visible: bool,
) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    let show = visible || !matches!(status, scrollable::Status::Active { .. });
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = border::rounded(3);
        rail.scroller.background = if show {
            palette.border.into()
        } else {
            Color::TRANSPARENT.into()
        };
        rail.scroller.border = border::rounded(3);
    }
    style
}

/// A secondary button's padding on each side of its label.
pub(crate) const SECONDARY_PADDING_X: f32 = 12.0;

pub(crate) fn secondary_button<'a, M: 'a>(
    label: impl text::IntoFragment<'a>,
    palette: Palette,
) -> Button<'a, M> {
    button(text(label).size(14).center())
        .height(BUTTON_HEIGHT)
        .padding([0.0, SECONDARY_PADDING_X])
        .style(move |_, status| secondary_style(palette, status))
}

pub(crate) fn accent_button<M: Clone + 'static>(
    label: impl text::IntoFragment<'static>,
    color: Color,
    enabled: bool,
    message: M,
) -> Element<'static, M> {
    accent_control(label, color, enabled, message).into()
}

pub(crate) fn accent_control<M: Clone + 'static>(
    label: impl text::IntoFragment<'static>,
    color: Color,
    enabled: bool,
    message: M,
) -> Button<'static, M> {
    accent_base(label, color).on_press_maybe(enabled.then_some(message))
}

/// An accent button without a press handler, for callers that decide
/// availability themselves with `on_press` or `on_press_maybe`.
pub(crate) fn accent_base<'a, M: 'a>(
    label: impl text::IntoFragment<'a>,
    color: Color,
) -> Button<'a, M> {
    button(text(label).size(14).center())
        .height(BUTTON_HEIGHT)
        .padding([0, 16])
        .style(move |theme: &iced::Theme, status| accent_style(color, theme.palette().text, status))
}

/// A quiet full-width row for choosing one of several options. Group them
/// with `list_group`.
pub(crate) fn list_row<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    palette: Palette,
) -> Button<'a, M> {
    button(content)
        .width(Fill)
        .padding([10, 12])
        .style(move |_, status| list_row_style(palette, status))
}

pub(crate) fn list_row_text<'a>(label: impl text::IntoFragment<'a>) -> Text<'a> {
    text(label).size(14)
}

pub(crate) fn list_row_style(palette: Palette, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Active | button::Status::Disabled => Color::TRANSPARENT,
        button::Status::Hovered => palette.primary.scale_alpha(0.10),
        button::Status::Pressed => palette.primary.scale_alpha(0.22),
    };
    button::Style {
        background: Some(background.into()),
        text_color: if status == button::Status::Disabled {
            palette.muted
        } else {
            palette.foreground
        },
        border: border::rounded(CONTROL_RADIUS).width(1).color(
            if status == button::Status::Pressed {
                palette.primary
            } else {
                Color::TRANSPARENT
            },
        ),
        ..button::Style::default()
    }
}

/// A `list_row` for `list_group`, chosen by `on_press` from the mouse or,
/// once focused, from Enter or Space. `id` names the row's choice, like a
/// path or a build id, so focus can follow it when the list changes.
pub(crate) struct ListRow<'a, M> {
    id: String,
    row: Button<'a, M>,
    on_press: M,
    enabled: bool,
}

impl<'a, M: Clone + 'a> ListRow<'a, M> {
    pub(crate) fn new(id: impl Into<String>, row: Button<'a, M>, on_press: M) -> Self {
        Self {
            id: id.into(),
            row,
            on_press,
            enabled: true,
        }
    }

    /// A row that can't be chosen right now takes no press and no focus.
    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Rows in one grouped surface with a separator between each pair. The rows
/// take keyboard focus, and Up and Down move it between them. `list` names
/// the list, as the page's `ListRows` does.
pub(crate) fn list_group<'a, M: Clone + 'a>(
    list: &'static str,
    rows: impl IntoIterator<Item = ListRow<'a, M>>,
    palette: Palette,
) -> Element<'a, M> {
    let (surface, ids) = group_surface(rows, palette);
    crate::focus_button::rows(list, surface, ids)
}

/// `list_group` with its rows in sections, each its own grouped surface under
/// a section heading, like the Settings pages. Up and Down still walk the
/// rows as one list, so they carry on from one section into the next.
pub(crate) fn sectioned_list_group<'a, M: Clone + 'a, L: text::IntoFragment<'a>>(
    list: &'static str,
    sections: impl IntoIterator<Item = (L, Vec<ListRow<'a, M>>)>,
    palette: Palette,
) -> Element<'a, M> {
    let mut column = Column::new().width(Fill).spacing(24);
    let mut ids = Vec::new();
    for (label, rows) in sections {
        let (surface, section_ids) = group_surface(rows, palette);
        ids.extend(section_ids);
        column = column.push(
            Column::new()
                .width(Fill)
                .spacing(8)
                .push(section_heading(label, palette))
                .push(surface),
        );
    }
    crate::focus_button::rows(list, column.into(), ids)
}

/// One surface of rows with a separator between each pair, and the ids of
/// the rows for the list that wraps it.
fn group_surface<'a, M: Clone + 'a>(
    rows: impl IntoIterator<Item = ListRow<'a, M>>,
    palette: Palette,
) -> (Element<'a, M>, Vec<(String, bool)>) {
    let mut column = Column::new().width(Fill);
    let mut ids = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            column = column.push(separator(palette));
        }
        let press = row.enabled.then(|| row.on_press.clone());
        column = column.push(crate::focus_button::row(
            row.row.on_press_maybe(press).into(),
            row.enabled,
            row.id.clone(),
            row.on_press,
        ));
        ids.push((row.id, row.enabled));
    }
    let surface = container(column)
        .width(Fill)
        .padding(4)
        .style(move |_| section_style(palette))
        .into();
    (surface, ids)
}

pub(crate) fn secondary_style(palette: Palette, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Active => palette.surface,
        button::Status::Hovered => blend(palette.surface, palette.foreground, 0.08),
        button::Status::Pressed => blend(palette.surface, palette.primary, 0.18),
        button::Status::Disabled => palette.surface,
    };
    button::Style {
        background: Some(background.into()),
        text_color: if status == button::Status::Disabled {
            palette.muted
        } else {
            palette.foreground
        },
        border: border::rounded(CONTROL_RADIUS).width(1).color(
            if status == button::Status::Pressed {
                palette.primary
            } else {
                palette.border
            },
        ),
        ..button::Style::default()
    }
}

pub(crate) fn accent_style(
    color: Color,
    foreground: Color,
    status: button::Status,
) -> button::Style {
    let background = match status {
        button::Status::Active => color,
        button::Status::Hovered => blend(color, Color::WHITE, 0.10),
        button::Status::Pressed => blend(color, Color::BLACK, 0.18),
        button::Status::Disabled => color.scale_alpha(0.22),
    };
    button::Style {
        background: Some(background.into()),
        text_color: if status == button::Status::Disabled {
            foreground.scale_alpha(0.85)
        } else {
            accent_ink(background)
        },
        border: border::rounded(CONTROL_RADIUS),
        ..button::Style::default()
    }
}

pub(crate) fn accent_ink(background: Color) -> Color {
    if luminance(background) > 0.179 {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

pub(crate) fn blend(color: Color, toward: Color, amount: f32) -> Color {
    Color {
        r: color.r + (toward.r - color.r) * amount,
        g: color.g + (toward.g - color.g) * amount,
        b: color.b + (toward.b - color.b) * amount,
        a: color.a,
    }
}

pub(crate) fn section<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    palette: Palette,
) -> Container<'a, M> {
    container(content)
        .width(Fill)
        .padding(16)
        .style(move |_| section_style(palette))
}

pub(crate) fn section_style(palette: Palette) -> container::Style {
    container::Style::default()
        .background(palette.surface)
        .border(
            border::rounded(SECTION_RADIUS)
                .width(1)
                .color(palette.border),
        )
}

pub(crate) fn page_title<'a>(label: impl text::IntoFragment<'a>, palette: Palette) -> Text<'a> {
    heading(label, palette, 22)
}

pub(crate) fn section_heading<'a>(
    label: impl text::IntoFragment<'a>,
    palette: Palette,
) -> Text<'a> {
    heading(label, palette, 16)
}

fn heading<'a>(label: impl text::IntoFragment<'a>, palette: Palette, size: u32) -> Text<'a> {
    text(label)
        .size(size)
        .font(crate::fonts::semibold())
        .color(palette.foreground)
}

pub(crate) fn separator<'a, M: 'a>(palette: Palette) -> Container<'a, M> {
    container(Space::new())
        .width(Fill)
        .height(1)
        .style(move |_| container::Style::default().background(palette.border))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, PRESETS, contrast, resolve};

    /// Every preset as published and with Improve readability on, labeled.
    fn every_palette() -> Vec<(String, Palette)> {
        PRESETS
            .iter()
            .flat_map(|preset| {
                let readable = resolve(
                    &Appearance {
                        follow_system: false,
                        theme: preset.id.into(),
                        improve_readability: true,
                        ..Appearance::default()
                    },
                    iced::theme::Mode::Dark,
                    &[],
                );
                [
                    (preset.id.to_owned(), preset.palette),
                    (format!("{} (readable)", preset.id), readable),
                ]
            })
            .collect()
    }

    #[test]
    fn accent_labels_remain_readable_in_every_preset() {
        for (id, palette) in every_palette() {
            for color in [palette.primary, palette.danger, palette.success] {
                for status in ALL_STATUSES {
                    let style = accent_style(color, palette.foreground, status);
                    let Some(iced::Background::Color(background)) = style.background else {
                        panic!("expected solid accent fill");
                    };
                    let background = composite(background, palette.surface);
                    let foreground = composite(style.text_color, background);
                    let contrast = contrast(background, foreground);
                    // Inactive controls are exempt from the 4.5:1 text rule.
                    let bar = if status == button::Status::Disabled {
                        3.0
                    } else {
                        4.5
                    };
                    assert!(
                        contrast >= bar,
                        "{id} {status:?} accent label contrast: {contrast}"
                    );
                }
            }
        }
    }

    #[test]
    fn control_backgrounds_stay_distinct_in_every_preset() {
        let solid = |style: button::Style| {
            let Some(iced::Background::Color(background)) = style.background else {
                panic!("expected solid fill");
            };
            background
        };
        for (id, palette) in every_palette() {
            for color in [palette.primary, palette.danger, palette.success] {
                let backgrounds = ALL_STATUSES
                    .map(|status| solid(accent_style(color, palette.foreground, status)));
                assert_pairwise_distinct(&id, "accent", &backgrounds);
            }
            // A disabled secondary button keeps its fill and dims its label
            // instead, so it is told apart by text.
            let backgrounds = [
                button::Status::Active,
                button::Status::Hovered,
                button::Status::Pressed,
            ]
            .map(|status| solid(secondary_style(palette, status)));
            assert_pairwise_distinct(&id, "secondary", &backgrounds);
            assert_ne!(
                secondary_style(palette, button::Status::Disabled).text_color,
                secondary_style(palette, button::Status::Active).text_color,
                "{id} disabled secondary label"
            );
        }
    }

    const ALL_STATUSES: [button::Status; 4] = [
        button::Status::Active,
        button::Status::Hovered,
        button::Status::Pressed,
        button::Status::Disabled,
    ];

    fn assert_pairwise_distinct(preset: &str, what: &str, colors: &[Color]) {
        for (i, a) in colors.iter().enumerate() {
            for b in &colors[i + 1..] {
                assert_ne!(a, b, "{preset}: {what} states share {a:?}");
            }
        }
    }

    #[test]
    fn scroll_thumb_shows_when_visible_or_active_and_hides_when_idle() {
        let palette = Palette::from_mode(iced::theme::Mode::Dark);
        let theme = Theme::Dark;
        let idle = scrollable::Status::Active {
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        let thumb = |status, visible| {
            scroll_style(&theme, status, palette, visible)
                .vertical_rail
                .scroller
                .background
        };
        assert_eq!(thumb(idle, true), palette.border.into());
        assert_eq!(thumb(idle, false), Color::TRANSPARENT.into());
        let hovered = scrollable::Status::Hovered {
            is_horizontal_scrollbar_hovered: false,
            is_vertical_scrollbar_hovered: true,
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        assert_eq!(thumb(hovered, false), palette.border.into());
    }

    fn composite(color: Color, background: Color) -> Color {
        blend(background, color, color.a)
    }
}
