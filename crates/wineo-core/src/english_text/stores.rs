//! Epic's and Steam's sentences, in each form.

use std::path::PathBuf;

use super::each;
use crate::epic::game::{GameError, Work};
use crate::epic::install::{InstallError, Stale, Unavailable};
use crate::epic::update::UpdateError;
use crate::epic::{self, Version};
use crate::text::Text;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn unfinished_epic_work_says_how_to_finish_it() {
    let unfinished = |name: Option<&str>, work| GameError::Unfinished {
        name: name.map(Into::into),
        app: "Dlc Game".into(),
        folder: "/g/Dlc Game".into(),
        work,
    };
    let owned = |work| unfinished(Some("game"), work);
    each([
        (
            owned(Work::Install),
            "game's Epic install didn't finish. Finish it with wineo import epic --game Dlc Game.",
        ),
        (
            owned(Work::Update),
            "game's game folder is mid-update. Finish it with wineo update game.",
        ),
        (
            owned(Work::Repair),
            "game's game folder is mid-repair. Finish it with wineo update game --repair.",
        ),
        (
            owned(Work::Unknown),
            "game's game folder has Epic work that didn't finish. Repair it with wineo update game --repair.",
        ),
        (
            unfinished(None, Work::Install),
            "Epic game Dlc Game's install in /g/Dlc Game didn't finish. Finish it with wineo import epic --game Dlc Game.",
        ),
        (
            unfinished(None, Work::Update),
            "Epic game Dlc Game's folder /g/Dlc Game is mid-update. Finish it from the environment that owns it.",
        ),
        (
            unfinished(None, Work::Repair),
            "Epic game Dlc Game's folder /g/Dlc Game is mid-repair. Finish it from the environment that owns it.",
        ),
        (
            unfinished(None, Work::Unknown),
            "Epic game Dlc Game's folder /g/Dlc Game is mid-update. Finish it from the environment that owns it.",
        ),
    ]);
}

#[test]
fn an_epic_game_in_use_names_who_runs_from_it() {
    let in_use = |holders: &[&str], work| GameError::InUse {
        label: Text::plain("game"),
        holders: strings(holders),
        work,
    };
    let busy = |work| GameError::Busy {
        label: Text::plain("game"),
        work,
    };
    each([
        (
            in_use(&[], Work::Update),
            "Something else is using game's game folder. Try again once it's done.",
        ),
        (
            in_use(&["b"], Work::Install),
            "b is running from this game folder. Stop it before installing game.",
        ),
        (
            in_use(&["b", "a"], Work::Update),
            "b and a are running from this game folder. Stop them before updating game.",
        ),
        (
            in_use(&["b", "a", "c"], Work::Repair),
            "b, a, and c are running from this game folder. Stop them before repairing game.",
        ),
        (
            in_use(&["b"], Work::Unknown),
            "b is running from this game folder. Stop it before updating game.",
        ),
        (busy(Work::Install), "game's Epic game is being installed."),
        (busy(Work::Update), "game's Epic game is being updated."),
        (busy(Work::Repair), "game's Epic game is being repaired."),
        (busy(Work::Unknown), "game's Epic game is being updated."),
    ]);
}

#[test]
fn removing_an_epic_game_mid_work_offers_both_ways_on() {
    let mid = |work| GameError::RemoveMidWork {
        name: "game".into(),
        work,
    };
    each([
        (
            mid(Work::Update),
            "game is mid-update. Finish it with wineo update game, or remove it anyway with --force.",
        ),
        (
            mid(Work::Repair),
            "game is mid-repair. Finish it with wineo update game --repair, or remove it anyway with --force.",
        ),
        (
            mid(Work::Unknown),
            "game is mid-update. Finish it with wineo update game, or remove it anyway with --force.",
        ),
        (
            GameError::RemoveMidInstall {
                name: "game".into(),
                app: "App".into(),
            },
            "game's Epic install didn't finish. Finish it with wineo import epic --game App, or remove it anyway with --force.",
        ),
        (
            GameError::RecordMissing {
                name: "game".into(),
                app: "App".into(),
            },
            "game's Epic record is missing. Repair it with wineo update game --repair.",
        ),
        (
            GameError::Unreadable {
                name: Text::plain("game"),
                detail: Text::plain("one\ntwo").into(),
            },
            "game's Epic record can't be checked: one\ntwo.",
        ),
        (
            GameError::Invalid {
                detail: Text::plain("why").into(),
            },
            "why",
        ),
        (
            GameError::Taken {
                name: "game".into(),
                app: "App".into(),
                other: "other".into(),
            },
            "game's Epic game App belongs to other now.",
        ),
        (GameError::Canceled, "Canceled."),
    ]);
}

