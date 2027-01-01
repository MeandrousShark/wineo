//! What Steam says about a number before a game is given it.

use super::ask::{Answered, End, Report};
use super::game::title;
use super::matching::GAME;
use super::saved::{Language, Saved};
use super::{Online, Wait, fill};
use crate::cancel::Token;
use crate::config::EnvironmentConfig;
use crate::error::{Error, Result};
use crate::library::{AppId, NoAppId};
use crate::paths::Paths;
use crate::text::{Message, Text, text};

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
    /// Lookups are off or not answered yet, or this is a portable folder.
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
/// It's a request like the fill's, so it's only sent after a yes to looking
/// games up, and never from a portable folder. `waiting` is told once if it
/// has to wait for its turn. An error is a refusal, made before anything is
/// asked: it isn't a Steam number, or this game can't be given one.
pub fn check_number(
    paths: &Paths,
    config: &EnvironmentConfig,
    number: &str,
    language: Language,
    waiting: &mut dyn FnMut(Wait),
    cancel: &Token,
) -> Result<Check> {
    check_with(
        || Online::new(paths),
        paths,
        config,
        number,
        language,
        waiting,
        cancel,
    )
}

pub(super) fn check_with(
    online: impl FnOnce() -> anyhow::Result<Online>,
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
    let found = if fill::is_allowed(paths) {
        ask(online, paths, app_id, language, waiting, cancel)
            .unwrap_or_else(|error| Found::NotAsked(NotAsked::Stuck(Message::of(&error))))
    } else {
        Found::NotAsked(NotAsked::Off)
    };
    Ok(Check { app_id, found })
}

fn ask(
    online: impl FnOnce() -> anyhow::Result<Online>,
    paths: &Paths,
    app_id: AppId,
    language: Language,
    waiting: &mut dyn FnMut(Wait),
    cancel: &Token,
) -> anyhow::Result<Found> {
    let checked = paths.clone();
    let online = online()?.only_while(move || fill::is_allowed(&checked));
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
        Answered::Found => known(&report.saved),
        Answered::Unknown => Found::NotShown,
        Answered::Failed(reason) => Found::NotAsked(NotAsked::Failed(reason.clone())),
    }
}

fn known(saved: &Saved) -> Found {
    match saved.copy.as_ref().and_then(|copy| copy.record.kind) {
        Some(GAME) => title(saved).map_or_else(unusable, |title| Found::Game { title }),
        Some(_) => Found::NotAGame,
        None => unusable(),
    }
}

fn unusable() -> Found {
    Found::NotAsked(NotAsked::Failed(text!("core-details-malformed")))
}

#[cfg(test)]
mod tests;
