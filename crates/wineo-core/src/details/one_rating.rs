//! Everything one game's rating takes, one request after the other, for a
//! command that asks about it now: its number on Steam, when that isn't known
//! yet, and then what ProtonDB says about the number.

use anyhow::Result;
use jiff::Timestamp;

use super::ask::{Answered, End, Report};
use super::game::{Game, Lookup};
use super::number::{self, State};
use super::rating::{self, Rated, RatingReport, can_be_rated_on, rated_on};
use super::saved::Language;
use super::{Online, Source, Wait};
use crate::cancel::Token;
use crate::capabilities::Capabilities;
use crate::paths::Paths;
use crate::source::Platform;
use crate::text::{Message, Text};

/// Whether a game's rating is to be asked for, going by what's saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatingNeed {
    Ask,
    /// ProtonDB has answered, if only that it has no reports, or the game has
    /// no number to ask about.
    Nothing,
    /// Asking failed, and isn't done again before then.
    Later(Timestamp),
}

/// Why a game's rating couldn't be asked for to the end.
#[derive(Debug, Clone)]
pub enum RatingProblem {
    Failed {
        reason: Text,
        ask_again: Timestamp,
    },
    /// It failed before, and it's too soon.
    Later(Timestamp),
    /// The source has to be left alone, or it was canceled. Never `Done`.
    Stopped {
        source: Source,
        end: End,
    },
}

/// What `Online::ask_rating_of` came to.
#[derive(Debug, Clone, Default)]
pub struct AskedRating {
    /// What `rated` says now, with an answer that couldn't be saved too.
    pub rated: Option<Rated>,
    pub problem: Option<RatingProblem>,
    /// Why something couldn't be written to the cache folder.
    pub unsaved: Option<Message>,
}

/// What a game that can be rated still needs. A saved rating is enough,
/// however old. A GOG or Epic game without details has no number yet, so it
/// needs nothing until they're there.
pub fn rating_need(paths: &Paths, game: Game<'_>, now: Timestamp) -> RatingNeed {
    let Some(lookup) = game.lookup() else {
        return RatingNeed::Nothing;
    };
    match lookup.number_state(paths, now) {
        State::Settled(None) => RatingNeed::Nothing,
        State::Settled(Some(number)) => need_of(paths, number, now),
        State::Ask(_) | State::Decide(_) => RatingNeed::Ask,
        State::Later => match lookup.number(paths) {
            // The old match stays until there's a new one.
            Some((number, _)) if need_of(paths, number, now) == RatingNeed::Nothing => {
                RatingNeed::Nothing
            }
            _ => RatingNeed::Later(again_at(paths, &lookup, now)),
        },
    }
}

fn need_of(paths: &Paths, number: u32, now: Timestamp) -> RatingNeed {
    match rating::load(paths, number) {
        Some(saved) if saved.copy.is_some() => RatingNeed::Nothing,
        Some(saved) if !saved.is_due(now) => RatingNeed::Later(saved.ask_again),
        _ => RatingNeed::Ask,
    }
}

fn again_at(paths: &Paths, lookup: &Lookup, now: Timestamp) -> Timestamp {
    number::again_at(paths, &lookup.id).unwrap_or(now)
}

impl Online {
    /// Asks for what a game's rating needs, and with `is_refresh` for the
    /// rating again whatever is saved. Nothing for a game that gets none.
    /// `waiting` is as for `ask`.
    pub fn ask_rating_of(
        &self,
        game: Game<'_>,
        steam_platform: Option<Platform>,
        is_refresh: bool,
        waiting: &mut dyn FnMut(Wait),
        cancel: &Token,
    ) -> Result<AskedRating> {
        let capabilities = Capabilities::current();
        self.ask_rating_on(
            capabilities,
            game,
            steam_platform,
            is_refresh,
            waiting,
            cancel,
        )
    }

