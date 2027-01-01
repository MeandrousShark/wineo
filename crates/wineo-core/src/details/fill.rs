//! The app's own look through the library: every game with nothing saved,
//! one request at a time, and the game whose panel is open ahead of them.
//!
//! `Fill::turn` sends at most one request, so whoever runs it can show how
//! far it got, and stop, between any two.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use anyhow::Result;
use jiff::Timestamp;

use super::ask::SteamQueue;
use super::saved::{self, Language, Saved, Store, StoreId};
use super::{End, Online, Report, Source};
use crate::cancel::Token;
use crate::environment::{self, Environment};
use crate::library;
use crate::paths::Paths;
use crate::text::Message;

/// How long a new import can go unnoticed when nobody says there is one.
const LOOK_AGAIN: Duration = Duration::from_secs(30);
/// Everything is read again this often, for what a look at the names alone
/// doesn't show: an id changed by hand, or a cleared cache.
const LIST_AGAIN: Duration = Duration::from_secs(10 * 60);

/// Whether wineo may look details up by itself: after a clear yes, and never
/// from a portable folder.
pub fn is_allowed(paths: &Paths) -> bool {
    paths.portable_root().is_none() && library::load(paths).details.lookup == Some(true)
}

/// How many games have been tried, whatever came of it. Two copies of one
/// game count as two.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub tried: usize,
    pub total: usize,
}

impl Progress {
    /// None when the library can't be read.
    pub fn of(paths: &Paths) -> Option<Self> {
        List::read(paths).map(|list| list.progress())
    }

    pub fn is_done(self) -> bool {
        self.tried >= self.total
    }
}

/// A source that isn't asked for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waiting {
    pub source: Source,
    pub why: Why,
    pub until: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// It said to slow down.
    SlowDown,
    NoConnection,
    /// It kept failing, or was already waiting when this began.
    Paused,
}

/// What the app wants right now. Read again before every request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wants {
    /// The environment whose panel is open.
    pub front: Option<String>,
    pub language: Language,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Go on with another turn. These games have something new saved.
    Again(Vec<StoreId>),
    /// Nothing to do for this long, unless something changes.
    Wait(Duration),
    /// It isn't allowed any more, or not yet.
    Off,
    Canceled,
    /// An answer couldn't be saved, so asking more would be for nothing.
    Stuck(Message),
}

struct Game {
    name: String,
    id: StoreId,
}

/// The library's games with a store id, the newest first.
#[derive(Default)]
struct List {
    /// Every environment, those without an id too.
    names: Vec<String>,
    games: Vec<Game>,
    saved: HashMap<StoreId, Vec<Saved>>,
}

impl List {
    /// None when it can't be told which games there are, which isn't the same
    /// as none.
    fn read(paths: &Paths) -> Option<Self> {
        let names = environment::names(paths).ok()?;
        let entries = library::load(paths).environments;
        let mut games: Vec<(Option<Timestamp>, Game)> = names
            .iter()
            .filter_map(|name| {
                let id = id_of(paths, name)?;
                let added = entries.get(name).and_then(|entry| entry.added);
                let name = name.clone();
                Some((added, Game { name, id }))
            })
            .collect();
        games.sort_by_key(|(added, _)| std::cmp::Reverse(*added));
        let games: Vec<Game> = games.into_iter().map(|(_, game)| game).collect();
        // One unreadable config doesn't hold up the others.
        if games.is_empty() && names.iter().any(|name| is_unreadable(paths, name)) {
            return None;
        }
        let mut saved = HashMap::new();
        for game in &games {
            saved
                .entry(game.id.clone())
                .or_insert_with(|| saved_for(paths, &game.id));
        }
        Some(Self {
            names,
            games,
            saved,
        })
    }

    fn progress(&self) -> Progress {
        let tried = |game: &&Game| {
            self.saved
                .get(&game.id)
                .is_some_and(|saved| !saved.is_empty())
        };
        Progress {
            tried: self.games.iter().filter(tried).count(),
            total: self.games.len(),
        }
    }
}

fn id_of(paths: &Paths, name: &str) -> Option<StoreId> {
    StoreId::of(&Environment::load(paths, name).ok()?.config)
}

