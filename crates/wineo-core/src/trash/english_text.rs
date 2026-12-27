//! The trash's English, pinned before plan 0084 (see `crate::english_text`).

use std::ffi::OsString;

use super::markers::marker_dir;
use super::*;

struct Fixture {
    _root: tempfile::TempDir,
    paths: Paths,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths = Paths::from_lookup(move |key| {
            (key == "HOME").then(|| OsString::from(home.as_os_str()))
        })
        .unwrap();
        Self { _root: root, paths }
    }

    fn config(&self, name: &str, text: &str) {
        let path = self.paths.environment_config(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// `game`, removed. Returns its id.
    fn trashed(&self) -> String {
        self.config("game", "kind = 'native'\n");
        remove(&self.paths, "game", false).unwrap().id
    }

    fn manifest(&self, id: &str) -> PathBuf {
        self.paths.trash_dir().join(id).join(MANIFEST)
    }

    /// Rewrites one top-level value of the entry's manifest.
    fn edit(&self, id: &str, key: &str, value: impl Into<toml_edit::Value>) {
        let path = self.manifest(id);
        let mut document: toml_edit::DocumentMut =
            fs::read_to_string(&path).unwrap().parse().unwrap();
        document[key] = toml_edit::value(value);
        fs::write(path, document.to_string()).unwrap();
    }

    /// `text` with this trash's folders and `id` under fixed names.
    fn shown(&self, id: &str, text: impl std::fmt::Display) -> String {
        text.to_string()
            .replace(marker_dir(&self.paths).to_str().unwrap(), "/MARKERS")
            .replace(self.paths.trash_dir().to_str().unwrap(), "/TRASH")
            .replace(id, "ID")
    }

    /// What stops `game`, checked that the shared scan says the same each
    /// time it's read, with its whole chain or not.
    fn blocked(&self, id: &str) -> String {
        let error = check_pending(&self.paths, "game", &[]).unwrap_err();
        let text = self.shown(id, &error);
        assert_eq!(self.shown(id, format!("{error:#}")), text);
        let scan = PendingScan::new(&self.paths);
        for _ in 0..2 {
            let stored = scan.check(&self.paths, "game", &[]).unwrap_err();
            assert_eq!(self.shown(id, &stored), text);
            assert_eq!(self.shown(id, format!("{stored:#}")), text);
        }
        text
    }
}

#[test]
fn a_damaged_entry_says_what_is_wrong_and_whom_it_blocks() {
    let blocked = |damage: &dyn Fn(&Fixture, &str)| {
        let f = Fixture::new();
        let id = f.trashed();
        damage(&f, &id);
        f.blocked(&id)
    };
    assert_eq!(
        blocked(&|f, id| fs::write(f.manifest(id), "name = [\n").unwrap()),
        "trash entry /TRASH/ID is unreadable (manifest.toml can't be parsed: unclosed array, expected `]`) and blocks every environment; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| fs::remove_file(f.manifest(id)).unwrap()),
        "trash entry /TRASH/ID is unreadable (manifest.toml is missing) and blocks every environment; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| {
            fs::remove_file(f.manifest(id)).unwrap();
            fs::create_dir(f.manifest(id)).unwrap();
        }),
        "trash entry /TRASH/ID is unreadable (manifest.toml isn't a regular file) and blocks every environment; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| {
            fs::remove_dir_all(f.paths.trash_dir().join(id)).unwrap();
            fs::write(f.paths.trash_dir().join(id), "").unwrap();
        }),
        "trash entry /TRASH/ID is unreadable (it isn't a folder) and blocks every environment; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| f.edit(id, "name", "a {b}")),
        "trash entry /TRASH/ID is unreadable (invalid environment name `a {b}`) and blocks every environment; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| f.edit(id, "name", "other")),
        "trash entry /TRASH/ID is unreadable (its paths don't match its name `other`) and blocks every environment; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| f.edit(id, "version", 1000)),
        "trash entry /TRASH/ID is unreadable (unsupported manifest version 1000) and blocks game; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| f.edit(id, "id", "20260101-000000-00000000")),
        "trash entry /TRASH/ID is unreadable (its manifest is for entry 20260101-000000-00000000) and blocks game; see `wineo validate`"
    );
    assert_eq!(
        blocked(&|f, id| f.edit(id, "removed_at", "`soon`")),
        "trash entry /TRASH/ID is unreadable (unreadable removal time ``soon``) and blocks game; see `wineo validate`"
    );
}

