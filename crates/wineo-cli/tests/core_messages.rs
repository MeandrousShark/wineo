//! Core's own sentences in the terminal: in the language in effect on the
//! screen, and always English in `--json`.

use std::fs;

use crate::common::pseudo::pseudo;
use crate::common::{Fixture, assert_success, stderr, stdout, trash_id};

/// `game` in the trash with a manifest nothing can parse.
fn unreadable() -> (Fixture, String) {
    let f = Fixture::new();
    f.environment("game", "");
    let removed = f.run(&["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    let manifest = f.paths().trash_dir().join(&id).join("manifest.toml");
    fs::write(manifest, "version = [\n").unwrap();
    (f, id)
}

fn both(f: &Fixture, args: &[&str]) -> [String; 2] {
    [f.wineo(), pseudo(f)].map(|mut command| {
        let output = command.args(args).output().unwrap();
        format!("{}{}", stdout(&output), stderr(&output))
    })
}

#[test]
fn the_trash_is_worded_in_the_language_in_effect() {
    let (f, id) = unreadable();
    for (args, english) in [
        (&["restore", "a/b"][..], "invalid trash ID `a/b`"),
        (&["trash"], "manifest.toml can't be parsed"),
        (&["prune", &id, "--yes"], "its manifest can't be parsed"),
        (
            &["prune", "--all", "--yes"],
            "manifest.toml can't be parsed",
        ),
    ] {
        let [plain, worded] = both(&f, args);
        assert!(plain.contains(english), "{args:?}: {plain}");
        assert!(!worded.contains(english), "{args:?}: {worded}");
        assert!(worded.contains('['), "{args:?}: {worded}");
    }
}

#[test]
fn json_keeps_cores_english() {
    let (f, _) = unreadable();
    let [plain, worded] = both(&f, &["validate", "--json"]);
    assert!(plain.contains("can't be parsed"), "{plain}");
    assert_eq!(worded, plain);
}