/// A broken config was read all the same, and one that's gone is no game.
fn is_unreadable(paths: &Paths, name: &str) -> bool {
    std::fs::read(paths.environment_config(name))
        .is_err_and(|error| error.kind() != std::io::ErrorKind::NotFound)
}

/// What's saved for `id` in any language.
fn saved_for(paths: &Paths, id: &StoreId) -> Vec<Saved> {
    id.languages()
        .iter()
        .filter_map(|language| saved::load(paths, id, *language))
        .collect()
}

/// Whether the fill asks for a game: there's nothing to show of it in any
/// language, and it isn't too soon.
fn is_missing(saved: &[Saved], now: Timestamp) -> bool {
    saved
        .iter()
        .all(|saved| saved.copy.is_none() && saved.is_due(now))
}

/// Whether the open panel asks for its game.
fn panel_needs(paths: &Paths, id: &StoreId, language: Language) -> bool {
    saved::load(paths, id, id.kept_in(language)).is_none_or(|saved| saved.is_due(Timestamp::now()))
}

fn source_of(id: &StoreId) -> Source {
    match id.store() {
        Store::Steam => Source::Steam,
        Store::Gog | Store::Epic => Source::GamesDb,
    }
}

pub struct Fill {
    paths: Paths,
    online: Online,
    /// As last read, which a failed read leaves alone.
    list: List,
    /// The last read worked, so `list` is all there is.
    is_list_whole: bool,
    steam: SteamQueue,
    others: VecDeque<StoreId>,
    /// Each with when it ends by a clock nobody can set.
    waiting: Vec<(Waiting, Instant)>,
    /// The last request was for the panel, so the fill has the next one.
    panel_was_last: bool,
    listed: Option<Instant>,
    looked: Option<Instant>,
}

impl Fill {
    pub fn new(paths: &Paths) -> Result<Self> {
        Ok(Self::with(paths, Online::new(paths)?))
    }

    pub(super) fn with(paths: &Paths, online: Online) -> Self {
        let checked = paths.clone();
        Self {
            paths: paths.clone(),
            online: online.only_while(move || is_allowed(&checked)),
            list: List::default(),
            is_list_whole: false,
            steam: SteamQueue::default(),
            others: VecDeque::new(),
            waiting: Vec::new(),
            panel_was_last: false,
            listed: None,
            looked: None,
        }
    }

    /// None while it isn't known which games there are.
    pub fn progress(&self) -> Option<Progress> {
        self.is_list_whole.then(|| self.list.progress())
    }

    /// The sources left alone for now.
    pub fn waiting(&self) -> Vec<Waiting> {
        self.waiting.iter().map(|(waiting, _)| *waiting).collect()
    }

    /// The library may have changed, so it's read again before the next turn.
    pub fn look_again(&mut self) {
        self.listed = None;
    }

    /// Brings the list of games up to date, if it may not be.
    pub fn refresh(&mut self) {
        if !is_allowed(&self.paths) {
            self.list = List::default();
            self.is_list_whole = false;
            self.listed = None;
            return;
        }
        let is_over = |at: Option<Instant>, after| at.is_none_or(|at| at.elapsed() >= after);
        if is_over(self.listed, LIST_AGAIN)
            || is_over(self.looked, LOOK_AGAIN)
                && (self.has_due_game() || self.names_have_changed())
        {
            self.read_list();
        } else if is_over(self.looked, LOOK_AGAIN) {
            self.looked = Some(Instant::now());
        }
    }

    fn names_have_changed(&self) -> bool {
        environment::names(&self.paths).is_ok_and(|names| names != self.list.names)
    }

    /// A game that has failed is waiting in no queue until its time comes.
    fn has_due_game(&self) -> bool {
        let now = Timestamp::now();
        let queued: HashSet<&StoreId> = self.others.iter().collect();
        self.list.saved.iter().any(|(id, saved)| {
            is_missing(saved, now) && !queued.contains(id) && !self.steam.contains(id)
        })
    }

