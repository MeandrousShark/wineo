//! A disk that was unplugged and plugged back in since something on it was
//! trashed, which on a Mac changes its device number and its statfs ID.

use super::*;
use crate::files::fake_disk::{FakeDisk, Format, replug};

/// Whether this filesystem reports the birth times all of this goes by. Only
/// Linux has any that don't, so elsewhere no test passes by skipping.
fn has_births(path: &Path) -> bool {
    let born = identity(path).unwrap().unwrap().birth.is_some();
    assert!(born || cfg!(target_os = "linux"));
    born
}

/// An environment that was trashed.
struct Trashed {
    f: Fixture,
    prefix: PathBuf,
    id: String,
}

impl Trashed {
    fn new(include_prefix: bool) -> Option<Self> {
        let f = Fixture::new();
        let prefix = f.wine("game");
        if !has_births(&prefix) {
            return None;
        }
        let snapshots = f.paths.snapshot_root(&prefix, "game");
        fs::create_dir_all(&snapshots).unwrap();
        fs::write(snapshots.join("saved"), "snapshot").unwrap();
        let id = remove(&f.paths, "game", include_prefix).unwrap().id;
        Some(Self { f, prefix, id })
    }

    fn retained(&self) -> PathBuf {
        let parent = self.prefix.parent().unwrap();
        parent.join(".wineo-trash").join(&self.id).join("prefix")
    }

    /// Stops a delete for good before it deleted anything.
    fn start_prune(&self) {
        let mut manifest = read_manifest(&self.f.paths, &self.id).unwrap();
        start_marker(&self.f.paths, &manifest, Intent::Prune).unwrap();
        manifest.phase = Phase::Pruning;
        write_manifest(&self.f.paths, &manifest).unwrap();
    }

    /// Puts another folder with the same files where the prefix is kept, and
    /// returns where the real one went.
    fn swap(&self) -> PathBuf {
        let retained = self.retained();
        let kept = retained.with_file_name("kept");
        fs::rename(&retained, &kept).unwrap();
        fs::create_dir_all(retained.join("drive_c")).unwrap();
        fs::copy(kept.join("system.reg"), retained.join("system.reg")).unwrap();
        assert!(same_tree(&kept, &retained).unwrap());
        kept
    }
}

/// Every way a disk isn't known to be APFS. Linux's own answer is one.
fn not_apfs() -> Vec<Format> {
    let mut formats = vec![Format::Other, Format::Unreadable];
    if cfg!(target_os = "linux") {
        formats.push(Format::Real);
    }
    formats
}

#[test]
fn only_apfs_goes_without_the_disks_numbers() {
    let saved = Identity {
        device: 5,
        inode: 9,
        mount: Some(5),
        birth: Some((1, 2)),
        fsid: Some(5),
        apfs: false,
    };
    let renumbered = Identity {
        device: 6,
        mount: Some(6),
        fsid: Some(6),
        ..saved
    };
    for (now, on_apfs, elsewhere) in [
        (saved, true, true),
        (renumbered, true, false),
        (
            Identity {
                fsid: None,
                ..renumbered
            },
            true,
            false,
        ),
        (Identity { inode: 10, ..saved }, false, false),
        (
            Identity {
                inode: 10,
                ..renumbered
            },
            false,
            false,
        ),
        (
            Identity {
                birth: Some((1, 3)),
                ..saved
            },
            false,
            false,
        ),
        (
            Identity {
                birth: Some((1, 3)),
                ..renumbered
            },
            false,
            false,
        ),
        (
            Identity {
                birth: None,
                ..saved
            },
            false,
            false,
        ),
    ] {
        assert_eq!(is_recorded(saved, now, true), on_apfs, "{now:?}");
        assert_eq!(is_recorded(saved, now, false), elsewhere, "{now:?}");
        // Two looks a moment apart get no such leeway.
        let now = Identity { apfs: true, ..now };
        assert_eq!(saved.matches(now), elsewhere, "{now:?}");
    }

    // With no birth time the inode isn't enough alone, on APFS either.
    let unborn = Identity {
        birth: None,
        ..saved
    };
    let renumbered = Identity {
        birth: None,
        ..renumbered
    };
    for apfs in [true, false] {
        assert!(is_recorded(unborn, unborn, apfs));
        assert!(!is_recorded(unborn, renumbered, apfs));
    }
}

