//! The panel's Notes block and the dialog that edits notes over the Library
//! (plan 0076). The draft lives here, not in the window, so hiding the
//! window or a rescan never touches it.

use std::sync::Arc;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::text_editor::{self, Action, Binding, Content, KeyPress};
use iced::widget::{Space, column, container, row, scrollable, text};
use iced::{Background, Border, Color, Element, Fill, Task, border};
use jiff::Timestamp;
use wineo_core::library::{self, NOTES_MAX_CHARS, NotesSaved};
use wineo_core::paths::Paths;

use crate::library::Card;
use crate::theme::Palette;
use crate::ui::ScrollStyle;
use crate::{App, Message, focus_button, rescan, ui};

pub(crate) const PANEL_BUTTON_ID: &str = "panel-notes";
pub(crate) const EDITOR_ID: &str = "notes-editor";
pub(crate) const CANCEL_ID: &str = "notes-cancel";
pub(crate) const SAVE_ID: &str = "notes-save";
pub(crate) const KEEP_ID: &str = "notes-keep";
pub(crate) const DISCARD_ID: &str = "notes-discard";
pub(crate) const RELOAD_ID: &str = "notes-reload";
pub(crate) const SAVE_ANYWAY_ID: &str = "notes-save-anyway";
pub(crate) const QUIT_KEEP_ID: &str = "notes-quit-keep";
pub(crate) const QUIT_DISCARD_ID: &str = "notes-quit-discard";

pub(crate) const DISCARD_QUESTION: &str = "Discard changes to notes?";
/// The count shows from here on, so it's there before the limit is near.
const COUNT_FROM: usize = 3500;
/// About eight lines of 14 px text in the panel.
const PANEL_NOTES_HEIGHT: f32 = 8.0 * 14.0 * 1.3;
const EDITOR_HEIGHT: f32 = 240.0;
const EDITOR_MIN_HEIGHT: f32 = 96.0;

/// The notes being edited.
#[derive(Debug)]
pub(crate) struct Draft {
    /// The environment, its title, and its `added`, all as they were when
    /// the dialog opened, so a save never lands on another environment that
    /// took the name meanwhile.
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) added: Option<Timestamp>,
    /// The stored notes the text started from, which a save checks are
    /// still there.
    pub(crate) from: Option<Arc<str>>,
    pub(crate) content: Content,
    /// "Discard changes to notes?" is showing.
    pub(crate) asking: bool,
    /// The save in flight, by number.
    pub(crate) saving: Option<u64>,
    /// Why the last save didn't happen.
    pub(crate) problem: Option<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The environment was removed, or removed and made again.
    Gone,
    /// The stored notes are no longer the ones the text started from; they
    /// are these now.
    Changed(Option<Arc<str>>),
    Failed(String),
}

impl Draft {
    fn new(card: &Card) -> Self {
        Self {
            name: card.name.clone(),
            title: card.display_title.clone(),
            added: card.added,
            from: card.notes.clone(),
            content: Content::with_text(card.notes.as_deref().unwrap_or_default()),
            asking: false,
            saving: None,
            problem: None,
        }
    }

    pub(crate) fn text(&self) -> String {
        self.content.text()
    }

    /// The text differs from what it started as, once both are cleaned the
    /// way a save cleans them.
    pub(crate) fn changed(&self) -> bool {
        library::clean_notes(&self.text()) != self.from.as_deref().and_then(library::clean_notes)
    }

    /// The characters a save would store.
    pub(crate) fn length(&self) -> usize {
        library::clean_notes(&self.text()).map_or(0, |notes| notes.chars().count())
    }

    pub(crate) fn fits(&self) -> bool {
        self.length() <= NOTES_MAX_CHARS
    }

