//! What validate finds and offers, put together again in another language
//! with what it holds, and the English of the forms no other test shows.

use super::*;
use crate::epic::game::{Installed, Record};
use crate::text::said_in;
use crate::trash::Unreadable;

/// Every problem `f` has, worded by `catalog`.
fn said(f: &Fixture, catalog: &'static str) -> Vec<String> {
    f.check()
        .problems
        .into_iter()
        .map(|problem| said_in(catalog, problem.message))
        .collect()
}

#[test]
fn every_fix_is_worded_with_what_it_changes() {
    const OWN: &str = r#"
core-validate-fix-download = GET { $component } { $version }
core-validate-fix-download-latest = GET { $component }
core-validate-fix-winetricks = VERBS { $environment }
core-validate-fix-lost-run = RUN { $environment }
core-validate-fix-installer = INSTALLER { $environment }
core-validate-fix-state = STATE { $environment }
core-validate-fix-desktop = ENTRY { $environment }
core-validate-fix-desktop-target = ENTRY { $environment }/{ $target }
core-validate-fix-rewrite = REWRITE { $environment }
core-validate-fix-art-record = ART { $kind } { $environment }
core-validate-fix-art-record-target = ART { $kind } { $environment }/{ $target }
core-validate-fix-art-target = ART { $environment }/{ $target }
core-validate-fix-stats = STATS { $environment }
core-validate-fix-recover-trash = RECOVER { $id }
core-validate-fix-delete-trash = DELETE { $id }
core-validate-fix-snapshot = SNAPSHOT { $environment }
core-validate-fix-forget-gog = FORGET { $folder }
core-validate-fix-release-gog = RELEASE { $folder } FROM { $owner }
core-validate-fix-gog-files = GOG FILES { $path }
core-validate-fix-rename-global = GLOBAL
core-validate-fix-rename-environment = CONFIG { $name }
core-validate-fix-rename-template = TEMPLATE { $name }
core-validate-fix-rename-art = ART CONFIG { $name }
core-validate-fix-repair-library = REPAIR
core-validate-fix-stray-library = STRAYS
"#;
    let game = || "game".to_owned();
    let entry = |target: &str| {
        Fix::RemoveDesktopEntry(Entry {
            environment: game(),
            target: target.to_owned(),
            name: "Game".to_owned(),
            path: "/a/x.desktop".into(),
        })
    };
    let art = |target: Option<&str>| Fix::DropArtRecord {
        environment: game(),
        target: target.map(str::to_owned),
        kind: ArtKind::Hero,
    };
    for (fix, expected) in [
        (
            Fix::Download {
                component: Component::Dxvk,
                version: Some("2.7".to_owned()),
            },
            "GET DXVK 2.7",
        ),
        (
            Fix::Download {
                component: Component::Vkd3d,
                version: None,
            },
            "GET vkd3d-proton",
        ),
        (
            Fix::InstallWinetricks {
                environment: game(),
            },
            "VERBS game",
        ),
        (
            Fix::CleanUpLostRun {
                environment: game(),
            },
            "RUN game",
        ),
        (
            Fix::CleanUpInstaller {
                environment: game(),
            },
            "INSTALLER game",
        ),
        (
            Fix::RemoveStateDir {
                environment: game(),
            },
            "STATE game",
        ),
        (entry("game"), "ENTRY game"),
        (entry("alt"), "ENTRY game/alt"),
        (
            Fix::RewriteDesktop {
                environment: game(),
            },
            "REWRITE game",
        ),
        (art(None), "ART hero game"),
        (art(Some("alt")), "ART hero game/alt"),
        (
            Fix::DropArtTarget {
                environment: game(),
                target: "alt".to_owned(),
            },
            "ART game/alt",
        ),
        (
            Fix::RemoveStatsLog {
                environment: game(),
            },
            "STATS game",
        ),
        (
            Fix::RecoverTrash {
                id: "ID".to_owned(),
            },
            "RECOVER ID",
        ),
        (
            Fix::DeleteTrashEntry {
                id: "ID".to_owned(),
            },
            "DELETE ID",
        ),
        (
            Fix::RecoverSnapshot {
                environment: game(),
            },
            "SNAPSHOT game",
        ),
        (
            Fix::ForgetGogFolder {
                folder: "/g".into(),
            },
            "FORGET /g",
        ),
        (
            Fix::ReleaseGogFolder {
                folder: "/g".into(),
                owner: game(),
            },
            "RELEASE /g FROM game",
        ),
        (
            Fix::RemoveGogFiles {
                key: "K".to_owned(),
                path: "/k".into(),
            },
            "GOG FILES /k",
        ),
        (
            Fix::RenameDeprecatedKeys(deprecated::Config::Global),
            "GLOBAL",
        ),
        (
            Fix::RenameDeprecatedKeys(deprecated::Config::Environment(game())),
            "CONFIG game",
        ),
        (
            Fix::RenameDeprecatedKeys(deprecated::Config::Template(game())),
            "TEMPLATE game",
        ),
        (
            Fix::RenameDeprecatedKeys(deprecated::Config::Art(game())),
            "ART CONFIG game",
        ),
        (Fix::RepairLibrary, "REPAIR"),
        (Fix::RemoveStrayLibraryEntries, "STRAYS"),
    ] {
        assert_eq!(said_in(OWN, fix.label()), expected);
    }
}

