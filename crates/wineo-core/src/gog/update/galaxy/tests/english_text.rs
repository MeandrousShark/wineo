//! What Galaxy's reviews and results say, pinned before plan 0084 (see
//! `crate::english_text`).

use super::repair::as_installer_game;
use super::setup::{scripted, with_setup};
use super::update::game_200;
use super::*;
use crate::gog::update::apply::Options;
use crate::gog::update::galaxy::follow::Choice;
use crate::gog::update::galaxy::present::{self, Label, Wording};
use crate::gog::update::galaxy::update::{self, Planned};
use crate::gog::update::{SavedAside, galaxy::switch};

fn rows<T: std::fmt::Display>(rows: Vec<(Label, T)>) -> Vec<String> {
    rows.into_iter()
        .map(|(label, value)| match label {
            Label::Product(name) => format!("Product({:?}): {value}", name.to_string()),
            label => format!("{label:?}: {value}"),
        })
        .collect()
}

fn planned(fx: &Fixture, options: Options) -> Planned {
    update::plan(
        &fx.paths,
        &mut fx.session(),
        "game",
        Options {
            refresh: true,
            ..options
        },
        &Token::new(),
    )
    .unwrap()
}

fn plan(fx: &Fixture, options: Options) -> update::Plan {
    match planned(fx, options) {
        Planned::Update(plan) => plan,
        _ => panic!("expected an update"),
    }
}

fn choice(fx: &Fixture, choice: Choice) -> switch::FollowPlan {
    match planned(
        fx,
        Options {
            choice,
            ..Options::default()
        },
    ) {
        Planned::Follow(change) => change,
        _ => panic!("expected a change of branch or pin"),
    }
}

fn review(fx: &Fixture, plan: &update::Plan, wording: Wording) -> Vec<String> {
    rows(plan.review_rows(&fx.paths, |_| "/ROOT/Game".into(), wording))
}

fn notes(plan: &update::Plan) -> Vec<String> {
    plan.note_lines()
        .iter()
        .map(|note| note.to_string())
        .collect()
}

#[test]
fn an_update_a_repair_and_a_reinstall_each_have_their_own_rows() {
    let fx = Fixture::new();
    fx.installed_then(game_200());
    let next = plan(&fx, Options::default());
    assert_eq!(next.heading().to_string(), "Update game");
    assert_eq!(next.finished().to_string(), "Updated game");
    assert_eq!(
        next.saved_heading().to_string(),
        "Moved your files aside where the new version has files:"
    );
    assert_eq!(
        review(&fx, &next, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v100 -> v200",
            "Download: 308 B",
        ]
    );
    let updated = fx.apply_update(&next).unwrap();
    let changes: Vec<String> = next
        .changes(&updated)
        .into_iter()
        .map(|(label, change)| format!("{label}: {change}"))
        .collect();
    assert_eq!(changes, ["Fake Game: v100 -> v200"]);

    let repair = plan(
        &fx,
        Options {
            repair: true,
            ..Options::default()
        },
    );
    assert_eq!(repair.heading().to_string(), "Repair game");
    assert_eq!(repair.finished().to_string(), "Repaired game");
    assert_eq!(
        repair.saved_heading().to_string(),
        "Saved these files aside, since they didn't match GOG's:"
    );
    assert_eq!(
        review(&fx, &repair, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v200",
            "Check: every file, 5 files (338 B)",
            "Download: only what's missing or damaged",
        ]
    );

    let again = plan(
        &fx,
        Options {
            reinstall: true,
            ..Options::default()
        },
    );
    assert_eq!(again.heading().to_string(), "Reinstall game");
    assert_eq!(again.finished().to_string(), "Reinstalled game");
    assert_eq!(
        review(&fx, &again, Wording::App),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v200 (rebuilt)",
            "Download: up to 338 B, files that already match are kept",
        ]
    );
    assert!(notes(&again).is_empty());
}

#[test]
fn a_branch_or_pin_change_says_what_it_does() {
    let fx = Fixture::new();
    fx.content.add_build(Fixture::game("100"));
    fx.install();
    let pin = choice(&fx, Choice::Build("100".to_owned()));
    assert_eq!(pin.heading().to_string(), "Pin game");
    assert_eq!(pin.finished().to_string(), "Pinned game to build 100");
    assert_eq!(
        rows(pin.review_rows(|_| "/ROOT/Game".into(), Wording::Cli)),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Pin: build 100, until --latest",
        ]
    );
    switch::apply(&fx.paths, &pin, &Token::new()).unwrap();
    let unpin = choice(&fx, Choice::Latest);
    assert_eq!(unpin.heading().to_string(), "Unpin game");
    assert_eq!(
        unpin.finished().to_string(),
        "game follows its branch again"
    );
    assert_eq!(
        rows(unpin.review_rows(|_| "/ROOT/Game".into(), Wording::App)),
        ["Folder: /ROOT/Game", "Track: Galaxy", "Pin: removed"]
    );
}

