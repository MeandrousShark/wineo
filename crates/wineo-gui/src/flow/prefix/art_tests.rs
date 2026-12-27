//! Import prefix's art: the fetch checkbox, the fetch after the import, and
//! what Working, ArtFailed, and Finished do around it.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::test_script::write_script;
#[cfg(target_os = "linux")]
use wineo_core::desktop;
use wineo_core::environment::Environment;

use super::*;
use crate::flow::artwork::{EntriesError, Fetched};

fn paths(root: &Path) -> Paths {
    let home = root.to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
        .unwrap()
}

fn fake_runner(paths: &Paths) {
    let root = paths.default_runner_root().join("fake-wine").join("bin");
    fs::create_dir_all(&root).unwrap();
    for program in ["wine", "wineserver"] {
        write_script(root.join(program), "#!/bin/sh\nexit 0\n");
    }
}

fn source_prefix(root: &Path) -> PathBuf {
    let prefix = root.join("source-prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    prefix
}

/// What a fake fetcher saw on a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Call {
    name: String,
    title: String,
    /// Whether the environment was registered when the fetch ran.
    registered: bool,
    /// What `busy_with` said about the environment's lock.
    lock: String,
    canceled: bool,
    /// What the flow handed it, which a Retry must not read again.
    identity: Option<EnvironmentIdentity>,
}

pub(super) type Calls = Arc<std::sync::Mutex<Vec<Call>>>;

/// A fetcher that records each call and answers `answer`, or an error once
/// its token is canceled. It writes a file only when it isn't canceled, as
/// the real fetch writes art.
fn fake_fetcher(answer: Result<Vec<String>, FetchError>) -> (Fetcher, Calls) {
    let calls = Calls::default();
    let seen = calls.clone();
    let fetcher: Fetcher = Arc::new(move |paths, name, title, identity, token| {
        let lock = format!(
            "{:?}",
            wineo_core::operation::Locks::new(paths).busy_with(name)
        );
        seen.lock().unwrap().push(Call {
            name: name.to_owned(),
            title: title.to_owned(),
            registered: paths.environment_config(name).exists(),
            lock,
            canceled: token.is_canceled(),
            identity,
        });
        if token.is_canceled() {
            return Fetched::answer(
                Err(FetchError::Other("canceled".to_owned().into())),
                identity,
            );
        }
        fs::create_dir_all(paths.host_data()).unwrap();
        fs::write(paths.host_data().join("fetched.marker"), "").unwrap();
        Fetched::answer(answer.clone(), identity)
    });
    (fetcher, calls)
}

/// A fetch's result as the page gets it, with no identity.
fn parts(art: Result<Vec<String>, FetchError>, entries: Result<(), EntriesError>) -> FetchParts {
    FetchParts {
        art: art.map(|notes| notes.into_iter().map(Into::into).collect()),
        entries,
        identity: None,
    }
}

fn call_count(calls: &Calls) -> usize {
    calls.lock().unwrap().len()
}

/// Runs `task` to its end and returns the events it produced, giving up
/// after two minutes so a stuck worker fails the test instead of hanging. A slow
/// machine can take most of one to give up on a held config lock.
pub(super) fn outputs(task: Task<Event>) -> Vec<Event> {
    use iced::futures::StreamExt;
    let Some(mut stream) = iced_runtime::task::into_stream(task) else {
        return Vec::new();
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut events = Vec::new();
        while let Ok(Some(action)) =
            tokio::time::timeout(Duration::from_secs(120), stream.next()).await
        {
            if let iced_runtime::Action::Output(event) = action {
                events.push(event);
            }
        }
        events
    })
}

/// Feeds `task`'s events back into `page`, and theirs, until nothing is left.
fn drive(page: &mut Page, task: Task<Event>, key_available: bool) {
    let mut pending = vec![task];
    for _ in 0..64 {
        let Some(task) = pending.pop() else {
            return;
        };
        for event in outputs(task) {
            pending.push(page.update_with_key_availability(event, key_available));
        }
    }
    panic!("the page kept starting work");
}

/// A page reviewed and ready to import, with the settings read as if a key
/// were set and Art to fetch had a kind on.
pub(super) fn reviewed(root: &Path) -> (Page, Calls) {
    let paths = paths(root);
    fake_runner(&paths);
    let source = source_prefix(root);
    let mut page = Page::new(paths).0;
    page.source = source.display().to_string();
    page.name = "imported".to_owned();
    page.runner = "fake-wine".to_owned();
    page.fetch_kinds = Some(true);
    page.review = Some(
        inspect_review(
            &page.paths,
            &page.source,
            &page.name,
            &page.runner,
            false,
            "",
            None,
        )
        .unwrap(),
    );
    page.step = Step::Review;
    let (fetcher, calls) = fake_fetcher(Ok(vec!["No logo artwork found".to_owned()]));
    page.fetcher = fetcher;
    (page, calls)
}

/// A page on Working, fetching art for an environment it imported.
fn fetching(root: &Path) -> (Page, Calls, Task<Event>) {
    let (mut page, calls) = reviewed(root);
    page.imported_name = Some("imported".to_owned());
    page.fetch_art = true;
    let task = page.start_fetch();
    (page, calls, task)
}

