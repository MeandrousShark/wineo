//! What a failed removal or undo says, pinned before plan 0084 (see
//! `crate::english_text`).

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

/// Only the top of the error is shown, so what caused it isn't.
#[test]
fn a_failed_removal_shows_the_top_of_its_error() {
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
        "invalid pending marker at /LOCKS/.trash-pending/trash-broken.toml"
    );
    // This one has a cause the app leaves out: the path is not a folder.
    let home = Home::new();
    home.config("game", "kind = 'native'\n");
    let state = home.paths.runtime_dir("game");
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(&state, "").unwrap();
    let shown = removal(&home, "game", false)
        .replace(home.fixed(state.to_str().unwrap()).as_str(), "/STATE");
    assert_eq!(shown, "failed to read /STATE/operation.toml");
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
        home.fixed(&restored.unwrap_err()).replace(&entry.id, "ID")
    };
    assert_eq!(undo(&entry.id), "environment `game` already exists");
    let manifest = home.paths.trash_dir().join(&entry.id).join("manifest.toml");
    fs::write(manifest, "name = [\n").unwrap();
    assert_eq!(
        undo(&entry.id),
        "trash entry ~TRASH/ID is unreadable (manifest.toml can't be parsed: unclosed array, expected `]`) and blocks every environment; see `wineo validate`"
    );
}
