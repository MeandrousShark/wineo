//! Core's messages in the app: whole, in the language in effect, with notes
//! that couldn't be saved after everything else, wherever they were made.

use std::fs;
use std::sync::Arc;

use wineo_core::library::{self, Entry};
use wineo_core::text::Message as CoreMessage;
use wineo_core::trash;
use wineo_l10n::{with_catalog, with_language};

use super::*;
use crate::english_text::Home;
use crate::trash_page::Outcome;
use crate::{App, Message as AppMessage, removal, remove_work, trash_work};

const PSEUDO: &str = "en-x-pseudo";
const NOTES: &str = "  first { $x }\n\nlast";

fn entry(notes: &str) -> Entry {
    Entry {
        notes: Some(Arc::from(notes)),
        ..Entry::default()
    }
}

/// `game` in the trash with `saved` as its notes, and nowhere to save notes.
pub(super) fn removed(saved: &str) -> (Home, trash::Entry) {
    let home = Home::new();
    home.config("game", "kind = 'native'\n");
    library::put(&home.paths, "game", Some(&entry(saved))).unwrap();
    let removed = trash::remove(&home.paths, "game", false).unwrap();
    let folder = home.paths.restore_notes_dir();
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(folder, "").unwrap();
    (home, removed)
}

/// Restores on the runtime's own worker thread, which speaks English here.
fn restore(home: &Home, id: &str) -> Result<Vec<CoreMessage>, CoreMessage> {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(remove_work::restore_worker(
            home.paths.clone(),
            id.to_owned(),
        ))
}

/// The restored entry's notes, which a broken library.toml can't take.
fn restore_warning() -> Vec<CoreMessage> {
    let (home, removed) = removed(NOTES);
    fs::write(home.paths.library_file(), "[broken\n").unwrap();
    restore(&home, &removed.id).unwrap()
}

/// The notes of an entry the restored one replaces.
fn replaced_warning() -> Vec<CoreMessage> {
    let (home, removed) = removed("kept");
    library::put(&home.paths, "game", Some(&entry(NOTES))).unwrap();
    restore(&home, &removed.id).unwrap()
}

/// The same warning around the failure of the whole restore.
fn failed_restore() -> CoreMessage {
    let (home, removed) = removed("kept");
    library::put(&home.paths, "game", Some(&entry(NOTES))).unwrap();
    fs::write(home.paths.global_config(), "nope = 1\n").unwrap();
    restore(&home, &removed.id).unwrap_err()
}

/// What the toast says once undoing a removal ends with `result`.
fn toast(result: Result<Vec<CoreMessage>, CoreMessage>) -> String {
    let (home, removed) = removed("kept");
    let mut app = App::boot(home.paths.clone()).0;
    let (id, name) = (removed.id.clone(), removed.name.clone());
    app.toast = Some(removal::Toast::new(removed));
    app.change = Some(removal::Change::Restore { id, name });
    let _ = app.update(AppMessage::UndoFinished(app.change_generation, result));
    app.toast.unwrap().text.whole()
}

/// The toast stays up through a switch, before the undo and after it.
#[test]
fn a_toast_follows_a_switch_of_language() {
    let (home, removed) = removed("kept");
    let mut app = App::boot(home.paths.clone()).0;
    let (id, name) = (removed.id.clone(), removed.name.clone());
    let toast = removal::Toast::new(removed);
    let redrawn = |toast: &removal::Toast| {
        let english = toast.text.whole();
        assert!(english.contains(&name), "{english}");
        super::redraw_tests::redrawn(&toast.text, &english, &[&name]);
    };
    redrawn(&toast);
    app.toast = Some(toast);
    app.change = Some(removal::Change::Restore {
        id,
        name: name.clone(),
    });
    let _ = app.update(AppMessage::UndoFinished(
        app.change_generation,
        Ok(vec![super::sweep::core_failure()]),
    ));
    let toast = app.toast.unwrap();
    assert!(toast.text.contains("ystrad"), "{}", toast.text);
    let english = toast.text.whole();
    super::redraw_tests::redrawn(&toast.text, &english, &[&name, "ystrad"]);
}

#[track_caller]
fn ends_with_notes(text: &str, end: &str) {
    assert!(text.ends_with(&format!("{end}\n{NOTES}")), "{text}");
    assert_eq!(text.matches("last").count(), 1, "{text}");
}

