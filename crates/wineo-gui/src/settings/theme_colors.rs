//! The Appearance tab's Colors section: the nine roles of the theme showing,
//! read-only for a built-in, a field each for a custom theme.

use crate::ui::text_input;
use iced::theme::Mode;
use iced::widget::{Space, column, container, row, text};
use iced::{Center, Element, Fill, border};
use wineo_core::themes::ROLES;

use super::appearance::{Edit, Form, name_taken_note, send, swatch_palette};
use super::press;
use crate::Message;
use crate::chips::input_style;
use crate::focus_button;
use crate::language::tr;
use crate::panel::action_button;
use crate::theme::{Custom, Palette, Shown};
use crate::ui::{secondary_button, section as grouped, section_heading, tab_field};

pub(crate) const COPY_ID: &str = "appearance-copy";
pub(crate) const RENAME_ID: &str = "appearance-rename";
pub(crate) const DELETE_ID: &str = "appearance-delete";
pub(crate) const NAME_ID: &str = "appearance-name";
pub(crate) const RENAME_APPLY_ID: &str = "appearance-rename-apply";
pub(crate) const RENAME_CANCEL_ID: &str = "appearance-rename-cancel";
pub(crate) const KEEP_ID: &str = "appearance-keep-theme";
pub(crate) const DELETE_CONFIRM_ID: &str = "appearance-delete-confirm";
pub(crate) fn invalid_color() -> String {
    tr!("settings-color-invalid")
}

/// A color role's name, by its index in `ROLES`.
fn role_name(role: usize) -> String {
    match role {
        0 => tr!("settings-role-background"),
        1 => tr!("settings-role-surface"),
        2 => tr!("settings-role-border"),
        3 => tr!("settings-role-foreground"),
        4 => tr!("settings-role-muted"),
        5 => tr!("settings-role-primary"),
        6 => tr!("settings-role-success"),
        7 => tr!("settings-role-warning"),
        _ => tr!("settings-role-danger"),
    }
}
const LABEL_WIDTH: f32 = 120.0;
const FIELD_WIDTH: f32 = 120.0;

/// The focus id of a role's hex field.
pub(crate) fn color_id(role: usize) -> String {
    format!("appearance-color-{}", ROLES[role])
}

pub(super) fn section(
    form: &Form,
    mode: Mode,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let slot = form.showing_slot(mode);
    let shown = form.shown(slot);
    let custom = match shown {
        Shown::Custom(custom) if !custom.read_only => Some(custom),
        _ => None,
    };
    let enabled = !locked;
    let mut actions = row![control(
        tr!("settings-theme-copy-button"),
        COPY_ID,
        enabled,
        Edit::Copy(slot),
        None,
        palette
    )]
    .spacing(8)
    .align_y(Center);
    if let Some(custom) = custom {
        actions = actions
            .push(control(
                tr!("settings-theme-rename"),
                RENAME_ID,
                enabled,
                Edit::RenameOpen(custom.id.clone()),
                Some(NAME_ID),
                palette,
            ))
            .push(control(
                tr!("settings-theme-delete"),
                DELETE_ID,
                enabled,
                Edit::AskDelete(custom.id.clone()),
                Some(KEEP_ID),
                palette,
            ));
    }
    let head = row![
        text(shown.name().to_owned())
            .font(crate::fonts::semibold())
            .color(palette.foreground)
            .width(Fill),
        actions,
    ]
    .spacing(12)
    .align_y(Center);
    let mut body = column![head].spacing(12);
    match shown {
        Shown::Preset(_) => {
            body = body.push(note(tr!("settings-theme-built-in-readonly"), palette));
        }
        Shown::Custom(custom) if custom.read_only => {
            body = body.push(note(tr!("settings-theme-newer-readonly"), palette));
        }
        Shown::Custom(_) => {}
    }
    if let Some(custom) = custom {
        if let Some(rename) = form
            .renaming
            .as_ref()
            .filter(|rename| rename.id == custom.id)
        {
            // A name another theme has leaves the field open.
            let next = if form.name_taken(rename.text.trim(), Some(&rename.id)) {
                NAME_ID
            } else {
                RENAME_ID
            };
            body = body.push(rename_row(
                &rename.text,
                rename.taken,
                next,
                enabled,
                palette,
            ));
        }
        if form.deleting.as_deref() == Some(custom.id.as_str()) {
            body = body.push(delete_card(custom, enabled, palette));
        }
    }
    let improve = form.draft.improve_readability;
    let swatches = swatch_palette(shown.palette(), shown.kind(), improve);
    let raw = shown.palette();
    let mut roles = column![].spacing(8);
    for role in 0..ROLES.len() {
        roles = roles.push(match custom {
            Some(custom) => color_field(form, custom, role, swatches, enabled, palette),
            None => color_line(role, swatches, &crate::theme::hex(raw.role(role)), palette),
        });
    }
    column![
        section_heading(tr!("settings-colors"), palette),
        grouped(body.push(roles), palette),
    ]
    .spacing(8)
    .into()
}

