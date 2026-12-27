//! The refusals with one form, which `errors`, `gog`, and `stores` leave out.

use std::path::Path;

use super::each;
use crate::error::{Error, chain};
use crate::gog::folder::{FolderError, JournalKind};
use crate::gog::migrate::MigrateError;
use crate::gog::package::PackageError;
use crate::gog::update::UpdateError;
use crate::gog::update::galaxy::GalaxyError;
use crate::gog::update::install::InstallError;
use crate::gog::update::windows::SetupError;
use crate::text::Text;

/// The longest id GOG could give.
const LONG: u64 = u64::MAX;

#[test]
fn a_file_wineo_cant_read_names_it_and_leaves_the_reason_to_its_source() {
    let path = || Path::new("/c/a {b}.toml").to_owned();
    let syntax = || Box::new(toml::from_str::<toml::Table>("a = [\n").unwrap_err());
    let edit = "a = [\n".parse::<toml_edit::DocumentMut>().unwrap_err();
    let config = Error::ConfigSyntax {
        path: path(),
        source: syntax(),
    };
    let reason = "TOML parse error at line 1, column 6\n  |\n1 | a = [\n  |      ^\nunclosed array, expected `]`\n";
    assert_eq!(config.to_string(), "invalid config /c/a {b}.toml");
    assert_eq!(
        chain(&config),
        format!("invalid config /c/a {{b}}.toml: {reason}")
    );
    let config = Error::ConfigParse {
        path: path(),
        source: Box::new(edit),
    };
    assert_eq!(config.to_string(), "invalid config /c/a {b}.toml");
    assert_eq!(
        chain(&config),
        format!("invalid config /c/a {{b}}.toml: {reason}")
    );
    let state = Error::StateSyntax {
        path: path(),
        source: syntax(),
    };
    assert_eq!(state.to_string(), "invalid state file /c/a {b}.toml");
    assert_eq!(
        chain(&state),
        format!("invalid state file /c/a {{b}}.toml: {reason}")
    );
    let icon = Error::IconDecode {
        path: "/c/a.png".into(),
        source: Box::new(image::ImageError::IoError(
            std::io::Error::from_raw_os_error(2),
        )),
    };
    assert_eq!(
        icon.to_string(),
        "/c/a.png could not be decoded as an image"
    );
    assert_eq!(
        chain(&icon),
        "/c/a.png could not be decoded as an image: No such file or directory (os error 2)"
    );
}

/// These hold a whole sentence of another function's.
#[test]
fn a_sentence_held_whole_is_shown_as_it_is() {
    use crate::edit::EditError;
    use crate::epic::launch::LaunchError;
    use crate::heroic_import::PlanError;
    let text = "one: {two}\n`three`";
    each([
        (Error::InvalidPresetName(Text::plain(text)), text),
        (Error::OtherCrossOver(Text::plain(text)), text),
    ]);
    each([
        (EditError::Managed(Text::plain(text)), text),
        (EditError::InvalidList(Text::plain(text)), text),
        (EditError::Refused(Text::plain(text)), text),
    ]);
    each([
        (PlanError::InvalidArguments(Text::plain(text)), text),
        (PlanError::Blocked(Text::plain(text).into()), text),
    ]);
    each([(LaunchError::NeedsEpic(Text::plain(text)), text)]);
}

#[test]
fn epics_refusals() {
    use crate::epic;
    each([
        (
            epic::Error::Unsupported,
            "wineo can't download Legendary for this machine. Install Legendary yourself and set [epic] legendary.",
        ),
        (
            epic::Error::StillLoggedIn {
                account: "me {1}".into(),
            },
            "Couldn't log out of Epic: Legendary still has me {1} logged in.",
        ),
        (
            epic::Error::NotACode,
            "That isn't an Epic login code. Paste the code, or the whole page Epic showed.",
        ),
        (
            epic::Error::HostOnly,
            "Epic games live in the host library. Run this without --portable.",
        ),
    ]);
    each([(
        epic::art::ArtError::OtherGame {
            name: "game".into(),
            app: "App".into(),
        },
        "game doesn't run Epic game App.",
    )]);
    each([(
        epic::launch::LaunchError::Outside {
            name: "game".into(),
        },
        "Legendary names a program outside game's game folder.",
    )]);
}

