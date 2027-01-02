//! Going online for game details: the one way any of these requests is sent,
//! for the app and the terminal alike.
//!
//! Requests go out one at a time on the whole computer, 2 seconds apart, and
//! each hop of a redirect is a request of its own. What a source answers says
//! how long it's left alone.
//!
//! `Online::ask_steam` and `Online::ask_gamesdb` look games up and save what
//! comes back, and `show` says what there is to show of it, without going
//! online. `Online::ask_rating` and `rated` do the same for ProtonDB's rating,
//! which goes by a game's number on Steam, and `Online::ask_rating_of` finds the
//! number first. `check_number` asks what a number is
//! before a game is given it. `Online::ask_anticheat` gets the list of games
//! whose anti-cheat doesn't work on Linux, and `warned` finds a game in it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use jiff::Timestamp;

use crate::cancel::Token;
use crate::paths::Paths;
use crate::text::{Text, text};

mod again;
mod anticheat;
mod ask;
mod check;
mod clean;
mod fill;
mod game;
mod genre;
mod genre_cache;
mod matching;
mod number;
mod one_rating;
mod rating;
mod request;
mod saved;
mod show;
mod steam;
mod turn;

pub use again::{ask_again, is_due};
#[cfg(any(test, feature = "test-support"))]
pub use anticheat::keep_fresh_anticheat_list;
pub use anticheat::{
    AntiCheat, AntiCheatReport, AntiCheatStatus, AntiCheatWarning, Warned, accept_warning,
    is_due as is_anticheat_due, warned, warned_on,
};
pub use ask::{Answered, End, Report};
pub use check::{Asker, Check, Found, NotAsked, check_number};
pub use clean::line as clean_name;
pub use fill::{Fill, Next, Progress, Waiting, Wants, Why, is_allowed};
pub use game::{Game, steam_title};
pub use genre::{Genre, Genres};
pub use genre_cache::GenreCache;
pub use one_rating::{AskedRating, RatingNeed, RatingProblem, rating_need};
pub use rating::{
    NumberFrom, Rated, Rating, RatingCopy, RatingReport, SavedRating, Tier, can_be_rated,
    can_be_rated_on, rated, rated_on,
};
pub(crate) use saved::steam_number;
pub use saved::{GoodCopy, Language, Record, Saved, Store, StoreId, load};
pub use show::{
    Day, Details, Links, Shown, genres, protondb_page, search as pcgamingwiki, show, show_with,
};

use request::{Address, Fetched};
use turn::{Pause, Start, Turns};

/// From the end of one request to the start of the next.
const GAP: Duration = Duration::from_secs(2);
/// What a request gets in all, its redirects included. Waiting for a turn
/// doesn't count.
const TIME_LIMIT: Duration = Duration::from_secs(30);
const SIZE_LIMIT: usize = 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

/// Whom a request asks. Each is paused on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Steam,
    GamesDb,
    ProtonDb,
    GitHub,
}

