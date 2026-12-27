//! GOG's errors, put together again in another language with what they hold.

use wineo_l10n::{find, with_catalog};

use super::folder::{FolderError, JournalKind};
use super::migrate::{Changed, MigrateError};
use super::package::PackageError;
use super::update::UpdateError;
use super::update::install::InstallError;
use super::update::windows::SetupError;
use crate::text::{Message, Text, text};

const PSEUDO: &str = "en-x-pseudo";

/// What `error` says in a language that has only `catalog`.
fn said(catalog: &'static str, error: impl Into<anyhow::Error>) -> String {
    let message = Message::of(&error.into());
    with_catalog(PSEUDO, catalog, || message.worded(find(PSEUDO).unwrap())).whole()
}

#[test]
fn a_folder_refusal_is_worded_with_what_it_names() {
    const OWN: &str = r#"
core-gog-folder-overlap = { $folder } OVER { $other } AT { $other_folder }
core-gog-game = GAME { $gog_id }
core-gog-folder-unreadable-at = NO STATE { $folder }: { $error }
core-gog-folder-state-gone = { $path } GONE
core-gog-folder-several = { $folders } FOR { $name }
core-list-comma = { " + " }
"#;
    assert_eq!(
        said(
            OWN,
            FolderError::Overlap {
                folder: "/a".into(),
                other: text!("core-gog-game", gog_id = 7),
                other_folder: "/a/b".into(),
            }
        ),
        "/a OVER GAME 7 AT /a/b"
    );
    assert_eq!(
        said(
            OWN,
            FolderError::UnreadableFolder {
                folder: "/a".into(),
                detail: text!("core-gog-folder-state-gone", path = "/s").into(),
            }
        ),
        "NO STATE /a: /s GONE"
    );
    assert_eq!(
        said(
            OWN,
            FolderError::SeveralFolders {
                name: "g".into(),
                folders: vec!["/a".into(), "/b".into()],
            }
        ),
        "/a + /b FOR g"
    );
}

#[test]
fn a_migration_refusal_is_worded_with_why() {
    const OWN: &str = r#"
core-gog-migrate-bad-task = { $info } TASK: { $detail }
core-gog-migrate-task-no-path = NO PATH
core-gog-migrate-changed = { $what ->
    [heroic] HEROIC
    [folder] FOLDER
   *[environment] ENVIRONMENT
}
"#;
    assert_eq!(
        said(
            OWN,
            MigrateError::BadPlayTask {
                info: "/i".into(),
                detail: text!("core-gog-migrate-task-no-path"),
            }
        ),
        "/i TASK: NO PATH"
    );
    for (what, own) in [
        (Changed::Heroic, "HEROIC"),
        (Changed::Folder, "FOLDER"),
        (Changed::Environment(None), "ENVIRONMENT"),
    ] {
        assert_eq!(said(OWN, MigrateError::Changed(what)), own);
    }
}

#[test]
fn a_package_refusal_is_worded_with_its_reason() {
    const OWN: &str = r#"
core-gog-package-invalid = BAD PACKAGE: { $reason }
core-gog-package-damaged = DAMAGED
"#;
    assert_eq!(
        said(
            OWN,
            PackageError::Invalid(text!("core-gog-package-damaged"))
        ),
        "BAD PACKAGE: DAMAGED"
    );
}

#[test]
fn an_update_or_install_refusal_is_worded_with_why() {
    const OWN: &str = r#"
core-gog-update-cant = { $name } STAYS: { $why }
core-gog-install-cant = { $title } NO: { $why }
core-gog-base-missing = NO BASE
core-gog-update-track-alone = TRACK ALONE
core-gog-setup-partway = { $label } HALF ({ $detail }) { $name }
core-gog-setup-exit-code = CODE { $code }
"#;
    let why = || text!("core-gog-base-missing");
    assert_eq!(
        said(
            OWN,
            UpdateError::NoInstaller {
                name: "g".into(),
                why: why(),
            }
        ),
        "g STAYS: NO BASE"
    );
    assert_eq!(
        said(
            OWN,
            UpdateError::CantCompare {
                name: "g".into(),
                why: why().into(),
            }
        ),
        "g STAYS: NO BASE"
    );
    assert_eq!(
        said(
            OWN,
            UpdateError::Options {
                why: text!("core-gog-update-track-alone"),
            }
        ),
        "TRACK ALONE"
    );
    assert_eq!(
        said(
            OWN,
            InstallError::NoInstaller {
                title: "G".into(),
                why: why(),
            }
        ),
        "G NO: NO BASE"
    );
    assert_eq!(
        said(
            OWN,
            SetupError::Partway {
                product: 1,
                label: Text::plain("G"),
                name: "g".into(),
                detail: text!("core-gog-setup-exit-code", code = 5).into(),
            }
        ),
        "G HALF (CODE 5) g"
    );
}

/// Every kind has words of its own, so none falls to another's.
#[test]
fn an_unfinished_operation_is_named_by_its_kind() {
    for (kind, word, command) in [
        (JournalKind::Install, "install", "import gog --game 7"),
        (JournalKind::Update, "update", "update g"),
        (JournalKind::Reinstall, "reinstall", "update g"),
        (JournalKind::Repair, "repair", "update g"),
    ] {
        let error = UpdateError::LaterRelease {
            name: "g".into(),
            kind,
            gog_id: 7,
        };
        assert_eq!(
            error.to_string(),
            format!("g has an unfinished GOG {word}. Finish it with `wineo {command}`.")
        );
    }
}

#[test]
fn a_folder_with_no_game_says_so() {
    assert_eq!(
        MigrateError::IdMismatch {
            folder: "/a".into(),
            expected: "10".into(),
            found: String::new(),
        }
        .to_string(),
        "/a doesn't hold a GOG game."
    );
    assert_eq!(
        MigrateError::StateOtherGame {
            folder: "/a".into(),
            gog_id: "10".into(),
            other: String::new(),
        }
        .to_string(),
        "/a doesn't hold the state of a GOG game."
    );
}
