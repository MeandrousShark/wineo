//! What a check of both stores prints when a game in each fails, pinned
//! before plan 0084 (see `crate::english_text`).

use super::*;

#[test]
fn a_game_that_fails_in_each_store_is_named_with_its_whole_reason() {
    let epic = epic();
    offline_game(&epic);
    let api = both_stores(&epic, "1.6.4900 rev600");
    gog_log_in(&epic, &api);
    api.with(|config| {
        config.product_status.insert(RIMWORLD, 500);
    });
    // Epic doesn't list the game anymore.
    list_with(&epic, |list| {
        list.as_array_mut()
            .unwrap()
            .retain(|game| game["app_name"] != APP);
    });

    let output = both(&epic, &api, &["update", "--check", "--refresh"]);
    assert_eq!(
        stdout(&output),
        "NAME          INSTALLED  AVAILABLE  STATE\noffline-game  0.24       -          can't compare\n  Epic doesn't list AppOffline among your games now.\n"
    );
    assert_eq!(
        stderr(&output),
        "Failed rimworld: Couldn't get GOG product details: GOG product request failed: GOG answered with status 500\n"
    );
    assert_code(&output, 1);

    let output = both(&epic, &api, &["update", "--check", "--refresh", "--json"]);
    assert_eq!(
        stdout(&output),
        "{\"environments\":[{\"applicable\":false,\"available\":null,\"branch\":null,\"dlc\":[],\"id\":\"AppOffline\",\"installed\":\"0.24\",\"name\":\"offline-game\",\"pinned\":null,\"reason\":\"Epic doesn't list AppOffline among your games now.\",\"store\":\"epic\",\"track\":null,\"unfinished\":false,\"update\":\"cant_compare\"}],\"errors\":[{\"id\":\"1094900565\",\"message\":\"Couldn't get GOG product details: GOG product request failed: GOG answered with status 500\",\"name\":\"rimworld\"}],\"warnings\":[]}\n"
    );
    assert_eq!(stderr(&output), "");
    assert_code(&output, 1);

    let output = both(&epic, &api, &["update", "offline-game"]);
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "error: Epic doesn't list AppOffline among your games, so offline-game can't be updated. See wineo import epic --list.\n"
    );
    assert_code(&output, 1);

    // Its record can't be read either.
    let file = game::record_path(&epic.f.paths(), APP);
    fs::write(&file, "{").unwrap();
    let output = both(&epic, &api, &["update", "--check"]);
    let shown = |text: String| text.replace(file.to_str().unwrap(), "/RECORD");
    assert_eq!(shown(stdout(&output)), "");
    assert_eq!(
        shown(stderr(&output)),
        "Failed offline-game: offline-game's Epic record can't be checked: /RECORD isn't a valid Epic game record (invalid key-value pair, expected key).\nFailed rimworld: Couldn't get GOG product details: GOG product request failed: GOG answered with status 500\n"
    );
    assert_code(&output, 1);
    let output = both(&epic, &api, &["update", "--check", "--json"]);
    assert_eq!(
        shown(stdout(&output)),
        "{\"environments\":[],\"errors\":[{\"id\":\"AppOffline\",\"message\":\"offline-game's Epic record can't be checked: /RECORD isn't a valid Epic game record (invalid key-value pair, expected key).\",\"name\":\"offline-game\"},{\"id\":\"1094900565\",\"message\":\"Couldn't get GOG product details: GOG product request failed: GOG answered with status 500\",\"name\":\"rimworld\"}],\"warnings\":[]}\n"
    );
    assert_eq!(stderr(&output), "");
    assert_code(&output, 1);
    assert_eq!(epic.sweep(), Vec::<i32>::new());
}

#[test]
fn a_dlc_that_cant_be_updated_or_repaired_leaves_the_game_without_it() {
    let epic = epic();
    for app in [DLC_GAME, DLC_TWO] {
        set_version(&epic, app, BUILD);
    }
    set_version(&epic, DLC_ONE, "old");
    assert_ok(&epic.install(&["import", "epic", "--game", DLC_GAME, "--yes"]));

    let warning = |output: &Output| {
        assert_ok(output);
        let text = stderr(output);
        let found: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("warning: "))
            .collect();
        found
            .join("\n")
            .replace(epic.f.root.path().to_str().unwrap(), "/ROOT")
    };
    epic.set_mode(DLC_ONE, "exit1");
    let output = epic.install(&["update", "dlc-game", "--yes"]);
    assert_eq!(
        warning(&output),
        "warning: Couldn't update Dlc Game Extra One Content: `legendary -y install 0000000000000000000000000000000c --base-path /ROOT/Games --game-folder Dlc Game --skip-dlcs --disable-sdl --update-only` failed: exit code 1: [cli] ERROR: Something went wrong The game was updated without it."
    );
    epic.set_mode(DLC_ONE, "kept");
    let output = epic.install(&["update", "dlc-game", "--repair", "--yes"]);
    assert_eq!(
        warning(&output),
        "warning: Couldn't repair Dlc Game Extra One Content: Legendary didn't repair Dlc Game Extra One Content: it stopped before fetching what its check found. The game was repaired without it."
    );
}
