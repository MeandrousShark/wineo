//! Where someone is with a game, kept as `progress` in its library entry.
//! Nothing sets it but the user.

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use toml_edit::{DocumentMut, Item, Value};

use super::{Guarded, edit, environment_table_mut, guard_matches, store_value};
use crate::error::Result;
use crate::paths::Paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Progress {
    Playing,
    OnHold,
    PlanToPlay,
    Beaten,
    Completed,
    Abandoned,
}

impl Progress {
    /// The one order every list of them uses.
    pub const ALL: [Self; 6] = [
        Self::Playing,
        Self::OnHold,
        Self::PlanToPlay,
        Self::Beaten,
        Self::Completed,
        Self::Abandoned,
    ];

    /// The key `library.toml` holds and the terminal takes.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::OnHold => "on-hold",
            Self::PlanToPlay => "plan-to-play",
            Self::Beaten => "beaten",
            Self::Completed => "completed",
            Self::Abandoned => "abandoned",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|progress| progress.as_str() == value)
    }
}

impl Serialize for Progress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// For `#[serde(deserialize_with)]`: a value this wineo doesn't know, or one
/// that isn't text, reads as none, so it can't make a trash manifest
/// unreadable.
pub(super) fn lenient<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Progress>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Text(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Text(text) => Progress::parse(&text),
        Raw::Other(_) => None,
    })
}

/// What the file's `progress` reads as: anything but a known key is none.
pub(super) fn read(item: Option<&Item>) -> Option<Progress> {
    item.and_then(Item::as_str).and_then(Progress::parse)
}

/// Whether the file's `progress` is exactly `expected`. A value this wineo
/// can't read never matches, so a whole-entry write replaces it.
pub(super) fn matches(item: Option<&Item>, expected: Option<Progress>) -> bool {
    match item {
        None => expected.is_none(),
        Some(item) => item
            .as_str()
            .and_then(Progress::parse)
            .is_some_and(|progress| expected == Some(progress)),
    }
}

/// Sets `progress` for the environment whose entry had `added`, like
/// `set_favorite_for`. None removes the key.
pub fn set_progress_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    progress: Option<Progress>,
) -> Result<Guarded> {
    let mut gone = false;
    let changed = edit(paths, |document| {
        if !guard_matches(paths, document, name, added) {
            gone = true;
            return false;
        }
        set(document, name, progress)
    })?;
    Ok(if gone {
        Guarded::Gone
    } else {
        Guarded::Set(changed)
    })
}

/// The names whose entry has a `progress` key, known value or not, which is
/// what `progress clear` removes. None when the file can't be read.
pub fn names_with_progress(paths: &Paths) -> Vec<String> {
    let Ok(Some(document)) = super::read_document(&paths.library_file()) else {
        return Vec::new();
    };
    document
        .get("environments")
        .and_then(Item::as_table_like)
        .map(|table| {
            table
                .iter()
                .filter(|(_, item)| {
                    item.as_table_like()
                        .is_some_and(|entry| entry.contains_key("progress"))
                })
                .map(|(name, _)| name.to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn set(document: &mut DocumentMut, name: &str, progress: Option<Progress>) -> bool {
    let current = document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .and_then(Item::as_table_like)
        .and_then(|table| table.get("progress"));
    if matches(current, progress) {
        return false;
    }
    match progress {
        Some(progress) => store_value(
            environment_table_mut(document, name),
            "progress",
            Value::from(progress.as_str()),
        ),
        None => {
            environment_table_mut(document, name).remove("progress");
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_parses_back_in_the_listed_order() {
        let keys = Progress::ALL.map(Progress::as_str);
        assert_eq!(
            keys,
            [
                "playing",
                "on-hold",
                "plan-to-play",
                "beaten",
                "completed",
                "abandoned"
            ]
        );
        for progress in Progress::ALL {
            assert_eq!(Progress::parse(progress.as_str()), Some(progress));
        }
        for bad in ["", "Playing", "on_hold", "none", "finished"] {
            assert_eq!(Progress::parse(bad), None, "{bad}");
        }
    }
}
