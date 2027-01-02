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

use super::clean;
use super::saved::{Label, Language, Record, Said, are_names};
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
    appid: Option<u64>,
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
    let mut by_id: HashMap<u64, Vec<&Value>> = HashMap::new();
    for item in items {
        if let Some(id) = item.get("id").and_then(Value::as_u64) {
            by_id.entry(id).or_default().push(item);
        }
    }
    Ok(ids
        .iter()
        .map(|id| {
            let said = match by_id.get(&u64::from(*id)).map(Vec::as_slice) {
                None | Some([]) => Said::Failed(text!("core-details-left-out")),
                Some([item]) => said(item, *id),
                // There's no telling which of them is right.
                Some(_) => Said::Failed(text!("core-details-malformed")),
            };
            (*id, said)
        })
        .collect())
}

/// What those of `ids` are called and are, which `parse` has as unknown and
/// Steam shows all the same.
pub(super) fn labels(body: &[u8], ids: &[u32]) -> HashMap<u32, Label> {
    let answer: Value = serde_json::from_slice(body).unwrap_or_default();
    let items = answer.pointer("/response/store_items");
    let items = items.and_then(Value::as_array).into_iter().flatten();
    items
        .filter_map(|item| {
            let id = u32::try_from(item.get("id")?.as_u64()?).ok()?;
            let item = Item::deserialize(item).ok()?;
            (ids.contains(&id) && item.success == FOUND).then(|| {
                let label = Label {
                    title: are_names(item.name).pop(),
                    kind: item.kind,
                };
                (id, label)
            })
        })
        .collect()
}

fn said(item: &Value, id: u32) -> Said {
    let Ok(item) = Item::deserialize(item) else {
        return Said::Failed(text!("core-details-malformed"));
    };
    // 0 stands for a game that isn't shown, and is never a game's own number.
    let is_other = item
        .appid
        .is_some_and(|appid| appid != u64::from(id) && !(appid == 0 && item.success == NOT_SHOWN));
    if id == 0 || is_other {
        return Said::Failed(text!("core-details-malformed"));
    }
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
        let companies = companies.unwrap_or_default().into_iter();
        are_names(companies.map(|company| company.name))
    };
    Record {
        titles: are_names(item.name),
        summary: info.short_description.as_deref().and_then(clean::summary),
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

#[cfg(test)]
mod tests;
