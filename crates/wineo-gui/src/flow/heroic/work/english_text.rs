//! What a Heroic import says when core refuses, pinned before plan 0084
//! (see `crate::english_text`).

use std::fs;

use super::*;
use crate::english_text::Home;

/// Only the top of the error is shown, so a config that can't be parsed
/// doesn't say where.
#[test]
fn an_import_that_cant_start_shows_the_top_of_its_error() {
    let home = Home::new();
    fs::write(home.paths.global_config(), "stop_timeout = [\n").unwrap();
    let error = batch_options(&home.paths).unwrap_err();
    assert_eq!(home.fixed(&error), "invalid config /CONFIG/config.toml");
    fs::write(home.paths.global_config(), "[epic]\nnope = 1\n").unwrap();
    let error = batch_options(&home.paths).unwrap_err();
    assert_eq!(
        home.fixed(&error),
        "invalid config /CONFIG/config.toml: TOML parse error at line 2, column 1\n  |\n2 | nope = 1\n  | ^^^^\nunknown field `nope`, expected `legendary`\nA newer version of wineo may have written it; update wineo or remove the key."
    );
    fs::remove_file(home.paths.global_config()).unwrap();
    fs::remove_dir(home.paths.default_runner_root()).unwrap();
    fs::write(home.paths.default_runner_root(), "").unwrap();
    let error = batch_options(&home.paths).unwrap_err();
    assert_eq!(home.fixed(&error), "failed to read /RUNNERS");
}

#[test]
fn a_poster_that_cant_be_stored_is_a_note() {
    let home = Home::new();
    let poster = BatchPoster {
        path: home.path().join("poster.png"),
        decoded: true,
    };
    let note = store_heroic_poster(&home.paths, "missing", "app", Some(&poster), None);
    assert_eq!(
        home.fixed(&note.unwrap()),
        "Heroic poster: environment `missing` does not exist"
    );
    let error = wineo_core::Error::Io {
        context: "failed to read /a {b}".into(),
        source: std::io::Error::from_raw_os_error(2),
    };
    assert_eq!(poster_failed(error), "Heroic poster: failed to read /a {b}");
}

#[test]
fn heroics_playtime_says_why_it_wasnt_kept() {
    assert_eq!(playtime_note(&Playtime::Imported), None);
    assert_eq!(
        playtime_note(&Playtime::Unreadable("one: two".into())).unwrap(),
        "Heroic playtime could not be read: one: two"
    );
    assert_eq!(
        playtime_note(&Playtime::NotRecorded("one: two".into())).unwrap(),
        "Heroic playtime could not be recorded: one: two"
    );
}
