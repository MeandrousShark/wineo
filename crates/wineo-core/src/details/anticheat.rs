//! AreWeAntiCheatYet's list of games and how their anti-cheat does on Linux:
//! one file for the whole list, so asking for it says nothing about a game.
//!
//! What's kept is what wineo reads of an entry, with its status as the list
//! words it, so one a later wineo knows needs no new download.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ask::{Answered, End};
use super::game::{Game, Lookup};
use super::saved::{self, StoreId, steam_number};
use super::{Online, Outcome, Request, Source, Wait, again, clean, matching, rating};
use crate::cancel::Token;
use crate::capabilities::Capabilities;
use crate::config::{EnvironmentConfig, GlobalConfig, Kind};
use crate::environment::Environment;
use crate::library::{self, Guarded};
use crate::paths::Paths;
use crate::refresh::SteamFiles;
use crate::report;
use crate::source::Platform;
use crate::text::{Message, Text, text};

const LIST: &str =
    "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/HEAD/games.json";
const PAGE: &str = "https://areweanticheatyet.com/";
const SIZE_LIMIT: usize = 4 * 1024 * 1024;
/// What's kept is shorter than the list it was read from.
const FILE_LIMIT: usize = 2 * SIZE_LIMIT;
// A broken list could hold anything, and these are shown, or saved in
// `library.toml`. The real list is well within them.
const ANTICHEAT_MAX_CHARS: usize = 80;
const ID_MAX_CHARS: usize = 200;
const MAX_NAMES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AntiCheatStatus {
    Broken,
    /// Its makers have said no to Linux.
    Denied,
}

impl AntiCheatStatus {
    /// None for a status that's no reason to warn, or that wineo doesn't
    /// know.
    fn of(status: &str) -> Option<Self> {
        match status {
            "Broken" => Some(Self::Broken),
            "Denied" => Some(Self::Denied),
            _ => None,
        }
    }
}

/// What to show for a game whose anti-cheat doesn't work on Linux. It
/// serializes as `--json` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AntiCheat {
    pub status: AntiCheatStatus,
    /// Each once, and at most ten. Empty when the list names none.
    pub names: Vec<String>,
    pub url: String,
}

/// What a warning is about. One taken when a question opens differs from a
/// later one once the game, its Steam number, or its entry has changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warned {
    name: String,
    added: Option<Timestamp>,
    id: Option<StoreId>,
    number: Option<u32>,
    /// Which entries of the list, sorted.
    entries: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AntiCheatWarning {
    pub anticheat: AntiCheat,
    /// Someone chose to start the game anyway, so nothing asks again.
    pub is_accepted: bool,
    pub about: Warned,
}

/// One game on the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Listed {
    name: String,
    /// The list's own id for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slug: Option<String>,
    status: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    anticheats: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    steam: Option<u32>,
}

impl Listed {
    /// None for an entry wineo can't read. One with a Steam number that isn't
    /// one is among them, and one that doesn't say where it's sold: taken for
    /// an entry without a number, it would be found by its title.
    fn read(entry: &Value) -> Option<Self> {
        let text = |key| entry.get(key)?.as_str();
        let steam = match entry.get("storeIds")? {
            Value::Null => None,
            stores => match stores.as_object()?.get("steam") {
                None | Some(Value::Null) => None,
                Some(Value::String(number)) if number.is_empty() => None,
                Some(Value::String(number)) => Some(steam_number(number)?),
                Some(number) => Some(steam_number(&number.to_string())?),
            },
        };
        let anticheats = entry.get("anticheats").and_then(Value::as_array);
        let names = anticheats.into_iter().flatten();
        Self {
            name: text("name")?.to_owned(),
            slug: text("slug").map(str::to_owned),
            status: text("status")?.to_owned(),
            anticheats: names
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect(),
            steam,
        }
        .cleaned()
    }

    /// For an entry from the list, and for one from wineo's file of it, which
    /// something else may have written.
    fn cleaned(self) -> Option<Self> {
        let mut listed = Self {
            name: clean::line(&self.name)?,
            slug: self.slug.as_deref().and_then(clean::line),
            anticheats: self
                .anticheats
                .iter()
                .filter_map(|name| clean::name(name))
                .map(|name| clean::cut(&name, ANTICHEAT_MAX_CHARS))
                .take(clean::MAX_NAMES)
                .collect(),
            ..self
        };
        // Not cut, since two entries could then have the same one.
        if listed.id().chars().nth(ID_MAX_CHARS).is_some() {
            return None;
        }
        listed.name = clean::cut(&listed.name, clean::NAME_MAX_CHARS);
        Some(listed)
    }

