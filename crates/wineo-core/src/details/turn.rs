//! One request at a time on the whole computer, with a gap between them.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use jiff::{SignedDuration, Timestamp};
use rustix::fs::{FlockOperation, flock};
use serde::{Deserialize, Serialize};

use super::again::{self, is_ahead};
use super::{Source, Wait};
use crate::cancel::Token;
use crate::error::IoContext;
use crate::files;
use crate::gog::folder::{FolderError, lock_file};
use crate::paths::Paths;
use crate::text::text;

/// How long a wait goes on at most before it looks at the token again.
const CANCEL_CHECK: Duration = Duration::from_millis(50);

/// How many failures in a row make a source wait.
const FAILURES_TO_PAUSE: u32 = 3;

/// What the state file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    last_end: Option<Timestamp>,
    /// Set while a request is out. Found under the lock, it means that its
    /// sender died, so when that request ended isn't known.
    sending: bool,
    /// Sources that said to slow down, by id. A map, so a source a newer
    /// wineo added stays.
    paused_until: BTreeMap<String, Timestamp>,
    /// Sources that couldn't be reached. Apart from the others, since these
    /// pauses are shorter, and so is what a changed clock may make of them.
    unreachable_until: BTreeMap<String, Timestamp>,
    /// Sources whose last requests failed. Kept here so a row of failures
    /// goes on after a restart.
    failing: BTreeMap<String, Failing>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Failing {
    in_a_row: u32,
    /// Set from the third on.
    until: Option<Timestamp>,
}

impl Failing {
    /// What the wait after a failed game goes by: 1 for the failure that
    /// first makes the source wait.
    fn step(&self) -> u32 {
        self.in_a_row.saturating_sub(FAILURES_TO_PAUSE - 1)
    }

    fn longest(&self) -> SignedDuration {
        again::longest_wait(self.step().max(1))
    }
}

impl State {
    /// How much of `gap` is left. An end in the future is from before the
    /// clock was set back, so all of it is.
    fn gap_left(&self, gap: Duration, now: Timestamp) -> Duration {
        if self.sending {
            return gap;
        }
        let Some(end) = self.last_end else {
            return Duration::ZERO;
        };
        Duration::try_from(now.duration_since(end)).map_or(gap, |since| gap.saturating_sub(since))
    }

    /// Takes `now` for the last end when there's no telling when it was: its
    /// sender died, or the clock was set back since. Whether it did.
    fn settle_end(&mut self, now: Timestamp) -> bool {
        let is_unknown = self.sending || self.last_end.is_some_and(|end| end > now);
        if is_unknown {
            self.sending = false;
            self.last_end = Some(now);
        }
        is_unknown
    }

    fn paused_until(&self, source: Source, now: Timestamp) -> Option<Timestamp> {
        let ahead = |pauses: &BTreeMap<String, Timestamp>, longest| {
            pauses
                .get(source.id())
                .copied()
                .filter(|until| is_ahead(*until, longest, now))
        };
        let failing = self.failing.get(source.id()).and_then(|failing| {
            failing
                .until
                .filter(|until| is_ahead(*until, failing.longest(), now))
        });
        ahead(&self.paused_until, again::DAY)
            .max(ahead(&self.unreachable_until, again::NO_CONNECTION))
            .max(failing)
    }

    fn record(&mut self, source: Source, worked: bool, now: Timestamp) {
        if worked {
            self.failing.remove(source.id());
            return;
        }
        let failing = self.failing.entry(source.id().into()).or_default();
        failing.in_a_row = failing.in_a_row.saturating_add(1);
        failing.until = match failing.step() {
            0 => None,
            step => Some(again::failed_until(step, now)),
        };
    }

    /// Drops pauses further ahead than their rule allows, which are from
    /// before the clock was set back. Kept, they'd count again once it was
    /// set forward.
    fn drop_unreal_pauses(&mut self, now: Timestamp) {
        let real = |until: Timestamp, longest| until.duration_since(now) <= longest;
        self.paused_until
            .retain(|_, until| real(*until, again::DAY));
        self.unreachable_until
            .retain(|_, until| real(*until, again::NO_CONNECTION));
        for failing in self.failing.values_mut() {
            let longest = failing.longest();
            failing.until = failing.until.filter(|until| real(*until, longest));
        }
    }
}

pub(super) enum Pause {
    SlowDown(Source, Timestamp),
    NoConnection(Source, Timestamp),
}

pub(super) enum Start {
    Go(Turn),
    Paused(Timestamp),
    NotNeeded,
    Canceled,
}

pub(super) struct Turns {
    lock: PathBuf,
    state: PathBuf,
    pub(super) gap: Duration,
}

impl Turns {
    pub(super) fn new(paths: &Paths, gap: Duration) -> Self {
        Self {
            lock: paths.details_lock(),
            state: paths.details_turns(),
            gap,
        }
    }

