use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

use crate::error::{Error, IoContext};
use crate::library::{Entry, Id};
use crate::paths::Paths;
use crate::text::{Message, list, text};

/// The reason a library write failed, without the refusal wrapper's own
/// sentence, which the warning around it would repeat.
pub(crate) fn cause(error: &Error) -> Message {
    let cause = match error {
        Error::LibraryUnreadable {
            newer_version: false,
            source,
        } => {
            let error = Message::of_error(&**source);
            text!("core-library-cause-unreadable", error).into()
        }
        Error::LibraryUnreadable {
            newer_version: true,
            ..
        } => Message::top_error(error),
        other => Message::of_error(other),
    };
    cause.without_end()
}

/// Stamps a new environment's library entry and returns the new id. Passes
/// `warn` each warning to show: that the stamp failed, or where the notes of
/// an entry the stamp replaced went.
pub(crate) fn fresh_warning(
    paths: &Paths,
    name: &str,
    mut warn: impl FnMut(Message),
) -> Option<Id> {
    match crate::library::fresh_noting(paths, name) {
        Ok((id, warning)) => {
            warning.into_iter().for_each(warn);
            Some(id)
        }
        Err(error) => {
            warn(text!("core-library-stamp", name, error = cause(&error)).into());
            None
        }
    }
}

/// How much of the notes a restore warning carries when they couldn't be
/// saved to a file.
const WARNING_NOTES_MAX_CHARS: usize = 500;

/// The warning for a restore that couldn't write `entry` back, naming what
/// was lost. The trash entry is deleted next, so its notes are saved to a
/// file first, or carried in the warning when that fails too.
pub(crate) fn restore_warning(
    paths: &Paths,
    name: &str,
    trash_id: &str,
    entry: &Entry,
    error: &Error,
) -> Message {
    let mut values = Vec::new();
    if entry.favorite {
        values.push(text!("core-library-value-favorite"));
    }
    if entry.hidden {
        values.push(text!("core-library-value-hidden"));
    }
    if let Some(added) = entry.added {
        let date = added.strftime("%Y-%m-%d").to_string();
        values.push(text!("core-library-value-added", date));
    }
    if let Some(progress) = entry.progress {
        let progress = progress.as_str();
        values.push(text!("core-library-value-progress", progress));
    }
    if entry.notes.is_some() {
        values.push(text!("core-library-value-notes"));
    }
    if let Some(app_id) = entry.app_id {
        let number = app_id.to_string();
        values.push(text!("core-library-value-app-id", number));
    }
    let error = cause(error);
    let shown_values = || list(&values, text!("core-list-comma"));
    let Some(notes) = entry.notes.as_deref() else {
        return if values.is_empty() {
            text!("core-library-restore", name, error).into()
        } else {
            text!(
                "core-library-restore-lost",
                name,
                error,
                values = shown_values()
            )
            .into()
        };
    };
    let save = match save_notes_file(paths, name, trash_id, notes) {
        Ok(path) => {
            return text!(
                "core-library-restore-notes-saved",
                name,
                error,
                values = shown_values(),
                path
            )
            .into();
        }
        Err(save) => unsaved(&save),
    };
    let (shown, limit) = cut(notes);
    let warning = match limit {
        None => text!(
            "core-library-restore-notes-here",
            name,
            error,
            values = shown_values(),
            save
        ),
        Some(limit) => text!(
            "core-library-restore-notes-cut",
            name,
            error,
            values = shown_values(),
            save,
            limit
        ),
    };
    Message::from(warning).with_excerpt(shown)
}

/// Why the notes couldn't be saved, for a warning that goes on after it.
fn unsaved(error: &Error) -> Message {
    Message::of_error(error).without_stop()
}

/// The notes as a warning carries them, and how many characters they were cut
/// to when they were.
fn cut(notes: &str) -> (&str, Option<usize>) {
    match notes.char_indices().nth(WARNING_NOTES_MAX_CHARS) {
        Some((end, _)) => (&notes[..end], Some(WARNING_NOTES_MAX_CHARS)),
        None => (notes, None),
    }
}

/// Saves the notes of a library entry that a new environment under the same
/// name is about to replace, in the folder a failed restore uses. Named
/// after the time, since there's no trash entry to name it by.
pub(crate) fn save_replaced_notes(
    paths: &Paths,
    name: &str,
    notes: &str,
) -> crate::error::Result<PathBuf> {
    let stamp = jiff::Timestamp::now()
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string();
    save_notes_file(paths, name, &stamp, notes)
}

/// The warning for notes whose entry is replaced, given what saving them to
/// a file gave. When the file couldn't be written, they ride in the warning.
pub(crate) fn replaced_notes_warning(
    name: &str,
    notes: &str,
    saved: &crate::error::Result<PathBuf>,
) -> Message {
    let error = match saved {
        Ok(path) => return text!("core-library-notes-saved", name, path).into(),
        Err(save) => unsaved(save),
    };
    let (shown, limit) = cut(notes);
    let warning = match limit {
        None => text!("core-library-notes-here", name, error),
        Some(limit) => text!("core-library-notes-cut", name, error, limit),
    };
    Message::from(warning).with_excerpt(shown)
}

/// Writes `notes` to a new file, readable only by the user, named after the
/// environment and `tag`. Never replaces a file already there.
fn save_notes_file(
    paths: &Paths,
    name: &str,
    tag: &str,
    notes: &str,
) -> crate::error::Result<PathBuf> {
    let dir = paths.restore_notes_dir();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .context(|| text!("core-files-create", path = dir))?;
    let mut attempt = 1;
    loop {
        let suffix = if attempt == 1 {
            format!("-{tag}.txt")
        } else {
            format!("-{tag}-{attempt}.txt")
        };
        let path = dir.join(format!("{}{suffix}", fitting(name, suffix.len())));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                attempt += 1;
                continue;
            }
            Err(error) => {
                return Err(error).context(|| text!("core-files-create", path));
            }
        };
        let written = file
            .write_all(notes.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
            .and_then(|()| file.sync_all());
        if let Err(error) = written {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(error).context(|| text!("core-files-write", path));
        }
        return Ok(path);
    }
}

/// Most filesystems refuse a file name over 255 bytes.
const FILE_NAME_MAX_BYTES: usize = 255;

/// The start of `name` that leaves room for `suffix_len` more bytes in a
/// file name, so a long environment name can't make the file unwritable.
pub(crate) fn fitting(name: &str, suffix_len: usize) -> &str {
    let room = FILE_NAME_MAX_BYTES.saturating_sub(suffix_len);
    if name.len() <= room {
        return name;
    }
    let end = (0..=room)
        .rev()
        .find(|end| name.is_char_boundary(*end))
        .unwrap_or(0);
    &name[..end]
}

#[cfg(test)]
mod fitting_tests {
    use super::fitting;

    #[test]
    fn a_cut_never_splits_a_character() {
        let name = "\u{e9}".repeat(120);
        // 223 bytes of room is an odd count, so the cut steps back one.
        assert_eq!(fitting(&name, 32), "\u{e9}".repeat(111));
        assert_eq!(fitting("short", 32), "short");
    }
}
