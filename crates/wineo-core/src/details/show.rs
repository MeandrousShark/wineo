//! What there is to show of a game's details, from what's saved.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use reqwest::Url;

use super::Source;
use super::clean;
use super::game::Game;
use super::genre::Genres;
use super::saved::{GoodCopy, Language, Record, Saved, Store, StoreId, load};
use crate::gog::product;
use crate::paths::Paths;

/// The day Steam opened. An earlier one it gives is when a game came out.
const STEAM_OPENED: Date = date(2003, 9, 12);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Released(Date),
    /// The first day it was there, early access included. When it came out
    /// isn't known.
    OnSteamSince(Date),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    /// `Steam` or `GamesDb`.
    pub source: Source,
    /// The one that was asked for, which the text may still not be in.
    pub language: Language,
    pub fetched: Timestamp,
    pub summary: Option<String>,
    pub genres: Genres,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// None for a game that isn't out yet too.
    pub day: Option<Day>,
}

impl Details {
    /// Whether nothing in it can be shown. A source can know a game and still
    /// say nothing wineo has a use for.
    pub fn is_empty(&self) -> bool {
        self.summary.is_none()
            && self.genres.known.is_empty()
            && self.genres.others.is_empty()
            && self.developers.is_empty()
            && self.publishers.is_empty()
            && self.day.is_none()
    }
}

/// Made here each time. None comes from an answer or a file of details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Links {
    /// The game's page in its store. Epic's have none, and GOG's only once
    /// its product is saved.
    pub store: Option<String>,
    /// A search for the title.
    pub pcgamingwiki: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub details: Option<Details>,
    /// Nothing but the genres, when the only copy is in a language that
    /// isn't shown. They're the same in any.
    pub only_genres: Option<Details>,
    pub links: Links,
}

impl Shown {
    /// What there is to show, if anything.
    pub fn known(&self) -> Option<&Details> {
        self.details
            .as_ref()
            .or(self.only_genres.as_ref())
            .filter(|details| !details.is_empty())
    }
}

/// What to show for a game called `title`: the copy in `language`, or else
/// the English one. Never goes online.
pub fn show(
    paths: &Paths,
    game: Game<'_>,
    title: &str,
    language: Language,
    now: Timestamp,
) -> Shown {
    show_with(paths, game, title, language, None, now)
}

/// `show` for a game that was just asked about in `language`. `fresh` is what
/// came of it, which goes before the file, since saving it may have failed. It
/// has to be about `game`'s own id.
pub fn show_with(
    paths: &Paths,
    game: Game<'_>,
    title: &str,
    language: Language,
    fresh: Option<&Saved>,
    now: Timestamp,
) -> Shown {
    let id = game.store_id();
    let (details, only_genres) = id
        .as_ref()
        .map(|id| details(paths, id, language, fresh, now))
        .unwrap_or_default();
    Shown {
        details,
        only_genres,
        links: Links {
            store: id.as_ref().and_then(|id| store_page(paths, id)),
            pcgamingwiki: search(title),
        },
    }
}

/// `Shown::details` and `Shown::only_genres`, of which there's at most one.
fn details(
    paths: &Paths,
    id: &StoreId,
    language: Language,
    fresh: Option<&Saved>,
    now: Timestamp,
) -> (Option<Details>, Option<Details>) {
    let mut copies = copies(paths, id);
    if let Some(copy) = fresh.and_then(|saved| saved.copy.clone()) {
        let language = id.kept_in(language);
        copies.retain(|(kept, _)| *kept != language);
        copies.push((language, copy));
    }
    let genres = newest_genres(&copies);
    let source = match id.store() {
        Store::Steam => Source::Steam,
        Store::Gog | Store::Epic => Source::GamesDb,
    };
    let at = [language, Language::English]
        .iter()
        .find_map(|wanted| copies.iter().position(|(language, _)| language == wanted));
    let Some(at) = at else {
        let newest = copies.iter().max_by_key(|(_, copy)| copy.fetched);
        let only_genres = newest.map(|(language, copy)| Details {
            source,
            language: *language,
            fetched: copy.fetched,
            summary: None,
            genres,
            developers: Vec::new(),
            publishers: Vec::new(),
            day: None,
        });
        return (None, only_genres);
    };
    let (language, GoodCopy { fetched, record }) = copies.swap_remove(at);
    let details = Details {
        source,
        language,
        fetched,
        genres,
        developers: names(&record.developers),
        publishers: names(&record.publishers),
        day: day(&record, now),
        summary: record.summary,
    };
    (Some(details), None)
}

/// The game's genres from its newest good copy in any language, so the app
/// and the terminal agree whatever each speaks. None are known for a game
/// without a copy. Never goes online.
pub fn genres(paths: &Paths, id: &StoreId) -> Genres {
    newest_genres(&copies(paths, id))
}

fn newest_genres(copies: &[(Language, GoodCopy)]) -> Genres {
    copies
        .iter()
        .max_by_key(|(_, copy)| copy.fetched)
        .map(|(_, copy)| Genres::of(&copy.record))
        .unwrap_or_default()
}

fn copies(paths: &Paths, id: &StoreId) -> Vec<(Language, GoodCopy)> {
    id.languages()
        .iter()
        .filter_map(|language| Some((*language, load(paths, id, *language)?.copy?)))
        .collect()
}

fn names(names: &[String]) -> Vec<String> {
    names.iter().filter_map(|name| clean::name(name)).collect()
}

fn day(record: &Record, now: Timestamp) -> Option<Day> {
    let today = now.to_zoned(TimeZone::UTC).date();
    let past = |day: Option<Date>| day.filter(|day| *day <= today);
    if let Some(day) = past(record.released) {
        return Some(Day::Released(day));
    }
    let day = past(record.on_steam)?;
    Some(if day < STEAM_OPENED {
        Day::Released(day)
    } else {
        Day::OnSteamSince(day)
    })
}

fn store_page(paths: &Paths, id: &StoreId) -> Option<String> {
    match id.store() {
        Store::Steam => Some(format!(
            "https://store.steampowered.com/app/{}",
            id.as_str()
        )),
        Store::Gog => product::saved(paths, id.as_str().parse().ok()?)?.store_page(),
        Store::Epic => None,
    }
}

/// PCGamingWiki's search for `title`, which needs nothing that's saved.
pub fn search(title: &str) -> String {
    let mut url =
        Url::parse("https://www.pcgamingwiki.com/w/index.php").expect("the address is a URL");
    url.query_pairs_mut().append_pair("search", title);
    url.into()
}

/// ProtonDB's page for a Steam number, or its search for `title` without one.
pub fn protondb_page(app_id: Option<u32>, title: &str) -> String {
    match app_id {
        Some(app_id) => format!("https://www.protondb.com/app/{app_id}"),
        None => {
            let mut url =
                Url::parse("https://www.protondb.com/search").expect("the address is a URL");
            url.query_pairs_mut().append_pair("q", title);
            url.into()
        }
    }
}

#[cfg(test)]
mod tests;