#[test]
fn the_fetch_runs_after_the_import_and_never_inside_its_worker() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    let task = page.update_with_key_availability(Event::Import, true);
    assert!(page.fetch_art);
    // The import's own work ends without a fetch.
    let events = outputs(task);
    assert_eq!(call_count(&calls), 0);
    let finished = events
        .into_iter()
        .find(|event| matches!(event, Event::ImportFinished(..)))
        .expect("the import finished");
    assert!(page.paths.environment_config("imported").exists());

    let task = page.update_with_key_availability(finished, true);
    assert_eq!(page.step, Step::Working);
    assert!(page.fetching);
    assert_eq!(page.status, "Fetching artwork...");
    assert_eq!(call_count(&calls), 0, "the fetch is its own task");
    drive(&mut page, task, true);

    // The identity the import handed back, the id its entry got.
    let imported = EnvironmentIdentity::peek(&page.paths, "imported");
    assert!(imported.is_some_and(|identity| identity.id().is_some()));
    assert_eq!(
        *calls.lock().unwrap(),
        [Call {
            name: "imported".to_owned(),
            title: "imported".to_owned(),
            registered: true,
            lock: "Ok(None)".to_owned(),
            canceled: false,
            identity: imported,
        }]
    );
    assert_eq!(page.step, Step::Finished);
    assert_eq!(page.notes, ["No logo artwork found"]);
    assert!(page.error.is_none());
}

#[cfg(target_os = "linux")]
/// Puts a desktop entry on disk for `name`, then drops the environment that
/// asked for it, so only a later `desktop::apply` for `name` removes it.
fn stale_entry(paths: &Paths, root: &Path, name: &str) -> PathBuf {
    let exe = root.join("game.sh");
    write_script(&exe, "#!/bin/sh\n");
    Environment::create_native_titled(
        paths,
        &GlobalConfig::default(),
        name,
        Some(&exe.display().to_string()),
        Some("Game"),
        true,
        |_| {},
    )
    .unwrap();
    desktop::apply(paths, name, false).unwrap();
    let entries: Vec<_> = fs::read_dir(paths.applications_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    fs::remove_file(paths.environment_config(name)).unwrap();
    entries[0].clone()
}

#[cfg(target_os = "linux")]
#[test]
fn the_entry_is_refreshed_even_with_the_checkbox_off() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    let stale = stale_entry(&page.paths, root.path(), "imported");
    // The checkbox lives on Details.
    page.step = Step::Details;
    let _ = page.update_with_key_availability(Event::FetchArt(false), true);
    page.step = Step::Review;
    let task = page.update_with_key_availability(Event::Import, true);
    assert!(!page.fetch_art);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished, "{:?}", page.error);
    assert_eq!(call_count(&calls), 0);
    assert!(!stale.exists(), "the worker applied the desktop entry");
}

#[test]
fn skip_back_and_esc_cancel_the_fetch_and_land_on_finished() {
    for how in ["Skip", "Back", "Esc"] {
        let root = tempfile::tempdir().unwrap();
        let (mut page, calls, task) = fetching(root.path());
        assert_eq!(page.step, Step::Working, "{how}");
        assert!(!page.busy(), "{how}: fetching doesn't hold the window");
        let token = page.fetch_token.clone().unwrap();
        let _ = match how {
            "Skip" => page.update_with_key_availability(Event::SkipFetch, true),
            "Back" => page.back(),
            // Esc through the app's key path, which sends the flow Back.
            _ => {
                let mut app = crate::tests::app();
                app.flow = Some(crate::flow::Page::Prefix(Box::new(page)));
                let _ = app.update(crate::Message::Key(
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    iced::keyboard::Modifiers::default(),
                    iced::event::Status::Ignored,
                ));
                let Some(crate::flow::Page::Prefix(open)) = app.flow.take() else {
                    panic!("not on the Import prefix page");
                };
                page = *open;
                Task::none()
            }
        };
        assert!(token.is_canceled(), "{how}");
        assert_eq!(page.status, "Skipping artwork...", "{how}");
        assert_eq!(page.step, Step::Working, "{how}: the worker lands it");
        drive(&mut page, task, true);
        assert_eq!(page.step, Step::Finished, "{how}");
        assert!(page.error.is_none(), "{how}");
        assert_eq!(page.notes, ["Artwork skipped"], "{how}");
        // The fetch saw the token already canceled, so it wrote nothing.
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1, "{how}");
        assert!(calls[0].canceled, "{how}");
        assert!(
            !page.paths.host_data().join("fetched.marker").exists(),
            "{how}: nothing is written after a Skip"
        );
    }
}

#[test]
fn back_does_nothing_on_working_when_nothing_fetches() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.step = Step::Working;
    page.token = Some(Token::new());
    let _ = page.back();
    assert_eq!(page.step, Step::Working);
    assert!(!page.token.as_ref().unwrap().is_canceled());
    assert!(page.busy());
}

#[test]
fn a_late_warning_still_shows_and_a_late_progress_does_not_overwrite_the_fetch() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    // The import's stream carries the generation it started under.
    let generation = page.generation;
    let _task = page.start_fetch();
    assert!(page.fetching);
    let _ = page.update_with_key_availability(
        Event::Warning(
            generation,
            wineo_core::text::Text::plain("a file could not be copied".to_owned()).into(),
        ),
        true,
    );
    assert_eq!(page.warning.as_deref(), Some("a file could not be copied"));
    let _ = page.update_with_key_availability(
        Event::Progress(generation, "Copied 250 files...".into()),
        true,
    );
    assert_eq!(page.status, "Fetching artwork...");

    // Working without a fetch still takes progress.
    page.fetching = false;
    let _ = page.update_with_key_availability(
        Event::Progress(generation, "Copied 500 files...".into()),
        true,
    );
    assert_eq!(page.status, "Copied 500 files...");
}

