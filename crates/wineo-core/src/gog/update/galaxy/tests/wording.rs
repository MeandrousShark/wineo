//! Galaxy's sentences in another language: whole, with everything in them.

use wineo_l10n::{find, with_catalog};

use super::repair::as_installer_game;
use super::setup::{scripted, with_setup};
use super::update::game_200;
use super::*;
use crate::gog::update::apply::Options;
use crate::gog::update::galaxy::present::{Label, Reporter, Wording, follow_rows};
use crate::gog::update::galaxy::record::Follow;
use crate::gog::update::galaxy::update::{self, Planned};
use crate::text::{Message, Text};

const PSEUDO: &str = "en-x-pseudo";

/// `message` in a language that has only `catalog`, which shows its English
/// when any part of it isn't there.
fn said(catalog: &'static str, message: impl Into<Message>) -> String {
    let message = message.into();
    with_catalog(PSEUDO, catalog, || {
        message.worded(find(PSEUDO).unwrap()).whole()
    })
}

fn rows(catalog: &'static str, rows: Vec<(Label, Text)>) -> Vec<(Label, String)> {
    rows.into_iter()
        .map(|(label, value)| (label, said(catalog, value)))
        .collect()
}

#[test]
fn a_language_tag_nobody_reads_is_refused_in_words() {
    const OWN: &str = "
core-config-language-invalid = BAD TAG: { $reason }
core-config-value-language = LIKE en-US
";
    let fx = Fixture::new();
    let error = fx
        .plan_with(&Request {
            language: Some("not a tag".to_owned()),
            ..fx.request()
        })
        .unwrap_err();
    assert_eq!(said(OWN, Message::of(&error)), "BAD TAG: LIKE en-US");
}

/// The review's sizes, in a language that has other separators.
#[test]
fn a_reviews_sizes_are_written_as_the_language_writes_them() {
    const OWN: &str = "
core-gog-size = { $size }
core-gog-galaxy-download-most = höchstens { $size }
core-gog-galaxy-check-all = { $files } Dateien, { $size }
core-gog-galaxy-support-files = { $files } Hilfsdateien
core-gog-galaxy-progress-check = { $files } / { $total } ({ $done } / { $size })
core-gog-galaxy-progress-download = { $done } / { $size }
";
    let said = |message: Text| {
        let message = Message::from(message);
        with_catalog("qaa", OWN, || message.worded(find("qaa").unwrap()).whole())
    };
    let line = |progress| {
        let line = Reporter::new(Duration::ZERO).line(&progress).unwrap();
        (said(line.clone()), line.to_string())
    };
    let mib = 1024 * 1024;
    assert_eq!(
        line(install::Progress::Verify {
            files: 1000,
            files_total: 2839,
            bytes: 3 * mib / 2,
            bytes_total: 2048 * mib,
        }),
        (
            "1.000 / 2.839 (1,5 MiB / 2 GiB)".to_owned(),
            "Checking files: 1,000 / 2,839 (1.5 MiB / 2 GiB)".to_owned()
        )
    );
    assert_eq!(
        line(install::Progress::Download {
            done: 1536,
            total: 9 * mib / 2,
        })
        .0,
        "1,5 KiB / 4,5 MiB"
    );
    let files = crate::gog::update::galaxy::present::support_value(1421).unwrap();
    assert_eq!(said(files.clone()), "1.421 Hilfsdateien");
    assert!(files.to_string().contains("1,421"), "{files}");
}

#[test]
fn refusals_are_worded_whole() {
    const OWN: &str = r#"
core-gog-galaxy-layout-link = { $path } LEAVES
core-gog-galaxy-build-ambiguous = { $version } IS ANY OF { $builds }
core-gog-galaxy-no-branch = NO { $branch } IN { $title }
core-gog-galaxy-no-branch-see = NO { $branch } IN { $title }, ASK { $name }
core-gog-galaxy-setup-failed = { $title } STOPPED AT { $label }: { $detail }
core-gog-galaxy-setup-script-of = THE SCRIPT OF { $title }
core-gog-setup-no-exit-code = NO CODE
core-list-comma = { "; " }
core-list-and = { " & " }
core-list-last-and = { "; & " }
"#;
    let link = build::LayoutError::LinkOutside {
        path: "a/b".to_owned(),
    };
    let ambiguous = |builds: &[&str]| GalaxyError::AmbiguousBuild {
        version: "1.0".to_owned(),
        builds: builds.iter().map(|build| (*build).to_owned()).collect(),
    };
    let missing = |name: Option<&str>| GalaxyError::NoBranch {
        title: "T".to_owned(),
        branch: "b".to_owned(),
        name: name.map(str::to_owned),
    };
    for (error, own) in [
        (anyhow::Error::from(link.clone()), "a/b LEAVES"),
        (GalaxyError::Layout(link).into(), "a/b LEAVES"),
        (ambiguous(&["1", "2"]).into(), "1.0 IS ANY OF 1 & 2"),
        (
            ambiguous(&["1", "2", "3"]).into(),
            "1.0 IS ANY OF 1; 2; & 3",
        ),
        (missing(None).into(), "NO b IN T"),
        (missing(Some("g")).into(), "NO b IN T, ASK g"),
        (
            GalaxyError::Setup {
                title: "T".to_owned(),
                label: crate::text::text!("core-gog-galaxy-setup-script-of", title = "D"),
                detail: crate::text::text!("core-gog-setup-no-exit-code").into(),
            }
            .into(),
            "T STOPPED AT THE SCRIPT OF D: NO CODE",
        ),
    ] {
        assert_eq!(said(OWN, Message::of(&error)), own);
    }
}

