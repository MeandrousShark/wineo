//! How the Heroic configs that list a game are told apart, pinned before
//! plan 0084 (see `crate::english_text`).

use super::*;
use crate::gog::migrate::heroic_note;

fn source(dir: &str, origin: HeroicOrigin) -> HeroicSource {
    HeroicSource {
        config_dir: dir.into(),
        origin,
        home: None,
    }
}

fn show(path: &Path) -> String {
    path.display().to_string()
}

#[test]
fn the_folders_a_game_is_listed_at_are_joined_by_count() {
    let native = source("/n", HeroicOrigin::Native);
    let flatpak = source("/f", HeroicOrigin::Flatpak);
    let explicit = source("/e", HeroicOrigin::Explicit);
    let text = |places: &[(&HeroicSource, &str)]| {
        let conflict = HeroicGogConflict {
            id: "10".to_owned(),
            places: places
                .iter()
                .map(|(source, folder)| (*source, PathBuf::from(folder)))
                .collect(),
        };
        conflict.places_text(show).to_string()
    };
    assert_eq!(text(&[]), "");
    assert_eq!(text(&[(&native, "/g/a")]), "/g/a (native Heroic)");
    assert_eq!(
        text(&[(&native, "/g/a"), (&flatpak, "/g/b")]),
        "/g/a (native Heroic) and /g/b (Flatpak Heroic)"
    );
    assert_eq!(
        text(&[(&native, "/g/a"), (&flatpak, "/g/b"), (&explicit, "/g/c")]),
        "/g/a (native Heroic), /g/b (Flatpak Heroic), and /g/c (Heroic)"
    );
}

#[test]
fn a_migration_says_which_heroic_it_reads() {
    let native = source("/n", HeroicOrigin::Native);
    let flatpak = source("/f", HeroicOrigin::Flatpak);
    let second = source("/f2", HeroicOrigin::Flatpak);
    let explicit = source("/e", HeroicOrigin::Explicit);
    let note = |used, also_listed_by: Vec<_>| {
        heroic_note(
            &HeroicGogEntry {
                source: used,
                game: HeroicGogGame {
                    id: "10".to_owned(),
                    title: "Game".to_owned(),
                    platform: Platform::Linux,
                    folder: "/g".into(),
                    version: String::new(),
                    language: "en-US".to_owned(),
                    build_id: None,
                    dlc: Vec::new(),
                },
                also_listed_by,
            },
            show,
        )
        .map(|note| note.to_string())
    };
    assert_eq!(note(&native, Vec::new()), None);
    assert_eq!(
        note(&native, vec![&flatpak]).unwrap(),
        "native (/n), also listed by Flatpak Heroic"
    );
    // Two of one kind need the folder.
    assert_eq!(
        note(&flatpak, vec![&second, &native]).unwrap(),
        "Flatpak (/f), also listed by Flatpak Heroic (/f2) and native Heroic"
    );
    assert_eq!(
        note(&explicit, vec![&native]).unwrap(),
        "Heroic (/e), also listed by native Heroic"
    );
}
