use crate::ui::tooltip;
use std::fmt;

use iced::advanced::text::{self, Paragraph};
use iced::widget::{container, text as label};
use iced::{Element, Font, Size, alignment, border};

use wineo_core::capabilities::{Capabilities, Feature};

use super::Event;
use super::choice::{Menu, shaped_choice};
use super::load::RunnerChoice;
use crate::Message;
use crate::theme::Palette;

const WIDTH: f32 = 260.0;
const TEXT_SIZE: f32 = 16.0;
// Leave room for the padding, arrow, and a gap before the arrow.
const LABEL_WIDTH: f32 = WIDTH - 44.0;

#[derive(Debug, Clone, PartialEq, Eq)]
struct OptionLabel {
    choice: RunnerChoice,
    label: String,
}

impl fmt::Display for OptionLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// The runners `capabilities` can use: only the CrossOver apps that work
/// where Wine and Proton runners aren't available, plus whatever is set now.
/// `proton` is unknown for one that doesn't resolve.
pub(super) fn offered<'a>(
    runners: &'a [RunnerChoice],
    selected: &'a str,
    capabilities: Capabilities,
) -> impl Iterator<Item = &'a RunnerChoice> {
    let linux = capabilities.has(Feature::LinuxRunners);
    runners.iter().filter(move |choice| {
        linux
            || choice.name == selected
            || (wineo_core::crossover::is_name(&choice.name) && choice.proton.is_some())
    })
}

/// `id` is the dropdown's, and `menu` the page's open list.
#[allow(clippy::too_many_arguments)]
pub(super) fn picker(
    id: &'static str,
    menu: Option<&Menu>,
    runners: &[RunnerChoice],
    selected: &str,
    capabilities: Capabilities,
    locked: bool,
    palette: Palette,
    on_pick: fn(RunnerChoice) -> Event,
) -> Element<'static, Message> {
    let options: Vec<_> = offered(runners, selected, capabilities)
        .map(|choice| OptionLabel {
            choice: choice.clone(),
            label: fit(&crate::runner_label::labeled(&choice.name, choice.launcher)),
        })
        .collect();
    let selected_option = options
        .iter()
        .find(|option| option.choice.name == selected)
        .cloned();
    let full = runners
        .iter()
        .find(|choice| choice.name == selected)
        .map_or_else(
            || selected.to_owned(),
            |choice| crate::runner_label::labeled(&choice.name, choice.launcher),
        );
    let shown = fit(&full);
    let control: Element<'static, Message> = if locked {
        container(
            label(shown.clone())
                .size(TEXT_SIZE)
                .font(Font::DEFAULT)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None)
                .color(palette.muted),
        )
        .width(WIDTH)
        .padding([5, 10])
        .style(move |_| {
            container::Style::default()
                .background(palette.surface)
                .border(border::rounded(4).width(1).color(palette.border))
        })
        .into()
    } else {
        shaped_choice(
            menu,
            id,
            options,
            selected_option.as_ref(),
            move |option| on_pick(option.choice),
            text::Shaping::Advanced,
            palette,
        )
    };
    // Always there, since adding it would rebuild the dropdown and drop its
    // focus. It draws nothing for a name that fits or behind the open list.
    let hidden = shown == full || menu.is_some();
    tooltip(
        control,
        if hidden { String::new() } else { full },
        move |full| {
            container(label(full).size(14).color(palette.foreground))
                .max_width(480)
                .into()
        },
        iced::widget::tooltip::Position::Top,
    )
    .padding(8)
    .gap(4)
    .delay(std::time::Duration::from_millis(350))
    .style(move |_| {
        if hidden {
            return container::Style::default();
        }
        container::Style::default()
            .background(palette.surface)
            .border(border::rounded(4).width(1).color(palette.border))
    })
    .into()
}

fn measured_width(value: &str) -> f32 {
    #[cfg(test)]
    crate::fonts::install_once();
    type Paragraph = <iced::Renderer as text::Renderer>::Paragraph;
    Paragraph::with_text(text::Text {
        content: value,
        bounds: Size::INFINITE,
        size: TEXT_SIZE.into(),
        line_height: text::LineHeight::default(),
        font: Font::DEFAULT,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Center,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

fn fit(value: &str) -> String {
    if measured_width(value) <= LABEL_WIDTH {
        return value.to_owned();
    }
    let chars: Vec<_> = value.chars().collect();
    let shortened = |keep: usize| {
        let left = keep.div_ceil(2);
        let right = keep / 2;
        chars[..left]
            .iter()
            .chain(std::iter::once(&'…'))
            .chain(chars[chars.len() - right..].iter())
            .collect::<String>()
    };
    let (mut low, mut high) = (0, chars.len());
    while low + 1 < high {
        let keep = (low + high) / 2;
        if measured_width(&shortened(keep)) <= LABEL_WIDTH {
            low = keep;
        } else {
            high = keep;
        }
    }
    shortened(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_fit_and_keep_both_ends_without_changing_the_runner() {
        for name in [
            "GE-Proton-Experimental-Extremely-Long-Runner-Build-2026-09-30-x86_64",
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW",
            "非常に長いランナー名とバージョン情報非常に長いランナー名とバージョン情報",
        ] {
            let shown = fit(name);
            assert!(shown.contains('…'));
            assert!(measured_width(&shown) <= LABEL_WIDTH);
            assert_eq!(shown.chars().next(), name.chars().next());
            assert_eq!(shown.chars().last(), name.chars().last());
            let option = OptionLabel {
                choice: RunnerChoice {
                    name: name.to_owned(),
                    launcher: None,
                    proton: Some(true),
                },
                label: shown,
            };
            assert_eq!(option.choice.name, name);
        }
        assert_eq!(fit("GE-Proton10-10"), "GE-Proton10-10");
        assert_eq!(fit("wine"), "wine");
    }
}
