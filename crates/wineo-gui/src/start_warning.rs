//! The question before a game starts whose anti-cheat doesn't work on Linux
//! (plan 0100). Every start goes through `start_or_ask`, which reads the
//! saved list away from the window, and only after a yes to looking games
//! up: with any other answer a game starts just as it did without this.

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::text::Wrapping;
use iced::widget::{Id, Space, column, container, row, text};
use iced::{Element, Fill, Task};
use wineo_core::capabilities::Capabilities;
use wineo_core::details::{self, AntiCheatWarning, Warned};
use wineo_core::environment::Environment;
use wineo_core::library::{self, Guarded, PadAction};
use wineo_core::paths::Paths;
use wineo_core::source::Platform;

use crate::keys::Direction;
use crate::language::{self, Saying, tr};
use crate::pad::{self, Input};
use crate::{App, Message, focus_button, rescan, task, ui};

pub(crate) const CANCEL_ID: &str = "start-warning-cancel";
pub(crate) const START_ID: &str = "start-warning-start";

#[derive(Debug, Default)]
pub(crate) struct StartWarning {
    /// Counts the looks before a start, so only the last press starts
    /// anything.
    looks: u64,
    /// Counts the questions, so an answer about one never counts for the
    /// next.
    questions: u64,
    open: Option<Question>,
}

#[derive(Debug)]
struct Question {
    start: Start,
    warning: AntiCheatWarning,
    /// **Start anyway** is being checked and saved.
    saving: bool,
}

/// A start that was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Start {
    name: String,
    target: String,
    /// From the tray or the Dock, so the window may be closed.
    from_tray: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// What the list says before a start.
    Looked(u64, Start, Option<Box<AntiCheatWarning>>),
    /// What it says now about the game in the open question.
    LookedAgain(u64, Option<Box<AntiCheatWarning>>),
    Start,
    Cancel,
    /// A controller's confirm, on what has the focus.
    Chose(Option<Id>),
    /// Whether the game is still the one that was asked about.
    Accepted(u64, bool),
}

/// What `details::warned_on` goes by.
struct Look {
    paths: Paths,
    capabilities: Capabilities,
    name: String,
    title: String,
    platform: Option<Platform>,
}

impl Look {
    fn read(self) -> Option<AntiCheatWarning> {
        let environment = Environment::load(&self.paths, &self.name).ok()?;
        let mut library = library::load(&self.paths);
        let entry = library.environments.remove(&self.name).unwrap_or_default();
        details::warned_on(
            self.capabilities,
            &self.paths,
            &environment,
            &entry,
            || self.title,
            || self.platform,
        )
    }
}

/// Remembers the yes, unless the game isn't what was asked about any more.
/// One that can't be saved counts all the same, and is asked about again
/// next time.
fn accept(look: Look, watch: &rescan::Watch, about: &Warned) -> bool {
    let paths = look.paths.clone();
    if look.read().is_none_or(|now| now.about != *about) {
        return false;
    }
    let saved = details::accept_warning(&paths, about);
    watch.refresh_library(&paths);
    !matches!(saved, Ok(Guarded::Gone))
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Looked(look, start, warning) => app.start_looked(look, start, warning),
        Event::LookedAgain(question, warning) => {
            app.warning_looked_again(question, warning.map(|it| *it));
            Task::none()
        }
        Event::Start => app.start_anyway(),
        Event::Cancel => app.cancel_start_warning(),
        Event::Chose(id) => match id {
            Some(id) if id == Id::new(START_ID) => app.start_anyway(),
            Some(id) if id == Id::new(CANCEL_ID) => app.cancel_start_warning(),
            _ => Task::none(),
        },
        Event::Accepted(question, is_same) => app.start_accepted(question, is_same),
    }
}

impl StartWarning {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// **Start anyway** is being written to `library.toml`.
    pub(crate) fn saving(&self) -> bool {
        self.open.as_ref().is_some_and(|question| question.saving)
    }

    fn close(&mut self) -> Option<Question> {
        self.questions = self.questions.wrapping_add(1);
        self.open.take()
    }
}

impl App {
    /// A small question is over the Library or another section, with the
    /// sidebar beside it.
    pub(crate) fn question_open(&self) -> bool {
        self.hook_stop_confirm.is_some() || self.start_warning.is_open()
    }

    /// Starts `name`, once it's known that there's nothing to ask first.
    pub(crate) fn start_or_ask(
        &mut self,
        name: String,
        target: String,
        from_tray: bool,
    ) -> Task<Message> {
        // A look that isn't back yet was for an earlier press.
        self.start_warning.looks = self.start_warning.looks.wrapping_add(1);
        let look = self.look_for_warning(&name);
        let Some(look) = look.filter(|_| self.lookup_allowed()) else {
            return self.begin_start(name, target);
        };
        let looks = self.start_warning.looks;
        let start = Start {
            name,
            target,
            from_tray,
        };
        task::blocking_value(
            move || look.read(),
            move |warning| {
                let warning = warning.ok().flatten().map(Box::new);
                Message::StartWarning(Event::Looked(looks, start, warning))
            },
        )
    }

