//! Warnings, notes, and reports core builds in more than one form.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::each;
use crate::error::Error;
use crate::library::{Entry, Progress};
use crate::library::{RepairReport, ViewRecovery};
use crate::library_lifecycle::{cause, fresh_warning, replaced_notes_warning, restore_warning};
use crate::paths::Paths;
use crate::text::Text;

fn unreadable(source: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
    Error::LibraryUnreadable {
        newer_version: false,
        source: source.into(),
    }
}

fn denied(context: &str) -> Error {
    Error::Io {
        context: Text::plain(context),
        source: io::Error::from_raw_os_error(13),
    }
}

/// `paths` with its notes folder a plain file, so no notes can be saved, and
/// a way to write that folder as `/NOTES`.
fn no_notes_folder(root: &Path) -> (Paths, impl Fn(String) -> String) {
    let paths = super::paths_at(root);
    let notes = paths.restore_notes_dir();
    std::fs::create_dir_all(notes.parent().unwrap()).unwrap();
    std::fs::write(&notes, "").unwrap();
    (paths, move |text: String| {
        text.replace(notes.to_str().unwrap(), "/NOTES")
    })
}

#[test]
fn a_library_cause_drops_the_refusals_own_sentence_and_its_full_stop() {
    let newer = Error::LibraryUnreadable {
        newer_version: true,
        source: "schema_version 9".into(),
    };
    for (error, expected) in [
        (unreadable("expected `=`"), "it can't be read: expected `=`"),
        (
            unreadable(denied("failed to read /c/library.toml")),
            "it can't be read: failed to read /c/library.toml: Permission denied (os error 13)",
        ),
        (
            newer,
            "library.toml was written by a newer wineo; update wineo to use it",
        ),
        (
            denied("failed to write /c/library.toml"),
            "failed to write /c/library.toml: Permission denied (os error 13)",
        ),
        // Every full stop and blank at the end goes, not only one.
        (
            Error::Keyring(Text::plain("why... \n")),
            "the keyring failed: why",
        ),
    ] {
        assert_eq!(cause(&error).to_string(), expected);
    }
}

#[test]
fn a_restore_warning_lists_what_was_lost() {
    let root = tempfile::tempdir().unwrap();
    let paths = super::paths_at(root.path());
    let error = unreadable("why.");
    let warning = |entry: &Entry| restore_warning(&paths, "game", "ID", entry, &error).to_string();
    assert_eq!(
        warning(&Entry::default()),
        "Can't restore game in library.toml: it can't be read: why."
    );
    assert_eq!(
        warning(&Entry {
            hidden: true,
            ..Entry::default()
        }),
        "Can't restore game in library.toml: it can't be read: why. Values not restored: hidden."
    );
    for (progress, word) in [
        (Progress::Playing, "playing"),
        (Progress::OnHold, "on-hold"),
        (Progress::PlanToPlay, "plan-to-play"),
        (Progress::Beaten, "beaten"),
        (Progress::Completed, "completed"),
        (Progress::Abandoned, "abandoned"),
    ] {
        assert_eq!(
            warning(&Entry {
                favorite: true,
                progress: Some(progress),
                ..Entry::default()
            }),
            format!(
                "Can't restore game in library.toml: it can't be read: why. Values not restored: favorite, progress {word}."
            )
        );
    }
    let full = Entry {
        favorite: true,
        hidden: true,
        added: Some("2026-10-07T23:30:00Z".parse().unwrap()),
        progress: Some(Progress::OnHold),
        notes: Some(Arc::from("a\nb")),
        ..Entry::default()
    };
    let notes = paths.restore_notes_dir();
    let shown = |text: String| text.replace(notes.to_str().unwrap(), "/NOTES");
    assert_eq!(
        shown(warning(&full)),
        "Can't restore game in library.toml: it can't be read: why. Values not restored: favorite, hidden, added 2026-10-07, progress on-hold, notes. The notes are saved in /NOTES/game-ID.txt."
    );
    // The first file stays, so the next one is numbered.
    assert_eq!(
        shown(warning(&full)),
        "Can't restore game in library.toml: it can't be read: why. Values not restored: favorite, hidden, added 2026-10-07, progress on-hold, notes. The notes are saved in /NOTES/game-ID-2.txt."
    );
}