#[test]
fn every_kind_of_art_record_is_named() {
    for kind in ArtKind::ALL {
        let fix = |target: Option<&str>| Fix::DropArtRecord {
            environment: "game".to_owned(),
            target: target.map(str::to_owned),
            kind,
        };
        let english = format!("Drop game's missing {kind} record");
        assert_eq!(fix(None).label().to_string(), english);
        assert_eq!(
            fix(Some("alt")).label().to_string(),
            format!("{english} for alt")
        );
    }
}

#[test]
fn every_feature_a_mac_lacks_is_named() {
    const OWN: &str =
        "core-validate-not-on-macos = { $feature }: { $refusal }\ncore-error-not-on-macos = NO\n";
    // In `Feature::ALL`'s order.
    const NAMES: [&str; Feature::ALL.len()] = [
        "Wine and Proton runners",
        "runner downloads",
        "DXVK and vkd3d-proton",
        "winetricks",
        "gamemode",
        "gamescope",
        "mangohud",
        "wayland",
        "desktop entries",
        "external_runners",
        "snapshots",
        "Steam",
        "GOG",
        "Epic",
        "Heroic import",
        "emulators",
    ];
    let mut keys = BTreeSet::new();
    for (feature, name) in Feature::ALL.into_iter().zip(NAMES) {
        assert_eq!(
            not_on_macos(feature).to_string(),
            format!("{name}: Not available on macOS.")
        );
        let said = said_in(OWN, not_on_macos(feature));
        assert!(said.ends_with(": NO"), "{said}");
        assert!(keys.insert(said));
    }
}

#[test]
fn a_trash_entry_is_worded_with_what_it_blocks_and_what_to_do() {
    const OWN: &str = r#"
core-validate-trash-unreadable = { $id } BAD ({ $reason }) STOPS { $name }
core-validate-trash-unreadable-all = { $id } BAD ({ $reason }) STOPS ALL
core-validate-trash-kept = { $id } BAD ({ $reason }) STOPS { $name }: { $why } AT { $path }
core-validate-trash-kept-all = { $id } BAD ({ $reason }) STOPS ALL: { $why } AT { $path }
core-trash-not-folder = NO FOLDER
core-trash-keep-unowned = WHOSE
core-validate-trash-interrupted = { $id } { $phase }
"#;
    let entry = |blocks: Option<&str>, deletable: bool| Unreadable {
        id: "ID".to_owned(),
        dir: "/t/ID".into(),
        blocks: blocks.map(str::to_owned),
        reason: text!("core-trash-not-folder").into(),
        deletable: if deletable {
            Ok(())
        } else {
            Err(text!("core-trash-keep-unowned").into())
        },
    };
    for (entry, own, english) in [
        (
            entry(Some("game"), true),
            "ID BAD (NO FOLDER) STOPS game",
            "trash entry ID is unreadable (it isn't a folder) and blocks game; delete it with `wineo prune ID`",
        ),
        (
            entry(None, true),
            "ID BAD (NO FOLDER) STOPS ALL",
            "trash entry ID is unreadable (it isn't a folder) and blocks every environment; delete it with `wineo prune ID`",
        ),
        (
            entry(Some("game"), false),
            "ID BAD (NO FOLDER) STOPS game: WHOSE AT /t/ID",
            "trash entry ID is unreadable (it isn't a folder) and blocks game; wineo can't tell which environment it belongs to, so inspect /t/ID and remove it by hand",
        ),
        (
            entry(None, false),
            "ID BAD (NO FOLDER) STOPS ALL: WHOSE AT /t/ID",
            "trash entry ID is unreadable (it isn't a folder) and blocks every environment; wineo can't tell which environment it belongs to, so inspect /t/ID and remove it by hand",
        ),
    ] {
        let text = trash_unreadable(&entry);
        assert_eq!(text.to_string(), english);
        assert_eq!(said_in(OWN, text), own);
    }
    for (phase, own, work) in [
        (Phase::Removing, "ID removing", "removing"),
        (Phase::Trashed, "ID trashed", "work on"),
        (Phase::Restoring, "ID restoring", "restoring"),
        (Phase::Pruning, "ID pruning", "pruning"),
    ] {
        let text = trash_interrupted("ID", phase);
        assert_eq!(
            text.to_string(),
            format!("{work} trash entry ID was interrupted; recover with `wineo validate --fix`")
        );
        assert_eq!(said_in(OWN, text), own);
    }
}

