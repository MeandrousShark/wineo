//! What Steam says about a number before a game is given it.

use super::ask::{Answered, End, Report};
use super::clean;
use super::matching::GAME;
use super::saved::Language;
use super::{Online, Wait, fill};
use crate::cancel::Token;
use crate::config::EnvironmentConfig;
use crate::error::{Error, Result};
use crate::library::{AppId, NoAppId};
use crate::paths::Paths;
use crate::text::{Message, Text, text};

/// Who wants to know what a number is, which decides whether it may be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// Someone typed a command that asks, so it goes online whatever the app's
    /// question was answered, and from a portable folder too.
    Terminal,
    /// Only after a yes to looking games up, and never from a portable folder.
    App,
}

impl Asker {
    fn is_allowed(self, paths: &Paths) -> bool {
        match self {
            Self::Terminal => true,
            Self::App => fill::is_allowed(paths),
        }
    }
}

/// A number that can be given, and what Steam says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// For `library::set_app_id_for`.
    pub app_id: AppId,
    pub found: Found,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Game {
        title: String,
    },
    /// It doesn't exist, or it has left the store, which looks the same. The
    /// user decides.
    NotShown,
    /// DLC, a demo, or anything else that isn't a game: not to be saved.
    NotAGame,
    /// Steam said nothing about it, so it's to be saved unchecked.
    NotAsked(NotAsked),
    /// Nothing is to be saved.
    Canceled,
}

/// Why Steam didn't say what a number is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAsked {
    /// Lookups are off or not answered yet, or this is a portable folder. Only
    /// for the app.
    Off,
    /// Steam has to be left alone until then. Never `Done` or `Canceled`.
    Waiting(End),
    /// It was asked, and the answer can't be used.
    Failed(Text),
    /// No request could be made here.
    Stuck(Message),
}

/// Asks Steam what `number` is, for a game with this config. Saves nothing in
/// the library: `library::set_app_id_for` does, once the user has agreed.
///
/// `waiting` is told once if it has to wait for its turn. An error is a
/// refusal, made before anything is asked: it isn't a Steam number, or this
/// game can't be given one.
pub fn check_number(
    asker: Asker,
    paths: &Paths,
    config: &EnvironmentConfig,
    number: &str,
    language: Language,
    waiting: &mut dyn FnMut(Wait),
    cancel: &Token,
) -> Result<Check> {
    check_with(
        || Online::new(paths),
        asker,
        paths,
        config,
        number,
        language,
        waiting,
        cancel,
    )
}

#[expect(clippy::too_many_arguments, reason = "check_number's, and the client")]
pub(super) fn check_with(
    online: impl FnOnce() -> anyhow::Result<Online>,
    asker: Asker,
    paths: &Paths,
    config: &EnvironmentConfig,
    number: &str,
    language: Language,
    waiting: &mut dyn FnMut(Wait),
    cancel: &Token,
) -> Result<Check> {
    if let Some(why) = NoAppId::of(config) {
        return Err(Error::AppIdRefused(why));
    }
    let app_id = AppId::parse(number).ok_or_else(|| Error::AppIdInvalid(number.to_owned()))?;
    let found = if asker.is_allowed(paths) {
        ask(online, asker, paths, app_id, language, waiting, cancel)
            .unwrap_or_else(|error| Found::NotAsked(NotAsked::Stuck(Message::of(&error))))
    } else {
        Found::NotAsked(NotAsked::Off)
    };
    Ok(Check { app_id, found })
}

fn ask(
    online: impl FnOnce() -> anyhow::Result<Online>,
    asker: Asker,
    paths: &Paths,
    app_id: AppId,
    language: Language,
    waiting: &mut dyn FnMut(Wait),
    cancel: &Token,
) -> anyhow::Result<Found> {
    let checked = paths.clone();
    let online = online()?.only_while(move || asker.is_allowed(&checked));
    let mut said = None;
    let end = online.ask_steam(
        &[app_id.get()],
        language,
        &mut |_| true,
        waiting,
        &mut |report| said = Some(report),
        cancel,
    )?;
    // Ctrl+C may also come while the answer is saved.
    if cancel.is_canceled() {
        return Ok(Found::Canceled);
    }
    Ok(match (said, end) {
        (Some(report), _) => found(&report),
        // Turned off on the way, since nobody canceled it.
        (None, End::Canceled) => Found::NotAsked(NotAsked::Off),
        (None, End::Done) => unusable(),
        (None, end) => Found::NotAsked(NotAsked::Waiting(end)),
    })
}

fn found(report: &Report) -> Found {
    match &report.answered {
        Answered::Found => {
            let record = report.saved.copy.as_ref().map(|copy| &copy.record);
            let titles = record.map_or(&[][..], |record| &record.titles);
            shown(record.and_then(|record| record.kind), titles)
        }
        // Without a label Steam doesn't show it. With one it's only that
        // there's nothing to say about it.
        Answered::Unknown => report.label.as_ref().map_or(Found::NotShown, |label| {
            shown(label.kind, label.title.as_slice())
        }),
        Answered::Failed(reason) => Found::NotAsked(NotAsked::Failed(reason.clone())),
    }
}

fn shown(kind: Option<u32>, titles: &[String]) -> Found {
    match kind {
        Some(GAME) => titles
            .iter()
            .find_map(|title| clean::name(title))
            .map_or_else(unusable, |title| Found::Game { title }),
        Some(_) => Found::NotAGame,
        None => unusable(),
    }
}

fn unusable() -> Found {
    Found::NotAsked(NotAsked::Failed(text!("core-details-malformed")))
}

#[cfg(test)]
mod tests;
