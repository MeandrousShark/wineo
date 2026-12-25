//! GOG's and Galaxy's sentences, in each form.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use super::each;
use crate::gog::folder::{FolderError, FolderState, InUseAction};
use crate::gog::migrate::{Changed, MigrateError};
use crate::gog::names;
use crate::gog::update::galaxy::present::{self, Label, Wording, follow_rows};
use crate::gog::update::galaxy::record::Follow;
use crate::gog::update::galaxy::{GalaxyError, LayoutError, Pinned};
use crate::gog::update::{GameError, Progress, Reason, Reporter, UpdateError};
use crate::text::Text;

/// The longest id GOG could give.
const LONG: u64 = u64::MAX;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn a_gog_folder_in_use_names_who_runs_from_it() {
    let in_use = |holders: &[&str], action| FolderError::InUse {
        name: "game".into(),
        holders: strings(holders),
        action,
    };
    each([
        (
            in_use(&[], InUseAction::Update),
            "Something is running from game's game folder. Stop it first.",
        ),
        (
            in_use(&["b"], InUseAction::Update),
            "b is running from this game folder. Stop it before updating game.",
        ),
        (
            in_use(&["b", "a"], InUseAction::Migrate),
            "b and a are running from this game folder. Stop them before migrating game.",
        ),
        (
            in_use(&["b", "a", "c"], InUseAction::Forget),
            "b, a, and c are running from this game folder. Stop them before forgetting game.",
        ),
        (
            in_use(&["b", "a", "c", "d"], InUseAction::Install),
            "b, a, c, and d are running from this game folder. Stop them before installing game.",
        ),
        (
            in_use(&["b"], InUseAction::Repair),
            "b is running from this game folder. Stop it before repairing game.",
        ),
    ]);
}

#[test]
fn folder_refusals_keep_paths_and_long_ids_whole() {
    let several = |folders: &[&str]| FolderError::SeveralFolders {
        name: "game".into(),
        folders: folders.iter().map(PathBuf::from).collect(),
    };
    each([
        (
            several(&["/g/a", "/g/b"]),
            "More than one game folder could be game's: /g/a, /g/b.",
        ),
        (
            FolderError::UnusableTitle {
                title: "\"..\"\n".into(),
            },
            "\"\\\"..\\\"\\n\" can't be made into a folder name.",
        ),
        (
            FolderError::MidInstall {
                name: "game".into(),
                gog_id: LONG,
            },
            "game's GOG install didn't finish. Finish it with wineo import gog --game 18446744073709551615.",
        ),
        (
            FolderError::OwnerlessInstall {
                gog_id: LONG,
                folder: "/g/a".into(),
            },
            "GOG game 18446744073709551615's install in /g/a didn't finish, and no environment owns it. Delete the folder, forget it with wineo import gog --forget /g/a, and install the game again.",
        ),
        (
            FolderError::Overlap {
                folder: "/g/a".into(),
                other: Text::plain("other"),
                other_folder: "/g".into(),
            },
            "/g/a overlaps other's game folder /g.",
        ),
        (
            FolderError::StateMissing {
                name: "game".into(),
                gog_id: "1094900565".into(),
            },
            "game's GOG state is missing. Migrate it again with wineo import gog --game 1094900565, or stop tracking it with wineo set game --unset gog_id.",
        ),
    ]);
}

#[test]
fn a_folder_is_named_by_its_owner_its_game_or_its_path() {
    let state = |owner: Option<&str>| FolderState::new("/g/a".into(), owner.map(str::to_owned));
    each([
        (state(Some("game")).label().to_string(), "game"),
        (state(None).label().to_string(), "the GOG game in /g/a"),
    ]);
}

