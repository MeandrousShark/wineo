//! Epic's errors and notes, put together again in another language with what
//! they hold, and the English of the forms that no other test shows.

use super::art::ArtError;
use super::game::{GameError, Work};
use super::install::{InstallError, Stale, Unavailable};
use super::launch::LaunchError;
use super::update::UpdateError;
use super::{Error, mistyped};
use crate::text::{Message, Text, said_in, text};

fn said(catalog: &'static str, error: impl Into<anyhow::Error>) -> String {
    said_in(catalog, Message::of(&error.into()))
}

#[test]
fn a_legendary_failure_is_worded_with_what_it_holds() {
    const OWN: &str = r#"
core-epic-setting-unusable = SET { $path }: { $reason }
core-epic-setting-missing = NOTHING
core-epic-command-output = PRINTED { $command }: { $problem }
core-epic-output-field = { $kind ->
    [list] LIST { $field }
    [object] OBJECT { $field }
   *[text] TEXT { $field }
}
core-epic-owned-failed = OWNED { $error }
core-epic-logged-out = OUT
core-error-canceled = STOPPED
"#;
    assert_eq!(
        said(
            OWN,
            Error::Setting {
                shown: "~/l".into(),
                reason: text!("core-epic-setting-missing").into(),
            }
        ),
        "SET ~/l: NOTHING"
    );
    for (kind, own, english) in [
        ("list", "LIST f", "`f` is missing or isn't a list"),
        ("object", "OBJECT f", "`f` is missing or isn't an object"),
        ("text", "TEXT f", "`f` is missing or isn't text"),
    ] {
        let problem = mistyped("f", kind);
        assert_eq!(problem.to_string(), english);
        let error = Error::Output {
            command: "list".into(),
            problem,
        };
        assert_eq!(said(OWN, error), format!("PRINTED list: {own}"));
    }
    assert_eq!(
        said(OWN, Error::Owned(Box::new(Error::LoggedOut))),
        "OWNED OUT"
    );
}

#[test]
fn a_game_refusal_is_worded_with_what_it_names() {
    const OWN: &str = r#"
core-epic-game = GAME { $app }
core-epic-busy = { $work ->
    [install] { $name } INSTALLS
    [repair] { $name } REPAIRS
   *[update] { $name } UPDATES
}
core-epic-record-unreadable = { $name } CAN'T: { $error }
core-epic-record-gone = { $path } GONE
core-gog-folder-in-use = { $action ->
    [install] { $holders } STOPS INSTALLING { $name }
    [repair] { $holders } STOPS REPAIRING { $name }
   *[update] { $holders } STOPS UPDATING { $name }
}
core-list-comma = { " " }
core-list-last-and = { " + " }
core-list-and = { " + " }
"#;
    let label = || text!("core-epic-game", app = "A");
    for (work, being, stops) in [
        (Work::Install, "INSTALLS", "INSTALLING"),
        (Work::Repair, "REPAIRS", "REPAIRING"),
        (Work::Update, "UPDATES", "UPDATING"),
        (Work::Unknown, "UPDATES", "UPDATING"),
    ] {
        let busy = GameError::Busy {
            label: label(),
            work,
        };
        assert_eq!(said(OWN, busy), format!("GAME A {being}"));
        let in_use = GameError::InUse {
            label: label(),
            holders: vec!["one".into(), "two".into()],
            work,
        };
        assert_eq!(said(OWN, in_use), format!("one + two STOPS {stops} GAME A"));
    }
    let gone = || Message::from(text!("core-epic-record-gone", path = "/r"));
    let unreadable = GameError::Unreadable {
        name: Text::plain("fowl"),
        detail: gone(),
    };
    assert_eq!(said(OWN, unreadable), "fowl CAN'T: /r GONE");
    // It has no words of its own.
    assert_eq!(said(OWN, GameError::Invalid { detail: gone() }), "/r GONE");
}