#[test]
fn interrupted_work_says_what_it_was() {
    for (phase, intent, interrupted, pending) in [
        (
            Phase::Removing,
            Intent::Remove,
            "removing trash entry ID for game was interrupted; recover with `wineo validate --fix`",
            "removing trash entry ID for game was interrupted; recover with `wineo validate --fix`",
        ),
        (
            Phase::Restoring,
            Intent::Restore,
            "restoring trash entry ID for game was interrupted; recover with `wineo validate --fix`",
            "restoring trash entry ID for game was interrupted; recover with `wineo validate --fix`",
        ),
        (
            Phase::Pruning,
            Intent::Prune,
            "pruning trash entry ID for game was interrupted; recover with `wineo validate --fix`",
            "pruning trash entry ID for game was interrupted; recover with `wineo validate --fix`",
        ),
    ] {
        let f = Fixture::new();
        let id = f.trashed();
        let mut manifest = read_manifest(&f.paths, &id).unwrap();
        manifest.phase = phase;
        write_manifest(&f.paths, &manifest).unwrap();
        assert_eq!(f.blocked(&id), interrupted);
        start_marker(&f.paths, &manifest, intent).unwrap();
        assert_eq!(f.blocked(&id), pending);
    }
}

/// A shared scan can't clone the error it stored, so each read repeats only
/// its top, while a check of its own has the whole chain.
#[test]
fn a_stored_scan_error_is_its_top_alone_each_time_its_read() {
    let f = Fixture::new();
    let id = f.trashed();
    let markers = marker_dir(&f.paths);
    fs::create_dir_all(&markers).unwrap();
    fs::write(markers.join("trash-broken.toml"), "version = [\n").unwrap();
    let error = check_pending(&f.paths, "other", &[]).unwrap_err();
    let top = "invalid pending marker at /MARKERS/trash-broken.toml";
    assert_eq!(f.shown(&id, &error), top);
    assert_eq!(
        f.shown(&id, format!("{error:#}")),
        "invalid pending marker at /MARKERS/trash-broken.toml: TOML parse error at line 1, column 12\n  |\n1 | version = [\n  |            ^\nunclosed array, expected `]`\n"
    );
    let scan = PendingScan::new(&f.paths);
    for name in ["game", "other", "game"] {
        let stored = scan.check(&f.paths, name, &[]).unwrap_err();
        assert_eq!(f.shown(&id, &stored), top);
        assert_eq!(f.shown(&id, format!("{stored:#}")), top);
    }
}

#[test]
fn a_prefix_in_the_trash_blocks_its_location() {
    let f = Fixture::new();
    let prefix = f.paths.default_prefix_root().join("game");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    f.config(
        "game",
        &format!(
            "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
            prefix.display()
        ),
    );
    let entry = remove(&f.paths, "game", true).unwrap();
    let manifest = read_manifest(&f.paths, &entry.id).unwrap();
    let kept = manifest
        .payloads
        .iter()
        .find(|payload| payload.kind == Kind::Prefix)
        .map(|payload| resolved(&f.paths, &payload.retained).unwrap())
        .unwrap();
    let error = check_pending(&f.paths, "other", &[&kept]).unwrap_err();
    assert_eq!(
        f.shown(&entry.id, error),
        "prefix location belongs to trash entry ID; restore or prune it first"
    );
}

#[test]
fn removing_a_shared_prefix_names_who_else_uses_it() {
    let f = Fixture::new();
    let prefix = f.paths.default_prefix_root().join("game");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let text = format!(
        "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
        prefix.display()
    );
    for name in ["game", "zed", "abe"] {
        f.config(name, &text);
    }
    let refused = || {
        let error = remove(&f.paths, "game", true).unwrap_err();
        // The path is resolved, which macOS's temporary folder changes.
        let resolved = fs::canonicalize(&prefix).unwrap();
        format!("{error:#}").replace(resolved.to_str().unwrap(), "/PREFIX")
    };
    assert_eq!(refused(), "prefix /PREFIX is also used by abe, zed");
    for name in ["zed", "abe"] {
        f.config(name, "runner = [\n");
    }
    assert_eq!(
        refused(),
        "abe, zed can't be read, so it's unknown whether /PREFIX is in use"
    );
}

/// The restore works, but nothing can hold the notes, and then finishing
/// fails: the warning goes around the error, which must keep both.
#[test]
fn a_restore_that_fails_with_unsaved_notes_says_both() {
    let f = Fixture::new();
    f.config("game", "kind = 'native'\n");
    let entry = |notes: &str| crate::library::Entry {
        notes: Some(std::sync::Arc::from(notes)),
        ..crate::library::Entry::default()
    };
    crate::library::put(&f.paths, "game", Some(&entry("kept"))).unwrap();
    let id = remove(&f.paths, "game", false).unwrap().id;
    crate::library::put(&f.paths, "game", Some(&entry("stray {notes}\n\nend"))).unwrap();
    let notes = f.paths.restore_notes_dir();
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "").unwrap();
    set_trash_failpoint(Some("marker.before_finish"));
    let error = restore(&f.paths, &id).unwrap_err();
    set_trash_failpoint(None);
    let shown = |text: String| text.replace(notes.to_str().unwrap(), "/NOTES");
    let warning = "The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /NOTES: File exists (os error 17). Here they are:\nstray {notes}\n\nend";
    assert_eq!(shown(error.to_string()), warning);
    assert_eq!(
        shown(format!("{error:#}")),
        "The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /NOTES: File exists (os error 17). Here they are:\nstray {notes}\n\nend: injected trash interruption at marker.before_finish"
    );
}
