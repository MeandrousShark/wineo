//! What a game is looked up by: its store's id, and the Steam number someone
//! gave it.
//!
//! A game with a store's id keeps the details that id brings, and a number
//! only changes its rating. One without an id gets its details from Steam by
//! the number.

use jiff::Timestamp;

use super::clean;
use super::number::{self, State};
use super::rating::NumberFrom;
use super::saved::{self, Language, Saved, Store, StoreId};
use crate::config::EnvironmentConfig;
use crate::library::{AppId, NoAppId};
use crate::paths::Paths;

/// A game's config and the number it was given, which is `app_id` in its
/// library entry. A config alone is a game that wasn't given one.
#[derive(Debug, Clone, Copy)]
pub struct Game<'a> {
    pub(super) config: &'a EnvironmentConfig,
    given: Option<AppId>,
}

impl<'a> Game<'a> {
    /// A number on a game that can't be given one is ignored.
    pub fn new(config: &'a EnvironmentConfig, app_id: Option<AppId>) -> Self {
        let given = app_id.filter(|_| NoAppId::of(config).is_none());
        Self { config, given }
    }

    /// The id its details are kept by.
    pub fn store_id(&self) -> Option<StoreId> {
        self.lookup().map(|lookup| lookup.id)
    }

    pub(super) fn lookup(&self) -> Option<Lookup> {
        let given = self.given.map(AppId::get);
        let id = StoreId::of(self.config).or_else(|| given.map(StoreId::steam))?;
        Some(Lookup { id, given })
    }
}

impl<'a> From<&'a EnvironmentConfig> for Game<'a> {
    fn from(config: &'a EnvironmentConfig) -> Self {
        Self::new(config, None)
    }
}

/// Two copies of one game have the same id, and may have been given different
/// numbers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Lookup {
    /// Where its details come from.
    pub(super) id: StoreId,
    pub(super) given: Option<u32>,
}

impl Lookup {
    /// The game's number on Steam: the one it was given, its own, or the
    /// match, as last decided. Never goes online.
    pub(super) fn number(&self, paths: &Paths) -> Option<(u32, NumberFrom)> {
        if let Some(given) = self.given {
            return Some((given, NumberFrom::You));
        }
        let from = match self.id.store() {
            Store::Steam => NumberFrom::Steam,
            Store::Gog | Store::Epic => NumberFrom::Match,
        };
        Some((number::current(paths, &self.id)?, from))
    }

    pub(super) fn number_state(&self, paths: &Paths, now: Timestamp) -> State {
        match self.given {
            Some(given) => State::Settled(Some(given)),
            None => number::state(paths, &self.id, now),
        }
    }

    /// The number it was given, when its details don't come from Steam, so
    /// that nothing else asks what Steam calls it.
    pub(super) fn to_name(&self) -> Option<u32> {
        self.given.filter(|_| self.id.store() != Store::Steam)
    }
}

/// What Steam calls the game with this number, in `language`, or else in
/// English, from what's saved. Never goes online.
pub fn steam_title(paths: &Paths, number: AppId, language: Language) -> Option<String> {
    let id = StoreId::steam(number.get());
    [language, Language::English]
        .into_iter()
        .filter_map(|language| saved::load(paths, &id, language))
        .find_map(|saved| title(&saved))
}

pub(super) fn title(saved: &Saved) -> Option<String> {
    let titles = &saved.copy.as_ref()?.record.titles;
    titles.iter().find_map(|title| clean::name(title))
}

#[cfg(test)]
mod tests;
