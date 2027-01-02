use crate::test_script::write_script;
use std::ffi::OsString;
use std::os::unix::fs::{MetadataExt, symlink};

use super::*;

fn paths(root: &Path) -> Paths {
    Paths::from_lookup(|key| match key {
        "HOME" => Some(OsString::from(root)),
        _ => None,
    })
    .unwrap()
}

fn prefix(root: &Path, proton: bool) {
    let wine = if proton {
        root.join("pfx")
    } else {
        root.to_owned()
    };
    fs::create_dir_all(wine.join("drive_c")).unwrap();
    fs::write(
        wine.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    fs::write(wine.join("drive_c/game.exe"), b"game").unwrap();
}

fn setup(root: &Path, proton: bool) -> (Paths, PathBuf, String) {
    let paths = paths(root);
    let source = root.join("source");
    prefix(&source, proton);
    fs::write(source.join("extra"), b"same").unwrap();
    fs::hard_link(source.join("extra"), source.join("extra_link")).unwrap();
    symlink(source.join("extra"), source.join("internal_link")).unwrap();
    symlink("/some/external/game", source.join("external_link")).unwrap();
    let wine = if proton {
        source.join("pfx")
    } else {
        source.clone()
    };
    let text = format!(
        "# source comment\nprefix = '{}'\nrunner = 'wine'\narch = 'win64'\nheroic_id = 'id'\ngameid = 'game'\nstore = 'steam'\n\n[env]\nSOURCE_NOTE = '{}'\n\n[targets.game]\nexe = '{}' # exe comment\ncwd = '{}'\nargs = ['--from={}']\ndesktop = true\nname = 'Game'\ndefault = true\n\n[targets.external]\nexe = '/some/external/game'\ncwd = 'C:\\\\Games'\n\n[targets.home]\nexe = '~/Games/ProjectZomboid/ProjectZomboid64.exe'\n",
        source.display(),
        source.display(),
        wine.join("drive_c/game.exe").display(),
        wine.join("drive_c").display(),
        source.display(),
    );
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("source"), &text).unwrap();
    (paths, source, text)
}

#[test]
fn clone_keeps_source_and_rewrites_only_selected_config_fields() {
    for proton in [false, true] {
        let root = crate::test_script::tempdir();
        let (paths, source, original) = setup(root.path(), proton);
        let destination = root.path().join("copy");
        let review = inspect(
            &paths,
            &GlobalConfig::default(),
            "source",
            "copy",
            Some(&destination),
        )
        .unwrap();
        assert_eq!(review.layout == ImportLayout::Proton, proton);
        assert!(
            review
                .literal_source_paths
                .contains(&"env.SOURCE_NOTE".to_owned())
        );
        assert!(
            review
                .external_target_paths
                .iter()
                .any(|path| path.contains("targets.external.exe"))
        );
        assert!(review.external_target_paths.iter().any(|path| {
            path.contains("targets.home.exe: ~/Games/ProjectZomboid/ProjectZomboid64.exe")
        }));
        assert!(
            !review
                .external_target_paths
                .iter()
                .any(|path| path.contains("targets.external.cwd"))
        );
        let clone = execute_reviewed(
            &paths,
            &GlobalConfig::default(),
            &review,
            &Token::new(),
            |_| {},
        )
        .unwrap();
        assert_eq!(clone.config.heroic_id, None);
        assert_eq!(clone.config.wine().unwrap().gameid.as_deref(), Some("game"));
        assert_eq!(clone.config.wine().unwrap().store.as_deref(), Some("steam"));
        assert_eq!(clone.config.targets["game"].name.as_deref(), Some("Game"));
        assert!(clone.config.targets["game"].default);
        assert!(!clone.config.targets["game"].desktop);
        assert_eq!(clone.config.targets["external"].exe, "/some/external/game");
        assert_eq!(
            clone.config.targets["home"].exe,
            "~/Games/ProjectZomboid/ProjectZomboid64.exe"
        );
        assert_eq!(
            clone.config.targets["external"].cwd.as_deref(),
            Some("C:\\\\Games")
        );
        let text = fs::read_to_string(paths.environment_config("copy")).unwrap();
        assert!(text.contains("# source comment"));
        assert!(text.contains("# exe comment"));
        assert!(!text.contains("heroic_id"));
        assert!(
            text.contains(
                &destination
                    .join(if proton {
                        "pfx/drive_c/game.exe"
                    } else {
                        "drive_c/game.exe"
                    })
                    .to_string_lossy()
                    .to_string()
            )
        );
        assert_eq!(
            fs::read_to_string(paths.environment_config("source")).unwrap(),
            original
        );
        assert_eq!(fs::read(source.join("extra")).unwrap(), b"same");
        assert_eq!(
            fs::metadata(destination.join("extra")).unwrap().ino(),
            fs::metadata(destination.join("extra_link")).unwrap().ino()
        );
        assert_ne!(
            fs::metadata(source.join("extra")).unwrap().ino(),
            fs::metadata(destination.join("extra")).unwrap().ino()
        );
        assert_eq!(
            fs::read_link(destination.join("internal_link")).unwrap(),
            destination.join("extra")
        );
        assert_eq!(
            fs::read_link(destination.join("external_link")).unwrap(),
            Path::new("/some/external/game")
        );
    }
}