#[test]
fn heroics_refusals() {
    use crate::heroic_import::{ApplyError, PlanError};
    use crate::settings::CheckError;
    each([(
        ApplyError::SourceChanged,
        "Heroic settings changed while they were being reviewed; inspect the game again",
    )]);
    each([
        (
            PlanError::EmptyExecutable,
            "Executable path cannot be empty",
        ),
        (
            PlanError::EmptyDesktopName,
            "Enter a name for the desktop entry",
        ),
        (
            PlanError::EnvironmentFormat,
            "environment entries must use KEY=VALUE",
        ),
        (
            PlanError::EnvironmentName("1 A".into()),
            "invalid environment variable name `1 A`",
        ),
        (
            PlanError::ManagedEnvironment("WINEPREFIX".into()),
            "WINEPREFIX is managed by wineo and cannot be imported",
        ),
    ]);
    each([(
        CheckError::RunnerKindMismatch {
            current: "a".into(),
            changed: "b".into(),
            kind: "Wine".into(),
        },
        "runner layouts are not compatible",
    )]);
}

#[test]
fn gog_account_and_art_refusals() {
    use crate::gog::account::AccountError;
    use crate::gog::extras::ExtrasError;
    each([
        (
            AccountError::CodeRejected,
            "GOG didn't accept that login. Log in again and paste the new address.",
        ),
        (
            AccountError::Switched,
            "Another GOG account logged in while this was running. Try again.",
        ),
    ]);
    each([(
        ExtrasError::OtherGame {
            name: "game".into(),
            gog_id: LONG,
        },
        "game doesn't run GOG game 18446744073709551615.",
    )]);
}

#[test]
fn gog_folder_refusals() {
    let name = || "game".into();
    let folder = || Path::new("/g/a").to_owned();
    each([
        (
            FolderError::RemoveMidUpdate { name: name() },
            "game is mid-update. Finish it with wineo update game, or remove it anyway with --force.",
        ),
        (
            FolderError::UnsetMidUpdate { name: name() },
            "game is mid-update. Finish it with wineo update game.",
        ),
        (
            FolderError::UnsetMidInstall {
                name: name(),
                gog_id: LONG,
            },
            "game's GOG install didn't finish. Finish it with wineo import gog --game 18446744073709551615.",
        ),
        (
            FolderError::OwnedByOther {
                folder: folder(),
                owner: "other".into(),
            },
            "/g/a belongs to other.",
        ),
        (FolderError::NoState(folder()), "No GOG state for /g/a."),
        (
            FolderError::Updating {
                name: Text::plain("game"),
            },
            "game's game folder is being updated.",
        ),
        (
            FolderError::MidUpdate { name: name() },
            "game's game folder is mid-update. Finish it with wineo update game.",
        ),
        (
            FolderError::OwnerlessMidUpdate { gog_id: 10 },
            "GOG game 10's folder is mid-update. Migrate it again with wineo import gog --game 10 and finish it.",
        ),
        (
            FolderError::UnfinishedInstall {
                name: name(),
                gog_id: 10,
            },
            "game's GOG install didn't finish. Install GOG game 10 again as game to finish it.",
        ),
        (
            FolderError::Tracked { folder: folder() },
            "/g/a is already a GOG game folder. Forget it with wineo import gog --forget /g/a first.",
        ),
        (
            FolderError::UnreadableFolder {
                folder: folder(),
                detail: Text::plain("one\ntwo").into(),
            },
            "The GOG state for /g/a can't be checked: one\ntwo.",
        ),
    ]);
}

#[test]
fn gog_migration_refusals() {
    let folder = || Path::new("/g/a").to_owned();
    each([
        (
            MigrateError::Portable,
            "GOG games live in the host library. Run this without --portable.",
        ),
        (
            MigrateError::MissingFolder(folder()),
            "Heroic's game folder /g/a doesn't exist.",
        ),
        (
            MigrateError::MissingInfo {
                folder: folder(),
                file: "goggame-10.info".into(),
            },
            "/g/a has no goggame-10.info.",
        ),
        (
            MigrateError::IdMismatch {
                folder: folder(),
                expected: "10".into(),
                found: "11".into(),
            },
            "/g/a holds GOG game 11, not 10.",
        ),
        (
            MigrateError::NoPlayTask { info: folder() },
            "/g/a names no game to launch.",
        ),
        (
            MigrateError::BadPlayTask {
                info: folder(),
                detail: Text::plain("why"),
            },
            "/g/a has a play task wineo can't use: why.",
        ),
        (
            MigrateError::OtherGame {
                name: "game".into(),
                gog_id: "10".into(),
                other: "11".into(),
            },
            "game runs GOG game 11, not 10.",
        ),
        (
            MigrateError::StateOtherGame {
                folder: folder(),
                gog_id: "10".into(),
                other: "11".into(),
            },
            "/g/a holds the state of GOG game 11, not 10.",
        ),
        (MigrateError::NeedsRunner, "A Windows game needs a runner."),
        (
            MigrateError::PrefixCopied,
            "A migrated game keeps Heroic's prefix where it is.",
        ),
    ]);
}