    fn id(&self) -> &str {
        self.slug.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ListCopy {
    fetched: Timestamp,
    etag: Option<String>,
    entries: Vec<Listed>,
}

/// What asking for the list has come to so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    /// None when there was no list yet.
    copy: Option<ListCopy>,
    /// How many times in a row asking has failed since a list came.
    failures: u32,
    ask_again: Timestamp,
}

#[derive(Debug, Clone)]
pub struct AntiCheatReport {
    /// `Found` too when the saved list is still the newest. Never `Unknown`.
    pub answered: Answered,
    pub ask_again: Timestamp,
    /// Why it couldn't be written to the cache folder.
    pub unsaved: Option<Message>,
}

fn path(paths: &Paths) -> PathBuf {
    paths.details_dir().join("anticheat.json")
}

fn load(paths: &Paths) -> Option<Saved> {
    let mut saved: Saved = saved::read_up_to(&path(paths), FILE_LIMIT)?;
    if let Some(copy) = &mut saved.copy {
        let entries = std::mem::take(&mut copy.entries);
        copy.entries = entries.into_iter().filter_map(Listed::cleaned).collect();
    }
    Some(saved)
}

/// Whether it's time to get the list.
pub fn is_due(paths: &Paths) -> bool {
    load(paths)
        .is_none_or(|saved| again::is_rating_due(saved.ask_again, saved.failures, Timestamp::now()))
}

/// The entries wineo can read. None when it isn't a list, or when fewer than
/// half of them can be read, which is another shape too.
fn parse(body: &[u8]) -> Option<Vec<Listed>> {
    let all: Vec<Value> = serde_json::from_slice(body).ok()?;
    let entries: Vec<Listed> = all.iter().filter_map(Listed::read).collect();
    (!entries.is_empty() && entries.len() * 2 >= all.len()).then_some(entries)
}

/// Saves what came of asking. A failure leaves the last list as it was.
#[cfg(any(test, feature = "test-support"))]
fn keep(paths: &Paths, said: Result<ListCopy, Text>, now: Timestamp) -> Option<Message> {
    keep_until(paths, said, now).1
}

/// `keep`, with when to ask again.
fn keep_until(
    paths: &Paths,
    said: Result<ListCopy, Text>,
    now: Timestamp,
) -> (Timestamp, Option<Message>) {
    let (copy, failures) = match said {
        Ok(copy) => (Some(copy), 0),
        Err(_) => {
            let old = load(paths);
            let failures = old.as_ref().map_or(0, |old| old.failures);
            (old.and_then(|old| old.copy), failures.saturating_add(1))
        }
    };
    let saved = Saved {
        copy,
        failures,
        ask_again: again::rating_again(failures, now),
    };
    (saved.ask_again, saved::write(&path(paths), &saved))
}

/// The entries a game is on: those with its Steam number, or else those
/// without one that have its title. `title` runs only for the second, and
/// None is for a game whose title can't be told.
fn find(
    entries: &[Listed],
    number: Option<u32>,
    title: impl FnOnce() -> Option<String>,
) -> Option<Vec<&Listed>> {
    let numbered: Vec<&Listed> = entries
        .iter()
        .filter(|entry| number.is_some() && entry.steam == number)
        .collect();
    if numbered.is_empty() {
        Some(with_title(entries, &title()?))
    } else {
        Some(numbered)
    }
}

fn with_title<'a>(entries: &'a [Listed], title: &str) -> Vec<&'a Listed> {
    let title = matching::title(title);
    if title.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|entry| entry.steam.is_none() && matching::title(&entry.name) == title)
        .collect()
}

/// What to warn of for a game on these entries, and their ids. Only when all
/// of them are a reason to.
fn problem(mut found: Vec<&Listed>) -> Option<(AntiCheat, Vec<String>)> {
    let statuses: Option<Vec<AntiCheatStatus>> = found
        .iter()
        .map(|entry| AntiCheatStatus::of(&entry.status))
        .collect();
    let status = statuses?.into_iter().max()?;
    // Not by their places in the list, which may change.
    found.sort_by_key(|entry| entry.id());
    let mut seen = HashSet::new();
    let names = found
        .iter()
        .flat_map(|entry| &entry.anticheats)
        // The list spells some in two ways, like PunkBuster.
        .filter(|name| seen.insert(name.to_lowercase()))
        .take(MAX_NAMES)
        .cloned()
        .collect();
    let ids: BTreeSet<&str> = found.iter().map(|entry| entry.id()).collect();
    let anticheat = AntiCheat {
        status,
        names,
        url: PAGE.to_owned(),
    };
    Some((anticheat, ids.into_iter().map(str::to_owned).collect()))
}