    /// Waits for the gap without the lock, so anyone else waiting has as good
    /// a chance at the next turn, and asks about it again with the lock held:
    /// another request may have gone out meanwhile. The state is written
    /// before `Go`, so a request whose end couldn't be recorded is never sent.
    pub(super) fn take(
        &self,
        source: Source,
        wanted: &mut dyn FnMut() -> bool,
        waiting: &mut dyn FnMut(Wait),
        cancel: &Token,
    ) -> Result<Start> {
        let waiting = std::cell::RefCell::new(waiting);
        let (lock, mut state) = loop {
            if cancel.is_canceled() {
                return Ok(Start::Canceled);
            }
            let Some(lock) = self.hold(&|| waiting.borrow_mut()(Wait::Turn), cancel)? else {
                return Ok(Start::Canceled);
            };
            let mut state = self.read()?;
            let now = Timestamp::now();
            if let Some(until) = state.paused_until(source, now) {
                return Ok(Start::Paused(until));
            }
            let gap = state.gap_left(self.gap, now);
            if gap.is_zero() {
                break (lock, state);
            }
            // Or the whole gap would be left each time this looks.
            if state.settle_end(now) {
                files::write_atomic(&self.state, encode(&state))?;
            }
            drop(lock);
            waiting.borrow_mut()(Wait::Gap);
            sleep(gap, cancel);
        };
        if cancel.is_canceled() {
            return Ok(Start::Canceled);
        }
        if !wanted() {
            return Ok(Start::NotNeeded);
        }
        state.drop_unreal_pauses(Timestamp::now());
        state.sending = true;
        files::write_atomic(&self.state, encode(&state))?;
        Ok(Start::Go(Turn {
            _lock: lock,
            path: self.state.clone(),
            state,
        }))
    }

    /// The lock alone, for what's saved without a request of its own. None
    /// when canceled. `waiting` runs while another request holds it.
    pub(super) fn hold(&self, waiting: &dyn Fn(), cancel: &Token) -> Result<Option<Lock>> {
        let locked = lock_file(&self.lock, true, &|| {
            waiting();
            cancel.is_canceled()
        });
        match locked {
            Ok(file) => Ok(Some(Lock(file))),
            Err(error)
                if matches!(
                    error.downcast_ref::<FolderError>(),
                    Some(FolderError::Canceled)
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// A missing or damaged file is an empty one. One that can't be read may
    /// hold a pause, so that's an error.
    fn read(&self) -> Result<State> {
        let bytes = files::read_optional(&self.state)
            .context(|| text!("core-files-read", path = self.state))?;
        Ok(bytes
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default())
    }
}

/// Held for one request.
pub(super) struct Turn {
    _lock: Lock,
    path: PathBuf,
    state: State,
}

impl Turn {
    /// Counts a request that worked or failed. Enough failures in a row make
    /// the source wait, and one that worked ends the row.
    pub(super) fn record(&mut self, source: Source, worked: bool, now: Timestamp) {
        self.state.record(source, worked, now);
    }

    /// Takes back that a request is out, since none was sent. The next one
    /// waits no longer for this.
    pub(super) fn undo(mut self) {
        self.state.sending = false;
        // As in `end`, a failure only makes the next one wait the whole gap.
        let _ = files::write_atomic(&self.path, encode(&self.state));
    }

    /// Records that the request ended at `now`, and lets the next one go.
    pub(super) fn end(mut self, now: Timestamp, pause: Option<Pause>) {
        self.state.sending = false;
        self.state.last_end = Some(now);
        match pause {
            Some(Pause::SlowDown(source, until)) => {
                self.state.paused_until.insert(source.id().into(), until);
            }
            Some(Pause::NoConnection(source, until)) => {
                self.state
                    .unreachable_until
                    .insert(source.id().into(), until);
            }
            None => {}
        }
        // The answer is here and worth keeping even if this fails. The file
        // still says `sending` then, so the next request waits the whole gap.
        let _ = files::write_atomic(&self.path, encode(&self.state));
    }
}

pub(super) struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        // A forked child must not extend this holder's lifetime.
        let _ = flock(&self.0, FlockOperation::Unlock);
    }
}

fn encode(state: &State) -> Vec<u8> {
    serde_json::to_vec(state).expect("times and flags are JSON")
}

/// Timed on the monotonic clock, so setting the clock during it doesn't
/// change how long it is.
fn sleep(wait: Duration, cancel: &Token) {
    let started = Instant::now();
    while !cancel.is_canceled() {
        let left = wait.saturating_sub(started.elapsed());
        if left.is_zero() {
            return;
        }
        // In pieces, since a cancel that lands just before the token starts
        // to wait doesn't wake it.
        cancel.wait_timeout(left.min(CANCEL_CHECK));
    }
}

#[cfg(test)]
mod tests;
