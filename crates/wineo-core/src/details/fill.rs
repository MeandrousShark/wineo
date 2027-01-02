//! The app's own look through the library: every game with nothing saved,
//! one request at a time, and the game whose panel is open ahead of them.
//!
//! A game that can have a rating needs up to three things, one after the
//! other: its details, its number on Steam, and the rating for that number.
//! Steam's details come many at a time, so they're first. Then each game gets
//! all it needs before the next. The list for the anti-cheat warning goes
//! before all of them, and counts as no game.
//!
//! `Fill::turn` sends at most one request, so whoever runs it can show how
//! far it got, and stop, between any two.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use anyhow::Result;
use jiff::Timestamp;

use super::ask::SteamQueue;
use super::game::{Game as GameOf, Lookup};
use super::number::{self, State};
use super::saved::{self, Language, Saved, Store, StoreId};
use super::{End, Online, Report, Source, anticheat, rating};
use crate::cancel::Token;
use crate::capabilities::Capabilities;
use crate::config::Kind;
use crate::environment::{self, Environment};
use crate::library;
use crate::paths::Paths;
use crate::refresh::SteamFiles;
use crate::steam::AppInfoCache;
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

/// How many games have had all they need tried, whatever came of it. Two copies of one
/// game count as two.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub tried: usize,
    pub total: usize,
}

impl Progress {
    /// None when the library can't be read.
    pub fn of(paths: &Paths) -> Option<Self> {
        List::read(paths, &AppInfoCache::new(), Capabilities::current()).map(|list| list.progress())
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
    lookup: Lookup,
    /// Whether it gets a rating too.
    is_rated: bool,
}

/// One thing to ask for about a game.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Details,
    /// Steam, about these numbers, one of which may be the game's, or about
    /// the one it was given.
    Numbers(Vec<u32>),
    /// Nobody: the answers are all here, and only have to be gone by.
    Decide,
    Rating(u32),
}

impl Step {
    fn source(&self, id: &StoreId) -> Option<Source> {
        match self {
            Self::Details => Some(source_of(id)),
            Self::Numbers(_) => Some(Source::Steam),
            Self::Decide => None,
            Self::Rating(_) => Some(Source::ProtonDb),
        }
    }
}

/// What came of a request.
struct Asked {
    end: End,
    reports: Vec<Report>,
    /// Games besides those in `reports` that have something new.
    changed: Vec<StoreId>,
    unsaved: Option<Message>,
}

impl Asked {
    fn new() -> Self {
        Self {
            end: End::Done,
            reports: Vec::new(),
            changed: Vec::new(),
            unsaved: None,
        }
    }
}

/// The library's games that can be looked up, the newest first.
#[derive(Default)]
struct List {
    /// Every environment, those that can't be looked up too.
    names: Vec<String>,
    games: Vec<Game>,
    saved: HashMap<StoreId, Vec<Saved>>,
    /// Games whose number or rating is still to be tried.
    unrated: HashSet<Lookup>,
    /// Whether any environment could be on the anti-cheat list, one without an
    /// id too.
    can_warn: bool,
}

