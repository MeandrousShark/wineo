use std::ffi::OsString;

use jiff::Timestamp;

use super::*;
use crate::library::{Entry, SortKey};

fn paths(home: &Path, portable: Option<&Path>) -> Paths {
    let home = home.to_owned();
    Paths::select(
        move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
        portable,
    )
    .unwrap()
}

fn test_entry(favorite: bool, hidden: bool, seconds: Option<i64>) -> Entry {
    Entry {
        favorite,
        hidden,
        added: seconds.map(|seconds| Timestamp::from_second(seconds).unwrap()),
        id: None,
        ..Entry::default()
    }
}

fn id(text: &str) -> Option<library::Id> {
    Some(library::Id::parse(text).unwrap())
}

#[test]
fn portable_copies_transfer_library_entry_and_keep_destination_view_and_entries() {
    for native in [false, true] {
        let f = Fixture::new(native);
        // The copy keeps the source's id, over a stale one at the destination.
        let copied = Entry {
            id: id("3f9c2a6d0b7e4c1895a2d4e6f8a1b3c5"),
            ..test_entry(true, true, Some(1_792_254_000))
        };
        let other = test_entry(false, true, Some(1_792_200_000));
        let old_game = Entry {
            id: id("00000000000000000000000000000001"),
            ..test_entry(false, false, None)
        };
        library::put(&f.from, "game", Some(&copied)).unwrap();
        library::set_sort(&f.to, SortKey::Added).unwrap();
        library::set_descending(&f.to, true).unwrap();
        library::set_favorites_first(&f.to, true).unwrap();
        library::put(&f.to, "other", Some(&other)).unwrap();
        library::put(&f.to, "game", Some(&old_game)).unwrap();

        let mut events = Vec::new();
        let environment = if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &Token::new(), |event| {
                events.push(event)
            })
            .unwrap()
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(&f.from, &f.to, &f.global, &review, &Token::new(), |event| {
                events.push(event)
            })
            .unwrap()
        };

        assert_eq!(environment.name, "game");
        let library = library::load(&f.to);
        assert_eq!(library.environments.get("game"), Some(&copied));
        assert_eq!(library.environments.get("other"), Some(&other));
        assert_eq!(library.view.sort, SortKey::Added);
        assert!(library.view.descending);
        assert!(library.view.favorites_first);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, CopyEvent::Warning(_)))
        );
    }
}

#[test]
fn portable_copies_warn_and_leave_a_broken_destination_library_unchanged() {
    for native in [false, true] {
        let f = Fixture::new(native);
        library::put(
            &f.from,
            "game",
            Some(&test_entry(true, true, Some(1_792_254_000))),
        )
        .unwrap();
        fs::create_dir_all(f.to.library_file().parent().unwrap()).unwrap();
        let broken = b"[view\nsort = \"added\"\n";
        fs::write(f.to.library_file(), broken).unwrap();

        let mut warnings = Vec::new();
        let environment = if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &Token::new(), |event| {
                if let CopyEvent::Warning(warning) = event {
                    warnings.push(warning);
                }
            })
            .unwrap()
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(&f.from, &f.to, &f.global, &review, &Token::new(), |event| {
                if let CopyEvent::Warning(warning) = event {
                    warnings.push(warning);
                }
            })
            .unwrap()
        };

        assert_eq!(environment.name, "game");
        assert!(f.to.environment_config("game").exists());
        assert_eq!(fs::read(f.to.library_file()).unwrap(), broken);
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0]
                .to_string()
                .starts_with("Can't update library.toml: it can't be read: ")
        );
        assert!(!warnings[0].to_string().contains(".:"), "{warnings:?}");
        assert!(
            warnings[0].to_string().contains("TOML parse error"),
            "{warnings:?}"
        );
    }
}

#[test]
fn portable_copies_warn_and_clear_a_stale_destination_entry_when_the_source_library_is_broken() {
    for native in [false, true] {
        let f = Fixture::new(native);
        fs::create_dir_all(f.from.library_file().parent().unwrap()).unwrap();
        fs::write(
            f.from.library_file(),
            "[environments.game]\nfavorite = true\n[broken\n",
        )
        .unwrap();
        library::put(
            &f.to,
            "game",
            Some(&test_entry(true, false, Some(1_792_254_000))),
        )
        .unwrap();
        library::set_favorite(&f.to, "other", true).unwrap();

        let mut warnings = Vec::new();
        let mut collect = |event| {
            if let CopyEvent::Warning(warning) = event {
                warnings.push(warning);
            }
        };
        if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &Token::new(), &mut collect).unwrap();
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(
                &f.from,
                &f.to,
                &f.global,
                &review,
                &Token::new(),
                &mut collect,
            )
            .unwrap();
        }

        assert!(f.to.environment_config("game").exists());
        let destination = library::load(&f.to);
        assert!(!destination.environments.contains_key("game"));
        assert!(destination.environments["other"].favorite);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0]
                .to_string()
                .starts_with("Can't read the source library.toml: "),
            "{warnings:?}"
        );
        assert!(
            warnings[0].to_string().ends_with(
                "The copy of game didn't keep its favorite, hidden flag, added date, progress, notes, or Steam number."
            ),
            "{warnings:?}"
        );
    }
}

