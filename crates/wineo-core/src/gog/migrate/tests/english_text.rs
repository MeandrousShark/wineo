//! How a move from Heroic shows a folder wineo has a record of already, pinned
//! before plan 0084 (see `crate::english_text`).

use super::*;

#[test]
fn a_folders_kept_record_says_whether_an_update_was_interrupted() {
    let kept = |journal: bool| {
        let mut fx = Fixture::new();
        let folder = fx.rimworld();
        fx.native("rimworld", &folder.join("start.sh"), "");
        let mut existing = FolderState::new(folder::canonical(&folder).unwrap(), None);
        existing.committed = Some(Committed {
            source: None,
            gog_id: 1094900565,
            platform: Platform::Linux,
            language: "de".to_owned(),
            track: Track::Installer,
            products: products(&[(1094900565, Some("1.5"), None)]),
            files: Vec::new(),
        });
        if journal {
            existing.journal = Some(Journal {
                operation: "op-1".to_owned(),
                kind: JournalKind::Update,
                target: JournalTarget {
                    gog_id: 1094900565,
                    platform: Platform::Linux,
                    language: "de".to_owned(),
                    track: Track::Installer,
                    products: products(&[(1094900565, Some("1.6"), None)]),
                },
                packages: Vec::new(),
                attempted: Vec::new(),
            });
        }
        fx.write_state(&existing);
        let rows = fx
            .migration(RIMWORLD)
            .review_rows(None, |path| path.display().to_string());
        let (_, value) = rows
            .into_iter()
            .find(|(label, _)| *label == ReviewLabel::FolderState)
            .unwrap();
        value.to_string()
    };
    assert_eq!(kept(false), "kept from before");
    assert_eq!(kept(true), "kept from before, with an interrupted update");
}

/// The review's rows about an environment that's there already, and a game
/// on GOG's Galaxy builds.
#[test]
fn a_review_says_which_environment_and_how_updates_are_found() {
    let row = |migration: &Migration, wanted| {
        migration
            .review_rows(None, |path| path.display().to_string())
            .into_iter()
            .find(|(label, _)| *label == wanted)
            .unwrap()
            .1
            .to_string()
    };
    let mut fx = Fixture::new();
    let folder = fx.rimworld();
    fx.native("rimworld", &folder.join("start.sh"), "");
    let mut migration = fx.migration(RIMWORLD);
    assert_eq!(
        row(&migration, ReviewLabel::Environment),
        "rimworld (existing)"
    );
    assert_eq!(row(&migration, ReviewLabel::Track), "installer");
    migration.committed.track = Track::Galaxy;
    migration.committed.products[0].build = Some("55".to_owned());
    assert_eq!(row(&migration, ReviewLabel::Track), "galaxy");
    assert_eq!(row(&migration, ReviewLabel::Version), "build 55");
    migration.committed.products[0].build = None;
    assert_eq!(row(&migration, ReviewLabel::Version), "unknown");
    let version = migration
        .review_rows(None, |path| path.display().to_string())
        .into_iter()
        .find(|(label, _)| *label == ReviewLabel::Version)
        .unwrap()
        .1;
    assert_eq!(
        crate::text::said_in("core-gog-version-unknown = WHO KNOWS", version),
        "WHO KNOWS"
    );
}
