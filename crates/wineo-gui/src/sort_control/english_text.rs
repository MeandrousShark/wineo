//! What a refused library write says, pinned before plan 0084 (see
//! `crate::english_text`).

use std::fs;

use wineo_core::error::Error;
use wineo_core::library::ViewLayout;

use super::*;
use crate::english_text::Home;

#[test]
fn an_unreadable_library_shows_its_own_line_and_not_the_parse_error() {
    let home = Home::new();
    let library = home.paths.library_file();
    fs::write(&library, "schema_version = 1\n[broken\n").unwrap();
    let save = || {
        save(
            &home.paths,
            &rescan::Watch::default(),
            Field::Layout(ViewLayout::List),
        )
        .unwrap_err()
    };
    let refused = save();
    assert_eq!(
        home.fixed(&refused.text),
        "Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup."
    );
    assert!(refused.checkup);
    fs::write(&library, "schema_version = 99\n").unwrap();
    let refused = save();
    assert_eq!(
        home.fixed(&refused.text),
        "library.toml was written by a newer wineo; update wineo to use it."
    );
    assert!(!refused.checkup);
}

#[test]
fn another_error_shows_its_chain_with_the_home_as_a_tilde() {
    let home = Home::new();
    let context = format!(
        "failed to write {0}/a.toml, {0}2/a.toml, or {0}",
        home.path().display()
    );
    let error = Error::Io {
        context: context.as_str().into(),
        source: std::io::Error::from_raw_os_error(13),
    };
    assert_eq!(
        home.fixed(&error_text(&home.paths, &error)),
        "failed to write ~/a.toml, /HOME2/a.toml, or ~: Permission denied (os error 13)"
    );
}