impl List {
    /// None when it can't be told which games there are, which isn't the same
    /// as none.
    fn read(paths: &Paths, appinfo: &AppInfoCache, capabilities: Capabilities) -> Option<Self> {
        let names = environment::names(paths).ok()?;
        let entries = library::load(paths).environments;
        let steam = SteamFiles::new(paths).with_appinfo(Some(appinfo));
        let mut can_warn = false;
        let mut games: Vec<(Option<Timestamp>, Game)> = names
            .iter()
            .filter_map(|name| {
                let environment = Environment::load(paths, name).ok()?;
                let is_rated = is_rated(&environment, &steam, capabilities);
                can_warn |= is_rated;
                let entry = entries.get(name);
                let app_id = entry.and_then(|entry| entry.app_id);
                let lookup = GameOf::new(&environment.config, app_id).lookup()?;
                let game = Game {
                    name: name.clone(),
                    lookup,
                    is_rated,
                };
                Some((entry.and_then(|entry| entry.added), game))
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
                .entry(game.lookup.id.clone())
                .or_insert_with(|| saved_for(paths, &game.lookup.id));
        }
        let now = Timestamp::now();
        let unrated = games
            .iter()
            .filter(|game| game.is_rated && is_unrated(paths, &game.lookup, now))
            .map(|game| game.lookup.clone())
            .collect();
        Some(Self {
            names,
            games,
            saved,
            unrated,
            can_warn,
        })
    }

    fn progress(&self) -> Progress {
        let tried = |game: &&Game| {
            let has_details = self
                .saved
                .get(&game.lookup.id)
                .is_some_and(|saved| !saved.is_empty());
            has_details && !(game.is_rated && self.unrated.contains(&game.lookup))
        };
        Progress {
            tried: self.games.iter().filter(tried).count(),
            total: self.games.len(),
        }
    }
}

fn lookup_of(paths: &Paths, name: &str) -> Option<Lookup> {
    let config = Environment::load(paths, name).ok()?.config;
    // A batch looks at 50 of Steam's own games, which can't be given one.
    let app_id = match config.kind {
        Kind::Wine(_) => library::load(paths)
            .environments
            .get(name)
            .and_then(|entry| entry.app_id),
        Kind::Proxied(_) | Kind::Native => None,
    };
    GameOf::new(&config, app_id).lookup()
}

fn is_rated(environment: &Environment, steam: &SteamFiles<'_>, capabilities: Capabilities) -> bool {
    let platform = match &environment.config.kind {
        Kind::Proxied(proxied) => steam.platform(&proxied.app_id),
        Kind::Wine(_) | Kind::Native => None,
    };
    rating::can_be_rated_on(capabilities, &environment.config, platform)
}

/// Whether the number or the rating of a game that gets one is still to be
/// tried.
fn is_unrated(paths: &Paths, lookup: &Lookup, now: Timestamp) -> bool {
    match lookup.number_state(paths, now) {
        State::Settled(number) | State::Decide(number) => {
            number.is_some_and(|number| rating::load(paths, number).is_none())
        }
        State::Ask(numbers) => !number::were_tried(paths, &numbers),
        State::Later => false,
    }
}

/// What a game that gets a rating still needs for it, the first to ask for
/// first. None waits for another, so a source that's left alone holds up only
/// its own. The open panel wants a newer rating once it's time, and the fill
/// only one where there's none.
fn rating_steps(paths: &Paths, lookup: &Lookup, is_panel: bool, now: Timestamp) -> Vec<Step> {
    let number = match lookup.number_state(paths, now) {
        State::Settled(Some(number)) => number,
        State::Ask(numbers) => return vec![Step::Numbers(numbers)],
        State::Decide(_) => return vec![Step::Decide],
        State::Settled(None) | State::Later => return Vec::new(),
    };
    let is_wanted = rating::load(paths, number)
        .is_none_or(|saved| saved.is_due(now) && (is_panel || saved.copy.is_none()));
    let rating = is_wanted.then_some(Step::Rating(number));
    // What Steam calls it is shown too, and it may have been given while Steam
    // couldn't be asked.
    let title = lookup
        .to_name()
        .filter(|number| is_missing(&saved_for(paths, &StoreId::steam(*number)), now))
        .map(|number| Step::Numbers(vec![number]));
    rating.into_iter().chain(title).collect()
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
    /// Games that need anything but details from Steam.
    others: VecDeque<Lookup>,
    /// Numbers Steam is being asked about, for each game. Kept so that those
    /// that failed together stay apart.
    numbers: HashMap<Lookup, SteamQueue>,
    /// Counted once, a game stays so, or a game that recovers or has a new
    /// number would bring the bar back.
    counted: HashSet<Lookup>,
    appinfo: AppInfoCache,
    capabilities: Capabilities,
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
            numbers: HashMap::new(),
            counted: HashSet::new(),
            appinfo: AppInfoCache::new(),
            capabilities: Capabilities::current(),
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
        let queued: HashSet<&Lookup> = self.others.iter().collect();
        self.list.games.iter().any(|game| {
            let id = &game.lookup.id;
            let has_details_due = || {
                id.store() == Store::Steam
                    && is_missing(&self.list.saved[id], now)
                    && !self.steam.contains(id)
            };
            has_details_due()
                || !queued.contains(&game.lookup) && !self.fill_steps(&game.lookup, now).is_empty()
        })
    }