#[test]
fn a_record_that_cant_be_read_says_why_in_words() {
    const OWN: &str = "
core-gog-galaxy-record-unreadable = { $path } UNREAD: { $why }
core-gog-galaxy-record-version = VERSION { $version }
core-gog-galaxy-record-path = { $path } IS NOT RELATIVE
";
    let mut record = Record {
        version: 9,
        ..Record::default()
    };
    let why = record.to_json().unwrap_err();
    assert_eq!(said(OWN, Message::of(&why)), "VERSION 9");
    record.version = record::VERSION;
    record.installed = Some(record::Installed {
        selection: String::new(),
        info: None,
        manifest: record::Manifest {
            directories: vec![record::DirEntry {
                path: "../a".to_owned(),
                product: Some(1),
                dependency: None,
            }],
            ..record::Manifest::default()
        },
    });
    let why = record.to_json().unwrap_err();
    assert_eq!(said(OWN, Message::of(&why)), "\"../a\" IS NOT RELATIVE");

    let root = tempfile::tempdir().unwrap();
    let path = root
        .path()
        .join(format!("k{}", crate::gog::folder::SIDECAR_SUFFIX));
    fs::write(&path, r#"{"version":9}"#).unwrap();
    // A state nobody can read counts as Galaxy.
    fs::write(root.path().join("k.toml"), "[").unwrap();
    let error = record::all(root.path()).unwrap_err();
    assert_eq!(
        said(OWN, Message::of(&error)),
        format!("{} UNREAD: VERSION 9", path.display())
    );
}

#[test]
fn a_review_is_worded_down_to_the_steps_in_a_row() {
    const OWN: &str = r#"
core-gog-galaxy-setup-steps = { $steps }
core-gog-galaxy-setup-interpreter = ISI
core-list-comma = { "; " }
core-gog-galaxy-branch-change = { $from } TO { $to }
core-gog-galaxy-branch-from-default = MAIN TO { $to }
core-gog-galaxy-branch-to-default = { $from } TO MAIN
core-gog-galaxy-pin-removed = GONE
core-gog-galaxy-progress-setup = STEP { $number }/{ $total } { $step }
"#;
    let fx = Fixture::new();
    fx.content.add_build(scripted("100"));
    with_setup(&fx, None, None);
    let review = rows(OWN, fx.plan().review_rows(&fx.paths, Wording::Cli));
    assert!(
        review.contains(&(Label::Setup, "ISI; MSVC2017".to_owned())),
        "{review:?}"
    );
    let line = Reporter::new(Duration::ZERO)
        .line(&install::Progress::Setup {
            done: 0,
            total: 2,
            step: Some(crate::text::text!("core-gog-galaxy-setup-interpreter")),
        })
        .unwrap();
    assert_eq!(said(OWN, line), "STEP 1/2 ISI");

    let on = |branch: Option<&str>, pinned: Option<&str>| Follow {
        branch: branch.map(str::to_owned),
        pinned: pinned.map(str::to_owned),
    };
    for (from, to, own) in [
        (on(None, None), on(Some("a"), None), "MAIN TO a"),
        (on(Some("a"), None), on(Some("b"), None), "a TO b"),
        (on(Some("a"), None), on(None, None), "a TO MAIN"),
        (on(None, Some("1")), on(None, None), "GONE"),
    ] {
        let shown = rows(OWN, follow_rows(Some(&from), &to, Wording::Cli));
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1, own);
    }
}

/// Each product's change is found by its id, since two can have one label.
#[test]
fn a_game_titled_like_its_dlc_reports_its_own_change() {
    let fx = Fixture::new();
    let title = format!("Fake Game - DLC {DLC} ({DLC})");
    {
        let mut gog = fx.gog.lock().unwrap();
        gog.title = Some(title.clone());
        gog.dlc = vec![DLC];
    }
    let dlc = |bytes| FakeDepot::new(DLC).file(FakeFile::new("Data\\dlc.dat", bytes));
    fx.content
        .add_build(Fixture::game("100").depot(dlc(b"one")));
    fx.install();
    fx.gog.lock().unwrap().newest_first = true;
    fx.content.add_build(game_200().depot(dlc(b"two")));
    let plan = fx.update_plan();
    let updated = fx.apply_update(&plan).unwrap();
    let changes: Vec<(String, String)> = plan
        .changes(&updated)
        .into_iter()
        .map(|(label, change)| (label.to_string(), change.to_string()))
        .collect();
    assert_eq!(
        changes,
        [
            (title.clone(), "v100 -> v200".to_owned()),
            (title, "v200".to_owned())
        ]
    );
}

