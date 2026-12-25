//! Posters for the GOG and Epic import grids. A game wineo already has shows
//! the Grid art it stored; any other shows its store's box art from a
//! host-only cache, fetched at most once. One worker walks the games in turn,
//! so a library of hundreds never opens more than one connection, and a
//! failure only leaves that game's text tile.

use crate::language::Saying;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use iced::Task;
use iced::futures::channel::mpsc::unbounded;
use iced::widget::image::Handle;
use wineo_core::art::{self, ArtConfig, Kind};
use wineo_core::cancel::Token;
use wineo_core::gog::covers::CoverError;
use wineo_core::paths::Paths;

use super::import_grid::ImportGrid;
use super::posters;

/// What a store finds a game's cover by, and its cache of them. `id` is the
/// job's.
pub(super) trait Cover {
    /// What reaching the store takes.
    type Network;

    /// The cover already in the cache. Reads only.
    fn cached(&self, paths: &Paths, id: &str) -> Option<PathBuf>;

    fn fetch(
        &self,
        paths: &Paths,
        id: &str,
        network: &Self::Network,
        token: &Token,
    ) -> Result<PathBuf, CoverError>;

    /// Removes the cached cover, so the next load fetches it again.
    fn discard(&self, paths: &Paths, id: &str);
}

/// Where a game's poster comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source<C> {
    /// The Grid art stored for this environment.
    Stored(String),
    /// The store's box art.
    Cover(C),
}

/// A tile's poster to load, under the id its tile looks it up by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Job<C> {
    pub id: String,
    pub source: Source<C>,
}

/// Numbers each poster load across pages, so a late reply from a page that
/// was left can't match the load of the one opened next.
static LOADS: AtomicU64 = AtomicU64::new(0);

pub(super) fn next_load() -> u64 {
    LOADS.fetch_add(1, Ordering::Relaxed)
}

/// A page's posters, and the worker loading them.
#[derive(Default)]
pub(super) struct PosterLoad {
    /// Decoded posters by tile id. None when one failed to load, which keeps
    /// its text tile.
    pub found: HashMap<String, Option<Handle>>,
    /// Stops the worker of a load that is over.
    pub token: Option<Token>,
}

impl Drop for PosterLoad {
    fn drop(&mut self) {
        if let Some(token) = &self.token {
            token.cancel();
        }
    }
}

impl PosterLoad {
    pub(super) fn get(&self, id: &str) -> Option<&Handle> {
        self.found.get(id).and_then(Option::as_ref)
    }

    /// Invalidates the load in flight, so its replies are dropped and its
    /// worker stops at the next game.
    pub(super) fn stop<Event: Send + 'static>(&mut self, grid: &mut ImportGrid<Event>) {
        if let Some(token) = self.token.take() {
            token.cancel();
        }
        grid.restart_posters(next_load());
    }

    /// Loads `jobs` on one worker, which sends each `poster` as it finishes
    /// and `ended` once it stops, in place of any load in flight.
    pub(super) fn start<Event: Send + 'static, C: Cover + Send + 'static>(
        &mut self,
        grid: &mut ImportGrid<Event>,
        paths: &Paths,
        jobs: Vec<Job<C>>,
        network: fn() -> Result<C::Network, Saying>,
        poster: fn(u64, String, Result<Handle, Saying>) -> Event,
        ended: fn(u64) -> Event,
    ) -> Task<Event> {
        self.stop(grid);
        if jobs.is_empty() {
            return Task::none();
        }
        let token = Token::new();
        self.token = Some(token.clone());
        let generation = grid.poster_generation;
        let paths = paths.clone();
        let (sender, receiver) = unbounded();
        let count = jobs.len();
        let work = Task::future(async move {
            let _ = tokio::task::spawn_blocking(move || {
                run(&paths, jobs, &token, network, |id, result| {
                    let _ = sender.unbounded_send(poster(generation, id, result));
                });
            })
            .await;
            ended(generation)
        });
        let shown = grid.progress.add(count, Instant::now());
        Task::batch([Task::run(receiver, |event| event), work, shown])
    }
}

