//! What a check prints when one GOG game fails, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

#[test]
fn a_failed_game_is_named_with_its_whole_reason() {
    let (f, api) = world();
    disco(&f, &api);
    api.with(|config| {
        config.product_status.insert(DISCO, 500);
    });
    let output = f.gog(&api, &["update", "--check", "--refresh"]);
    assert_eq!(
        stdout(&output),
        "NAME      INSTALLED        AVAILABLE        STATE\nrimworld  1.6.4871 rev588  1.6.4900 rev600  update available\n  DLC Royalty (1233017772): 1.6.4871 rev588 -> 1.6.4900 rev600\n  DLC Ideology (1827857764): version unknown\n"
    );
    assert_eq!(
        stderr(&output),
        "Failed disco: Couldn't get GOG product details: GOG product request failed: GOG answered with status 500\n"
    );
    assert_eq!(output.status.code(), Some(1));

    let output = f.gog(&api, &["update", "--check", "--refresh", "--json"]);
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        json,
        json!({
            "environments": [
                {
                    "applicable": true,
                    "available": "1.6.4900 rev600",
                    "branch": null,
                    "dlc": [
                        {
                            "id": "1233017772",
                            "state": "available",
                            "title": "Royalty"
                        },
                        {
                            "id": "1827857764",
                            "state": "unknown",
                            "title": "Ideology"
                        }
                    ],
                    "id": "1094900565",
                    "installed": "1.6.4871 rev588",
                    "name": "rimworld",
                    "pinned": null,
                    "reason": null,
                    "store": "gog",
                    "track": "installer",
                    "unfinished": false,
                    "update": "available"
                }
            ],
            "errors": [
                {
                    "id": "1771589310",
                    "message": "Couldn't get GOG product details: GOG product request failed: GOG answered with status 500",
                    "name": "disco"
                }
            ],
            "warnings": []
        })
    );
    assert_eq!(stderr(&output), "");
    assert_eq!(output.status.code(), Some(1));

    let output = f.gog(&api, &["update", "--check", "disco", "--refresh"]);
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "error: Couldn't get GOG product details: GOG product request failed: GOG answered with status 500\n"
    );
    assert_eq!(output.status.code(), Some(1));
}