#[test]
fn a_canceled_copy_publishes_nothing() {
    let root = crate::test_script::tempdir();
    let from = paths(root.path(), None);
    let usb = root.path().join("usb");
    let to = paths(root.path(), Some(&usb));
    let prefix = root.path().join("prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    fs::create_dir_all(from.environments_dir()).unwrap();
    fs::write(
        from.environment_config("game"),
        format!(
            "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
            prefix.display()
        ),
    )
    .unwrap();
    let global = GlobalConfig::default();
    let reviewed = inspect(&from, &to, &global, "game").unwrap();
    let canceled = Token::new();
    canceled.cancel();
    let err =
        execute_reviewed(&from, &to, &global, &reviewed, &canceled, |_| {}, |_| {}).unwrap_err();
    assert!(err.is::<Canceled>(), "{err}");
    assert!(!usb.join("prefixes/game").exists());
    assert!(!to.environment_config("game").exists());
    assert!(!usb.join("config").exists());
    assert!(inspect(&from, &to, &global, "game").is_ok());
}
struct Fixture {
    _root: crate::test_script::TempRoot,
    from: Paths,
    to: Paths,
    global: GlobalConfig,
    prefix: PathBuf,
}

impl Fixture {
    fn new(native: bool) -> Self {
        Self::in_root(native, crate::test_script::tempdir())
    }

    /// Under the crate directory, whose filesystem snapshots need to
    /// reflink on, unlike the usual temporary directory.
    fn new_in_crate(native: bool) -> Self {
        Self::in_root(
            native,
            crate::test_script::tempdir_in(env!("CARGO_MANIFEST_DIR")),
        )
    }

    fn in_root(native: bool, root: crate::test_script::TempRoot) -> Self {
        let from = paths(root.path(), None);
        let to = paths(root.path(), Some(&root.path().join("usb")));
        let prefix = root.path().join("prefix");
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        fs::write(
            prefix.join("system.reg"),
            "WINE REGISTRY Version 2\n#arch=win64\n",
        )
        .unwrap();
        fs::write(prefix.join("drive_c/data"), "data").unwrap();
        fs::create_dir_all(from.environments_dir()).unwrap();
        let text = if native {
            "kind = 'native'\n[targets.app]\nexe = '/opt/app'\ndesktop = true\n".to_owned()
        } else {
            format!(
                "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
                prefix.display()
            )
        };
        fs::write(from.environment_config("game"), text).unwrap();
        fs::create_dir_all(from.templates_dir()).unwrap();
        fs::write(from.templates_dir().join("work.toml"), "gamemode = true\n").unwrap();
        fs::write(from.global_config(), "# global\n").unwrap();
        fs::create_dir_all(from.art_dir("game").join("app")).unwrap();
        fs::write(from.art_dir("game").join("hero.png"), "art").unwrap();
        std::os::unix::fs::symlink("../hero.png", from.art_dir("game").join("app/link")).unwrap();
        Self {
            _root: root,
            from,
            to,
            global: GlobalConfig::default(),
            prefix,
        }
    }

    fn assert_unpublished(&self) {
        assert!(!self.to.environment_config("game").exists());
        assert!(!self.to.default_prefix_root().join("game").exists());
        assert!(!self.to.art_dir("game").exists());
        assert!(!self.to.templates_dir().exists());
        assert!(!self.to.global_config().parent().unwrap().exists());
        for directory in [
            self.to.default_prefix_root(),
            self.to.portable_root().unwrap().to_owned(),
        ] {
            if directory.exists() {
                for entry in fs::read_dir(directory).unwrap() {
                    let name = entry.unwrap().file_name();
                    assert!(!name.to_string_lossy().starts_with(".wineo-copy-"));
                    assert!(!name.to_string_lossy().starts_with(".wineo-art-"));
                }
            }
        }
    }

    fn assert_no_staging(&self) {
        for directory in [
            self.to.default_prefix_root(),
            self.to.portable_root().unwrap().to_owned(),
        ] {
            for entry in fs::read_dir(directory).unwrap() {
                let name = entry.unwrap().file_name();
                assert!(!name.to_string_lossy().starts_with(".wineo-copy-"));
                assert!(!name.to_string_lossy().starts_with(".wineo-art-"));
            }
        }
        assert!(!self.to.environment_config("game").exists());
    }
}

#[test]
fn a_native_copy_lists_a_rom_outside_the_folder_and_keeps_emulation() {
    let f = Fixture::new(true);
    let config = f.from.environment_config("game");
    let text = fs::read_to_string(&config).unwrap();
    let usb = f.to.portable_root().unwrap().to_owned();
    for (rom, listed) in [
        ("~/roms/prime.rvz".to_owned(), true),
        ("/mnt/roms/prime.rvz".to_owned(), true),
        (usb.join("roms/prime.rvz").display().to_string(), false),
    ] {
        fs::write(
            &config,
            format!("{text}[emulation]\nemulator = 'dolphin'\nrom = '{rom}'\n"),
        )
        .unwrap();
        let review = inspect_native(&f.from, &f.to, "game").unwrap();
        let expected = format!("emulation.rom: {rom}");
        assert_eq!(
            review.external_target_paths.contains(&expected),
            listed,
            "{:?}",
            review.external_target_paths
        );
    }
    let review = inspect_native(&f.from, &f.to, "game").unwrap();
    let copy = execute_native_with(&f.from, &f.to, &review, &Token::new(), |_| {}).unwrap();
    assert_eq!(
        copy.config.emulation.map(|emulation| emulation.emulator),
        Some("dolphin".to_owned())
    );
}

#[test]
fn inspection_cancels_wine_and_native_without_destination_writes() {
    for native in [false, true] {
        let f = Fixture::new(native);
        let cancel = Token::new();
        let mut progress = |event| {
            assert!(matches!(event, ImportProgress::Checking { .. }));
            cancel.cancel();
        };
        let err = if native {
            inspect_native_with(&f.from, &f.to, "game", &cancel, &mut progress).unwrap_err()
        } else {
            inspect_with(&f.from, &f.to, &f.global, "game", &cancel, &mut progress).unwrap_err()
        };
        assert!(err.is::<Canceled>(), "{err}");
        f.assert_unpublished();
        assert!(!f.to.portable_root().unwrap().exists());
    }
}

#[test]
fn copy_cancellation_cleans_prefix_template_and_art_staging() {
    for native in [false, true] {
        for part in ["prefix", "templates", "art"] {
            if native && part == "prefix" {
                continue;
            }
            let f = Fixture::new(native);
            let cancel = Token::new();
            let source = match part {
                "prefix" => f.prefix.clone(),
                "templates" => f.from.templates_dir(),
                _ => f.from.art_dir("game"),
            };
            let mut canceled = false;
            let mut events = |event| {
                assert_ne!(event, CopyEvent::Publishing);
                if let CopyEvent::Progress(ImportProgress::Copied { path }) = event
                    && path.starts_with(&source)
                {
                    canceled = true;
                    cancel.cancel();
                }
            };
            let err = if native {
                let review = inspect_native(&f.from, &f.to, "game").unwrap();
                execute_native_with(&f.from, &f.to, &review, &cancel, &mut events).unwrap_err()
            } else {
                let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
                execute_reviewed_with(&f.from, &f.to, &f.global, &review, &cancel, &mut events)
                    .unwrap_err()
            };
            assert!(canceled);
            assert!(err.is::<Canceled>(), "{err}");
            f.assert_unpublished();
            if native {
                assert!(inspect_native(&f.from, &f.to, "game").unwrap().first_copy);
            } else {
                assert!(
                    inspect(&f.from, &f.to, &f.global, "game")
                        .unwrap()
                        .first_copy
                );
            }
        }
    }
}

#[test]
fn execution_revalidation_is_cancellable_before_and_after_copy() {
    for native in [false, true] {
        for after_copy in [false, true] {
            let f = Fixture::new(native);
            let cancel = Token::new();
            let mut copying = false;
            let mut canceled = false;
            let mut events = |event| match event {
                CopyEvent::Progress(ImportProgress::Started { .. }) => copying = true,
                CopyEvent::Progress(ImportProgress::Checking { .. }) if copying == after_copy => {
                    canceled = true;
                    cancel.cancel();
                }
                CopyEvent::Publishing => panic!("published canceled review"),
                _ => {}
            };
            let err = if native {
                let review = inspect_native(&f.from, &f.to, "game").unwrap();
                execute_native_with(&f.from, &f.to, &review, &cancel, &mut events).unwrap_err()
            } else {
                let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
                execute_reviewed_with(&f.from, &f.to, &f.global, &review, &cancel, &mut events)
                    .unwrap_err()
            };
            assert!(canceled);
            assert!(err.is::<Canceled>(), "{err}");
            f.assert_unpublished();
        }
    }
}

#[test]
fn destination_appearing_during_review_is_not_replaced() {
    let f = Fixture::new(false);
    let mut checks = 0;
    let review = inspect_with(&f.from, &f.to, &f.global, "game", &Token::new(), |event| {
        if let ImportProgress::Checking { .. } = event {
            checks += 1;
        }
    })
    .unwrap();
    let destination = review.destination.clone();
    // The last check of the locked review runs after its destination
    // test, so creating it then is only caught by the copy itself.
    let mut seen = 0;
    let err = execute_reviewed(
        &f.from,
        &f.to,
        &f.global,
        &review,
        &Token::new(),
        |event| {
            if let ImportProgress::Checking { .. } = event {
                seen += 1;
                if seen == checks {
                    fs::create_dir_all(&destination).unwrap();
                    fs::write(destination.join("theirs"), "keep").unwrap();
                }
            }
        },
        |_| {},
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(
            "portable copy destination appeared during review: {}",
            destination.display()
        )
    );
    assert_eq!(
        fs::read_to_string(destination.join("theirs")).unwrap(),
        "keep"
    );
    f.assert_no_staging();
}

#[test]
fn destination_appearing_during_publication_is_not_replaced() {
    let f = Fixture::new(false);
    let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
    let destination = review.destination.clone();
    let err = execute_reviewed_with(&f.from, &f.to, &f.global, &review, &Token::new(), |event| {
        if event == CopyEvent::Publishing {
            fs::create_dir(&destination).unwrap();
            fs::write(destination.join("theirs"), "keep").unwrap();
        }
    })
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(
            "portable copy destination appeared during publication: {}",
            destination.display()
        )
    );
    assert_eq!(
        fs::read_to_string(destination.join("theirs")).unwrap(),
        "keep"
    );
    assert!(!f.to.art_dir("game").exists());
    assert!(!f.to.templates_dir().exists());
    f.assert_no_staging();
}

