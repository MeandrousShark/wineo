//! A list of values shown as removable chips, with a field to add one.

use crate::language::Saying;
use crate::ui::text_input;
use iced::widget::{Id, Row, button, column, container, row, text};
use iced::{Center, Element, border};

use crate::focus_button::quiet_answer;
use crate::theme::Palette;
use crate::ui::tab_field;

pub(crate) struct Chips<'a, Message> {
    /// Starts the ids of the field and the buttons.
    pub(crate) id: String,
    pub(crate) items: &'a [String],
    pub(crate) input: &'a str,
    pub(crate) placeholder: std::borrow::Cow<'a, str>,
    /// Why the typed value can't be added, shown under the field.
    pub(crate) error: Option<Saying>,
    pub(crate) on_input: Box<dyn Fn(String) -> Message + 'a>,
    pub(crate) on_add: Message,
    pub(crate) on_remove: Box<dyn Fn(usize) -> Message + 'a>,
    /// What a key sends to press a button whose click sends the message
    /// given, with the control that focus belongs on after.
    pub(crate) keyed: fn(Message, Id) -> Message,
    pub(crate) enabled: bool,
}

impl<'a, Message: Clone + 'a> Chips<'a, Message> {
    pub(crate) fn view(self, palette: Palette) -> Element<'a, Message> {
        let input_id = Id::from(input_id(&self.id));
        let mut chips = Row::new().spacing(6).align_y(Center);
        for (index, item) in self.items.iter().enumerate() {
            let remove = (self.on_remove)(index);
            let id = Id::from(remove_id(&self.id, index));
            // The next chip takes this one's place, and its id.
            let next = if index + 1 < self.items.len() {
                id.clone()
            } else {
                input_id.clone()
            };
            let chip = container(
                row![
                    text(item.as_str()).size(13).color(palette.foreground),
                    quiet_answer(
                        button(text("x").size(12).color(palette.muted))
                            .on_press_maybe(self.enabled.then(|| remove.clone()))
                            .padding([0, 4])
                            .style(|_, _| button::Style::default())
                            .into(),
                        self.enabled,
                        id,
                        (self.keyed)(remove, next),
                    ),
                ]
                .spacing(4)
                .align_y(Center),
            )
            .padding([2, 8])
            .style(move |_| {
                iced::widget::container::Style::default()
                    .background(palette.background)
                    .border(border::rounded(12).width(1).color(palette.border))
            });
            chips = chips.push(chip);
        }
        let can_add = self.enabled && self.error.is_none() && !self.input.is_empty();
        let add = self.on_add.clone();
        let input = text_input(&self.placeholder, self.input)
            .id(input_id.clone())
            .on_input_maybe(self.enabled.then_some(self.on_input))
            .on_submit_maybe(can_add.then_some(add))
            .width(180)
            .padding([4, 8])
            .style(move |_, status| input_style(palette, status));
        let input = tab_field(input, self.enabled);
        let plus = quiet_answer(
            button(text("+").size(14))
                .on_press_maybe(can_add.then(|| self.on_add.clone()))
                .padding([4, 10])
                .style(move |_, status| secondary(palette, status))
                .into(),
            can_add,
            add_id(&self.id),
            (self.keyed)(self.on_add, input_id),
        );
        let mut content = column![chips.push(input).push(plus).wrap()].spacing(4);
        if let Some(error) = self.error {
            content = content.push(text(error).size(12).color(palette.danger));
        }
        content.into()
    }
}

pub(crate) fn input_id(id: &str) -> String {
    format!("{id}-input")
}

pub(crate) fn add_id(id: &str) -> String {
    format!("{id}-add")
}

pub(crate) fn remove_id(id: &str, index: usize) -> String {
    format!("{id}-remove-{index}")
}

pub(crate) fn secondary(palette: Palette, status: button::Status) -> button::Style {
    crate::ui::secondary_style(palette, status)
}

/// Plain text that reads as a link, for escape hatches that shouldn't
/// compete with the main button.
pub(crate) fn link(palette: Palette, status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: if matches!(status, button::Status::Hovered) {
            palette.foreground
        } else {
            palette.muted
        },
        ..button::Style::default()
    }
}

pub(crate) fn input_style(
    palette: Palette,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    iced::widget::text_input::Style {
        background: palette.background.into(),
        border: border::rounded(crate::ui::CONTROL_RADIUS).width(1).color(
            if matches!(status, iced::widget::text_input::Status::Focused { .. }) {
                palette.primary
            } else {
                palette.border
            },
        ),
        icon: palette.muted,
        placeholder: palette.muted,
        value: palette.foreground,
        selection: palette.primary.scale_alpha(0.4),
    }
}
