//! What a failed removal or undo says, pinned before plan 0084 (see
//! `crate::english_text`).

use std::sync::Arc;

use wineo_core::library;

use super::*;
use crate::english_text::Home;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
}

fn removal(home: &Home, name: &str, include_prefix: bool) -> String {
    let removed = runtime().block_on(remove_worker(
        home.paths.clone(),
        name.to_owned(),
        include_prefix,
        Token::new(),
        |_| {},
    ));
    let Err(RemoveError::Failed(message)) = removed else {
        panic!("the removal should fail");
    };
    home.fixed(&message)
}

/// A removal shows the whole chain, with the home as a tilde.
#[test]
fn a_failed_removal_shows_its_whole_error() {
    let home = Home::new();
    assert_eq!(
        removal(&home, "missing", false),
        "environment `missing` does not exist"
    );
    home.config("game", "kind = 'native'\n");
    assert_eq!(
        removal(&home, "game", true),
        "game has no prefix. Run wineo rm game"
    );
    let markers = home.paths.prefix_locks_dir().join(".trash-pending");
    fs::create_dir_all(&markers).unwrap();
    fs::write(markers.join("trash-broken.toml"), "version = [\n").unwrap();
    assert_eq!(
        removal(&home, "game", false),
        "invalid pending marker at ~LOCKS/.trash-pending/trash-broken.toml"
    );
    // This one has a cause: the path is not a folder.
    let home = Home::new();
    home.config("game", "kind = 'native'\n");
    let state = home.paths.runtime_dir("game");
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(&state, "").unwrap();
    let state_shown = state.strip_prefix(home.path()).unwrap();
    let shown =
        removal(&home, "game", false).replace(&format!("~/{}", state_shown.display()), "~STATE");
    assert_eq!(
        shown,
        "failed to read ~STATE/operation.toml: Not a directory (os error 20)"
    );
}

/// An undo shows the whole chain, with the home as a tilde.
#[test]
fn a_failed_undo_shows_its_whole_error() {
    let home = Home::new();
    home.config("game", "kind = 'native'\n");
    let entry = trash::remove(&home.paths, "game", false).unwrap();
    home.config("game", "kind = 'native'\n");
    let undo = |id: &str| {
        let restored = runtime().block_on(restore_worker(home.paths.clone(), id.to_owned()));
        home.fixed(restored.unwrap_err()).replace(&entry.id, "ID")
    };
    assert_eq!(undo(&entry.id), "environment `game` already exists");
    let manifest = home.paths.trash_dir().join(&entry.id).join("manifest.toml");
    fs::write(manifest, "name = [\n").unwrap();
    assert_eq!(
        undo(&entry.id),
        "trash entry ~TRASH/ID is unreadable (manifest.toml can't be parsed: unclosed array, expected `]`) and blocks every environment; see `wineo validate`"
    );
}

/// The game comes back, but its notes have nowhere to go and a config it
/// can't use stops its shortcuts, so both are said, the notes first.
#[test]
fn an_undo_that_fails_with_unsaved_notes_says_both() {
    let home = Home::new();
    home.config("game", "kind = 'native'\n");
    let notes = |text: &str| library::Entry {
        notes: Some(Arc::from(text)),
        ..library::Entry::default()
    };
    library::put(&home.paths, "game", Some(&notes("kept"))).unwrap();
    let entry = trash::remove(&home.paths, "game", false).unwrap();
    library::put(&home.paths, "game", Some(&notes("stray {notes}\n\nend"))).unwrap();
    let folder = home.paths.restore_notes_dir();
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(&folder, "").unwrap();
    fs::write(home.paths.global_config(), "nope = 1\n").unwrap();
    let restored = runtime().block_on(restore_worker(home.paths.clone(), entry.id));
    let state = folder.strip_prefix(home.path()).unwrap();
    let shown = home
        .fixed(restored.unwrap_err())
        .replace(&format!("~/{}", state.display()), "~NOTES");
    assert_eq!(
        shown,
        "The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create ~NOTES: File exists (os error 17). Here they are:\nstray {notes}\n\nend: environment game was restored, but its desktop entries need attention: invalid config ~CONFIG/config.toml: TOML parse error at line 1, column 1\n  |\n1 | nope = 1\n  | ^^^^\nunknown field `nope`, expected one of `schema_version`, `stop_timeout`, `log_limit_mb`, `gamemode`, `wayland`, `mangohud`, `external_runners`, `steam`, `defaults`, `art`, `gog`, `epic`, `retroarch`, `env`\nA newer version of wineo may have written it; update wineo or remove the key."
    );
}

#[test]
fn a_prefix_that_cant_be_measured_is_worded_when_its_drawn() {
    use crate::language::redraw_tests::redrawn;
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("gone");
    redrawn(
        &measure_size(&missing, &Token::new()).unwrap_err(),
        &format!(
            "failed to read {}: No such file or directory (os error 2)",
            missing.display()
        ),
        &["No such file or directory (os error 2)"],
    );
    let token = Token::new();
    token.cancel();
    redrawn(
        &measure_size(root.path(), &token).unwrap_err(),
        "measurement canceled",
        &[],
    );
}