#[test]
fn a_migration_says_what_matched_or_changed() {
    let changed = |what| MigrateError::Changed(what);
    each([
        (
            MigrateError::Ambiguous {
                gog_id: "10".into(),
                names: strings(&["b", "a"]),
            },
            "GOG game 10 matches more than one environment: b, a.",
        ),
        (
            changed(Changed::Heroic),
            "Heroic's files changed while migrating; run it again.",
        ),
        (
            changed(Changed::Folder),
            "The game folder changed while migrating; run it again.",
        ),
        (
            changed(Changed::Environment(Some("game".into()))),
            "game changed while migrating; run it again.",
        ),
        (
            changed(Changed::Environment(None)),
            "The environment changed while migrating; run it again.",
        ),
        (
            MigrateError::Unloadable {
                name: "game".into(),
                gog_id: "10".into(),
                detail: Text::plain("one\ntwo").into(),
            },
            "game records GOG game 10, but its config can't be read (one\ntwo).",
        ),
    ]);
}

#[test]
fn an_update_refusal_adds_the_way_out_when_there_is_one() {
    let not_galaxy = |windows| UpdateError::NotGalaxy {
        name: "game".into(),
        windows,
    };
    each([
        (not_galaxy(false), "Only Galaxy games have branches."),
        (
            not_galaxy(true),
            "Only Galaxy games have branches. Move it with --reinstall --track galaxy.",
        ),
        (
            UpdateError::Layers {
                path: "a/b".into(),
                product: LONG,
                parent: "a".into(),
                other: 1,
            },
            "a/b from GOG product 18446744073709551615 can't go inside a, which GOG product 1 ships as a file or symlink.",
        ),
        (UpdateError::Canceled { journal: true }, "Canceled."),
    ]);
}

#[test]
fn a_galaxy_refusal_lists_builds_and_points_at_them() {
    let ambiguous = |builds: &[&str]| GalaxyError::AmbiguousBuild {
        version: "1.0".into(),
        builds: strings(builds),
    };
    let no_branch = |name: Option<&str>| GalaxyError::NoBranch {
        title: "Game".into(),
        branch: "beta".into(),
        name: name.map(Into::into),
    };
    let no_build = |name: Option<&str>| GalaxyError::NoSuchBuild {
        build: "55".into(),
        title: "Game".into(),
        name: name.map(Into::into),
    };
    let gone = |installed| GalaxyError::ProductGone {
        title: "Game".into(),
        build: "1.1".into(),
        label: Text::plain("Extra (2)"),
        installed,
    };
    each([
        (
            ambiguous(&["1", "2"]),
            "1.0 matches builds 1 and 2. Pick one with --build ID.",
        ),
        (
            ambiguous(&["1", "2", "3"]),
            "1.0 matches builds 1, 2, and 3. Pick one with --build ID.",
        ),
        (no_branch(None), "GOG lists no branch beta for Game."),
        (
            no_branch(Some("game")),
            "GOG lists no branch beta for Game. See: wineo update game --builds",
        ),
        (no_build(None), "GOG doesn't list build 55 of Game."),
        (
            no_build(Some("game")),
            "GOG doesn't list build 55 of Game. See: wineo update game --builds",
        ),
        (
            gone(true),
            "Build 1.1 of Game doesn't have Extra (2), which is installed.",
        ),
        (
            gone(false),
            "Build 1.1 of Game no longer has Extra (2), which the install began with.",
        ),
        (
            GalaxyError::BranchEmpty {
                name: "game".into(),
                branch: "beta".into(),
            },
            "GOG has no Galaxy build of this game on branch beta that wineo can update. Return to the default branch with: wineo update game --default-branch",
        ),
        (
            GalaxyError::Setup {
                title: "Game".into(),
                label: Text::plain("MSVC2017"),
                detail: Text::plain("exit code 1").into(),
            },
            "Setting up Game stopped: MSVC2017 failed (exit code 1). Install it again to finish.",
        ),
        (
            GalaxyError::NeedsPassword {
                title: "Game".into(),
                branch: "beta".into(),
                command: "wineo update game --branch beta".into(),
            },
            "Game's branch beta is private. Enter its password with: wineo update game --branch beta",
        ),
    ]);
    // `transparent`, so it's said once.
    let layout = GalaxyError::from(LayoutError::LinkOutside {
        path: "Data/{x}".into(),
    });
    assert_eq!(
        crate::error::chain(&layout),
        "The build's link Data/{x} points outside the game folder."
    );
}