#[test]
fn the_fetch_searches_the_name_as_typed_for_the_imported_environment() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    page.name = "Hollow Knight".to_owned();
    page.fetch_art = true;
    page.step = Step::Working;
    let generation = page.generation;
    let outcome = ImportOutcome {
        name: "hollow-knight".to_owned(),
        entry_error: None,
        identity: None,
    };
    let task = page.update_with_key_availability(
        Event::ImportFinished(generation, Ok(Box::new(outcome))),
        true,
    );
    drive(&mut page, task, true);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].name, "hollow-knight");
    assert_eq!(calls[0].title, "Hollow Knight");
}

/// Registers a native environment `name` with a desktop target. Creation
/// leaves its entry to whoever reconciles next, so none exists yet.
fn native_environment(paths: &Paths, root: &Path, name: &str) {
    let exe = root.join("game.sh");
    write_script(&exe, "#!/bin/sh\n");
    Environment::create_native_titled(
        paths,
        &GlobalConfig::default(),
        name,
        Some(&exe.display().to_string()),
        Some("Game"),
        true,
        |_| {},
    )
    .unwrap();
}

#[cfg(target_os = "linux")]
fn desktop_entries(paths: &Paths) -> usize {
    fs::read_dir(paths.applications_dir())
        .map(|dir| {
            dir.filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|ext| ext == "desktop")
            })
            .count()
        })
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
#[test]
fn the_entry_is_reapplied_after_a_fetch_but_not_after_a_skip() {
    for skip in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let (mut page, _calls) = reviewed(root.path());
        native_environment(&page.paths, root.path(), "imported");
        assert_eq!(desktop_entries(&page.paths), 0);
        page.imported_name = Some("imported".to_owned());
        page.fetch_art = true;
        let task = page.start_fetch();
        if skip {
            let _ = page.update_with_key_availability(Event::SkipFetch, true);
        }
        drive(&mut page, task, true);
        assert_eq!(page.step, Step::Finished, "skip {skip}");
        assert_eq!(
            desktop_entries(&page.paths),
            usize::from(!skip),
            "skip {skip}"
        );
    }
}

#[test]
fn a_fetch_result_from_an_older_fetch_is_ignored() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls, _task) = fetching(root.path());
    let stale = page.fetch_sequence.wrapping_sub(1);
    let _ = page.update_with_key_availability(
        Event::ArtFetched(stale, parts(Ok(Vec::new()), Ok(()))),
        true,
    );
    assert_eq!(page.step, Step::Working);
    assert!(page.fetching);
}

#[test]
fn a_failed_fetch_lands_on_art_failed_and_retry_fetches_again_through_skip() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.fetch_art = true;
    let (fetcher, _) = fake_fetcher(Err(FetchError::Other("offline".to_owned().into())));
    page.fetcher = fetcher;
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(page.error.as_deref(), Some("offline"));
    assert!(page.fetch_failed);
    assert!(!page.busy());

    // Retry runs the fetch, with Skip, since the checkbox was on.
    let (fetcher, retried) = fake_fetcher(Ok(vec!["No logo artwork found".to_owned()]));
    page.fetcher = fetcher;
    let task = page.update_with_key_availability(Event::RetryArt, true);
    assert!(page.fetching);
    assert_eq!(page.step, Step::Working);
    let _ = page.update_with_key_availability(Event::SkipFetch, true);
    drive(&mut page, task, true);
    assert_eq!(call_count(&retried), 1);
    assert_eq!(page.step, Step::Finished);
    assert_eq!(page.notes, ["Artwork skipped"]);

    // A retry that gets through clears the error and keeps the notes.
    page.step = Step::ArtFailed;
    page.error = Some("offline".to_owned().into());
    let task = page.update_with_key_availability(Event::RetryArt, true);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert!(page.error.is_none());
    assert!(
        page.notes
            .contains(&"No logo artwork found".to_owned().into())
    );
    assert_eq!(call_count(&retried), 2);
}

#[test]
fn the_failed_art_line_says_what_failed() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    assert_eq!(
        page.art_failed_line(),
        "imported was imported, but its desktop entry could not be refreshed."
    );
    page.fetch_failed = true;
    assert_eq!(
        page.art_failed_line(),
        "imported was imported, but fetching its artwork failed."
    );
}

#[test]
fn a_failed_entry_refresh_in_the_worker_lands_on_art_failed_and_retry_fetches_first() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    let _ = page.update_with_key_availability(Event::Import, true);
    assert!(page.fetch_art);
    let generation = page.generation;
    let outcome = ImportOutcome {
        name: "imported".to_owned(),
        entry_error: Some(EntriesError::Failed(
            "no applications folder".to_owned().into(),
        )),
        identity: None,
    };
    let task = page.update_with_key_availability(
        Event::ImportFinished(generation, Ok(Box::new(outcome))),
        true,
    );
    // The entry failed, so the fetch waits for Retry.
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(page.error.as_deref(), Some("no applications folder"));
    assert!(!page.fetch_failed);
    assert!(!page.fetching);
    drive(&mut page, task, true);
    assert_eq!(call_count(&calls), 0);

    let task = page.update_with_key_availability(Event::RetryArt, true);
    assert!(page.fetching, "the checkbox was on, so Retry fetches");
    drive(&mut page, task, true);
    assert_eq!(call_count(&calls), 1);
    assert_eq!(page.step, Step::Finished);
}