/// A button that a key press moves focus from to `next`, if there is one.
fn control(
    label: String,
    id: &'static str,
    enabled: bool,
    edit: Edit,
    next: Option<&'static str>,
    palette: Palette,
) -> Element<'static, Message> {
    let message = send(edit);
    focus_button::control(
        secondary_button(label, palette)
            .on_press_maybe(enabled.then(|| message.clone()))
            .into(),
        enabled,
        id,
        match next {
            Some(next) => press::keyed(message, Some(next.into())),
            None => message,
        },
    )
}

fn note(line: String, palette: Palette) -> Element<'static, Message> {
    text(line).size(13).color(palette.muted).into()
}

fn role_label(role: usize, palette: Palette) -> Element<'static, Message> {
    text(role_name(role))
        .color(palette.foreground)
        .width(LABEL_WIDTH)
        .into()
}

fn chip(color: iced::Color, palette: Palette) -> Element<'static, Message> {
    container(Space::new())
        .width(24)
        .height(24)
        .style(move |_| {
            container::Style::default()
                .background(color)
                .border(border::rounded(4).width(1).color(palette.border))
        })
        .into()
}

/// A built-in or read-only role: its swatch and its hex.
fn color_line(
    role: usize,
    swatches: Palette,
    hex: &str,
    palette: Palette,
) -> Element<'static, Message> {
    row![
        role_label(role, palette),
        chip(swatches.role(role), palette),
        text(hex.to_owned()).size(13).color(palette.muted),
    ]
    .spacing(12)
    .align_y(Center)
    .into()
}

/// A custom theme's role: its swatch, which keeps the last good color, and
/// a hex field that applies only a color.
fn color_field(
    form: &Form,
    custom: &Custom,
    role: usize,
    swatches: Palette,
    enabled: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let id = custom.id.clone();
    let input = text_input(
        &tr!("settings-color-placeholder"),
        &form.color_text(custom, role),
    )
    .id(iced::widget::Id::from(color_id(role)))
    .on_input_maybe(enabled.then_some(move |value| send(Edit::Color(id.clone(), role, value))))
    .width(FIELD_WIDTH)
    .padding([6, 10])
    .style(move |_, status| input_style(palette, status));
    let mut line = row![
        role_label(role, palette),
        chip(swatches.role(role), palette),
        tab_field(input, enabled)
    ]
    .spacing(12)
    .align_y(Center);
    if form.color_invalid(&custom.id, role) {
        line = line.push(text(invalid_color()).size(13).color(palette.danger));
    }
    line.into()
}

fn rename_row(
    name: &str,
    taken: bool,
    next: &'static str,
    enabled: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let filled = !name.trim().is_empty();
    let mut input = text_input(&tr!("settings-name"), name)
        .id(iced::widget::Id::new(NAME_ID))
        .on_input_maybe(enabled.then_some(|value| send(Edit::RenameText(value))))
        .width(Fill)
        .padding([6, 10])
        .style(move |_, status| input_style(palette, status));
    if enabled && filled {
        input = input.on_submit(press::keyed(send(Edit::RenameApply), Some(next.into())));
    }
    let apply = send(Edit::RenameApply);
    let line = row![
        tab_field(input, enabled),
        focus_button::control(
            action_button(
                tr!("settings-theme-rename"),
                palette.primary,
                enabled && filled,
                apply.clone()
            ),
            enabled && filled,
            RENAME_APPLY_ID,
            press::keyed(apply, Some(next.into())),
        ),
        control(
            tr!("pages-cancel"),
            RENAME_CANCEL_ID,
            enabled,
            Edit::RenameCancel,
            Some(RENAME_ID),
            palette
        ),
    ]
    .spacing(8)
    .align_y(Center);
    let mut rows = column![line].spacing(4);
    if taken {
        rows = rows.push(text(name_taken_note()).size(13).color(palette.danger));
    }
    rows.into()
}

fn delete_card(custom: &Custom, enabled: bool, palette: Palette) -> Element<'static, Message> {
    let delete = send(Edit::Delete(custom.id.clone()));
    let actions = row![
        Space::new().width(Fill),
        control(
            tr!("settings-keep-target"),
            KEEP_ID,
            enabled,
            Edit::KeepTheme,
            Some(DELETE_ID),
            palette
        ),
        focus_button::control(
            action_button(
                tr!("settings-theme-delete"),
                palette.danger,
                enabled,
                delete.clone()
            ),
            enabled,
            DELETE_CONFIRM_ID,
            delete,
        ),
    ]
    .spacing(8)
    .align_y(Center);
    container(
        column![
            text(tr!(
                "settings-theme-delete-ask",
                name = custom.name.as_str()
            ))
            .color(palette.foreground),
            actions
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Fill)
    .style(move |_| {
        container::Style::default()
            .background(palette.surface)
            .border(border::rounded(6).width(1).color(palette.danger))
    })
    .into()
}
