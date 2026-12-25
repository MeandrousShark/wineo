use iced::Task;
use wineo_core::cancel::Token;
use wineo_core::paths::Paths;
use wineo_core::text::{Message as CoreMessage, Text};
use wineo_core::trash::{self, Phase, PruneReview};
use wineo_core::validate::{self, Fix, Note};

use crate::Message;
use crate::task;
use crate::trash_page::{Event, Outcome, Selection, Snapshot};

pub(crate) fn read(paths: &Paths) -> Result<Snapshot, CoreMessage> {
    let trash::Survey {
        mut entries,
        unreadable,
    } = trash::survey(paths).map_err(|error| CoreMessage::of(&error).contracted(paths))?;
    let mut pending =
        trash::pending_entries(paths).map_err(|error| CoreMessage::of(&error).contracted(paths))?;
    entries.sort_by(|a, b| {
        b.removed_at
            .parse::<jiff::Timestamp>()
            .ok()
            .cmp(&a.removed_at.parse::<jiff::Timestamp>().ok())
            .then_with(|| b.id.cmp(&a.id))
    });
    // Legacy interrupted entries can lack a host marker but still need recovery.
    for entry in &entries {
        if entry.phase != Phase::Trashed && !pending.iter().any(|item| item.id == entry.id) {
            pending.push(trash::PendingEntry {
                id: entry.id.clone(),
                name: entry.name.clone(),
                finished: false,
            });
        }
    }
    Ok(Snapshot {
        entries,
        unreadable,
        pending,
    })
}

pub(crate) fn load(generation: u64, paths: Paths) -> Task<Message> {
    work(
        move || read(&paths),
        move |result| Event::Loaded(generation, result),
    )
}

pub(crate) fn review(generation: u64, paths: Paths, selection: Selection) -> Task<Message> {
    work(
        move || review_selection(&paths, &selection),
        move |result| Event::Reviewed(generation, result),
    )
}

pub(crate) fn review_selection(
    paths: &Paths,
    selection: &Selection,
) -> Result<PruneReview, CoreMessage> {
    let selector = match selection {
        Selection::Id(id) => trash::Selector::Id(id),
        Selection::OlderThan(days) => trash::Selector::OlderThan(*days),
        Selection::All => trash::Selector::All,
    };
    trash::review_prune(paths, selector).map_err(|error| CoreMessage::of(&error).contracted(paths))
}

pub(crate) fn restore(generation: u64, paths: Paths, id: String) -> Task<Message> {
    work(
        move || restore_entry(&paths, &id),
        move |result| Event::Restored(generation, result),
    )
}

/// A restore for both app paths. Core can put a warning as the outermost
/// context of a failure, so the whole chain is kept or the toast would show
/// the warning and hide why the restore failed. Notes and errors alike are
/// contracted, since only the CLI prints full home paths.
pub(crate) fn restore_entry(paths: &Paths, id: &str) -> Result<Vec<CoreMessage>, CoreMessage> {
    trash::restore(paths, id)
        .map(|notes| {
            notes
                .into_iter()
                .map(|note| note.contracted(paths))
                .collect()
        })
        .map_err(|error| CoreMessage::of(&error).contracted(paths))
}

pub(crate) fn recover(generation: u64, paths: Paths, id: String) -> Task<Message> {
    work(
        move || recover_entry(&paths, id),
        move |result| Event::Recovered(generation, result),
    )
}

/// What recovery kept in the trash instead of returning, for the page to show.
pub(crate) fn recover_entry(paths: &Paths, id: String) -> Result<Vec<CoreMessage>, CoreMessage> {
    validate::apply(
        paths,
        &Fix::RecoverTrash { id },
        &Token::new(),
        wineo_core::winetricks::EnsureOutput::Stderr,
        |_| {},
        |_, _| anyhow::bail!("trash recovery does not download components"),
    )
    .map(|notes| {
        notes
            .into_iter()
            .map(|note| match note {
                Note::Warning(warning) => warning,
                note @ Note::LibraryRepaired(_) => Text::plain(note.to_string()).into(),
            })
            .map(|note| note.contracted(paths))
            .collect()
    })
    .map_err(|error| CoreMessage::of(&error).contracted(paths))
}

pub(crate) fn prune(generation: u64, paths: Paths, review: PruneReview) -> Task<Message> {
    work(
        move || Ok(prune_selection(&paths, &review)),
        move |result| Event::Pruned(generation, result),
    )
}

pub(crate) fn prune_selection(paths: &Paths, review: &PruneReview) -> Vec<Outcome> {
    trash::prune_reviewed(paths, review)
        .into_iter()
        .zip(
            review
                .entries
                .iter()
                .map(|entry| entry.name.as_str())
                .chain(review.unreadable.iter().map(|entry| entry.scope())),
        )
        .map(|((id, result), name)| Outcome {
            name: name.to_owned(),
            id,
            result: result.map_err(|error| CoreMessage::of(&error).contracted(paths)),
        })
        .collect()
}

fn work<T: Send + 'static>(
    run: impl FnOnce() -> Result<T, CoreMessage> + Send + 'static,
    done: impl Fn(Result<T, CoreMessage>) -> Event + Send + 'static,
) -> Task<Message> {
    task::blocking_or(run, task::unfinished, move |result| {
        Message::Trash(done(result))
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::sync::Arc;

    use wineo_core::library;

    use super::*;

    fn removed_over_a_stray() -> (tempfile::TempDir, Paths, trash::Entry) {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths = Paths::from_lookup(move |key| {
            (key == "HOME").then(|| OsString::from(home.as_os_str()))
        })
        .unwrap();
        fs::create_dir_all(paths.environments_dir()).unwrap();
        fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
        let notes = |text: &str| library::Entry {
            notes: Some(Arc::from(text)),
            ..library::Entry::default()
        };
        library::put(&paths, "game", Some(&notes("saved"))).unwrap();
        let entry = trash::remove(&paths, "game", false).unwrap();
        library::put(&paths, "game", Some(&notes("stray"))).unwrap();
        (root, paths, entry)
    }

    #[test]
    fn a_restore_note_names_the_notes_file_under_the_tilde() {
        let (root, paths, entry) = removed_over_a_stray();

        let notes = restore_entry(&paths, &entry.id).unwrap();
        let notes: Vec<String> = notes.iter().map(ToString::to_string).collect();
        let state = crate::wineo_dirs::home_state_dir(std::path::Path::new("~"));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(
            notes[0].contains(&format!("saved in {}/", state.display())),
            "{notes:?}"
        );
        assert!(
            !notes[0].contains(root.path().to_str().unwrap()),
            "{notes:?}"
        );
    }

    #[test]
    fn a_restore_failing_under_a_warning_gives_both_in_the_error() {
        let (_root, paths, entry) = removed_over_a_stray();

        // The failpoint is per thread, so this can't go through the worker.
        trash::set_trash_failpoint(Some("marker.before_finish"));
        let result = restore_entry(&paths, &entry.id);
        trash::set_trash_failpoint(None);
        let error = result.unwrap_err().to_string();
        assert!(error.contains("had notes from an environment"), "{error}");
        assert!(error.contains("injected trash interruption"), "{error}");
        let state = crate::wineo_dirs::home_state_dir(std::path::Path::new("~"));
        assert!(error.contains(&format!("{}/", state.display())), "{error}");
    }
}