#[test]
fn a_restore_warning_carries_notes_no_file_could_hold() {
    let root = tempfile::tempdir().unwrap();
    let (paths, shown) = no_notes_folder(root.path());
    let warning = |notes: &str| {
        let entry = Entry {
            notes: Some(Arc::from(notes)),
            ..Entry::default()
        };
        shown(restore_warning(&paths, "game", "ID", &entry, &unreadable("why")).to_string())
    };
    // Blank lines, braces, and blanks at either end stay as they are.
    assert_eq!(
        warning("  first {line}\n\nlast `line` \n"),
        "Can't restore game in library.toml: it can't be read: why. Values not restored: notes. The notes couldn't be saved to a file either: failed to create /NOTES: File exists (os error 17). Here they are:\n  first {line}\n\nlast `line` \n"
    );
    let long = "ab\n".repeat(200);
    let cut = format!("{}ab", "ab\n".repeat(166));
    assert_eq!(cut.chars().count(), 500);
    assert_eq!(
        warning(&long),
        [
            "Can't restore game in library.toml: it can't be read: why. Values not restored: notes. The notes couldn't be saved to a file either: failed to create /NOTES: File exists (os error 17). They begin, cut to 500 characters:\n",
            &cut
        ]
        .concat()
    );
}

#[test]
fn a_replaced_entrys_notes_are_named_or_carried() {
    let saved = Ok(PathBuf::from("/notes/game-T.txt"));
    assert_eq!(
        replaced_notes_warning("game", "a\nb", &saved).to_string(),
        "The name game had notes from an environment that's gone. They're saved in /notes/game-T.txt."
    );
    let failed = Err(denied("failed to create /notes"));
    assert_eq!(
        replaced_notes_warning("game", "a\nb", &failed).to_string(),
        "The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /notes: Permission denied (os error 13). Here they are:\na\nb"
    );
    assert_eq!(
        replaced_notes_warning("game", &"x".repeat(501), &failed).to_string(),
        [
            "The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /notes: Permission denied (os error 13). They begin, cut to 500 characters:\n",
            &"x".repeat(500)
        ]
        .concat()
    );
}

/// Only the full stops at its very end go, unlike the cause's.
#[test]
fn why_notes_couldnt_be_saved_keeps_its_whitespace() {
    for (why, shown) in [
        ("why..", "why"),
        ("why. \n", "why. \n"),
        ("why \n..", "why \n"),
    ] {
        let failed = Err(Error::Io {
            context: Text::plain("failed to create /notes"),
            source: io::Error::other(why),
        });
        assert_eq!(
            replaced_notes_warning("game", "a", &failed).to_string(),
            format!(
                "The name game had notes from an environment that's gone. They couldn't be saved to a file: failed to create /notes: {shown}. Here they are:\na"
            )
        );
    }
}

#[test]
fn a_new_environment_in_a_broken_library_may_show_old_values() {
    let root = tempfile::tempdir().unwrap();
    let paths = super::paths_at(root.path());
    let file = paths.library_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "[broken\n").unwrap();
    let mut warnings = Vec::new();
    assert!(fresh_warning(&paths, "game", |warning| warnings.push(warning.to_string())).is_none());
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0].replace(file.to_str().unwrap(), "/LIBRARY"),
        "Can't update library.toml: it can't be read: invalid config /LIBRARY: TOML parse error at line 1, column 8\n  |\n1 | [broken\n  |        ^\nunclosed table, expected `]`. game may show an old star, hidden flag, progress, notes, or Steam number once it can be read."
    );
}

#[test]
fn an_unreadable_library_says_so_in_three_ways() {
    use crate::library::{Problem, unreadable_message};
    let problem = |newer_version, line| Problem {
        reason: Text::plain("\n  why \n"),
        line,
        newer_version,
    };
    each([
        (
            problem(false, Some(1000)).message(),
            "library.toml can't be read (line 1000: why)",
        ),
        (
            problem(false, None).message(),
            "library.toml can't be read (why)",
        ),
        (problem(true, None).message(), "\n  why \n"),
        (
            unreadable_message(Some(1), "why"),
            "library.toml can't be read (line 1: why)",
        ),
    ]);
}