#[test]
fn wine_clone_replaces_stale_library_entry_and_warns_when_broken() {
    let root = crate::test_script::tempdir();
    let (paths, _, _) = setup(root.path(), false);
    crate::library::set_favorite(&paths, "copy", true).unwrap();
    crate::library::set_hidden(&paths, "copy", true).unwrap();
    let review = inspect(&paths, &GlobalConfig::default(), "source", "copy", None).unwrap();
    let mut events = Vec::new();
    execute_reviewed(
        &paths,
        &GlobalConfig::default(),
        &review,
        &Token::new(),
        |event| events.push(event),
    )
    .unwrap();
    assert!(!crate::library::load(&paths).environments["copy"].favorite);
    assert!(!crate::library::load(&paths).environments["copy"].hidden);

    let library = paths.library_file();
    let mut broken = fs::read(&library).unwrap();
    broken.extend_from_slice(b"\n[broken\n");
    fs::write(&library, &broken).unwrap();
    let review = inspect(&paths, &GlobalConfig::default(), "source", "another", None).unwrap();
    execute_reviewed(
        &paths,
        &GlobalConfig::default(),
        &review,
        &Token::new(),
        |event| events.push(event),
    )
    .unwrap();
    assert!(paths.environment_config("another").exists());
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ImportProgress::Warning(warning)
        if warning.to_string().starts_with("Can't update library.toml: ")
        && warning.to_string().contains("it can't be read")))
    );
    assert_eq!(fs::read(&library).unwrap(), broken);
}

#[test]
fn cloning_a_legacy_config_versions_only_the_copy() {
    let root = crate::test_script::tempdir();
    let (paths, _source, original) = setup(root.path(), false);
    let source_config = paths.environment_config("source");
    let before = fs::metadata(&source_config).unwrap().modified().unwrap();
    let global = GlobalConfig::default();
    let destination = root.path().join("copy");
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    let clone = execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).unwrap();
    assert_eq!(clone.config.schema_version, 1);
    let text = fs::read_to_string(paths.environment_config("copy")).unwrap();
    assert!(text.starts_with("# source comment\n"), "{text}");
    assert!(
        text.contains("store = 'steam'\nschema_version = 1\ntags = [\"game\"]\n\n[env]"),
        "{text}"
    );
    assert_eq!(fs::read_to_string(&source_config).unwrap(), original);
    assert_eq!(
        fs::metadata(&source_config).unwrap().modified().unwrap(),
        before
    );
}

#[test]
fn cloning_refuses_an_unsupported_version() {
    let root = crate::test_script::tempdir();
    let (paths, _source, original) = setup(root.path(), false);
    let text = format!("schema_version = 2\n{original}");
    fs::write(paths.environment_config("source"), &text).unwrap();
    let destination = root.path().join("copy");
    let err = inspect(
        &paths,
        &GlobalConfig::default(),
        "source",
        "copy",
        Some(&destination),
    )
    .unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<crate::error::Error>(),
            Some(crate::error::Error::SchemaVersion { .. })
        ),
        "{err}"
    );
    assert!(!destination.exists());
    assert!(!paths.environment_config("copy").exists());
    assert_eq!(
        fs::read_to_string(paths.environment_config("source")).unwrap(),
        text
    );
}

