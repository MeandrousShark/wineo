//! Core's messages in the terminal: whole, in the language in effect, with
//! notes that couldn't be saved after everything else.

use std::ffi::OsString;
use std::fs;
use std::sync::Arc;

use wineo_core::library::{self, Entry};
use wineo_core::paths::Paths;
use wineo_core::trash;
use wineo_l10n::{with_catalog, with_language};

use super::*;

const PSEUDO: &str = "en-x-pseudo";
const NOTES: &str = "  first { $x }\n\nlast";

struct Removed {
    _root: tempfile::TempDir,
    paths: Paths,
    id: String,
}

fn entry(notes: &str) -> Entry {
    Entry {
        notes: Some(Arc::from(notes)),
        ..Entry::default()
    }
}

/// `game` in the trash with `NOTES`, and nowhere to save notes to.
fn removed() -> Removed {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    library::put(&paths, "game", Some(&entry(NOTES))).unwrap();
    let id = trash::remove(&paths, "game", false).unwrap().id;
    let folder = paths.restore_notes_dir();
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(folder, "").unwrap();
    Removed {
        _root: root,
        paths,
        id,
    }
}

/// The restored entry's notes, which a broken library.toml can't take.
fn restore_warning() -> Message {
    let removed = removed();
    fs::write(removed.paths.library_file(), "[broken\n").unwrap();
    let mut notes = trash::restore(&removed.paths, &removed.id).unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    notes.remove(0)
}

/// The notes of an entry the restored one replaces.
fn replaced(removed: &Removed) {
    library::put(&removed.paths, "game", Some(&entry(NOTES))).unwrap();
    // The restored entry has others, or there would be nothing to lose.
    let manifest = removed
        .paths
        .trash_dir()
        .join(&removed.id)
        .join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let changed = text.replace("last", "kept");
    assert_ne!(changed, text);
    fs::write(manifest, changed).unwrap();
}

fn replaced_warning() -> Message {
    let removed = removed();
    replaced(&removed);
    let mut notes = trash::restore(&removed.paths, &removed.id).unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    notes.remove(0)
}

/// The same warning around the failure of the whole restore.
fn failed_restore() -> anyhow::Error {
    let removed = removed();
    replaced(&removed);
    fs::write(removed.paths.global_config(), "nope = 1\n").unwrap();
    trash::restore(&removed.paths, &removed.id).unwrap_err()
}

/// `line` ends with the notes, on lines of their own after `line`'s own end.
#[track_caller]
fn ends_with_notes(line: &str, end: &str) {
    assert!(line.ends_with(&format!("{end}\n{NOTES}")), "{line}");
    assert_eq!(line.matches("last").count(), 1, "{line}");
}

/// `english` is there whole, with nothing after the notes it ends with but
/// the end of the line's own sentence.
#[track_caller]
fn stands_in(line: &str, english: &str) {
    assert!(english.ends_with(NOTES), "{english}");
    let (_, after) = line.split_once(english).unwrap_or_else(|| panic!("{line}"));
    assert!(after.chars().all(|c| "~]".contains(c)), "{line}");
    assert_eq!(line.matches("last").count(), 1, "{line}");
}

/// The command that finishes the work goes on after the failure, and the
/// error line goes around both.
#[test]
fn a_finish_hint_leaves_notes_last_and_ends_the_failure_once() {
    use crate::commands::hinted;
    let command = "wineo update game";
    let hinted = |error| hinted(error, command.to_owned());
    let lost = hinted(failed_restore());
    let gone = hinted(anyhow::anyhow!("It's gone!"));
    let line = |hinted| error(hinted).within(|text| tr!("error-line", message = text));
    assert!(
        line(&gone).contains("It's gone!. Finish"),
        "{}",
        line(&gone)
    );
    with_language(PSEUDO, || {
        let shown = line(&lost);
        ends_with_notes(&shown, "]");
        assert!(shown.contains(command), "{shown}");
        let shown = line(&gone);
        assert!(shown.contains("It's gone! "), "{shown}");
    });
}

#[test]
fn notes_that_couldnt_be_saved_come_last_in_a_good_translation() {
    let error = failed_restore();
    for line in [
        with_language(PSEUDO, || warning_line(&restore_warning())),
        with_language(PSEUDO, || warning_line(&replaced_warning())),
        with_language(PSEUDO, || crate::error_message(&error)),
    ] {
        ends_with_notes(&line, "]");
        assert!(!line.contains("couldn't be saved"), "{line}");
    }
}

#[test]
fn notes_that_couldnt_be_saved_outlive_a_translation_that_drops_them() {
    const RESTORE: &str = "core-library-restore-notes-here = LOST";
    const REPLACED: &str = "core-library-notes-here = GONE";
    let line = with_catalog(PSEUDO, RESTORE, || warning_line(&restore_warning()));
    assert!(line.contains("LOST"), "{line}");
    ends_with_notes(&line, "]");
    let line = with_catalog(PSEUDO, REPLACED, || warning_line(&replaced_warning()));
    assert!(line.contains("GONE"), "{line}");
    ends_with_notes(&line, "]");
    let error = failed_restore();
    let line = with_catalog(PSEUDO, REPLACED, || crate::error_message(&error));
    assert!(line.contains("GONE: "), "{line}");
    ends_with_notes(&line, "]");
}