    fn read_list(&mut self) {
        self.looked = Some(Instant::now());
        let list = List::read(&self.paths);
        self.is_list_whole = list.is_some();
        let Some(list) = list else {
            // Read again before the next turn.
            self.listed = None;
            return;
        };
        self.list = list;
        self.listed = self.looked;
        let now = Timestamp::now();
        let mut seen = HashSet::new();
        let (new, failed): (Vec<&StoreId>, Vec<&StoreId>) = self
            .list
            .games
            .iter()
            .map(|game| &game.id)
            .filter(|id| seen.insert(*id) && is_missing(&self.list.saved[*id], now))
            .partition(|id| self.list.saved[*id].is_empty());
        let (steam, others): (Vec<&StoreId>, Vec<&StoreId>) =
            new.into_iter().partition(|id| id.store() == Store::Steam);
        let (failed_steam, failed_others): (Vec<&StoreId>, Vec<&StoreId>) = failed
            .into_iter()
            .partition(|id| id.store() == Store::Steam);
        self.steam.replace(&steam, &failed_steam);
        self.others = others.into_iter().chain(failed_others).cloned().collect();
    }

    fn drop_ended_waits(&mut self) {
        let now = Timestamp::now();
        self.waiting
            .retain(|(waiting, until)| now < waiting.until && Instant::now() < *until);
    }

    fn is_waiting(&self, source: Source) -> bool {
        self.waiting
            .iter()
            .any(|(waiting, _)| waiting.source == source)
    }

    /// The open panel's game, if it has to be asked about and can be.
    fn front(&self, wants: &Wants) -> Option<StoreId> {
        let id = id_of(&self.paths, wants.front.as_deref()?)?;
        (!self.is_waiting(source_of(&id)) && panel_needs(&self.paths, &id, wants.language))
            .then_some(id)
    }

    fn next_source(&self) -> Option<Source> {
        let steam = (!self.steam.is_empty()).then_some(Source::Steam);
        let others = (!self.others.is_empty()).then_some(Source::GamesDb);
        [steam, others]
            .into_iter()
            .flatten()
            .find(|source| !self.is_waiting(*source))
    }

    /// Sends the next request, if there is one to send. An error means what
    /// it does for `Online::ask`, and no later turn would fare better.
    pub fn turn(&mut self, wants: &dyn Fn() -> Wants, cancel: &Token) -> Result<Next> {
        if cancel.is_canceled() {
            return Ok(Next::Canceled);
        }
        if !is_allowed(&self.paths) {
            return Ok(Next::Off);
        }
        // It was off when `refresh` last ran, and an unread library isn't an
        // empty one.
        if self.listed.is_none() {
            self.read_list();
        }
        let was_done = self.list.progress().is_done();
        self.drop_ended_waits();
        let source = self.next_source();
        let now_wanted = wants();
        let front = self
            .front(&now_wanted)
            .filter(|_| !(self.panel_was_last && source.is_some()));
        let mut reports = Vec::new();
        let sent = self.online.sent();
        let is_for_panel = front.is_some();
        let (source, end) = match (front, source) {
            (Some(id), _) => {
                let end = self.ask_for_panel(&id, &now_wanted, wants, &mut reports, cancel)?;
                (source_of(&id), end)
            }
            (None, Some(source)) => {
                let end = self.ask_for_fill(source, wants, &mut reports, cancel)?;
                (source, end)
            }
            (None, None) => return Ok(Next::Wait(self.idle())),
        };
        if self.online.sent() != sent {
            self.panel_was_last = is_for_panel;
        }
        if cancel.is_canceled() {
            return Ok(Next::Canceled);
        }
        self.note_end(source, end);
        for report in &reports {
            let saved = saved_for(&self.paths, &report.id);
            self.list.saved.insert(report.id.clone(), saved);
        }
        // Games may have come while the last one was asked about, and being
        // done is for good.
        if !was_done && self.list.progress().is_done() {
            self.read_list();
        }
        Ok(
            match reports.iter().find_map(|report| report.unsaved.clone()) {
                Some(reason) => Next::Stuck(reason),
                None => Next::Again(reports.into_iter().map(|report| report.id).collect()),
            },
        )
    }