/// How many covers in a row may fail because the network or the store is
/// down before the rest are left alone for this load.
const OUTAGE_LIMIT: u32 = 3;

/// Loads each job's poster and hands it to `emit`: everything that needs no
/// network first, so stored art and covers already cached show up before
/// the first download. A game with no stored art emits nothing. Stops when
/// `token` is canceled, and stops fetching after `OUTAGE_LIMIT` covers in a
/// row fail because the network or store is down, so an outage doesn't make a
/// big library wait out hundreds of timeouts.
pub(super) fn run<C: Cover>(
    paths: &Paths,
    jobs: Vec<Job<C>>,
    token: &Token,
    network: impl FnOnce() -> Result<C::Network, Saying>,
    mut emit: impl FnMut(String, Result<Handle, Saying>),
) {
    let mut missing = Vec::new();
    for job in jobs {
        if token.is_canceled() {
            return;
        }
        match job.source {
            Source::Stored(environment) => match stored_grid(paths, &environment) {
                Ok(Some(path)) => match decode(paths, token, &path) {
                    Some(poster) => emit(job.id, poster),
                    None => return,
                },
                Ok(None) => {}
                Err(error) => emit(job.id, Err(error)),
            },
            Source::Cover(cover) => match cover.cached(paths, &job.id) {
                Some(path) => match decode_cover(paths, token, &job.id, &cover, &path) {
                    Some(poster) => emit(job.id, poster),
                    None => return,
                },
                None => missing.push((job.id, cover)),
            },
        }
    }
    if missing.is_empty() {
        return;
    }
    let network = match network() {
        Ok(network) => network,
        Err(error) => {
            for (id, _) in missing {
                emit(id, Err(error.clone()));
            }
            return;
        }
    };
    let mut outages = 0;
    for (id, cover) in missing {
        if token.is_canceled() || outages >= OUTAGE_LIMIT {
            return;
        }
        let poster = match cover.fetch(paths, &id, &network, token) {
            Ok(path) => {
                outages = 0;
                match decode_cover(paths, token, &id, &cover, &path) {
                    Some(poster) => poster,
                    None => return,
                }
            }
            Err(error) => {
                if matches!(error, CoverError::Unavailable(_)) {
                    outages += 1;
                } else {
                    outages = 0;
                }
                Err(Saying::top(&error))
            }
        };
        emit(id, poster);
    }
}

/// The Grid art an environment resolves to: art.toml's record, then the
/// store's format order, like everywhere else art is shown.
fn stored_grid(paths: &Paths, environment: &str) -> Result<Option<PathBuf>, Saying> {
    let dir = paths.art_dir(environment);
    let config = ArtConfig::load(&dir).map_err(|error| Saying::top(&error))?;
    let resolved =
        art::resolve(&dir, &config, None, Kind::Grid).map_err(|error| Saying::top(&error))?;
    Ok(resolved.map(|resolved| resolved.found.path))
}

/// `None` when `token` is canceled before a decode permit frees up.
fn decode(paths: &Paths, token: &Token, path: &Path) -> Option<Result<Handle, Saying>> {
    posters::decode_waiting(path, &paths.art_cache_dir(), Some(token))
        .map(|poster| poster.map(|(handle, _)| handle))
}

/// Decodes a cached cover. One that can't be decoded, like a truncated
/// download, is removed so the next load fetches it again instead of failing
/// on it forever. Art an environment stored is never removed.
fn decode_cover(
    paths: &Paths,
    token: &Token,
    id: &str,
    cover: &impl Cover,
    path: &Path,
) -> Option<Result<Handle, Saying>> {
    let poster = decode(paths, token, path)?;
    if poster.is_err() {
        cover.discard(paths, id);
    }
    Some(poster)
}