#[test]
fn clone_refuses_changes_collisions_and_cancellation_without_publication() {
    let root = crate::test_script::tempdir();
    let (paths, source, original) = setup(root.path(), false);
    let global = GlobalConfig::default();
    let destination = root.path().join("copy");
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    let cancelled = Token::new();
    cancelled.cancel();
    assert!(execute_reviewed(&paths, &global, &review, &cancelled, |_| {}).is_err());
    assert!(!destination.exists());
    assert!(!paths.environment_config("copy").exists());
    fs::write(source.join("extra"), b"changed").unwrap();
    assert!(execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).is_err());
    assert!(!destination.exists());
    fs::write(source.join("extra"), b"same").unwrap();
    fs::write(
        paths.environment_config("source"),
        format!("{original}\n# changed\n"),
    )
    .unwrap();
    assert!(execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).is_err());
    assert!(!destination.exists());
    assert!(
        inspect(
            &paths,
            &global,
            "source",
            "copy",
            Some(&source.join("nested"))
        )
        .is_err()
    );
    fs::create_dir(&destination).unwrap();
    assert!(inspect(&paths, &global, "source", "copy", Some(&destination)).is_err());
}

#[test]
fn cancel_during_verification_publishes_nothing() {
    let root = crate::test_script::tempdir();
    let (paths, _source, _) = setup(root.path(), false);
    let global = GlobalConfig::default();
    let destination = root.path().join("copy");
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    let cancel = Token::new();
    let mut copying = false;
    let mut checks = 0;
    let err = execute_reviewed(&paths, &global, &review, &cancel, |event| match event {
        ImportProgress::Started { .. } => copying = true,
        ImportProgress::Checking { .. } if copying => {
            checks += 1;
            cancel.cancel();
        }
        ImportProgress::Finished { .. } => panic!("published a canceled clone"),
        _ => {}
    })
    .unwrap_err();
    assert!(err.is::<Canceled>(), "{err}");
    assert!(checks > 0);
    assert!(!destination.exists());
    assert!(!paths.environment_config("copy").exists());
    for entry in fs::read_dir(root.path()).unwrap() {
        let name = entry.unwrap().file_name();
        assert!(!name.to_string_lossy().starts_with(".wineo-clone-"));
    }
}

#[test]
fn inline_targets_rebase_paths_and_disable_desktop_without_changing_layout() {
    for inline_root in [false, true] {
        let root = crate::test_script::tempdir();
        let (paths, source, _) = setup(root.path(), false);
        let target = format!(
            "game = {{ exe = '{}', cwd = '{}', desktop = true, name = 'Game' }}",
            source.join("drive_c/game.exe").display(),
            source.join("drive_c").display()
        );
        let targets = if inline_root {
            format!("targets = {{ {target} }} # target comment\n")
        } else {
            format!("[targets]\n{target} # target comment\n")
        };
        let original = format!(
            "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\nheroic_id = 'id'\n{targets}",
            source.display()
        );
        fs::write(paths.environment_config("source"), &original).unwrap();
        let destination = root.path().join("copy");
        let review = inspect(
            &paths,
            &GlobalConfig::default(),
            "source",
            "copy",
            Some(&destination),
        )
        .unwrap();
        let clone = execute_reviewed(
            &paths,
            &GlobalConfig::default(),
            &review,
            &Token::new(),
            |_| {},
        )
        .unwrap();
        assert_eq!(
            clone.config.targets["game"].exe,
            destination.join("drive_c/game.exe").to_string_lossy()
        );
        assert_eq!(
            clone.config.targets["game"].cwd.as_deref(),
            Some(destination.join("drive_c").to_string_lossy().as_ref())
        );
        assert!(!clone.config.targets["game"].desktop);
        let text = fs::read_to_string(paths.environment_config("copy")).unwrap();
        assert!(text.contains("# target comment"));
        assert!(text.contains("game = {"));
        assert!(!text.contains("heroic_id"));
        assert_eq!(
            fs::read_to_string(paths.environment_config("source")).unwrap(),
            original
        );
    }
}

