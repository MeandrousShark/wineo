//! The page frame every import flow shares: width, padding, scrolling, and
//! the pinned footer, with the status line, card, and cancel they show in it.

use iced::widget::{Button, container, row, scrollable, text};
use iced::{Center, Element, Fill, border};
use wineo_core::cancel::Token;

use crate::language::{Saying, tr};
use crate::theme::Palette;
use crate::ui::{ScrollStyle, secondary_button};

/// The widest an import page's content grows in a wide dialog.
pub(super) const PAGE_MAX_WIDTH: f32 = 780.0;
pub(super) const PAGE_PADDING: f32 = 24.0;
/// Keeps scrolled text clear of the scrollbar, which draws over its content.
pub(super) const SCROLL_GUTTER: f32 = crate::ui::SCROLLBAR_WIDTH + 6.0;

/// Insets an import page from the dialog's rounded border on every side, so
/// Back sits inside the corner and scrolled content ends above the bottom.
pub(super) fn page_frame<'a, Message: 'a>(
    page: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(page)
        .padding(PAGE_PADDING)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .into()
}

/// A step's action row, pinned under the scrolling content.
pub(super) fn pinned<'a, Message: 'a>(
    footer: impl Into<Element<'a, Message>>,
    palette: Palette,
) -> Element<'a, Message> {
    container(footer)
        .padding(12)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(palette.surface)
                .border(border::rounded(8).width(1).color(palette.border))
        })
        .into()
}

pub(super) fn scroll_body<'a, Message: 'a>(
    body: impl Into<Element<'a, Message>>,
    id: Option<&'static str>,
    palette: Palette,
) -> Element<'a, Message> {
    let mut body = scrollable(container(body).padding(iced::Padding::ZERO.right(SCROLL_GUTTER)))
        .wineo_style(palette)
        .width(Fill)
        .height(Fill);
    if let Some(id) = id {
        body = body.id(iced::widget::Id::new(id));
    }
    body.into()
}

/// What the page is waiting on, beside a spinner.
pub(super) fn status_row<'a, Message: 'a>(
    status: impl text::IntoFragment<'a>,
    palette: Palette,
) -> Element<'a, Message> {
    row![
        crate::spinner::spinner(palette, 16.0),
        text(status).color(palette.muted)
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

/// The bordered card a review sums itself up in.
pub(super) fn card<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    palette: Palette,
) -> Element<'a, Message> {
    container(content)
        .padding(16)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(palette.surface)
                .border(border::rounded(12).width(1).color(palette.border))
        })
        .into()
}

/// Cancel, which becomes Force stop once `token` is canceled.
pub(super) fn cancel_button<'a, Message: Clone + 'a>(
    token: &Token,
    cancel: Message,
    force: Message,
    palette: Palette,
) -> Button<'a, Message> {
    let (label, event) = if token.is_canceled() {
        (tr!("flows-force-stop"), force)
    } else {
        (tr!("flows-cancel"), cancel)
    };
    secondary_button(label, palette).on_press(event)
}

/// Cancels `token`, or forces it, and returns the status that says so.
pub(super) fn request_stop(token: &Token, force: bool) -> Saying {
    if force {
        token.force();
        Saying::said(|| tr!("flows-force-stop-requested"))
    } else {
        token.cancel();
        Saying::said(|| tr!("status-canceling"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_to_stop_is_worded_when_its_drawn() {
        let stop = |force| request_stop(&Token::new(), force);
        crate::language::redraw_tests::redrawn(&stop(false), "Canceling...", &[]);
        crate::language::redraw_tests::redrawn(&stop(true), "Force stop requested...", &[]);
    }
}