#[test]
fn an_install_lists_its_build_dlc_and_setup() {
    let fx = Fixture::new();
    with_setup(&fx, None, None);
    fx.gog.lock().unwrap().dlc = vec![DLC];
    fx.gog.lock().unwrap().owned = Some(vec![GAME, DLC]);
    fx.content.add_build(
        scripted("100")
            .depot(FakeDepot::new(DLC).file(FakeFile::new("Data\\dlc.dat", b"owned")))
            .depot(
                FakeDepot::new(GAME)
                    .file(FakeFile::new("__support\\setup.exe", b"setup program").flag("support")),
            ),
    );
    let plan = fx.plan();
    assert_eq!(
        rows(plan.review_rows(&fx.paths, Wording::Cli)),
        [
            "Version: v100",
            "Dlc: DLC 1207658925 (1207658925) v100",
            "Support: 1 file",
            "Setup: script interpreter, MSVC2017",
            "Download: 371 B",
        ]
    );
}

#[test]
fn files_moved_aside_are_shown_with_where_they_went() {
    let saved = [SavedAside {
        path: "a {b}.txt".into(),
        saved_as: "a {b}.txt.wineo-saved".into(),
    }];
    let shown: Vec<String> = present::saved_items(&saved)
        .iter()
        .map(|item| item.to_string())
        .collect();
    assert_eq!(shown, ["a {b}.txt -> a {b}.txt.wineo-saved"]);
}

#[test]
fn a_stopped_repair_and_reinstall_name_the_work_they_finish() {
    for (options, heading, finished) in [
        (
            Options {
                repair: true,
                ..Options::default()
            },
            "Finish the interrupted repair of game",
            "Finished the interrupted repair of game",
        ),
        (
            Options {
                reinstall: true,
                ..Options::default()
            },
            "Finish the interrupted reinstall of game",
            "Finished the interrupted reinstall of game",
        ),
    ] {
        let fx = Fixture::new();
        fx.content.add_build(Fixture::game("100"));
        fx.install();
        fs::write(fx.folder.join("Data/core.dat"), "damaged").unwrap();
        let stopped = plan(&fx, options);
        set_failpoint(Some("galaxy.update.journal.after"));
        let stopped = fx.apply_update(&stopped);
        set_failpoint(None);
        stopped.unwrap_err();
        let plan = plan(&fx, Options::default());
        assert_eq!(plan.heading().to_string(), heading);
        assert_eq!(plan.finished().to_string(), finished);
    }
}

#[test]
fn an_update_from_unknown_files_with_setup_gives_both_notes() {
    let fx = Fixture::new();
    fx.installed_then(scripted("200"));
    with_setup(&fx, None, None);
    fs::remove_file(folder::sidecar_file(&fx.paths, &fx.folder)).unwrap();
    fx.hide("100");
    let next = plan(&fx, Options::default());
    assert_eq!(
        notes(&next),
        [
            "Nothing is deleted: files of the installed build that this one doesn't list stay.",
            "Setup's own writes in the prefix aren't counted in the space check.",
        ]
    );
    assert_eq!(
        review(&fx, &next, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): 100 -> v200",
            "Setup: script interpreter, MSVC2017",
            "Download: 353 B"
        ]
    );
}

/// Both branches have the installed build, so only what is followed changes.
#[test]
fn a_branch_switch_names_the_branch_it_goes_to() {
    let fx = Fixture::new();
    fx.content.add_build(Fixture::game("100"));
    fx.install();
    fx.content.add_build(Fixture::game("100").branch("beta"));
    let to_beta = choice(&fx, Choice::Branch("beta".to_owned()));
    assert_eq!(to_beta.heading().to_string(), "Switch the branch of game");
    assert_eq!(
        to_beta.finished().to_string(),
        "game now follows branch beta"
    );
    assert_eq!(
        rows(to_beta.review_rows(|_| "/ROOT/Game".into(), Wording::Cli)),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Branch: default -> beta"
        ]
    );
    switch::apply(&fx.paths, &to_beta, &Token::new()).unwrap();
    let back = choice(&fx, Choice::DefaultBranch);
    assert_eq!(back.heading().to_string(), "Switch the branch of game");
    assert_eq!(
        back.finished().to_string(),
        "game now follows the default branch"
    );
    // Nobody owns the folder, as after a crash while restoring from trash.
    let mut state = fx.state();
    state.owner = None;
    let lock = FolderLock::exclusive(&fx.paths, &fx.folder, &|| false).unwrap();
    lock.write(&state).unwrap();
    drop(lock);
    let back = choice(&fx, Choice::DefaultBranch);
    assert_eq!(
        rows(back.review_rows(|_| "/ROOT/Game".into(), Wording::App)),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Branch: beta -> default",
            "Owner: none yet, game takes this folder"
        ]
    );
    // An update takes the folder with the same row.
    fx.gog.lock().unwrap().newest_first = true;
    fx.content.add_build(game_200().branch("beta"));
    assert_eq!(
        review(&fx, &plan(&fx, Options::default()), Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Branch: beta",
            "Owner: none yet, game takes this folder",
            "Product(\"Fake Game\"): v100 -> v200",
            "Download: 308 B"
        ]
    );
}

