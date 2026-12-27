use super::*;
#[cfg(target_os = "linux")]
use crate::test_script::write_script;
use crate::{removal, sidebar};
use iced::event::Status;
use iced::keyboard::{Key, Modifiers, key::Named};
use std::fs;
use std::os::unix::fs::MetadataExt;
use wineo_core::paths::Paths;
use wineo_core::text::Text;
use wineo_core::trash;

fn fixture() -> (crate::test_script::TempRoot, App) {
    let root = crate::test_script::tempdir();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    let mut app = App::boot(paths).0;
    app.refreshing = false;
    app.trash_refreshing = false;
    (root, app)
}

fn native(paths: &Paths, name: &str) {
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, "schema_version = 1\nkind = 'native'\n").unwrap();
}

fn wine(paths: &Paths, name: &str) -> std::path::PathBuf {
    let prefix = paths.default_prefix_root().join(name);
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        config,
        format!(
            "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
            prefix.display()
        ),
    )
    .unwrap();
    prefix
}

fn remove(app: &App, name: &str) -> trash::Entry {
    trash::remove(&app.paths, name, false).unwrap()
}

fn open_trash(app: &mut App) {
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    load_current(app);
}

fn load_current(app: &mut App) {
    let result = trash_work::read(&app.paths);
    let _ = app.update(Message::Trash(Event::Loaded(app.trash_generation, result)));
}

fn send(app: &mut App, event: Event) {
    let _ = app.update(Message::Trash(event));
}