#[test]
fn an_install_or_update_that_fails_is_worded_with_why() {
    const OWN: &str = r#"
core-epic-install-unavailable = NOT { $title }: { $why }
core-epic-unavailable-third-party = ELSEWHERE
core-epic-check-failed = { $work ->
    [install] INSTALL { $label }: { $detail }
    [repair] REPAIR { $label }: { $detail }
   *[update] UPDATE { $label }: { $detail }
}
core-epic-check-interrupted = STOPPED
core-epic-update-bad-folder = { $name } IN { $folder }: { $why }
core-epic-update-overlaps = OVER { $other } AT { $folder }
core-epic-art-other-game = { $name } ISN'T { $app }
core-epic-launch-outside = { $name } OUTSIDE
"#;
    let unavailable = InstallError::Unavailable {
        title: "T".into(),
        why: Unavailable::ThirdParty,
    };
    assert_eq!(said(OWN, unavailable), "NOT T: ELSEWHERE");
    assert_eq!(said(OWN, Unavailable::ThirdParty), "ELSEWHERE");
    let detail = || Message::from(text!("core-epic-check-interrupted"));
    let install = InstallError::Check {
        label: "T".into(),
        detail: detail(),
    };
    assert_eq!(said(OWN, install), "INSTALL T: STOPPED");
    for (verb, own, english) in [
        (
            "install",
            "INSTALL T: STOPPED",
            "Legendary didn't install T: it was interrupted.",
        ),
        (
            "repair",
            "REPAIR T: STOPPED",
            "Legendary didn't repair T: it was interrupted.",
        ),
        (
            "update",
            "UPDATE T: STOPPED",
            "Legendary didn't update T: it was interrupted.",
        ),
    ] {
        let error = UpdateError::Check {
            verb,
            label: "T".into(),
            detail: detail(),
        };
        assert_eq!(error.to_string(), english);
        assert_eq!(said(OWN, error), own);
    }
    let bad = UpdateError::BadFolder {
        name: "g".into(),
        folder: "/a".into(),
        why: text!("core-epic-update-overlaps", other = "B", folder = "/a/b").into(),
    };
    assert_eq!(said(OWN, bad), "g IN /a: OVER B AT /a/b");
    let other = ArtError::OtherGame {
        name: "g".into(),
        app: "A".into(),
    };
    assert_eq!(said(OWN, other), "g ISN'T A");
    let outside = LaunchError::Outside { name: "g".into() };
    assert_eq!(said(OWN, outside), "g OUTSIDE");
}

#[test]
fn what_changed_since_a_plan_is_named_by_what_it_is() {
    const OWN: &str = r#"
core-epic-install-changed = { $what ->
    [record] RECORD { $name }
    [prefix] PREFIX { $name }
    [environment] ENVIRONMENT { $name }
   *[folder] FOLDER { $name }
}
core-epic-update-changed = { $what ->
    [record] RECORD { $name }
    [prefix] PREFIX { $name }
    [environment] ENVIRONMENT { $name }
   *[folder] FOLDER { $name }
}
"#;
    for (what, named, own) in [
        (
            Stale::Record("A".into()),
            "Epic game A's record",
            "RECORD A",
        ),
        (Stale::Prefix("g".into()), "g's prefix", "PREFIX g"),
        (
            Stale::Environment("g".into()),
            "environment g",
            "ENVIRONMENT g",
        ),
        (Stale::Folder("/a".into()), "/a", "FOLDER /a"),
    ] {
        let install = InstallError::Changed { what: what.clone() };
        assert_eq!(
            install.to_string(),
            format!("{named} changed since the install was planned; plan it again.")
        );
        assert_eq!(said(OWN, install), own);
        let update = UpdateError::Changed { what };
        assert_eq!(
            update.to_string(),
            format!("{named} changed since this was planned; run it again.")
        );
        assert_eq!(said(OWN, update), own);
    }
}