#[test]
fn late_cancel_preserves_success_and_native_copy_reports_real_progress() {
    for native in [false, true] {
        let f = Fixture::new(native);
        let cancel = Token::new();
        let mut events = Vec::new();
        let mut callback = |event| {
            if event == CopyEvent::Publishing {
                assert!(!f.to.environment_config("game").exists());
                assert!(!f.to.default_prefix_root().join("game").exists());
                assert!(!f.to.art_dir("game").exists());
                assert!(!f.to.templates_dir().exists());
                cancel.cancel();
            }
            events.push(event);
        };
        let result = if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &cancel, &mut callback)
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(&f.from, &f.to, &f.global, &review, &cancel, &mut callback)
        };
        assert_eq!(result.unwrap().name, "game");
        assert!(cancel.is_canceled());
        assert_eq!(
            events
                .iter()
                .filter(|event| **event == CopyEvent::Publishing)
                .count(),
            1
        );
        let boundary = events
            .iter()
            .position(|event| *event == CopyEvent::Publishing)
            .unwrap();
        assert!(matches!(
            events.last(),
            Some(CopyEvent::Progress(ImportProgress::Finished { .. }))
        ));
        for source in [f.from.templates_dir(), f.from.art_dir("game")] {
            assert!(events[..boundary].iter().any(|event| matches!(event,
                    CopyEvent::Progress(ImportProgress::Copied { path }) if path.starts_with(&source))));
        }
        assert_eq!(
            fs::read_link(f.to.art_dir("game").join("app/link")).unwrap(),
            Path::new("../hero.png")
        );
        let destination = fs::read_to_string(f.to.environment_config("game")).unwrap();
        if native {
            assert!(destination.contains("desktop = false"));
            let totals: Vec<_> = events
                .iter()
                .filter_map(|event| match event {
                    CopyEvent::Progress(ImportProgress::Started { entries }) => Some(*entries),
                    _ => None,
                })
                .collect();
            assert_eq!(totals, [2, 4]);
            assert_eq!(
                events.last(),
                Some(&CopyEvent::Progress(ImportProgress::Finished {
                    entries: 6
                }))
            );
        }
        assert_eq!(
            fs::read_to_string(f.to.templates_dir().join("work.toml")).unwrap(),
            "gamemode = true\n"
        );
    }
}