#[test]
fn ambiguous_configured_root_uses_runner_layout_without_normalizing_root() {
    for proton in [false, true] {
        let root = crate::test_script::tempdir();
        let (paths, source, _) = setup(root.path(), false);
        prefix(&source.join("pfx"), false);
        let runner_root = root.path().join("runners");
        let runner_name = if proton { "proton-build" } else { "wine-build" };
        let executable = if proton {
            runner_root.join(runner_name).join("proton")
        } else {
            runner_root.join(runner_name).join("bin/wine")
        };
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        write_script(&executable, b"#!/bin/sh\n");
        if !proton {
            let server = executable.with_file_name("wineserver");
            write_script(&server, b"#!/bin/sh\n");
        }
        fs::write(
            paths.environment_config("source"),
            format!(
                "prefix = '{}'\nrunner = '{runner_name}'\narch = 'win64'\n",
                source.display()
            ),
        )
        .unwrap();
        let mut global = GlobalConfig::default();
        global.defaults.runner_root = Some(runner_root.to_string_lossy().into_owned());
        let destination = root.path().join("copy");
        let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
        assert_eq!(review.layout == ImportLayout::Proton, proton);
        assert_eq!(review.source_root, source);
        execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).unwrap();
        assert!(destination.join("system.reg").is_file());
        assert!(destination.join("pfx/system.reg").is_file());
    }
}

#[test]
fn copy_change_leaves_no_destination_and_registration_failure_keeps_completed_copy() {
    let root = crate::test_script::tempdir();
    let (paths, source, _) = setup(root.path(), false);
    let global = GlobalConfig::default();
    let destination = root.path().join("copy");
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    let result = execute_reviewed(&paths, &global, &review, &Token::new(), |event| {
        if matches!(event, ImportProgress::Started { .. }) {
            fs::write(source.join("extra"), b"changed during copy").unwrap();
        }
    });
    assert!(result.unwrap_err().to_string().contains("changed while"));
    assert!(!destination.exists());
    assert!(!paths.environment_config("copy").exists());

    fs::write(source.join("extra"), b"same").unwrap();
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    let config_path = paths.environment_config("copy");
    let result = execute_reviewed(&paths, &global, &review, &Token::new(), |event| {
        if matches!(event, ImportProgress::Finished { .. }) {
            fs::write(&config_path, "occupied").unwrap();
        }
    });
    let error = result.unwrap_err().to_string();
    assert!(error.contains("move it aside and retry clone"), "{error}");
    assert!(destination.join("drive_c/game.exe").is_file());
    assert_eq!(fs::read(&config_path).unwrap(), b"occupied");
}

#[test]
fn a_prefix_change_after_review_is_refused_under_the_lock() {
    let root = crate::test_script::tempdir();
    let (paths, source, _) = setup(root.path(), false);
    let global = GlobalConfig::default();
    let destination = root.path().join("copy");
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    fs::write(source.join("drive_c/game.exe"), b"edit").unwrap();
    let error = execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the prefix changed since it was checked (is something still running in it?)"
    );
    assert!(!destination.exists());
    assert!(!paths.environment_config("copy").exists());
}

#[test]
fn a_native_clone_keeps_emulation_so_it_counts_as_the_same_rom() {
    let root = crate::test_script::tempdir();
    let paths = paths(root.path());
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let emulation = "[emulation] # where it came from\nemulator = 'dolphin'\nsystem = 'gamecube'\nrom = '~/roms/prime.rvz'\n";
    fs::write(
        paths.environment_config("prime"),
        format!(
            "kind = 'native'\n{emulation}\n[targets.prime]\nexe = '/bin/true'\ndesktop = true\n"
        ),
    )
    .unwrap();
    let reviewed = inspect_native(&paths, "prime", "prime-copy").unwrap();
    let copy = execute_native(&paths, &reviewed, |_| {}).unwrap();
    let source = Environment::load(&paths, "prime").unwrap();
    assert_eq!(copy.config.emulation, source.config.emulation);
    assert_eq!(
        copy.config
            .emulation
            .as_ref()
            .map(|emulation| emulation.rom.as_str()),
        Some("~/roms/prime.rvz")
    );
    let text = fs::read_to_string(paths.environment_config("prime-copy")).unwrap();
    assert!(text.contains(emulation), "{text}");
}

#[test]
fn a_clone_gets_an_id_of_its_own() {
    let root = crate::test_script::tempdir();
    let (paths, _, _) = setup(root.path(), false);
    let source = crate::environment::EnvironmentIdentity::acquire(&paths, "source")
        .unwrap()
        .unwrap()
        .id()
        .unwrap();
    let review = inspect(&paths, &GlobalConfig::default(), "source", "copy", None).unwrap();
    execute_reviewed(
        &paths,
        &GlobalConfig::default(),
        &review,
        &Token::new(),
        |_| {},
    )
    .unwrap();
    let library = crate::library::load(&paths);
    let copy = library.environments["copy"]
        .id
        .expect("the clone has an id");
    assert_ne!(copy, source);
    assert_eq!(library.environments["source"].id, Some(source));
}

