//! Which name a prefix gets on its way to the trash, and which snapshots
//! that takes along.

use super::super::naming::choose;
use super::*;
use crate::trash;

impl Fixture {
    /// A snapshot of `prefix` under `name`, as `snapshot` writes one.
    pub(super) fn snapshot(&self, name: &str, label: &str, prefix: &Path) -> PathBuf {
        let dir = self.dir(SNAPSHOTS).join(name).join(label);
        fs::create_dir_all(dir.join("prefix")).unwrap();
        fs::write(dir.join("config.toml"), "").unwrap();
        let manifest = serde_json::json!({
            "version": 1,
            "environment": name,
            "label": label,
            "prefix": prefix,
            "layout": "Wine",
            "created_at": "2026-01-01T00:00:00Z",
        });
        fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
        dir
    }

    /// The name, the snapshots that go along, and the ones that stay.
    fn named(&self, folder: &str) -> (String, Option<String>, Vec<String>) {
        let naming = choose(&self.paths, &self.dir(folder)).unwrap();
        let last = |path: &PathBuf| path.file_name().unwrap().to_str().unwrap().to_owned();
        assert_eq!(naming.snapshots.is_some(), !naming.labels.is_empty());
        (
            naming.name,
            naming.snapshots.as_ref().map(last),
            naming.staying.iter().map(last).collect(),
        )
    }

    #[track_caller]
    fn is_named(&self, folder: &str, name: &str, along: Option<&str>, staying: &[&str]) {
        let (named, went, stayed) = self.named(folder);
        assert_eq!((named.as_str(), went.as_deref()), (name, along));
        assert_eq!(stayed, staying);
    }
}

#[test]
fn the_folders_name_is_kept_when_it_can_be() {
    let f = Fixture::new();
    f.prefix("old-game");
    f.is_named("old-game", "old-game", None, &[]);
    f.prefix("-old");
    f.is_named("-old", "-old", None, &[]);
    // What no environment can be called.
    f.prefix("My Game: Reborn");
    f.is_named("My Game: Reborn", "my-game-reborn", None, &[]);
    f.prefix("!!!");
    f.is_named("!!!", "prefix", None, &[]);
    let long = "x".repeat(240);
    f.prefix(&long);
    let (name, ..) = f.named(&long);
    assert!(name.len() <= 200 && name::is_valid(&name), "{name}");
}

/// The number it gets has to fit too.
#[test]
fn a_long_name_thats_taken_still_gets_another() {
    for length in [190, 198, 199, 200] {
        let f = Fixture::new();
        let long = "x".repeat(length);
        f.prefix(&long);
        f.is_named(&long, &long, None, &[]);
        for number in 2..12 {
            let taken = f.named(&long).0;
            f.native(&taken, "");
            let (name, ..) = f.named(&long);
            assert!(name.len() <= 200 && name::is_valid(&name), "{name}");
            assert!(name.ends_with(&format!("x-{number}")), "{name}");
        }
    }
}

#[test]
fn running_out_of_names_is_said() {
    let f = Fixture::new();
    f.prefix("old-game");
    f.native("old-game", "");
    for number in 2..1000 {
        f.native(&format!("old-game-{number}"), "");
    }
    f.is_named("old-game", "old-game-1000", None, &[]);
    f.native("old-game-1000", "");
    let said = choose(&f.paths, &f.dir("old-game"))
        .unwrap_err()
        .to_string();
    assert!(said.starts_with("no name is free for"), "{said}");
}

fn file(path: PathBuf) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

/// Everything a removal takes along by name, so another game's would go too.
#[test]
fn a_name_with_anything_under_it_isnt_free() {
    type Put = fn(&Fixture);
    let cases: &[(&str, Put)] = &[
        ("config", |f| f.native("old-game", "")),
        ("broken config", |f| f.config("old-game", "x = [")),
        ("linked config", |f| {
            symlink("gone", f.paths.environment_config("old-game")).unwrap();
        }),
        ("trash", |f| {
            f.native("old-game", "");
            trash::remove(&f.paths, "old-game", false).unwrap();
        }),
        ("unfinished trash", |f| {
            f.native("old-game", "");
            trash::set_trash_failpoint(Some("remove.after_manifest"));
            trash::remove(&f.paths, "old-game", false).unwrap_err();
            fs::remove_file(f.paths.environment_config("old-game")).unwrap();
        }),
        ("trash work with only its marker", |f| {
            f.native("old-game", "");
            trash::set_trash_failpoint(Some("marker.after_publish"));
            trash::remove(&f.paths, "old-game", false).unwrap_err();
            fs::remove_file(f.paths.environment_config("old-game")).unwrap();
        }),
        ("state", |f| {
            fs::create_dir_all(f.paths.runtime_dir("old-game")).unwrap();
        }),
        ("history", |f| file(f.paths.stats_log("old-game"))),
        ("art", |f| {
            fs::create_dir_all(f.paths.art_dir("old-game")).unwrap();
        }),
        ("import log", |f| file(f.paths.import_log("old-game"))),
        ("unfinished restore", |f| {
            file(f.paths.restore_marker("old-game"));
        }),
        ("library", |f| {
            library::set_favorite(&f.paths, "old-game", true).unwrap();
        }),
        #[cfg(target_os = "linux")]
        ("menu entry", |f| {
            let dir = f.paths.applications_dir();
            fs::create_dir_all(&dir).unwrap();
            let text = "[Desktop Entry]\nName=x\nX-Wineo-Environment=old-game\nX-Wineo-Target=x\n";
            fs::write(dir.join("wineo-old-game-x.desktop"), text).unwrap();
        }),
        ("GOG", |f| {
            let folder = f.root.join("Games/x");
            fs::create_dir_all(&folder).unwrap();
            save_gog(f, &gog_state(folder, Some("old-game"), false));
        }),
        ("snapshots", |f| {
            f.snapshot("old-game", "a", &f.root.join("elsewhere"));
        }),
    ];
    for (what, put) in cases {
        let f = Fixture::new();
        f.prefix("old-game");
        put(&f);
        let (name, ..) = f.named("old-game");
        assert_eq!(name, "old-game-2", "{what}");
        f.native("old-game-2", "");
        assert_eq!(f.named("old-game").0, "old-game-3", "{what}");
    }
}