    fn look_for_warning(&self, name: &str) -> Option<Look> {
        let card = self.cards.iter().find(|card| card.name == name)?;
        Some(Look {
            paths: self.paths.clone(),
            capabilities: self.capabilities,
            name: card.name.clone(),
            title: card.display_title.clone(),
            platform: card.source.platform,
        })
    }

    fn start_looked(
        &mut self,
        looks: u64,
        start: Start,
        warning: Option<Box<AntiCheatWarning>>,
    ) -> Task<Message> {
        if looks != self.start_warning.looks
            || self.closing
            || self.exiting
            || !self.can_start(&start.name, &start.target)
        {
            return Task::none();
        }
        match warning.filter(|warning| !warning.is_accepted) {
            Some(warning) => self.ask_to_start(start, *warning),
            None => self.begin_start(start.name, start.target),
        }
    }

    fn ask_to_start(&mut self, start: Start, warning: AntiCheatWarning) -> Task<Message> {
        // Asked again from the tray while it's open.
        if let Some(open) = &self.start_warning.open
            && open.start.name == start.name
        {
            let show = self.show_window();
            return show.chain(self.focus_start_warning());
        }
        // A page or dialog has the input. A section of the sidebar hasn't, so
        // the question goes over it.
        if self.settings.is_some() || self.input_covered() {
            return self.tray_blocked(start.name, Saying::said(crate::tray::play_blocked));
        }
        let show = if start.from_tray || self.main_window.is_none() {
            self.show_window()
        } else {
            Task::none()
        };
        self.start_warning.close();
        self.start_warning.open = Some(Question {
            start,
            warning,
            saving: false,
        });
        self.close_library_menus();
        // Held, the stick that got here would go on to Start anyway.
        self.pads.stop_repeat();
        show.chain(self.focus_start_warning())
    }

    pub(crate) fn focus_start_warning(&self) -> Task<Message> {
        iced::widget::operation::focus(Id::new(CANCEL_ID))
    }

    /// Whether the open question's game could start now.
    fn warned_can_start(&self, question: &Question) -> bool {
        self.can_start(&question.start.name, &question.start.target)
    }

    fn start_anyway(&mut self) -> Task<Message> {
        let ready = self
            .start_warning
            .open
            .as_ref()
            .filter(|question| !question.saving && self.warned_can_start(question))
            .map(|question| (question.start.name.clone(), question.warning.about.clone()));
        let Some((name, about)) = ready.filter(|_| !self.close_prompt) else {
            return Task::none();
        };
        let Some(look) = self.look_for_warning(&name) else {
            return Task::none();
        };
        if let Some(question) = &mut self.start_warning.open {
            question.saving = true;
        }
        let (watch, questions) = (self.shown.clone(), self.start_warning.questions);
        task::blocking_value(
            move || accept(look, &watch, &about),
            move |same| {
                let same = same.unwrap_or(false);
                Message::StartWarning(Event::Accepted(questions, same))
            },
        )
    }

    fn start_accepted(&mut self, questions: u64, is_same: bool) -> Task<Message> {
        if questions != self.start_warning.questions {
            return Task::none();
        }
        let Some(question) = self.start_warning.close() else {
            return Task::none();
        };
        if self.closing || self.exiting {
            return Task::none();
        }
        let Start { name, target, .. } = &question.start;
        if !is_same || !self.has_target(name, target) {
            self.say_it_changed(name.clone());
            return Task::none();
        }
        if !self.warned_can_start(&question) {
            return Task::none();
        }
        self.begin_start(question.start.name, question.start.target)
    }

    fn cancel_start_warning(&mut self) -> Task<Message> {
        if self.start_warning.saving() {
            return Task::none();
        }
        let Some(question) = self.start_warning.close() else {
            return Task::none();
        };
        // Play asked, if the panel is that game's.
        if self
            .panel_card()
            .is_some_and(|card| card.name == question.start.name)
        {
            self.refocus(crate::panel::PANEL_PLAY_ID)
        } else {
            Task::none()
        }
    }

    /// The library, the list, or a game's number changed, so the open
    /// question may be about something that isn't so any more.
    pub(crate) fn recheck_start_warning(&mut self) -> Task<Message> {
        let Some(question) = self.start_warning.open.as_ref().filter(|it| !it.saving) else {
            return Task::none();
        };
        // Turned off, it asks about nothing, and the game is as it was.
        if !self.lookup_allowed() {
            self.start_warning.close();
            return Task::none();
        }
        let Start { name, target, .. } = &question.start;
        let look = self
            .look_for_warning(name)
            .filter(|_| self.has_target(name, target));
        let Some(look) = look else {
            self.close_changed();
            return Task::none();
        };
        let questions = self.start_warning.questions;
        task::blocking_value(
            move || look.read(),
            move |warning| {
                let warning = warning.ok().flatten().map(Box::new);
                Message::StartWarning(Event::LookedAgain(questions, warning))
            },
        )
    }