#[test]
fn a_clone_asks_about_anti_cheat_for_itself() {
    let root = crate::test_script::tempdir();
    let (paths, _, _) = setup(root.path(), false);
    let entry = crate::library::Entry {
        anticheat_accepted: vec!["pubg-battlegrounds".into()],
        ..crate::library::Entry::default()
    };
    crate::library::put(&paths, "source", Some(&entry)).unwrap();
    crate::library::put(&paths, "copy", Some(&entry)).unwrap();
    let review = inspect(&paths, &GlobalConfig::default(), "source", "copy", None).unwrap();
    execute_reviewed(
        &paths,
        &GlobalConfig::default(),
        &review,
        &Token::new(),
        |_| {},
    )
    .unwrap();
    let library = crate::library::load(&paths);
    assert!(library.environments["copy"].anticheat_accepted.is_empty());
    let source = &library.environments["source"];
    assert_eq!(source.anticheat_accepted, entry.anticheat_accepted);
}

#[test]
fn a_clone_starts_with_no_progress_and_no_notes() {
    let root = crate::test_script::tempdir();
    let (paths, _, _) = setup(root.path(), false);
    let entry = crate::library::Entry {
        progress: Some(crate::library::Progress::Playing),
        notes: Some(std::sync::Arc::from("the source's own")),
        ..crate::library::Entry::default()
    };
    crate::library::put(&paths, "source", Some(&entry)).unwrap();
    // And a stale entry under the clone's name, which it replaces.
    crate::library::put(&paths, "copy", Some(&entry)).unwrap();
    let review = inspect(&paths, &GlobalConfig::default(), "source", "copy", None).unwrap();
    execute_reviewed(
        &paths,
        &GlobalConfig::default(),
        &review,
        &Token::new(),
        |_| {},
    )
    .unwrap();
    let library = crate::library::load(&paths);
    let copy = &library.environments["copy"];
    assert_eq!((copy.progress, copy.notes.as_deref()), (None, None));
    assert!(copy.added.is_some());
    let source = &library.environments["source"];
    assert_eq!(source.progress, entry.progress);
    assert_eq!(source.notes, entry.notes);
}

#[test]
fn a_clone_starts_with_no_steam_number() {
    let root = crate::test_script::tempdir();
    let (paths, _, _) = setup(root.path(), false);
    let entry = crate::library::Entry {
        app_id: crate::library::AppId::parse("1145360"),
        ..crate::library::Entry::default()
    };
    crate::library::put(&paths, "source", Some(&entry)).unwrap();
    crate::library::put(&paths, "copy", Some(&entry)).unwrap();
    let global = GlobalConfig::default();
    let review = inspect(&paths, &global, "source", "copy", None).unwrap();
    execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).unwrap();
    let library = crate::library::load(&paths);
    assert_eq!(library.environments["copy"].app_id, None);
    assert_eq!(library.environments["source"].app_id, entry.app_id);
}

/// Clones a Wine environment whose config starts with `head`, which holds
/// the root keys under test. Returns the review's changed settings and the
/// copy's config text.
fn clone_with(head: &str) -> (Vec<Text>, String) {
    let root = crate::test_script::tempdir();
    let paths = paths(root.path());
    let source = root.path().join("source");
    prefix(&source, false);
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let original = format!(
        "{head}# source comment\nprefix = '{}'\nrunner = 'wine'\narch = 'win64'\n\n[targets.game]\nexe = '/bin/true' # exe comment\n",
        source.display()
    );
    fs::write(paths.environment_config("source"), &original).unwrap();
    let global = GlobalConfig::default();
    let review = inspect(&paths, &global, "source", "copy", None).unwrap();
    execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).unwrap();
    assert_eq!(
        fs::read_to_string(paths.environment_config("source")).unwrap(),
        original
    );
    let text = fs::read_to_string(paths.environment_config("copy")).unwrap();
    assert!(text.contains("# source comment"), "{text}");
    assert!(text.contains("# exe comment"), "{text}");
    (review.changed_settings, text)
}