#[test]
fn retry_without_the_checkbox_only_reapplies_the_entry() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.fetch_art = false;
    page.step = Step::ArtFailed;
    let task = page.update_with_key_availability(Event::RetryArt, true);
    assert!(!page.fetching);
    assert_eq!(page.step, Step::Working);
    assert!(page.busy());
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert_eq!(call_count(&calls), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn skip_artwork_on_art_failed_reapplies_the_entry_and_says_what_was_skipped() {
    // What failed was the fetch, never ran, or got through and left the entry.
    for (fetch_art, fetch_done, skipped) in [
        (true, false, true),
        (false, false, false),
        (true, true, false),
    ] {
        let case = format!("fetch {fetch_art}, done {fetch_done}");
        let root = tempfile::tempdir().unwrap();
        let (mut page, calls) = reviewed(root.path());
        native_environment(&page.paths, root.path(), "imported");
        page.imported_name = Some("imported".to_owned());
        page.fetch_art = fetch_art;
        page.fetch_done = fetch_done;
        page.error = Some("offline".to_owned().into());
        page.step = Step::ArtFailed;
        let task = page.update_with_key_availability(Event::SkipArt, true);
        assert_eq!(page.status, "Refreshing desktop entries...", "{case}");
        assert!(page.error.is_none(), "{case}: the old failure is cleared");
        drive(&mut page, task, true);
        assert_eq!(page.step, Step::Finished, "{case}");
        assert!(page.error.is_none(), "{case}");
        assert_eq!(call_count(&calls), 0, "{case}: Skip artwork never fetches");
        assert_eq!(desktop_entries(&page.paths), 1, "{case}: the entry is back");
        assert_eq!(
            page.notes.contains(&"Artwork skipped".to_owned().into()),
            skipped,
            "{case}: {:?}",
            page.notes
        );
    }
}

#[test]
fn a_fetch_that_got_through_keeps_its_notes_when_only_the_entry_failed() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.fetch_art = true;
    let _task = page.start_fetch();
    let sequence = page.fetch_sequence;
    let notes = vec!["No logo artwork found".to_owned()];
    let _ = page.update_with_key_availability(
        Event::ArtFetched(
            sequence,
            parts(
                Ok(notes.clone()),
                Err(EntriesError::Failed("no folder".to_owned().into())),
            ),
        ),
        true,
    );
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(page.error.as_deref(), Some("no folder"));
    assert!(!page.fetch_failed, "the fetch didn't fail");
    assert_eq!(page.notes, notes);
    assert_eq!(
        page.art_failed_line(),
        "imported was imported, but its desktop entry could not be refreshed."
    );

    // Retry has only the entry left, so it doesn't download again.
    let task = page.update_with_key_availability(Event::RetryArt, true);
    assert!(!page.fetching);
    assert_eq!(page.status, "Refreshing desktop entries...");
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert_eq!(call_count(&calls), 0);
    assert_eq!(page.notes, notes);
}

#[test]
fn a_failed_fetch_blames_the_fetch_even_when_the_entry_failed_too() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.fetch_art = true;
    let _task = page.start_fetch();
    let sequence = page.fetch_sequence;
    let _ = page.update_with_key_availability(
        Event::ArtFetched(
            sequence,
            parts(
                Err(FetchError::Other("offline".to_owned().into())),
                Err(EntriesError::Failed("no folder".to_owned().into())),
            ),
        ),
        true,
    );
    assert_eq!(page.step, Step::ArtFailed);
    assert!(page.fetch_failed);
    assert!(!page.fetch_done);
    assert_eq!(
        page.error.as_deref(),
        Some("offline; desktop entry: no folder")
    );
}

#[test]
fn a_failed_or_canceled_import_never_fetches() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    let _ = page.update_with_key_availability(Event::Import, true);
    assert!(page.fetch_art);
    let generation = page.generation;
    let task = page.update_with_key_availability(
        Event::ImportFinished(
            generation,
            Err(ImportFailure {
                error: "disk full".into(),
                adopt: false,
            }),
        ),
        true,
    );
    assert_eq!(page.step, Step::Review);
    assert_eq!(page.error.as_deref(), Some("disk full"));
    assert!(!page.fetching);
    drive(&mut page, task, true);
    assert_eq!(call_count(&calls), 0);

    // A real import canceled before it starts copying.
    let (mut page, calls) = reviewed(root.path());
    let task = page.update_with_key_availability(Event::Import, true);
    page.cancel(false);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Review, "{:?}", page.error);
    assert!(page.error.is_some());
    assert!(!page.paths.environment_config("imported").exists());
    assert!(!page.fetching);
    assert_eq!(call_count(&calls), 0);
}

/// The page offers the prefix it kept by what the failure is, and its words
/// change with the language.
#[test]
fn an_import_that_kept_its_prefix_offers_it_in_any_language() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    let config = page.paths.environment_config("imported");
    let held = wineo_core::operation::Locks::new(&page.paths)
        .config(&config)
        .unwrap();
    let events = outputs(page.update_with_key_availability(Event::Import, false));
    drop(held);
    let failure = events
        .into_iter()
        .find_map(|event| match event {
            Event::ImportFinished(_, Err(failure)) => Some(failure),
            _ => None,
        })
        .expect("the config was locked");
    assert!(failure.adopt, "{failure:?}");
    let destination = page.review.as_ref().unwrap().destination.clone();
    assert!(Path::new(&destination).exists());

    let mut finish = |failure| {
        page.step = Step::Working;
        page.recovery_path = None;
        let event = Event::ImportFinished(page.generation, Err(failure));
        let _ = page.update_with_key_availability(event, false);
        page.recovery_path.clone()
    };
    let reworded = ImportFailure {
        error: "in other words".into(),
        ..failure.clone()
    };
    assert_eq!(finish(reworded), Some(destination.clone()));
    // The same words about a prefix that has to be removed first.
    let elsewhere = ImportFailure {
        adopt: false,
        ..failure
    };
    assert_eq!(finish(elsewhere), None);
}