    fn can_save(&self) -> bool {
        self.saving.is_none() && !self.asking && self.fits()
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// The panel's Add notes or Edit for this environment.
    Open(String),
    Edit(Action),
    Save,
    Cancel,
    KeepEditing,
    Discard,
    /// Takes the stored notes in place of the text.
    Reload,
    /// Saves over notes changed elsewhere.
    SaveAnyway,
    Saved(u64, Result<NotesSaved, String>),
    /// The close prompt's Keep editing and Discard.
    QuitKeep,
    QuitDiscard,
}

impl Event {
    /// Input from the panel, which an overlay or dialog blocks. The rest are
    /// the dialog's own.
    pub(crate) fn is_input(&self) -> bool {
        matches!(self, Self::Open(_))
    }
}

/// Writes the notes, and rereads the rescan's cache whatever happened.
pub(crate) fn save(
    paths: &Paths,
    watch: &rescan::Watch,
    name: &str,
    added: Option<Timestamp>,
    from: Option<&str>,
    notes: &str,
) -> Result<NotesSaved, String> {
    let result = library::set_notes_for(paths, name, added, from, notes);
    let _ = watch.refresh_library_entry(paths, name);
    result.map_err(|error| crate::sort_control::error_text(paths, &error))
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Open(name) => app.open_notes(&name),
        Event::Edit(action) => {
            if let Some(draft) = &mut app.notes
                && (draft.saving.is_none() || !action.is_edit())
            {
                draft.content.perform(action);
            }
            Task::none()
        }
        Event::Save => app.save_notes(false),
        Event::SaveAnyway => app.save_notes(true),
        Event::Cancel => app.leave_notes(),
        Event::KeepEditing => {
            if let Some(draft) = &mut app.notes {
                draft.asking = false;
            }
            focus(EDITOR_ID)
        }
        Event::Discard => app.close_notes(),
        Event::Reload => {
            let Some(draft) = &mut app.notes else {
                return Task::none();
            };
            let Some(Problem::Changed(stored)) = draft.problem.take() else {
                return Task::none();
            };
            draft.content = Content::with_text(stored.as_deref().unwrap_or_default());
            draft.from = stored;
            focus(EDITOR_ID)
        }
        Event::Saved(number, result) => app.notes_saved(number, result),
        Event::QuitKeep => {
            app.close_prompt = false;
            app.close_notes = false;
            focus(EDITOR_ID)
        }
        Event::QuitDiscard => {
            app.close_prompt = false;
            app.close_notes = false;
            app.notes = None;
            app.quit_requested()
        }
    }
}

/// Keys while the dialog is open, captured or not: the editor's bindings
/// only swallow Escape, Ctrl+Enter, and Tab, so each press acts once, here.
/// Nothing reaches the Library behind it.
pub(crate) fn key(app: &mut App, key: &Key, modifiers: Modifiers) -> Task<Message> {
    let Some(draft) = &mut app.notes else {
        return Task::none();
    };
    match key {
        Key::Named(Named::Escape) if draft.asking => {
            draft.asking = false;
            focus(EDITOR_ID)
        }
        Key::Named(Named::Escape) => app.leave_notes(),
        Key::Named(Named::Enter) if modifiers.control() => app.save_notes(false),
        Key::Named(Named::Tab) => {
            let ids = controls(draft);
            iced::advanced::widget::operate(focus_button::cycle(&ids, modifiers.shift())).discard()
        }
        _ => Task::none(),
    }
}

/// The close prompt's keys while it asks about notes: Escape keeps editing.
pub(crate) fn quit_key(app: &mut App, key: &Key, modifiers: Modifiers) -> Task<Message> {
    match key {
        Key::Named(Named::Escape) => update(app, Event::QuitKeep),
        Key::Named(Named::Tab) => iced::advanced::widget::operate(focus_button::cycle(
            &[QUIT_KEEP_ID, QUIT_DISCARD_ID],
            modifiers.shift(),
        ))
        .discard(),
        _ => Task::none(),
    }
}

