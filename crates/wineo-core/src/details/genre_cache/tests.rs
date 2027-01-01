use std::fs;

use jiff::SignedDuration;
use tempfile::TempDir;
use wineo_gog::gamesdb::Named;

use super::super::saved::{Record, Said, Store, keep};
use super::super::show::genres;
use super::*;

const ACTION: u32 = 19;
const RPG: u32 = 122;

struct Fixture {
    _root: TempDir,
    paths: Paths,
    cache: GenreCache,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        Self {
            _root: root,
            paths,
            cache: GenreCache::default(),
        }
    }

    fn keep(&self, id: &StoreId, language: Language, record: Record, hour: i64) {
        let start: Timestamp = "2027-01-15T12:00:00Z".parse().unwrap();
        let at = start + SignedDuration::from_hours(hour);
        let (_, unsaved) = keep(&self.paths, id, language, Said::about(record), at);
        assert_eq!(unsaved, None);
    }

    /// The genres, which an uncached read has to agree with, and how many
    /// files that took.
    fn known(&self, id: &StoreId) -> (Vec<Genre>, usize) {
        let before = self.cache.reads();
        let known = self.cache.known(&self.paths, id);
        assert_eq!(known, genres(&self.paths, id).known);
        (known, self.cache.reads() - before)
    }
}

fn tagged(tags: &[u32]) -> Record {
    Record {
        tags: tags.to_vec(),
        ..Record::default()
    }
}

fn gamesdb(genre: &str) -> Record {
    Record {
        genres: vec![Named {
            id: None,
            name: genre.into(),
        }],
        ..Record::default()
    }
}

#[test]
fn only_the_file_that_changed_is_read_again() {
    let f = Fixture::new();
    let (hades, other) = (StoreId::steam(1145360), StoreId::steam(570));
    assert_eq!(f.known(&hades), (vec![], 0));
    f.keep(&hades, Language::English, tagged(&[ACTION]), 0);
    f.keep(&other, Language::English, tagged(&[RPG]), 0);
    assert_eq!(f.known(&hades), (vec![Genre::Action], 1));
    assert_eq!(f.known(&other), (vec![Genre::Rpg], 1));
    assert_eq!(f.known(&hades), (vec![Genre::Action], 0));

    f.keep(&hades, Language::German, tagged(&[RPG]), 1);
    assert_eq!(
        f.known(&hades),
        (vec![Genre::Rpg], 1),
        "only the German one"
    );
    assert_eq!(f.known(&other), (vec![Genre::Rpg], 0));
    // The English one is newer again.
    f.keep(&hades, Language::English, tagged(&[ACTION]), 2);
    assert_eq!(f.known(&hades), (vec![Genre::Action], 1));
}

#[test]
fn a_cleared_cache_and_a_broken_file_leave_no_genres() {
    let f = Fixture::new();
    let id = StoreId::steam(1145360);
    f.keep(&id, Language::English, tagged(&[ACTION]), 0);
    assert_eq!(f.known(&id).0, [Genre::Action]);
    fs::remove_dir_all(f.paths.details_dir()).unwrap();
    assert_eq!(f.known(&id), (vec![], 0));
    f.keep(&id, Language::English, tagged(&[RPG]), 0);
    assert_eq!(f.known(&id).0, [Genre::Rpg]);
    fs::write(path(&f.paths, &id, Language::English), "{").unwrap();
    assert_eq!(f.known(&id), (vec![], 1));
    assert_eq!(f.known(&id), (vec![], 0), "it's broken until it changes");
}

#[test]
fn one_id_in_two_stores_is_two_games() {
    let f = Fixture::new();
    let gog = StoreId::new(Store::Gog, "1207664643").unwrap();
    let epic = StoreId::new(Store::Epic, "1207664643").unwrap();
    f.keep(&gog, Language::English, gamesdb("Role-playing (RPG)"), 0);
    assert_eq!(f.known(&gog).0, [Genre::Rpg]);
    assert_eq!(f.known(&epic).0, []);
}

#[test]
fn a_genre_is_the_same_one_from_steam_in_two_languages_and_from_gamesdb() {
    let f = Fixture::new();
    let (english, german) = (StoreId::steam(1), StoreId::steam(2));
    let gog = StoreId::new(Store::Gog, "3").unwrap();
    f.keep(&english, Language::English, tagged(&[RPG]), 0);
    f.keep(&german, Language::German, tagged(&[RPG]), 0);
    f.keep(&gog, Language::English, gamesdb("Role-playing (RPG)"), 0);
    for id in [english, german, gog] {
        assert_eq!(f.known(&id).0, [Genre::Rpg], "{id:?}");
    }
}
