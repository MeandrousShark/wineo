//! Which Steam number a GOG or Epic game has: what was decided, kept beside
//! its details with GamesDB's answer it was decided from. One that someone gave
//! the game goes before it, which `game::Lookup` sees to.

use std::path::PathBuf;

use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::Online;
use super::matching;
use super::saved::{self, Language, Record, Saved, Store, StoreId};
use crate::cancel::Token;
use crate::paths::Paths;
use crate::text::Message;

#[derive(Serialize, Deserialize)]
struct Contents {
    store: Store,
    id: String,
    /// What GamesDB said then. Any change in it is a reason to decide again,
    /// since Steam may say something else by now too.
    from: Record,
    /// None when no number, or more than one, is the game's.
    app_id: Option<u32>,
}

/// How far finding a game's number is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum State {
    /// There's nothing to look up, or not yet.
    Settled(Option<u32>),
    /// Steam has to be asked about these.
    Ask(Vec<u32>),
    /// Steam has answered for every number, so it can be decided.
    Decide(Option<u32>),
    /// A number failed, and it's too soon to ask again.
    Later,
}

pub(super) fn path(paths: &Paths, id: &StoreId) -> PathBuf {
    let name = format!("number-{}.json", id.file_name());
    paths.details_dir().join(name)
}

/// None too for a number that can't have come from the answer beside it.
fn load(paths: &Paths, id: &StoreId) -> Option<Contents> {
    let contents: Contents = saved::read(&path(paths, id))?;
    let is_listed = |number| matching::numbers(&contents.from).contains(&number);
    (contents.store == id.store()
        && contents.id == id.as_str()
        && contents.app_id.is_none_or(is_listed))
    .then_some(contents)
}

/// The game's number on Steam as last decided, which stays until there's a
/// new answer to go by and that one is decided. Never goes online.
pub(super) fn current(paths: &Paths, id: &StoreId) -> Option<u32> {
    id.steam_number()
        .or_else(|| load(paths, id).and_then(|contents| contents.app_id))
}

/// Whether what `current` says was decided, and isn't just not known yet.
pub(super) fn is_decided(paths: &Paths, id: &StoreId) -> bool {
    id.steam_number().is_some() || load(paths, id).is_some()
}

fn about(paths: &Paths, number: u32) -> Option<Saved> {
    saved::load(paths, &StoreId::steam(number), Language::English)
}

/// What GamesDB said last. A game it has nothing about has no numbers, though
/// an older copy is kept to show.
fn record(paths: &Paths, id: &StoreId) -> Option<Record> {
    let saved = saved::load(paths, id, Language::English)?;
    if saved.is_unknown {
        return Some(Record::default());
    }
    Some(saved.copy?.record)
}

pub(super) fn state(paths: &Paths, id: &StoreId, now: Timestamp) -> State {
    if let Some(number) = id.steam_number() {
        return State::Settled(Some(number));
    }
    let decided = load(paths, id);
    let Some(record) = record(paths, id) else {
        return State::Settled(decided.and_then(|contents| contents.app_id));
    };
    match decided {
        Some(contents) if contents.from == record => State::Settled(contents.app_id),
        _ => undecided(paths, &record, now),
    }
}

fn undecided(paths: &Paths, record: &Record, now: Timestamp) -> State {
    let numbers = matching::numbers(record);
    let answers: Vec<(u32, Option<Saved>)> = numbers
        .into_iter()
        .map(|number| (number, about(paths, number)))
        .collect();
    let due: Vec<u32> = answers
        .iter()
        .filter(|(_, saved)| saved.as_ref().is_none_or(|saved| saved.is_due(now)))
        .map(|(number, _)| *number)
        .collect();
    if !due.is_empty() {
        return State::Ask(due);
    }
    let mut same = Vec::new();
    for (number, saved) in answers {
        // One that failed may be the right one, or a second one.
        let Some(saved) = saved.filter(|saved| saved.failures == 0) else {
            return State::Later;
        };
        if let Some(copy) = saved.copy.filter(|_| !saved.is_unknown)
            && matching::is_same(record, &copy.record)
        {
            same.push(number);
        }
    }
    State::Decide(match same[..] {
        [number] => Some(number),
        _ => None,
    })
}

/// When the first of the numbers that failed can be asked about again. None
/// when none has.
pub(super) fn again_at(paths: &Paths, id: &StoreId) -> Option<Timestamp> {
    let record = record(paths, id)?;
    let saved = matching::numbers(&record).into_iter();
    saved
        .filter_map(|number| about(paths, number))
        .filter(|saved| saved.failures > 0)
        .map(|saved| saved.ask_again)
        .min()
}

/// Whether every number still to be decided by has been tried, whatever came
/// of it.
pub(super) fn were_tried(paths: &Paths, numbers: &[u32]) -> bool {
    numbers.iter().all(|number| about(paths, *number).is_some())
}

impl Online {
    /// Decides the number of `id` if Steam has answered for all that could be
    /// it. Sends nothing. Gives back why it couldn't be saved.
    ///
    /// Waits for its turn as a request does: an answer another wineo saves
    /// meanwhile would leave this one's decision the older of the two.
    pub(super) fn decide_number(&self, id: &StoreId, cancel: &Token) -> Result<Option<Message>> {
        let Some(_lock) = self.turns.hold(&|| {}, cancel)? else {
            return Ok(None);
        };
        // `hold` looks at the token only while it waits.
        if cancel.is_canceled() {
            return Ok(None);
        }
        Ok(self.decide_in_turn(id).err())
    }

    /// `decide_number` for who holds the lock already. Says whether it did.
    pub(super) fn decide_in_turn(&self, id: &StoreId) -> std::result::Result<bool, Message> {
        let Some(record) = record(&self.paths, id) else {
            return Ok(false);
        };
        if id.steam_number().is_some()
            || load(&self.paths, id).is_some_and(|decided| decided.from == record)
        {
            return Ok(false);
        }
        let State::Decide(app_id) = undecided(&self.paths, &record, Timestamp::now()) else {
            return Ok(false);
        };
        if !self.is_allowed() {
            return Ok(false);
        }
        let contents = Contents {
            store: id.store(),
            id: id.as_str().to_owned(),
            from: record,
            app_id,
        };
        saved::write(&path(&self.paths, id), &contents).map_or(Ok(true), Err)
    }
}

#[cfg(test)]
mod tests;