#[test]
fn a_game_legendary_disagrees_on_is_worded_with_both_sides() {
    const OWN: &str = r#"
core-validate-epic-not-installed = { $name } NOT IN
core-validate-epic-not-installed-ownerless = APP { $app } NOT IN
core-validate-epic-elsewhere = { $name } AT { $folder } OR { $path }
core-validate-epic-elsewhere-ownerless = APP { $app } AT { $folder } OR { $path }
core-validate-epic-version = { $name } IS { $recorded } OR { $version }
core-validate-epic-version-ownerless = APP { $app } IS { $recorded } OR { $version }
core-validate-epic-unrecorded = { $name } IS { $version }
core-validate-epic-unrecorded-ownerless = APP { $app } IS { $version }
core-validate-epic-unversioned = { $name } WAS { $recorded }
core-validate-epic-unversioned-ownerless = APP { $app } WAS { $recorded }
"#;
    let record = |version: Option<&str>| Record {
        installed_version: version.map(str::to_owned),
        ..Record::new("App", "/g/a".into())
    };
    let entry = |path: Option<&str>, version: Option<&str>| {
        Some(Installed {
            install_path: path.map(Into::into),
            version: version.map(str::to_owned),
            needs_verification: false,
        })
    };
    let same = [
        (record(Some("1")), entry(Some("/g/a"), Some("1"))),
        (record(None), entry(None, None)),
    ];
    for (record, entry) in &same {
        assert_eq!(
            epic_disagreement(record, Some("fowl"), entry.as_ref()),
            None
        );
    }
    for (record, entry, own, english) in [
        (
            record(Some("1")),
            None,
            " NOT IN",
            " isn't in Legendary's record of installed games.",
        ),
        // Another folder says more than another version.
        (
            record(Some("1")),
            entry(Some("/g/b"), Some("2")),
            " AT /g/a OR /g/b",
            " is in /g/a, but Legendary has it in /g/b.",
        ),
        (
            record(Some("1")),
            entry(Some("/g/a"), Some("2")),
            " IS 1 OR 2",
            " is version 1, but Legendary has 2.",
        ),
        (
            record(None),
            entry(None, Some("2")),
            " IS 2",
            " has no version recorded, but Legendary has 2.",
        ),
        (
            record(Some("1")),
            entry(None, None),
            " WAS 1",
            " is version 1, but Legendary has no version for it.",
        ),
    ] {
        let text = epic_disagreement(&record, Some("fowl"), entry.as_ref()).unwrap();
        assert_eq!(
            text.to_string(),
            format!("fowl's Epic game{english} Repair it with wineo update fowl --repair.")
        );
        assert_eq!(said_in(OWN, text), format!("fowl{own}"));
        let text = epic_disagreement(&record, None, entry.as_ref()).unwrap();
        assert_eq!(
            text.to_string(),
            format!("Epic game App{english} Forget it with wineo import epic --forget App.")
        );
        assert_eq!(said_in(OWN, text), format!("APP App{own}"));
    }
}

