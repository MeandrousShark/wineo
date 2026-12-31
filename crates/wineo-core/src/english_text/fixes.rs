//! What each of validate's fixes says it does.

use super::each;
use crate::art::Kind;
use crate::components::Component;
use crate::deprecated::Config;
use crate::text::Text;
use crate::validate::{Fix, Note};

#[test]
fn every_fix_has_its_label_and_is_that_label_in_json() {
    let download = |component, version: Option<&str>| Fix::Download {
        component,
        version: version.map(Into::into),
    };
    let entry = |environment: &str, target: &str| {
        Fix::RemoveDesktopEntry(crate::desktop::Entry {
            environment: environment.into(),
            target: target.into(),
            name: "Game".into(),
            path: "/a/x.desktop".into(),
        })
    };
    let art = |target: Option<&str>| Fix::DropArtRecord {
        environment: "game".into(),
        target: target.map(Into::into),
        kind: Kind::Grid,
    };
    let game = || "game".into();
    let fixes = [
        (
            download(Component::Dxvk, Some("dxvk-2.7")),
            "Download DXVK dxvk-2.7",
        ),
        (
            download(Component::Vkd3d, None),
            "Download the latest vkd3d-proton",
        ),
        (
            Fix::InstallWinetricks {
                environment: game(),
            },
            "Install game's missing winetricks verbs",
        ),
        (
            Fix::CleanUpLostRun {
                environment: game(),
            },
            "Clean up game's lost run",
        ),
        (
            Fix::CleanUpInstaller {
                environment: game(),
            },
            "Clean up after game's unfinished installer",
        ),
        (
            Fix::RemoveStateDir {
                environment: game(),
            },
            "Remove game's leftover state",
        ),
        (entry("game", "game"), "Remove game's desktop entry"),
        (entry("game", "alt"), "Remove game's desktop entry for alt"),
        (
            Fix::RewriteDesktop {
                environment: game(),
            },
            "Rewrite game's desktop entries",
        ),
        (art(None), "Drop game's missing grid record"),
        (art(Some("alt")), "Drop game's missing grid record for alt"),
        (
            Fix::DropArtTarget {
                environment: game(),
                target: "alt".into(),
            },
            "Drop game's art records for alt",
        ),
        (
            Fix::RemoveStatsLog {
                environment: game(),
            },
            "Remove game's leftover play stats",
        ),
        (
            Fix::RecoverTrash { id: "ID".into() },
            "Recover interrupted trash entry ID",
        ),
        (
            Fix::DeleteTrashEntry { id: "ID".into() },
            "Delete unreadable trash entry ID",
        ),
        (
            Fix::RecoverSnapshot {
                environment: game(),
            },
            "Roll back game's interrupted snapshot restore",
        ),
        (
            Fix::ForgetGogFolder {
                folder: "/g/{a}".into(),
            },
            "Forget the deleted GOG folder /g/{a}",
        ),
        (
            Fix::ReleaseGogFolder {
                folder: "/g/a".into(),
                owner: game(),
            },
            "Clear game as the owner of /g/a",
        ),
        (
            Fix::RemoveGogFiles {
                key: "k".to_owned(),
                path: "/g/{a}".into(),
            },
            "Remove the leftover GOG files /g/{a}",
        ),
        (
            Fix::RenameDeprecatedKeys(Config::Global),
            "Rename the global config's deprecated keys",
        ),
        (
            Fix::RenameDeprecatedKeys(Config::Environment(game())),
            "Rename game's deprecated keys",
        ),
        (
            Fix::RenameDeprecatedKeys(Config::Template(game())),
            "Rename template game's deprecated keys",
        ),
        (
            Fix::RenameDeprecatedKeys(Config::Art(game())),
            "Rename game's deprecated art keys",
        ),
        (
            Fix::RepairLibrary,
            "Repair library.toml, keeping a copy of the original",
        ),
        (
            Fix::RemoveStrayLibraryEntries,
            "Remove library.toml entries for environments that don't exist",
        ),
    ];
    for (fix, expected) in &fixes {
        assert_eq!(fix.label().to_string(), *expected);
        assert_eq!(serde_json::to_value(fix).unwrap(), *expected);
    }
    each(fixes);
    each([(Note::Warning(Text::plain("one\ntwo").into()), "one\ntwo")]);
}