    pub(crate) fn has_target(&self, name: &str, target: &str) -> bool {
        self.cards
            .iter()
            .any(|card| card.name == name && card.targets.iter().any(|it| it == target))
    }

    fn warning_looked_again(&mut self, questions: u64, warning: Option<AntiCheatWarning>) {
        if questions != self.start_warning.questions || self.start_warning.saving() {
            return;
        }
        let Some(question) = &mut self.start_warning.open else {
            return;
        };
        match warning {
            Some(now) if now.about == question.warning.about => question.warning = now,
            _ => self.close_changed(),
        }
    }

    fn close_changed(&mut self) {
        if let Some(question) = self.start_warning.close() {
            self.say_it_changed(question.start.name);
        }
    }

    /// The game, its number, or the list isn't what the question was about.
    fn say_it_changed(&mut self, name: String) {
        let card = self.cards.iter().find(|card| card.name == name);
        let title = card.map_or(name, |card| card.display_title.clone());
        self.flag_notice(Saying::said(move || {
            tr!("start-warning-changed", title = title.as_str())
        }));
    }

    pub(crate) fn start_warning_key(&mut self, key: &Key, modifiers: Modifiers) -> Task<Message> {
        match key {
            Key::Named(Named::Escape) => self.cancel_start_warning(),
            Key::Named(Named::Tab) => iced::advanced::widget::operate(focus_button::cycle(
                &[CANCEL_ID, START_ID],
                modifiers.shift(),
            ))
            .discard(),
            _ => Task::none(),
        }
    }

    /// A controller's press while the question is open, whatever opened it.
    /// None leaves the rest to do what they always do.
    pub(crate) fn pad_on_start_warning(&mut self, input: Input) -> Option<Task<Message>> {
        if !self.start_warning.is_open() || self.close_prompt {
            return None;
        }
        let button = match input {
            Input::Move(direction, _) | Input::Right(direction, _) => {
                let id = match direction {
                    Direction::Left => CANCEL_ID,
                    Direction::Right => START_ID,
                    Direction::Up | Direction::Down => return Some(Task::none()),
                };
                return Some(iced::widget::operation::focus(Id::new(id)));
            }
            Input::Button(button, detected) => pad::bound(&self.input, button, detected),
        };
        match self.input.bindings().action(button)? {
            PadAction::Confirm => Some(
                iced::advanced::widget::operate(crate::more_menu::focused_id())
                    .map(|id| Message::StartWarning(Event::Chose(id))),
            ),
            PadAction::Back => Some(self.cancel_start_warning()),
            _ => None,
        }
    }

    pub(crate) fn start_warning_view(&self) -> Option<Element<'_, Message>> {
        let question = self.start_warning.open.as_ref()?;
        let palette = self.palette;
        let name = &question.start.name;
        let title = self
            .cards
            .iter()
            .find(|card| card.name == *name)
            .map_or(name, |card| &card.display_title);
        let names = &question.warning.anticheat.names;
        let words = if names.is_empty() {
            tr!("start-warning-note")
        } else {
            tr!("start-warning-note-named", names = language::list(names))
        };
        let can_start = !question.saving && self.warned_can_start(question);
        let can_cancel = !question.saving;
        let (start, cancel) = (
            Message::StartWarning(Event::Start),
            Message::StartWarning(Event::Cancel),
        );
        let content = column![
            ui::section_heading(tr!("start-warning-title", title = title.as_str()), palette)
                .wrapping(Wrapping::WordOrGlyph)
                .width(Fill),
            text(words)
                .size(14)
                .color(palette.foreground)
                .wrapping(Wrapping::WordOrGlyph),
            row![
                Space::new().width(Fill),
                focus_button::control(
                    ui::secondary_button(tr!("panel-cancel"), palette)
                        .on_press_maybe(can_cancel.then(|| cancel.clone()))
                        .into(),
                    can_cancel,
                    CANCEL_ID,
                    cancel,
                ),
                focus_button::control(
                    ui::accent_button(
                        tr!("start-warning-start"),
                        palette.primary,
                        can_start,
                        start.clone(),
                    ),
                    can_start,
                    START_ID,
                    start,
                ),
            ]
            .spacing(12),
        ]
        .spacing(16);
        Some(
            container(content)
                .padding(24)
                .width((self.window_size.width - 40.0).clamp(280.0, 600.0))
                .style(move |_| ui::section_style(palette))
                .into(),
        )
    }
}

#[cfg(test)]
mod tests;
