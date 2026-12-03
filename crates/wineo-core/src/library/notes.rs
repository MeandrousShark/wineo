//! Free-form notes kept as `notes` in an environment's library entry.
//!
//! Notes are compared in the form they read as, so hand-written line breaks
//! or a stray control character never make them look changed.

use std::fmt::Write as _;
use std::sync::Arc;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serializer};
use toml_edit::{DocumentMut, Item, Value};

use super::{edit, environment_table_mut, guard_matches, store_value};
use crate::error::{Error, Result};
use crate::paths::Paths;

/// The most characters notes can be saved with. Longer notes are refused,
/// never cut, and notes already in the file read whole.
pub const NOTES_MAX_CHARS: usize = 4000;

/// What `set_notes_for` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotesSaved {
    /// The notes were set, and whether that changed the file.
    Set(bool),
    /// The environment is gone, or was made again since its entry was read,
    /// so nothing was written.
    Gone,
    /// The stored notes are no longer the ones the caller started from, so
    /// nothing was written. Holds what is stored now.
    Changed(Option<Arc<str>>),
}

/// Notes as they read: line breaks are LF, and control characters other
/// than tab and line break are left out, so notes can't carry terminal
/// escapes. None when nothing but whitespace is left.
pub fn read_form(text: &str) -> Option<Arc<str>> {
    let text = unify(text);
    (!text.trim().is_empty()).then(|| Arc::from(text))
}

/// Notes as they're written: `read_form` with blank lines at either end
/// trimmed. None means the notes are empty, which removes the key.
pub fn clean(text: &str) -> Option<String> {
    let text = unify(text);
    let lines: Vec<&str> = text.split('\n').collect();
    let first = lines.iter().position(|line| !line.trim().is_empty())?;
    let last = lines.iter().rposition(|line| !line.trim().is_empty())?;
    Some(lines[first..=last].join("\n"))
}

fn unify(text: &str) -> String {
    let mut unified = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                unified.push('\n');
            }
            '\n' | '\t' => unified.push(c),
            c if c.is_control() => {}
            c => unified.push(c),
        }
    }
    unified
}

/// What the file's `notes` reads as.
pub(super) fn read(item: Option<&Item>) -> Option<Arc<str>> {
    item.and_then(Item::as_str).and_then(read_form)
}

/// Whether the file's `notes` reads as `expected` does. Notes that aren't
/// text never match, so a whole-entry write replaces them.
pub(super) fn matches(item: Option<&Item>, expected: Option<&str>) -> bool {
    let expected = expected.and_then(read_form);
    match item {
        None => expected.is_none(),
        Some(item) => item.as_str().is_some() && read(Some(item)) == expected,
    }
}

/// A one-line basic string. Left to itself `toml_edit` writes text with a
/// line break as a multi-line string, and an unclosed one of those swallows
/// the rest of a damaged file when it's repaired; a one-line string ends at
/// its line.
pub(super) fn value(text: &str) -> Value {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(quoted, "\\u{:04X}", u32::from(c));
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    let mut value: Value = quoted
        .parse()
        .expect("an escaped basic string is a TOML value");
    value.decor_mut().clear();
    value
}

/// For `#[serde(serialize_with)]`, since serde here is built without `rc`.
pub(super) fn serialize<S: Serializer>(
    notes: &Option<Arc<str>>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    match notes {
        Some(notes) => serializer.serialize_str(notes),
        None => serializer.serialize_none(),
    }
}

/// For `#[serde(deserialize_with)]`: notes that aren't text read as none,
/// so they can't make a trash manifest unreadable.
pub(super) fn lenient<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Arc<str>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Text(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Text(text) => read_form(&text),
        Raw::Other(_) => None,
    })
}

/// Sets the notes of the environment whose entry had `added`, like
/// `set_favorite_for`, but only while the stored notes still read as `from`,
/// the notes the caller started from. Empty notes remove the key. Notes
/// longer than `NOTES_MAX_CHARS` once cleaned are refused before anything is
/// read.
pub fn set_notes_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    from: Option<&str>,
    notes: &str,
) -> Result<NotesSaved> {
    let notes = clean(notes);
    if let Some(notes) = &notes {
        let length = notes.chars().count();
        if length > NOTES_MAX_CHARS {
            return Err(Error::NotesTooLong { length });
        }
    }
    let from = from.and_then(read_form);
    let mut answer = None;
    let changed = edit(paths, |document| {
        if !guard_matches(paths, document, name, added) {
            answer = Some(NotesSaved::Gone);
            return false;
        }
        let current = read(notes_item(document, name));
        if current != from {
            answer = Some(NotesSaved::Changed(current));
            return false;
        }
        set(document, name, notes.as_deref())
    })?;
    Ok(answer.unwrap_or(NotesSaved::Set(changed)))
}

fn notes_item<'a>(document: &'a DocumentMut, name: &str) -> Option<&'a Item> {
    document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .and_then(Item::as_table_like)
        .and_then(|table| table.get("notes"))
}

/// `notes` is already clean. Notes that read the same are left as written.
fn set(document: &mut DocumentMut, name: &str, notes: Option<&str>) -> bool {
    if matches(notes_item(document, name), notes) {
        return false;
    }
    match notes {
        Some(notes) => store_value(environment_table_mut(document, name), "notes", value(notes)),
        None => {
            environment_table_mut(document, name).remove("notes");
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_unifies_line_breaks_and_leaves_out_control_characters() {
        assert_eq!(read_form("a\r\nb\rc\nd").as_deref(), Some("a\nb\nc\nd"));
        assert_eq!(
            read_form("\u{1b}[31mred\u{7}\u{7f}\u{9b}\tok").as_deref(),
            Some("[31mred\tok")
        );
        assert_eq!(read_form("\n  \t\r\n"), None);
        assert_eq!(read_form("\u{1b}\u{0}"), None);
        // Reading keeps blank lines at the ends; only writing trims them.
        assert_eq!(read_form("\nx\n").as_deref(), Some("\nx\n"));
    }

    #[test]
    fn cleaning_trims_blank_lines_at_either_end_and_keeps_the_rest() {
        assert_eq!(
            clean(" \r\n\n  indented\n\n  middle\t\n \n").as_deref(),
            Some("  indented\n\n  middle\t")
        );
        assert_eq!(clean("\u{1b}\n\r\n \t "), None);
        assert_eq!(clean(""), None);
    }

    #[test]
    fn the_written_value_is_one_basic_string_that_reads_back() {
        let text = "a\nb \"\"\" \\ # [x]\ttab \u{1} \u{85}";
        let value = value(text);
        let written = value.to_string();
        assert!(!written.contains('\n'), "{written}");
        assert!(written.starts_with('"') && !written.starts_with("\"\"\""));
        assert_eq!(value.as_str(), Some(text));
    }
}