/// The copy's tags, read the way wineo reads them.
fn tags_of(text: &str) -> Vec<String> {
    EnvironmentConfig::parse(Path::new("<test>"), text)
        .unwrap()
        .tags
}

fn game_tag_lines(changed: &[Text]) -> usize {
    changed
        .iter()
        .filter(|line| line.to_string() == "game tag added")
        .count()
}

#[test]
fn a_clone_of_an_untagged_store_game_gets_one_game_tag() {
    for head in [
        "gog_id = '1207658924'\n",
        "epic_id = 'abc'\n",
        // A Heroic sideload has no store at all.
        "heroic_id = 'side'\n",
        "heroic_id = 'side'\nstore = 'gog'\n",
        "gog_id = '1'\nheroic_id = '1'\n",
    ] {
        let (changed, text) = clone_with(head);
        assert_eq!(tags_of(&text), ["game"], "{head}: {text}");
        assert_eq!(text.matches("game\"").count(), 1, "{head}: {text}");
        assert_eq!(game_tag_lines(&changed), 1, "{head}: {changed:?}");
    }
}

#[test]
fn a_clone_that_has_the_game_tag_keeps_exactly_one() {
    for head in [
        "gog_id = '1'\ntags = ['game'] # mine\n",
        "heroic_id = 'side'\ntags = [\n  'a', # first\n  'game',\n]\n",
        // Tagged, but never a store game.
        "tags = ['game']\n",
    ] {
        let (changed, text) = clone_with(head);
        let expected = head
            .split_once("tags =")
            .map(|(_, tags)| format!("tags ={tags}"));
        assert!(text.contains(&expected.unwrap()), "{head}: {text}");
        assert_eq!(
            tags_of(&text).iter().filter(|tag| *tag == "game").count(),
            1,
            "{head}: {text}"
        );
        assert_eq!(game_tag_lines(&changed), 0, "{head}: {changed:?}");
    }
}

#[test]
fn the_game_tag_joins_the_tags_a_clone_already_has() {
    let (changed, text) = clone_with("epic_id = 'abc'\ntags = [\n  'a', # first\n  'b',\n]\n");
    assert_eq!(tags_of(&text), ["a", "b", "game"], "{text}");
    assert!(text.contains("'a', # first"), "{text}");
    assert_eq!(game_tag_lines(&changed), 1, "{changed:?}");
}

#[test]
fn a_clone_of_a_plain_windows_environment_gets_no_game_tag() {
    for head in ["", "tags = ['work']\n", "store = 'gog'\n"] {
        let (changed, text) = clone_with(head);
        assert!(!tags_of(&text).contains(&"game".to_owned()), "{text}");
        assert_eq!(game_tag_lines(&changed), 0, "{changed:?}");
    }
}

/// Clones a native environment whose config starts with `head`.
fn clone_native_with(head: &str) -> (Vec<Text>, String) {
    let root = crate::test_script::tempdir();
    let paths = paths(root.path());
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let original = format!(
        "kind = 'native'\n{head}# source comment\n\n[targets.game]\nexe = '/bin/true' # exe comment\ndesktop = true\n"
    );
    fs::write(paths.environment_config("source"), &original).unwrap();
    let review = inspect_native(&paths, "source", "copy").unwrap();
    execute_native(&paths, &review, |_| {}).unwrap();
    let text = fs::read_to_string(paths.environment_config("copy")).unwrap();
    assert!(text.contains("# source comment"), "{text}");
    assert!(text.contains("# exe comment"), "{text}");
    (review.changed_settings, text)
}

#[test]
fn a_native_clone_of_an_untagged_game_gets_one_game_tag() {
    for head in ["gog_id = '1207658924'\n", "heroic_id = 'side'\n"] {
        let (changed, text) = clone_native_with(head);
        assert_eq!(tags_of(&text), ["game"], "{head}: {text}");
        assert_eq!(game_tag_lines(&changed), 1, "{head}: {changed:?}");
    }
}

#[test]
fn a_native_clone_that_still_counts_or_has_the_tag_is_left_alone() {
    let emulation = "[emulation]\nemulator = 'dolphin'\nrom = '~/roms/prime.rvz'\n";
    for head in [
        // The copy keeps its emulation, so it still counts.
        &format!("gog_id = '1'\n{emulation}"),
        "gog_id = '1'\ntags = ['game']\n",
        // Not a game.
        "",
    ] {
        let (changed, text) = clone_native_with(head);
        assert_eq!(
            tags_of(&text).iter().filter(|tag| *tag == "game").count(),
            usize::from(head.contains("tags")),
            "{head}: {text}"
        );
        assert_eq!(game_tag_lines(&changed), 0, "{head}: {changed:?}");
    }
}