#[test]
fn a_problem_is_worded_with_the_error_it_holds() {
    const OWN: &str = r#"
core-validate-target-failed = { $target }: { $error }
core-validate-exe-missing = { $target } HAS NO { $exe }
core-validate-cwd-missing = { $target } ISN'T IN { $path }
core-validate-target-ambiguous = WHICH
core-validate-theme = THEME { $path }: { $error }
core-validate-template = TEMPLATE { $name }: { $error }
core-validate-runner-download = { $error }, GET ONE
core-validate-deprecated = { $path } { $old } SINCE { $since }: { $new }
core-validate-stray-state = STATE { $dir }
core-validate-stray-art = ART { $dir }
core-validate-stray-stats = STATS { $file }
core-validate-library-stray = STRAY { $name }
core-validate-library-stray-notes = NOTES OF { $name }
core-app-theme-version = VERSION { $version }
core-error-runner-unknown = NO RUNNER { $name } IN { $installed }
core-error-exe-not-executable = CAN'T RUN { $path }
core-list-comma = { "/" }
"#;
    let f = Fixture::new();
    let plain = f.root.join("plain");
    fs::write(&plain, "").unwrap();
    f.native(
        "tool",
        &format!(
            "[targets.one]\nexe = '{}'\n[targets.two]\nexe = '{}'\ncwd = '/no/where'\n",
            plain.display(),
            plain.display()
        ),
    );
    f.template("base", "runner = 'gone'\n");
    fs::create_dir_all(f.paths.themes_dir()).unwrap();
    fs::write(
        f.paths.themes_dir().join("odd.toml"),
        "schema_version = 0\n",
    )
    .unwrap();
    write_library(
        &f,
        "schema_version = 1\n[environments.old]\nfavorite = true\n[environments.noted]\nnotes = 'x'\n",
    );
    fs::create_dir_all(f.paths.runtime_dir("old")).unwrap();
    fs::create_dir_all(f.paths.art_dir("old")).unwrap();
    let stats = f.paths.stats_log("old");
    fs::create_dir_all(stats.parent().unwrap()).unwrap();
    fs::write(stats, "").unwrap();

    let said = said(&f, OWN);
    for expected in [
        "one: CAN'T RUN ~/plain",
        "two: CAN'T RUN ~/plain",
        "two ISN'T IN /no/where",
        "WHICH",
        "TEMPLATE base: NO RUNNER gone IN fake",
        "STRAY old",
        "NOTES OF noted",
    ] {
        assert!(said.iter().any(|line| line == expected), "{said:#?}");
    }
    for start in ["THEME ~/", "STATE ~/", "ART ~/", "STATS ~/"] {
        assert!(said.iter().any(|line| line.starts_with(start)), "{said:#?}");
    }
    assert!(
        said.iter()
            .any(|line| line.starts_with("THEME ") && line.ends_with("odd.toml: VERSION 0")),
        "{said:#?}"
    );
}

#[test]
fn a_missing_runner_says_where_to_get_one_only_where_it_can() {
    const OWN: &str = r#"
core-validate-runner-download = { $error }, GET ONE
core-error-runner-unknown = NO { $name }
"#;
    if !Capabilities::current().has(Feature::RunnerDownloads) {
        return;
    }
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    f.write_config(
        "game",
        &format!(
            "prefix = '{}'\nrunner = 'gone'\narch = 'win64'\n",
            f.prefix_dir("game").display()
        ),
    );
    let problem = f.only(Code::RunnerMissing);
    assert_eq!(
        problem.message.to_string(),
        "runner `gone` is not installed, installed runners are: fake\nGet one with: wineo runners download"
    );
    assert_eq!(said_in(OWN, problem.message), "NO gone, GET ONE");
}