fn set_removed_at(paths: &Paths, id: &str, at: &str) {
    let file = paths.trash_dir().join(id).join("manifest.toml");
    let manifest = fs::read_to_string(&file).unwrap();
    let rewritten = manifest
        .lines()
        .map(|line| {
            if line.starts_with("removed_at = ") {
                format!("removed_at = {at:?}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(file, rewritten).unwrap();
}

/// An app whose trash is on another filesystem than its config, so removals
/// copy the config, on Linux. None when no second filesystem is available,
/// like core's own copy tests. A Mac's two folders are always on one, so
/// there removals rename it.
pub(crate) fn pending_fixture() -> Option<(tempfile::TempDir, tempfile::TempDir, App)> {
    // Copy failpoints require config and trash metadata on different filesystems.
    let root = tempfile::tempdir().unwrap();
    let config = if cfg!(target_os = "macos") {
        Some(tempfile::tempdir().unwrap())
    } else {
        tempfile::tempdir_in("/dev/shm").ok().filter(|config| {
            fs::metadata(root.path()).unwrap().dev() != fs::metadata(config.path()).unwrap().dev()
        })
    };
    let Some(config) = config else {
        eprintln!("skipping: pending fixtures need /dev/shm on a separate filesystem");
        return None;
    };
    let home = root.path().to_owned();
    let config_home = config.path().to_owned();
    let paths = Paths::from_lookup(move |key| match key {
        "HOME" => Some(home.as_os_str().to_owned()),
        "XDG_CONFIG_HOME" => Some(config_home.as_os_str().to_owned()),
        _ => None,
    })
    .unwrap();
    let mut app = App::boot(paths).0;
    app.refreshing = false;
    app.trash_refreshing = false;
    Some((root, config, app))
}

pub(crate) fn interrupted_remove(paths: &Paths, name: &str) -> trash::Entry {
    let renames = cfg!(target_os = "macos");
    trash::set_trash_failpoint(Some(if renames {
        "out.after_rename"
    } else {
        "out.after_publish"
    }));
    let result = trash::remove(paths, name, false);
    trash::set_trash_failpoint(None);
    assert!(result.unwrap_err().to_string().contains("injected"));
    let pending = trash::pending_entries(paths).unwrap();
    let entry = pending.iter().find(|entry| entry.name == name).unwrap();
    // Leave only the retained copy so recovery must restore it and detect collisions.
    if !renames {
        fs::remove_file(paths.environment_config(name)).unwrap();
    }
    assert!(!paths.environment_config(name).exists());
    let entry = trash::inspect(paths, &entry.id).unwrap();
    assert_eq!(entry.phase, Phase::Removing);
    entry
}

pub(crate) fn interrupted_restore(paths: &Paths, id: &str) {
    trash::set_trash_failpoint(Some(if cfg!(target_os = "macos") {
        "gog.before_reclaim"
    } else {
        "return.after_identity_write"
    }));
    let result = trash::restore(paths, id);
    trash::set_trash_failpoint(None);
    assert!(result.unwrap_err().to_string().contains("injected"));
    assert_eq!(trash::inspect(paths, id).unwrap().phase, Phase::Restoring);
}

fn review(app: &mut App, selection: Selection) -> trash::PruneReview {
    send(app, Event::Review(selection.clone()));
    assert!(app.trash_page.reviewing);
    let result = trash_work::review_selection(&app.paths, &selection);
    let generation = app.trash_page.review_generation;
    send(app, Event::Reviewed(generation, result.clone()));
    result.unwrap()
}

fn start_restore(app: &mut App, entry: &trash::Entry) -> u64 {
    send(app, Event::Restore(entry.id.clone()));
    assert!(matches!(
        app.change,
        Some(removal::Change::Trash(Change::Restore { .. }))
    ));
    app.change_generation
}

fn finish_restore(app: &mut App, generation: u64, id: &str) -> Result<(), CoreMessage> {
    let result = trash::restore(&app.paths, id)
        .map_err(|error| CoreMessage::of(&error).contracted(&app.paths));
    send(app, Event::Restored(generation, result.clone()));
    result.map(|_| ())
}

#[test]
fn list_is_newest_first_and_uses_the_cli_relative_age_label() {
    let (_root, mut app) = fixture();
    native(&app.paths, "older");
    let older = remove(&app, "older");
    native(&app.paths, "newer");
    let newer = remove(&app, "newer");
    set_removed_at(&app.paths, &older.id, "2000-01-01T00:00:00Z");
    set_removed_at(&app.paths, &newer.id, "2020-01-01T00:00:00Z");

    open_trash(&mut app);
    let snapshot = app.trash_page.snapshot().unwrap();
    assert_eq!(snapshot.entries[0].id, newer.id);
    assert_eq!(snapshot.entries[1].id, older.id);
    let now = jiff::Timestamp::now();
    let age = wineo_core::time::relative(now, "2020-01-01T00:00:00Z".parse().unwrap());
    let label = entry_label(&snapshot.entries[0], now);
    assert_eq!(label, format!("newer   removed {age}"));
    assert!(entry_label(&snapshot.entries[1], now).contains("older   removed"));
}

#[test]
fn restore_success_and_collisions_are_reported_on_the_row() {
    let (_root, mut app) = fixture();
    native(&app.paths, "restored");
    let restored = remove(&app, "restored");
    native(&app.paths, "collision");
    let collision = remove(&app, "collision");
    open_trash(&mut app);

    let generation = start_restore(&mut app, &restored);
    assert_eq!(finish_restore(&mut app, generation, &restored.id), Ok(()));
    assert!(app.change.is_none());
    assert!(
        app.trash_page
            .notice
            .as_deref()
            .unwrap()
            .contains("restored")
    );
    load_current(&mut app);
    assert!(
        !app.trash_page
            .snapshot()
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.id == restored.id)
    );

    native(&app.paths, "collision");
    let generation = start_restore(&mut app, &collision);
    let error = finish_restore(&mut app, generation, &collision.id).unwrap_err();
    assert!(
        error.to_string().contains("already exists") || error.to_string().contains("collision")
    );
    assert_eq!(app.trash_page.row_errors.get(&collision.id), Some(&error));
}

#[test]
fn restore_refuses_a_replaced_prefix_and_plain_remove_notes_what_stays() {
    let (_root, mut app) = fixture();
    let prefix = wine(&app.paths, "wine-game");
    let entry = remove(&app, "wine-game");
    assert_eq!(entry.prefix_left.as_deref(), Some(prefix.as_path()));
    let note = prefix_note(&app.paths, &entry).unwrap();
    assert!(note.contains("wine-game's prefix at"));
    assert!(note.ends_with("stays where it is."));
    assert!(note.contains(&app.paths.contract_text(&prefix.display().to_string())));
    assert!(hover_label(&app.paths, &entry).contains(&entry.id));
    assert!(hover_label(&app.paths, &entry).contains("Prefix left in place:"));

    fs::remove_dir_all(&prefix).unwrap();
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "replacement\n").unwrap();
    open_trash(&mut app);
    let generation = start_restore(&mut app, &entry);
    let error = finish_restore(&mut app, generation, &entry.id).unwrap_err();
    assert!(error.to_string().contains("changed") || error.to_string().contains("identity"));
    assert_eq!(app.trash_page.row_errors.get(&entry.id), Some(&error));
}

#[test]
fn missing_prefix_is_not_described_as_left_in_place_or_included() {
    let (_root, app) = fixture();
    for include_prefix in [false, true] {
        let name = if include_prefix { "included" } else { "plain" };
        let prefix = wine(&app.paths, name);
        fs::remove_dir_all(prefix).unwrap();
        let entry = trash::remove(&app.paths, name, include_prefix).unwrap();
        assert_eq!(entry.prefix_present, Some(false));
        if !include_prefix {
            assert!(entry.prefix_left.is_some());
        }
        assert!(prefix_note(&app.paths, &entry).is_none());
        assert!(!hover_label(&app.paths, &entry).contains("Prefix left in place:"));
        assert!(!entry_label(&entry, jiff::Timestamp::now()).contains("prefix included"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn restore_partial_success_stays_visible_after_the_entry_is_removed() {
    let (root, mut app) = fixture();
    let exe = root.path().join("game.sh");
    write_script(&exe, "#!/bin/sh\nexit 0\n");
    let config = app.paths.environment_config("desktop-game");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        format!(
            "kind = 'native'\n[targets.game]\nexe = '{}'\ndesktop = true\n",
            exe.display()
        ),
    )
    .unwrap();
    let entry = remove(&app, "desktop-game");
    let shortcut = app
        .paths
        .applications_dir()
        .join("wineo-desktop-game-game.desktop");
    fs::create_dir_all(shortcut.parent().unwrap()).unwrap();
    fs::write(&shortcut, "unrelated shortcut").unwrap();
    open_trash(&mut app);

    let generation = start_restore(&mut app, &entry);
    let error = finish_restore(&mut app, generation, &entry.id).unwrap_err();
    assert!(error.to_string().contains("was not overwritten"));
    assert_eq!(app.trash_page.row_errors.get(&entry.id), Some(&error));
    assert!(app.paths.environment_config("desktop-game").exists());
    assert!(trash::list(&app.paths).unwrap().is_empty());

    load_current(&mut app);
    assert!(app.trash_page.snapshot().unwrap().entries.is_empty());
    assert_eq!(app.trash_page.row_errors.get(&entry.id), Some(&error));
    let _ = app.update(Message::Section(sidebar::Section::Library));
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    load_current(&mut app);
    assert_eq!(app.trash_page.row_errors.get(&entry.id), Some(&error));
}

#[test]
fn included_prefix_is_named_in_the_row_label() {
    let (_root, mut app) = fixture();
    let _prefix = wine(&app.paths, "included");
    let entry = trash::remove(&app.paths, "included", true).unwrap();
    assert!(entry.include_prefix);
    open_trash(&mut app);
    assert!(
        entry_label(
            &app.trash_page.snapshot().unwrap().entries[0],
            jiff::Timestamp::now()
        )
        .contains("prefix included")
    );
}

#[test]
fn each_selector_builds_its_review_and_reviewed_selection_is_frozen() {
    let (_root, mut app) = fixture();
    native(&app.paths, "old");
    let old = remove(&app, "old");
    native(&app.paths, "fresh");
    let fresh = remove(&app, "fresh");
    set_removed_at(&app.paths, &old.id, "2000-01-01T00:00:00Z");
    open_trash(&mut app);

    let selected = review(&mut app, Selection::Id(old.id.clone()));
    assert_eq!(selected.entries.len(), 1);
    assert_eq!(selected.entries[0].id, old.id);
    send(&mut app, Event::Dismiss);
    let old_only = review(&mut app, Selection::OlderThan(30));
    assert_eq!(old_only.entries.len(), 1);
    assert_eq!(old_only.entries[0].id, old.id);
    assert!(old_only.cutoff.is_some());
    send(&mut app, Event::Dismiss);
    let all = review(&mut app, Selection::All);
    assert_eq!(all.entries.len(), 2);

    let frozen = app.trash_page.review.clone().unwrap();
    set_removed_at(&app.paths, &old.id, "2001-01-01T00:00:00Z");
    native(&app.paths, "arrived-after-review");
    let late = remove(&app, "arrived-after-review");
    send(&mut app, Event::Confirm);
    let ids = match &app.change {
        Some(removal::Change::Trash(Change::Prune { ids })) => ids,
        _ => panic!("confirm did not start pruning"),
    };
    let frozen_ids = frozen
        .entries
        .iter()
        .map(|entry| entry.id.clone())
        .collect::<Vec<_>>();
    assert_eq!(*ids, frozen_ids);
    assert!(!ids.contains(&late.id));
    let outcomes = trash_work::prune_selection(&app.paths, &frozen);
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.iter().any(|outcome| {
        outcome.id == old.id
            && outcome
                .result
                .as_ref()
                .unwrap_err()
                .to_string()
                .contains("changed since confirmation")
    }));
    assert!(
        outcomes
            .iter()
            .any(|outcome| outcome.id == fresh.id && outcome.result.is_ok())
    );
    assert!(
        trash::list(&app.paths)
            .unwrap()
            .iter()
            .any(|entry| entry.id == late.id)
    );
}

#[test]
fn review_errors_are_shown_with_entries_and_remain_after_pruning() {
    let (_root, mut app) = fixture();
    native(&app.paths, "kept");
    let kept = remove(&app, "kept");
    native(&app.paths, "damaged");
    let damaged = remove(&app, "damaged");
    open_trash(&mut app);
    let manifest = app
        .paths
        .trash_dir()
        .join(&damaged.id)
        .join("manifest.toml");
    fs::write(manifest, "not valid TOML = [").unwrap();

    let reviewed = review(&mut app, Selection::All);
    assert_eq!(reviewed.entries.len(), 1);
    assert_eq!(reviewed.entries[0].id, kept.id);
    assert_eq!(reviewed.errors.len(), 1);
    assert_eq!(reviewed.errors[0].0, damaged.id);
    assert!(
        review_errors(&reviewed)
            .unwrap()
            .shown()
            .contains(&damaged.id)
    );

    let frozen = app.trash_page.review.clone().unwrap();
    send(&mut app, Event::Confirm);
    assert!(
        app.trash_page
            .error
            .as_ref()
            .unwrap()
            .shown()
            .contains(&damaged.id)
    );
    let outcomes = trash_work::prune_selection(&app.paths, &frozen);
    let generation = app.change_generation;
    send(&mut app, Event::Pruned(generation, Ok(outcomes)));
    assert_eq!(app.trash_page.results.len(), 1);
    assert_eq!(app.trash_page.results[0].id, kept.id);
    assert!(app.trash_page.results[0].result.is_ok());
    assert!(
        app.trash_page
            .error
            .as_ref()
            .unwrap()
            .shown()
            .contains(&damaged.id)
    );
}

#[test]
fn empty_review_and_invalid_days_show_short_feedback() {
    let (_root, mut app) = fixture();
    open_trash(&mut app);
    let empty = review(&mut app, Selection::All);
    assert!(empty.entries.is_empty());
    assert_eq!(
        app.trash_page.notice.as_deref(),
        Some("No trash entries selected.")
    );
    assert!(app.trash_page.snapshot().unwrap().entries.is_empty());

    for days in ["", "0", "01", "1.5", "-1", "4294967296"] {
        send(&mut app, Event::Days(days.into()));
        send(&mut app, Event::ReviewOlder);
        assert!(
            app.trash_page
                .error
                .as_ref()
                .unwrap()
                .shown()
                .contains("positive whole days")
        );
        assert!(!app.trash_page.reviewing);
    }
}

#[test]
fn partial_prune_results_survive_refresh_and_section_changes_until_next_action() {
    let (_root, mut app) = fixture();
    native(&app.paths, "changed");
    let changed = remove(&app, "changed");
    native(&app.paths, "deleted");
    let deleted = remove(&app, "deleted");
    open_trash(&mut app);
    let reviewed = review(&mut app, Selection::All);
    let frozen = reviewed.clone();
    set_removed_at(&app.paths, &changed.id, "2001-01-01T00:00:00Z");
    send(&mut app, Event::Confirm);
    let generation = app.change_generation;
    let outcomes = trash_work::prune_selection(&app.paths, &frozen);
    send(&mut app, Event::Pruned(generation, Ok(outcomes)));
    assert_eq!(app.trash_page.results.len(), 2);
    assert!(
        app.trash_page
            .results
            .iter()
            .any(|result| result.id == changed.id && result.result.is_err())
    );
    assert!(
        app.trash_page
            .results
            .iter()
            .any(|result| result.id == deleted.id && result.result.is_ok())
    );
    load_current(&mut app);

    let _ = app.update(Message::Section(sidebar::Section::Library));
    assert!(
        app.trash_page
            .results
            .iter()
            .any(|result| result.id == changed.id)
    );
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    load_current(&mut app);
    assert_eq!(app.trash_page.results.len(), 2);
    send(&mut app, Event::Days("30".into()));
    assert_eq!(app.trash_page.results.len(), 2);
    send(&mut app, Event::ReviewOlder);
    assert!(app.trash_page.results.is_empty());
}

#[test]
fn prune_results_survive_typing_and_a_failed_reload_until_check_again() {
    let (_root, mut app) = fixture();
    native(&app.paths, "deleted");
    let entry = remove(&app, "deleted");
    open_trash(&mut app);
    let frozen = review(&mut app, Selection::All);
    send(&mut app, Event::Confirm);
    let generation = app.change_generation;
    let outcomes = trash_work::prune_selection(&app.paths, &frozen);
    send(&mut app, Event::Pruned(generation, Ok(outcomes)));
    load_current(&mut app);

    let label = format!("Deleted deleted ({}) forever.", entry.id);
    assert_eq!(app.trash_page.feedback(), vec![(label.clone(), false)]);
    send(&mut app, Event::Days("90".into()));
    assert_eq!(app.trash_page.days, "90");
    assert_eq!(app.trash_page.feedback(), vec![(label.clone(), false)]);

    fs::remove_dir(app.paths.trash_dir()).unwrap();
    fs::write(app.paths.trash_dir(), "unreadable storage").unwrap();
    let _ = app.reload_trash_page();
    load_current(&mut app);
    assert!(app.trash_page.snapshot.as_ref().unwrap().is_err());
    assert_eq!(app.trash_page.feedback(), vec![(label, false)]);
    let _ = app.trash_view();
    send(&mut app, Event::CheckAgain);
    assert!(app.trash_page.results.is_empty());
    assert!(app.trash_page.feedback().is_empty());
}

#[test]
fn restore_error_survives_a_failed_reload_and_typing_until_next_restore() {
    let (_root, mut app) = fixture();
    native(&app.paths, "collision");
    let entry = remove(&app, "collision");
    open_trash(&mut app);
    native(&app.paths, "collision");
    let generation = start_restore(&mut app, &entry);
    let error = finish_restore(&mut app, generation, &entry.id).unwrap_err();

    let pending = app.paths.prefix_locks_dir().join(".trash-pending");
    fs::create_dir_all(&pending).unwrap();
    let broken = pending.join("trash-broken.toml");
    fs::write(&broken, "broken marker").unwrap();
    load_current(&mut app);
    assert!(app.trash_page.snapshot.as_ref().unwrap().is_err());
    assert_eq!(
        app.trash_page.feedback(),
        vec![(format!("{}: {error}", entry.id), true)]
    );
    let _ = app.trash_view();

    fs::remove_file(broken).unwrap();
    let _ = app.reload_trash_page();
    load_current(&mut app);
    send(&mut app, Event::Days("90".into()));
    assert_eq!(app.trash_page.row_errors.get(&entry.id), Some(&error));
    start_restore(&mut app, &entry);
    assert!(app.trash_page.row_errors.is_empty());
}

#[test]
fn invalid_trash_disables_actions_and_check_again_reloads() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    let entry = remove(&app, "game");
    let pending = app.paths.prefix_locks_dir().join(".trash-pending");
    fs::create_dir_all(&pending).unwrap();
    fs::write(pending.join("trash-broken.toml"), "broken marker").unwrap();
    open_trash(&mut app);
    assert!(app.trash_page.snapshot.as_ref().unwrap().is_err());
    assert!(app.trash_badge.warning);

    let change_generation = app.change_generation;
    send(&mut app, Event::Restore(entry.id.clone()));
    send(&mut app, Event::Review(Selection::All));
    send(&mut app, Event::Recover(entry.id.clone()));
    send(&mut app, Event::ReviewOlder);
    assert!(app.change.is_none());
    assert!(!app.trash_page.reviewing);
    assert_eq!(app.change_generation, change_generation);

    fs::remove_file(pending.join("trash-broken.toml")).unwrap();
    send(&mut app, Event::CheckAgain);
    assert!(app.trash_page.loading);
    assert!(app.trash_page.snapshot.as_ref().unwrap().is_err());
    load_current(&mut app);
    assert_eq!(app.trash_page.snapshot().unwrap().entries.len(), 1);
}

#[test]
fn unreadable_trash_list_blocks_page_actions_until_check_again() {
    let (_root, mut app) = fixture();
    let dir = app.paths.trash_dir();
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::write(&dir, "trash storage is a file").unwrap();
    assert!(trash::list(&app.paths).is_err());
    open_trash(&mut app);
    assert!(app.trash_page.snapshot.as_ref().unwrap().is_err());
    assert!(app.trash_badge.warning);
    assert_eq!(app.trash_badge.count, None);

    let generation = app.trash_generation;
    send(&mut app, Event::Days("90".into()));
    send(&mut app, Event::Review(Selection::All));
    assert_eq!(app.trash_page.days, "30");
    assert!(!app.trash_page.reviewing);
    assert!(app.trash_page.review.is_none());

    fs::remove_file(&dir).unwrap();
    fs::create_dir(&dir).unwrap();
    send(&mut app, Event::CheckAgain);
    assert!(app.trash_page.loading);
    assert_ne!(app.trash_generation, generation);
    load_current(&mut app);
    assert!(app.trash_page.snapshot().unwrap().entries.is_empty());
    assert_eq!(app.trash_badge.count, Some(0));
}

#[test]
fn legacy_pending_removing_and_restoring_entries_disable_rows_and_recover() {
    let (_root, mut app) = fixture();
    native(&app.paths, "removing");
    let removing = remove(&app, "removing");
    native(&app.paths, "restoring");
    let restoring = remove(&app, "restoring");
    let file = app
        .paths
        .trash_dir()
        .join(&removing.id)
        .join("manifest.toml");
    let text = fs::read_to_string(&file)
        .unwrap()
        .replace("phase = \"trashed\"", "phase = \"removing\"");
    fs::write(file, text).unwrap();
    let file = app
        .paths
        .trash_dir()
        .join(&restoring.id)
        .join("manifest.toml");
    let text = fs::read_to_string(&file)
        .unwrap()
        .replace("phase = \"trashed\"", "phase = \"restoring\"");
    fs::write(file, text).unwrap();
    open_trash(&mut app);
    let snapshot = app.trash_page.snapshot().unwrap();
    assert_eq!(snapshot.pending.len(), 2);
    assert!(!app.trash_page.row_enabled(&removing.id));
    assert!(!app.trash_page.row_enabled(&restoring.id));

    let _ = app.update(Message::Section(sidebar::Section::Library));
    let _ = app.update(Message::Refresh);
    let badge = sidebar::TrashBadge::read(&app.paths);
    let _ = app.update(Message::TrashReloaded(app.trash_generation, badge));
    assert!(app.trash_badge.warning);
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    load_current(&mut app);

    send(&mut app, Event::Restore(removing.id.clone()));
    send(&mut app, Event::Review(Selection::Id(removing.id.clone())));
    assert!(app.change.is_none() && !app.trash_page.reviewing);
    send(&mut app, Event::Recover(removing.id.clone()));
    assert!(matches!(
        app.change,
        Some(removal::Change::Trash(Change::Recover { ref id, .. })) if id == &removing.id
    ));
    let generation = app.change_generation;
    let result = trash_work::recover_entry(&app.paths, removing.id.clone());
    send(&mut app, Event::Recovered(generation, result));
    assert!(app.change.is_none());
    load_current(&mut app);
    assert_eq!(app.trash_page.snapshot().unwrap().pending.len(), 1);
    assert_eq!(
        app.trash_page.snapshot().unwrap().pending[0].id,
        restoring.id
    );

    send(&mut app, Event::Recover(restoring.id.clone()));
    let generation = app.change_generation;
    let result = trash_work::recover_entry(&app.paths, restoring.id.clone());
    assert_eq!(result, Ok(Vec::new()));
    send(&mut app, Event::Recovered(generation, result));
    load_current(&mut app);
    assert!(app.trash_page.snapshot().unwrap().pending.is_empty());
    assert!(!app.trash_badge.warning);
}

// Only a removal that copies leaves the config in both places to choose from,
// and that takes a trash on another filesystem.
#[cfg(target_os = "linux")]
#[test]
fn real_pending_markers_recover_replaced_sources_and_show_restore_collisions() {
    let Some((_root, _config, mut app)) = pending_fixture() else {
        return;
    };
    native(&app.paths, "removing-marker");
    let removing = interrupted_remove(&app.paths, "removing-marker");
    native(&app.paths, "restoring-marker");
    let restoring = remove(&app, "restoring-marker");
    interrupted_restore(&app.paths, &restoring.id);
    let pending = trash::pending_entries(&app.paths).unwrap();
    assert_eq!(pending.len(), 2);
    assert!(pending.iter().any(|entry| entry.id == removing.id));
    assert!(pending.iter().any(|entry| entry.id == restoring.id));

    open_trash(&mut app);
    let snapshot = app.trash_page.snapshot().unwrap();
    assert_eq!(snapshot.pending.len(), 2);
    assert!(!app.trash_page.row_enabled(&removing.id));
    assert!(!app.trash_page.row_enabled(&restoring.id));

    // A config recreated with the same contents wins, and the trash copy
    // has nothing left to keep.
    native(&app.paths, "removing-marker");
    send(&mut app, Event::Recover(removing.id.clone()));
    let generation = app.change_generation;
    let result = trash_work::recover_entry(&app.paths, removing.id.clone());
    assert_eq!(result, Ok(Vec::new()));
    send(&mut app, Event::Recovered(generation, result));
    assert_eq!(
        app.trash_page.feedback(),
        vec![("Recovered removing-marker.".to_owned(), false)]
    );
    load_current(&mut app);
    assert_eq!(trash::pending_entries(&app.paths).unwrap().len(), 1);
    assert!(
        !app.trash_page
            .snapshot()
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.id == removing.id)
    );

    // Recreated with other contents, it still wins, and the copy from
    // before becomes an ordinary trash entry.
    native(&app.paths, "edited-marker");
    let edited = interrupted_remove(&app.paths, "edited-marker");
    fs::write(
        app.paths.environment_config("edited-marker"),
        "schema_version = 1\nkind = 'native'\n# edited\n",
    )
    .unwrap();
    load_current(&mut app);
    send(&mut app, Event::Recover(edited.id.clone()));
    let generation = app.change_generation;
    let result = trash_work::recover_entry(&app.paths, edited.id.clone());
    send(&mut app, Event::Recovered(generation, result));
    let feedback = app.trash_page.feedback();
    assert_eq!(feedback.len(), 2, "{feedback:?}");
    assert_eq!(feedback[0], ("Recovered edited-marker.".to_owned(), false));
    assert!(
        feedback[1].0.contains(&format!(
            "the copy from before is in trash entry {}",
            edited.id
        )),
        "{feedback:?}"
    );
    load_current(&mut app);
    let snapshot = app.trash_page.snapshot().unwrap();
    assert_eq!(snapshot.pending.len(), 1);
    assert!(
        snapshot
            .entries
            .iter()
            .any(|entry| entry.id == edited.id && entry.phase == Phase::Trashed)
    );

    // An interrupted restore still refuses to replace a config that appeared.
    native(&app.paths, "restoring-marker");
    send(&mut app, Event::Recover(restoring.id.clone()));
    let generation = app.change_generation;
    let error = trash_work::recover_entry(&app.paths, restoring.id.clone()).unwrap_err();
    assert!(error.to_string().contains("collision"), "{error}");
    send(&mut app, Event::Recovered(generation, Err(error.clone())));
    assert_eq!(
        app.trash_page.recovery_errors.get(&restoring.id),
        Some(&error)
    );
    load_current(&mut app);
    assert_eq!(trash::pending_entries(&app.paths).unwrap().len(), 1);

    fs::remove_file(app.paths.environment_config("restoring-marker")).unwrap();
    send(&mut app, Event::Recover(restoring.id.clone()));
    let generation = app.change_generation;
    assert_eq!(
        trash_work::recover_entry(&app.paths, restoring.id.clone()),
        Ok(Vec::new())
    );
    send(&mut app, Event::Recovered(generation, Ok(Vec::new())));
    load_current(&mut app);
    assert!(trash::pending_entries(&app.paths).unwrap().is_empty());
    assert!(app.trash_page.snapshot().unwrap().pending.is_empty());
}

#[test]
fn only_one_management_change_runs_and_switching_keeps_its_result() {
    let (_root, mut app) = fixture();
    native(&app.paths, "first");
    let first = remove(&app, "first");
    native(&app.paths, "second");
    let second = remove(&app, "second");
    native(&app.paths, "idle");
    app.cards = crate::library::load_library(&app.paths).unwrap();
    open_trash(&mut app);

    let generation = start_restore(&mut app, &first);
    let _ = app.update(Message::Section(sidebar::Section::Library));
    assert_eq!(
        app.remove_reason("idle").as_deref(),
        Some("Busy: restoring first")
    );
    let _ = app.update(Message::Remove("idle".into()));
    assert!(app.removal.is_none());
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    send(&mut app, Event::Restore(second.id.clone()));
    send(&mut app, Event::Review(Selection::All));
    assert!(app.removal.is_none());
    assert!(!app.trash_page.reviewing);
    assert_eq!(
        app.change.as_ref().unwrap().reason(),
        "Busy: restoring first"
    );
    let _ = app.update(Message::Section(sidebar::Section::Library));
    assert!(matches!(
        app.change,
        Some(removal::Change::Trash(Change::Restore { .. }))
    ));
    let result = trash::restore(&app.paths, &first.id)
        .map_err(|error| CoreMessage::of(&error).contracted(&app.paths));
    send(&mut app, Event::Restored(generation, result));
    assert!(app.change.is_none());
    assert!(app.trash_page.notice.as_deref().unwrap().contains("first"));
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    load_current(&mut app);
    assert!(app.trash_page.notice.as_deref().unwrap().contains("first"));
}

#[test]
fn stale_list_reads_are_dropped() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    let entry = remove(&app, "game");
    open_trash(&mut app);
    let stale = app.trash_generation;
    let old_snapshot = app
        .trash_page
        .snapshot
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap()
        .clone();
    let _ = app.reload_trash_page();
    assert_ne!(app.trash_generation, stale);
    send(
        &mut app,
        Event::Loaded(stale, Err(Text::plain("late read").into())),
    );
    assert!(app.trash_page.loading);
    assert_eq!(
        app.trash_page
            .snapshot
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .entries[0]
            .id,
        old_snapshot.entries[0].id
    );
    load_current(&mut app);
    assert_eq!(app.trash_page.snapshot().unwrap().entries[0].id, entry.id);
}

#[test]
fn review_completed_after_leaving_trash_is_dropped_even_on_return() {
    for destination in [
        Message::Section(sidebar::Section::Library),
        Message::Section(crate::sidebar::Section::Settings),
        Message::OpenSettings,
    ] {
        review_after_leaving_is_dropped(destination);
    }
}

fn review_after_leaving_is_dropped(destination: Message) {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    remove(&app, "game");
    open_trash(&mut app);
    send(&mut app, Event::Review(Selection::All));
    let generation = app.trash_page.review_generation;
    let result = trash_work::review_selection(&app.paths, &Selection::All);
    assert!(app.trash_page.reviewing);

    app.selected = Some("game".into());
    let _ = app.update(destination);
    assert!(!app.trash_page.reviewing);
    assert_ne!(app.trash_page.review_generation, generation);
    send(&mut app, Event::Reviewed(generation, result.clone()));
    assert!(app.trash_page.review.is_none());
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    load_current(&mut app);
    assert!(!app.trash_confirm_open());

    send(&mut app, Event::Review(Selection::All));
    let current_generation = app.trash_page.review_generation;
    send(&mut app, Event::Reviewed(generation, result.clone()));
    assert!(app.trash_page.reviewing);
    assert!(!app.trash_confirm_open());
    send(&mut app, Event::Reviewed(current_generation, result));
    assert!(app.trash_confirm_open());
}

#[test]
fn confirm_escape_tab_and_close_wait_during_prune() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    let entry = remove(&app, "game");
    open_trash(&mut app);
    review(&mut app, Selection::All);
    assert!(app.trash_confirm_open());
    assert_eq!(app.trash_confirm_controls(), vec![CANCEL_ID, CONFIRM_ID]);
    let _ = app.update(Message::Key(
        Key::Named(Named::Tab),
        Modifiers::empty(),
        Status::Ignored,
    ));
    let _ = app.update(Message::Key(
        Key::Named(Named::Escape),
        Modifiers::empty(),
        Status::Ignored,
    ));
    assert!(app.trash_page.review.is_none());

    review(&mut app, Selection::All);
    let frozen = app.trash_page.review.clone().unwrap();
    send(&mut app, Event::Confirm);
    let generation = app.change_generation;
    assert!(matches!(
        app.change,
        Some(removal::Change::Trash(Change::Prune { .. }))
    ));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt && !app.closing);
    let _ = app.update(Message::KeepWorking);
    assert!(!app.close_prompt && app.change.is_some());
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    let _ = app.update(Message::CancelAndClose);
    assert!(app.closing && app.change.is_some());
    let outcomes = trash_work::prune_selection(&app.paths, &frozen);
    send(&mut app, Event::Pruned(generation, Ok(outcomes)));
    assert!(app.change.is_none());
    assert!(app.closing);
    assert_eq!(app.trash_page.results.len(), 1);
    assert_eq!(app.trash_page.results[0].id, entry.id);
}

