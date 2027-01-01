//! The Library's genre filter (plan 0094): what its values are called, and
//! the open game it keeps in place while that game's genres change.

use std::collections::BTreeSet;

use iced::Task;
use wineo_core::details::Genre;

use crate::grid_motion::ViewLayout;
use crate::language::{self, tr};
use crate::library::Card;
use crate::order::Filters;
use crate::{App, Message};

/// A game the genre filter keeps though its genres changed, so the panel
/// doesn't change under your hands. It goes with another selection or other
/// genre filters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    name: String,
    genres: BTreeSet<Option<Genre>>,
    not_genres: BTreeSet<Option<Genre>>,
}

impl Held {
    pub(crate) fn is(&self, card: &Card) -> bool {
        self.name == card.name
    }
}

/// A genre's name, or "No genre".
pub(crate) fn label(genre: Option<Genre>) -> String {
    genre.map_or_else(
        || tr!("filters-no-genre"),
        |genre| language::text(&genre.name()),
    )
}

/// Its key in ids, `none` for no genre, as a preset saves it.
pub(crate) fn key(genre: Option<Genre>) -> &'static str {
    genre.map_or("none", Genre::key)
}

/// An excluded genre chip's words, a whole message for each so that each can
/// be worded and translated on its own.
pub(crate) fn excluded(genre: Option<Genre>) -> String {
    match genre {
        None => tr!("chip-has-genre"),
        Some(Genre::Action) => tr!("chip-not-action"),
        Some(Genre::Adventure) => tr!("chip-not-adventure"),
        Some(Genre::Rpg) => tr!("chip-not-rpg"),
        Some(Genre::Strategy) => tr!("chip-not-strategy"),
        Some(Genre::Simulation) => tr!("chip-not-simulation"),
        Some(Genre::Sports) => tr!("chip-not-sports"),
        Some(Genre::Racing) => tr!("chip-not-racing"),
        Some(Genre::Casual) => tr!("chip-not-casual"),
        Some(Genre::Indie) => tr!("chip-not-indie"),
        Some(Genre::Mmo) => tr!("chip-not-mmo"),
        Some(Genre::Shooter) => tr!("chip-not-shooter"),
        Some(Genre::Platformer) => tr!("chip-not-platformer"),
        Some(Genre::Puzzle) => tr!("chip-not-puzzle"),
        Some(Genre::Fighting) => tr!("chip-not-fighting"),
        Some(Genre::HackAndSlash) => tr!("chip-not-hack-and-slash"),
        Some(Genre::Arcade) => tr!("chip-not-arcade"),
        Some(Genre::Music) => tr!("chip-not-music"),
        Some(Genre::VisualNovel) => tr!("chip-not-visual-novel"),
        Some(Genre::Horror) => tr!("chip-not-horror"),
        Some(Genre::Survival) => tr!("chip-not-survival"),
    }
}

/// The genres A to Z by the name shown, each once.
pub(crate) fn sorted(genres: impl IntoIterator<Item = Genre>) -> Vec<Genre> {
    let genres: BTreeSet<Genre> = genres.into_iter().collect();
    let mut genres: Vec<Genre> = genres.into_iter().collect();
    genres.sort_by_cached_key(|genre| label(Some(*genre)).to_lowercase());
    genres
}

impl Filters {
    /// Whether the genre filters let a game with these genres through. One
    /// without any counts as "No genre".
    pub(crate) fn admit_genres(&self, genres: &[Genre]) -> bool {
        let has = |picked: &BTreeSet<Option<Genre>>| {
            if genres.is_empty() {
                picked.contains(&None)
            } else {
                genres.iter().any(|genre| picked.contains(&Some(*genre)))
            }
        };
        (self.genres.is_empty() || has(&self.genres)) && !has(&self.not_genres)
    }

    /// The game still held with `selected` the selected one.
    fn held_with(&self, selected: Option<&str>) -> Option<&Held> {
        self.held.as_ref().filter(|held| {
            Some(held.name.as_str()) == selected
                && held.genres == self.genres
                && held.not_genres == self.not_genres
        })
    }
}

impl App {
    /// The filters for `cards`, about to replace the ones shown: with the
    /// open game held if its new genres would take it away.
    pub(crate) fn filters_holding_open(&self, cards: &[Card]) -> Filters {
        let mut filters = self.filters.clone();
        filters.held = filters.held_with(self.selected.as_deref()).cloned();
        if filters.held.is_some() {
            return filters;
        }
        let leaves = self.panel_card().filter(|old| {
            let new = cards.iter().find(|card| card.name == old.name);
            filters.admit_genres(&old.genres)
                && new.is_some_and(|new| !filters.admit_genres(&new.genres))
        });
        filters.held = leaves.map(|card| Held {
            name: card.name.clone(),
            genres: filters.genres.clone(),
            not_genres: filters.not_genres.clone(),
        });
        filters
    }

    /// Forgets a held game that no longer is, before the order is rebuilt.
    pub(crate) fn drop_stale_held(&mut self) {
        if self.filters.held_with(self.selected.as_deref()).is_none() {
            self.filters.held = None;
        }
    }

    /// Lets the held game go once another is selected, however that came
    /// about.
    pub(crate) fn sync_held(&mut self) -> Task<Message> {
        if self.filters.held.is_none() || self.filters.held_with(self.selected.as_deref()).is_some()
        {
            return Task::none();
        }
        let before = self.grid_places();
        self.reorder();
        if self.layout == ViewLayout::Coverflow {
            let now = self.grid_places();
            self.strip.close_gaps(&before, &now);
        }
        self.rearranged(&before.ids)
    }
}

#[cfg(test)]
pub(crate) mod tests;
