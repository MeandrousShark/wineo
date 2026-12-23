//! The card a store page's review lists what it will do in: a label and a
//! value to a row, with a control for what can still change.

use std::path::Path;

use iced::widget::{column, row, text};
use iced::{Center, Element, Fill};
use wineo_core::config::Arch;

use super::frame;
use crate::language::tr;
use crate::runner_label::Choice;
use crate::theme::Palette;
use crate::ui::{NotedPlaceholder, PickListStyle, pick_list, secondary_button, text_input};

/// An install or migration review's label column.
pub(super) const LABEL_WIDTH: f32 = 120.0;

pub(super) struct ReviewCard<'a, Event> {
    rows: Vec<Element<'a, Event>>,
    label_width: f32,
    palette: Palette,
}

impl<'a, Event: Clone + 'a> ReviewCard<'a, Event> {
    pub(super) fn new(label_width: f32, palette: Palette) -> Self {
        Self {
            rows: Vec::new(),
            label_width,
            palette,
        }
    }

    pub(super) fn heading(&mut self, title: &'a str) {
        self.push(crate::ui::section_heading(title, self.palette));
    }

    fn push(&mut self, row: impl Into<Element<'a, Event>>) {
        self.rows.push(row.into());
    }

    /// A value the review only shows.
    pub(super) fn shown(&mut self, label: String, value: String) {
        self.push(
            row![
                text(label)
                    .color(self.palette.muted)
                    .width(self.label_width),
                text(value).width(Fill)
            ]
            .spacing(12),
        );
    }

    pub(super) fn control(&mut self, label: String, control: impl Into<Element<'a, Event>>) {
        self.push(
            row![
                text(label)
                    .color(self.palette.muted)
                    .width(self.label_width),
                control.into()
            ]
            .spacing(12)
            .align_y(Center),
        );
    }

    /// A field for `value`, showing `default` while it's empty. It takes no
    /// input unless `idle`.
    pub(super) fn field(
        &mut self,
        label: String,
        default: &str,
        value: &str,
        idle: bool,
        input: fn(String) -> Event,
        done: Event,
    ) {
        let palette = self.palette;
        self.control(
            label,
            text_input(default, value)
                .on_input_maybe(idle.then_some(input))
                .on_submit_maybe(idle.then_some(done))
                .padding([6, 10])
                .width(Fill)
                .style(move |_, status| crate::chips::input_style(palette, status)),
        );
    }

    /// The button under the folder's field, on its own line so a narrow
    /// window doesn't squeeze the field away.
    pub(super) fn browse(&mut self, idle: bool, browse: Event) {
        self.control(
            String::new(),
            secondary_button(tr!("flows-browse"), self.palette)
                .on_press_maybe(idle.then_some(browse)),
        );
    }

    /// The folder an install goes to. An `editable` review says it only once
    /// one is `typed`, under the field.
    pub(super) fn folder(&mut self, folder: &Path, editable: bool, typed: &str) {
        let label = if !editable {
            tr!("store-row-folder")
        } else if !typed.trim().is_empty() {
            String::new()
        } else {
            return;
        };
        self.shown(label, folder.display().to_string());
    }

    pub(super) fn runner(
        &mut self,
        runners: &[Choice],
        chosen: Option<&str>,
        pick: fn(String) -> Event,
    ) {
        self.control(
            tr!("store-row-runner"),
            pick_list(
                runners.to_vec(),
                chosen.map(|name| Choice::find(runners, name)),
                move |choice: Choice| pick(choice.name),
            )
            .noted_placeholder(tr!("store-choose-runner"))
            .wineo_style(self.palette),
        );
    }

    pub(super) fn arch(&mut self, chosen: Option<Arch>, pick: fn(Arch) -> Event) {
        self.control(
            tr!("store-row-arch"),
            pick_list([Arch::Win64, Arch::Win32], chosen, pick)
                .noted_placeholder(tr!("store-choose-arch"))
                .wineo_style(self.palette),
        );
    }

    pub(super) fn view(self) -> Element<'a, Event> {
        frame::card(column(self.rows).spacing(8), self.palette)
    }
}
