//! A disk whose device number and statfs ID changed since something on it was
//! trashed, as a Mac's do when it's plugged back in.

use super::super::identity::FAKE_APFS;
use super::*;

/// Takes every disk this thread looks at for APFS, or for another format.
struct Format;

impl Format {
    fn apfs(apfs: bool) -> Self {
        FAKE_APFS.set(Some(apfs));
        Self
    }
}

impl Drop for Format {
    fn drop(&mut self) {
        FAKE_APFS.set(None);
    }
}

/// Changes every number a Mac takes from the mount. False when this
/// filesystem doesn't report enough for that to matter.
fn renumber(saved: &mut Identity) -> bool {
    let Some(fsid) = saved.fsid else {
        return false;
    };
    saved.fsid = Some(fsid ^ 0x5555);
    drift_identity(saved)
}

fn renumber_manifest(manifest: &mut Manifest) -> bool {
    let mut supported = renumber(&mut manifest.entry_identity);
    if let Some(identity) = &mut manifest.prefix_identity {
        supported &= renumber(identity);
    }
    for payload in &mut manifest.payloads {
        supported &= renumber(&mut payload.identity);
        supported &= renumber(&mut payload.source_parent);
        supported &= renumber(&mut payload.destination_parent);
    }
    // A Mac's own disk reports them all, so nothing here passes by skipping.
    assert!(supported || cfg!(target_os = "linux"));
    supported
}

/// A trashed environment whose disk was renumbered since.
struct Trashed {
    f: Fixture,
    prefix: PathBuf,
    id: String,
}

fn trashed(include_prefix: bool) -> Option<Trashed> {
    let f = Fixture::new();
    let prefix = f.wine("game");
    let snapshots = f.paths.snapshot_root(&prefix, "game");
    fs::create_dir_all(&snapshots).unwrap();
    fs::write(snapshots.join("saved"), "snapshot").unwrap();
    let id = remove(&f.paths, "game", include_prefix).unwrap().id;
    let mut manifest = read_manifest(&f.paths, &id).unwrap();
    renumber_manifest(&mut manifest).then(|| {
        write_manifest(&f.paths, &manifest).unwrap();
        Trashed { f, prefix, id }
    })
}

fn retained_prefix(trashed: &Trashed) -> PathBuf {
    let parent = trashed.prefix.parent().unwrap();
    parent.join(".wineo-trash").join(&trashed.id).join("prefix")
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
        assert_eq!(same(saved, now, true), on_apfs, "{now:?}");
        assert_eq!(same(saved, now, false), elsewhere, "{now:?}");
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
        assert!(same(unborn, unborn, apfs));
        assert!(!same(unborn, renumbered, apfs));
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
    assert!(saved.matches(now));
    assert!(!now.matches(saved));
}

#[test]
fn a_record_holds_only_what_1_16_1_wrote() {
    let _format = Format::apfs(true);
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
fn a_renumbered_apfs_disk_keeps_its_trash() {
    let _format = Format::apfs(true);
    for include_prefix in [true, false] {
        let Some(trashed) = trashed(include_prefix) else {
            return;
        };
        let paths = &trashed.f.paths;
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
fn a_renumbered_apfs_disk_can_be_emptied() {
    let _format = Format::apfs(true);
    let Some(trashed) = trashed(true) else {
        return;
    };
    let paths = &trashed.f.paths;
    let retained = retained_prefix(&trashed);
    assert!(retained.exists());
    let review = review_prune(paths, Selector::All).unwrap();
    assert!(review.errors.is_empty(), "{:?}", review.errors);
    let outcomes = prune_reviewed(paths, &review);
    assert!(outcomes[0].1.is_ok(), "{:?}", outcomes[0].1);
    assert!(!retained.exists());
    assert!(list(paths).unwrap().is_empty());
}

#[test]
fn another_folder_on_a_renumbered_apfs_disk_is_never_deleted_or_restored() {
    let _format = Format::apfs(true);
    let Some(trashed) = trashed(true) else {
        return;
    };
    let paths = &trashed.f.paths;
    let retained = retained_prefix(&trashed);
    let kept = retained.with_file_name("kept");
    fs::rename(&retained, &kept).unwrap();
    fs::create_dir_all(retained.join("drive_c")).unwrap();
    fs::copy(kept.join("system.reg"), retained.join("system.reg")).unwrap();
    assert!(same_tree(&kept, &retained).unwrap());

    let review = review_prune(paths, Selector::Id(&trashed.id)).unwrap();
    assert!(prune_reviewed(paths, &review)[0].1.is_err());
    restore(paths, &trashed.id).unwrap_err();
    assert!(retained.join("system.reg").exists());
    assert!(kept.join("system.reg").exists());
    assert!(!trashed.prefix.exists());
}

#[test]
fn a_renumbered_disk_of_another_format_still_refuses() {
    // Linux's own answer is this one too, with nothing standing in for it.
    let formats: &[bool] = if cfg!(target_os = "linux") {
        &[true, false]
    } else {
        &[true]
    };
    for &faked in formats {
        let _format = faked.then(|| Format::apfs(false));
        let Some(trashed) = trashed(true) else {
            return;
        };
        let paths = &trashed.f.paths;
        let err = list(paths).unwrap_err();
        assert!(err.downcast_ref::<Unverifiable>().is_some(), "{err}");
        check_pending(paths, "game", &[]).unwrap_err();
        restore(paths, &trashed.id).unwrap_err();
        review_prune(paths, Selector::Id(&trashed.id)).unwrap_err();
        assert!(retained_prefix(&trashed).join("system.reg").exists());
        assert!(!trashed.prefix.exists());
    }
}

/// The disk of a portable folder was unplugged in the middle of a restore.
#[test]
fn a_renumbered_apfs_disk_finishes_interrupted_work() {
    let _format = Format::apfs(true);
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("folder");
    let home = root.path().to_owned();
    let paths = Paths::select(
        move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
        Some(&folder),
    )
    .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    let id = remove(&paths, "game", false).unwrap().id;
    set_trash_failpoint(Some("marker.after_publish"));
    restore(&paths, &id).unwrap_err();

    let mut manifest = read_manifest(&paths, &id).unwrap();
    let (path, mut marker) = marker_for(&paths, &id).unwrap().unwrap();
    if !renumber_manifest(&mut manifest)
        || !renumber(marker.portable_identity.as_mut().unwrap())
        || !renumber(&mut marker.metadata_identity)
        || !renumber_manifest(&mut marker.manifest)
    {
        return;
    }
    write_manifest(&paths, &manifest).unwrap();
    // A marker is named after the identity it stored.
    fs::remove_file(&path).unwrap();
    publish_marker(&marker_dir(&paths).join(marker_filename(&marker)), &marker).unwrap();

    recover(&paths, &id).unwrap();
    assert!(pending_entries(&paths).unwrap().is_empty());
    restore(&paths, &id).unwrap();
    assert!(paths.environment_config("game").exists());
}