#[test]
fn ctrl_enter_does_nothing_behind_the_discard_prompt() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.step = Step::Details;
    page.review = None;
    let _ = page.update_with_key_availability(Event::Name("imported".to_owned()), true);
    let _ = page.back();
    assert!(page.discard_prompt);
    let mut app = app_with_key(page, true);
    let _ = app.update(crate::Message::Key(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
        iced::keyboard::Modifiers::COMMAND,
        iced::event::Status::Ignored,
    ));
    let page = prefix_page(&app);
    assert!(page.discard_prompt);
    assert_eq!(
        page.step,
        Step::Details,
        "the review didn't start behind it"
    );
}

/// The Finished page's own column, under the page title, as the probe lays
/// it out: the import line, the targets line, the notes, then the buttons.
const FINISHED_BODY: [usize; 5] = [0, 0, 0, 0, 1];

#[test]
fn the_fetch_notes_show_as_lines_on_finished() {
    use crate::layout_probe::click_at;
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.step = Step::Finished;
    let size = iced::Size::new(900.0, 720.0);
    let first_button = |page: &Page, row: usize| {
        let view = page.view_with_key_availability(Palette::DARK, true);
        click_at(view, size, &[&FINISHED_BODY[..], &[row, 0]].concat())
    };
    assert_eq!(first_button(&page, 2), ["OpenSettings"]);
    page.notes = vec![
        "No artwork match for imported".to_owned().into(),
        "No logo artwork found".to_owned().into(),
    ];
    // Each note is a line of its own, so the buttons sit two children later.
    assert_eq!(first_button(&page, 4), ["OpenSettings"]);
}

#[test]
fn choose_artwork_leaves_for_the_art_page_and_never_launches() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.step = Step::Finished;
    let _ = page.update_with_key_availability(Event::ChooseArt, true);
    assert!(matches!(
        page.take_action(),
        Some(crate::flow::Action::Art { name }) if name == "imported"
    ));

    // Only a finished import has something to choose art for.
    page.step = Step::ArtFailed;
    let _ = page.update_with_key_availability(Event::ChooseArt, true);
    assert!(page.take_action().is_none());
}

#[test]
fn finished_buttons_wrap_in_small_dialogs() {
    use crate::layout_probe::{bounds_at, probe};
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    page.imported_name = Some("imported".to_owned());
    page.notes = vec!["No artwork match for imported".to_owned().into()];
    page.step = Step::Finished;
    // The title, the target line, the note, then the buttons in a row.
    let row = |child: usize| [&FINISHED_BODY[..], &[3, child]].concat();
    for (width, height) in [(280.0, 240.0), (400.0, 300.0)] {
        let mut view = page.view_with_key_availability(Palette::DARK, true);
        let probe = probe(&mut view, iced::Size::new(width, height));
        let frame = iced::Rectangle::with_size(iced::Size::new(width, height));
        let spilled = probe.outside(frame);
        assert!(spilled.is_empty(), "{width}x{height}: {spilled:?}");
        let buttons: Vec<_> = (0..3)
            .map(|button| bounds_at(&probe.node, &row(button)))
            .collect();
        // Squeezed onto one line, the labels would wrap inside taller buttons.
        for bounds in &buttons {
            assert!(
                (bounds.height - buttons[0].height).abs() < 0.01,
                "{width}x{height}: {buttons:?}"
            );
        }
        assert!(
            buttons[2].y > buttons[0].y,
            "{width}x{height}: the row wraps, {buttons:?}"
        );
    }
}

#[test]
fn the_checkbox_is_on_by_default_and_toggling_it_is_not_an_edit() {
    let root = tempfile::tempdir().unwrap();
    let mut page = Page::new(paths(root.path())).0;
    // Nothing shows until the settings are read.
    assert_eq!(page.art_offer(true), ArtOffer::Unknown);
    page.fetch_kinds = Some(true);
    assert_eq!(page.art_offer(true), ArtOffer::Fetch(true));
    let _ = page.update_with_key_availability(Event::FetchArt(false), true);
    assert_eq!(page.art_offer(true), ArtOffer::Fetch(false));
    let _ = page.update_with_key_availability(Event::FetchArt(true), true);
    assert_eq!(page.art_offer(true), ArtOffer::Fetch(true));
    assert!(!page.dirty);
    // Back asks about nothing, so it leaves for the Add choices.
    let _ = page.back();
    assert!(!page.discard_prompt);
    assert!(matches!(
        page.take_action(),
        Some(crate::flow::Action::Choose)
    ));
}

#[test]
fn no_key_or_no_kinds_shows_a_note_and_never_fetches() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, calls) = reviewed(root.path());
    assert_eq!(page.art_offer(false), ArtOffer::NoKey);
    page.fetch_kinds = Some(false);
    assert_eq!(page.art_offer(true), ArtOffer::Off);
    for key in [false, true] {
        let mut page = reviewed(root.path()).0;
        page.fetch_kinds = Some(false);
        page.step = Step::Review;
        let _ = page.update_with_key_availability(Event::Import, key);
        assert!(!page.fetch_art, "key {key}");
    }
    assert_eq!(call_count(&calls), 0);
}

