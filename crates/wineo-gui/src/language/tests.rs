use std::path::Path;

use wineo_l10n::check;

use super::*;

fn source() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
}

#[test]
fn every_catalog_parses_and_pirate_english_has_every_message() {
    assert_eq!(check::catalogs(CATALOGS), Vec::<String>::new());
}

#[test]
fn every_message_the_app_names_exists_and_every_one_is_used() {
    assert_eq!(check::usage(&[source()], CATALOGS), Vec::<String>::new());
}

/// Call sites name the app's wrapper as `tr!`, so the usage check reads them
/// as it reads the library's.
#[test]
fn the_usage_check_sees_a_misspelled_id_through_the_wrapper() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("main.rs"),
        "use crate::language::tr;\nfn shown() -> String { tr!(\"tray-opne\") }\n",
    )
    .unwrap();
    let problems = check::usage(&[root.path()], CATALOGS);
    assert!(
        problems
            .iter()
            .any(|problem| problem.ends_with("main.rs:2: en-US has no message tray-opne")),
        "{problems:?}"
    );
}

#[test]
fn the_wrapper_registers_the_app_catalogs_before_its_first_message() {
    // Whichever test runs first, the app's own message comes back, not
    // its id.
    assert_eq!(tr!("tray-quit"), "Quit");
    register();
    assert_eq!(tr!("tray-quit"), "Quit");
}

#[test]
fn pirate_english_is_one_with_language_away() {
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(tr!("tray-quit"), "Abandon ship");
        assert_eq!(key(), "en-x-pirate");
    });
    assert_eq!(key(), "en-US");
}

#[test]
fn only_a_variable_naming_a_shipped_language_overrides_the_setting() {
    assert!(!Env::default().overrides());
    assert!(Env::of(&[(VARIABLE, "en-x-pirate")]).overrides());
    assert!(Env::of(&[(VARIABLE, "en-GB")]).overrides());
    assert!(!Env::of(&[(VARIABLE, "")]).overrides());
    assert!(!Env::of(&[(VARIABLE, "pirate_speak")]).overrides());
    assert!(!Env::of(&[(VARIABLE, "x-klingon")]).overrides());
    assert!(!Env::of(&[("LANG", "en_US.UTF-8")]).overrides());
}

#[test]
fn a_switch_in_a_test_only_records_it() {
    switch(wineo_l10n::find("en-x-pirate").unwrap());
    assert_eq!(live::take(), ["en-x-pirate"]);
    assert_eq!(key(), "en-US");
    assert_eq!(tr!("tray-quit"), "Quit");
}
