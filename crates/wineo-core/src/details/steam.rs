//! Steam's `GetItems`: many games in one request, each with its own result.
//!
//! It needs no key, and its use without one isn't documented.

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};

use super::saved::{Language, Record, Said, summary};
use crate::text::{Text, text};

const ADDRESS: &str = "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/";
/// The most games asked for at once.
pub(super) const GROUP: usize = 50;
const TAGS: u32 = 20;

const FOUND: i64 = 1;
/// A number that doesn't exist and a game that left the store look the same.
const NOT_SHOWN: i64 = 15;

/// The address that answers for all of `ids`.
pub(super) fn url(ids: &[u32], language: Language) -> String {
    let ids: Vec<Value> = ids.iter().map(|id| json!({ "appid": id })).collect();
    let input = json!({
        "ids": ids,
        "context": {
            "language": language.steam_name(),
            // Without one the answer is empty. Always this one, so it says
            // nothing about whose request it is.
            "country_code": "US",
        },
        "data_request": {
            "include_basic_info": true,
            "include_release": true,
            "include_tag_count": TAGS,
        },
    });
    let mut url = Url::parse(ADDRESS).expect("the address is a URL");
    url.query_pairs_mut()
        .append_pair("input_json", &input.to_string());
    url.into()
}

#[derive(Deserialize)]
struct Item {
    success: i64,
    name: Option<String>,
    #[serde(rename = "type")]
    kind: Option<u32>,
    tagids: Option<Vec<u32>>,
    basic_info: Option<BasicInfo>,
    release: Option<Release>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BasicInfo {
    short_description: Option<String>,
    developers: Option<Vec<Company>>,
    publishers: Option<Vec<Company>>,
}

#[derive(Deserialize)]
struct Company {
    name: String,
}

/// Times, each 0 or missing when there's none.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Release {
    /// When it came out on Steam, after any early access.
    steam_release_date: Option<i64>,
    /// When early access began.
    original_steam_release_date: Option<i64>,
    /// When it came out before it was on Steam.
    original_release_date: Option<i64>,
}

/// What the answer says about each of `ids`, in their order. An error when it
/// says nothing about any game, which none of them is to blame for.
pub(super) fn parse(body: &[u8], ids: &[u32]) -> Result<Vec<(u32, Said)>, Text> {
    let answer: Value =
        serde_json::from_slice(body).map_err(|_| text!("core-details-malformed"))?;
    let items = answer
        .pointer("/response/store_items")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| text!("core-details-malformed"))?;
    // By `id`, since a game that isn't shown has 0 for its `appid`.
    let by_id: HashMap<u64, &Value> = items
        .iter()
        .filter_map(|item| Some((item.get("id")?.as_u64()?, item)))
        .collect();
    Ok(ids
        .iter()
        .map(|id| {
            let said = by_id.get(&u64::from(*id)).map_or_else(
                || Said::Failed(text!("core-details-left-out")),
                |item| said(item),
            );
            (*id, said)
        })
        .collect())
}

fn said(item: &Value) -> Said {
    let Ok(item) = Item::deserialize(item) else {
        return Said::Failed(text!("core-details-malformed"));
    };
    match item.success {
        FOUND => Said::about(record(item)),
        NOT_SHOWN => Said::Unknown,
        result => Said::Failed(text!("core-details-result", result = result.to_string())),
    }
}

fn record(item: Item) -> Record {
    let info = item.basic_info.unwrap_or_default();
    let release = item.release.unwrap_or_default();
    let names = |companies: Option<Vec<Company>>| {
        companies
            .unwrap_or_default()
            .into_iter()
            .map(|company| company.name)
            .filter(|name| !name.is_empty())
            .collect()
    };
    Record {
        titles: item
            .name
            .filter(|name| !name.is_empty())
            .into_iter()
            .collect(),
        summary: info
            .short_description
            .and_then(|text| summary(&decoded(&text))),
        developers: names(info.developers),
        publishers: names(info.publishers),
        kind: item.kind,
        tags: item.tagids.unwrap_or_default(),
        released: day(release.original_release_date),
        on_steam: [
            release.steam_release_date,
            release.original_steam_release_date,
        ]
        .into_iter()
        .filter_map(day)
        .min(),
        ..Record::default()
    }
}

fn day(seconds: Option<i64>) -> Option<Date> {
    let time = Timestamp::from_second(seconds.filter(|seconds| *seconds > 0)?).ok()?;
    Some(time.to_zoned(TimeZone::UTC).date())
}

/// `text` with its HTML entities as the characters they stand for, each once,
/// so `&amp;lt;` is `&lt;`. One that isn't known stays as it is.
fn decoded(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];
        let entity = rest[1..]
            .split_once(';')
            .and_then(|(name, after)| Some((character(name)?, after)));
        match entity {
            Some((character, after)) => {
                decoded.push(character);
                rest = after;
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    decoded
}

fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '\u{a9}',
        "reg" => '\u{ae}',
        "trade" => '\u{2122}',
        "hellip" => '\u{2026}',
        "bull" => '\u{2022}',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