fn report(entries: usize, full: usize, partly: usize) -> RepairReport {
    RepairReport {
        entries,
        full,
        partly,
        view: ViewRecovery::Absent,
        appearance: ViewRecovery::Absent,
        desktop: ViewRecovery::Absent,
        details: ViewRecovery::Absent,
        list: ViewRecovery::Absent,
        input: ViewRecovery::Absent,
        presets: ViewRecovery::Absent,
        steam: ViewRecovery::Absent,
        steam_dropped: 0,
        dropped_text: false,
        backup: "/c/library.toml.broken-1".into(),
    }
}

#[test]
fn a_repair_report_counts_its_entries() {
    each([
        (
            report(0, 0, 0),
            "No library entries were recognized.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(1, 1, 0),
            "Recovered the one recognized entry.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(2, 2, 0),
            "Recovered all 2 recognized entries.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(1000, 1000, 0),
            "Recovered all 1000 recognized entries.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(1, 0, 0),
            "Recovered 0 of 1 recognized entry fully. Some data could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(1, 0, 1),
            "Recovered 0 of 1 recognized entry fully and 1 partly. Some data could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(2, 1, 1),
            "Recovered 1 of 2 recognized entries fully and 1 partly. Some data could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(1000, 0, 1000),
            "Recovered 0 of 1000 recognized entries fully and 1000 partly. Some data could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            report(1000, 2, 997),
            "Recovered 2 of 1000 recognized entries fully and 997 partly. Some data could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            RepairReport {
                dropped_text: true,
                ..report(0, 0, 0)
            },
            "No library entries were recognized. Some data could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
    ]);
}

#[test]
fn a_repair_report_says_what_came_back_of_every_table() {
    let all = |recovery, steam_dropped| RepairReport {
        view: recovery,
        appearance: recovery,
        desktop: recovery,
        input: recovery,
        presets: recovery,
        steam: recovery,
        steam_dropped,
        ..report(2, 2, 0)
    };
    each([
        (
            all(ViewRecovery::Recovered, 0),
            "Recovered all 2 recognized entries. Sort settings recovered. Appearance settings recovered. Desktop settings recovered. Controller settings recovered. Presets recovered. Steam game record recovered.\nOriginal saved as library.toml.broken-1.",
        ),
        (
            all(ViewRecovery::Partly, 1),
            "Recovered all 2 recognized entries. Some data could not be recovered. Sort settings partly recovered. Appearance settings partly recovered. Desktop settings partly recovered. Controller settings partly recovered. Presets partly recovered. Steam game record partly recovered (1 dropped).\nOriginal saved as library.toml.broken-1.",
        ),
        (
            all(ViewRecovery::Partly, 2),
            "Recovered all 2 recognized entries. Some data could not be recovered. Sort settings partly recovered. Appearance settings partly recovered. Desktop settings partly recovered. Controller settings partly recovered. Presets partly recovered. Steam game record partly recovered (2 dropped).\nOriginal saved as library.toml.broken-1.",
        ),
        (
            all(ViewRecovery::Partly, 1000),
            "Recovered all 2 recognized entries. Some data could not be recovered. Sort settings partly recovered. Appearance settings partly recovered. Desktop settings partly recovered. Controller settings partly recovered. Presets partly recovered. Steam game record partly recovered (1000 dropped).\nOriginal saved as library.toml.broken-1.",
        ),
        (
            all(ViewRecovery::Lost, 0),
            "Recovered all 2 recognized entries. Some data could not be recovered. Sort settings could not be recovered. Appearance settings could not be recovered. Desktop settings could not be recovered. Controller settings could not be recovered. Presets could not be recovered. Steam game record could not be recovered.\nOriginal saved as library.toml.broken-1.",
        ),
    ]);
}