#[test]
fn publish_failures_still_report_published_paths_after_late_cancel() {
    for native in [false, true] {
        let f = Fixture::new(native);
        let cancel = Token::new();
        let mut events = |event| {
            if event == CopyEvent::Publishing {
                // Racing art prevents publication after templates (and the Wine prefix).
                fs::create_dir_all(f.to.art_dir("game")).unwrap();
                cancel.cancel();
            }
        };
        let err = if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &cancel, &mut events).unwrap_err()
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(&f.from, &f.to, &f.global, &review, &cancel, &mut events)
                .unwrap_err()
        };
        assert!(!err.is::<Canceled>());
        let message = err.to_string();
        assert!(message.contains("copied files remain at"), "{message}");
        assert!(
            message.contains(&f.to.templates_dir().display().to_string()),
            "{message}"
        );
        if !native {
            assert!(
                message.contains(
                    &f.to
                        .default_prefix_root()
                        .join("game")
                        .display()
                        .to_string()
                ),
                "{message}"
            );
        }
        assert!(message.contains("move them aside and retry"), "{message}");
        assert!(!f.to.environment_config("game").exists());
    }
}

#[test]
fn a_prefix_change_after_review_is_refused_under_the_lock() {
    let f = Fixture::new(false);
    let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
    // Same size and mtime, so only the content fingerprint can see it.
    let data = f.prefix.join("drive_c/data");
    let modified = fs::metadata(&data).unwrap().modified().unwrap();
    fs::write(&data, "edit").unwrap();
    fs::File::options()
        .write(true)
        .open(&data)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let err = execute_reviewed(
        &f.from,
        &f.to,
        &f.global,
        &review,
        &Token::new(),
        |_| {},
        |_| {},
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "the prefix changed since it was checked (is something still running in it?)"
    );
    f.assert_unpublished();
}