#[test]
fn a_refused_epic_install_says_why() {
    let unavailable = |why| InstallError::Unavailable {
        title: "Game".into(),
        why,
    };
    let folder = || PathBuf::from("/g/a");
    each([
        (
            InstallError::Portable,
            "Epic games live in the host library. Run this without --portable.",
        ),
        (
            InstallError::NotOwned { app: "App".into() },
            "App isn't one of your Epic games. See wineo import epic --list.",
        ),
        (
            unavailable(Unavailable::ThirdParty),
            "Game can't be installed: another launcher manages it.",
        ),
        (
            unavailable(Unavailable::NoWindowsBuild),
            "Game can't be installed: Epic has no Windows build of it.",
        ),
        (
            unavailable(Unavailable::NeedsLinking),
            "Game can't be installed: it needs an account at another launcher.",
        ),
        (
            InstallError::Downloaded {
                app: "App".into(),
                folder: folder(),
            },
            "Epic game App is already downloaded in /g/a, and no environment owns it. Restore its environment with wineo restore, or forget it with wineo import epic --forget App.",
        ),
        (
            InstallError::ResumeElsewhere {
                title: "Game".into(),
                folder: folder(),
            },
            "Game's install didn't finish, so --game finishes it in /g/a. Leave out --dir.",
        ),
        (
            InstallError::NotEmpty { folder: folder() },
            "/g/a already exists and isn't empty.",
        ),
        (
            InstallError::Overlap {
                folder: folder(),
                other: "Other".into(),
                other_folder: "/g".into(),
            },
            "/g/a overlaps Epic game Other's folder /g.",
        ),
        (
            InstallError::Changed {
                what: Stale::Folder("The game folder".into()),
            },
            "The game folder changed since the install was planned; plan it again.",
        ),
        (
            InstallError::Check {
                label: "Game".into(),
                detail: Text::plain("why").into(),
            },
            "Legendary didn't install Game: why.",
        ),
        (InstallError::Canceled { marked: true }, "Canceled."),
        (InstallError::Canceled { marked: false }, "Canceled."),
        (
            InstallError::NoRecord { app: "App".into() },
            "wineo has no record of Epic game App.",
        ),
        (
            InstallError::Owned {
                app: "App".into(),
                name: "game".into(),
            },
            "Epic game App belongs to game, so it can't be forgotten.",
        ),
        (
            InstallError::Trashed {
                app: "App".into(),
                name: "game".into(),
            },
            "Epic game App belongs to game in the trash, so it can't be forgotten. Restore it with wineo restore, or remove it for good with wineo prune.",
        ),
        (
            InstallError::NeedsLegendary { app: "App".into() },
            "Forgetting Epic game App needs Legendary, to drop its own record of it.",
        ),
        (
            InstallError::Running {
                title: "Game".into(),
            },
            "Another install of Game is running. Try again once it's done.",
        ),
    ]);
}

#[test]
fn a_refused_epic_update_says_why() {
    each([
        (
            UpdateError::NotEpic {
                name: "game".into(),
            },
            "game doesn't track an Epic game.",
        ),
        (
            UpdateError::Unloadable {
                name: "game".into(),
            },
            "game names an Epic game, but its config can't be read.",
        ),
        (
            UpdateError::NotOwned {
                name: "game".into(),
                app: "App".into(),
            },
            "Epic doesn't list App among your games, so game can't be updated. See wineo import epic --list.",
        ),
        (
            UpdateError::NoWindowsBuild {
                name: "game".into(),
                title: "Game".into(),
            },
            "Epic has no Windows build of Game now, so game can't be updated.",
        ),
        (
            UpdateError::NotInLegendary {
                name: "game".into(),
                app: "App".into(),
            },
            "Legendary has no record of game's Epic game App either, so its record can't be rebuilt.",
        ),
        (
            UpdateError::BadFolder {
                name: "game".into(),
                folder: "/g/a".into(),
                why: Text::plain("why").into(),
            },
            "Legendary records game's Epic game in /g/a, which isn't a folder wineo can use: why.",
        ),
        (
            UpdateError::Check {
                verb: "repair",
                label: "Game".into(),
                detail: Text::plain("why").into(),
            },
            "Legendary didn't repair Game: why.",
        ),
        (
            UpdateError::NeedsCheck {
                name: "game".into(),
            },
            "Legendary wants to check game's game files before it updates them. Repair it first with wineo update game --repair.",
        ),
        (
            UpdateError::Changed {
                what: Stale::Folder("game".into()),
            },
            "game changed since this was planned; run it again.",
        ),
        (UpdateError::Canceled { marked: true }, "Canceled."),
    ]);
}