/// Whether the game called `title` has an anti-cheat that doesn't work on
/// Linux, going by the saved list. `entry` is the game's own in
/// `library.toml`. Never goes online.
///
/// Every start asks this, and finding out the other two reads files, so each
/// runs at most once and only when needed: `title`, the one the panel shows,
/// as `report::title_of` gives it, for a game whose number isn't listed, and
/// `steam_platform`, as `report::steam_platform_of` gives it, for one there'd
/// be a warning for. The second may read all of Steam's libraries.
pub fn warned(
    paths: &Paths,
    environment: &Environment,
    entry: &library::Entry,
    title: impl FnOnce() -> String,
    steam_platform: impl FnOnce() -> Option<Platform>,
) -> Option<AntiCheatWarning> {
    warned_on(
        Capabilities::current(),
        paths,
        environment,
        entry,
        title,
        steam_platform,
    )
}

/// `warned` by another capability list than this computer's.
pub fn warned_on(
    capabilities: Capabilities,
    paths: &Paths,
    environment: &Environment,
    entry: &library::Entry,
    title: impl FnOnce() -> String,
    steam_platform: impl FnOnce() -> Option<Platform>,
) -> Option<AntiCheatWarning> {
    let can_be_rated =
        |platform| rating::can_be_rated_on(capabilities, &environment.config, platform);
    // What no platform would change.
    if !can_be_rated(None) {
        return None;
    }
    let list = load(paths)?.copy?;
    let (lookup, number) = number_of(paths, &environment.config, entry);
    let found = find(&list.entries, number, || Some(title()))?;
    let (anticheat, entries) = problem(found)?;
    if !can_be_rated(steam_platform()) {
        return None;
    }
    let is_accepted = entries
        .iter()
        .all(|id| entry.anticheat_accepted.contains(id));
    Some(AntiCheatWarning {
        anticheat,
        is_accepted,
        about: Warned {
            name: environment.name.clone(),
            added: entry.added,
            id: lookup.map(|lookup| lookup.id),
            number,
            entries,
        },
    })
}

/// What the game is looked up by, and its number on Steam: the one it was
/// given goes first.
fn number_of(
    paths: &Paths,
    config: &EnvironmentConfig,
    entry: &library::Entry,
) -> (Option<Lookup>, Option<u32>) {
    let lookup = Game::new(config, entry.app_id).lookup();
    let number = lookup.as_ref().and_then(|lookup| lookup.number(paths));
    (lookup, number.map(|(number, _)| number))
}

/// Remembers that the game is to start anyway, for as long as it's on those
/// entries. With `Gone` or an error nothing was saved, and the next start
/// asks again.
pub fn accept_warning(paths: &Paths, about: &Warned) -> crate::error::Result<Guarded> {
    library::set_anticheat_accepted_for(paths, &about.name, about.added, None, &about.entries)
}