#[test]
fn busy_prune_refuses_restore_and_remove_until_it_finishes() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    let entry = remove(&app, "game");
    native(&app.paths, "idle");
    app.cards = crate::library::load_library(&app.paths).unwrap();
    open_trash(&mut app);
    review(&mut app, Selection::All);
    let frozen = app.trash_page.review.clone().unwrap();
    send(&mut app, Event::Confirm);
    let generation = app.change_generation;
    let _ = app.update(Message::Section(sidebar::Section::Library));
    assert_eq!(
        app.remove_reason("idle").as_deref(),
        Some("Busy: deleting trash entries")
    );
    let _ = app.update(Message::Remove("idle".into()));
    assert!(app.removal.is_none());
    let _ = app.update(Message::Section(sidebar::Section::Trash));
    send(&mut app, Event::Restore(entry.id.clone()));
    assert!(matches!(
        app.change,
        Some(removal::Change::Trash(Change::Prune { .. }))
    ));
    assert!(app.removal.is_none());
    let outcomes = trash_work::prune_selection(&app.paths, &frozen);
    send(&mut app, Event::Pruned(generation, Ok(outcomes)));
    assert!(app.change.is_none());
}

#[test]
fn active_remove_refuses_trash_restore_and_prune() {
    let (_root, mut app) = fixture();
    native(&app.paths, "game");
    let entry = remove(&app, "game");
    open_trash(&mut app);
    let _ = app.update(Message::Section(sidebar::Section::Library));
    native(&app.paths, "active");
    app.cards = crate::library::load_library(&app.paths).unwrap();
    let _ = app.update(Message::Remove("active".into()));
    assert!(app.removal.is_some());
    let _ = app.update(Message::ConfirmRemove);
    assert!(matches!(app.change, Some(removal::Change::Remove { .. })));
    let change_generation = app.change_generation;
    send(&mut app, Event::Restore(entry.id.clone()));
    send(&mut app, Event::Review(Selection::All));
    assert_eq!(app.change_generation, change_generation);
    assert!(matches!(app.change, Some(removal::Change::Remove { .. })));
    assert!(!app.trash_page.reviewing);
    let _ = app.update(Message::CancelRemove);
    let _ = app.update(Message::RemoveFinished(
        app.change_generation,
        Err("test cancellation".into()),
    ));
}

