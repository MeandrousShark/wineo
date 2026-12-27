//! `wineo update --check` against a fake GOG, and the rest of the command
//! line it shares with applying updates.

use crate::common;

use common::gog_api::{self, CODE, GogApi, installer, owned_game, product, success_address};
use common::gog_world::{DISCO, RIMWORLD, RIMWORLD_DLC};
use common::pty::Pty;
use common::{Fixture, assert_success, stderr, stdout};
use serde_json::{Value, json};

fn logged_in(f: &Fixture, api: &GogApi) {
    let mut command = f.gog_command(api);
    command.args(["import", "gog", "--login"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Address: ");
    pty.send(&success_address(CODE));
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
}

/// RimWorld, with an update for the game and one of its two DLC, owned and
/// imported, and a Windows game from Galaxy at its latest build.
fn world() -> (Fixture, GogApi) {
    let f = Fixture::new();
    f.heroic_gog();
    let rimworld = f.heroic_rimworld();
    f.gog_environment(
        "rimworld",
        &rimworld,
        RIMWORLD,
        "1.6.4871 rev588",
        &[
            (RIMWORLD_DLC[0], Some("1.6.4871 rev588")),
            (RIMWORLD_DLC[1], None),
        ],
    );
    let api = GogApi::with_library(
        vec![owned_game(RIMWORLD, "RimWorld", true, false)],
        vec![product(
            RIMWORLD,
            "RimWorld",
            &[installer("linux", "en", "1.6.4900 rev600")],
            &[
                product(
                    RIMWORLD_DLC[0],
                    "Royalty",
                    &[installer("linux", "en", "1.6.4900 rev600")],
                    &[],
                ),
                product(
                    RIMWORLD_DLC[1],
                    "Ideology",
                    &[installer("linux", "en", "1.6.4900 rev600")],
                    &[],
                ),
            ],
        )],
    );
    logged_in(&f, &api);
    (f, api)
}

/// Adds Disco Elysium as a Windows game from Galaxy that is up to date.
fn disco(f: &Fixture, api: &GogApi) {
    let folder = f.heroic_disco(json!({"type": "wine", "name": "System", "bin": "wine"}));
    let config = f.config_dir().join("environments/disco.toml");
    std::fs::write(
        config,
        format!(
            "gog_id = \"{DISCO}\"\nrunner = \"wine\"\nprefix = \"{}\"\n\n[targets.game]\nexe = \"{}\"\n",
            f.root.path().join("Prefixes/Disco").display(),
            folder.join("Disco Elysium.exe").display()
        ),
    )
    .unwrap();
    use wineo_core::gog::folder::{
        Committed, FolderLock, FolderState, Platform, Product, ProductStatus, Track,
    };
    let state = FolderState {
        committed: Some(Committed {
            source: None,
            gog_id: DISCO,
            platform: Platform::Windows,
            language: "en-US".to_owned(),
            track: Track::Galaxy,
            products: vec![Product {
                reported_language: None,
                id: DISCO,
                version: None,
                build: Some("59781086834418085".to_owned()),
                language: None,
                status: ProductStatus::Installed,
            }],
            files: Vec::new(),
        }),
        ..FolderState::new(
            std::fs::canonicalize(&folder).unwrap(),
            Some("disco".to_owned()),
        )
    };
    FolderLock::exclusive(&f.paths(), &state.folder, &|| false)
        .unwrap()
        .write(&state)
        .unwrap();
    api.with(|config| {
        config.products.insert(
            DISCO,
            product(
                DISCO,
                "Disco Elysium",
                &[installer("windows", "en-US", "1")],
                &[],
            ),
        );
        config.builds.insert(
            DISCO,
            gog_api::builds(&[("59781086834418086", None), ("59781086834418085", None)]),
        );
    });
}

#[test]
fn check_lists_a_game_with_an_update_and_its_dlc() {
    let (f, api) = world();
    let out = f.gog(&api, &["update", "--check"]);
    assert_success(&out);
    let text = stdout(&out);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0].split_whitespace().collect::<Vec<_>>(),
        ["NAME", "INSTALLED", "AVAILABLE", "STATE"]
    );
    let row = lines[1];
    for part in [
        "rimworld",
        "1.6.4871 rev588",
        "1.6.4900 rev600",
        "update available",
    ] {
        assert!(row.contains(part), "{text}");
    }
    // Only the DLC that differ or aren't known are listed, indented.
    assert!(
        lines.contains(&"  DLC Royalty (1233017772): 1.6.4871 rev588 -> 1.6.4900 rev600"),
        "{text}"
    );
    assert!(
        lines.contains(&"  DLC Ideology (1827857764): version unknown"),
        "{text}"
    );
    assert_eq!(stderr(&out), "");
}