    fn ask_for_panel(
        &self,
        id: &StoreId,
        wanted: &Wants,
        wants: &dyn Fn() -> Wants,
        reports: &mut Vec<Report>,
        cancel: &Token,
    ) -> Result<End> {
        let mut is_wanted = |id: &StoreId| {
            let now = wants();
            now == *wanted && self.front(&now).as_ref() == Some(id)
        };
        let mut report = |report| reports.push(report);
        if id.store() == Store::Steam {
            let number = id.as_str().parse().expect("a Steam id is a number");
            self.online.ask_next_steam(
                &mut SteamQueue::new(&[number]),
                &|| wants().language,
                &|| true,
                &mut is_wanted,
                &mut |_| {},
                &mut report,
                cancel,
            )
        } else {
            self.online
                .ask_gamesdb(id, &mut is_wanted, &mut |_| {}, &mut report, cancel)
        }
    }

    fn ask_for_fill(
        &mut self,
        source: Source,
        wants: &dyn Fn() -> Wants,
        reports: &mut Vec<Report>,
        cancel: &Token,
    ) -> Result<End> {
        let mut steam = std::mem::take(&mut self.steam);
        let mut others = std::mem::take(&mut self.others);
        // Found under the lock, when nothing else can be asking.
        let found = RefCell::new(Vec::new());
        let is_list_old = Cell::new(false);
        // A panel that opened while this waited goes first, unless it just
        // had its turn.
        let goes = || self.panel_was_last || self.front(&wants()).is_none();
        let mut is_wanted = |id: &StoreId| {
            let has_id =
                |game: &Game| game.id == *id && id_of(&self.paths, &game.name).as_ref() == Some(id);
            if !self.list.games.iter().any(has_id) {
                is_list_old.set(true);
                return false;
            }
            let saved = saved_for(&self.paths, id);
            let is_missing = is_missing(&saved, Timestamp::now());
            if !is_missing {
                found.borrow_mut().push((id.clone(), saved));
            }
            is_missing
        };
        let mut report = |report| reports.push(report);
        let asked = if source == Source::Steam {
            self.online.ask_next_steam(
                &mut steam,
                &|| wants().language,
                &goes,
                &mut is_wanted,
                &mut |_| {},
                &mut report,
                cancel,
            )
        } else {
            let id = others.pop_front().expect("only a full queue is asked");
            let has_yielded = Cell::new(false);
            let mut is_wanted = |id: &StoreId| {
                has_yielded.set(!goes());
                !has_yielded.get() && is_wanted(id)
            };
            let asked =
                self.online
                    .ask_gamesdb(&id, &mut is_wanted, &mut |_| {}, &mut report, cancel);
            if has_yielded.get() || !matches!(asked, Ok(End::Done)) {
                others.push_front(id);
            }
            asked
        };
        self.steam = steam;
        self.others = others;
        self.list.saved.extend(found.into_inner());
        if is_list_old.get() {
            self.listed = None;
        }
        asked
    }

    fn note_end(&mut self, source: Source, end: End) {
        let (why, until) = match end {
            End::Done | End::Canceled => return,
            End::SlowDown { until } => (Why::SlowDown, until),
            End::NoConnection { until } => (Why::NoConnection, until),
            End::Paused { until } => (Why::Paused, until),
        };
        let left = Duration::try_from(until.duration_since(Timestamp::now())).unwrap_or_default();
        self.waiting.retain(|(waiting, _)| waiting.source != source);
        self.waiting
            .push((Waiting { source, why, until }, Instant::now() + left));
    }

    /// Until a source's wait ends or it's time to look for new games.
    fn idle(&self) -> Duration {
        let now = Instant::now();
        let waits = self.waiting.iter().map(|(_, until)| *until - now);
        let look = self
            .looked
            .map_or(Duration::ZERO, |at| LOOK_AGAIN.saturating_sub(at.elapsed()));
        // Never at once, so a clock at odds with itself can't spin.
        waits.chain([look]).min().unwrap_or(look).max(MIN_IDLE)
    }
}

const MIN_IDLE: Duration = Duration::from_millis(50);

#[cfg(test)]
mod tests;
