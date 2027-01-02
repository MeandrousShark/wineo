//! The Steam number field on a game's page (plan 0100): what to look the
//! game up by on Steam and ProtonDB. Like the API keys it isn't part of the
//! draft, and **Use this** saves it at once.

use iced::Task;
use iced::widget::text::Wrapping;
use iced::widget::{Text, column, row, text};
use iced::{Center, Element, Fill};
use jiff::Timestamp;
use wineo_core::cancel::Token;
use wineo_core::details::{self, Asker, Found, Language, NotAsked};
use wineo_core::environment::Environment;
use wineo_core::library::{self, AppId, Guarded, NoAppId};
use wineo_core::paths::Paths;

use super::press::{self, Press};
use super::view::{section, setting_row, with_slot};
use crate::chips::input_style;
use crate::language::{Saying, tr};
use crate::panel_details::{Given, given};
use crate::pressed::Identity;
use crate::theme::Palette;
use crate::ui::{tab_field, text_input};
use crate::{Message, task};

pub(super) const FIELD_ID: &str = "settings-steam-number";
pub(super) const CHECK_ID: &str = "settings-steam-number-check";
pub(super) const USE_ID: &str = "settings-steam-number-use";
pub(super) const CLEAR_ID: &str = "settings-steam-number-clear";

/// What's saved about a game's number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loaded {
    /// Whether Steam may be asked from the app.
    is_allowed: bool,
    /// Tells the game from another that got its name.
    identity: Identity,
    given: Option<Given>,
}

/// None for a game that can't be given one.
pub(crate) fn load(paths: &Paths, name: &str) -> Option<Loaded> {
    let config = Environment::load(paths, name).ok()?.config;
    if NoAppId::of(&config).is_some() {
        return None;
    }
    let mut library = library::load(paths);
    let entry = library.environments.remove(name).unwrap_or_default();
    Some(Loaded {
        is_allowed: details::is_allowed(paths),
        identity: Identity::of(&entry),
        given: given(paths, &config, &entry, language()),
    })
}

fn language() -> Language {
    Language::for_tag(wineo_l10n::active().tag)
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Text(String),
    /// **Check**, which never saves by itself.
    Check,
    /// **Use this** on a number there's nobody to ask about.
    UseTyped,
    /// The check's sequence, and what came of it.
    Checked(u64, u64, Box<Answer>),
    Use,
    Clear,
    Written(u64, u64, Result<Written, Saying>),
}

/// What's known about a number that was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Steam's title for it, or None when Steam doesn't show it.
    Offer(AppId, Option<String>),
    NotAGame(AppId),
    Refused(Saying),
    /// Steam wasn't asked about it.
    Unchecked(AppId, Unchecked),
    Canceled,
}

/// Why a number wasn't checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unchecked {
    /// Looking games up is off.
    Off,
    Unreachable,
}