/// Forgets what was accepted for games that have left the list, so one that
/// comes back asks again. An entry that's gone, or no reason to warn any
/// more, is forgotten whatever the game. Any other is kept for a game whose
/// Steam number isn't known, as after the cache was cleared, or whose title
/// isn't while it's needed, as with a Steam library that isn't mounted. What
/// can't be saved is noticed again the next time.
pub(super) fn forget_left(paths: &Paths) {
    let accepted = library::load(paths)
        .environments
        .into_iter()
        .filter(|(_, entry)| !entry.anticheat_accepted.is_empty());
    let mut accepted = accepted.peekable();
    if accepted.peek().is_none() {
        return;
    }
    let Some(list) = load(paths).and_then(|saved| saved.copy) else {
        return;
    };
    let warns = |entry: &&Listed| AntiCheatStatus::of(&entry.status).is_some();
    let listed: HashSet<&str> = list.entries.iter().filter(warns).map(Listed::id).collect();
    // Only for where Steam is, which names a Steam game.
    let global = GlobalConfig::load(paths).unwrap_or_default();
    let steam = SteamFiles::with_global(paths, &global);
    for (name, entry) in accepted {
        let Ok(environment) = Environment::load(paths, &name) else {
            continue;
        };
        let (lookup, number) = number_of(paths, &environment.config, &entry);
        let is_decided = lookup.is_none_or(|lookup| lookup.is_number_decided(paths));
        let title = || match &environment.config.kind {
            // Not the title it was imported with, which may be another.
            Kind::Proxied(proxied) => steam.name(&proxied.app_id).map(str::to_owned),
            Kind::Wine(_) | Kind::Native => Some(report::title_of(paths, &global, &environment)),
        };
        // None when it can't be told which entries the game is on.
        let found = is_decided.then(|| find(&list.entries, number, title));
        let on = found
            .flatten()
            .map(|found| problem(found).map_or_else(Vec::new, |(_, on)| on));
        let before = entry.anticheat_accepted;
        let still: Vec<String> = before
            .iter()
            .filter(|id| listed.contains(id.as_str()))
            .filter(|id| on.as_ref().is_none_or(|on| on.contains(id)))
            .cloned()
            .collect();
        if still != before {
            let _ = library::set_anticheat_accepted_for(
                paths,
                &name,
                entry.added,
                Some(&before),
                &still,
            );
        }
    }
}

impl Online {
    /// Gets the list if it's time to, and reports what came of it once it's
    /// saved. Without a report nothing was asked. `wanted` and `waiting` are
    /// as for `ask`.
    pub fn ask_anticheat(
        &self,
        wanted: &mut dyn FnMut() -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(AntiCheatReport),
        cancel: &Token,
    ) -> Result<End> {
        self.ask_anticheat_on(Capabilities::current(), wanted, waiting, report, cancel)
    }

    pub(super) fn ask_anticheat_on(
        &self,
        capabilities: Capabilities,
        wanted: &mut dyn FnMut() -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(AntiCheatReport),
        cancel: &Token,
    ) -> Result<End> {
        // Before there's any waiting for a turn.
        if capabilities.is_macos() || !is_due(&self.paths) {
            return Ok(End::Done);
        }
        // Held on to, since the cache may be cleared before the answer that
        // it's still right.
        let old = load(&self.paths).and_then(|saved| saved.copy);
        let request = Request {
            etag: old.as_ref().and_then(|copy| copy.etag.as_deref()),
            size_limit: SIZE_LIMIT,
            ..Request::new(Source::GitHub, LIST)
        };
        let mut kept = None;
        let mut is_dropped = false;
        let outcome = self.ask_and_settle(
            &request,
            &mut || is_due(&self.paths) && wanted(),
            &|| true,
            waiting,
            &mut |outcome| {
                let now = Timestamp::now();
                let said = match outcome {
                    Outcome::Answer(answer) => parse(&answer.body)
                        .map(|entries| ListCopy {
                            fetched: now,
                            etag: answer.etag.clone(),
                            entries,
                        })
                        .ok_or_else(|| text!("core-details-malformed")),
                    Outcome::Unchanged => Ok(ListCopy {
                        fetched: now,
                        ..old.clone().expect("only a saved list has an ETag to send")
                    }),
                    // The list has moved, so there's no answer in this.
                    Outcome::Unknown => {
                        Err(text!("core-details-answered", status = "404 Not Found"))
                    }
                    Outcome::Failed(reason) => Err(reason.clone()),
                    _ => return None,
                };
                if !self.is_allowed() {
                    is_dropped = true;
                    return None;
                }
                let answered = match &said {
                    Ok(_) => Answered::Found,
                    Err(reason) => Answered::Failed(reason.clone()),
                };
                let (ask_again, unsaved) = keep_until(&self.paths, said, now);
                kept = Some(AntiCheatReport {
                    answered,
                    ask_again,
                    unsaved,
                });
                None
            },
            cancel,
        )?;
        if let Some(kept) = kept {
            forget_left(&self.paths);
            report(kept);
        }
        if is_dropped {
            return Ok(End::Canceled);
        }
        Ok(End::of(&outcome).unwrap_or(End::Done))
    }
}

/// Saves a list with nothing on it that isn't due for a week, for tests of
/// what else is asked for.
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub fn keep_fresh_anticheat_list(paths: &Paths) {
    let copy = ListCopy {
        fetched: Timestamp::now(),
        etag: None,
        entries: Vec::new(),
    };
    assert_eq!(keep(paths, Ok(copy), Timestamp::now()), None);
}

#[cfg(test)]
mod tests;