#[test]
fn check_names_one_game_and_shows_a_galaxy_updates_version_names() {
    let (f, api) = world();
    disco(&f, &api);
    let out = f.gog(&api, &["update", "--check", "disco"]);
    assert_success(&out);
    let text = stdout(&out);
    let row = text.lines().nth(1).unwrap();
    for part in [
        "disco",
        "v59781086834418085",
        "v59781086834418086",
        "update available",
    ] {
        assert!(row.contains(part), "{text}");
    }
    assert!(!text.contains("rimworld"), "{text}");

    let all = f.gog(&api, &["update", "--check", "--all"]);
    assert_success(&all);
    let text = stdout(&all);
    assert!(
        text.contains("rimworld") && text.contains("disco"),
        "{text}"
    );
}

#[test]
fn check_leaves_a_galaxy_game_with_no_generation_2_build_to_its_installers() {
    let (f, api) = world();
    f.galaxy_game_without_a_build(&api);
    let out = f.gog(&api, &["update", "--check", "disco"]);
    assert_success(&out);
    let text = stdout(&out);
    assert!(text.contains("update on GOG"), "{text}");
    assert!(
        text.contains(
            "  GOG has no Galaxy build of this game that wineo can update. Move it to offline installers with: wineo update disco --reinstall --track installer\n"
        ),
        "{text}"
    );
    let out = f.gog(&api, &["update", "--check", "disco", "--json"]);
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    let env = &json["environments"][0];
    assert_eq!(env["update"], "galaxy");
    assert_eq!(env["reason"], "galaxy");
    assert_eq!(env["applicable"], false);
    assert_eq!(env["available"], Value::Null);
    assert_eq!(env["installed"], "59781086834418085");
}

#[test]
fn check_json_has_the_plans_shape() {
    let (f, api) = world();
    disco(&f, &api);
    let out = f.gog(&api, &["update", "--check", "--json"]);
    assert_success(&out);
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["errors"], json!([]));
    assert_eq!(
        json["environments"],
        json!([
            {
                "name": "disco", "id": DISCO.to_string(), "store": "gog", "track": "galaxy",
                "installed": "59781086834418085", "available": "59781086834418086",
                "branch": null, "pinned": null, "update": "available", "applicable": true, "reason": null,
                "unfinished": false, "dlc": [],
            },
            {
                "name": "rimworld", "id": RIMWORLD.to_string(), "store": "gog", "track": "installer",
                "installed": "1.6.4871 rev588", "available": "1.6.4900 rev600",
                "branch": null, "pinned": null, "update": "available", "applicable": true, "reason": null,
                "unfinished": false,
                "dlc": [
                    {"id": RIMWORLD_DLC[0].to_string(), "title": "Royalty", "state": "available"},
                    {"id": RIMWORLD_DLC[1].to_string(), "title": "Ideology", "state": "unknown"},
                ],
            },
        ])
    );

    let one = f.gog(&api, &["update", "--check", "rimworld", "--json"]);
    assert_success(&one);
    let one: Value = serde_json::from_str(&stdout(&one)).unwrap();
    assert_eq!(one["environments"].as_array().unwrap().len(), 1);
    assert_eq!(one["environments"][0]["name"], "rimworld");
}