#[test]
fn a_fix_that_failed_is_worded_with_why() {
    const OWN: &str = r#"
core-files-remove = REMOVE { $path }
core-validate-alone-snapshot = ALONE SNAPSHOT
core-validate-alone-trash = ALONE TRASH
"#;
    let f = Fixture::new();
    let failed = |fix: Fix| {
        let error = apply(&f.paths, &fix, no_download).unwrap_err();
        said_in(OWN, Message::of(&error))
    };
    assert_eq!(
        failed(Fix::RecoverSnapshot {
            environment: "game".to_owned()
        }),
        "ALONE SNAPSHOT"
    );
    assert_eq!(
        failed(Fix::DeleteTrashEntry {
            id: "ID".to_owned()
        }),
        "ALONE TRASH"
    );
    // A folder where the log should be, which can't be removed as a file.
    let log = f.paths.stats_log("old");
    fs::create_dir_all(&log).unwrap();
    let error = failed(Fix::RemoveStatsLog {
        environment: "old".to_owned(),
    });
    assert!(
        error.starts_with(&format!("REMOVE {}: ", log.display())),
        "{error}"
    );
}

#[test]
fn a_repairs_note_is_worded_and_keeps_its_english() {
    const OWN: &str = r#"
core-library-repair = { $sentences }|{ $backup }
core-library-repair-one = ONE
core-library-repair-incomplete = NOT ALL
core-list-sentences = { "/" }
"#;
    let f = Fixture::new();
    write_library(&f, "[environments.game]\nfavorite = true\nfavorite true\n");
    let notes = apply(&f.paths, &Fix::RepairLibrary, no_download).unwrap();
    let [note] = notes.as_slice() else {
        panic!("{notes:?}");
    };
    let message = note.message();
    assert_eq!(message.to_string(), note.to_string());
    assert!(
        said_in(OWN, message).starts_with("ONE/NOT ALL|library.toml.broken-"),
        "{note}"
    );
}

#[test]
fn a_pending_trash_entry_says_whether_only_the_end_is_left() {
    for (point, finishing) in [
        ("marker.after_publish", ""),
        ("marker.after_finish", " (finalizing)"),
    ] {
        let f = Fixture::new();
        f.native("game", "");
        trash::set_trash_failpoint(Some(point));
        trash::remove(&f.paths, "game", false).unwrap_err();
        let entries = trash::pending_entries(&f.paths).unwrap();
        let [entry] = entries.as_slice() else {
            panic!("{point}: {entries:?}");
        };
        let id = &entry.id;
        assert_eq!(
            f.only(Code::TrashInterrupted).message,
            format!("trash entry {id} has pending recovery{finishing}; run `wineo validate --fix`"),
            "{point}"
        );
    }
}

#[test]
fn a_list_of_what_is_missing_picks_its_plural() {
    const OWN: &str = r#"
core-validate-winetricks-missing = { $count ->
    [one] A VERB { $verbs }
   *[other] VERBS { $verbs }
}
core-validate-desktop-outdated = { $count ->
    [one] AN ENTRY { $targets }
   *[other] ENTRIES { $targets }
}
core-list-comma = { "/" }
"#;
    let f = Fixture::new();
    f.wine("game", "winetricks = ['gdiplus', 'corefonts']\n");
    // A machine without winetricks also hears that it's missing.
    let verbs = || {
        let mut lines = said(&f, OWN);
        lines.retain(|line| line.contains("VERB"));
        lines
    };
    assert_eq!(verbs(), ["VERBS gdiplus/corefonts"]);
    fs::write(f.prefix_dir("game").join("winetricks.log"), "gdiplus\n").unwrap();
    assert_eq!(verbs(), ["A VERB corefonts"]);

    // No entries are found off Linux, whatever the capability list says.
    if !cfg!(target_os = "linux") || !Capabilities::current().has(Feature::DesktopEntries) {
        return;
    }
    let tool = f.root.join("tool");
    executable(&tool, "#!/bin/sh\n");
    let exe = tool.display();
    let one = format!("[targets.one]\nexe = '{exe}'\ndesktop = true\ndefault = true\n");
    fs::remove_dir_all(f.prefix_dir("game")).unwrap();
    f.native("game", &one);
    assert_eq!(said(&f, OWN), ["AN ENTRY one"]);
    f.native(
        "game",
        &format!("{one}[targets.two]\nexe = '{exe}'\ndesktop = true\n"),
    );
    assert_eq!(said(&f, OWN), ["ENTRIES one/two"]);
}