#[test]
fn recovering_an_interrupted_delete_says_it_deleted() {
    for (point, said, left) in [
        // Stopped before it began, so the entry is still there.
        ("marker.after_publish", "Recovered game.", 1),
        ("marker.before_finish", "Deleted game.", 0),
        ("marker.before_retire", "Deleted game.", 0),
    ] {
        let (_root, mut app) = fixture();
        native(&app.paths, "game");
        let id = remove(&app, "game").id;
        let review = trash_work::review_selection(&app.paths, &Selection::All).unwrap();
        trash::set_trash_failpoint(Some(point));
        let results = trash::prune_reviewed(&app.paths, &review);
        trash::set_trash_failpoint(None);
        assert!(results[0].1.is_err(), "{point}");

        open_trash(&mut app);
        send(&mut app, Event::Recover(id.clone()));
        let result = trash_work::recover_entry(&app.paths, id);
        let generation = app.change_generation;
        send(&mut app, Event::Recovered(generation, result));
        assert_eq!(
            app.trash_page.feedback(),
            vec![(said.to_owned(), false)],
            "{point}"
        );
        assert_eq!(trash::list(&app.paths).unwrap().len(), left, "{point}");
    }
}

// Only a removal that copies leaves the config in both places to choose from,
// and that takes a trash on another filesystem.
#[cfg(target_os = "linux")]
#[test]
fn recovery_shows_a_copy_it_kept_in_the_trash() {
    let Some((_root, _config, mut app)) = pending_fixture() else {
        return;
    };
    native(&app.paths, "edited");
    trash::set_trash_failpoint(Some("out.after_publish"));
    let result = trash::remove(&app.paths, "edited", false);
    trash::set_trash_failpoint(None);
    assert!(result.unwrap_err().to_string().contains("injected"));
    let id = trash::pending_entries(&app.paths).unwrap()[0].id.clone();
    // Edited after the copy, so recovery keeps both versions.
    let config = app.paths.environment_config("edited");
    fs::write(&config, "schema_version = 1\nkind = 'native'\n# edited\n").unwrap();

    open_trash(&mut app);
    send(&mut app, Event::Recover(id.clone()));
    let generation = app.change_generation;
    let result = trash_work::recover_entry(&app.paths, id.clone());
    send(&mut app, Event::Recovered(generation, result));
    let feedback = app.trash_page.feedback();
    assert_eq!(feedback[0], ("Recovered edited.".to_owned(), false));
    assert_eq!(feedback.len(), 2, "{feedback:?}");
    assert!(
        feedback[1]
            .0
            .contains(&format!("the copy from before is in trash entry {id}")),
        "{feedback:?}"
    );
    assert!(!feedback[1].1);
    let _ = app.trash_view();
    load_current(&mut app);
    let snapshot = app.trash_page.snapshot().unwrap();
    assert!(snapshot.pending.is_empty());
    assert!(snapshot.entries.iter().any(|entry| entry.id == id));
    assert!(fs::read_to_string(config).unwrap().contains("# edited"));
}