#[test]
fn a_game_that_cant_be_checked_exits_1_with_the_rest() {
    let (f, api) = world();
    disco(&f, &api);
    api.with(|config| {
        config.product_status.insert(DISCO, 500);
    });
    let out = f.gog(&api, &["update", "--check", "--json", "--refresh"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["environments"].as_array().unwrap().len(), 1);
    assert_eq!(json["environments"][0]["name"], "rimworld");
    assert_eq!(json["errors"][0]["name"], "disco");
    assert_eq!(json["errors"][0]["id"], DISCO.to_string());
    assert!(
        json["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("500")
    );

    let text = f.gog(&api, &["update", "--check", "--refresh"]);
    assert_eq!(text.status.code(), Some(1));
    assert!(stdout(&text).contains("rimworld"));
    assert!(
        stderr(&text).contains("Failed disco: "),
        "{}",
        stderr(&text)
    );

    // A named game has no partial result to print.
    let named = f.gog(&api, &["update", "--check", "disco", "--json", "--refresh"]);
    assert_eq!(named.status.code(), Some(1));
    assert_eq!(stdout(&named), "");
    assert!(stderr(&named).contains("error: "), "{}", stderr(&named));
}

#[test]
fn check_says_to_log_in_when_logged_out() {
    let f = Fixture::new();
    let api = GogApi::start();
    for args in [&["update", "--check"][..], &["update", "--check", "--json"]] {
        let out = f.gog(&api, args);
        assert_eq!(out.status.code(), Some(1));
        assert!(
            stderr(&out).contains("error: Log in to GOG first: wineo import gog --login."),
            "{}",
            stderr(&out)
        );
        assert_eq!(stdout(&out), "");
    }
}

#[test]
fn check_refuses_environments_that_are_not_gog_games() {
    let (f, api) = world();
    f.environment("plain", "");
    let out = f.gog(&api, &["update", "--check", "plain"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("plain doesn't track a GOG game."),
        "{}",
        stderr(&out)
    );
    let missing = f.gog(&api, &["update", "--check", "nope"]);
    assert_eq!(missing.status.code(), Some(1));
}

#[test]
fn check_refuses_a_portable_folder() {
    let (f, api) = world();
    let portable = f.root.path().join("portable");
    let out = f
        .gog_command(&api)
        .arg("--portable")
        .arg(&portable)
        .args(["update", "--check"])
        .output()
        .unwrap();
    let out = common::gog_api::checked(out);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out)
            .contains("GOG and Epic games live in the host library. Run this without --portable."),
        "{}",
        stderr(&out)
    );
}

#[test]
fn check_with_no_gog_games_says_so() {
    let f = Fixture::new();
    let api = GogApi::start();
    logged_in(&f, &api);
    let out = f.gog(&api, &["update", "--check"]);
    assert_success(&out);
    assert_eq!(stdout(&out), "No GOG games to check.\n");
    let json = f.gog(&api, &["update", "--check", "--json"]);
    assert_success(&json);
    assert_eq!(
        stdout(&json),
        "{\"environments\":[],\"errors\":[],\"warnings\":[]}\n"
    );
}

#[test]
fn the_command_line_rejects_what_cant_go_together() {
    let f = Fixture::new();
    for args in [
        &["update", "rimworld", "--all"][..],
        &["update", "--check", "--reinstall"],
        &["update", "--json"],
        &["update", "--all", "--json"],
    ] {
        let out = f.run_at_home(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
    }
}

#[test]
fn names_complete_to_the_environments_that_record_a_gog_game() {
    let (f, _api) = world();
    f.environment("plain", "");
    f.environment("rimmed", "");
    let out = f
        .wineo()
        .env("COMPLETE", "fish")
        .env("_CLAP_COMPLETE_INDEX", "2")
        .args(["--", "wineo", "update", "ri"])
        .output()
        .unwrap();
    assert_success(&out);
    let text = stdout(&out);
    assert!(
        text.lines()
            .any(|line| line.split('\t').next() == Some("rimworld")),
        "{text}"
    );
    assert!(
        !text.contains("rimmed") && !text.contains("plain"),
        "{text}"
    );
}

#[test]
fn a_saved_copy_standing_in_gives_a_warning_in_text_and_json() {
    let (f, api) = world();
    assert_success(&f.gog(&api, &["update", "--check"]));
    api.with(|config| {
        config.product_status.insert(RIMWORLD, 500);
    });

    let out = f.gog(&api, &["update", "--check", "--json", "--refresh"]);
    assert_success(&out);
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    let warnings = json["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let warning = warnings[0].as_str().unwrap();
    assert!(
        warning.starts_with("Couldn't refresh GOG product details: "),
        "{warning}"
    );
    assert!(
        stderr(&out).contains(&format!("warning: {warning}")),
        "{}",
        stderr(&out)
    );
    assert_eq!(json["environments"].as_array().unwrap().len(), 1);

    let text = f.gog(&api, &["update", "--check", "--refresh"]);
    assert_success(&text);
    assert!(stderr(&text).contains("warning: Couldn't refresh GOG product details: "));
}

#[test]
fn an_interrupted_update_is_pointed_out() {
    let (f, api) = world();
    let folder = f.root.path().join("Games/Mid");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        f.config_dir().join("environments/mid.toml"),
        format!(
            "kind = \"native\"\ngog_id = \"{RIMWORLD}\"\n\n[targets.game]\nexe = \"{}\"\n",
            folder.join("start.sh").display()
        ),
    )
    .unwrap();
    f.gog_folder(&folder, Some("mid"), RIMWORLD, true);
    let out = f.gog(&api, &["update", "--check", "mid"]);
    assert_success(&out);
    assert!(
        stdout(&out).contains("\n  Finish the interrupted update with: wineo update mid\n"),
        "{}",
        stdout(&out)
    );

    let out = f.gog(&api, &["update", "--check", "--json", "mid"]);
    assert_success(&out);
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["environments"][0]["unfinished"], true, "{json}");
}

const BIOTECH: u64 = 1826322804;

/// GOG lists Biotech as a third RimWorld DLC, which the folder has no record
/// of, with every installer at `version`.
fn biotech(api: &GogApi, version: &str) {
    api.with(|config| {
        config.products.insert(
            RIMWORLD,
            product(
                RIMWORLD,
                "RimWorld",
                &[installer("linux", "en", version)],
                &[
                    product(
                        RIMWORLD_DLC[0],
                        "Royalty",
                        &[installer("linux", "en", version)],
                        &[],
                    ),
                    product(
                        RIMWORLD_DLC[1],
                        "Ideology",
                        &[installer("linux", "en", version)],
                        &[],
                    ),
                    product(
                        BIOTECH,
                        "Biotech",
                        &[installer("linux", "en", version)],
                        &[],
                    ),
                ],
            ),
        );
    });
}

#[test]
fn check_json_lists_newly_owned_dlc_as_not_installed() {
    let (f, api) = world();
    biotech(&api, "1.6.4900 rev600");
    api.with(|config| {
        config.owned_ids = Some(vec![RIMWORLD, RIMWORLD_DLC[0], RIMWORLD_DLC[1], BIOTECH]);
    });
    let out = f.gog(&api, &["update", "--check", "--json"]);
    assert_success(&out);
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["warnings"], json!([]));
    assert_eq!(
        json["environments"][0]["dlc"][2],
        json!({"id": BIOTECH.to_string(), "title": "Biotech", "state": "not_installed"})
    );
}

#[test]
fn an_up_to_date_game_still_says_its_dlc_ownership_couldnt_be_told() {
    let (f, api) = world();
    // Everything installed matches GOG; the owned ids list is a 404.
    biotech(&api, "1.6.4871 rev588");
    let warning = "warning: Couldn't check which DLC you own";

    let out = f.gog(&api, &["update", "rimworld", "--yes"]);
    assert_success(&out);
    assert_eq!(stdout(&out).trim(), "Up to date.");
    assert!(stderr(&out).contains(warning), "{}", stderr(&out));

    let out = f.gog(&api, &["update", "--all", "--yes"]);
    assert_success(&out);
    assert!(
        stdout(&out).contains("Nothing to update."),
        "{}",
        stdout(&out)
    );
    assert!(
        stderr(&out).contains("warning: rimworld: Couldn't check which DLC you own"),
        "{}",
        stderr(&out)
    );
}

mod english_text;