impl Source {
    /// The key its pause is saved under, and its name in `--json`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::GamesDb => "gamesdb",
            Self::ProtonDb => "protondb",
            Self::GitHub => "github",
        }
    }

    fn says_slow_down(self, status: u16) -> bool {
        match status {
            429 => true,
            403 => matches!(self, Self::Steam | Self::ProtonDb),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub source: Source,
    /// Has to be HTTPS.
    pub url: &'a str,
    /// The saved copy's ETag, so an unchanged answer isn't sent again.
    pub etag: Option<&'a str>,
    /// The largest answer taken, in bytes.
    pub size_limit: usize,
}

impl<'a> Request<'a> {
    pub fn new(source: Source, url: &'a str) -> Self {
        Self {
            source,
            url,
            etag: None,
            size_limit: SIZE_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub body: Vec<u8>,
    pub etag: Option<String>,
}

/// What came of asking. A reader that can't use an answer turns it into
/// `Unknown` or `Failed` itself before `ask_again`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Answer(Answer),
    /// The copy the request's ETag names is still right.
    Unchanged,
    /// The server doesn't know what was asked for.
    Unknown,
    Failed(Text),
    /// The source said to slow down, and isn't asked before `until`.
    SlowDown {
        until: Timestamp,
    },
    /// The source couldn't be reached, and isn't asked before `until`.
    NoConnection {
        until: Timestamp,
    },
    /// Nothing was sent, since the source is still waiting.
    Paused {
        until: Timestamp,
    },
    /// Nothing was sent, since the caller's check said no.
    NotNeeded,
    Canceled,
}

/// Why a request isn't sent yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// Another request is out, maybe another wineo's.
    Turn,
    /// The last request only just ended.
    Gap,
}

/// Names the server a test puts in every source's place.
pub const TEST_ADDRESS: &str = "WINEO_TEST_DETAILS_API";

fn address_for(set: Option<&str>) -> Result<Address> {
    Address::select(cfg!(debug_assertions), set)
}

/// Whether requests go to the test's server with `TEST_ADDRESS` set to `set`,
/// and not to the real sources. Every test that could send one asks this
/// first: how core was built decides, and a test can't see that by itself.
pub fn is_test_address(set: Option<&str>) -> bool {
    address_for(set).is_ok_and(|address| address.0.is_some())
}

/// Sends requests for game details.
pub struct Online {
    paths: Paths,
    client: reqwest::Client,
    address: Address,
    turns: Turns,
    time_limit: Duration,
    /// Asked right before every request goes out, and again right before
    /// anything from its answer is saved.
    allowed: Option<Box<dyn Fn() -> bool + Send + Sync>>,
    /// How many requests went out, redirects included.
    sent: AtomicUsize,
}

impl Online {
    pub fn new(paths: &Paths) -> Result<Self> {
        let set = std::env::var(TEST_ADDRESS).ok();
        Self::at(paths, address_for(set.as_deref())?, GAP, TIME_LIMIT)
    }

    fn at(paths: &Paths, address: Address, gap: Duration, time_limit: Duration) -> Result<Self> {
        Ok(Self {
            paths: paths.clone(),
            client: request::client(&address)?,
            address,
            turns: Turns::new(paths, gap),
            time_limit,
            allowed: None,
            sent: AtomicUsize::new(0),
        })
    }

    /// Asks only while `allowed` says so. What a game's answer says isn't
    /// saved once it has stopped saying so, and asking ends as if canceled.
    fn only_while(mut self, allowed: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        self.allowed = Some(Box::new(allowed));
        self
    }

    fn sent(&self) -> usize {
        self.sent.load(Ordering::Relaxed)
    }

    fn is_allowed(&self) -> bool {
        self.allowed.as_ref().is_none_or(|allowed| allowed())
    }

    /// Sends `request` once it's its turn, however long that takes.
    ///
    /// `wanted` runs right before each request goes out, while no other can,
    /// and says whether the answer is still needed and still allowed.
    /// `waiting` is told once if the request has to wait. An error means that
    /// the turn couldn't be taken or recorded, and that nothing more was sent.
    pub fn ask(
        &self,
        request: &Request<'_>,
        wanted: &mut dyn FnMut() -> bool,
        waiting: &mut dyn FnMut(Wait),
        cancel: &Token,
    ) -> Result<Outcome> {
        self.ask_and_settle(request, wanted, &|| true, waiting, &mut |_| None, cancel)
    }

    /// `ask`, with `settle` run on the answer before the next request may go
    /// out, so what it saves is there for that one's check. It says whether
    /// this counts as the source working or failing, or None for neither. It
    /// isn't run when the source has to wait, or for a request that wasn't
    /// sent or was canceled.
    ///
    /// `wanted` may read a lot of files. Whether this is still allowed comes
    /// after that and after the turn is recorded, and then `is_current`,
    /// which mustn't read anything: nothing slow is left between them and the
    /// request. With a no from either it isn't sent, and ends as if canceled.
    fn ask_and_settle(
        &self,
        request: &Request<'_>,
        wanted: &mut dyn FnMut() -> bool,
        is_current: &dyn Fn() -> bool,
        waiting: &mut dyn FnMut(Wait),
        settle: &mut dyn FnMut(&Outcome) -> Option<bool>,
        cancel: &Token,
    ) -> Result<Outcome> {
        #[cfg(test)]
        assert!(self.address.0.is_some(), "a test never asks a real source");
        let mut url = self.address.place(request.url)?;
        let mut time_left = self.time_limit;
        let mut told = false;
        let mut waiting = |wait| {
            if !std::mem::replace(&mut told, true) {
                waiting(wait);
            }
        };
        let mut redirects = 0;
        loop {
            let start = self
                .turns
                .take(request.source, wanted, &mut waiting, cancel)?;
            let mut turn = match start {
                Start::Go(turn) => turn,
                Start::Paused(until) => return Ok(Outcome::Paused { until }),
                Start::NotNeeded => return Ok(Outcome::NotNeeded),
                Start::Canceled => return Ok(Outcome::Canceled),
            };
            if !self.is_allowed() || !is_current() {
                turn.undo();
                return Ok(Outcome::Canceled);
            }
            self.sent.fetch_add(1, Ordering::Relaxed);
            let started = Instant::now();
            let fetched = request::fetch(&self.client, &url, request, time_left, cancel);
            time_left = time_left.saturating_sub(started.elapsed());
            let now = Timestamp::now();
            let (outcome, pause) = match fetched {
                Ok(Fetched::Redirect(to)) => {
                    let refused = if to.origin() != url.origin() {
                        Some(text!("core-details-other-server"))
                    } else if redirects == MAX_REDIRECTS {
                        Some(text!("core-details-redirects"))
                    } else if time_left.is_zero() {
                        Some(text!("core-details-too-slow"))
                    } else {
                        None
                    };
                    let Some(reason) = refused else {
                        turn.end(now, None);
                        url = to;
                        redirects += 1;
                        continue;
                    };
                    (Outcome::Failed(reason), None)
                }
                Ok(Fetched::SlowDown { said }) => {
                    let until = again::slow_down_until(said.as_deref(), now);
                    (
                        Outcome::SlowDown { until },
                        Some(Pause::SlowDown(request.source, until)),
                    )
                }
                Ok(Fetched::NoConnection) => {
                    let until = again::no_connection_until(now);
                    (
                        Outcome::NoConnection { until },
                        Some(Pause::NoConnection(request.source, until)),
                    )
                }
                Ok(Fetched::Done(outcome)) => (outcome, None),
                Err(error) => {
                    turn.end(now, None);
                    return Err(error);
                }
            };
            if pause.is_none()
                && outcome != Outcome::Canceled
                && let Some(worked) = settle(&outcome)
            {
                turn.record(request.source, worked, now);
            }
            turn.end(now, pause);
            return Ok(outcome);
        }
    }
}

#[cfg(test)]
mod tests;
