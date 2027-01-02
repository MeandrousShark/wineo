//! Checks over core's source and catalogs.

use std::fs;
use std::path::Path;

use wineo_l10n::check;

use crate::text::CATALOGS;

const NONE: Vec<String> = Vec::new();

fn source() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

#[test]
fn every_catalog_is_whole() {
    assert_eq!(check::core_catalogs(CATALOGS), NONE);
}

#[test]
fn every_catalog_file_is_listed() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let mut files = Vec::new();
    for folder in fs::read_dir(locales).unwrap() {
        let folder = folder.unwrap();
        let tag = folder.file_name().into_string().unwrap();
        for file in fs::read_dir(folder.path()).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            files.push(format!("{tag}/{name}"));
        }
    }
    files.sort();
    let mut listed: Vec<&str> = CATALOGS.iter().map(|catalog| catalog.file).collect();
    listed.sort();
    assert_eq!(listed, files);
}

#[test]
fn every_call_gives_its_message_what_it_takes() {
    assert_eq!(check::texts(&[&source()], CATALOGS), NONE);
}

#[test]
fn every_message_is_made_where_its_call_is_checked() {
    assert_eq!(check::untold_texts(&[&source()]), NONE);
}

/// What another language couldn't word stays out of core, but for what
/// `plain_english.txt` lists.
#[test]
fn nothing_is_made_from_an_english_string() {
    let allowed = include_str!("plain_english.txt");
    assert_eq!(check::plain_english(&[&source()], allowed), NONE);
}

/// A size or a big count that's written out already would read the same in
/// every language, but for what `finished_sizes.txt` lists.
#[test]
fn no_message_holds_a_finished_size() {
    let allowed = include_str!("finished_sizes.txt");
    let problems = check::finished_sizes(&[&source()], "text.rs", CATALOGS, allowed);
    assert_eq!(problems, NONE);
}

#[test]
fn no_id_is_a_shared_word_too() {
    assert_eq!(check::distinct(&[CATALOGS, wineo_l10n::SHARED]), NONE);
}

/// A new error type gets a line in `layers.rs`, or another language would
/// show its text with nobody having decided how it reads. wineo-gog's count,
/// since core passes them on.
#[test]
fn every_error_type_is_known() {
    let gog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wineo-gog/src");
    let mut found = Vec::new();
    for (name, source) in [("wineo_core", source()), ("wineo_gog", gog)] {
        let types = check::error_types(&source);
        assert!(types.len() > 1, "{name}: {types:?}");
        found.extend(types.iter().map(|path| format!("{name}::{path}")));
    }
    found.sort();
    let mut known = crate::text::layers::known_types();
    known.sort();
    assert_eq!(known, found);
}

/// The most messages, in a thousand, Engwish may leave as en-US has them. The
/// list is the real check, and this only catches it growing.
const MOST_SAME_ENGWISH: usize = 135;

#[test]
fn engwish_reads_differently_unless_the_message_is_listed() {
    let listed = include_str!("same_as_english_engwish.txt");
    let problems = check::same_as_english(CATALOGS, "en-x-engwish", listed, MOST_SAME_ENGWISH);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn no_message_about_a_loss_has_a_face_and_every_face_ends_a_sentence() {
    assert_eq!(check::faces(CATALOGS, ""), Vec::<String>::new());
}