fn to_galaxy() -> Options {
    Options {
        reinstall: true,
        track: Some(Track::Galaxy),
        ..Options::default()
    }
}

#[test]
fn a_move_onto_galaxy_shows_the_installers_version_and_deletes_nothing() {
    let fx = Fixture::new();
    fx.content.add_build(Fixture::game("100"));
    fx.install();
    as_installer_game(&fx);
    let next = plan(&fx, to_galaxy());
    assert_eq!(next.heading().to_string(), "Reinstall game");
    assert_eq!(
        review(&fx, &next, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: installer -> Galaxy",
            "Product(\"Fake Game\"): 1.0 -> v100",
            "Download: up to 313 B, files that already match are kept"
        ]
    );
    assert_eq!(
        review(&fx, &next, Wording::App),
        [
            "Folder: /ROOT/Game",
            "Track: Offline installer -> Galaxy",
            "Product(\"Fake Game\"): 1.0 -> v100",
            "Download: up to 313 B, files that already match are kept"
        ]
    );
    assert_eq!(
        notes(&next),
        ["Nothing is deleted: files the installer left that this build doesn't list stay."]
    );
    // The installer's version has the build's own name, or none at all.
    let version = |version: Option<&str>| {
        let lock = FolderLock::exclusive(&fx.paths, &fx.folder, &|| false).unwrap();
        let mut state = lock.read().unwrap().unwrap();
        state.committed.as_mut().unwrap().products[0].version = version.map(str::to_owned);
        lock.write(&state).unwrap();
        drop(lock);
        review(&fx, &plan(&fx, to_galaxy()), Wording::Cli)[2].clone()
    };
    assert_eq!(
        version(Some("v100")),
        "Product(\"Fake Game\"): v100 -> v100 (build 100)"
    );
    assert_eq!(version(None), "Product(\"Fake Game\"): unknown -> v100");
}

#[test]
fn a_dlc_a_build_has_no_files_for_is_unavailable() {
    let fx = Fixture::new();
    fx.gog.lock().unwrap().dlc = vec![DLC];
    fx.content.add_build(Fixture::game("100"));
    let first = fx.plan();
    assert_eq!(
        rows(first.review_rows(&fx.paths, Wording::Cli)),
        [
            "Version: v100",
            "Dlc: DLC 1207658925 (1207658925) unavailable",
            "Download: 313 B"
        ]
    );
    fx.install();
    fx.gog.lock().unwrap().newest_first = true;
    fx.content.add_build(game_200());
    let next = plan(&fx, Options::default());
    assert_eq!(
        review(&fx, &next, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v100 -> v200",
            "Product(\"DLC 1207658925 (1207658925)\"): unavailable",
            "Download: 308 B"
        ]
    );
    // Offered now under the build installed, the game itself stays put.
    fx.hide("200");
    fx.content.add_build(
        Fixture::game("100").depot(FakeDepot::new(DLC).file(FakeFile::new("dlc.dat", b"now"))),
    );
    let next = plan(&fx, Options::default());
    assert_eq!(
        review(&fx, &next, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v100",
            "Product(\"DLC 1207658925 (1207658925)\"): v100",
            "Download: 3 B"
        ]
    );
}

#[test]
fn a_repair_counts_the_files_it_checks() {
    let check = |count: usize| {
        let fx = Fixture::new();
        let depot = (0..count).fold(FakeDepot::new(GAME), |depot, n| {
            depot.file(FakeFile::new(&format!("{n}.txt"), b""))
        });
        fx.content
            .add_build(FakeBuild::new(GAME, "100").depot(depot));
        fx.install();
        let repair = Options {
            repair: true,
            ..Options::default()
        };
        review(&fx, &plan(&fx, repair), Wording::Cli)
    };
    assert_eq!(
        check(1),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v100",
            "Check: every file, 1 file (0 B)",
            "Download: only what's missing or damaged"
        ]
    );
    assert_eq!(
        check(1000),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v100",
            "Check: every file, 1,000 files (0 B)",
            "Download: only what's missing or damaged"
        ]
    );
}

/// The build stays the same, so only that it's built again is said.
#[test]
fn a_reinstall_of_the_same_build_says_its_rebuilt() {
    let fx = Fixture::new();
    fx.content.add_build(Fixture::game("100"));
    fx.install();
    fs::write(fx.folder.join("Data/core.dat"), "damaged").unwrap();
    let options = Options {
        reinstall: true,
        ..Options::default()
    };
    let stopped = plan(&fx, options);
    set_failpoint(Some("galaxy.update.journal.after"));
    let stopped = fx.apply_update(&stopped);
    set_failpoint(None);
    stopped.unwrap_err();
    let finishing = plan(&fx, Options::default());
    assert_eq!(
        review(&fx, &finishing, Wording::Cli),
        [
            "Folder: /ROOT/Game",
            "Track: Galaxy",
            "Product(\"Fake Game\"): v100 (rebuilt)",
            "Download: up to 313 B, files that already match are kept"
        ]
    );
}