#[test]
fn a_key_that_vanishes_before_import_turns_the_fetch_off() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    assert_eq!(page.art_offer(true), ArtOffer::Fetch(true));
    let _ = page.update_with_key_availability(Event::Import, false);
    assert!(!page.fetch_art);
}

/// The app with a SteamGridDB key, on the Import prefix page that `page` is.
fn app_with_key(page: Page, key: bool) -> crate::App {
    let mut app = crate::tests::app();
    let _ = app.update(crate::Message::SteamGridDbKeyPresenceLoaded(1, key));
    assert_eq!(app.steamgriddb_available, key);
    app.flow = Some(crate::flow::Page::Prefix(Box::new(page)));
    app
}

fn prefix_page(app: &crate::App) -> &Page {
    match &app.flow {
        Some(crate::flow::Page::Prefix(page)) => page,
        _ => panic!("not on the Import prefix page"),
    }
}

#[test]
fn ctrl_enter_on_review_keeps_the_fetch_the_checkbox_shows() {
    for key in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let (page, _) = reviewed(root.path());
        let mut app = app_with_key(page, key);
        // The import's task comes back unrun.
        let _ = app.update(crate::Message::Key(
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
            iced::keyboard::Modifiers::COMMAND,
            iced::event::Status::Ignored,
        ));
        let page = prefix_page(&app);
        assert_eq!(page.step, Step::Working, "key {key}");
        assert_eq!(
            page.fetch_art, key,
            "Import kept the checkbox as it showed with key {key}"
        );
    }
}

#[test]
fn closing_while_fetching_asks_nothing_and_cancels_the_fetch() {
    let root = tempfile::tempdir().unwrap();
    // The fetch's task is dropped unrun; only its token matters here.
    let (page, _calls, _task) = fetching(root.path());
    let token = page.fetch_token.clone().unwrap();
    let mut app = app_with_key(page, true);
    assert!(!app.management_busy(), "fetching blocks nothing");
    assert!(!app.foreground_busy());
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(!app.close_prompt);
    assert!(app.exiting);
    assert!(token.is_canceled());
}

#[test]
fn a_close_that_waits_still_cancels_the_fetch() {
    let root = tempfile::tempdir().unwrap();
    let (page, _calls, _task) = fetching(root.path());
    let token = page.fetch_token.clone().unwrap();
    let mut app = app_with_key(page, true);
    // The flow covers the library, so the write started before it opened.
    let flow = app.flow.take();
    let _ = app.update(crate::Message::Sort(
        crate::sort_control::Event::FlipDirection,
    ));
    app.flow = flow;
    assert!(app.library_writes_pending());
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.closing && app.close_quietly && !app.exiting);
    assert!(token.is_canceled());
}

#[test]
fn the_discard_prompt_no_longer_mentions_artwork() {
    use crate::layout_probe::probe;
    let body = crate::language::tr!("flow-prefix-discard-body");
    assert!(!body.contains("artwork"), "{body}");
    let root = tempfile::tempdir().unwrap();
    let mut page = Page::new(paths(root.path())).0;
    let _ = page.update_with_key_availability(Event::Name("draft".to_owned()), true);
    let _ = page.back();
    assert!(page.discard_prompt);
    // The prompt still fits the smallest dialog.
    let size = iced::Size::new(280.0, 240.0);
    let mut view = page.view_with_key_availability(Palette::DARK, true);
    let probe = probe(&mut view, size);
    assert!(probe.outside(iced::Rectangle::with_size(size)).is_empty());
}

#[test]
fn details_with_the_checkbox_or_its_note_fit_narrow_and_wide_dialogs() {
    use crate::layout_probe::probe;
    let root = tempfile::tempdir().unwrap();
    let mut page = Page::new(paths(root.path())).0;
    for (label, kinds, key) in [
        ("checkbox", true, true),
        ("no key", true, false),
        ("no kinds", false, true),
    ] {
        page.fetch_kinds = Some(kinds);
        for (width, height) in [(280.0, 240.0), (400.0, 300.0), (900.0, 720.0)] {
            let inset = iced::Rectangle::new(
                iced::Point::new(24.0, 24.0),
                iced::Size::new(width - 48.0, height - 48.0),
            );
            let mut view = page.view_with_key_availability(Palette::DARK, key);
            let probe = probe(&mut view, iced::Size::new(width, height));
            let spilled = probe.outside(inset);
            assert!(
                spilled.is_empty(),
                "{label} at {width}x{height}: {spilled:?}"
            );
        }
    }
}

/// What the page shows.
fn shown(page: &Page) -> Vec<String> {
    crate::layout_probe::texts(
        page.view_with_key_availability(Palette::DARK, true),
        iced::Size::new(900.0, 1200.0),
    )
}

/// A page whose import of `hades`, with a desktop target and the id its
/// entry got, is about to fetch over canned answers that run `hook` on
/// requests to `at`.
fn hades(root: &Path, at: &'static str, hook: impl Fn(&Paths) + Send + Sync + 'static) -> Page {
    let (mut page, _) = reviewed(root);
    native_environment(&page.paths, root, "hades");
    page.name = "Hades".to_owned();
    page.imported_name = Some("hades".to_owned());
    page.identity = Some(EnvironmentIdentity::acquire_existing(&page.paths, "hades").unwrap());
    page.fetch_art = true;
    let paths = page.paths.clone();
    page.fetcher = crate::flow::artwork::canned::canned_hades()
        .on(at, move || hook(&paths))
        .fetcher();
    page
}