impl Unchecked {
    fn words(self) -> String {
        match self {
            Self::Off => tr!("settings-number-unchecked-off"),
            Self::Unreachable => tr!("settings-number-unchecked"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Written {
    Saved(Option<Loaded>),
    /// Another game has the name now.
    Gone,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    Checking {
        #[expect(dead_code, reason = "cancels when dropped")]
        cancel: CancelOnDrop,
        /// The button said that it would be used.
        uses: bool,
    },
    /// The number, and its title when Steam shows it.
    Offered(AppId, Option<String>),
    /// The number, when Steam couldn't be asked about it.
    Unasked(AppId, Unchecked),
    Saving(Option<Unchecked>),
    /// Saved without being checked.
    Unchecked(Unchecked),
    Failed(Saying),
}

/// A number that was typed over, or whose page closed, isn't asked about.
#[derive(Debug)]
struct CancelOnDrop(Token);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// The field and what it's doing.
#[derive(Debug, Default)]
pub(crate) struct Field {
    saved: Option<Loaded>,
    /// The last game that was read, which outlives a read that failed.
    of: Option<Identity>,
    input: String,
    state: State,
    /// Only the latest check or save lands.
    sequence: u64,
}

/// What the page does next.
pub(crate) struct Next {
    pub(super) task: Task<Message>,
    /// The task writes `library.toml`.
    pub(super) writes: bool,
}

impl Next {
    fn none() -> Self {
        Self {
            task: Task::none(),
            writes: false,
        }
    }
}

fn check(paths: &Paths, name: &str, number: &str, cancel: &Token) -> Answer {
    // Tests never ask Steam itself.
    #[cfg(test)]
    if details::is_allowed(paths) {
        let address = std::env::var(details::TEST_ADDRESS);
        crate::test_child::assert_offline(address.ok().as_deref());
    }
    let config = match Environment::load(paths, name) {
        Ok(environment) => environment.config,
        Err(error) => return Answer::Refused(Saying::top(&error)),
    };
    let checked = details::check_number(
        Asker::App,
        paths,
        &config,
        number,
        language(),
        &mut |_| {},
        cancel,
    );
    match checked {
        Err(error) => Answer::Refused(Saying::top(&error)),
        Ok(check) => match check.found {
            Found::Game { title } => Answer::Offer(check.app_id, Some(title)),
            Found::NotShown => Answer::Offer(check.app_id, None),
            Found::NotAGame => Answer::NotAGame(check.app_id),
            Found::NotAsked(NotAsked::Off) => Answer::Unchecked(check.app_id, Unchecked::Off),
            Found::NotAsked(_) => Answer::Unchecked(check.app_id, Unchecked::Unreachable),
            Found::Canceled => Answer::Canceled,
        },
    }
}

fn write(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    app_id: Option<AppId>,
) -> Result<Written, Saying> {
    match library::set_app_id_for(paths, name, added, app_id) {
        Ok(Guarded::Gone) => Ok(Written::Gone),
        Ok(Guarded::Set(_)) => Ok(Written::Saved(load(paths, name))),
        Err(error) => Err(Saying::top(&error)),
    }
}

/// Why nothing was saved, if nothing was.
pub(super) fn unsaved(result: &Result<Written, Saying>) -> Option<Saying> {
    match result {
        Ok(Written::Saved(_)) => None,
        Ok(Written::Gone) => Some(Saying::said(|| tr!("settings-number-gone"))),
        Err(error) => Some(
            error
                .clone()
                .framed(|error| tr!("settings-number-save-failed", error = error)),
        ),
    }
}

impl Field {
    /// A read of the page. What's being typed stays.
    pub(super) fn land(&mut self, loaded: Option<Loaded>) {
        let was = self.saved_number();
        let now = loaded.as_ref().map(|loaded| loaded.identity);
        let is_other = self.of.zip(now).is_some_and(|(of, now)| !of.is_still(&now));
        self.of = now.or(self.of);
        self.saved = loaded;
        if self.input == was || is_other {
            self.input = self.saved_number();
        }
        // What's offered or asked about was for the game before. A save is
        // left to say that it's another game now.
        let is_saving = matches!(self.state, State::Saving(_));
        if self.saved.is_none() || (is_other && !is_saving) {
            self.state = State::Idle;
            self.sequence += 1;
        }
    }

    #[cfg(test)]
    pub(super) fn sequence(&self) -> u64 {
        self.sequence
    }

    #[cfg(test)]
    pub(super) fn is_offering(&self) -> bool {
        matches!(self.state, State::Offered(..))
    }

    #[cfg(test)]
    pub(super) fn input(&self) -> &str {
        &self.input
    }

    fn given(&self) -> Option<&Given> {
        self.saved.as_ref()?.given.as_ref()
    }

    fn saved_number(&self) -> String {
        self.given()
            .map(|given| given.app_id.to_string())
            .unwrap_or_default()
    }

    fn is_busy(&self) -> bool {
        matches!(self.state, State::Checking { .. } | State::Saving(_))
    }

    fn can_check(&self) -> bool {
        let typed = self.input.trim();
        self.saved.is_some()
            && !self.is_busy()
            && !matches!(self.state, State::Offered(..) | State::Unasked(..))
            && !typed.is_empty()
            && typed != self.saved_number()
    }

    pub(super) fn update(
        &mut self,
        paths: &Paths,
        name: &str,
        generation: u64,
        event: Event,
    ) -> Next {
        match event {
            Event::Text(input) => {
                if !matches!(self.state, State::Saving(_)) && self.saved.is_some() {
                    self.input = input;
                    self.state = State::Idle;
                    self.sequence += 1;
                }
                Next::none()
            }
            Event::Check | Event::UseTyped if self.can_check() => {
                let cancel = Token::new();
                self.state = State::Checking {
                    cancel: CancelOnDrop(cancel.clone()),
                    uses: matches!(event, Event::UseTyped),
                };
                self.sequence += 1;
                let sequence = self.sequence;
                let (paths, name) = (paths.clone(), name.to_owned());
                let number = self.input.trim().to_owned();
                let task = task::blocking_value(
                    move || check(&paths, &name, &number, &cancel),
                    move |answer| {
                        let answer = Box::new(answer.unwrap_or_else(Answer::Refused));
                        let event = Event::Checked(generation, sequence, answer);
                        Message::Settings(super::Event::Number(event))
                    },
                );
                Next {
                    task,
                    writes: false,
                }
            }
            Event::Checked(of, sequence, answer)
                if of == generation && sequence == self.sequence =>
            {
                let uses = matches!(self.state, State::Checking { uses: true, .. });
                self.state = match *answer {
                    Answer::Offer(app_id, title) => State::Offered(app_id, title),
                    Answer::NotAGame(app_id) => State::Failed(Saying::said(move || {
                        tr!("settings-number-not-a-game", number = app_id.to_string())
                    })),
                    Answer::Refused(error) => State::Failed(error),
                    Answer::Canceled => State::Idle,
                    Answer::Unchecked(app_id, why @ Unchecked::Off) if uses => {
                        return self.write(paths, name, generation, Some(app_id), Some(why));
                    }
                    Answer::Unchecked(app_id, why) => State::Unasked(app_id, why),
                };
                Next::none()
            }
            Event::Use => match self.state {
                State::Offered(app_id, _) => {
                    self.write(paths, name, generation, Some(app_id), None)
                }
                State::Unasked(app_id, why) => {
                    self.write(paths, name, generation, Some(app_id), Some(why))
                }
                _ => Next::none(),
            },
            Event::Clear if self.given().is_some() && !self.is_busy() => {
                self.write(paths, name, generation, None, None)
            }
            Event::Written(of, sequence, result)
                if of == generation && sequence == self.sequence =>
            {
                let why = match self.state {
                    State::Saving(why) => why,
                    _ => None,
                };
                let failed = unsaved(&result).map(State::Failed);
                if let Ok(Written::Saved(loaded)) = result {
                    self.saved = loaded;
                    self.input = self.saved_number();
                }
                self.state = failed.unwrap_or_else(|| why.map_or(State::Idle, State::Unchecked));
                Next::none()
            }
            Event::Check
            | Event::UseTyped
            | Event::Checked(..)
            | Event::Clear
            | Event::Written(..) => Next::none(),
        }
    }

    fn write(
        &mut self,
        paths: &Paths,
        name: &str,
        generation: u64,
        app_id: Option<AppId>,
        why: Option<Unchecked>,
    ) -> Next {
        let Some(saved) = &self.saved else {
            return Next::none();
        };
        let added = saved.identity.added;
        self.state = State::Saving(why);
        self.sequence += 1;
        let sequence = self.sequence;
        let (paths, name) = (paths.clone(), name.to_owned());
        let task = task::blocking(
            move || write(&paths, &name, added, app_id),
            move |result| {
                let event = Event::Written(generation, sequence, result);
                Message::Settings(super::Event::Number(event))
            },
        );
        Next { task, writes: true }
    }

    /// The section, for a game that can have a number.
    pub(super) fn view(&self, locked: bool, palette: Palette) -> Option<Element<'_, Message>> {
        let saved = self.saved.as_ref()?;
        let can_check = !locked && self.can_check();
        // Without Steam there's nothing to wait for before saving it.
        let press = if saved.is_allowed {
            Event::Check
        } else {
            Event::UseTyped
        };
        let field = text_input("", &self.input)
            .id(FIELD_ID)
            .on_input_maybe((!locked).then_some(|input| send(Event::Text(input))))
            .on_submit_maybe(can_check.then(|| send(press.clone())))
            .width(Fill)
            .padding([6, 10])
            .style(move |_, status| input_style(palette, status));
        let check = if saved.is_allowed {
            press::secondary(
                CHECK_ID,
                tr!("settings-number-check"),
                can_check,
                Press::then(send(press), Some(FIELD_ID.into())),
                palette,
            )
        } else {
            press::accent(
                CHECK_ID,
                tr!("settings-number-use"),
                palette.primary,
                can_check,
                Press::then(send(press), Some(FIELD_ID.into())),
            )
        };
        let control = row![tab_field(field, !locked), check]
            .spacing(8)
            .align_y(Center)
            .width(Fill);
        let number = setting_row(tr!("settings-number"), control.into(), None, palette);
        let rows = with_slot(number, self.news(locked, palette), 12.0);
        let kept = self.given().map(|given| {
            let clear = press::secondary(
                CLEAR_ID,
                tr!("settings-number-clear"),
                !locked && !self.is_busy(),
                Press::then(send(Event::Clear), Some(FIELD_ID.into())),
                palette,
            );
            beside(
                wrapped(given.words()).size(13).color(palette.muted).into(),
                clear,
            )
        });
        let hint = wrapped(tr!("settings-number-note"))
            .size(13)
            .color(palette.muted);
        let rows = column![with_slot(rows, kept, 12.0), hint].spacing(12);
        Some(section(
            tr!("settings-section-details"),
            rows.into(),
            palette,
        ))
    }

    /// What's going on with the number that was typed.
    fn news(&self, locked: bool, palette: Palette) -> Option<Element<'_, Message>> {
        let line = |words: String, color| wrapped(words).size(13).color(color).into();
        let take = |label: String| {
            press::accent(
                USE_ID,
                label,
                palette.primary,
                !locked,
                Press::then(send(Event::Use), Some(FIELD_ID.into())),
            )
        };
        Some(match &self.state {
            State::Idle => return None,
            State::Checking { .. } => {
                super::view::busy_note(tr!("settings-number-checking"), palette)
            }
            State::Saving(_) => super::view::busy_note(tr!("pages-saving"), palette),
            State::Offered(app_id, title) => {
                let words = match title {
                    Some(title) => wrapped(title.as_str()).color(palette.foreground),
                    None => wrapped(tr!(
                        "settings-number-not-shown",
                        number = app_id.to_string()
                    ))
                    .size(13)
                    .color(palette.warning),
                };
                beside(words.into(), take(tr!("settings-number-use")))
            }
            State::Unasked(_, why) => beside(
                line(why.words(), palette.warning),
                take(tr!("settings-number-use-anyway")),
            ),
            State::Unchecked(why) => line(why.words(), palette.warning),
            State::Failed(error) => wrapped(error).size(13).color(palette.danger).into(),
        })
    }
}

fn send(event: Event) -> Message {
    Message::Settings(super::Event::Number(event))
}

/// A title may have a word wider than the page.
fn wrapped<'a>(words: impl text::IntoFragment<'a>) -> Text<'a> {
    text(words).wrapping(Wrapping::WordOrGlyph)
}

/// A line with its button at the end, or under it where both don't fit.
fn beside<'a>(line: Element<'a, Message>, button: Element<'a, Message>) -> Element<'a, Message> {
    crate::ends::ends(line, button, 12.0, 160.0)
}
