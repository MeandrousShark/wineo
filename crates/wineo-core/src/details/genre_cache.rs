//! Genres for a caller that reads the whole library often, like the app's
//! rescan: only a file that changed is read again.

use std::collections::HashMap;
use std::path::PathBuf;
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;

use super::genre::{Genre, Genres};
use super::saved::{Language, StoreId, load, path};
use crate::files::Stamp;
use crate::paths::Paths;

/// The genres of games by their store and id, so a game whose id changed
/// never keeps another's.
#[derive(Debug, Default)]
pub struct GenreCache {
    games: Mutex<HashMap<StoreId, Vec<CachedCopy>>>,
    /// How many files were read, for tests that pin a cache hit.
    #[cfg(any(test, feature = "test-support"))]
    reads: AtomicUsize,
}

/// What's saved about a game in one language.
#[derive(Debug)]
struct CachedCopy {
    language: Language,
    path: PathBuf,
    seen: Seen,
    /// When a good copy was fetched, and its genres.
    found: Option<(Timestamp, Vec<Genre>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// Never read, or it changed while being read.
    Untrusted,
    Missing,
    File(Stamp),
}

impl CachedCopy {
    fn all(paths: &Paths, id: &StoreId) -> Vec<Self> {
        let languages = id.languages().iter();
        languages
            .map(|&language| Self {
                language,
                path: path(paths, id, language),
                seen: Seen::Untrusted,
                found: None,
            })
            .collect()
    }
}

impl Seen {
    fn now(path: &std::path::Path) -> Self {
        match Stamp::of(path) {
            Ok(Some(stamp)) => Self::File(stamp),
            Ok(None) => Self::Missing,
            Err(_) => Self::Untrusted,
        }
    }
}

impl GenreCache {
    /// The genres wineo knows of each of `ids`, which are all the library
    /// has: any other is forgotten. An id that comes more than once is read
    /// once, so its games agree. Always ask for the same `paths`. Never goes
    /// online.
    pub fn known<'a>(
        &self,
        paths: &Paths,
        ids: impl IntoIterator<Item = &'a StoreId>,
    ) -> HashMap<StoreId, Vec<Genre>> {
        let mut games = self.games.lock().unwrap_or_else(PoisonError::into_inner);
        let mut known = HashMap::new();
        for id in ids {
            if !known.contains_key(id) {
                let copies = games
                    .entry(id.clone())
                    .or_insert_with(|| CachedCopy::all(paths, id));
                known.insert(id.clone(), self.newest(paths, id, copies));
            }
        }
        games.retain(|id, _| known.contains_key(id));
        known
    }

    /// The newest good copy's genres, after reading those that changed.
    fn newest(&self, paths: &Paths, id: &StoreId, copies: &mut [CachedCopy]) -> Vec<Genre> {
        for copy in copies.iter_mut() {
            let now = Seen::now(&copy.path);
            if now != Seen::Untrusted && now == copy.seen {
                continue;
            }
            copy.found = None;
            if now != Seen::Missing {
                #[cfg(any(test, feature = "test-support"))]
                self.reads.fetch_add(1, Ordering::Relaxed);
                copy.found = load(paths, id, copy.language)
                    .and_then(|saved| saved.copy)
                    .map(|good| (good.fetched, Genres::of(&good.record).known));
            }
            // A file replaced meanwhile is read again next time.
            copy.seen = if Seen::now(&copy.path) == now {
                now
            } else {
                Seen::Untrusted
            };
        }
        copies
            .iter()
            .filter_map(|copy| copy.found.as_ref())
            .max_by_key(|(fetched, _)| *fetched)
            .map(|(_, genres)| genres.clone())
            .unwrap_or_default()
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