#[cfg(target_os = "linux")]
#[test]
fn a_replacement_during_the_fetch_offers_only_skip_and_skip_leaves_its_entries_alone() {
    let root = tempfile::tempdir().unwrap();
    let mut page = hades(root.path(), "/search/", |paths| {
        wineo_core::test_support::replace_environment(paths, "hades").unwrap()
    });
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(
        page.error.as_deref(),
        Some(
            crate::flow::artwork::changed_message("hades", true, crate::flow::artwork::NOT_STORED)
                .as_str()
        )
    );
    assert!(!page.paths.art_dir("hades").join("icon.png").exists());
    let texts = shown(&page);
    assert!(!texts.contains(&"Retry artwork".to_owned()), "{texts:?}");
    assert!(texts.contains(&"Skip artwork".to_owned()), "{texts:?}");
    let task = page.update_with_key_availability(Event::RetryArt, true);
    assert!(iced_runtime::task::into_stream(task).is_none());
    assert_eq!(page.step, Step::ArtFailed);

    // The replacement has a desktop target too, which a refresh would
    // write an entry for.
    assert_eq!(desktop_entries(&page.paths), 0);
    let task = page.update_with_key_availability(Event::SkipArt, true);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert!(page.error.is_none());
    assert_eq!(page.notes, ["Artwork skipped"]);
    assert_eq!(desktop_entries(&page.paths), 0);
}

#[test]
fn a_library_that_cant_be_read_says_so_and_offers_retry() {
    let root = tempfile::tempdir().unwrap();
    let mut page = hades(root.path(), "/search/", |paths| {
        fs::write(paths.library_file(), "[broken\n").unwrap()
    });
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(
        page.error.as_deref(),
        Some("library.toml can't be read. Artwork for `hades` wasn't stored.")
    );
    let texts = shown(&page);
    assert!(texts.contains(&"Retry artwork".to_owned()), "{texts:?}");
    // No icon was stored, so the entries go unmentioned.
    #[cfg(target_os = "linux")]
    assert_eq!(desktop_entries(&page.paths), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn entries_skipped_after_an_icon_was_stored_are_said_with_the_artwork() {
    let root = tempfile::tempdir().unwrap();
    // The icon comes first, then the library breaks for the other kinds.
    let mut page = hades(root.path(), "/grids/", |paths| {
        fs::write(paths.library_file(), "[broken\n").unwrap()
    });
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert!(page.paths.art_dir("hades").join("icon.png").exists());
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(
        page.error.as_deref(),
        Some(
            "library.toml can't be read. Artwork for `hades` wasn't stored.\n\
             library.toml can't be read. The desktop entries for `hades` weren't updated."
        )
    );
    assert!(page.fetch_failed);
    assert!(shown(&page).contains(&"Retry artwork".to_owned()));
    assert_eq!(desktop_entries(&page.paths), 0);
}

#[test]
fn retry_reuses_the_identity_the_import_handed_over() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    native_environment(&page.paths, root.path(), "imported");
    let identity = EnvironmentIdentity::acquire_existing(&page.paths, "imported").unwrap();
    page.imported_name = Some("imported".to_owned());
    page.identity = Some(identity);
    page.fetch_art = true;
    let (fetcher, calls) = fake_fetcher(Err(FetchError::Other("offline".to_owned().into())));
    page.fetcher = fetcher;
    let task = page.start_fetch();
    drive(&mut page, task, true);
    let task = page.update_with_key_availability(Event::RetryArt, true);
    drive(&mut page, task, true);
    // Replaced before the next try, so a Retry that read again would get
    // another; with the one it holds, the failure is now "changed".
    wineo_core::test_support::replace_environment(&page.paths, "imported").unwrap();
    let task = page.update_with_key_availability(Event::RetryArt, true);
    drive(&mut page, task, true);
    assert!(page.fetch_changed);
    let seen: Vec<_> = calls
        .lock()
        .unwrap()
        .iter()
        .map(|call| call.identity)
        .collect();
    assert_eq!(seen, [Some(identity); 3]);
}

#[test]
fn a_change_on_the_fingerprint_fallback_offers_only_skip() {
    let root = tempfile::tempdir().unwrap();
    let mut page = hades(root.path(), "/search/", |paths| {
        wineo_core::test_support::replace_environment(paths, "hades").unwrap()
    });
    // As an import whose stamp failed hands it over.
    fs::remove_file(page.paths.library_file()).unwrap();
    page.identity = EnvironmentIdentity::peek(&page.paths, "hades");
    assert_eq!(page.identity.unwrap().id(), None);
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(
        page.error.as_deref(),
        Some("`hades` changed. Artwork wasn't stored.")
    );
    let texts = shown(&page);
    assert!(!texts.contains(&"Retry artwork".to_owned()), "{texts:?}");
}

/// A fetcher that gets through with an icon and then breaks the library,
/// so the desktop entries can't be told apart from a replacement's.
#[cfg(target_os = "linux")]
fn icon_then_broken_library() -> Fetcher {
    Arc::new(|paths, _, _, identity, _| {
        fs::write(paths.library_file(), "[broken\n").unwrap();
        Fetched {
            art: Ok(Vec::new()),
            identity,
            icon: true,
        }
    })
}

#[cfg(target_os = "linux")]
#[test]
fn entries_left_for_an_unreadable_library_retry_guarded_and_skip_leaves_them() {
    let root = tempfile::tempdir().unwrap();
    let mut page = hades(root.path(), "/none/", |_| {});
    page.fetcher = icon_then_broken_library();
    let sentence = "library.toml can't be read. The desktop entries for `hades` weren't updated.";
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(page.error.as_deref(), Some(sentence));
    assert!(shown(&page).contains(&"Retry artwork".to_owned()));
    assert_eq!(desktop_entries(&page.paths), 0);

    // Retry refreshes through the same check, which still can't tell.
    let task = page.update_with_key_availability(Event::RetryArt, true);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    assert_eq!(page.error.as_deref(), Some(sentence));
    assert_eq!(desktop_entries(&page.paths), 0);

    // Skip finishes without touching them.
    let task = page.update_with_key_availability(Event::SkipArt, true);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert!(page.error.is_none());
    assert_eq!(desktop_entries(&page.paths), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_retry_after_the_library_is_fixed_refreshes_the_entries() {
    let root = tempfile::tempdir().unwrap();
    let mut page = hades(root.path(), "/none/", |_| {});
    let good = fs::read(page.paths.library_file()).unwrap();
    page.fetcher = icon_then_broken_library();
    let task = page.start_fetch();
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::ArtFailed);
    fs::write(page.paths.library_file(), good).unwrap();
    let task = page.update_with_key_availability(Event::RetryArt, true);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert_eq!(desktop_entries(&page.paths), 1);
}

#[cfg(target_os = "linux")]
#[test]
fn skip_after_another_failure_leaves_a_replacements_entries_alone() {
    let root = tempfile::tempdir().unwrap();
    let mut page = hades(root.path(), "/none/", |_| {});
    page.fetch_art = false;
    page.error = Some("offline".to_owned().into());
    page.step = Step::ArtFailed;
    wineo_core::test_support::replace_environment(&page.paths, "hades").unwrap();
    let task = page.update_with_key_availability(Event::SkipArt, true);
    drive(&mut page, task, true);
    assert_eq!(page.step, Step::Finished);
    assert!(page.error.is_none());
    assert_eq!(desktop_entries(&page.paths), 0);
}

#[test]
fn an_import_with_no_identity_keeps_its_first_fetchs_for_retry() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _) = reviewed(root.path());
    native_environment(&page.paths, root.path(), "imported");
    let taken = EnvironmentIdentity::acquire_existing(&page.paths, "imported").unwrap();
    page.imported_name = Some("imported".to_owned());
    page.identity = None;
    page.fetch_art = true;
    let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
    page.fetcher = Arc::new({
        let calls = calls.clone();
        move |_, _, _, identity, _| {
            calls.lock().unwrap().push(identity);
            Fetched::answer(
                Err(FetchError::Other("offline".to_owned().into())),
                identity.or(Some(taken)),
            )
        }
    });
    let task = page.start_fetch();
    drive(&mut page, task, true);
    let task = page.update_with_key_availability(Event::RetryArt, true);
    drive(&mut page, task, true);
    assert_eq!(*calls.lock().unwrap(), [None, Some(taken)]);
}