/// The game's own warning, a DLC's note in an install, and one in an update.
#[test]
fn a_fallback_to_english_is_said_in_words() {
    const OWN: &str = "
core-gog-galaxy-installs-english = { $name } IS NOT IN { $language }
core-gog-dlc-named = { $name }
";
    let dlc_note = format!("DLC {DLC} IS NOT IN de-DE");
    let build = |build: &str| {
        let mut build = Fixture::game(build).depot(
            FakeDepot::new(DLC)
                .languages(&["en-US"])
                .file(FakeFile::new("dlc.dat", b"en")),
        );
        build.depots[0].languages = vec!["en-US".to_owned(), "de-DE".to_owned()];
        build
    };
    let fx = Fixture::new();
    fx.gog.lock().unwrap().dlc = vec![DLC];
    fx.content.add_build(build("100"));
    let asking = |language: &str| Request {
        language: Some(language.to_owned()),
        ..fx.request()
    };

    let plan = fx.plan_with(&asking("fr-FR")).unwrap();
    assert_eq!(plan.warnings().len(), 1, "{:?}", plan.warnings());
    assert_eq!(
        said(OWN, plan.warnings()[0].clone()),
        "Fake Game IS NOT IN fr-FR"
    );
    let plan = fx.plan_with(&asking("de-DE")).unwrap();
    let note = plan.products()[1].note.clone().unwrap();
    assert_eq!(said(OWN, note), dlc_note);

    // Bought after the game was installed, so an update adds it.
    fx.gog.lock().unwrap().owned = Some(vec![GAME]);
    fx.apply(&fx.plan_with(&asking("de-DE")).unwrap()).unwrap();
    {
        let mut gog = fx.gog.lock().unwrap();
        gog.owned = Some(vec![GAME, DLC]);
        gog.newest_first = true;
    }
    fx.content.add_build(build("200"));
    let plan = fx.update_plan();
    let note = plan
        .products()
        .iter()
        .find(|product| product.id == DLC)
        .unwrap()
        .note
        .clone()
        .unwrap();
    assert_eq!(said(OWN, note), dlc_note);
}

/// A move off an installer whose version nobody recorded.
#[test]
fn a_change_from_an_unknown_version_is_said_in_words() {
    let fx = Fixture::new();
    fx.content.add_build(Fixture::game("100"));
    fx.install();
    as_installer_game(&fx);
    let lock = FolderLock::exclusive(&fx.paths, &fx.folder, &|| false).unwrap();
    let mut state = lock.read().unwrap().unwrap();
    state.committed.as_mut().unwrap().products[0].version = None;
    lock.write(&state).unwrap();
    drop(lock);
    let Planned::Update(plan) = update::plan(
        &fx.paths,
        &mut fx.session(),
        "game",
        Options {
            reinstall: true,
            track: Some(Track::Galaxy),
            ..Options::default()
        },
        &Token::new(),
    )
    .unwrap() else {
        panic!("expected a move");
    };
    let review = rows(
        "core-gog-version-change-unknown = { $to } FROM NOWHERE",
        plan.review_rows(&fx.paths, |_| String::new(), Wording::Cli),
    );
    assert_eq!(review[2].1, "v100 FROM NOWHERE");
}

/// GOG can send a game with no title, whose DLC can't be looked up.
#[test]
fn a_warning_about_dlc_names_an_untitled_game_in_words() {
    const OWN: &str = "
core-gog-dlc-update-unknown = WHICH OF { $label }? { $error }
core-gog-game = GAME { $gog_id }
core-gog-galaxy-build-unread = NO BUILD
core-gog-request-failed = ASKED
core-gog-reason-status = NO
";
    let fx = Fixture::new();
    fx.gog.lock().unwrap().dlc = vec![DLC];
    fx.gog.lock().unwrap().owned = Some(vec![GAME]);
    fx.content.add_build(
        Fixture::game("100").depot(FakeDepot::new(DLC).file(FakeFile::new("dlc.dat", b"now"))),
    );
    fx.install();
    {
        let mut gog = fx.gog.lock().unwrap();
        gog.title = Some(String::new());
        gog.owned = Some(vec![GAME, DLC]);
        gog.fail_manifests = true;
    }
    let status = crate::gog::update::check(&mut fx.session(), "game", true).unwrap();
    assert_eq!(status.warnings.len(), 1, "{:?}", status.warnings);
    let warning = &status.warnings[0];
    let english = format!("Couldn't tell which DLC of GOG game {GAME} an update would install: ");
    assert!(warning.to_string().starts_with(&english), "{warning}");
    assert_eq!(
        said(OWN, warning.clone()),
        format!("WHICH OF GAME {GAME}? NO BUILD: ASKED")
    );
}