#[test]
fn notes_that_couldnt_be_saved_show_in_english_when_a_translation_is_missing() {
    const RESTORE: &str = "core-library-restore-notes-here =\n    .gone = x";
    const REPLACED: &str = "core-library-notes-here =\n    .gone = x";
    let restore = restore_warning();
    let line = with_catalog(PSEUDO, RESTORE, || warning_line(&restore));
    stands_in(&line, &restore.to_string());
    let replaced = replaced_warning();
    let line = with_catalog(PSEUDO, REPLACED, || warning_line(&replaced));
    stands_in(&line, &replaced.to_string());
    let error = failed_restore();
    let line = with_catalog(PSEUDO, REPLACED, || crate::error_message(&error));
    assert!(line.contains(&format!("{error:#}")), "{line}");
    assert_eq!(line.matches("last").count(), 1, "{line}");
}

#[test]
fn a_language_without_cores_messages_shows_its_english() {
    let warning = restore_warning();
    let line = with_language("en-x-pirate", || warning_line(&warning));
    assert_eq!(line, format!("avast: {warning}"));
}

/// The terminal's own sentence is around core's, and never in it.
#[test]
fn an_error_is_worded_inside_the_error_line() {
    let removed = removed();
    let error = trash::restore(&removed.paths, "x").unwrap_err();
    const CATALOG: &str = "core-trash-id-invalid = BAD { $id }";
    let line = with_catalog(PSEUDO, CATALOG, || crate::error_message(&error));
    assert!(line.contains("BAD x"), "{line}");
    assert!(!line.contains("invalid trash ID"), "{line}");
    assert_eq!(
        with_language("en-US", || crate::error_message(&error)),
        "error: invalid trash ID `x`"
    );
}

#[test]
fn no_id_is_used_twice() {
    let sets = [CATALOGS, wineo_core::text::CATALOGS, wineo_l10n::SHARED];
    assert_eq!(wineo_l10n::check::distinct(&sets), Vec::<String>::new());
}

/// The terminal's own sentence is kept as one, so it's worded with core's
/// half and `--json` keeps the English.
#[test]
fn the_terminals_sentence_around_an_error_is_worded_with_it() {
    let missing = std::fs::read("/no/such/file");
    let error = missing.told(|| tr!("start-binary-not-found")).unwrap_err();
    let system = "No such file or directory (os error 2)";
    let english = with_language("en-US", || tr!("start-binary-not-found"));
    let pirate = with_language("en-x-pirate", || tr!("start-binary-not-found"));
    assert_ne!(pirate, english);
    assert_eq!(super::error(&error).whole(), format!("{english}: {system}"));
    with_language("en-x-pirate", || {
        assert_eq!(super::error(&error).whole(), format!("{pirate}: {system}"));
        assert_eq!(format!("{error:#}"), format!("{english}: {system}"));
    });
    assert!(error.downcast_ref::<std::io::Error>().is_some());
}

/// A sentence around another keeps the inner one a message, not its English.
#[test]
fn a_sentence_around_the_terminals_own_words_both() {
    let inner = std::fs::read("/no/such/file")
        .told(|| tr!("start-binary-not-found"))
        .unwrap_err();
    let error = Err::<(), _>(inner)
        .told(|| tr!("signal-setup-failed"))
        .unwrap_err();
    let system = "No such file or directory (os error 2)";
    let said = |tag| {
        with_language(tag, || {
            let (outer, inner) = (tr!("signal-setup-failed"), tr!("start-binary-not-found"));
            format!("{outer}: {inner}: {system}")
        })
    };
    assert_ne!(said("en-x-pirate"), said("en-US"));
    with_language("en-x-pirate", || {
        assert_eq!(super::error(&error).whole(), said("en-x-pirate"));
        assert_eq!(format!("{error:#}"), said("en-US"));
    });
}

/// So does one around a failure with the command that finishes it, whose own
/// text, for `--json` and the logs, is English in every language.
#[test]
fn a_sentence_around_a_finish_hint_keeps_it_a_message() {
    use crate::commands::hinted;
    let command = "wineo update hades --finish";
    let hint = hinted(
        wineo_core::Error::UnknownEnvironment("hades".to_owned()).into(),
        command.to_owned(),
    );
    let said = |tag| with_language(tag, || super::error(&hint).whole());
    let (english, pirate) = (said("en-US"), said("en-x-pirate"));
    assert_ne!(english, pirate);
    assert!(pirate.contains(command), "{pirate}");
    with_language("en-x-pirate", || assert_eq!(hint.to_string(), english));
    let error = Err::<(), _>(hint)
        .told(|| tr!("signal-setup-failed"))
        .unwrap_err();
    with_language("en-x-pirate", || {
        assert_eq!(
            super::error(&error).whole(),
            format!("{}: {pirate}", tr!("signal-setup-failed"))
        );
    });
}