/// Under the pseudo-locale every step of Import prefix shows only catalog
/// text, besides names, paths, runners, and outside text: Details with
/// its prompt, the review with its dependencies, the work, art that
/// failed, and the end.
#[test]
fn every_step_of_import_prefix_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    use crate::language::{Saying, tr};
    wineo_l10n::with_language("en-x-pseudo", || {
        let root = tempfile::tempdir().unwrap();
        let (mut page, _calls) = reviewed(root.path());
        page.fetcher = Arc::new(|_, _, _, identity, _| Fetched {
            art: Ok(vec![Saying::said(|| {
                tr!(
                    "flow-artwork-none-found-for",
                    kind = "logo",
                    game = "imported"
                )
            })]),
            ..Fetched::answer(Ok(Vec::new()), identity)
        });
        let shown_root = root.path().display().to_string();
        let data = [
            shown_root.as_str(),
            "imported",
            "fake-wine",
            "win64",
            // The kind of the runner, behind its name.
            "(Wine)",
            "/games/0",
            "/prefix/0",
            "/games/1",
            "/prefix/1",
            "ystrad",
        ];
        let mut sweep = Sweep::default();
        let size = iced::Size::new(900.0, 2000.0);
        let look = |sweep: &mut Sweep, place: &str, page: &Page| {
            sweep.look(
                place,
                page.view_with_key_availability(Palette::DARK, true),
                size,
                &data,
            );
        };
        look(&mut sweep, "the review", &page);
        let dependency = |name: &str| wineo_core::import::ExternalDependency {
            source: PathBuf::from(format!("/games/{name}")),
            target: PathBuf::from(format!("/prefix/{name}")),
        };
        page.review
            .as_mut()
            .unwrap()
            .inspection
            .external_dependencies = vec![dependency("0"), dependency("1")];
        page.show_dependencies = true;
        look(&mut sweep, "the review with its dependencies", &page);
        page.step = Step::Details;
        for game in [true, false] {
            page.game = game;
            look(&mut sweep, &format!("details, game {game}"), &page);
        }
        page.discard_prompt = true;
        look(&mut sweep, "the discard prompt", &page);
        page.discard_prompt = false;
        page.step = Step::Review;
        page.review
            .as_mut()
            .unwrap()
            .inspection
            .external_dependencies
            .clear();
        let task = page.update_with_key_availability(Event::Import, true);
        look(&mut sweep, "importing", &page);
        drive(&mut page, task, true);
        assert_eq!(page.step, Step::Finished, "{:?}", page.error);
        look(&mut sweep, "finished", &page);
        page.step = Step::ArtFailed;
        page.error = Some(crate::language::sweep::core_failure().into());
        look(&mut sweep, "art that failed", &page);
        sweep.done();
    });
}
