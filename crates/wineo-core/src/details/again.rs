//! When to ask again.

use jiff::{SignedDuration, Timestamp};

use super::Outcome;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
pub(super) const DAY: SignedDuration = SignedDuration::from_hours(24);
const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);
const MONTH: SignedDuration = SignedDuration::from_hours(30 * 24);
pub(super) const NO_CONNECTION: SignedDuration = SignedDuration::from_mins(10);

/// When to ask for the same thing again. `failures` counts the ones in a row,
/// this one included. None when the outcome says nothing about what was asked
/// for, so its saved time and count stay as they are.
pub fn ask_again(outcome: &Outcome, failures: u32, now: Timestamp) -> Option<Timestamp> {
    match outcome {
        Outcome::Answer(_) | Outcome::Unchanged | Outcome::Unknown => Some(after(now, MONTH)),
        Outcome::Failed(_) => Some(failed_until(failures, now)),
        Outcome::SlowDown { .. }
        | Outcome::NoConnection { .. }
        | Outcome::Paused { .. }
        | Outcome::NotNeeded
        | Outcome::Canceled => None,
    }
}

/// Whether a time `ask_again` gave has come. `failures` is the count saved
/// with it, 0 after an answer. A time further ahead than such a count allows
/// is from a clock that has changed since, so it counts as past.
pub fn is_due(again: Timestamp, failures: u32, now: Timestamp) -> bool {
    !is_ahead(again, longest_wait(failures), now)
}

/// `ask_again` for a rating or the anti-cheat list, which change sooner than
/// a game's details do.
pub(super) fn rating_again(failures: u32, now: Timestamp) -> Timestamp {
    after(now, longest_rating_wait(failures))
}

/// `is_due` for a time `rating_again` gave.
pub(super) fn is_rating_due(again: Timestamp, failures: u32, now: Timestamp) -> bool {
    !is_ahead(again, longest_rating_wait(failures), now)
}

fn longest_rating_wait(failures: u32) -> SignedDuration {
    match failures {
        0 => WEEK,
        failures => longest_wait(failures),
    }
}

/// `failures` counts the ones in a row, the last one included.
pub(super) fn failed_until(failures: u32, now: Timestamp) -> Timestamp {
    after(now, longest_wait(failures.max(1)))
}

pub(super) fn longest_wait(failures: u32) -> SignedDuration {
    match failures {
        0 => MONTH,
        // 16 hours, the last wait short of a day, comes after five.
        1..=5 => HOUR * (1 << (failures - 1)),
        _ => DAY,
    }
}

/// Whether `until` is still to come, and no further away than a clock that
/// didn't change could have put it.
pub(super) fn is_ahead(until: Timestamp, longest: SignedDuration, now: Timestamp) -> bool {
    let left = until.duration_since(now);
    left.is_positive() && left <= longest
}

pub(super) fn no_connection_until(now: Timestamp) -> Timestamp {
    after(now, NO_CONNECTION)
}

/// `said` is the answer's Retry-After. One that can't be read, or that asks
/// for no wait at all, gets the hour a silent server does.
pub(super) fn slow_down_until(said: Option<&str>, now: Timestamp) -> Timestamp {
    let wait = said
        .and_then(|said| retry_after(said.trim(), now))
        .filter(|wait| wait.is_positive())
        .unwrap_or(HOUR);
    after(now, wait.min(DAY))
}

/// Seconds, or an HTTP date.
fn retry_after(said: &str, now: Timestamp) -> Option<SignedDuration> {
    if !said.is_empty() && said.bytes().all(|byte| byte.is_ascii_digit()) {
        // Only a number too large to hold fails here.
        return Some(said.parse().map_or(DAY, SignedDuration::from_secs));
    }
    let until = jiff::fmt::rfc2822::DateTimeParser::new()
        .parse_timestamp(said)
        .ok()?;
    Some(until.duration_since(now))
}

fn after(now: Timestamp, wait: SignedDuration) -> Timestamp {
    now.checked_add(wait).unwrap_or(Timestamp::MAX)
}

#[cfg(test)]
mod tests;
