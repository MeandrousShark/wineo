//! What there is to show of a game's details, from what's saved.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use reqwest::Url;

use super::Source;
use super::genre::{Genre, genres, shown_name};
use super::saved::{GoodCopy, Language, Record, Store, StoreId, load};
use crate::config::EnvironmentConfig;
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
    pub genres: Vec<Genre>,
    /// Those wineo doesn't know, by GamesDB's names.
    pub other_genres: Vec<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// None for a game that isn't out yet too.
    pub day: Option<Day>,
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
    pub links: Links,
}

/// What to show for a game called `title`: the copy in `language`, or else
/// the English one. Never goes online.
pub fn show(
    paths: &Paths,
    config: &EnvironmentConfig,
    title: &str,
    language: Language,
    now: Timestamp,
) -> Shown {
    let id = StoreId::of(config);
    Shown {
        details: id.as_ref().and_then(|id| details(paths, id, language, now)),
        links: Links {
            store: id.as_ref().and_then(|id| store_page(paths, id)),
            pcgamingwiki: search(title),
        },
    }
}

fn details(paths: &Paths, id: &StoreId, language: Language, now: Timestamp) -> Option<Details> {
    let mut copies: Vec<(Language, GoodCopy)> = id
        .languages()
        .iter()
        .filter_map(|language| Some((*language, load(paths, id, *language)?.copy?)))
        .collect();
    // From the newest copy in any language, so the app and the terminal agree
    // whatever each speaks.
    let newest = copies.iter().max_by_key(|(_, copy)| copy.fetched)?;
    let (genres, other_genres) = genres(&newest.1.record);
    let at = [language, Language::English]
        .iter()
        .find_map(|wanted| copies.iter().position(|(language, _)| language == wanted))?;
    let (language, GoodCopy { fetched, record }) = copies.swap_remove(at);
    Some(Details {
        source: match id.store() {
            Store::Steam => Source::Steam,
            Store::Gog | Store::Epic => Source::GamesDb,
        },
        language,
        fetched,
        genres,
        other_genres,
        developers: names(&record.developers),
        publishers: names(&record.publishers),
        day: day(&record, now),
        summary: record.summary,
    })
}

fn names(names: &[String]) -> Vec<String> {
    names.iter().filter_map(|name| shown_name(name)).collect()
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
        Store::Gog => {
            let slug = product::saved(paths, id.as_str().parse().ok()?)?.slug?;
            let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
            (!slug.is_empty() && slug.bytes().all(plain))
                .then(|| format!("https://www.gog.com/game/{slug}"))
        }
        Store::Epic => None,
    }
}

fn search(title: &str) -> String {
    let mut url =
        Url::parse("https://www.pcgamingwiki.com/w/index.php").expect("the address is a URL");
    url.query_pairs_mut().append_pair("search", title);
    url.into()
}

#[cfg(test)]
mod tests;
