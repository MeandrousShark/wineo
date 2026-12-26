//! The panel's Notes block and the notes view that takes the panel's place
//! to edit them (plan 0076). The draft lives here, not in the window, so
//! hiding the window or a rescan never touches it.

use std::sync::Arc;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::text_editor::{self, Action, Binding, Content, KeyPress};
use iced::widget::{Space, column, container, row, scrollable, text};
use iced::{Background, Color, Element, Fill, Task, border};
use jiff::Timestamp;
use wineo_core::library::{self, NOTES_MAX_CHARS, NotesSaved};
use wineo_core::paths::Paths;

use crate::language::{Saying, tr};
use crate::library::Card;
use crate::panel_buttons::Spot;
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
/// The view scrolls as a whole when the window is too short for it.
const SCROLL_ID: &str = "notes-scroll";

/// "Discard changes to notes?"
pub(crate) fn discard_question() -> String {
    tr!("notes-discard-question")
}
/// The count shows from here on, so it's there before the limit is near.
const COUNT_FROM: usize = 3500;
/// The panel shows this many lines of notes before cutting them.
const PANEL_NOTES_LINES: usize = 8;
/// Eight lines of 14 px text at the default line height.
const PANEL_NOTES_HEIGHT: f32 = PANEL_NOTES_LINES as f32 * 14.0 * 1.3;
const EDITOR_MIN_HEIGHT: f32 = 96.0;
/// The notes view covers the panel and its rail.
const VIEW_WIDTH: f32 = crate::grid_motion::DOCK_WIDTH;
const VIEW_PADDING: f32 = 16.0;
const VIEW_SPACING: f32 = 12.0;
const BUTTON_SPACING: f32 = 12.0;
const TITLE_SIZE: f32 = 16.0;
const LINE_SIZE: f32 = 13.0;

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
    Failed(Saying),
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
    Saved(u64, Result<NotesSaved, Saying>),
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
) -> Result<NotesSaved, Saying> {
    let result = library::set_notes_for(paths, name, added, from, notes);
    let _ = watch.refresh_library_entry(paths, name);
    result.map_err(|error| crate::sort_control::error_text(paths, &error))
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Open(name) => app.open_notes(&name),
        Event::Edit(action) => {
            // Read-only under a question, so nothing typed lands behind it.
            let covered = app.close_prompt;
            if let Some(draft) = &mut app.notes
                && !covered
                && !draft.asking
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
            if let Some(draft) = &mut app.notes {
                draft.asking = false;
            }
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
        Key::Named(Named::Enter) if crate::modifiers::primary(modifiers) => app.save_notes(false),
        Key::Named(Named::Tab) => {
            crate::library_menu::cycle(&controls(draft), modifiers.shift(), SCROLL_ID)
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

/// Focuses `id` and scrolls the dialog to it.
fn focus(id: &'static str) -> Task<Message> {
    crate::library_menu::focus(iced::widget::Id::new(id), SCROLL_ID)
}

/// The editor's own keys, with the ones the dialog acts on swallowed: a
/// focused editor would otherwise unfocus on Escape and break the line on
/// Ctrl+Enter, and an ignored Tab would reach the Library's.
fn key_binding(press: KeyPress) -> Option<Binding<Message>> {
    let focused = matches!(press.status, text_editor::Status::Focused { .. });
    let dialog_key = match press.key.as_ref() {
        Key::Named(Named::Escape | Named::Tab) => true,
        Key::Named(Named::Enter) => crate::modifiers::primary(press.modifiers),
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
        self.refocus(PANEL_BUTTON_ID)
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

    fn notes_saved(&mut self, number: u64, result: Result<NotesSaved, Saying>) -> Task<Message> {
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
        // A quit waiting on this save goes on only once the text is stored;
        // otherwise it's called off and the dialog says why.
        let quit = std::mem::take(&mut self.quit_after_notes);
        if quit {
            self.close_prompt = false;
            self.close_quietly = false;
            self.close_by = None;
        }
        let stored = problem.is_none();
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
        let quit = if !quit {
            Task::none()
        } else if stored {
            self.quit_requested()
        } else {
            // Called off: a quit from the tray or with the window hidden
            // must still show why.
            self.show_window()
        };
        Task::batch([reads, shown, quit])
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

    /// The panel's Notes block: Add notes, or the notes cut to eight lines
    /// with Edit.
    pub(crate) fn notes_block<'a>(&self, card: &'a Card) -> Element<'a, Message> {
        let palette = self.palette;
        let open = Message::Notes(Event::Open(card.name.clone()));
        let Some(notes) = &card.notes else {
            let add = panel_button(tr!("notes-add"), palette, open);
            return row![self.at_spot(add, Spot::Notes)].into();
        };
        column![
            crate::ends::ends(
                text(tr!("notes-title")).color(palette.muted).width(Fill),
                self.at_spot(panel_button(tr!("notes-edit"), palette, open), Spot::Notes),
                8.0,
                crate::ends::MIN_LEFT,
            ),
            container(crate::clamp_text::clamp_text(
                notes.as_ref(),
                14.0,
                PANEL_NOTES_LINES,
                palette.foreground,
            ))
            .width(Fill)
            .max_height(PANEL_NOTES_HEIGHT)
            .clip(true),
        ]
        .spacing(8)
        .into()
    }

    /// The notes view, docked to the window's right edge over the panel at
    /// the window's full height. It draws from the draft alone, so it stays
    /// when the game disappears or breaks mid-edit.
    pub(crate) fn notes_view(&self) -> Option<Element<'_, Message>> {
        let draft = self.notes.as_ref()?;
        let palette = self.palette;
        let saving = draft.saving.is_some();
        let length = draft.length();
        let fits = length <= NOTES_MAX_CHARS;
        let height = self.notes_editor_height(draft);
        // A fixed height, so the editor scrolls itself to keep the caret in
        // view while typing and moving.
        let mut editor = iced::widget::text_editor(&draft.content)
            .id(iced::widget::Id::new(EDITOR_ID))
            .key_binding(key_binding)
            .wrapping(text::Wrapping::WordOrGlyph)
            .size(14)
            .padding(8)
            .height(height)
            .style(move |_, status| editor_style(palette, status));
        // Read-only while saving, so nothing typed after the save started
        // is lost when the view closes, and under a question.
        if !saving && !draft.asking && !self.close_prompt {
            editor = editor.on_action(|action| Message::Notes(Event::Edit(action)));
        }
        let mut content = column![
            // A name with nowhere to break still wraps inside the view.
            ui::section_heading(&draft.title, palette).wrapping(text::Wrapping::WordOrGlyph),
            editor
        ];
        if length > COUNT_FROM {
            content = content.push(
                text(format!(
                    "{} / {}",
                    thousands(length),
                    thousands(NOTES_MAX_CHARS)
                ))
                .size(LINE_SIZE)
                .color(if fits { palette.muted } else { palette.warning }),
            );
        }
        if let Some(problem) = &draft.problem {
            let color = match problem {
                Problem::Gone | Problem::Failed(_) => palette.danger,
                // Reload and Save anyway recover from it.
                Problem::Changed(_) => palette.warning,
            };
            content = content.push(
                text(problem_line(problem))
                    .size(LINE_SIZE)
                    .color(color)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
            if matches!(problem, Problem::Changed(_)) && !draft.asking {
                content = content.push(
                    row![
                        dialog_button(
                            tr!("notes-reload"),
                            palette,
                            RELOAD_ID,
                            !saving,
                            Message::Notes(Event::Reload)
                        ),
                        dialog_button(
                            tr!("notes-save-anyway"),
                            palette,
                            SAVE_ANYWAY_ID,
                            !saving && fits,
                            Message::Notes(Event::SaveAnyway),
                        ),
                    ]
                    .spacing(12),
                );
            }
        }
        let controls = if draft.asking {
            question_row(discard_question(), palette)
        } else {
            let can_save = !saving && fits;
            let status: Element<'_, Message> = if saving {
                row![
                    crate::spinner::spinner(palette, 16.0),
                    text(tr!("notes-saving")).size(14).color(palette.muted),
                ]
                .spacing(8)
                .align_y(iced::Center)
                .into()
            } else {
                Space::new().into()
            };
            crate::ends::ends(
                status,
                row![
                    dialog_button(
                        tr!("notes-cancel"),
                        palette,
                        CANCEL_ID,
                        !saving,
                        Message::Notes(Event::Cancel)
                    ),
                    focus_button::answer(
                        ui::accent_button(
                            tr!("notes-save"),
                            palette.primary,
                            can_save,
                            Message::Notes(Event::Save)
                        ),
                        can_save,
                        SAVE_ID,
                        Message::Notes(Event::Save),
                    ),
                ]
                .spacing(12),
                12.0,
                0.0,
            )
        };
        content = content.push(controls);
        // Styled as the panel it stands in for, not as a dialog card.
        Some(
            container(
                scrollable(container(content.spacing(VIEW_SPACING)).padding(VIEW_PADDING))
                    .id(iced::widget::Id::new(SCROLL_ID))
                    .wineo_style(palette)
                    .height(Fill),
            )
            .width(VIEW_WIDTH)
            .height(Fill)
            .style(move |_| crate::panel::panel_style(palette))
            .into(),
        )
    }

    /// The window's height less everything else in the view, so the view
    /// fits without scrolling unless the editor would drop below its
    /// minimum. Fixed each frame, so the editor scrolls itself to keep the
    /// caret in view, which an editor growing with its text wouldn't.
    pub(crate) fn notes_editor_height(&self, draft: &Draft) -> f32 {
        let inner = VIEW_WIDTH - 2.0 * VIEW_PADDING;
        // Measured with the wrapping each row is drawn with.
        let line = |content: &str, size: f32, font: iced::Font| {
            crate::tile_title::glyph_wrapped_size(content, inner, size, font).height
        };
        let mut rows = vec![line(&draft.title, TITLE_SIZE, crate::fonts::semibold())];
        if draft.length() > COUNT_FROM {
            rows.push(line("0", LINE_SIZE, iced::Font::DEFAULT));
        }
        if let Some(problem) = &draft.problem {
            rows.push(line(&problem_line(problem), LINE_SIZE, iced::Font::DEFAULT));
            if matches!(problem, Problem::Changed(_)) && !draft.asking {
                rows.push(ui::BUTTON_HEIGHT);
            }
        }
        rows.push(if draft.asking {
            question_height(&discard_question(), inner)
        } else {
            ui::BUTTON_HEIGHT
        });
        let others = rows.iter().sum::<f32>() + VIEW_SPACING * rows.len() as f32;
        (self.window_size.height - 2.0 * VIEW_PADDING - others)
            .floor()
            .max(EDITOR_MIN_HEIGHT)
    }

    /// The close prompt's second wording, for typed notes.
    pub(crate) fn quit_notes_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        column![
            text(discard_question()),
            row![
                dialog_button(
                    tr!("notes-keep-editing"),
                    palette,
                    QUIT_KEEP_ID,
                    true,
                    Message::Notes(Event::QuitKeep)
                ),
                dialog_button(
                    tr!("notes-discard"),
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

fn problem_line(problem: &Problem) -> String {
    match problem {
        Problem::Gone => tr!("notes-gone"),
        Problem::Changed(_) => tr!("notes-changed-elsewhere"),
        Problem::Failed(error) => error.within(|error| tr!("notes-save-failed", error = error)),
    }
}

/// The discard question and its buttons, in the view's button row.
fn question_row(question: String, palette: Palette) -> Element<'static, Message> {
    crate::ends::ends(
        text(question).wrapping(text::Wrapping::WordOrGlyph),
        row![
            dialog_button(
                tr!("notes-keep-editing"),
                palette,
                KEEP_ID,
                true,
                Message::Notes(Event::KeepEditing)
            ),
            dialog_button(
                tr!("notes-discard"),
                palette,
                DISCARD_ID,
                true,
                Message::Notes(Event::Discard)
            ),
        ]
        .spacing(BUTTON_SPACING),
        BUTTON_SPACING,
        crate::ends::MIN_LEFT,
    )
}

/// `question_row`'s height as `ends` lays it out in `inner`: beside its
/// buttons when they fit, or wrapped beside them, or above them.
fn question_height(question: &str, inner: f32) -> f32 {
    let measure = |content: &str, width: f32| {
        crate::tile_title::glyph_wrapped_size(content, width, 14.0, iced::Font::DEFAULT)
    };
    let button = |label: &str| measure(label, f32::INFINITY).width + ui::SECONDARY_PADDING_X * 2.0;
    let buttons =
        button(&tr!("notes-keep-editing")) + BUTTON_SPACING + button(&tr!("notes-discard"));
    let natural = measure(question, f32::INFINITY);
    if natural.width + BUTTON_SPACING + buttons <= inner + 0.01 {
        return natural.height.max(ui::BUTTON_HEIGHT);
    }
    let remainder = inner - BUTTON_SPACING - buttons;
    if remainder >= crate::ends::MIN_LEFT {
        return measure(question, remainder).height.max(ui::BUTTON_HEIGHT);
    }
    measure(question, inner).height + BUTTON_SPACING + ui::BUTTON_HEIGHT
}

fn panel_button(label: String, palette: Palette, message: Message) -> Element<'static, Message> {
    focus_button::control(
        ui::secondary_button(label, palette)
            .on_press(message.clone())
            .into(),
        true,
        PANEL_BUTTON_ID,
        message,
    )
}

/// Every button in the dialog and its questions leaves Ctrl+Enter to the
/// dialog's key arm, so the key never also presses the focused button.
fn dialog_button(
    label: String,
    palette: Palette,
    id: &'static str,
    enabled: bool,
    message: Message,
) -> Element<'static, Message> {
    focus_button::answer(
        ui::secondary_button(label, palette)
            .on_press_maybe(enabled.then(|| message.clone()))
            .into(),
        enabled,
        id,
        message,
    )
}

/// The field's edge turns the primary color with keyboard focus, as text
/// inputs do.
fn editor_style(palette: Palette, status: text_editor::Status) -> text_editor::Style {
    let focused = matches!(status, text_editor::Status::Focused { .. });
    text_editor::Style {
        background: Background::Color(palette.background),
        border: border::rounded(ui::CONTROL_RADIUS)
            .width(1)
            .color(if focused {
                palette.primary
            } else {
                palette.border
            }),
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