    fn ask_rating_on(
        &self,
        capabilities: Capabilities,
        game: Game<'_>,
        steam_platform: Option<Platform>,
        is_refresh: bool,
        waiting: &mut dyn FnMut(Wait),
        cancel: &Token,
    ) -> Result<AskedRating> {
        let mut asked = AskedRating::default();
        let lookup = game.lookup();
        let Some(lookup) =
            lookup.filter(|_| can_be_rated_on(capabilities, game.config, steam_platform))
        else {
            return Ok(asked);
        };
        let mut fresh = None;
        if let Some(number) = self.find_number(&lookup, is_refresh, &mut asked, waiting, cancel)? {
            fresh = self.ask_for(number, is_refresh, &mut asked, waiting, cancel)?;
        }
        asked.rated = rated_on(capabilities, &self.paths, game, steam_platform);
        if let (Some(rated), Some(fresh)) = (&mut asked.rated, fresh)
            && rated.app_id == fresh.app_id
        {
            rated.rating = fresh.saved.copy;
        }
        Ok(asked)
    }

    /// None too when it isn't known yet, with why in `asked`.
    fn find_number(
        &self,
        lookup: &Lookup,
        is_refresh: bool,
        asked: &mut AskedRating,
        waiting: &mut dyn FnMut(Wait),
        cancel: &Token,
    ) -> Result<Option<u32>> {
        let state = || lookup.number_state(&self.paths, Timestamp::now());
        // By then, every number that failed can be asked about.
        let first = if is_refresh {
            lookup.number_state(&self.paths, Timestamp::MAX)
        } else {
            state()
        };
        let mut reports: Vec<Report> = Vec::new();
        if let State::Ask(numbers) = first {
            let end = self.ask_steam(
                &numbers,
                Language::English,
                &mut |id| {
                    let is_due = |due: &[u32]| {
                        let number = id.steam_number();
                        number.is_some_and(|number| due.contains(&number))
                    };
                    is_refresh || matches!(state(), State::Ask(due) if is_due(&due))
                },
                waiting,
                &mut |report| reports.push(report),
                cancel,
            )?;
            asked.unsaved = reports.iter_mut().find_map(|report| report.unsaved.take());
            if end != End::Done {
                let source = Source::Steam;
                asked.problem = Some(RatingProblem::Stopped { source, end });
            }
            if asked.unsaved.is_some() || asked.problem.is_some() {
                return Ok(None);
            }
        }
        if let State::Decide(_) = state() {
            asked.unsaved = self.decide_number(&lookup.id, cancel)?;
            if asked.unsaved.is_some() || cancel.is_canceled() {
                return Ok(None);
            }
        }
        if let State::Settled(number) = state() {
            return Ok(number);
        }
        let ask_again = again_at(&self.paths, lookup, Timestamp::now());
        let reason = reports
            .into_iter()
            .find_map(|report| match report.answered {
                Answered::Failed(reason) => Some(reason),
                Answered::Found | Answered::Unknown => None,
            });
        asked.problem = Some(match reason {
            Some(reason) => RatingProblem::Failed { reason, ask_again },
            None => RatingProblem::Later(ask_again),
        });
        Ok(None)
    }

    fn ask_for(
        &self,
        number: u32,
        is_refresh: bool,
        asked: &mut AskedRating,
        waiting: &mut dyn FnMut(Wait),
        cancel: &Token,
    ) -> Result<Option<RatingReport>> {
        let need = || need_of(&self.paths, number, Timestamp::now());
        match need() {
            RatingNeed::Nothing if !is_refresh => return Ok(None),
            RatingNeed::Later(at) if !is_refresh => {
                asked.problem = Some(RatingProblem::Later(at));
                return Ok(None);
            }
            _ => {}
        }
        let mut kept = None;
        let end = self.ask_rating(
            number,
            &mut || is_refresh || need() == RatingNeed::Ask,
            waiting,
            &mut |report| kept = Some(report),
            cancel,
        )?;
        if end != End::Done {
            let source = Source::ProtonDb;
            asked.problem = Some(RatingProblem::Stopped { source, end });
        }
        if let Some(report) = &mut kept {
            asked.unsaved = report.unsaved.take();
            if let Answered::Failed(reason) = &report.answered {
                asked.problem = Some(RatingProblem::Failed {
                    reason: reason.clone(),
                    ask_again: report.saved.ask_again,
                });
            }
        }
        Ok(kept)
    }
}

#[cfg(test)]
mod tests;