#[test]
fn the_format_comes_from_the_disk_now_and_not_from_the_record() {
    let saved = Identity {
        device: 5,
        inode: 9,
        mount: Some(5),
        birth: Some((1, 2)),
        fsid: Some(5),
        apfs: false,
    };
    let now = Identity {
        device: 6,
        mount: Some(6),
        fsid: Some(6),
        apfs: true,
        ..saved
    };
    assert!(saved.records(now));
    assert!(!now.records(saved));
}

#[test]
fn a_record_holds_only_what_1_16_1_wrote() {
    let _disk = FakeDisk::new(Format::Apfs);
    let root = tempfile::tempdir().unwrap();
    let found = identity(root.path()).unwrap().unwrap();
    assert!(found.apfs);
    let text = toml::to_string(&found).unwrap();
    let saved: toml::Table = toml::from_str(&text).unwrap();
    for key in saved.keys() {
        assert!(
            ["device", "inode", "mount", "birth", "fsid"].contains(&key.as_str()),
            "{text}"
        );
    }
    assert!(!toml::from_str::<Identity>(&text).unwrap().apfs);
}

#[test]
fn a_replugged_apfs_disk_keeps_its_trash() {
    let _disk = FakeDisk::new(Format::Apfs);
    for include_prefix in [true, false] {
        let Some(trashed) = Trashed::new(include_prefix) else {
            return;
        };
        let paths = &trashed.f.paths;
        replug();
        assert_eq!(list(paths).unwrap().len(), 1);
        check_pending(paths, "game", &[]).unwrap();
        restore(paths, &trashed.id).unwrap();
        assert!(paths.environment_config("game").exists());
        assert!(trashed.prefix.join("system.reg").exists());
        let snapshots = paths.snapshot_root(&trashed.prefix, "game");
        assert_eq!(fs::read(snapshots.join("saved")).unwrap(), b"snapshot");
        assert!(list(paths).unwrap().is_empty());
    }
}

#[test]
fn a_replugged_apfs_disk_can_be_emptied() {
    let _disk = FakeDisk::new(Format::Apfs);
    let Some(trashed) = Trashed::new(true) else {
        return;
    };
    let paths = &trashed.f.paths;
    replug();
    assert!(trashed.retained().exists());
    let review = review_prune(paths, Selector::All).unwrap();
    assert!(review.errors.is_empty(), "{:?}", review.errors);
    let outcomes = prune_reviewed(paths, &review);
    assert!(outcomes[0].1.is_ok(), "{:?}", outcomes[0].1);
    assert!(!trashed.retained().exists());
    assert!(list(paths).unwrap().is_empty());
}

#[test]
fn another_folder_on_a_replugged_apfs_disk_is_never_deleted_or_restored() {
    let _disk = FakeDisk::new(Format::Apfs);
    let Some(trashed) = Trashed::new(true) else {
        return;
    };
    let paths = &trashed.f.paths;
    replug();
    let kept = trashed.swap();
    let review = review_prune(paths, Selector::Id(&trashed.id)).unwrap();
    assert!(prune_reviewed(paths, &review)[0].1.is_err());
    restore(paths, &trashed.id).unwrap_err();
    assert!(trashed.retained().join("system.reg").exists());
    assert!(kept.join("system.reg").exists());
    assert!(!trashed.prefix.exists());
}

/// The folder is the same one, by inode and birth time, and it's refused.
#[test]
fn a_replugged_disk_that_isnt_known_to_be_apfs_still_refuses() {
    for format in not_apfs() {
        let _disk = FakeDisk::new(format);
        let Some(trashed) = Trashed::new(true) else {
            return;
        };
        let paths = &trashed.f.paths;
        let before = identity(&trashed.retained()).unwrap().unwrap();
        replug();
        let after = identity(&trashed.retained()).unwrap().unwrap();
        assert_eq!((before.inode, before.birth), (after.inode, after.birth));
        let err = list(paths).unwrap_err();
        assert!(err.downcast_ref::<Unverifiable>().is_some(), "{err}");
        check_pending(paths, "game", &[]).unwrap_err();
        restore(paths, &trashed.id).unwrap_err();
        review_prune(paths, Selector::Id(&trashed.id)).unwrap_err();
        assert!(trashed.retained().join("system.reg").exists(), "{format:?}");
        assert!(!trashed.prefix.exists());
    }
}

