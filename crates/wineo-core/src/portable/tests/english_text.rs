//! What a portable copy says it left behind, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

/// Art that turns up while publishing stops the copy after what's before it.
#[test]
fn a_copy_that_cant_finish_lists_what_it_published_in_order() {
    let left = |native: bool| {
        let f = Fixture::new(native);
        let token = Token::new();
        let mut events = |event| {
            if event == CopyEvent::Publishing {
                fs::create_dir_all(f.to.art_dir("game")).unwrap();
            }
        };
        let error = if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &token, &mut events).unwrap_err()
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(&f.from, &f.to, &f.global, &review, &token, &mut events)
                .unwrap_err()
        };
        let root = f.prefix.parent().unwrap();
        format!("{error:#}").replace(root.to_str().unwrap(), "/ROOT")
    };
    assert_eq!(
        left(true),
        "cannot publish without replacing /ROOT/usb/art/game; copied files remain at /ROOT/usb/config/templates; move them aside and retry"
    );
    assert_eq!(
        left(false),
        "cannot publish without replacing /ROOT/usb/art/game; copied files remain at /ROOT/usb/prefixes/game, /ROOT/usb/config/templates; move them aside and retry"
    );
}

#[test]
fn a_library_that_cant_be_read_or_written_says_what_the_copy_lost() {
    let warnings = |source: Option<&str>, destination: Option<&str>| {
        let f = Fixture::new(true);
        for (paths, text) in [(&f.from, source), (&f.to, destination)] {
            if let Some(text) = text {
                let file = paths.library_file();
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
        }
        library::put(&f.from, "game", Some(&test_entry(true, false, None))).ok();
        let review = inspect_native(&f.from, &f.to, "game").unwrap();
        let mut found = Vec::new();
        execute_native_with(&f.from, &f.to, &review, &Token::new(), |event| {
            if let CopyEvent::Warning(warning) = event {
                found.push(
                    warning
                        .to_string()
                        .replace(f.to.library_file().to_str().unwrap(), "/LIBRARY"),
                );
            }
        })
        .unwrap();
        found
    };
    assert_eq!(
        warnings(Some("[broken\n"), None),
        [
            "Can't read the source library.toml: unclosed table, expected `]`. The copy of game didn't keep its favorite, hidden flag, added date, progress, notes, or Steam number."
        ]
    );
    assert_eq!(
        warnings(Some("schema_version = 99\n"), None),
        [
            "Can't read the source library.toml: it was written by a newer wineo. The copy of game didn't keep its favorite, hidden flag, added date, progress, notes, or Steam number."
        ]
    );
    assert_eq!(
        warnings(None, Some("[broken\n")),
        [
            "Can't update library.toml: it can't be read: invalid config /LIBRARY: TOML parse error at line 1, column 8\n  |\n1 | [broken\n  |        ^\nunclosed table, expected `]`. The copy of game may not keep its favorite, hidden flag, progress, notes, or Steam number."
        ]
    );
}