    /// What the fill can do next about a game, the first to do first, but for
    /// details from Steam.
    fn fill_steps(&self, lookup: &Lookup, now: Timestamp) -> Vec<Step> {
        if lookup.id.store() != Store::Steam
            && let Some(saved) = self.list.saved.get(&lookup.id)
            && is_missing(saved, now)
        {
            return vec![Step::Details];
        }
        let is_it = |game: &Game| game.is_rated && game.lookup == *lookup;
        if !self.list.games.iter().any(is_it) {
            return Vec::new();
        }
        rating_steps(&self.paths, lookup, false, now)
    }

    /// Whether what `step` asks for about a game has failed before.
    fn is_retry(&self, lookup: &Lookup, step: &Step) -> bool {
        match step {
            Step::Details => !self.list.saved[&lookup.id].is_empty(),
            Step::Numbers(numbers) => number::were_tried(&self.paths, numbers),
            Step::Decide => false,
            Step::Rating(number) => rating::load(&self.paths, *number).is_some(),
        }
    }

    fn read_list(&mut self) {
        self.looked = Some(Instant::now());
        let list = List::read(&self.paths, &self.appinfo, self.capabilities);
        self.is_list_whole = list.is_some();
        let Some(list) = list else {
            // Read again before the next turn.
            self.listed = None;
            return;
        };
        self.keep_counted(&list);
        self.list = list;
        self.listed = self.looked;
        self.count();
        anticheat::forget_left(&self.paths);
        let now = Timestamp::now();
        let mut seen = HashSet::new();
        let lookups = self.list.games.iter().map(|game| &game.lookup);
        let lookups: Vec<&Lookup> = lookups.filter(|lookup| seen.insert(*lookup)).collect();
        let mut seen_ids = HashSet::new();
        let ids = lookups.iter().map(|lookup| &lookup.id);
        let ids: Vec<&StoreId> = ids.filter(|id| seen_ids.insert(*id)).collect();
        let (steam, failed_steam): (Vec<&StoreId>, Vec<&StoreId>) = ids
            .iter()
            .copied()
            .filter(|id| id.store() == Store::Steam && is_missing(&self.list.saved[*id], now))
            .partition(|id| self.list.saved[*id].is_empty());
        self.steam.replace(&steam, &failed_steam);
        let mut others: Vec<(bool, Lookup)> = lookups
            .iter()
            .filter_map(|lookup| {
                let steps = self.fill_steps(lookup, now);
                Some((self.is_retry(lookup, steps.first()?), (*lookup).clone()))
            })
            .collect();
        others.sort_by_key(|(is_retry, _)| *is_retry);
        self.others = others.into_iter().map(|(_, lookup)| lookup).collect();
        self.numbers.retain(|lookup, _| seen.contains(lookup));
    }

    /// A number given to a counted game, or taken back, doesn't make it a new
    /// one.
    fn keep_counted(&mut self, new: &List) {
        let games = self.list.games.iter();
        let old: HashMap<&str, &Lookup> = games
            .map(|game| (game.name.as_str(), &game.lookup))
            .collect();
        for game in &new.games {
            if old.get(game.name.as_str()).is_some_and(|old| {
                old.id == game.lookup.id && **old != game.lookup && self.counted.contains(*old)
            }) {
                self.counted.insert(game.lookup.clone());
            }
        }
    }

    /// Takes note of the games that have had everything tried. One whose
    /// details are gone again counts as new.
    fn count(&mut self) {
        let List {
            games,
            saved,
            unrated,
            ..
        } = &mut self.list;
        let has_details = |lookup: &Lookup| {
            let saved = saved.get(&lookup.id);
            saved.is_some_and(|saved| !saved.is_empty())
        };
        self.counted.retain(has_details);
        unrated.retain(|lookup| !self.counted.contains(lookup));
        let lookups = games.iter().map(|game| &game.lookup);
        let tried = lookups.filter(|lookup| has_details(lookup) && !unrated.contains(*lookup));
        self.counted.extend(tried.cloned());
    }

