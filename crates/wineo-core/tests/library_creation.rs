use std::ffi::OsString;
use std::fs;

use wineo_core::clone;
use wineo_core::config::GlobalConfig;
use wineo_core::environment::Environment;
use wineo_core::library;
use wineo_core::paths::Paths;
use wineo_core::trash;

#[path = "common/test_script.rs"]
mod test_script;

fn paths(root: &std::path::Path) -> Paths {
    let home = root.to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
        .unwrap()
}

fn create(paths: &Paths) -> Vec<String> {
    let mut warnings = Vec::new();
    Environment::create_native(
        paths,
        &GlobalConfig::default(),
        "hades",
        None,
        false,
        |warning| warnings.push(warning.to_string()),
    )
    .unwrap();
    warnings
}

// The refusal's own sentence is left out of warnings; the file's parse error
// is what says why.
fn cause(error: &wineo_core::error::Error) -> String {
    let source = std::error::Error::source(error).unwrap();
    format!(
        "it can't be read: {}",
        wineo_core::error::chain(source).trim_end()
    )
}

fn starred_library(paths: &Paths) -> Vec<u8> {
    create(paths);
    library::set_favorite(paths, "hades", true).unwrap();
    library::set_hidden(paths, "hades", true).unwrap();
    fs::read(paths.library_file()).unwrap()
}

#[test]
fn failed_cleanup_then_readable_name_reuse_replaces_stale_entry() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    let mut broken = starred_library(&paths);
    broken.extend_from_slice(b"\n[broken\n");
    fs::write(paths.library_file(), &broken).unwrap();
    let expected_error = cause(&library::fresh(&paths, "hades").unwrap_err());

    let removed = trash::remove(&paths, "hades", false).unwrap();
    assert!(
        removed
            .warnings
            .iter()
            .any(|warning| warning.to_string().contains(&expected_error))
    );
    assert_eq!(fs::read(paths.library_file()).unwrap(), broken);

    fs::write(
        paths.library_file(),
        &broken[..broken.len() - b"\n[broken\n".len()],
    )
    .unwrap();
    assert!(create(&paths).is_empty());
    let entry = &library::load(&paths).environments["hades"];
    assert!(!entry.favorite);
    assert!(!entry.hidden);
    assert!(entry.added.is_some());
}

#[test]
fn reuse_while_library_is_broken_retains_old_flags_after_repair() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    let valid = starred_library(&paths);
    let old_added = library::load(&paths).environments["hades"].added;
    let mut broken = valid.clone();
    broken.extend_from_slice(b"\n[broken\n");
    fs::write(paths.library_file(), &broken).unwrap();
    let expected_error = cause(&library::fresh(&paths, "hades").unwrap_err());

    let removed = trash::remove(&paths, "hades", false).unwrap();
    assert!(
        removed
            .warnings
            .iter()
            .any(|warning| warning.to_string().contains(&expected_error))
    );
    let warnings = create(&paths);
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0],
        format!(
            "Can't update library.toml: {expected_error}. hades may show an old star, hidden flag, progress, notes, or Steam number once it can be read."
        )
    );
    assert!(!warnings[0].contains("Can't save"), "{warnings:?}");
    assert!(!warnings[0].contains(".:"), "{warnings:?}");
    assert_eq!(fs::read(paths.library_file()).unwrap(), broken);

    fs::write(paths.library_file(), valid).unwrap();
    let entry = &library::load(&paths).environments["hades"];
    assert!(entry.favorite);
    assert!(entry.hidden);
    assert_eq!(entry.added, old_added);

    let removed = trash::remove(&paths, "hades", false).unwrap();
    let manifest =
        fs::read_to_string(paths.trash_dir().join(removed.id).join("manifest.toml")).unwrap();
    assert!(manifest.contains("favorite = true"));
    assert!(manifest.contains("hidden = true"));
}

#[test]
fn native_clone_starts_fresh_and_warns_if_library_is_broken() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    create(&paths);
    library::set_favorite(&paths, "hades", true).unwrap();
    library::set_hidden(&paths, "hades", true).unwrap();
    let review = clone::inspect_native(&paths, "hades", "copy").unwrap();
    let mut warnings = Vec::new();
    clone::execute_native(&paths, &review, |warning| {
        warnings.push(warning.to_string())
    })
    .unwrap();
    assert!(warnings.is_empty());
    let entry = &library::load(&paths).environments["copy"];
    assert!(!entry.favorite);
    assert!(!entry.hidden);
    assert!(entry.added.is_some());

    let mut broken = fs::read(paths.library_file()).unwrap();
    broken.extend_from_slice(b"\n[broken\n");
    fs::write(paths.library_file(), &broken).unwrap();
    let expected_error = cause(&library::fresh(&paths, "another").unwrap_err());
    let review = clone::inspect_native(&paths, "hades", "another").unwrap();
    clone::execute_native(&paths, &review, |warning| {
        warnings.push(warning.to_string())
    })
    .unwrap();
    assert!(paths.environment_config("another").exists());
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains(&expected_error));
    assert_eq!(fs::read(paths.library_file()).unwrap(), broken);
}