#[test]
fn an_interrupted_restore_after_review_is_reported_as_one() {
    let f = Fixture::new(false);
    let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
    let marker = f.from.restore_marker("game");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(&marker, "{}").unwrap();
    let err = execute_reviewed(
        &f.from,
        &f.to,
        &f.global,
        &review,
        &Token::new(),
        |_| {},
        |_| {},
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("interrupted snapshot restore; run `wineo snapshot recover game`"),
        "{err}"
    );
    f.assert_unpublished();
}

#[test]
fn portable_copies_carry_progress_and_notes_over_a_stale_destination_entry() {
    for native in [false, true] {
        let f = Fixture::new(native);
        let copied = Entry {
            progress: Some(library::Progress::Completed),
            notes: Some(std::sync::Arc::from("100%\n\"all\" \\ secrets")),
            ..test_entry(false, false, Some(1_792_254_000))
        };
        let stale = Entry {
            progress: Some(library::Progress::Abandoned),
            notes: Some(std::sync::Arc::from("someone else's")),
            ..test_entry(false, false, None)
        };
        library::put(&f.from, "game", Some(&copied)).unwrap();
        library::put(&f.to, "game", Some(&stale)).unwrap();

        let mut warnings = Vec::new();
        let mut collect = |event| {
            if let CopyEvent::Warning(warning) = event {
                warnings.push(warning);
            }
        };
        if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &Token::new(), &mut collect).unwrap();
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(
                &f.from,
                &f.to,
                &f.global,
                &review,
                &Token::new(),
                &mut collect,
            )
            .unwrap();
        }
        // The stale entry's notes are saved, which is the only thing said
        // (`portable_copies_save_the_notes_of_a_stale_destination_entry`).
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0]
                .to_string()
                .starts_with("The name game had notes from an environment that's gone."),
            "{warnings:?}"
        );
        assert_eq!(library::load(&f.to).environments.get("game"), Some(&copied));
    }
}

#[test]
fn portable_copies_carry_an_accepted_anti_cheat_warning() {
    let f = Fixture::new(true);
    let copied = Entry {
        anticheat_accepted: vec!["pubg-battlegrounds".into()],
        ..test_entry(false, false, Some(1_792_254_000))
    };
    library::put(&f.from, "game", Some(&copied)).unwrap();
    let review = inspect_native(&f.from, &f.to, "game").unwrap();
    execute_native_with(&f.from, &f.to, &review, &Token::new(), &mut |_| {}).unwrap();
    assert_eq!(library::load(&f.to).environments.get("game"), Some(&copied));
}

#[test]
fn portable_copies_save_the_notes_of_a_stale_destination_entry() {
    // The source has an entry with other notes, one without notes, or none.
    let sources = [
        Some(Entry {
            notes: Some(std::sync::Arc::from("the copy's own")),
            ..test_entry(false, false, Some(1_792_254_000))
        }),
        Some(test_entry(true, false, Some(1_792_254_000))),
        None,
    ];
    for native in [false, true] {
        for copied in &sources {
            let f = Fixture::new(native);
            let stale = Entry {
                progress: Some(library::Progress::Abandoned),
                notes: Some(std::sync::Arc::from("someone else's\n\"notes\"")),
                ..test_entry(false, false, None)
            };
            if let Some(copied) = copied {
                library::put(&f.from, "game", Some(copied)).unwrap();
            }
            library::put(&f.to, "game", Some(&stale)).unwrap();

            let mut warnings = Vec::new();
            let mut collect = |event| {
                if let CopyEvent::Warning(warning) = event {
                    warnings.push(warning);
                }
            };
            if native {
                let review = inspect_native(&f.from, &f.to, "game").unwrap();
                execute_native_with(&f.from, &f.to, &review, &Token::new(), &mut collect).unwrap();
            } else {
                let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
                execute_reviewed_with(
                    &f.from,
                    &f.to,
                    &f.global,
                    &review,
                    &Token::new(),
                    &mut collect,
                )
                .unwrap();
            }

            let files: Vec<_> = fs::read_dir(f.to.restore_notes_dir())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(files.len(), 1, "{files:?}");
            assert_eq!(
                fs::read_to_string(&files[0]).unwrap(),
                "someone else's\n\"notes\"\n"
            );
            assert_eq!(
                warnings,
                [format!(
                    "The name game had notes from an environment that's gone. They're saved in {}.",
                    files[0].display()
                )]
            );
            // The copy has what the source had, and none of the stale entry.
            assert_eq!(
                library::load(&f.to).environments.get("game"),
                copied.as_ref()
            );
        }
    }
}