fn unsupported(app: &App, name: &str) -> trash::Entry {
    native(&app.paths, name);
    let entry = remove(app, name);
    let file = app.paths.trash_dir().join(&entry.id).join("manifest.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen("version = 1", "version = 2", 1)).unwrap();
    entry
}

#[test]
fn an_unreadable_entry_shows_as_its_own_row_beside_readable_ones() {
    let (_root, mut app) = fixture();
    native(&app.paths, "good");
    let good = remove(&app, "good");
    let bad = unsupported(&app, "bad");
    open_trash(&mut app);

    let snapshot = app.trash_page.snapshot().unwrap();
    assert_eq!(snapshot.entries.len(), 1);
    assert_eq!(snapshot.entries[0].id, good.id);
    assert_eq!(snapshot.unreadable.len(), 1);
    let entry = &snapshot.unreadable[0];
    assert_eq!(entry.id, bad.id);
    assert_eq!(unreadable_label(entry), format!("{}   blocks bad", bad.id));
    assert_eq!(
        unreadable_note(&app.paths, entry),
        "Can't be read: unsupported manifest version 2."
    );
    assert!(app.trash_page.unreadable_enabled(&bad.id));
    assert!(!app.trash_page.row_enabled(&bad.id));
    assert!(app.trash_badge.warning);
    assert_eq!(app.trash_badge.count, Some(1));

    let review = review(&mut app, Selection::Id(bad.id.clone()));
    assert!(review.entries.is_empty());
    assert_eq!(review.unreadable.len(), 1);
    assert!(app.trash_confirm_open());
    send(&mut app, Event::Confirm);
    let Some(removal::Change::Trash(Change::Prune { ids })) = &app.change else {
        panic!("prune should start");
    };
    assert_eq!(ids, std::slice::from_ref(&bad.id));
    let outcomes = trash_work::prune_selection(&app.paths, &review);
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].name.to_string(), "bad");
    assert!(outcomes[0].result.is_ok(), "{:?}", outcomes[0].result);
    load_current(&mut app);
    let snapshot = app.trash_page.snapshot().unwrap();
    assert!(snapshot.unreadable.is_empty());
    assert_eq!(snapshot.entries.len(), 1);
}