#[test]
fn legendarys_own_troubles() {
    let rejected = |detail: Option<&str>| epic::Error::LoginRejected {
        detail: detail.map(Into::into),
    };
    each([
        (
            rejected(None),
            "Epic didn't accept that login. Log in again and paste the new code.",
        ),
        (
            rejected(Some("the code expired")),
            "Epic didn't accept that login (the code expired). Log in again and paste the new code.",
        ),
        (
            epic::Error::Mismatch {
                version: "0.21.1".into(),
            },
            "Couldn't get Legendary 0.21.1: the download doesn't match what this wineo expects.\nInstall Legendary yourself and set [epic] legendary, or update wineo.",
        ),
        (
            epic::Error::Gone {
                version: "0.21.1".into(),
            },
            "Couldn't get Legendary 0.21.1: the download is no longer there.\nInstall Legendary yourself and set [epic] legendary, or update wineo.",
        ),
        (
            epic::Error::Short {
                version: "0.21.1".into(),
                received: 1,
                size: 12_345_678,
            },
            "Couldn't get Legendary 0.21.1: the download ended after 1 of 12345678 bytes.",
        ),
        (
            epic::Error::Short {
                version: "0.21.1".into(),
                received: 0,
                size: 1,
            },
            "Couldn't get Legendary 0.21.1: the download ended after 0 of 1 byte.",
        ),
        (
            epic::Error::Failed {
                command: "list".into(),
                detail: Text::plain("exit code 1: [cli] ERROR: {no}"),
            },
            "`legendary list` failed: exit code 1: [cli] ERROR: {no}",
        ),
        (
            epic::Error::TimedOut {
                command: "status".into(),
                seconds: 1,
            },
            "`legendary status` didn't finish in 1 second.",
        ),
        (
            epic::Error::Output {
                command: "list".into(),
                problem: Text::plain("game 0 has no title"),
            },
            "Couldn't read what `legendary list` printed: game 0 has no title.",
        ),
        (
            epic::Error::Setting {
                shown: "~/l".into(),
                reason: Text::plain("it isn't executable").into(),
            },
            "[epic] legendary is set to ~/l, which can't be used: it isn't executable.",
        ),
        (
            epic::Error::SettingTooOld {
                shown: "~/l".into(),
                found: Version::new(0, 20, 34),
            },
            "[epic] legendary is set to ~/l, which is Legendary 0.20.34. wineo needs 0.21.1 or newer.",
        ),
        (
            epic::Error::Owned(Box::new(epic::Error::LoggedOut)),
            "Couldn't get owned Epic games: Not logged in to Epic. Log in with wineo import epic --login.",
        ),
    ]);
    // It holds the failure as text, so the chain doesn't say it again.
    assert_eq!(
        crate::error::chain(&epic::Error::Owned(Box::new(epic::Error::Python))),
        "Couldn't get owned Epic games: Epic needs Python 3.10 or newer to run Legendary."
    );
}

#[test]
fn an_older_legendary_on_path_is_named() {
    use crate::epic::legendary::Missing;
    let missing = |older_on_path| Missing { older_on_path }.older_line();
    assert!(missing(None).is_none());
    assert_eq!(
        missing(Some(("/usr/bin/legendary".into(), Version::new(0, 20, 34))))
            .unwrap()
            .to_string(),
        "The legendary on PATH (/usr/bin/legendary) is 0.20.34, older than 0.21.1."
    );
}

#[test]
fn added_art_is_listed_poster_first() {
    use crate::art::Kind;
    let report = |art: &[Kind], steamgriddb: &[Kind]| {
        epic::art::Report {
            art: art.to_vec(),
            steamgriddb: steamgriddb.to_vec(),
            notes: Vec::new(),
        }
        .lines()
        .iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
    };
    assert!(report(&[], &[]).is_empty());
    assert_eq!(
        report(&[Kind::Logo, Kind::Grid], &[Kind::Icon]),
        [
            "Added Epic art: poster, logo.",
            "Added SteamGridDB art: icon."
        ]
    );
    assert_eq!(
        report(&[], &[Kind::Icon, Kind::Logo, Kind::Hero, Kind::Grid]),
        ["Added SteamGridDB art: poster, hero, logo, icon."]
    );
}

#[test]
fn steams_answers() {
    use crate::steam::api::ApiError;
    use crate::steam_install::Outcome;
    each([
        (ApiError::Connect, "can't reach Steam"),
        (ApiError::Timeout, "Steam didn't answer in time"),
        (ApiError::Request, "the request to Steam failed"),
        (ApiError::Rejected, "Steam rejected the Web API key"),
        (ApiError::Status(429), "Steam answered with status 429"),
        (ApiError::Body, "Steam's answer couldn't be read"),
        (ApiError::TooLarge, "Steam's answer is too large"),
        (ApiError::Json, "Steam's answer isn't valid JSON"),
    ]);
    let note = |outcome: Outcome| outcome.note().map(|note| note.to_string());
    assert_eq!(note(Outcome::Opened), None);
    assert_eq!(
        note(Outcome::AlreadyInstalled).unwrap(),
        "Already installed."
    );
    assert_eq!(
        note(Outcome::AlreadyInstalling("game".into())).unwrap(),
        "Steam is already installing game."
    );
    assert_eq!(note(Outcome::NotInstalled).unwrap(), "Not installed.");
}