/// The dialog's Tab stops in order.
fn controls(draft: &Draft) -> Vec<&'static str> {
    if draft.asking {
        return vec![KEEP_ID, DISCARD_ID];
    }
    let mut ids = vec![EDITOR_ID];
    if matches!(draft.problem, Some(Problem::Changed(_))) && draft.saving.is_none() {
        ids.extend([RELOAD_ID, SAVE_ANYWAY_ID]);
    }
    if draft.saving.is_none() {
        ids.push(CANCEL_ID);
    }
    if draft.can_save() {
        ids.push(SAVE_ID);
    }
    ids
}

fn focus(id: &'static str) -> Task<Message> {
    iced::widget::operation::focus(iced::widget::Id::new(id))
}

/// The editor's own keys, with the ones the dialog acts on swallowed: a
/// focused editor would otherwise unfocus on Escape and break the line on
/// Ctrl+Enter, and an ignored Tab would reach the Library's.
fn key_binding(press: KeyPress) -> Option<Binding<Message>> {
    let focused = matches!(press.status, text_editor::Status::Focused { .. });
    let dialog_key = match press.key.as_ref() {
        Key::Named(Named::Escape | Named::Tab) => true,
        Key::Named(Named::Enter) => press.modifiers.control(),
        _ => false,
    };
    if focused && dialog_key {
        return Some(Binding::Sequence(Vec::new()));
    }
    Binding::from_key_press(press)
}

impl App {
    pub(crate) fn open_notes(&mut self, name: &str) -> Task<Message> {
        if self.notes.is_some() || self.closing || self.exiting {
            return Task::none();
        }
        let Some(card) = self.cards.iter().find(|card| card.name == name) else {
            return Task::none();
        };
        self.notes = Some(Draft::new(card));
        self.close_library_menus();
        focus(EDITOR_ID)
    }

    /// Cancel and Escape: asks first when the text has changed.
    fn leave_notes(&mut self) -> Task<Message> {
        let Some(draft) = &mut self.notes else {
            return Task::none();
        };
        if draft.saving.is_some() {
            return Task::none();
        }
        if draft.changed() {
            draft.asking = true;
            return focus(KEEP_ID);
        }
        self.close_notes()
    }

    fn close_notes(&mut self) -> Task<Message> {
        if self.notes.take().is_none() {
            return Task::none();
        }
        // Back to the panel's button, if the panel still shows it.
        focus(PANEL_BUTTON_ID)
    }

    /// Saves the text against the notes it started from, or with
    /// `anyway`, against the ones found changed elsewhere.
    fn save_notes(&mut self, anyway: bool) -> Task<Message> {
        let Some(draft) = &mut self.notes else {
            return Task::none();
        };
        if !draft.can_save() {
            return Task::none();
        }
        let from = if anyway {
            match &draft.problem {
                Some(Problem::Changed(stored)) => stored.clone(),
                _ => return Task::none(),
            }
        } else {
            if !draft.changed() {
                return self.close_notes();
            }
            draft.from.clone()
        };
        self.notes_generation = self.notes_generation.wrapping_add(1);
        let number = self.notes_generation;
        draft.saving = Some(number);
        let paths = self.paths.clone();
        let watch = self.shown.clone();
        let name = draft.name.clone();
        let added = draft.added;
        let notes = draft.text();
        crate::task::blocking_value(
            move || save(&paths, &watch, &name, added, from.as_deref(), &notes),
            move |result| Message::Notes(Event::Saved(number, result.and_then(|saved| saved))),
        )
    }