#[test]
fn a_prefixs_own_snapshots_give_it_their_name() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.snapshot("witcher", "a", &old);
    f.snapshot("witcher", "b", &old);
    f.snapshot("other", "a", &f.prefix("another"));
    f.is_named("old-game", "witcher", Some("witcher"), &[]);
    let naming = choose(&f.paths, &old).unwrap();
    assert_eq!(naming.labels, ["a", "b"]);
    // Taken by something else, so they stay.
    f.native("witcher", "");
    f.is_named("old-game", "old-game", None, &["witcher"]);
}

#[test]
fn snapshots_under_two_names_stay() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.snapshot("one", "a", &old);
    f.snapshot("two", "a", &old);
    f.is_named("old-game", "old-game", None, &["one", "two"]);
    // Also when one of them is the folder's own name.
    f.snapshot("old-game", "a", &old);
    f.is_named("old-game", "old-game-2", None, &["old-game", "one", "two"]);
}

#[test]
fn snapshots_beside_anything_else_stay() {
    type Change = fn(&Fixture, &Path);
    let changes: [(&str, Change); 8] = [
        ("another prefix's", |f, _| {
            f.snapshot("witcher", "b", &f.root.join("elsewhere"));
        }),
        ("a file", |_, dir| fs::write(dir.join("notes"), "").unwrap()),
        ("a folder", |_, dir| fs::create_dir(dir.join("x")).unwrap()),
        ("a broken record", |f, _| {
            let other = f.snapshot("witcher", "b", &f.dir("old-game"));
            fs::write(other.join("manifest.json"), "{").unwrap();
        }),
        ("another's name", |f, dir| {
            let other = f.snapshot("other", "b", &f.dir("old-game"));
            fs::rename(other, dir.join("b")).unwrap();
            fs::remove_dir(f.dir(SNAPSHOTS).join("other")).unwrap();
        }),
        ("another label", |f, dir| {
            let other = f.snapshot("witcher", "b", &f.dir("old-game"));
            fs::rename(other, dir.join("c")).unwrap();
        }),
        ("a newer version", |f, _| {
            let other = f.snapshot("witcher", "b", &f.dir("old-game"));
            let file = other.join("manifest.json");
            let text = fs::read_to_string(&file).unwrap();
            fs::write(file, text.replace("\"version\":1", "\"version\":2")).unwrap();
        }),
        ("no saved prefix", |f, _| {
            let other = f.snapshot("witcher", "b", &f.dir("old-game"));
            fs::remove_dir(other.join("prefix")).unwrap();
        }),
    ];
    for (what, change) in changes {
        let f = Fixture::new();
        let old = f.prefix("old-game");
        f.snapshot("witcher", "a", &old);
        f.is_named("old-game", "witcher", Some("witcher"), &[]);
        change(&f, &f.dir(SNAPSHOTS).join("witcher"));
        let named = f.named("old-game");
        let staying = vec!["witcher".to_owned()];
        assert_eq!(named, ("old-game".to_owned(), None, staying), "{what}");
    }
}

#[test]
fn snapshots_that_cant_be_read_stay() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let dir = f.snapshot("old-game", "a", &old);
    let dir = dir.parent().unwrap();
    if locked(dir) {
        f.is_named("old-game", "old-game-2", None, &["old-game"]);
    }
    unlock(dir);
    f.is_named("old-game", "old-game", Some("old-game"), &[]);
    // Without knowing which names have some, no name is free.
    let all = f.dir(SNAPSHOTS);
    if locked(&all) {
        assert!(choose(&f.paths, &old).is_err());
    }
    unlock(&all);
}

/// Snapshots reached through a link would only be a link in the trash.
#[test]
fn a_linked_snapshot_folder_stays() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.snapshot("old-game", "a", &old);
    let dir = f.dir(SNAPSHOTS).join("old-game");
    let real = f.root.join("snapshots");
    fs::rename(&dir, &real).unwrap();
    symlink(real, dir).unwrap();
    f.is_named("old-game", "old-game-2", None, &["old-game"]);
    // Whatever is there can change without anyone looking here.
    fs::remove_dir_all(f.root.join("snapshots/a")).unwrap();
    f.is_named("old-game", "old-game-2", None, &[]);
}

/// Nothing wineo makes is called that, so it's not a name to take over.
#[test]
fn snapshots_under_no_environments_name_stay() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.snapshot("my game", "a", &old);
    f.is_named("old-game", "old-game", None, &["my game"]);
}

#[test]
fn an_emptied_snapshot_folder_keeps_no_name() {
    let f = Fixture::new();
    f.prefix("old-game");
    fs::create_dir_all(f.dir(SNAPSHOTS).join("old-game")).unwrap();
    f.is_named("old-game", "old-game", None, &[]);
}

/// A portable folder's records have the path from its root.
#[test]
fn a_portable_folders_snapshots_are_known_by_their_relative_path() {
    let f = Fixture::at(Some("portable"));
    let old = f.prefix("old-game");
    let root = f.paths.portable_root().unwrap();
    f.snapshot("witcher", "a", old.strip_prefix(root).unwrap());
    f.is_named("old-game", "witcher", Some("witcher"), &[]);
}