#[test]
fn a_clone_fills_an_empty_tags_list_with_just_the_game_tag() {
    let (changed, text) = clone_with("tags = []\ngog_id = '1'\n");
    assert!(text.contains("tags = [\"game\"]\n"), "{text}");
    assert_eq!(tags_of(&text), ["game"], "{text}");
    assert_eq!(game_tag_lines(&changed), 1, "{changed:?}");
}

#[test]
fn a_copys_review_names_each_setting_it_changes() {
    const EPIC: &str = "epic_id removed (the copy starts the game without Epic's login, so only a game that runs offline works from it)";
    let lines = |changed: &[Text]| changed.iter().map(Text::to_string).collect::<Vec<_>>();
    let (changed, _) = clone_with("gog_id = '1'\nheroic_id = '1'\n");
    assert_eq!(
        lines(&changed),
        [
            "prefix",
            "heroic_id removed",
            "gog_id removed",
            "game tag added"
        ]
    );
    let (changed, _) = clone_with("epic_id = 'abc'\n");
    assert_eq!(lines(&changed), ["prefix", EPIC, "game tag added"]);
    let (changed, _) = clone_native_with("gog_id = '1'\nheroic_id = '1'\n");
    assert_eq!(
        lines(&changed),
        [
            "heroic_id removed",
            "gog_id removed",
            "targets.game.desktop disabled",
            "game tag added",
        ]
    );
    const OWN: &str = "core-clone-desktop-disabled = { $setting } IS OFF";
    assert_eq!(
        crate::text::said_in(OWN, changed[2].clone()),
        "targets.game.desktop IS OFF"
    );
}

/// The ones no test can bring about without breaking a lock or a write.
#[test]
fn a_copy_without_an_environment_says_where_it_is_in_every_failure() {
    let (prefix, art, config) = (Path::new("/p"), Path::new("/a"), Path::new("/c"));
    let error = "why";
    for (text, english) in [
        (
            text!("core-clone-left-by-art", error, prefix),
            "why; copied prefix remains at /p; move it aside and retry clone, or register it manually",
        ),
        (
            text!(
                "core-clone-left-lock",
                left = "prefix",
                prefix,
                art,
                config,
                error
            ),
            "copied prefix remains at /p; move it aside and retry clone, or register it manually; registration could not lock /c: why",
        ),
        (
            text!(
                "core-clone-left-lock",
                left = "both",
                prefix,
                art,
                config,
                error
            ),
            "copied prefix remains at /p and its art at /a; move them aside and retry clone, or register it manually; registration could not lock /c: why",
        ),
        (
            text!(
                "core-clone-left-unregistered",
                left = "prefix",
                prefix,
                art,
                error
            ),
            "copied prefix remains at /p; move it aside and retry clone, or register it manually; registration failed: why",
        ),
        (
            text!(
                "core-clone-left-unregistered",
                left = "both",
                prefix,
                art,
                error
            ),
            "copied prefix remains at /p and its art at /a; move them aside and retry clone, or register it manually; registration failed: why",
        ),
        (
            text!("core-clone-unfinished", prefix, config, error),
            "prefix /p and config /c are ready, but registration could not finish: why",
        ),
        (
            text!("core-clone-left-art", error, art),
            "why; its art was copied to /a, move it aside and retry clone",
        ),
    ] {
        assert_eq!(text.to_string(), english);
    }
}