    fn notes_saved(&mut self, number: u64, result: Result<NotesSaved, String>) -> Task<Message> {
        let Some(draft) = self
            .notes
            .as_mut()
            .filter(|draft| draft.saving == Some(number))
        else {
            return Task::none();
        };
        draft.saving = None;
        if self.exiting {
            return Task::none();
        }
        let problem = match result {
            Ok(NotesSaved::Set(_)) => None,
            Ok(NotesSaved::Gone) => Some(Problem::Gone),
            Ok(NotesSaved::Changed(stored)) => Some(Problem::Changed(stored)),
            Err(error) => Some(Problem::Failed(error)),
        };
        let reads = self.outdate_reads();
        let Some(draft) = &mut self.notes else {
            return reads;
        };
        let shown = match problem {
            None => {
                // What the file holds now, which the next save compares
                // against, not the text as typed.
                let stored: Option<Arc<str>> = library::clean_notes(&draft.text()).map(Arc::from);
                let name = draft.name.clone();
                let added = draft.added;
                let before = self.shown_order();
                let shown = match self
                    .cards
                    .iter_mut()
                    .find(|card| card.name == name && card.added == added)
                {
                    Some(card) => {
                        card.notes = stored;
                        self.flags_edited(&before)
                    }
                    None => Task::none(),
                };
                Task::batch([shown, self.close_notes()])
            }
            Some(problem) => {
                let gone = problem == Problem::Gone;
                draft.problem = Some(problem);
                if gone {
                    self.reload_library_once()
                } else {
                    Task::none()
                }
            }
        };
        Task::batch([reads, shown])
    }

    /// A notes save is in flight, which closing the window waits for.
    pub(crate) fn notes_saving(&self) -> bool {
        self.notes
            .as_ref()
            .is_some_and(|draft| draft.saving.is_some())
    }

    /// Quitting would throw away typed text, so it asks first.
    pub(crate) fn notes_unsaved(&self) -> bool {
        self.notes
            .as_ref()
            .is_some_and(|draft| draft.saving.is_none() && draft.changed())
    }

