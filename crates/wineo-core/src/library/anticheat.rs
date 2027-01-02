//! Which entries of the anti-cheat list someone chose to start a game under
//! anyway, kept as `anticheat_accepted` in its library entry.

use jiff::Timestamp;
use serde::{Deserialize, Deserializer};
use toml_edit::{Array, DocumentMut, Item, Value};

use super::{Guarded, edit, environment_table_mut, guard_matches, notes, store_value};
use crate::error::Result;
use crate::paths::Paths;

pub(super) const KEY: &str = "anticheat_accepted";

/// For `#[serde(deserialize_with)]`: anything but a list of text reads as
/// none, so it can't make a trash manifest unreadable.
pub(super) fn lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Texts(Vec<String>),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Texts(texts) => texts,
        Raw::Other(_) => Vec::new(),
    })
}

fn parse(item: &Item) -> Option<Vec<String>> {
    let texts = item.as_array()?.iter();
    texts
        .map(|value| value.as_str().map(str::to_owned))
        .collect()
}

pub(super) fn is_valid(item: &Item) -> bool {
    parse(item).is_some()
}

/// What the file's value reads as: anything but a list of text is none.
pub(super) fn read(item: Option<&Item>) -> Vec<String> {
    item.and_then(parse).unwrap_or_default()
}

/// Whether the file's value is exactly `expected`. A damaged one never
/// matches, so a whole-entry write replaces it.
pub(super) fn matches(item: Option<&Item>, expected: &[String]) -> bool {
    match item {
        None => expected.is_empty(),
        Some(item) => parse(item).is_some_and(|accepted| accepted == expected),
    }
}

/// On one line, for the reason `notes::value` gives.
pub(super) fn value(accepted: &[String]) -> Value {
    let texts: Array = accepted.iter().map(|text| notes::value(text)).collect();
    Value::Array(texts)
}

/// Saves `accepted` for the environment whose entry had `added`, like
/// `set_favorite_for`. An empty list removes the key. With `from`, only while
/// the file still has that.
pub(crate) fn set_anticheat_accepted_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    from: Option<&[String]>,
    accepted: &[String],
) -> Result<Guarded> {
    let mut gone = false;
    let changed = edit(paths, |document| {
        if !guard_matches(paths, document, name, added) {
            gone = true;
            return false;
        }
        if from.is_some_and(|from| read(current(document, name)) != from) {
            return false;
        }
        set(document, name, accepted)
    })?;
    Ok(if gone {
        Guarded::Gone
    } else {
        Guarded::Set(changed)
    })
}

fn current<'a>(document: &'a DocumentMut, name: &str) -> Option<&'a Item> {
    document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(KEY))
}

fn set(document: &mut DocumentMut, name: &str, accepted: &[String]) -> bool {
    if matches(current(document, name), accepted) {
        return false;
    }
    let table = environment_table_mut(document, name);
    if accepted.is_empty() {
        table.remove(KEY);
    } else {
        store_value(table, KEY, value(accepted));
    }
    true
}

#[cfg(test)]
mod tests;