#[test]
fn portable_copies_over_a_stale_entry_without_notes_say_nothing() {
    for native in [false, true] {
        let f = Fixture::new(native);
        library::put(
            &f.to,
            "game",
            Some(&Entry {
                progress: Some(library::Progress::Abandoned),
                ..test_entry(true, false, None)
            }),
        )
        .unwrap();
        let mut warnings = Vec::new();
        let mut collect = |event| {
            if let CopyEvent::Warning(warning) = event {
                warnings.push(warning);
            }
        };
        if native {
            let review = inspect_native(&f.from, &f.to, "game").unwrap();
            execute_native_with(&f.from, &f.to, &review, &Token::new(), &mut collect).unwrap();
        } else {
            let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
            execute_reviewed_with(
                &f.from,
                &f.to,
                &f.global,
                &review,
                &Token::new(),
                &mut collect,
            )
            .unwrap();
        }
        assert_eq!(warnings, Vec::<String>::new());
        assert!(!f.to.restore_notes_dir().exists());
    }
}

/// Copies the fixture's environment with `head` added to the config's root
/// keys. Returns the review's changed settings and the copy's config text.
fn copy_with(native: bool, head: &str) -> (Vec<Text>, String) {
    let f = Fixture::new(native);
    let config = f.from.environment_config("game");
    let text = fs::read_to_string(&config).unwrap();
    let original = format!("{head}# source comment\n{text}");
    fs::write(&config, &original).unwrap();
    let changed = if native {
        let review = inspect_native(&f.from, &f.to, "game").unwrap();
        execute_native_with(&f.from, &f.to, &review, &Token::new(), |_| {}).unwrap();
        review.changed_settings
    } else {
        let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
        execute_reviewed_with(&f.from, &f.to, &f.global, &review, &Token::new(), |_| {}).unwrap();
        review.changed_settings
    };
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    let copied = fs::read_to_string(f.to.environment_config("game")).unwrap();
    assert!(copied.contains("# source comment"), "{copied}");
    (changed, copied)
}

fn game_tags(text: &str) -> usize {
    EnvironmentConfig::parse(Path::new("<test>"), text)
        .unwrap()
        .tags
        .iter()
        .filter(|tag| *tag == "game")
        .count()
}

fn game_tag_lines(changed: &[Text]) -> usize {
    changed
        .iter()
        .filter(|line| line.to_string() == "game tag added")
        .count()
}

#[test]
fn a_portable_copy_of_an_untagged_store_game_gets_one_game_tag() {
    // The copy keeps a Heroic id, which already makes it a game, so only the
    // GOG and Epic ones need the tag.
    for (native, head, tagged) in [
        (false, "gog_id = '1207658924'\n", true),
        (false, "epic_id = 'abc'\n", true),
        (false, "heroic_id = 'side'\n", false),
        (true, "gog_id = '1207658924'\n", true),
        (true, "heroic_id = 'side'\n", false),
    ] {
        let (changed, text) = copy_with(native, head);
        assert_eq!(game_tags(&text), usize::from(tagged), "{head}: {text}");
        assert_eq!(game_tag_lines(&changed), usize::from(tagged), "{changed:?}");
    }
}

#[test]
fn a_portable_copy_that_has_the_tag_or_is_not_a_game_gets_none() {
    for native in [false, true] {
        let (changed, text) = copy_with(native, "gog_id = '1'\ntags = ['game'] # mine\n");
        assert_eq!(game_tags(&text), 1, "{text}");
        assert!(text.contains("tags = ['game'] # mine\n"), "{text}");
        assert_eq!(game_tag_lines(&changed), 0, "{changed:?}");

        let (changed, text) = copy_with(native, "");
        assert_eq!(game_tags(&text), 0, "{text}");
        assert_eq!(game_tag_lines(&changed), 0, "{changed:?}");
    }
}

#[test]
fn a_portable_copy_of_an_emulated_game_gets_no_tag() {
    let f = Fixture::new(true);
    let config = f.from.environment_config("game");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!(
            "gog_id = '1'\n{text}[emulation]\nemulator = 'dolphin'\nrom = '~/roms/prime.rvz'\n"
        ),
    )
    .unwrap();
    let review = inspect_native(&f.from, &f.to, "game").unwrap();
    execute_native_with(&f.from, &f.to, &review, &Token::new(), |_| {}).unwrap();
    let copied = fs::read_to_string(f.to.environment_config("game")).unwrap();
    assert_eq!(game_tags(&copied), 0, "{copied}");
    assert_eq!(game_tag_lines(&review.changed_settings), 0);
}

