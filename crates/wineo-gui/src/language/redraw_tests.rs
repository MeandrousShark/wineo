//! What the app holds on to is worded each time it's drawn, so it follows a
//! switch of language made after it was.

use std::path::Path;

use wineo_core::cancel::Token;
use wineo_core::launch::LaunchEvent;
use wineo_core::winetricks::{Step, WinetricksEvent};
use wineo_l10n::with_language;

use super::sweep::Sweep;
use super::*;
use crate::artwork::{self, Kind};
use crate::panel::{event_status, winetricks_status};

/// `saying` reads `english` in the test's language and then, the same one, is
/// all from the catalogs in another, besides `data`.
#[track_caller]
pub(crate) fn redrawn(saying: &Saying, english: &str, data: &[&str]) {
    assert_eq!(saying.whole(), english);
    let shown = with_language("en-x-pseudo", || saying.whole());
    let mut sweep = Sweep::default();
    sweep.labels(english, &[shown], data);
    sweep.done();
}

#[test]
fn the_apps_sentence_around_an_error_is_worded_with_it() {
    let missing = || std::fs::read("/no/such/file");
    let error = missing()
        .told(|| Saying::said(|| tr!("artwork-image-invalid")))
        .unwrap_err();
    let system = "No such file or directory (os error 2)";
    redrawn(
        &Saying::of(&error),
        &format!("failed to decode the image: {system}"),
        &[system],
    );
    redrawn(&Saying::top_of(&error), "failed to decode the image", &[]);
    // `error`, for what's worded at once, reads it the same way.
    with_language("en-x-pseudo", || {
        assert_eq!(super::error(&error).whole(), Saying::of(&error).whole());
    });
    // What the log prints stays English, and the cause is still there.
    let logged = with_language("en-x-pirate", || format!("{error:#}"));
    assert_eq!(logged, format!("failed to decode the image: {system}"));
    assert!(error.downcast_ref::<std::io::Error>().is_some());

    let own = Saying::said(|| tr!("artwork-svg-too-large")).into_error();
    redrawn(&Saying::of(&own), "SVG dimensions are too large", &[]);
    // Each sentence around another.
    let nested = Err::<(), _>(own)
        .told(|| Saying::said(|| tr!("artwork-svg-invalid")))
        .unwrap_err();
    redrawn(
        &Saying::of(&nested),
        "failed to parse the SVG: SVG dimensions are too large",
        &[],
    );
}

#[test]
fn a_picture_that_cant_be_shown_says_why() {
    let root = tempfile::tempdir().unwrap();
    let write = |name: &str| {
        let path = root.path().join(name);
        std::fs::write(&path, "not a picture").unwrap();
        path
    };
    let top = |path: &Path| Saying::top_of(&artwork::decode(path, Kind::Grid, None).unwrap_err());
    let (png, svg) = (write("a.png"), write("a.svg"));
    let missing = root.path().join("b.svg");
    for (path, english) in [
        (&png, "failed to decode"),
        (&svg, "failed to parse"),
        (&missing, "failed to read"),
    ] {
        redrawn(&top(path), &format!("{english} {}", path.display()), &[]);
    }
    let bytes =
        |bytes: &[u8]| Saying::top_of(&artwork::decode_bytes(bytes, Kind::Grid).unwrap_err());
    redrawn(&bytes(b"junk"), "failed to decode the image", &[]);
    redrawn(&bytes(b"<svg><g>"), "failed to parse the SVG", &[]);
}

#[test]
fn a_launchs_progress_is_worded_when_its_drawn() {
    let step = |total| {
        WinetricksEvent::Progress(Step {
            verb: "gdiplus".into(),
            position: 1,
            total,
        })
    };
    for (status, english) in [
        (event_status(&LaunchEvent::AskingEpic), "Asking Epic..."),
        (event_status(&LaunchEvent::Starting), "Starting..."),
        (winetricks_status(&step(1)), "Installing gdiplus..."),
        (
            winetricks_status(&step(3)),
            "Installing gdiplus (1 of 3)...",
        ),
        (
            winetricks_status(&WinetricksEvent::Installing(vec![
                "gdiplus".into(),
                "corefonts".into(),
            ])),
            "Installing gdiplus, corefonts...",
        ),
    ] {
        redrawn(&status.unwrap(), english, &["gdiplus", "corefonts"]);
    }
}

/// `play`'s status as the panel holds it.
#[test]
fn the_panel_keeps_a_launchs_status_as_it_came() {
    let mut app = crate::tests::app();
    app.operation = Some(crate::Operation {
        name: "game".into(),
        kind: crate::OperationKind::Start,
        token: Some(Token::new()),
        cancelled: false,
        status: Saying::default(),
        install_done: None,
        installing: false,
        after_hook: false,
    });
    let status = |app: &crate::App| app.operation.as_ref().unwrap().status.clone();
    let _ = app.update(crate::Message::LaunchProgress(
        "game".into(),
        event_status(&LaunchEvent::Starting).unwrap(),
    ));
    redrawn(&status(&app), "Starting...", &[]);
    let _ = app.after_hook_phase("game".into(), Token::new());
    redrawn(&status(&app), "Running its after hook", &[]);
    let _ = app.cancel_start();
    redrawn(&status(&app), "Canceling...", &[]);
    let _ = app.cancel_start();
    redrawn(&status(&app), "Force stopping...", &[]);
}

/// The operation picks a form, since its name is an English word.
#[test]
fn a_busy_environment_names_its_work_in_the_language() {
    use wineo_core::operation::Operation;
    for (operation, word) in [
        (Operation::Create, "create"),
        (Operation::Remove, "remove"),
        (Operation::Winetricks, "winetricks"),
        (Operation::Configure, "configure"),
        (Operation::Launch, "launch"),
        (Operation::Install, "install"),
        (Operation::Cleanup, "cleanup"),
        (Operation::Snapshot, "snapshot"),
        (Operation::Copy, "copy"),
        (Operation::Trash, "trash"),
        (Operation::Migrate, "migrate"),
        (Operation::Update, "update"),
    ] {
        let busy = anyhow::Error::new(wineo_core::Error::Busy {
            subject: wineo_core::error::Subject::Environment("game".into()),
            holder: Some(operation),
            holder_label: operation.describe(),
        });
        redrawn(
            &crate::panel::PanelError::from_error(&busy).text,
            &format!("Environment is busy with {word}"),
            &[],
        );
    }
}
