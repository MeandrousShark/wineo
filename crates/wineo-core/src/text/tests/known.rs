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
fn no_id_is_a_shared_word_too() {
    assert_eq!(check::distinct(&[CATALOGS, wineo_l10n::SHARED]), NONE);
}

/// A new error type gets a line in `layers.rs`, or another language would
/// show its text with nobody having decided how it reads.
#[test]
fn every_error_type_is_known() {
    let mut found = check::error_types(&[&source()]);
    // wineo-gog's, which core passes on.
    found.extend(["Error", "ErrorKind", "PasteError"].map(str::to_owned));
    found.sort();
    let mut known: Vec<&str> = crate::text::layers::KNOWN
        .iter()
        .map(|name| name.rsplit("::").next().unwrap().trim())
        // Imported under another name to tell them apart.
        .map(|name| match name {
            "EpicError" => "Error",
            "GogOwnedError" => "LoadError",
            _ => name,
        })
        .collect();
    known.sort();
    assert_eq!(known, found);
}