/// `english` is there whole, with nothing after the notes it ends with but
/// the end of the toast's own sentence.
#[track_caller]
fn stands_in(text: &str, english: &str) {
    assert!(english.ends_with("last"), "{english}");
    let (_, after) = text.split_once(english).unwrap_or_else(|| panic!("{text}"));
    assert!(after.chars().all(|c| "~]".contains(c)), "{text}");
    assert_eq!(text.matches("last").count(), 1, "{text}");
}

#[test]
fn a_workers_failure_shows_in_the_language_in_effect() {
    const CATALOG: &str = "core-trash-restore-exists = TAKEN { $name }";
    let (home, removed) = removed("kept");
    home.config("game", "kind = 'native'\n");
    let failed = restore(&home, &removed.id).unwrap_err();
    assert_eq!(failed.to_string(), "environment `game` already exists");
    let text = with_catalog(PSEUDO, CATALOG, || toast(Err(failed.clone())));
    assert!(text.contains("TAKEN game"), "{text}");
    assert!(!text.contains("already exists"), "{text}");
}

/// The same in a language wineo ships, whose own catalog words core.
#[test]
fn a_workers_failure_shows_in_engwish() {
    const ENGWISH: &str = "en-x-engwish";
    let (home, removed) = removed("kept");
    home.config("game", "kind = 'native'\n");
    let failed = restore(&home, &removed.id).unwrap_err();
    let mut args = wineo_l10n::FluentArgs::new();
    args.set("name", "game");
    let language = wineo_l10n::find(ENGWISH).unwrap();
    register();
    let worded = wineo_l10n::message_in(language, "core-trash-restore-exists", &args).unwrap();
    assert_ne!(worded, failed.to_string());
    let text = with_language(ENGWISH, || toast(Err(failed.clone())));
    assert!(text.contains(&worded), "{text}");
    assert!(!text.contains(&failed.to_string()), "{text}");
}

#[test]
fn the_toast_ends_with_notes_that_couldnt_be_saved() {
    let warnings = [restore_warning(), replaced_warning()];
    for warning in &warnings {
        assert_eq!(warning.len(), 1, "{warning:?}");
        let text = with_language(PSEUDO, || toast(Ok(warning.clone())));
        ends_with_notes(&text, "]");
        assert!(!text.contains("couldn't be saved"), "{text}");
    }
    let failed = failed_restore();
    let text = with_language(PSEUDO, || toast(Err(failed.clone())));
    ends_with_notes(&text, "]");

    // A translation that leaves out everything the warning was given.
    const RESTORE: &str = "core-library-restore-notes-here = LOST";
    const REPLACED: &str = "core-library-notes-here = GONE";
    let text = with_catalog(PSEUDO, RESTORE, || toast(Ok(warnings[0].clone())));
    assert!(text.contains("LOST"), "{text}");
    ends_with_notes(&text, "]");
    let text = with_catalog(PSEUDO, REPLACED, || toast(Ok(warnings[1].clone())));
    assert!(text.contains("GONE"), "{text}");
    ends_with_notes(&text, "]");
    let text = with_catalog(PSEUDO, REPLACED, || toast(Err(failed.clone())));
    assert!(text.contains("GONE: "), "{text}");
    ends_with_notes(&text, "]");

    // And one that isn't there, which English stands in for whole.
    const NO_RESTORE: &str = "core-library-restore-notes-here =\n    .gone = x";
    const NO_REPLACED: &str = "core-library-notes-here =\n    .gone = x";
    let english = |message: &CoreMessage| message.clone().one_line().to_string();
    let text = with_catalog(PSEUDO, NO_RESTORE, || toast(Ok(warnings[0].clone())));
    stands_in(&text, &english(&warnings[0][0]));
    let text = with_catalog(PSEUDO, NO_REPLACED, || toast(Ok(warnings[1].clone())));
    stands_in(&text, &english(&warnings[1][0]));
    let text = with_catalog(PSEUDO, NO_REPLACED, || toast(Err(failed.clone())));
    assert!(text.contains(&english(&failed)), "{text}");
    assert_eq!(text.matches("last").count(), 1, "{text}");
}