    /// The panel's Notes block: Add notes, or the notes cut to about eight
    /// lines with Edit.
    pub(crate) fn notes_block<'a>(&self, card: &'a Card) -> Element<'a, Message> {
        let palette = self.palette;
        let open = Message::Notes(Event::Open(card.name.clone()));
        let Some(notes) = &card.notes else {
            return row![panel_button("Add notes", palette, open)].into();
        };
        column![
            crate::ends::ends(
                text("Notes").color(palette.muted).width(Fill),
                panel_button("Edit", palette, open),
                8.0,
                crate::ends::MIN_LEFT,
            ),
            container(
                text(notes.as_ref())
                    .size(14)
                    .color(palette.foreground)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .width(Fill)
            .max_height(PANEL_NOTES_HEIGHT)
            .clip(true),
        ]
        .spacing(8)
        .into()
    }

    /// The dialog over the Library.
    pub(crate) fn notes_view(&self) -> Option<Element<'_, Message>> {
        let draft = self.notes.as_ref()?;
        let palette = self.palette;
        let saving = draft.saving.is_some();
        let height = (self.window_size.height - 280.0).clamp(EDITOR_MIN_HEIGHT, EDITOR_HEIGHT);
        let mut editor = iced::widget::text_editor(&draft.content)
            .id(iced::widget::Id::new(EDITOR_ID))
            .key_binding(key_binding)
            .wrapping(text::Wrapping::WordOrGlyph)
            .size(14)
            .padding(8)
            .style(move |_, _| editor_style(palette));
        // Read-only while saving, so nothing typed after the save started
        // is lost when the dialog closes.
        if !saving {
            editor = editor.on_action(|action| Message::Notes(Event::Edit(action)));
        }
        let field = container(crate::wheel::scale(
            scrollable(editor).wineo_style(palette).height(height),
            crate::WHEEL_STEP_SCALE,
        ))
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(palette.background)
                .border(
                    border::rounded(ui::CONTROL_RADIUS)
                        .width(1)
                        .color(palette.border),
                )
        });
        let mut content = column![ui::section_heading(&draft.title, palette), field].spacing(12);
        let length = draft.length();
        if length > COUNT_FROM {
            content = content.push(
                text(format!(
                    "{} / {}",
                    thousands(length),
                    thousands(NOTES_MAX_CHARS)
                ))
                .size(13)
                .color(if draft.fits() {
                    palette.muted
                } else {
                    palette.warning
                }),
            );
        }
        if let Some(problem) = &draft.problem {
            let line = match problem {
                Problem::Gone => "Not saved: it's no longer in the library.".to_owned(),
                Problem::Changed(_) => "The notes were changed elsewhere.".to_owned(),
                Problem::Failed(error) => format!("Couldn't save the notes: {error}"),
            };
            content = content.push(
                text(line)
                    .size(13)
                    .color(palette.danger)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
            if matches!(problem, Problem::Changed(_)) && !draft.asking {
                content = content.push(
                    row![
                        dialog_button(
                            "Reload",
                            palette,
                            RELOAD_ID,
                            !saving,
                            Message::Notes(Event::Reload)
                        ),
                        dialog_button(
                            "Save anyway",
                            palette,
                            SAVE_ANYWAY_ID,
                            !saving && draft.fits(),
                            Message::Notes(Event::SaveAnyway),
                        ),
                    ]
                    .spacing(12),
                );
            }
        }
        let controls: Element<'_, Message> = if draft.asking {
            row![
                text(DISCARD_QUESTION).width(Fill),
                dialog_button(
                    "Keep editing",
                    palette,
                    KEEP_ID,
                    true,
                    Message::Notes(Event::KeepEditing)
                ),
                dialog_button(
                    "Discard",
                    palette,
                    DISCARD_ID,
                    true,
                    Message::Notes(Event::Discard)
                ),
            ]
            .spacing(12)
            .align_y(iced::Center)
            .into()
        } else {
            let can_save = draft.can_save();
            row![
                Space::new().width(Fill),
                dialog_button(
                    "Cancel",
                    palette,
                    CANCEL_ID,
                    !saving,
                    Message::Notes(Event::Cancel)
                ),
                focus_button::control(
                    ui::accent_button(
                        "Save",
                        palette.primary,
                        can_save,
                        Message::Notes(Event::Save)
                    ),
                    can_save,
                    SAVE_ID,
                    Message::Notes(Event::Save),
                ),
            ]
            .spacing(12)
            .into()
        };
        content = content.push(controls);
        Some(
            container(content.spacing(16))
                .padding(24)
                .width((self.window_size.width - 40.0).clamp(280.0, 600.0))
                .style(move |_| ui::section_style(palette))
                .into(),
        )
    }

    /// The close prompt's second wording, for typed notes.
    pub(crate) fn quit_notes_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        column![
            text(DISCARD_QUESTION),
            row![
                dialog_button(
                    "Keep editing",
                    palette,
                    QUIT_KEEP_ID,
                    true,
                    Message::Notes(Event::QuitKeep)
                ),
                dialog_button(
                    "Discard",
                    palette,
                    QUIT_DISCARD_ID,
                    true,
                    Message::Notes(Event::QuitDiscard)
                ),
            ]
            .spacing(12),
        ]
        .spacing(16)
        .into()
    }
}

fn panel_button(
    label: &'static str,
    palette: Palette,
    message: Message,
) -> Element<'static, Message> {
    focus_button::control(
        ui::secondary_button(label, palette)
            .on_press(message.clone())
            .into(),
        true,
        PANEL_BUTTON_ID,
        message,
    )
}

fn dialog_button(
    label: &'static str,
    palette: Palette,
    id: &'static str,
    enabled: bool,
    message: Message,
) -> Element<'static, Message> {
    focus_button::control(
        ui::secondary_button(label, palette)
            .on_press_maybe(enabled.then(|| message.clone()))
            .into(),
        enabled,
        id,
        message,
    )
}

/// Transparent and borderless: the field around the scroll area draws the
/// edge, which the editor's own would scroll away with its text.
fn editor_style(palette: Palette) -> text_editor::Style {
    text_editor::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        value: palette.foreground,
        placeholder: palette.muted,
        selection: Color {
            a: 0.4,
            ..palette.primary
        },
    }
}

/// `4000` as "4,000".
fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests;