#[test]
fn a_defaults_warning_has_the_whole_chain() {
    assert_eq!(
        crate::config::default_settings_warning(&denied("failed to read /c/config.toml"))
            .to_string(),
        "using default settings: failed to read /c/config.toml: Permission denied (os error 13)"
    );
}

#[test]
fn deprecated_configs_are_counted() {
    let summary = |count| crate::deprecated::summary(count).map(|line| line.to_string());
    assert_eq!(summary(0), None);
    assert_eq!(
        summary(1).unwrap(),
        "1 config uses deprecated keys; see wineo validate"
    );
    assert_eq!(
        summary(2).unwrap(),
        "2 configs use deprecated keys; see wineo validate"
    );
    assert_eq!(
        summary(1000).unwrap(),
        "1000 configs use deprecated keys; see wineo validate"
    );
}

#[test]
fn a_lost_runs_started_hook_is_reported_three_ways() {
    use crate::runtime::HookCleanup;
    let warning = |cleanup: HookCleanup| cleanup.warning().map(|warning| warning.to_string());
    assert_eq!(warning(HookCleanup::None), None);
    assert_eq!(warning(HookCleanup::Gone), None);
    assert_eq!(warning(HookCleanup::Killed), None);
    // A process group is never grouped in thousands.
    assert_eq!(
        warning(HookCleanup::Unverified { group: 1_234_567 }).unwrap(),
        "the started hook of the lost run (process group 1234567) could not be confirmed as wineo's, so it was left alone"
    );
    assert_eq!(
        warning(HookCleanup::Outlived).unwrap(),
        "the started hook's processes were still running after wineo stopped them"
    );
    assert_eq!(
        warning(HookCleanup::Unconfirmed).unwrap(),
        "the started hook's processes could not be confirmed stopped"
    );
}

#[test]
fn what_couldnt_be_confirmed_names_the_file_to_remove() {
    let root = tempfile::tempdir().unwrap();
    let paths = super::paths_at(root.path());
    let run = paths.runtime_dir("game");
    let shown = |text: String| text.replace(run.to_str().unwrap(), "/RUN");
    assert_eq!(
        shown(
            crate::runtime::Runtime::new(&paths, "game")
                .unresolved_run_message("game")
                .to_string()
        ),
        "wineo could not confirm ownership of game's last run. Verify its processes have stopped, then remove /RUN/state.toml to clear this block"
    );
    assert_eq!(
        shown(crate::installer::unresolved_message(&paths, "game").to_string()),
        "wineo could not confirm cleanup after game's last installer. Check the prefix, then remove /RUN/operation.toml only after confirming nothing it started is still running"
    );
}

#[test]
fn refused_keys_say_which_kind_of_environment_refuses_them() {
    use crate::config::{
        Launcher, epic_id_with_message, native_key_message, proxied_key_message,
        proxied_only_key_message, wine_emulation_message,
    };
    each([
        (
            proxied_key_message("game", Launcher::Steam, "runner").to_string(),
            "game is a Steam game, so it can't set runner.",
        ),
        (
            proxied_only_key_message("game", "app_id").to_string(),
            "game isn't a Steam game, so it can't set app_id.",
        ),
        (
            proxied_only_key_message("game", "desktop").to_string(),
            "game isn't a Steam game, so it can't set desktop. Set it on a target instead.",
        ),
        (
            native_key_message("game", "dxvk").to_string(),
            "native environment game can't set dxvk",
        ),
        (
            epic_id_with_message("game", "gog_id").to_string(),
            "game can't set both epic_id and gog_id.",
        ),
        (
            wine_emulation_message("game").to_string(),
            "game isn't a native environment, so it can't set emulation.",
        ),
    ]);
}