#[test]
fn what_stops_a_clone_is_worded_whole() {
    const OWN: &str = "
core-list-comma = { \" + \" }
core-clone-name-invalid = NO { $name }
core-clone-environments-unreadable = UNREAD { $names }
core-clone-left-config = { $left ->
    [both] { $prefix } AND { $art }
   *[prefix] ONLY { $prefix }
  }, { $config } CAME FIRST
";
    let said = |error: anyhow::Error| crate::text::said_in(OWN, Message::of(&error));
    let root = crate::test_script::tempdir();
    let (paths, source, _) = setup(root.path(), false);
    let global = GlobalConfig::default();
    assert_eq!(
        said(inspect(&paths, &global, "source", "a b", None).unwrap_err()),
        "NO a b"
    );

    fs::create_dir_all(paths.art_dir("source")).unwrap();
    fs::write(paths.art_dir("source").join("hero.png"), "art").unwrap();
    let destination = root.path().join("copy");
    let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
    let config = paths.environment_config("copy");
    let error = execute_reviewed(&paths, &global, &review, &Token::new(), |event| {
        if matches!(event, ImportProgress::Finished { .. }) {
            fs::write(&config, "occupied").unwrap();
        }
    })
    .unwrap_err();
    assert_eq!(
        said(error),
        format!(
            "{} AND {}, {} CAME FIRST",
            review.destination.display(),
            paths.art_dir("copy").display(),
            config.display()
        )
    );

    for name in ["abe", "zed"] {
        fs::write(paths.environment_config(name), "runner = [\n").unwrap();
    }
    fs::remove_file(&config).unwrap();
    assert_eq!(
        said(shared_names(&paths, "game", [&source, &source]).unwrap_err()),
        "UNREAD abe + zed"
    );
}

/// A folder where the lock's file goes keeps the build from being locked.
#[test]
fn a_clone_that_cant_lock_its_build_says_what_it_left() {
    for art in [false, true] {
        let root = crate::test_script::tempdir();
        let (paths, _, text) = setup(root.path(), false);
        fs::write(
            paths.environment_config("source"),
            text.replace("runner = 'wine'", "runner = 'gone'"),
        )
        .unwrap();
        if art {
            fs::create_dir_all(paths.art_dir("source")).unwrap();
            fs::write(paths.art_dir("source").join("hero.png"), "art").unwrap();
        }
        let lock = build_lock::Lock::new(&paths, build_lock::Kind::Runner, "gone");
        let lock = serde_json::to_value(&lock).unwrap();
        let lock = Path::new(lock["path"].as_str().unwrap());
        fs::create_dir_all(lock).unwrap();
        let global = GlobalConfig::default();
        let destination = root.path().join("copy");
        let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
        let error = execute_reviewed(&paths, &global, &review, &Token::new(), |_| {}).unwrap_err();
        assert!(review.destination.join("system.reg").exists());
        assert!(!paths.environment_config("copy").exists());
        let prefix = review.destination.display();
        let left = if art {
            let art = paths.art_dir("copy");
            assert!(art.join("hero.png").exists());
            format!("{prefix} and its art at {}; move them", art.display())
        } else {
            format!("{prefix}; move it")
        };
        assert_eq!(
            Message::top(&error).to_string(),
            format!(
                "copied prefix remains at {left} aside and retry clone, or register it manually; registration failed: failed to open {}: Is a directory (os error 21)",
                lock.display()
            )
        );
    }
}

#[test]
fn a_native_clone_that_cant_lock_its_config_says_what_it_left() {
    for art in [false, true] {
        let root = crate::test_script::tempdir();
        let paths = paths(root.path());
        fs::create_dir_all(paths.environments_dir()).unwrap();
        fs::write(
            paths.environment_config("source"),
            "kind = 'native'\n[targets.app]\nexe = '/opt/app'\n",
        )
        .unwrap();
        if art {
            fs::create_dir_all(paths.art_dir("source")).unwrap();
            fs::write(paths.art_dir("source").join("hero.png"), "art").unwrap();
        }
        let review = inspect_native(&paths, "source", "copy").unwrap();
        let config = paths.environment_config("copy");
        drop(Locks::new(&paths).config(&config).unwrap());
        let lock = fs::read_dir(paths.build_locks_dir())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("config-")
            })
            .unwrap();
        fs::remove_file(&lock).unwrap();
        fs::create_dir(&lock).unwrap();
        let error = execute_native(&paths, &review, |_| {}).unwrap_err();
        assert!(!config.exists());
        let said = Message::top(&error).to_string();
        if art {
            let art = paths.art_dir("copy");
            assert!(art.join("hero.png").exists());
            assert_eq!(
                said,
                format!(
                    "failed to open {}: Is a directory (os error 21); its art was copied to {}, move it aside and retry clone",
                    lock.display(),
                    art.display()
                )
            );
        } else {
            assert_eq!(said, format!("failed to open {}", lock.display()));
            assert!(error.is::<crate::Error>());
        }
    }
}

mod english_text;