/// What 1.16.1 did on a disk that stays plugged in doesn't need its format.
#[test]
fn a_disk_that_wont_say_its_format_still_trashes_and_restores() {
    let _disk = FakeDisk::new(Format::Unreadable);
    let Some(trashed) = Trashed::new(true) else {
        return;
    };
    restore(&trashed.f.paths, &trashed.id).unwrap();
    assert!(trashed.prefix.join("system.reg").exists());
}

#[test]
fn an_interrupted_delete_goes_on_after_an_apfs_disk_is_replugged() {
    let _disk = FakeDisk::new(Format::Apfs);
    let Some(trashed) = Trashed::new(true) else {
        return;
    };
    let paths = &trashed.f.paths;
    trashed.start_prune();
    replug();
    recover(paths, &trashed.id).unwrap();
    assert!(!trashed.retained().exists());
    assert!(list(paths).unwrap().is_empty());
    assert!(pending_entries(paths).unwrap().is_empty());
}

/// It doesn't look at the contents again, so only the identity is in the way.
#[test]
fn an_interrupted_delete_never_takes_another_folder() {
    let _disk = FakeDisk::new(Format::Apfs);
    let Some(trashed) = Trashed::new(true) else {
        return;
    };
    trashed.start_prune();
    replug();
    let kept = trashed.swap();
    recover(&trashed.f.paths, &trashed.id).unwrap_err();
    assert!(trashed.retained().join("system.reg").exists());
    assert!(kept.join("system.reg").exists());
}

#[test]
fn an_interrupted_delete_stops_on_a_replugged_disk_that_isnt_known_to_be_apfs() {
    for format in not_apfs() {
        let _disk = FakeDisk::new(format);
        let Some(trashed) = Trashed::new(true) else {
            return;
        };
        trashed.start_prune();
        replug();
        recover(&trashed.f.paths, &trashed.id).unwrap_err();
        assert!(trashed.retained().join("system.reg").exists(), "{format:?}");
    }
}

/// The disk of a portable folder was unplugged in the middle of a restore,
/// and the folder is somewhere else now, so its path can't find the marker.
#[test]
fn interrupted_work_follows_a_portable_folder_on_a_replugged_apfs_disk() {
    for format in [vec![Format::Apfs], not_apfs()].concat() {
        let _disk = FakeDisk::new(format);
        let root = tempfile::tempdir().unwrap();
        if !has_births(root.path()) {
            return;
        }
        let portable = |folder: &Path| {
            let home = root.path().to_owned();
            Paths::select(
                move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
                Some(folder),
            )
            .unwrap()
        };
        let (from, to) = (root.path().join("from"), root.path().join("to"));
        let paths = portable(&from);
        fs::create_dir_all(paths.environments_dir()).unwrap();
        fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
        let id = remove(&paths, "game", false).unwrap().id;
        set_trash_failpoint(Some("marker.after_publish"));
        restore(&paths, &id).unwrap_err();

        replug();
        fs::rename(&from, &to).unwrap();
        let moved = portable(&to);
        let marker = markers(&moved).unwrap().remove(0).1;
        let inside = to.join("prefixes/game");
        let found = relocated_marker_root(&marker, &inside).unwrap();
        if format != Format::Apfs {
            assert!(pending_entries(&moved).unwrap().is_empty(), "{format:?}");
            assert_eq!(found, None, "{format:?}");
            continue;
        }
        assert_eq!(found, Some(paths::resolve(&to)));
        assert_eq!(pending_entries(&moved).unwrap().len(), 1);
        recover(&moved, &id).unwrap();
        assert!(pending_entries(&moved).unwrap().is_empty());
        restore(&moved, &id).unwrap();
        assert!(moved.environment_config("game").exists());
    }
}
