//! Free-form notes kept as `notes` in an environment's library entry.
//!
//! Notes are compared in the form they read as, so hand-written line breaks
//! or a stray control character never make them look changed.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serializer};
use toml_edit::{DocumentMut, Item, Value};

use super::{Guarded, edit, environment_table_mut, guard_matches, store_value};
use crate::error::{Error, IoContext, Result};
use crate::paths::Paths;
use crate::text::Text;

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
pub(super) fn read_form(text: &str) -> Option<Arc<str>> {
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
///
/// After `Set`, the stored notes read as `clean_notes(notes)`. A caller that
/// saves again starts from that, never from the text it was given, which may
/// have had blank lines at the ends that were never stored.
pub fn set_notes_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    from: Option<&str>,
    notes: &str,
) -> Result<NotesSaved> {
    let notes = checked(notes)?;
    let from = from.and_then(read_form);
    save(paths, name, Guard::Environment(added), Some(from), notes)
}

/// `set_notes_for` without the compare: whatever is stored is replaced.
pub fn replace_notes_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    notes: &str,
) -> Result<Guarded> {
    let notes = checked(notes)?;
    Ok(guarded(save(
        paths,
        name,
        Guard::Environment(added),
        None,
        notes,
    )?))
}

/// Removes the notes of a library entry whose environment is gone, which
/// the guarded setters can't, since they need the config. Gone when there's
/// no entry under `name`, its `added` is no longer `added`, or the config is
/// there, so a real environment's notes are never cleared this way.
pub fn clear_stray_notes(paths: &Paths, name: &str, added: Option<Timestamp>) -> Result<Guarded> {
    Ok(guarded(save(paths, name, Guard::Stray(added), None, None)?))
}

/// What has to still hold under the lock for a save to go ahead.
enum Guard {
    /// The entry still has `added`, and the config is there.
    Environment(Option<Timestamp>),
    /// The entry is there and still has `added`, and the config is gone.
    Stray(Option<Timestamp>),
}

/// The cleaned notes, or the refusal of ones that are too long.
fn checked(notes: &str) -> Result<Option<String>> {
    let notes = clean(notes);
    if let Some(notes) = &notes {
        let length = notes.chars().count();
        if length > NOTES_MAX_CHARS {
            return Err(Error::NotesTooLong { length });
        }
    }
    Ok(notes)
}

/// `from` is None to write over whatever is stored.
fn save(
    paths: &Paths,
    name: &str,
    guard: Guard,
    from: Option<Option<Arc<str>>>,
    notes: Option<String>,
) -> Result<NotesSaved> {
    let mut answer = None;
    let changed = edit(paths, |document| {
        let holds = match guard {
            Guard::Environment(added) => guard_matches(paths, document, name, added),
            Guard::Stray(added) => {
                !paths.environment_config(name).exists()
                    && entry_item(document, name)
                        .is_some_and(|item| super::read_entry(item).added == added)
            }
        };
        if !holds {
            answer = Some(NotesSaved::Gone);
            return false;
        }
        if let Some(from) = from {
            let current = read(notes_item(document, name));
            if current != from {
                answer = Some(NotesSaved::Changed(current));
                return false;
            }
        }
        set(document, name, notes.as_deref())
    })?;
    Ok(answer.unwrap_or(NotesSaved::Set(changed)))
}

fn guarded(saved: NotesSaved) -> Guarded {
    match saved {
        NotesSaved::Set(changed) => Guarded::Set(changed),
        NotesSaved::Gone => Guarded::Gone,
        NotesSaved::Changed(_) => unreachable!("only a save with `from` compares"),
    }
}

/// Writes `notes` to a new file, readable only by the user, for an editor to
/// open: `<name>-<random>.txt` in `Paths::notes_edit_dir`. Empty when there
/// are no notes, and otherwise ending in a line break, as editors save it.
pub fn write_edit_file(paths: &Paths, name: &str, notes: Option<&str>) -> Result<PathBuf> {
    let dir = paths.notes_edit_dir();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .context(|| Text::plain(format!("failed to create {}", dir.display())))?;
    loop {
        let mut random = [0u8; 4];
        getrandom::fill(&mut random)
            .map_err(|error| io::Error::other(format!("failed to get random bytes: {error}")))
            .context(|| Text::plain(format!("failed to name a file in {}", dir.display())))?;
        let mut suffix = String::from("-");
        for byte in random {
            let _ = write!(suffix, "{byte:02x}");
        }
        suffix.push_str(".txt");
        let path = dir.join(format!(
            "{}{suffix}",
            crate::library_lifecycle::fitting(name, suffix.len())
        ));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error)
                    .context(|| Text::plain(format!("failed to create {}", path.display())));
            }
        };
        let text = notes.map(|notes| format!("{notes}\n")).unwrap_or_default();
        if let Err(error) = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(error)
                .context(|| Text::plain(format!("failed to write {}", path.display())));
        }
        return Ok(path);
    }
}

fn entry_item<'a>(document: &'a DocumentMut, name: &str) -> Option<&'a Item> {
    document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
}

fn notes_item<'a>(document: &'a DocumentMut, name: &str) -> Option<&'a Item> {
    entry_item(document, name)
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