#[test]
fn gog_update_and_install_refusals() {
    let name = || "game".into();
    let title = || "Game".into();
    each([
        (
            UpdateError::NotTracked { name: name() },
            "game doesn't track a GOG game.",
        ),
        (
            UpdateError::LaterRelease {
                name: name(),
                kind: JournalKind::Repair,
                gog_id: 7,
            },
            "game has an unfinished GOG repair. Finish it with `wineo update game`.",
        ),
        (
            UpdateError::NoInstaller {
                name: name(),
                why: Text::plain("why."),
            },
            "game can't be updated: why.",
        ),
    ]);
    each([
        (
            InstallError::NoInstaller {
                title: title(),
                why: Text::plain("why."),
            },
            "Game can't be installed: why.",
        ),
        (
            InstallError::PendingElsewhere {
                name: name(),
                folder: "/g/a".into(),
            },
            "game's install in /g/a didn't finish. Install it again there to finish it.",
        ),
        (
            InstallError::GalaxyPending { name: name() },
            "game's Galaxy install didn't finish. Install it again to finish it.",
        ),
    ]);
    each([
        (
            PackageError::UnsupportedScript,
            "This GOG package has a setup script wineo doesn't support.",
        ),
        (
            PackageError::NoSpace {
                needed: 1536,
                free: 0,
                place: "~/Games".into(),
            },
            "Not enough space: needs 1.5 KiB, 0 B free on ~/Games.",
        ),
    ]);
    each([
        (
            SetupError::NoGraphicalSession,
            "Installing a Windows game needs a graphical session. Run this from your desktop.",
        ),
        (
            SetupError::NoSetupProgram {
                label: Text::plain("Game"),
                count: 1000,
            },
            "Game's Windows installer has 1000 setup programs, so wineo can't tell which to run.",
        ),
        (
            SetupError::NoSpace {
                needed: 1536,
                free: 0,
                place: "~/Games".into(),
            },
            "Not enough space: needs about 1.5 KiB (an estimate, twice the installers' size), 0 B free on ~/Games.",
        ),
        (
            SetupError::NotStarted {
                product: 1,
                label: Text::plain("Game"),
                code: -1,
                wizard: true,
            },
            "Game's installer stopped before installing anything (exit code -1).",
        ),
        (
            SetupError::Partway {
                product: 1,
                label: Text::plain("Game"),
                name: name(),
                detail: Text::plain("exit code 3").into(),
            },
            "Game's installer stopped partway (exit code 3). Finish it with wineo update game.",
        ),
    ]);
}

#[test]
fn galaxys_refusals() {
    let title = || "Game".into();
    let name = || "game".into();
    each([
        (
            GalaxyError::NotWindows,
            "Galaxy builds are only for Windows games.",
        ),
        (
            GalaxyError::NoBuild { title: title() },
            "GOG lists no Galaxy build of Game that wineo can install.",
        ),
        (
            GalaxyError::NoLanguage {
                title: title(),
                build: "55".into(),
                language: "de-DE".into(),
            },
            "Game's build 55 has no files in de-DE or English.",
        ),
        (
            GalaxyError::InstallerPending { name: name() },
            "game's install didn't finish. Install it again from its offline installer to finish it.",
        ),
        (
            GalaxyError::BuildGone {
                title: title(),
                build: "55".into(),
                name: name(),
            },
            "GOG no longer lists build 55 of Game. Run wineo update game to move to the latest.",
        ),
        (
            GalaxyError::BuildUnknown {
                title: title(),
                name: name(),
            },
            "The installed build of Game isn't known. Run wineo update game to move to the latest.",
        ),
        (
            GalaxyError::Refused {
                title: title(),
                branch: "beta".into(),
            },
            "GOG lists no branch beta for Game, or refused its password.",
        ),
        (
            GalaxyError::PinGone {
                title: title(),
                build: "55".into(),
                name: name(),
            },
            "GOG no longer lists build 55 of Game, which game is pinned to. Run wineo update game --latest to follow its branch again.",
        ),
        (
            GalaxyError::Unfinished { name: name() },
            "game has an unfinished GOG operation, so it can't change its branch or build yet.",
        ),
    ]);
}
