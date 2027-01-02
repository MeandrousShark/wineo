//! An emulated game's own settings: the section named for its emulator. What
//! they hold and what saving them writes is in `form/emulator.rs`.

use iced::widget::{Space, column, container, text};
use iced::{Element, Fill};
use wineo_core::capabilities::Feature;
use wineo_core::emulator::{Emulator, Key, Reason, one_line};
use wineo_core::source::Platform;

use super::choice::{Menu, choice};
use super::form::{EmulatorValues, EnvRow, KeyValue, Problem, key_label};
use super::press::{self, Press};
use super::view::{TAGS_ID, locked_choice, setting_row, with_slot};
use super::{Editor, Event, List, Page, Step};
use crate::Message;
use crate::chips::{self, input_style};
use crate::fold_row::fold_row;
use crate::language::{self, tr};
use crate::theme::Palette;
use crate::ui::{tab_field, text_input};

/// Wide enough for a name like `Graphics.Settings.wideScreenHack`.
const NAME_WIDTH: f32 = 300.0;
/// The least a value keeps beside its name before it folds under it.
const MIN_VALUE_WIDTH: f32 = 120.0;
const NEW_NAME_ID: &str = "settings-emulator-option-new-name";
const NEW_VALUE_ID: &str = "settings-emulator-option-new-value";
const ADD_ID: &str = "settings-emulator-option-add";

/// An edit to the section.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    /// None leaves the setting to the emulator.
    Key(Key, Option<String>),
    OptionName(usize, String),
    OptionValue(usize, String),
    OptionRemove(usize),
    NewName(String),
    NewValue(String),
    Add,
}

fn send(edit: Edit) -> Message {
    Message::Settings(Event::Emulator(edit))
}

fn key_id(key: Key) -> String {
    format!("settings-emulator-{}", key.name())
}
fn key_remove_id(key: Key) -> String {
    format!("{}-remove", key_id(key))
}
fn option_id(index: usize, part: &str) -> String {
    format!("settings-emulator-option-{index}-{part}")
}

/// The next Tab stop after the section, for a key that clears its last row:
/// the first tag's x, or the field when there are no tags.
fn after_id(editor: &Editor) -> String {
    if editor.form.draft.list(List::Tags).is_empty() {
        chips::input_id(TAGS_ID)
    } else {
        chips::remove_id(TAGS_ID, 0)
    }
}

impl Editor {
    /// The game's own settings, where the page shows them: in an emulator
    /// that takes some, or in another while there's one to clear.
    pub(super) fn emulator_section(&self) -> Option<&EmulatorValues> {
        self.form.draft.emulation.as_ref().filter(|values| {
            self.has(Feature::Emulators) && (values.emulator().takes_settings() || values.any())
        })
    }
    /// Whether the section shows a control for `edit`.
    pub(super) fn accepts_emulator(&self, edit: &Edit) -> bool {
        self.emulator_section().is_some_and(|values| match edit {
            Edit::Key(_, None) | Edit::OptionRemove(_) => true,
            Edit::Key(key, Some(_)) => values.offers(*key),
            _ => values.emulator().takes_settings(),
        })
    }
}

impl Page {
    pub(super) fn emulator_edit(&mut self, edit: Edit) -> Step {
        let Some(editor) = self.editor_mut() else {
            return Step::none();
        };
        let Some(values) = &mut editor.form.draft.emulation else {
            return Step::none();
        };
        match edit {
            Edit::Key(key, typed) => values.set(key, typed),
            Edit::OptionName(index, name) => {
                if let Some(row) = values.options.get_mut(index) {
                    row.key = name;
                }
            }
            Edit::OptionValue(index, value) => {
                if let Some(row) = values.options.get_mut(index) {
                    row.value = value;
                }
            }
            Edit::OptionRemove(index) => {
                if index < values.options.len() {
                    values.options.remove(index);
                }
            }
            // Not in the draft until it's added.
            Edit::NewName(name) => {
                editor.new_option.key = name;
                return Step::none();
            }
            Edit::NewValue(value) => {
                editor.new_option.value = value;
                return Step::none();
            }
            Edit::Add => {
                if !values.new_option(&editor.new_option).0 {
                    return Step::none();
                }
                values.options.push(std::mem::take(&mut editor.new_option));
            }
        }
        self.edited();
        Step::none()
    }
}