#[test]
fn a_reason_is_worded_for_the_terminal_or_the_app() {
    let pinned = |version: Option<&str>| Reason::Pinned {
        name: "game".into(),
        build: "55".into(),
        version: version.map(Into::into),
    };
    let galaxy = |branch: Option<&str>| Reason::Galaxy {
        name: "game".into(),
        branch: branch.map(Into::into),
    };
    let app = |reason: Reason| reason.note_for(Wording::App).to_string();
    let terminal = |reason: Reason| {
        assert_eq!(
            reason.note().to_string(),
            reason.note_for(Wording::Cli).to_string()
        );
        reason.note().to_string()
    };
    each([
        (
            terminal(pinned(None)),
            "Pinned to build 55. Run wineo update game --latest to follow its branch again.",
        ),
        (
            terminal(pinned(Some(""))),
            "Pinned to build 55. Run wineo update game --latest to follow its branch again.",
        ),
        (
            terminal(pinned(Some("1.0"))),
            "Pinned to build 55 (1.0). Run wineo update game --latest to follow its branch again.",
        ),
        (
            app(pinned(None)),
            "Pinned to build 55. Use Change to follow its branch again.",
        ),
        (
            app(pinned(Some("1.0"))),
            "Pinned to build 55 (1.0). Use Change to follow its branch again.",
        ),
        (
            app(galaxy(None)),
            "GOG has no Galaxy build of this game that wineo can update. Move it to offline installers with: wineo update game --reinstall --track installer",
        ),
        (
            terminal(galaxy(Some("beta"))),
            "GOG has no Galaxy build of this game on branch beta that wineo can update. Return to the default branch with: wineo update game --default-branch",
        ),
        (
            terminal(Reason::CantCompare(Text::plain("why").into())),
            "why",
        ),
        (terminal(Reason::Password(Text::plain("why").into())), "why"),
    ]);
}

#[test]
fn a_pinned_game_says_so_instead_of_updating() {
    let pinned = |version: Option<&str>| {
        Pinned {
            environment: "game".into(),
            build: "55".into(),
            version: version.map(Into::into),
            warnings: Vec::new(),
        }
        .message()
        .to_string()
    };
    each([
        (
            pinned(None),
            "game is pinned to build 55. Run wineo update game --latest to follow its branch again.",
        ),
        (
            pinned(Some("")),
            "game is pinned to build 55. Run wineo update game --latest to follow its branch again.",
        ),
        (
            pinned(Some("1.0")),
            "game is pinned to build 55 (1.0). Run wineo update game --latest to follow its branch again.",
        ),
    ]);
}

#[test]
fn a_failed_check_names_the_game_it_was_for() {
    let failed = |environment: Option<&str>, id| {
        GameError {
            environment: environment.map(Into::into),
            id,
            message: Text::plain("why").into(),
        }
        .subject()
        .to_string()
    };
    each([
        (failed(Some("game"), Some(1)), "game"),
        (failed(None, Some(LONG)), "18446744073709551615"),
        (failed(None, None), "A GOG game folder"),
    ]);
}

#[test]
fn a_dlc_drops_the_games_own_title() {
    let label = |name: Option<&str>| names::dlc_label("Game", LONG, name).to_string();
    each([
        (label(None), "DLC (18446744073709551615)"),
        (label(Some("  ")), "DLC (18446744073709551615)"),
        (label(Some("Game - Extra")), "Extra (18446744073709551615)"),
        (label(Some("Game: Extra")), "Extra (18446744073709551615)"),
        (label(Some("Game - ")), "Game - (18446744073709551615)"),
        (label(Some("Other")), "Other (18446744073709551615)"),
    ]);
}