#[test]
fn newer_library_warning_names_the_newer_wineo_not_a_repair() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
    fs::write(paths.library_file(), "schema_version = 2\n").unwrap();
    let warnings = create(&paths);
    assert_eq!(
        warnings,
        [
            "Can't update library.toml: library.toml was written by a newer wineo; update wineo to use it. hades may show an old star, hidden flag, progress, notes, or Steam number once it can be read."
        ]
    );
}

fn set_notes(paths: &Paths, name: &str, notes: &str) {
    let added = library::load(paths).environments[name].added;
    let saved = library::replace_notes_for(paths, name, added, notes).unwrap();
    assert_eq!(saved, library::Guarded::Set(true));
}

const NOTES: &str = "stuck on the \"third\" boss\nand then some";

/// A library entry for `name` with notes, progress, and a star, whose
/// environment is gone.
fn stray(paths: &Paths, name: &str) {
    let entry = library::Entry {
        favorite: true,
        progress: Some(library::Progress::Playing),
        notes: Some(std::sync::Arc::from(NOTES)),
        ..library::Entry::default()
    };
    library::put(paths, name, Some(&entry)).unwrap();
}

fn saved_files(paths: &Paths) -> Vec<(std::path::PathBuf, String)> {
    match fs::read_dir(paths.restore_notes_dir()) {
        Ok(entries) => entries
            .map(|entry| {
                let path = entry.unwrap().path();
                (path.clone(), fs::read_to_string(path).unwrap())
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// The one warning, naming the one file that holds the stray's notes, and
/// the new entry starting with neither progress nor notes.
fn assert_notes_saved(paths: &Paths, name: &str, warnings: &[String]) {
    let files = saved_files(paths);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(files[0].1, format!("{NOTES}\n"));
    assert_eq!(
        warnings,
        [format!(
            "The name {name} had notes from an environment that's gone. They're saved in {}.",
            files[0].0.display()
        )]
    );
    let entry = &library::load(paths).environments[name];
    assert_eq!(entry.progress, None);
    assert_eq!(entry.notes, None);
    assert!(!entry.favorite);
    assert!(entry.id.is_some());
}

#[test]
fn a_new_environment_over_a_stray_with_notes_saves_them() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    stray(&paths, "hades");
    let warnings = create(&paths);
    assert_notes_saved(&paths, "hades", &warnings);
}

#[test]
fn a_new_environment_over_a_stray_without_notes_says_nothing() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    library::set_favorite(&paths, "hades", true).unwrap();
    assert!(create(&paths).is_empty());
    assert!(!paths.restore_notes_dir().exists());
}

#[test]
fn creating_over_an_existing_environment_is_refused_and_keeps_its_notes() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    create(&paths);
    set_notes(&paths, "hades", "mine");
    let before = fs::read(paths.library_file()).unwrap();
    let error = Environment::create_native(
        &paths,
        &GlobalConfig::default(),
        "hades",
        None,
        false,
        |_| {},
    )
    .map(|_| ())
    .unwrap_err();
    assert!(
        matches!(error, wineo_core::Error::EnvironmentExists(_)),
        "{error}"
    );
    assert_eq!(fs::read(paths.library_file()).unwrap(), before);
    assert!(!paths.restore_notes_dir().exists());
}

#[test]
fn a_registered_native_environment_over_a_stray_with_notes_saves_them() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    stray(&paths, "hades");
    let mut warnings = Vec::new();
    wineo_core::import::register_native(
        &paths,
        "hades",
        &wineo_core::import::ImportedSettings::default(),
        |warning| warnings.push(warning.to_string()),
    )
    .unwrap();
    assert_notes_saved(&paths, "hades", &warnings);
}

#[test]
fn a_clone_over_a_stray_with_notes_saves_them() {
    let root = test_script::tempdir();
    let paths = paths(root.path());
    create(&paths);
    set_notes(&paths, "hades", "the original's");
    stray(&paths, "copy");
    let review = clone::inspect_native(&paths, "hades", "copy").unwrap();
    let mut warnings = Vec::new();
    clone::execute_native(&paths, &review, |warning| {
        warnings.push(warning.to_string())
    })
    .unwrap();
    assert_notes_saved(&paths, "copy", &warnings);
    // The source keeps its own.
    assert_eq!(
        library::load(&paths).environments["hades"].notes.as_deref(),
        Some("the original's")
    );
}

/// Core's integration tests run with `test-support`, which keeps the
/// CrossOver search off the real `/Applications`.
#[test]
fn integration_tests_never_search_the_real_applications_folders() {
    assert!(wineo_core::test_support::crossover_search_roots().is_empty());
}

/// `test-support` keeps them off the real keyring as well.
#[test]
fn integration_tests_stay_off_the_real_keyring() {
    assert!(wineo_core::test_support::stays_off_the_keyring());
}
