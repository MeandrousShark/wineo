use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

use crate::error::{Error, IoContext};
use crate::library::{Entry, Id};
use crate::paths::Paths;

/// The reason a library write failed, without the refusal wrapper's own
/// sentence, which the warning around it would repeat.
pub(crate) fn cause(error: &Error) -> String {
    let text = match error {
        Error::LibraryUnreadable {
            newer_version: false,
            source,
        } => format!("it can't be read: {}", crate::error::chain(&**source)),
        Error::LibraryUnreadable {
            newer_version: true,
            ..
        } => error.to_string(),
        other => crate::error::chain(other),
    };
    text.trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .to_owned()
}

/// Stamps a new environment's library entry and returns the new id. Passes
/// `warn` each warning to show: that the stamp failed, or where the notes of
/// an entry the stamp replaced went.
pub(crate) fn fresh_warning(paths: &Paths, name: &str, mut warn: impl FnMut(String)) -> Option<Id> {
    match crate::library::fresh_noting(paths, name) {
        Ok((id, warning)) => {
            warning.into_iter().for_each(warn);
            Some(id)
        }
        Err(error) => {
            warn(format!(
                "Can't update library.toml: {}. {name} may show an old star, hidden flag, progress, or notes once it can be read.",
                cause(&error)
            ));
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
) -> String {
    let mut values = Vec::new();
    if entry.favorite {
        values.push("favorite".to_owned());
    }
    if entry.hidden {
        values.push("hidden".to_owned());
    }
    if let Some(added) = entry.added {
        values.push(format!("added {}", added.strftime("%Y-%m-%d")));
    }
    if let Some(progress) = entry.progress {
        values.push(format!("progress {}", progress.as_str()));
    }
    if entry.notes.is_some() {
        values.push("notes".to_owned());
    }
    let lost = if values.is_empty() {
        String::new()
    } else {
        format!(" Values not restored: {}.", values.join(", "))
    };
    let notes = match entry.notes.as_deref() {
        None => String::new(),
        Some(notes) => match save_notes_file(paths, name, trash_id, notes) {
            Ok(path) => format!(" The notes are saved in {}.", path.display()),
            Err(save) => format!(
                " The notes couldn't be saved to a file either: {}.{}",
                crate::error::chain(&save).trim_end_matches('.'),
                notes_in_warning(notes)
            ),
        },
    };
    format!(
        "Can't restore {name} in library.toml: {}.{lost}{notes}",
        cause(error)
    )
}

/// The notes themselves, for a warning when no file could hold them.
fn notes_in_warning(notes: &str) -> String {
    let cut: String = notes.chars().take(WARNING_NOTES_MAX_CHARS).collect();
    if cut.len() < notes.len() {
        format!(" They begin, cut to {WARNING_NOTES_MAX_CHARS} characters:\n{cut}")
    } else {
        format!(" Here they are:\n{cut}")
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
) -> String {
    let lead = format!("The name {name} had notes from an environment that's gone.");
    match saved {
        Ok(path) => format!("{lead} They're saved in {}.", path.display()),
        Err(save) => format!(
            "{lead} They couldn't be saved to a file: {}.{}",
            crate::error::chain(save).trim_end_matches('.'),
            notes_in_warning(notes)
        ),
    }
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
        .context(|| format!("failed to create {}", dir.display()))?;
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
                return Err(error).context(|| format!("failed to create {}", path.display()));
            }
        };
        let written = file
            .write_all(notes.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
            .and_then(|()| file.sync_all());
        if let Err(error) = written {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(error).context(|| format!("failed to write {}", path.display()));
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