/// A row's label and value, as text.
fn rows<L: std::fmt::Debug, T: std::fmt::Display>(rows: Vec<(L, T)>) -> Vec<String> {
    rows.into_iter()
        .map(|(label, value)| format!("{label:?}: {value}"))
        .collect()
}

#[test]
fn a_review_shows_what_changes_about_the_branch_and_pin() {
    let follow = |branch: Option<&str>, pinned: Option<&str>| Follow {
        branch: branch.map(str::to_owned),
        pinned: pinned.map(str::to_owned),
    };
    let plain = follow(None, None);
    let beta = follow(Some("beta"), None);
    let held = follow(Some("beta"), Some("55"));
    for (from, to, wording, expected) in [
        (None, &plain, Wording::Cli, vec![]),
        (None, &beta, Wording::Cli, vec!["Branch: beta"]),
        (
            None,
            &held,
            Wording::Cli,
            vec!["Branch: beta", "Pin: build 55, until --latest"],
        ),
        (
            None,
            &held,
            Wording::App,
            vec!["Branch: beta", "Pin: build 55"],
        ),
        (
            Some(&plain),
            &beta,
            Wording::Cli,
            vec!["Branch: default -> beta"],
        ),
        (
            Some(&held),
            &plain,
            Wording::App,
            vec!["Branch: beta -> default", "Pin: removed"],
        ),
        (Some(&beta), &beta, Wording::Cli, vec!["Branch: beta"]),
    ] {
        let shown: Vec<(Label, _)> = follow_rows(from, to, wording);
        assert_eq!(rows(shown), expected);
    }
}

#[test]
fn galaxys_counts_are_grouped_and_have_a_plural() {
    let support = |files| present::support_value(files).map(|value| value.to_string());
    assert_eq!(support(0), None);
    assert_eq!(support(1).unwrap(), "1 file");
    assert_eq!(support(2).unwrap(), "2 files");
    assert_eq!(support(1000).unwrap(), "1,000 files");
    let setup = |steps: &[&str], all| {
        present::setup_value(
            &steps
                .iter()
                .map(|step| Text::plain(*step))
                .collect::<Vec<_>>(),
            all,
        )
        .map(|value| value.to_string())
    };
    assert_eq!(setup(&[], true), None);
    assert_eq!(setup(&["MSVC2017"], false).unwrap(), "MSVC2017");
    assert_eq!(
        setup(&["script interpreter", "MSVC2017"], true).unwrap(),
        "script interpreter, MSVC2017, all run again"
    );
    let restarts = present::restart_lines(&["MSVC2017".into(), "DirectX".into()]);
    assert_eq!(
        restarts
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>(),
        [
            "MSVC2017 asked for a restart, which Wine doesn't need.",
            "DirectX asked for a restart, which Wine doesn't need."
        ]
    );
}

#[test]
fn galaxys_progress_lines() {
    use crate::gog::update::galaxy::{Progress, present::Reporter};
    const MIB: u64 = 1024 * 1024;
    let mut reporter = Reporter::new(Duration::ZERO);
    let mut line = |step: Progress| reporter.line(&step).map(|line| line.to_string());
    let verify = |files, files_total| Progress::Verify {
        files,
        files_total,
        bytes: 0,
        bytes_total: 1536,
    };
    assert_eq!(
        line(verify(0, 1)).unwrap(),
        "Checking files: 0 / 1 (0 B / 1.5 KiB)"
    );
    assert_eq!(
        line(verify(999, 1000)).unwrap(),
        "Checking files: 999 / 1,000 (0 B / 1.5 KiB)"
    );
    assert_eq!(
        line(Progress::Download {
            done: MIB / 2,
            total: 3 * MIB,
        })
        .unwrap(),
        "Downloading: 512 KiB / 3 MiB"
    );
    let setup = |done, step: Option<&str>| Progress::Setup {
        done,
        total: 2,
        step: step.map(Text::plain),
    };
    assert_eq!(
        line(setup(0, Some("script interpreter"))).unwrap(),
        "Running setup 1 of 2: script interpreter"
    );
    assert_eq!(
        line(setup(1, Some("{MSVC2017}"))).unwrap(),
        "Running setup 2 of 2: {MSVC2017}"
    );
    assert_eq!(line(setup(2, None)), None);
}

