//! Games a portable folder brings from Linux that this platform can't run
//! (plan 0078 Q23): they show with a "Linux only" label in place of Play,
//! and nothing starts them, while settings, notes, tags, and removal work.

use iced::widget::{container, text};
use iced::{Element, Length};

use crate::language::tr;
use crate::theme::Palette;
use crate::{App, Message};

/// The card's state word and the panel's label.
pub(crate) fn label() -> String {
    tr!("card-state-linux-only")
}

/// The panel's label where Play would be, as wide as Play and not a button.
pub(crate) fn panel_label(palette: Palette) -> Element<'static, Message> {
    let label = label();
    let width = crate::panel::panel_action_width(&label);
    container(text(label).size(14).color(palette.muted))
        .width(width)
        .height(Length::Fixed(crate::ui::BUTTON_HEIGHT))
        .center_x(width)
        .center_y(crate::ui::BUTTON_HEIGHT)
        .into()
}

impl App {
    /// Whether `name` is a game this platform can't run.
    pub(crate) fn linux_only(&self, name: &str) -> bool {
        self.cards
            .iter()
            .any(|card| card.name == name && card.refused.is_some())
    }
}

#[cfg(test)]
mod tests;
