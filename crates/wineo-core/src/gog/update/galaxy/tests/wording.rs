//! Galaxy's sentences in another language: whole, with everything in them.

use wineo_l10n::{find, with_catalog};

use super::setup::{scripted, with_setup};
use super::update::game_200;
use super::*;
use crate::gog::update::galaxy::present::{Label, Reporter, Wording, follow_rows};
use crate::gog::update::galaxy::record::Follow;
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

#[test]
fn refusals_are_worded_whole() {
    const OWN: &str = r#"
core-gog-galaxy-layout-link = { $path } LEAVES
core-gog-galaxy-build-ambiguous = { $version } IS ANY OF { $builds }
core-gog-galaxy-no-branch = NO { $branch } IN { $title }
core-gog-galaxy-no-branch-see = NO { $branch } IN { $title }, ASK { $name }
core-gog-galaxy-setup-failed = { $title } STOPPED AT { $label }: { $detail }
core-gog-galaxy-setup-script-of = THE SCRIPT OF { $title }
core-gog-galaxy-setup-no-code = NO CODE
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
                detail: crate::text::text!("core-gog-galaxy-setup-no-code").into(),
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
        .changes(&fx.paths, &updated)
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
