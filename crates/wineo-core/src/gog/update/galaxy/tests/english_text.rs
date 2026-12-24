//! What Galaxy's reviews and results say, pinned before plan 0084 (see
//! `crate::english_text`).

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
        .map(|(label, value)| format!("{label:?}: {value}"))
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
    assert_eq!(next.action().to_string(), "Update");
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
        .changes(&fx.paths, &updated)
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
    assert_eq!(repair.action().to_string(), "Repair");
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
    assert_eq!(again.action().to_string(), "Reinstall");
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
    assert_eq!(pin.action().to_string(), "Pin");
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
    assert_eq!(unpin.action().to_string(), "Unpin");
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
    for (options, action, finished) in [
        (
            Options {
                repair: true,
                ..Options::default()
            },
            "Finish the interrupted repair of",
            "Finished the interrupted repair of game",
        ),
        (
            Options {
                reinstall: true,
                ..Options::default()
            },
            "Finish the interrupted reinstall of",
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
        assert_eq!(plan.action().to_string(), action);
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
