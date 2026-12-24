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
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        json,
        json!({
            "environments": [
                {
                    "applicable": false,
                    "available": null,
                    "branch": null,
                    "dlc": [],
                    "id": "AppOffline",
                    "installed": "0.24",
                    "name": "offline-game",
                    "pinned": null,
                    "reason": "Epic doesn't list AppOffline among your games now.",
                    "store": "epic",
                    "track": null,
                    "unfinished": false,
                    "update": "cant_compare"
                }
            ],
            "errors": [
                {
                    "id": "1094900565",
                    "message": "Couldn't get GOG product details: GOG product request failed: GOG answered with status 500",
                    "name": "rimworld"
                }
            ],
            "warnings": []
        })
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
    let json: Value = serde_json::from_str(&shown(stdout(&output))).unwrap();
    assert_eq!(
        json,
        json!({
            "environments": [],
            "errors": [
                {
                    "id": "AppOffline",
                    "message": "offline-game's Epic record can't be checked: /RECORD isn't a valid Epic game record (invalid key-value pair, expected key).",
                    "name": "offline-game"
                },
                {
                    "id": "1094900565",
                    "message": "Couldn't get GOG product details: GOG product request failed: GOG answered with status 500",
                    "name": "rimworld"
                }
            ],
            "warnings": []
        })
    );
    assert_eq!(epic.sweep(), Vec::<i32>::new());
}