#[test]
fn an_unparseable_entry_offers_no_delete() {
    let (_root, mut app) = fixture();
    native(&app.paths, "good");
    remove(&app, "good");
    native(&app.paths, "bad");
    let bad = remove(&app, "bad");
    let dir = app.paths.trash_dir().join(&bad.id);
    fs::write(dir.join("manifest.toml"), "not a manifest").unwrap();
    open_trash(&mut app);

    let snapshot = app.trash_page.snapshot().unwrap();
    assert_eq!(snapshot.entries.len(), 1);
    let entry = &snapshot.unreadable[0];
    assert_eq!(
        unreadable_label(entry),
        format!("{}   blocks every environment", bad.id)
    );
    let note = unreadable_note(&app.paths, entry);
    assert!(
        note.starts_with("Can't be read (manifest.toml can't be parsed"),
        "{note}"
    );
    assert!(note.contains("); inspect "), "{note}");
    assert!(
        note.ends_with("and remove it by hand, since its manifest can't be parsed."),
        "{note}"
    );
    assert!(!app.trash_page.unreadable_enabled(&bad.id));
    send(&mut app, Event::Review(Selection::Id(bad.id.clone())));
    assert!(!app.trash_page.reviewing);
    assert!(dir.join("manifest.toml").exists());
}