#[test]
fn crossover_says_why_an_app_or_bottle_cant_be_used() {
    use crate::crossover::text::{self, Unusable};
    let dir = Path::new("/b/game");
    let other = |why| {
        text::use_other(
            "crossover",
            "CrossOver.app",
            why,
            "crossover-preview",
            "CrossOver Preview.app",
        )
        .to_string()
    };
    each([
        (
            other(Unusable::Missing),
            "runner `crossover`: CrossOver.app isn't installed, but `crossover-preview` (CrossOver Preview.app) is. Move environments to it with `wineo runners switch crossover crossover-preview`.",
        ),
        (
            other(Unusable::NoLoader),
            "runner `crossover`: CrossOver.app isn't installed with its arm64 loader, but `crossover-preview` (CrossOver Preview.app) is. Move environments to it with `wineo runners switch crossover crossover-preview`.",
        ),
        (
            other(Unusable::Other(Text::plain("why"))),
            "CrossOver.app can't be used (why), but `crossover-preview` (CrossOver Preview.app) is. Move environments to it with `wineo runners switch crossover crossover-preview`.",
        ),
        (
            text::not_installed("crossover", "CrossOver.app").to_string(),
            "runner `crossover` needs CrossOver.app, which isn't in /Applications or ~/Applications",
        ),
        (
            text::bottle_failed(None, Path::new("/log")).to_string(),
            "cxbottle failed to create the bottle, full output in /log",
        ),
        (
            text::bottle_failed(Some("why"), Path::new("/log")).to_string(),
            "cxbottle failed to create the bottle: why, full output in /log",
        ),
        (
            text::restore_failed(dir, None).to_string(),
            "cxbottle failed to prepare the copied bottle /b/game",
        ),
        (
            text::restore_failed(dir, Some("why")).to_string(),
            "cxbottle failed to prepare the copied bottle /b/game: why",
        ),
        (
            text::wrong_arch(dir, Some("win64")).to_string(),
            "/b/game is a win64 bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.",
        ),
        (
            text::wrong_arch(dir, None).to_string(),
            "/b/game is an unknown kind of bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.",
        ),
        (
            text::not_preview(dir).to_string(),
            "/b/game isn't a CrossOver Preview bottle, so `crossover-preview` can't run it. Convert it in CrossOver Preview first.",
        ),
        (
            text::menus_not_ignored(dir).to_string(),
            "/b/game lets CrossOver add menus or file associations: MenuMode and AssocMode aren't `ignore`.",
        ),
        (
            text::folder_exists(dir).to_string(),
            "/b/game already exists, and CrossOver makes each bottle in a new folder. Pick one that isn't there yet.",
        ),
        (
            text::use_import(dir).to_string(),
            "/b/game is already a CrossOver bottle. Bring it in with `wineo import` instead.",
        ),
        (
            text::busy(dir).to_string(),
            "/b/game is in use. Quit its programs and try again.",
        ),
        (
            text::busy_unknown(dir).to_string(),
            "Couldn't tell whether /b/game is in use.",
        ),
        (
            text::bottle_taken(dir, "ann").to_string(),
            "/b/game is already ann's bottle, and bottles can't be shared.",
        ),
        (
            text::bottle_shared(dir, "ann").to_string(),
            "/b/game is also ann's bottle, and bottles can't be shared.",
        ),
        (
            text::exec_left_open("C:\\Games\\a b.exe", "game").to_string(),
            "a b.exe may still be open, since game is running in the same bottle.",
        ),
        (
            text::exec_left_open_shared("/g/a.exe").to_string(),
            "a.exe may still be open, since something else is using the same bottle.",
        ),
    ]);
}

#[test]
fn a_skipped_component_names_the_files_it_lacks() {
    use crate::components::{Component, Skipped};
    each([
        (
            Skipped::Reserved.describe(Component::Dxvk).to_string(),
            "`latest` is reserved for the newest build",
        ),
        (
            Skipped::InvalidName.describe(Component::Dxvk).to_string(),
            "not a usable name: use letters, digits, `-`, `_`, and `.`",
        ),
        (
            Skipped::Missing64.describe(Component::Dxvk).to_string(),
            "no x64/dxgi.dll",
        ),
        (
            Skipped::Missing32.describe(Component::Dxvk).to_string(),
            "no x32/dxgi.dll",
        ),
        (
            Skipped::Missing64.describe(Component::Vkd3d).to_string(),
            "no x64/d3d12.dll",
        ),
        (
            Skipped::Missing32.describe(Component::Vkd3d).to_string(),
            "no x86/d3d12.dll",
        ),
    ]);
}