#[test]
fn a_portable_copy_with_gog_and_heroic_ids_keeps_heroic_and_adds_no_tag() {
    for native in [false, true] {
        let (changed, text) = copy_with(native, "gog_id = '1'\nheroic_id = '1'\n");
        assert!(!text.contains("gog_id"), "{text}");
        assert!(text.contains("heroic_id = '1'"), "{text}");
        assert_eq!(game_tags(&text), 0, "{text}");
        assert_eq!(game_tag_lines(&changed), 0, "{changed:?}");
    }
}

#[test]
fn a_portable_copy_fills_an_empty_tags_list_with_just_the_game_tag() {
    for native in [false, true] {
        let (changed, text) = copy_with(native, "tags = []\ngog_id = '1'\n");
        assert!(text.contains("tags = [\"game\"]\n"), "{text}");
        assert_eq!(game_tags(&text), 1, "{text}");
        assert_eq!(game_tag_lines(&changed), 1, "{changed:?}");
    }
}

#[test]
fn a_snapshot_is_judged_by_its_own_saved_config_not_the_live_one() {
    let f = Fixture::new_in_crate(false);
    if !f.prefix.exists() || !reflinks_supported(&f.prefix) {
        return;
    }
    let config = f.from.environment_config("game");
    let plain = fs::read_to_string(&config).unwrap();
    let store = format!("gog_id = '1'\n{plain}");
    let snapshot = |label: &str| {
        let review = snapshot::inspect_create(&f.from, &f.global, "game", label).unwrap();
        snapshot::create_reviewed(&f.from, &f.global, &review, &Token::new(), |_| {}).unwrap();
    };
    // "store" was taken as a store game, "plain" as something else, and the
    // live config has since swapped back to the store one.
    fs::write(&config, &store).unwrap();
    snapshot("store");
    fs::write(&config, &plain).unwrap();
    snapshot("plain");
    fs::write(&config, &store).unwrap();

    let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
    execute_reviewed_with(&f.from, &f.to, &f.global, &review, &Token::new(), |_| {}).unwrap();
    let saved = |label: &str| {
        let path =
            f.to.snapshot_root(&f.to.portable_root().unwrap().join("prefixes/game"), "game")
                .join(label)
                .join("config.toml");
        fs::read_to_string(path).unwrap()
    };
    assert_eq!(game_tags(&saved("store")), 1, "{}", saved("store"));
    assert_eq!(game_tags(&saved("plain")), 0, "{}", saved("plain"));
    assert!(!saved("store").contains("gog_id"));
    let live = fs::read_to_string(f.to.environment_config("game")).unwrap();
    assert_eq!(game_tags(&live), 1, "{live}");
}

/// Whether `dir`'s filesystem can reflink, which snapshots need.
fn reflinks_supported(dir: &Path) -> bool {
    let source = dir.join("reflink-probe-source");
    let destination = dir.join("reflink-probe");
    fs::write(&source, "probe").unwrap();
    let input = File::open(&source).unwrap();
    let output = File::create(&destination).unwrap();
    let supported = crate::os::reflink(&output, &input).is_ok();
    fs::remove_file(source).unwrap();
    fs::remove_file(destination).unwrap();
    supported
}