/// Under the pseudo-locale the page shows only catalog text, the app's and
/// core's, besides names, trash ids, paths, and what the system and the TOML
/// parser say: listed, reviewed, pruned, restored, empty, and unreadable.
#[test]
fn the_trash_page_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let look = |sweep: &mut Sweep, place: &str, app: &App, data: &[&str]| {
            sweep.look(place, app.view(), app.window_size, data);
        };
        let (_root, mut app) = fixture();
        open_trash(&mut app);
        look(&mut sweep, "an empty trash", &app, &[]);
        let _ = review(&mut app, Selection::All);
        look(&mut sweep, "an empty review", &app, &[]);
        send(&mut app, Event::Days("1.5".into()));
        send(&mut app, Event::ReviewOlder);
        look(&mut sweep, "a bad number of days", &app, &["1.5"]);

        let (_root, mut app) = fixture();
        native(&app.paths, "kept");
        let kept = remove(&app, "kept");
        native(&app.paths, "damaged");
        let damaged = remove(&app, "damaged");
        let prefix = wine(&app.paths, "winey");
        let winey = remove(&app, "winey");
        open_trash(&mut app);
        let ids = [kept.id.as_str(), damaged.id.as_str(), winey.id.as_str()];
        let prefixes = app
            .paths
            .contract_text(&prefix.parent().unwrap().display().to_string());
        let snapshots = format!("{prefixes}/.wineo-snapshots/winey");
        let prefix = format!("{prefixes}/winey");
        let folder = app.paths.trash_dir().join(&damaged.id);
        let folder = folder.display().to_string();
        let short_folder = app.paths.contract_text(&folder);
        let data = [
            &ids[..],
            &["kept", "damaged", "winey"],
            &[
                &prefix,
                &snapshots,
                &folder,
                &short_folder,
                "manifest.toml",
                // The TOML parser's own words.
                "key with no value, expected `=`",
            ],
        ]
        .concat();
        look(&mut sweep, "a list", &app, &data);
        let _ = review(&mut app, Selection::OlderThan(30));
        look(&mut sweep, "a review of older entries", &app, &data);
        send(&mut app, Event::Dismiss);
        let manifest = app
            .paths
            .trash_dir()
            .join(&damaged.id)
            .join("manifest.toml");
        fs::write(manifest, "not valid TOML = [").unwrap();
        let reviewed = review(&mut app, Selection::All);
        assert_eq!(reviewed.errors.len(), 1);
        look(&mut sweep, "a review with an unreadable entry", &app, &data);
        let frozen = app.trash_page.review.clone().unwrap();
        send(&mut app, Event::Confirm);
        look(&mut sweep, "pruning", &app, &data);
        let outcomes = trash_work::prune_selection(&app.paths, &frozen);
        let generation = app.change_generation;
        send(&mut app, Event::Pruned(generation, Ok(outcomes)));
        look(&mut sweep, "pruned", &app, &data);
        load_current(&mut app);
        look(&mut sweep, "reloaded after pruning", &app, &data);

        let (_root, mut app) = fixture();
        native(&app.paths, "back");
        let entry = remove(&app, "back");
        open_trash(&mut app);
        let generation = start_restore(&mut app, &entry);
        look(&mut sweep, "restoring", &app, &[&entry.id, "back"]);
        let _ = finish_restore(&mut app, generation, &entry.id);
        look(&mut sweep, "restored", &app, &[&entry.id, "back"]);
        native(&app.paths, "back");
        let entry = remove(&app, "back");
        native(&app.paths, "back");
        load_current(&mut app);
        let generation = start_restore(&mut app, &entry);
        finish_restore(&mut app, generation, &entry.id).unwrap_err();
        look(
            &mut sweep,
            "a restore that collides",
            &app,
            &[&entry.id, "back"],
        );

        let (_root, mut app) = fixture();
        let dir = app.paths.trash_dir();
        fs::create_dir_all(dir.parent().unwrap()).unwrap();
        fs::write(&dir, "trash storage is a file").unwrap();
        open_trash(&mut app);
        let system = fs::read_dir(&dir).unwrap_err().to_string();
        let dir = app.paths.contract_text(&dir.display().to_string());
        look(
            &mut sweep,
            "an unreadable trash",
            &app,
            &[&system, dir.as_str()],
        );
        sweep.done();
    });
}