/// The section's heading.
pub(super) fn title(values: &EmulatorValues) -> String {
    crate::words::platform(Platform::Emulated(values.emulator()))
}

pub(super) fn view<'a>(
    editor: &'a Editor,
    values: &'a EmulatorValues,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let emulator = values.emulator();
    let loaded = editor.form.loaded.emulation.as_ref();
    let takes = emulator.takes_settings();
    // Every row has a slot, so one that goes doesn't move the rest.
    let mut content = column![];
    if !takes {
        // Every setting here is ignored for the same reason.
        let ignored = tr!(
            "settings-emulator-ignored",
            reason = language::text(&Reason::Lacks(emulator).text())
        );
        content = content.push(spaced(
            text(ignored).size(13).color(palette.warning).into(),
            12.0,
        ));
    }
    for key in Key::ALL {
        let row = if values.offers(key) {
            Some(key_row(values, key, menu, locked, palette))
        } else if values.is_set(key) {
            Some(leftover_row(editor, values, key, locked, palette))
        } else {
            None
        };
        content = content.push(match row {
            Some(row) => {
                let problem = takes
                    .then(|| values.key_problem(loaded, key))
                    .flatten()
                    .map(|problem| problem_text(problem, palette));
                spaced(with_slot(row, problem, 6.0), 12.0)
            }
            None => Space::new().into(),
        });
    }
    if takes {
        if !values.offers(Key::Resolution) {
            content = content.push(spaced(
                note(tr!("settings-emulator-resolution-note"), palette),
                6.0,
            ));
        }
        content = content.push(note(
            tr!("settings-emulator-note", emulator = emulator.name()),
            palette,
        ));
    }
    if takes || !values.options.is_empty() {
        let gap = if takes { 20.0 } else { 0.0 };
        content = content.push(
            container(options(editor, values, locked, palette))
                .padding(iced::Padding::ZERO.top(gap)),
        );
    }
    content.into()
}

fn spaced(content: Element<'_, Message>, below: f32) -> Element<'_, Message> {
    container(content)
        .padding(iced::Padding::ZERO.bottom(below))
        .into()
}

/// A muted line about the section's settings. A setting's name can be too long
/// for a narrow window's line, so it may break inside one.
fn note<'a>(words: String, palette: Palette) -> Element<'a, Message> {
    text(words)
        .size(13)
        .color(palette.muted)
        .wrapping(text::Wrapping::WordOrGlyph)
        .into()
}

/// A setting that's ignored as it is, or that an edit would leave ignored.
fn problem_text<'a>(problem: Problem, palette: Palette) -> Element<'a, Message> {
    let color = if problem.blocks {
        palette.danger
    } else {
        palette.warning
    };
    message(problem.text, color)
}

/// What a row says about itself, which can name an option too long for a
/// narrow window's line, so it may break inside one.
fn message<'a>(words: String, color: iced::Color) -> Element<'a, Message> {
    text(words)
        .size(12)
        .color(color)
        .wrapping(text::Wrapping::WordOrGlyph)
        .into()
}

fn key_row<'a>(
    values: &EmulatorValues,
    key: Key,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let selected = values.value(key);
    let control = if locked {
        locked_choice(&selected.to_string(), palette)
    } else {
        choice(
            menu,
            key_id(key),
            values.choices(key),
            Some(&selected),
            move |value: KeyValue| Event::Emulator(Edit::Key(key, value.typed)),
            palette,
        )
    };
    setting_row(key_label(key), control, None, palette)
}

/// A setting the emulator doesn't have, which can only be cleared.
fn leftover_row<'a>(
    editor: &Editor,
    values: &EmulatorValues,
    key: Key,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let next = Key::ALL
        .into_iter()
        .skip_while(|other| *other != key)
        .skip(1)
        .find_map(|other| {
            if values.offers(other) {
                Some(key_id(other))
            } else {
                values.is_set(other).then(|| key_remove_id(other))
            }
        })
        .unwrap_or_else(|| {
            if values.options.is_empty() {
                after_id(editor)
            } else {
                option_id(0, "remove")
            }
        });
    let remove = press::secondary(
        key_remove_id(key),
        tr!("pages-remove"),
        !locked,
        Press::then(send(Edit::Key(key, None)), Some(next.into())),
        palette,
    );
    let shown = locked_choice(&values.value(key).to_string(), palette);
    setting_row(key_label(key), shown, Some(remove), palette)
}