/// Contracting a path changes the sentence but not whether it still holds the
/// notes, so they come once whether it's worded or stays English.
#[test]
fn contracting_a_path_never_repeats_notes_that_couldnt_be_saved() {
    let warning = restore_warning().remove(0);
    let paths =
        wineo_core::paths::Paths::from_lookup(|key| (key == "HOME").then(|| "/home/ann".into()))
            .unwrap();
    let saying = Saying::from(warning)
        .framed(|text| format!("In /home/ann/a: {text}"))
        .contracted(&paths);
    const MISSING: &str = "core-library-restore-notes-here =\n    .gone = x";
    let shown = [
        saying.whole(),
        with_catalog(PSEUDO, MISSING, || saying.whole()),
        with_language(PSEUDO, || saying.whole()),
    ];
    for text in shown {
        assert!(text.starts_with("In ~/a: "), "{text}");
        assert_eq!(text.matches("last").count(), 1, "{text}");
    }
}

/// However a warning is put together with the app's own words, its notes come
/// once, after all of them, and its words are in the language it's drawn in.
#[test]
fn a_saying_keeps_notes_that_couldnt_be_saved_last() {
    let warning = || Saying::from(restore_warning().remove(0));
    let other = || Saying::from("Own words".to_owned());
    let sayings = [
        warning().with_hint("Do this.".to_owned()),
        Saying::Stopped(Box::new(warning())),
        Saying::lines(vec![warning(), other()]),
        Saying::lines(vec![warning(), other()]).with_hint("Do this.".to_owned()),
    ];
    for saying in sayings {
        for saying in [saying.clone(), saying.one_line()] {
            let english = saying.whole();
            assert_eq!(english, saying.english());
            assert_eq!(english.matches("last").count(), 1, "{english}");
            with_language(PSEUDO, || {
                let text = saying.whole();
                ends_with_notes(&text, "");
                assert!(!text.contains("couldn't be saved"), "{text}");
                let text = saying.within(|text| format!("<{text}>"));
                ends_with_notes(&text, ">");
            });
        }
    }
    let lines = Saying::lines(vec![warning(), other()]).one_line();
    with_language(PSEUDO, || {
        let text = lines.whole();
        let sentence = text.strip_suffix(NOTES).unwrap();
        assert_eq!(sentence.matches('\n').count(), 1, "{text}");
        assert!(sentence.ends_with("Own words\n"), "{text}");
    });
}

/// Art that failed with its desktop entries is one sentence around two.
#[test]
fn two_failures_in_one_sentence_keep_their_notes_last() {
    use crate::flow::artwork::{EntriesError, FetchError};
    let [art, entry] = [restore_warning, replaced_warning].map(|made| made().remove(0));
    let error = FetchError::Other(art.into()).with_entries(&EntriesError::Failed(entry.into()));
    // It's one string from here on, made in English in this test.
    let text = error.saying().whole();
    assert_eq!(text.matches("last").count(), 2, "{text}");
    let text = with_language(PSEUDO, || {
        let art = Saying::from(restore_warning().remove(0));
        let entry = Saying::from(replaced_warning().remove(0));
        let error = FetchError::Other(art).with_entries(&EntriesError::Failed(entry));
        error.saying().whole()
    });
    assert!(text.ends_with(&format!("]\n{NOTES}\n{NOTES}")), "{text}");
}

/// The log is English whatever the app speaks.
#[test]
fn the_logs_lines_stay_english() {
    use crate::gog_library::unchecked;
    let error = wineo_core::Error::ExeNotFound("game.exe".into());
    let saying = Saying::top(&error);
    with_language(PSEUDO, || {
        assert_ne!(saying.whole(), error.to_string());
        assert_eq!(
            unchecked("GOG", Some("a"), &saying),
            format!("wineo-gui: couldn't check a for GOG updates: {error}")
        );
        assert_eq!(
            unchecked("Epic", None, &saying),
            format!("wineo-gui: couldn't check for Epic updates: {error}")
        );
    });
}

/// The finished copy says its own sentence around each warning.
#[test]
fn a_finished_copys_warning_ends_with_its_notes() {
    use crate::portable_page::tests::finished_with;
    let home = Home::new();
    let warning = restore_warning().remove(0);
    let text = with_language(PSEUDO, || finished_with(&home.paths, warning));
    ends_with_notes(&text, "]");
}

