//! What the Version picker says when GOG or core can't answer, pinned before
//! plan 0084 (see `crate::english_text`).

use super::*;

#[test]
fn a_listing_that_fails_shows_its_whole_reason() {
    let world = world();
    world.fail_builds(true);
    assert_eq!(
        load(&world, None).err().unwrap().to_string(),
        "GOG build list request failed: GOG answered with status 500"
    );
    world.on_installer_track();
    assert_eq!(
        load(&world, None).err().unwrap().to_string(),
        "GOG build list request failed: GOG answered with status 500"
    );
}

#[test]
fn a_portable_library_and_a_missing_game_say_so() {
    let world = world();
    let home = world.root.path().to_owned();
    let portable = Paths::select(
        |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
        Some(&world.root.path().join("portable")),
    )
    .unwrap();
    let load = |paths: &Paths, name: &str| {
        load_with(
            paths,
            &world.keyring,
            world.server.client(),
            name,
            GAME,
            None,
        )
        .err()
        .unwrap()
        .to_string()
    };
    assert_eq!(
        load(&portable, NAME),
        "GOG games live in the host library. Run this without --portable."
    );
    assert_eq!(
        load(&world.paths, "missing"),
        "environment `missing` does not exist"
    );
}

#[test]
fn an_unfinished_operation_says_so_whole() {
    let app = opened(true);
    let note = picker(&app).note.as_ref().unwrap().to_string();
    assert_eq!(
        note,
        "papers-please has an unfinished GOG operation, so it can't change its branch or build yet."
    );
}