#[test]
fn a_copy_that_stops_or_loses_something_is_worded_whole() {
    use crate::text::said_in;
    const OWN: &str = "
core-list-comma = { \" + \" }
core-portable-left = { $error }, SEE { $paths }
core-portable-overlap = { $path } MEETS { $folder }
core-portable-library-newer = TOO NEW FOR { $name }
core-portable-library-unreadable = UNREAD ({ $error }) FOR { $name }
core-portable-library-unwritten = UNWRITTEN ({ $error }) FOR { $name }
core-library-cause-unreadable = BROKEN: { $error }
core-error-config-syntax = BAD { $path }
";
    let published = [PathBuf::from("/a"), PathBuf::from("/b")];
    let stopped =
        || anyhow::Error::from(text!("core-portable-overlap", path = "/x", folder = "/y"));
    let error = copied_files_left(&published, stopped());
    assert_eq!(
        said_in(OWN, Message::of(&error)),
        "/x MEETS /y, SEE /a + /b"
    );
    // Before anything is published there's nothing to add.
    let error = copied_files_left(&[], stopped());
    assert_eq!(said_in(OWN, Message::of(&error)), "/x MEETS /y");

    let warned = |source: Option<&str>, destination: Option<&str>| {
        let f = Fixture::new(true);
        for (paths, text) in [(&f.from, source), (&f.to, destination)] {
            if let Some(text) = text {
                let file = paths.library_file();
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
        }
        if source.is_none() {
            library::put(&f.from, "game", Some(&test_entry(true, false, None))).unwrap();
        }
        let review = inspect_native(&f.from, &f.to, "game").unwrap();
        let mut found = Vec::new();
        execute_native(&f.from, &f.to, &review, &Token::new(), |warning| {
            found.push(said_in(OWN, warning));
        })
        .unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        found.remove(0)
    };
    assert_eq!(
        warned(Some("[broken\n"), None),
        "UNREAD (unclosed table, expected `]`) FOR game"
    );
    assert_eq!(
        warned(Some("schema_version = 99\n"), None),
        "TOO NEW FOR game"
    );
    let text = warned(None, Some("[broken\n"));
    assert!(text.starts_with("UNWRITTEN (BROKEN: BAD /"), "{text}");
    assert!(text.ends_with("expected `]`) FOR game"), "{text}");
}

#[test]
fn a_librarys_reason_loses_its_space_and_then_its_stops() {
    for (reason, shown) in [
        ("why .", "why "),
        ("why..\n", "why"),
        ("why. .", "why. "),
        ("why", "why"),
    ] {
        let problem = library::Problem {
            reason: Text::plain(reason),
            line: None,
            newer_version: false,
        };
        assert_eq!(
            library_unread("game", &problem).to_string(),
            format!(
                "Can't read the source library.toml: {shown}. The copy of game didn't keep its favorite, hidden flag, added date, progress, notes, or Steam number."
            )
        );
    }
}

/// Where a copy publishes a file on its own, and what the source has there.
fn lone_files(f: &Fixture) -> [(PathBuf, PathBuf); 2] {
    let log = f.from.stats_log("game");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "played\n").unwrap();
    [
        (log, f.to.stats_log("game")),
        (f.from.global_config(), f.to.global_config()),
    ]
}

/// Copies `f`'s environment, running `at_publishing` as publishing begins,
/// and returns what the copy failed with.
fn failed_copy(f: &Fixture, native: bool, mut at_publishing: impl FnMut()) -> String {
    let mut events = |event| {
        if event == CopyEvent::Publishing {
            at_publishing();
        }
    };
    let error = if native {
        let review = inspect_native(&f.from, &f.to, "game").unwrap();
        execute_native_with(&f.from, &f.to, &review, &Token::new(), &mut events)
    } else {
        let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
        execute_reviewed_with(
            &f.from,
            &f.to,
            &f.global,
            &review,
            &Token::new(),
            &mut events,
        )
    }
    .unwrap_err();
    Message::top(&error).to_string()
}

/// A folder that can be written in but not read takes the file, and then
/// can't be synced.
#[test]
fn a_file_whose_last_sync_failed_is_listed_as_left() {
    use std::os::unix::fs::PermissionsExt;
    if rustix::process::geteuid().is_root() {
        return;
    }
    for native in [false, true] {
        for which in 0..2 {
            let f = Fixture::new(native);
            let (_, file) = &lone_files(&f)[which];
            let folder = file.parent().unwrap();
            let mode = |mode| fs::set_permissions(folder, fs::Permissions::from_mode(mode));
            let error = failed_copy(&f, native, || {
                fs::create_dir_all(folder).unwrap();
                mode(0o300).unwrap();
            });
            mode(0o700).unwrap();
            assert!(file.exists());
            assert!(!f.to.environment_config("game").exists());
            assert_eq!(
                error.matches(&*file.display().to_string()).count(),
                1 + usize::from(which == 0),
                "{error}"
            );
        }
    }
}

#[test]
fn a_file_someone_else_puts_there_meanwhile_isnt_listed() {
    let root = crate::test_script::tempdir();
    let path = root.path().join("file");
    let mut published = Vec::new();
    for (written, listed) in [("theirs", false), ("ours and more", true)] {
        let result = publish_file(&path, b"ours", &mut published, || {
            fs::write(&path, written)?;
            fail!("core-portable-templates-changed")
        });
        assert!(result.is_err());
        assert_eq!(published.contains(&path), listed, "{written}");
        fs::remove_file(&path).unwrap();
    }
}

/// Even one that says just what the copy would have.
#[test]
fn a_file_that_was_there_first_isnt_listed_as_left() {
    for native in [false, true] {
        for which in 0..2 {
            let f = Fixture::new(native);
            let (source, file) = &lone_files(&f)[which];
            let error = failed_copy(&f, native, || {
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::copy(source, file).unwrap();
            });
            assert!(!f.to.environment_config("game").exists());
            assert_eq!(
                error.matches(&*file.display().to_string()).count(),
                1,
                "{error}"
            );
        }
    }
}

mod english_text;

#[test]
fn portable_copies_carry_a_steam_number_over_a_stale_one() {
    let f = Fixture::new(false);
    let with = |number| Entry {
        app_id: library::AppId::parse(number),
        ..test_entry(false, false, Some(1_792_254_000))
    };
    library::put(&f.from, "game", Some(&with("1145360"))).unwrap();
    library::put(&f.to, "game", Some(&with("7"))).unwrap();
    let review = inspect(&f.from, &f.to, &f.global, "game").unwrap();
    execute_reviewed_with(
        &f.from,
        &f.to,
        &f.global,
        &review,
        &Token::new(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(library::load(&f.to).environments["game"], with("1145360"));
}
