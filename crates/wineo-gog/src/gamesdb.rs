//! GOG's GamesDB, which knows games by their number in GOG, Steam, or Epic:
//! the address to ask, and what its answer says. Core sends the request, so
//! nothing here goes online.
//!
//! It needs no login and has no documentation. Parsing is lenient below the
//! top level, as for a product.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json;

const BASE: &str = "https://gamesdb.gog.com/platforms";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Gog,
    Steam,
    Epic,
}

impl Platform {
    fn as_str(self) -> &'static str {
        match self {
            Self::Gog => "gog",
            Self::Steam => "steam",
            Self::Epic => "epic",
        }
    }
}

/// A genre or a theme, by GamesDB's own number and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: Option<u64>,
    pub name: String,
}

/// One store's release of a game, and what GamesDB knows about the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// This release's own title.
    pub title: Option<String>,
    /// The title of the game it's a release of.
    pub game_title: Option<String>,
    pub summary: Option<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub genres: Vec<Named>,
    pub themes: Vec<Named>,
    /// The day the game first came out, as `2020-09-17`.
    pub first_release: Option<String>,
    /// The game's numbers on Steam as they came, mistakes like
    /// `steam_292030` included.
    pub steam_ids: Vec<String>,
}

/// The address that answers for the game `id`. None for an empty id, and for
/// `.` and `..`, which a URL can't hold as part of a path.
pub fn url(platform: Platform, id: &str) -> Option<String> {
    if matches!(id, "" | "." | "..") {
        return None;
    }
    let platform = platform.as_str();
    let id = encoded(id);
    Some(format!("{BASE}/{platform}/external_releases/{id}"))
}

/// Every byte with a meaning in a URL, or that a URL parser would drop.
fn encoded(id: &str) -> String {
    let mut encoded = String::with_capacity(id.len());
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// What the answer for `id` says. None when it's in the wrong shape or for
/// another game.
pub fn parse(body: &[u8], platform: Platform, id: &str) -> Option<Release> {
    let json: Value = serde_json::from_slice(body).ok()?;
    if json.get("external_id").and_then(Value::as_str) != Some(id)
        || json.get("platform_id").and_then(Value::as_str) != Some(platform.as_str())
    {
        return None;
    }
    let game = json.get("game").filter(|game| game.is_object())?;
    Some(Release {
        title: json.get("title").and_then(english),
        game_title: game.get("title").and_then(english),
        summary: json
            .get("summary")
            .and_then(english)
            .or_else(|| game.get("summary").and_then(english)),
        developers: names(game, "developers"),
        publishers: names(game, "publishers"),
        genres: named(game, "genres"),
        themes: named(game, "themes"),
        // The release's own is the day it came to this store.
        first_release: day(game).or_else(|| day(&json)),
        steam_ids: list(game, "releases")
            .filter(|release| {
                release.get("platform_id").and_then(Value::as_str) == Some(Platform::Steam.as_str())
            })
            .filter_map(|release| json::text(release, "external_id"))
            .collect(),
    })
}

/// Text comes once for each language, and under `*` when there's nothing for
/// the one wanted.
fn english(text: &Value) -> Option<String> {
    json::text(text, "en-US").or_else(|| json::text(text, "*"))
}

fn list<'a>(json: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    json.get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn names(game: &Value, field: &str) -> Vec<String> {
    list(game, field)
        .filter_map(|company| json::text(company, "name"))
        .collect()
}

fn named(game: &Value, field: &str) -> Vec<Named> {
    list(game, field)
        .filter_map(|item| {
            Some(Named {
                id: item.get("id").and_then(json::id),
                name: item.get("name").and_then(english)?,
            })
        })
        .collect()
}

/// The day of `2020-09-17T00:00:00+0000`, whose time of day is always
/// midnight. None for anything that isn't a day in the calendar.
fn day(json: &Value) -> Option<String> {
    let date = json::text(json, "first_release_date")?;
    let day = date.split('T').next()?;
    let mut parts = day.split('-');
    let mut number = |digits: usize| {
        let part = parts.next().filter(|part| part.len() == digits)?;
        let is_digits = part.bytes().all(|byte| byte.is_ascii_digit());
        is_digits.then(|| part.parse::<u32>().ok()).flatten()
    };
    let (year, month, of_month) = (number(4)?, number(2)?, number(2)?);
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (parts.next().is_none() && (1..=last).contains(&of_month)).then(|| day.to_owned())
}

#[cfg(test)]
mod tests;