    /// Reads again what's saved about `ids`, and about the games that `ids`
    /// are the numbers of.
    fn reread(&mut self, ids: &[StoreId]) {
        let now = Timestamp::now();
        for id in ids {
            if let Some(saved) = self.list.saved.get_mut(id) {
                *saved = saved_for(&self.paths, id);
            }
        }
        for game in self.list.games.iter().filter(|game| game.is_rated) {
            if !ids.contains(&game.lookup.id) {
                continue;
            }
            if is_unrated(&self.paths, &game.lookup, now) {
                self.list.unrated.insert(game.lookup.clone());
            } else {
                self.list.unrated.remove(&game.lookup);
            }
        }
        self.count();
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

    fn can_go(&self, id: &StoreId, step: &Step) -> bool {
        step.source(id)
            .is_none_or(|source| !self.is_waiting(source))
    }

    /// The open panel's game and what to ask for, if it needs anything that
    /// can be asked for now.
    fn front(&self, wants: &Wants) -> Option<(Lookup, Step)> {
        let name = wants.front.as_deref()?;
        let lookup = lookup_of(&self.paths, name)?;
        let id = &lookup.id;
        if self.can_go(id, &Step::Details) && panel_needs(&self.paths, id, wants.language) {
            return Some((lookup, Step::Details));
        }
        let step = rating_steps(&self.paths, &lookup, true, Timestamp::now())
            .into_iter()
            .find(|step| self.can_go(id, step))?;
        // Steam's files are only read for a game that needs something.
        self.is_rated_now(name).then_some((lookup, step))
    }

    fn is_rated_now(&self, name: &str) -> bool {
        let steam = SteamFiles::new(&self.paths).with_appinfo(Some(&self.appinfo));
        Environment::load(&self.paths, name)
            .is_ok_and(|game| is_rated(&game, &steam, self.capabilities))
    }

    /// The fill's next game and what to ask for. A game's step is worked out
    /// when it's due, since the one before decides it.
    fn next(&mut self) -> Option<(Lookup, Step)> {
        let now = Timestamp::now();
        let mut at = 0;
        while let Some(lookup) = self.others.get(at) {
            let steps = self.fill_steps(lookup, now);
            if steps.is_empty() {
                self.others.remove(at);
                continue;
            }
            let mut steps = steps.into_iter();
            if let Some(step) = steps.find(|step| self.can_go(&lookup.id, step)) {
                return Some((lookup.clone(), step));
            }
            at += 1;
        }
        None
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
        let needs_list = self.list.can_warn
            && !self.is_waiting(Source::GitHub)
            && anticheat::is_due(&self.paths);
        let has_batch = !needs_list && !self.steam.is_empty() && !self.is_waiting(Source::Steam);
        let next = if needs_list || has_batch {
            None
        } else {
            self.next()
        };
        let is_fill_idle = !needs_list && !has_batch && next.is_none();
        let now_wanted = wants();
        let front = self
            .front(&now_wanted)
            .filter(|_| is_fill_idle || !self.panel_was_last);
        let sent = self.online.sent();
        let is_for_panel = front.is_some();
        let (source, asked) = if let Some((lookup, step)) = front {
            let source = step.source(&lookup.id);
            let asked = self.ask_for_panel(&lookup, &step, &now_wanted, wants, cancel)?;
            (source, asked)
        } else if needs_list {
            (Some(Source::GitHub), self.ask_for_list(wants, cancel)?)
        } else if has_batch {
            (Some(Source::Steam), self.ask_for_batch(wants, cancel)?)
        } else if let Some((lookup, step)) = next {
            let asked = self.ask_for_fill(&lookup, &step, wants, cancel)?;
            (step.source(&lookup.id), asked)
        } else {
            return Ok(Next::Wait(self.idle()));
        };
        if self.online.sent() != sent {
            self.panel_was_last = is_for_panel;
        }
        if cancel.is_canceled() {
            return Ok(Next::Canceled);
        }
        if let Some(source) = source {
            self.note_end(source, asked.end);
        }
        let mut changed: Vec<StoreId> = asked
            .reports
            .iter()
            .map(|report| report.id.clone())
            .collect();
        let named = self.games_named_by(&changed);
        for id in asked.changed.into_iter().chain(named) {
            if !changed.contains(&id) {
                changed.push(id);
            }
        }
        self.reread(&changed);
        // Games may have come while the last one was asked about, and being
        // done is for good.
        if !was_done && self.list.progress().is_done() {
            self.read_list();
        }
        let unsaved = asked
            .reports
            .into_iter()
            .find_map(|report| report.unsaved)
            .or(asked.unsaved);
        Ok(match unsaved {
            Some(reason) => Next::Stuck(reason),
            None => Next::Again(changed),
        })
    }

    fn ask_for_panel(
        &mut self,
        lookup: &Lookup,
        step: &Step,
        wanted: &Wants,
        wants: &dyn Fn() -> Wants,
        cancel: &Token,
    ) -> Result<Asked> {
        let mut numbers = self.numbers_for(lookup, step);
        let this = &*self;
        let mut is_wanted = || {
            let now = wants();
            now == *wanted
                && this
                    .front(&now)
                    .is_some_and(|(front, now)| front == *lookup && now == *step)
        };
        let asked = if *step == Step::Details && lookup.id.store() == Store::Steam {
            let number = lookup.id.steam_number().expect("a Steam id is a number");
            let mut asked = Asked::new();
            asked.end = this.online.ask_next_steam(
                &mut SteamQueue::new(&[number]),
                &|| wants().language,
                &|| true,
                &mut |_| is_wanted(),
                &mut |_| {},
                &mut |report| asked.reports.push(report),
                cancel,
            )?;
            Ok(asked)
        } else {
            this.ask_step(lookup, step, &mut numbers, &|| true, &mut is_wanted, cancel)
        };
        self.keep_numbers(lookup, numbers);
        asked
    }

    fn ask_for_list(&self, wants: &dyn Fn() -> Wants, cancel: &Token) -> Result<Asked> {
        let mut asked = Asked::new();
        asked.end = self.online.ask_anticheat_on(
            self.capabilities,
            &mut || self.goes(wants),
            &mut |_| {},
            &mut |report| asked.unsaved = report.unsaved,
            cancel,
        )?;
        Ok(asked)
    }

    /// Details of many Steam games in one request.
    fn ask_for_batch(&mut self, wants: &dyn Fn() -> Wants, cancel: &Token) -> Result<Asked> {
        let mut steam = std::mem::take(&mut self.steam);
        // Found under the lock, when nothing else can be asking.
        let found = RefCell::new(Vec::new());
        let is_list_old = Cell::new(false);
        let goes = || self.goes(wants);
        let mut is_wanted = |id: &StoreId| {
            if !self.has_details_of(id) {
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
        let mut asked = Asked::new();
        let end = self.online.ask_next_steam(
            &mut steam,
            &|| wants().language,
            &goes,
            &mut is_wanted,
            &mut |_| {},
            &mut |report| asked.reports.push(report),
            cancel,
        );
        self.steam = steam;
        self.list.saved.extend(found.into_inner());
        if is_list_old.get() {
            self.listed = None;
        }
        asked.end = end?;
        Ok(asked)
    }

    fn ask_for_fill(
        &mut self,
        lookup: &Lookup,
        step: &Step,
        wants: &dyn Fn() -> Wants,
        cancel: &Token,
    ) -> Result<Asked> {
        let mut numbers = self.numbers_for(lookup, step);
        let is_list_old = Cell::new(false);
        let is_found = Cell::new(false);
        let this = &*self;
        let mut is_wanted = || {
            let is_there = match step {
                Step::Details => this.has_details_of(&lookup.id),
                _ => this.has_rated(lookup),
            };
            if !is_there {
                is_list_old.set(true);
                return false;
            }
            let now = Timestamp::now();
            let is_wanted = match step {
                Step::Details => is_missing(&saved_for(&this.paths, &lookup.id), now),
                _ => rating_steps(&this.paths, lookup, false, now).contains(step),
            };
            is_found.set(!is_wanted);
            is_wanted
        };
        let goes = || this.goes(wants);
        let asked = this.ask_step(lookup, step, &mut numbers, &goes, &mut is_wanted, cancel);
        self.keep_numbers(lookup, numbers);
        if is_list_old.get() {
            self.listed = None;
            // While the library can't be read, this would be asked forever.
            self.others.retain(|other| other != lookup);
        }
        if is_found.get() {
            self.reread(std::slice::from_ref(&lookup.id));
        }
        asked
    }

    /// Whether the fill still goes first. A panel that opened while this
    /// waited does, unless it just had its turn.
    fn goes(&self, wants: &dyn Fn() -> Wants) -> bool {
        self.panel_was_last || self.front(&wants()).is_none()
    }

    /// Whether a game in the list still gets its details by this id.
    fn has_details_of(&self, id: &StoreId) -> bool {
        self.list.games.iter().any(|game| {
            game.lookup.id == *id
                && lookup_of(&self.paths, &game.name).is_some_and(|now| now.id == *id)
        })
    }

    /// Whether a game in the list is still looked up by this, and gets a
    /// rating now.
    fn has_rated(&self, lookup: &Lookup) -> bool {
        self.list.games.iter().any(|game| {
            game.lookup == *lookup
                && lookup_of(&self.paths, &game.name).as_ref() == Some(lookup)
                && self.is_rated_now(&game.name)
        })
    }

    /// Takes the queue for `step`'s numbers, with only those in it.
    fn numbers_for(&mut self, lookup: &Lookup, step: &Step) -> SteamQueue {
        let mut queue = self.numbers.remove(lookup).unwrap_or_default();
        if let Step::Numbers(numbers) = step {
            let ids: Vec<StoreId> = numbers.iter().copied().map(StoreId::steam).collect();
            let has_failed = |id: &&StoreId| {
                saved::load(&self.paths, id, Language::English)
                    .is_some_and(|saved| saved.failures > 0)
            };
            let (failed, new): (Vec<&StoreId>, Vec<&StoreId>) = ids.iter().partition(has_failed);
            queue.replace(&new, &failed);
        }
        queue
    }

    fn keep_numbers(&mut self, lookup: &Lookup, queue: SteamQueue) {
        if !queue.is_empty() {
            self.numbers.insert(lookup.clone(), queue);
        }
    }

    /// Asks for one step of one game, at most once. `goes` says whether its
    /// turn is still its own, and `is_wanted` whether it's still needed.
    fn ask_step(
        &self,
        lookup: &Lookup,
        step: &Step,
        numbers: &mut SteamQueue,
        goes: &dyn Fn() -> bool,
        is_wanted: &mut dyn FnMut() -> bool,
        cancel: &Token,
    ) -> Result<Asked> {
        let id = &lookup.id;
        let mut asked = Asked::new();
        let mut report = |report| asked.reports.push(report);
        match step {
            Step::Details => {
                let mut is_wanted = |_: &StoreId| goes() && is_wanted();
                asked.end = self.online.ask_gamesdb(
                    id,
                    &mut is_wanted,
                    &mut |_| {},
                    &mut report,
                    cancel,
                )?;
            }
            Step::Numbers(_) => {
                asked.end = self.online.ask_next_steam(
                    numbers,
                    &|| Language::English,
                    goes,
                    &mut |_| is_wanted(),
                    &mut |_| {},
                    &mut report,
                    cancel,
                )?;
                if !asked.reports.is_empty() {
                    self.decide(id, &mut asked, cancel)?;
                }
            }
            Step::Decide => self.decide(id, &mut asked, cancel)?,
            Step::Rating(number) => {
                asked.end = self.online.ask_rating(
                    *number,
                    &mut || goes() && is_wanted(),
                    &mut |_| {},
                    &mut |report| {
                        asked.changed = self.games_with(*number);
                        if !asked.changed.contains(id) {
                            asked.changed.push(id.clone());
                        }
                        asked.unsaved = report.unsaved;
                    },
                    cancel,
                )?;
            }
        }
        Ok(asked)
    }

    fn decide(&self, id: &StoreId, asked: &mut Asked, cancel: &Token) -> Result<()> {
        asked.changed.push(id.clone());
        asked.unsaved = self.online.decide_number(id, cancel)?;
        Ok(())
    }

    fn games_with(&self, number: u32) -> Vec<StoreId> {
        let games = self.list.games.iter().map(|game| &game.lookup);
        let has_it = |lookup: &&Lookup| {
            let current = lookup.number(&self.paths);
            current.is_some_and(|(current, _)| current == number)
        };
        let ids: HashSet<&StoreId> = games.filter(has_it).map(|lookup| &lookup.id).collect();
        ids.into_iter().cloned().collect()
    }

    /// The games that show what Steam calls one of `ids`.
    fn games_named_by(&self, ids: &[StoreId]) -> Vec<StoreId> {
        let numbers: HashSet<u32> = ids.iter().filter_map(StoreId::steam_number).collect();
        let games = self.list.games.iter().map(|game| &game.lookup);
        games
            .filter(|lookup| lookup.to_name().is_some_and(|it| numbers.contains(&it)))
            .map(|lookup| lookup.id.clone())
            .collect()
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
