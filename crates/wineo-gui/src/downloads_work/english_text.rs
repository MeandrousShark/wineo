//! What Downloads says about builds and the configs that use them, pinned
//! before plan 0084 (see `crate::english_text`).

use std::fs;
use std::io::Read;

use anyhow::Context;

use super::*;
use crate::english_text::Home;

/// Read from real files, whose excerpts keep the braces and a path that only
/// starts like the home.
#[test]
fn a_skipped_config_is_one_line_with_its_path() {
    let home = Home::new();
    home.runner("wine-1");
    let near = format!("{}2/a {{x}}", home.path().display());
    home.config("game", &format!("nope  = '{near}'\n"));
    fs::create_dir_all(home.paths.templates_dir()).unwrap();
    fs::write(home.paths.templates_dir().join("mine.toml"), "runner = [\n").unwrap();
    let snapshot = read(&home.paths).unwrap();
    let shown: Vec<String> = snapshot
        .warnings
        .iter()
        .map(|text| home.fixed(text))
        .collect();
    assert_eq!(
        shown,
        [
            "Skipped ~CONFIG/environments/game.toml: invalid config ~CONFIG/environments/game.toml: TOML parse error at line 1, column 1 | 1 | nope = '/HOME2/a {x}' | ^^^^ unknown field `nope`, expected one of `schema_version`, `kind`, `prefix`, `runner`, `arch`, `gamemode`, `wayland`, `mangohud`, `gamescope`, `hooks`, `gameid`, `store`, `dxvk`, `vkd3d`, `heroic_id`, `gog_id`, `epic_id`, `tags`, `winetricks`, `env`, `targets`, `launcher`, `app_id`, `title`, `desktop`, `emulation` A newer version of wineo may have written it; update wineo or remove the key.",
            "Skipped ~CONFIG/templates/mine.toml: invalid config ~CONFIG/templates/mine.toml: TOML parse error at line 1, column 11 | 1 | runner = [ | ^ unclosed array, expected `]`"
        ]
    );
}

/// Each build reads every config, so each warning comes once a build.
#[test]
fn warnings_are_sorted_and_said_once() {
    let home = Home::new();
    for name in ["wine-1", "wine-2"] {
        home.runner(name);
    }
    home.config("zed", "runner = [\n");
    home.config("abe", "nope = 1\n");
    let snapshot = read(&home.paths).unwrap();
    assert_eq!(snapshot.builds.len(), 2);
    let shown: Vec<String> = snapshot
        .warnings
        .iter()
        .map(|warning| home.fixed(warning))
        .collect();
    assert_eq!(
        shown,
        [
            "Skipped ~CONFIG/environments/abe.toml: invalid config ~CONFIG/environments/abe.toml: TOML parse error at line 1, column 1 | 1 | nope = 1 | ^^^^ unknown field `nope`, expected one of `schema_version`, `kind`, `prefix`, `runner`, `arch`, `gamemode`, `wayland`, `mangohud`, `gamescope`, `hooks`, `gameid`, `store`, `dxvk`, `vkd3d`, `heroic_id`, `gog_id`, `epic_id`, `tags`, `winetricks`, `env`, `targets`, `launcher`, `app_id`, `title`, `desktop`, `emulation` A newer version of wineo may have written it; update wineo or remove the key.",
            "Skipped ~CONFIG/environments/zed.toml: invalid config ~CONFIG/environments/zed.toml: TOML parse error at line 1, column 11 | 1 | runner = [ | ^ unclosed array, expected `]`"
        ]
    );
}

#[test]
fn a_build_that_cant_be_deleted_says_why() {
    let home = Home::new();
    let name = "wine-1";
    home.runner(name);
    home.config(
        "game",
        &format!("prefix = '/p'\nrunner = '{name}'\narch = 'win64'\n"),
    );
    let refused = |build: &Build| home.fixed(&remove(&home.paths, build).unwrap_err());
    let mut build = Build::new(Kind::Runner, name);
    assert_eq!(refused(&build), "wine-1 is used by game.");
    assert_eq!(
        refused(&Build::new(Kind::Dxvk, "nope")),
        "dxvk build `nope` is not installed, and nothing is installed in ~DXVK\nGet one with: wineo dxvk download"
    );
    build.launcher = Some(wineo_core::external_runners::Source::Heroic);
    assert_eq!(refused(&build), "wine-1 belongs to Heroic.");
    assert_eq!(
        home.fixed(&size(&home.paths, &build).unwrap_err()),
        "wine-1 belongs to Heroic."
    );
}

#[test]
fn a_broken_global_config_is_shown_whole() {
    let home = Home::new();
    fs::write(home.paths.global_config(), "stop_timeout = [\n").unwrap();
    assert_eq!(
        home.fixed(&read(&home.paths).unwrap_err()),
        "invalid config ~CONFIG/config.toml: TOML parse error at line 1, column 17\n  |\n1 | stop_timeout = [\n  |                 ^\nunclosed array, expected `]`\n"
    );
}

struct Offline;

impl Transport for Offline {
    fn get(&self, _url: &str) -> anyhow::Result<Box<dyn Read>> {
        Err(std::io::Error::from_raw_os_error(2)).context("GitHub is {away}")
    }
}

#[test]
fn a_failed_check_names_what_it_was_for_and_its_whole_reason() {
    let home = Home::new();
    home.proton("GE-Proton9-1");
    let client = Client::with_transport(Offline);
    assert_eq!(
        list(&client, Provider::Dxvk, 1).unwrap_err().to_string(),
        "GitHub is {away}: No such file or directory (os error 2)"
    );
    let checked = check_builds(&client, &home.paths, &Token::new());
    let errors: Vec<String> = checked.errors.iter().map(|text| text.to_string()).collect();
    assert_eq!(
        errors,
        ["Couldn't check GE-Proton: GitHub is {away}: No such file or directory (os error 2)"]
    );
}
