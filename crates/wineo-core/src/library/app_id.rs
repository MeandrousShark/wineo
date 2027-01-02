//! The Steam number someone gave a game that isn't on Steam, or whose match
//! there is missing or wrong, kept as `app_id` in its library entry. Nothing
//! sets it but the user.

use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use toml_edit::{DocumentMut, Item, Value};

use super::{
    Guarded, Id, edit, entry_matches_id, environment_table_mut, guard_matches, store_value,
};
use crate::config::{EnvironmentConfig, Kind, Launcher};
use crate::details::steam_number;
use crate::environment::Environment;
use crate::error::{Error, Result};
use crate::paths::Paths;
use crate::text::{Message, Text, text};

/// A game's number on Steam, which 0 never is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppId(u32);

impl AppId {
    /// None for anything but digits that don't start with 0, up to
    /// 4294967295.
    pub fn parse(text: &str) -> Option<Self> {
        steam_number(text).map(Self)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// As text, like a Steam game's own `app_id`.
impl Serialize for AppId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Why a game can't be given a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoAppId {
    /// It's a Steam game, which has its own.
    Steam,
    Native,
    Emulated,
}

impl NoAppId {
    /// None for a game that can be given one.
    pub fn of(config: &EnvironmentConfig) -> Option<Self> {
        match &config.kind {
            Kind::Wine(_) => None,
            Kind::Native if config.emulation.is_some() => Some(Self::Emulated),
            Kind::Native => Some(Self::Native),
            Kind::Proxied(proxied) => match proxied.launcher {
                Launcher::Steam => Some(Self::Steam),
            },
        }
    }

    pub fn message(self) -> Message {
        self.text().into()
    }

    pub(crate) fn text(self) -> Text {
        text!("core-error-app-id-refused", kind = self.key())
    }

    fn key(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Native => "native",
            Self::Emulated => "emulated",
        }
    }
}

/// For `#[serde(deserialize_with)]`: anything but a number reads as none, so
/// it can't make a trash manifest unreadable.
pub(super) fn lenient<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<AppId>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Text(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Text(text) => AppId::parse(&text),
        Raw::Other(_) => None,
    })
}

/// What the file's `app_id` reads as: anything damaged is none.
pub(super) fn read(item: Option<&Item>) -> Option<AppId> {
    item.and_then(Item::as_str).and_then(AppId::parse)
}

/// Whether the file's `app_id` is exactly `expected`. A damaged one never
/// matches, so a write replaces or removes it.
pub(super) fn matches(item: Option<&Item>, expected: Option<AppId>) -> bool {
    match item {
        None => expected.is_none(),
        Some(_) => expected.is_some() && read(item) == expected,
    }
}

pub(super) fn value(app_id: AppId) -> Value {
    Value::from(app_id.to_string())
}

/// Gives the environment whose entry had `added` a Steam number, like
/// `set_favorite_for`, and refuses for a game that can't have one. None goes
/// back to the number wineo finds itself, for any game.
///
/// Never asks Steam: `details::check_number` does, before this.
pub fn set_app_id_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    app_id: Option<AppId>,
) -> Result<Guarded> {
    set_app_id_of(paths, name, None, added, app_id)
}

/// `set_app_id_for` the environment whose entry had `id`. `added` only
/// counts for one that had none.
pub fn set_app_id_of(
    paths: &Paths,
    name: &str,
    id: Option<Id>,
    added: Option<Timestamp>,
    app_id: Option<AppId>,
) -> Result<Guarded> {
    let mut stopped = None;
    let changed = edit(paths, |document| {
        let is_same = match id {
            Some(_) => entry_matches_id(paths, document, name, id),
            None => guard_matches(paths, document, name, added),
        };
        if !is_same {
            stopped = Some(Ok(Guarded::Gone));
            return false;
        }
        if app_id.is_some()
            && let Err(error) = check(paths, name)
        {
            stopped = Some(Err(error));
            return false;
        }
        set(document, name, app_id)
    })?;
    stopped.unwrap_or(Ok(Guarded::Set(changed)))
}

fn check(paths: &Paths, name: &str) -> Result<()> {
    match NoAppId::of(&Environment::load(paths, name)?.config) {
        Some(why) => Err(Error::AppIdRefused(why)),
        None => Ok(()),
    }
}

fn set(document: &mut DocumentMut, name: &str, app_id: Option<AppId>) -> bool {
    let current = document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .and_then(Item::as_table_like)
        .and_then(|table| table.get("app_id"));
    if matches(current, app_id) {
        return false;
    }
    let table = environment_table_mut(document, name);
    match app_id {
        Some(app_id) => store_value(table, "app_id", value(app_id)),
        None => {
            table.remove("app_id");
        }
    }
    true
}

/// Each number that's fine by itself but on a game that can't have one, for
/// `validate`: the environment, and why.
pub(super) fn unused<'a>(
    paths: &'a Paths,
    document: &'a DocumentMut,
) -> impl Iterator<Item = (&'a str, NoAppId)> {
    let entries = document
        .get("environments")
        .and_then(Item::as_table_like)
        .into_iter()
        .flat_map(|table| table.iter());
    entries.filter_map(|(name, entry)| {
        read(entry.as_table_like()?.get("app_id"))?;
        // A config that can't be read has its own finding.
        let environment = Environment::load(paths, name).ok()?;
        Some((name, NoAppId::of(&environment.config)?))
    })
}

#[cfg(test)]
mod tests;