/// Two warnings in one toast keep their notes apart, after every sentence.
#[test]
fn a_toast_puts_every_sentence_before_any_notes() {
    let warnings = [restore_warning(), replaced_warning()].concat();
    let text = with_language(PSEUDO, || toast(Ok(warnings)));
    assert!(text.ends_with(&format!("]\n{NOTES}\n{NOTES}")), "{text}");
    assert_eq!(text.matches(NOTES).count(), 2, "{text}");
}

/// The Trash page's own sentence goes around a failure, and what must
/// survive comes after both.
#[test]
fn a_trash_page_result_is_worded_with_its_notes_last() {
    let outcome = Outcome {
        id: "ID".to_owned(),
        name: wineo_core::text::Text::plain("game"),
        result: Err(failed_restore()),
    };
    ends_with_notes(&with_language(PSEUDO, || outcome.label()), "]");
}

/// The page's own error follows a switch of language like its rows do.
#[test]
fn the_trash_pages_error_is_worded_when_its_shown() {
    use crate::trash_page::PageError;
    const CATALOG: &str = "core-trash-restore-exists = TAKEN { $name }";
    let (home, removed) = removed("kept");
    home.config("game", "kind = 'native'\n");
    let error = restore(&home, &removed.id).unwrap_err();
    let mut app = App::boot(home.paths.clone()).0;
    app.section = crate::sidebar::Section::Trash;
    app.trash_page.reviewing = true;
    let generation = app.trash_page.review_generation;
    let _ = app.update(AppMessage::Trash(crate::trash_page::Event::Reviewed(
        generation,
        Err(error.clone()),
    )));
    let shown = |app: &App| app.trash_page.error.as_ref().unwrap().shown();
    assert_eq!(shown(&app), "environment `game` already exists");
    let text = with_catalog(PSEUDO, CATALOG, || shown(&app));
    assert_eq!(text, "TAKEN game");

    let review = PageError::Review(vec![("ID".to_owned(), error)]);
    let text = with_catalog(PSEUDO, CATALOG, || review.shown());
    assert!(text.contains("TAKEN game") && text.contains("ID"), "{text}");
    let days = PageError::Days;
    assert_ne!(with_language(PSEUDO, || days.shown()), days.shown());
}

/// The dialog's sentence is added when it's drawn, in the language it's
/// drawn in, and the worker's error stays core's alone.
#[test]
fn a_removals_failure_is_worded_when_its_shown() {
    use crate::remove_work::RemoveError;
    const CATALOG: &str = "core-trash-remove-running = RUNS { $name }";
    let home = Home::new();
    home.config("game", "kind = 'native'\n");
    let runtime = wineo_core::runtime::Runtime::new(&home.paths, "game");
    let _running = runtime.try_lock().unwrap().unwrap();
    let error = trash::remove(&home.paths, "game", false).unwrap_err();
    let message = CoreMessage::top(&error);
    for error in [
        RemoveError::Failed(message.clone()),
        RemoveError::Unfinished(message),
    ] {
        let text = with_catalog(PSEUDO, CATALOG, || error.shown("game"));
        assert!(text.contains("RUNS game"), "{text}");
        assert!(!text.contains("running"), "{text}");
    }
}

/// An entry that can't be read says why in the language in effect, both
/// halves of it.
#[test]
fn an_unreadable_entry_is_worded_whole() {
    const CATALOG: &str = "core-trash-manifest-missing = NO { $file }
core-trash-keep-unparsed = NOT PARSED";
    let (home, removed) = removed("kept");
    let manifest = home.paths.trash_dir().join(&removed.id);
    fs::remove_file(manifest.join("manifest.toml")).unwrap();
    let snapshot = trash_work::read(&home.paths).unwrap();
    let note = with_catalog(PSEUDO, CATALOG, || {
        crate::trash_page::unreadable_note(&home.paths, &snapshot.unreadable[0])
    });
    assert!(note.contains("NO manifest.toml"), "{note}");
    assert!(note.contains("NOT PARSED"), "{note}");
}

#[test]
fn no_id_is_used_twice() {
    let sets = [CATALOGS, wineo_core::text::CATALOGS, wineo_l10n::SHARED];
    assert_eq!(wineo_l10n::check::distinct(&sets), Vec::<String>::new());
}