#[test]
fn an_installers_progress_lines() {
    let mut reporter = Reporter::new(HashMap::from([(1, Text::plain("Game"))]), Duration::ZERO);
    let mut line = |step: Progress| reporter.line(&step).map(|line| line.to_string());
    assert_eq!(
        line(Progress::Download {
            product: 1,
            file_id: "f".into(),
            done: 0,
            total: 1024,
        })
        .unwrap(),
        "Downloading Game: 0 B / 1 KiB"
    );
    assert_eq!(
        line(Progress::Verify { product: 1 }).unwrap(),
        "Verifying Game"
    );
    assert_eq!(line(Progress::Verify { product: 1 }), None);
    // A product nothing names, by its id, whole.
    let stage = |product| Progress::Stage {
        product,
        done: 1,
        total: 2,
    };
    assert_eq!(
        line(stage(LONG)).unwrap(),
        "Unpacking GOG product 18446744073709551615"
    );
    assert_eq!(
        line(stage(LONG)).unwrap(),
        "Unpacking GOG product 18446744073709551615: 1 B / 2 B"
    );
    let installing = |interactive| Progress::Installing {
        product: 1,
        interactive,
    };
    assert_eq!(line(installing(false)).unwrap(), "Running Game's installer");
    assert_eq!(
        line(installing(true)).unwrap(),
        "Opening Game's setup window"
    );
}

/// One file is still "files", and no count is grouped.
#[test]
fn an_installers_published_files_are_counted() {
    for (total, publishing, published) in [
        (0, "Publishing 0 files", "Published 0 of 0 files"),
        (1, "Publishing 1 files", "Published 1 of 1 files"),
        (2, "Publishing 2 files", "Published 2 of 2 files"),
        (
            1000,
            "Publishing 1000 files",
            "Published 1000 of 1000 files",
        ),
    ] {
        let mut reporter = Reporter::new(HashMap::new(), Duration::ZERO);
        let mut line = |done| {
            let step = Progress::Publish { done, total };
            reporter.line(&step).unwrap().to_string()
        };
        assert_eq!(line(0), publishing);
        assert_eq!(line(total), published);
    }
    let mut reporter = Reporter::new(HashMap::new(), Duration::ZERO);
    let mut line = |done| {
        let step = Progress::Publish { done, total: 1000 };
        reporter.line(&step).unwrap().to_string()
    };
    line(0);
    assert_eq!(line(2), "Published 2 of 1000 files");
}

#[test]
fn what_an_import_added_is_listed_by_source() {
    use crate::art::{Kind, Source};
    use crate::gog::extras::{Filled, Playtime, Report};
    let lines = |gog_seconds, before_seconds, art: Vec<Filled>| {
        Report {
            playtime: Some(Playtime {
                gog_seconds,
                before_seconds,
                after_seconds: gog_seconds,
            }),
            art,
            notes: Vec::new(),
        }
        .lines()
        .iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
    };
    assert!(lines(60, 60, Vec::new()).is_empty());
    assert_eq!(lines(1, 0, Vec::new()), ["Imported 0 min of GOG playtime."]);
    assert_eq!(
        lines(3599, 0, Vec::new()),
        ["Imported 59 min of GOG playtime."]
    );
    assert_eq!(
        lines(3600, 0, Vec::new()),
        ["Imported 1 h of GOG playtime."]
    );
    assert_eq!(
        lines(3_600_000, 0, Vec::new()),
        ["Imported 1000 h of GOG playtime."]
    );
    let filled = |kind| Filled {
        kind,
        source: Source::Gog(10),
    };
    assert_eq!(
        lines(0, 0, vec![filled(Kind::Icon), filled(Kind::Grid)]),
        ["Added GOG art: poster, icon."]
    );
}