/// `[emulation.options]`, laid out as the environment variables are, but
/// with wider names, so a row folds in a narrow window.
fn options<'a>(
    editor: &'a Editor,
    values: &'a EmulatorValues,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let takes = values.emulator().takes_settings();
    let name_placeholder = match values.emulator() {
        Emulator::RetroArch => tr!("settings-emulator-option-name-retroarch"),
        _ => tr!("settings-emulator-option-name-dolphin"),
    };
    let value_placeholder = tr!("settings-env-value-placeholder");
    let field = |placeholder: &str, value: &str, id: String| {
        text_input(placeholder, value)
            .id(id)
            .padding([6, 10])
            .style(move |_, status| input_style(palette, status))
    };
    let line = |name, value, button| fold_row(name, value, Some(button), MIN_VALUE_WIDTH);
    let mut rows = column![
        text(tr!("settings-emulator-options"))
            .font(crate::fonts::semibold())
            .color(palette.foreground)
    ]
    .spacing(12);
    // An emulator that takes none only has leftovers to clear.
    let hint = match values.emulator() {
        Emulator::Dolphin => Some(tr!("settings-emulator-options-note-dolphin")),
        Emulator::RetroArch => Some(tr!("settings-emulator-options-note-retroarch")),
        _ => None,
    };
    if let Some(hint) = hint {
        rows = rows.push(note(hint, palette));
    }
    let loaded = editor.form.loaded.emulation.as_ref();
    let problems = values.option_problems(loaded);
    for (index, (row, problem)) in values.options.iter().zip(problems).enumerate() {
        // A row the file has with a control character in it shows it escaped,
        // so it can only be cleared: typing would save the escape. One that an
        // input method put there can still be fixed.
        let escaped = [&row.key, &row.value]
            .iter()
            .any(|part| part.contains(char::is_control))
            && loaded.is_some_and(|loaded| loaded.options.contains(row));
        let edit = takes && !escaped && !locked;
        let shown = |part: &str| {
            if escaped {
                one_line(part)
            } else {
                part.to_owned()
            }
        };
        let name = field(
            &name_placeholder,
            &shown(&row.key),
            option_id(index, "name"),
        )
        .width(NAME_WIDTH)
        .on_input_maybe(edit.then_some(move |name| send(Edit::OptionName(index, name))));
        let value = field(
            &value_placeholder,
            &shown(&row.value),
            option_id(index, "value"),
        )
        .width(Fill)
        .on_input_maybe(edit.then_some(move |value| send(Edit::OptionValue(index, value))));
        // The next option takes this one's place, and its id.
        let next = if index + 1 < values.options.len() {
            option_id(index, "remove")
        } else if takes {
            NEW_NAME_ID.to_owned()
        } else {
            after_id(editor)
        };
        let remove = press::secondary(
            option_id(index, "remove"),
            "x",
            !locked,
            Press::then(send(Edit::OptionRemove(index)), Some(next.into())),
            palette,
        );
        let problem = problem
            .filter(|_| takes)
            .map(|problem| problem_text(problem, palette));
        rows = rows.push(with_slot(
            line(tab_field(name, edit), tab_field(value, edit), remove),
            problem,
            8.0,
        ));
    }
    if !takes {
        return rows.into();
    }
    let EnvRow { key, value } = &editor.new_option;
    let (fits, problem) = values.new_option(&editor.new_option);
    let can_add = fits && !locked;
    let name = field(&name_placeholder, key, NEW_NAME_ID.to_owned())
        .width(NAME_WIDTH)
        .on_input_maybe((!locked).then_some(|name| send(Edit::NewName(name))))
        .on_submit_maybe(can_add.then(|| send(Edit::Add)));
    let value = field(&value_placeholder, value, NEW_VALUE_ID.to_owned())
        .width(Fill)
        .on_input_maybe((!locked).then_some(|value| send(Edit::NewValue(value))))
        .on_submit_maybe(can_add.then(|| send(Edit::Add)));
    let add = press::secondary(
        ADD_ID,
        "+",
        can_add,
        Press::then(
            send(Edit::Add),
            Some(option_id(values.options.len(), "name").into()),
        ),
        palette,
    );
    let problem = problem.map(|words| message(words, palette.danger));
    // In a slot as the rows above are, so the typing goes on in the new
    // option's field when Enter adds it.
    rows.push(with_slot(
        line(tab_field(name, !locked), tab_field(value, !locked), add),
        problem,
        8.0,
    ))
    .into()
}
