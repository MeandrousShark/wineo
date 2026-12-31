//! Looking games up and saving what comes back.

use std::collections::{HashSet, VecDeque};

use anyhow::Result;
use jiff::Timestamp;
use wineo_gog::gamesdb;

use super::saved::{self, Language, Record, Said, Saved, Store, StoreId};
use super::steam;
use super::{Online, Outcome, Request, Source, Wait};
use crate::cancel::Token;
use crate::text::{Message, Text, text};

/// What asking about one game came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answered {
    Found,
    /// The source doesn't know it, or has nothing about it.
    Unknown,
    Failed(Text),
}

#[derive(Debug, Clone)]
pub struct Report {
    pub id: StoreId,
    pub answered: Answered,
    /// What's kept now, which may be an older copy.
    pub saved: Saved,
    /// Why it couldn't be written to the cache folder.
    pub unsaved: Option<Message>,
}

/// Why asking ended. After anything but `Done`, the games there was no report
/// for weren't asked about, and none of them is to blame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Every game had a report, but for those no longer wanted.
    Done,
    SlowDown {
        until: Timestamp,
    },
    NoConnection {
        until: Timestamp,
    },
    /// The source was still waiting, or has just failed too often.
    Paused {
        until: Timestamp,
    },
    Canceled,
}

/// What became of one request to Steam.
enum Step {
    /// Every game in it has its own answer.
    Settled,
    /// It failed for several games together, so there's no telling which of
    /// them it was.
    Split,
    /// Nothing was sent, since some games in it aren't to be asked for any
    /// more, or not with others.
    Fewer {
        together: Vec<u32>,
        alone: Vec<u32>,
    },
    End(End),
}

impl Online {
    /// Looks up `ids` on Steam in `language`, many at a time, and reports
    /// each once it's saved.
    ///
    /// Games that have failed before go last, each alone. When a request for
    /// several fails, the same ones are asked for one at a time. So one game
    /// that Steam can't answer for never costs the others their details.
    ///
    /// `wanted` runs for each game in a request right before it goes out,
    /// while no other can. One it says no to isn't asked for or reported. An
    /// error means what it does for `ask`.
    pub fn ask_steam(
        &self,
        ids: &[u32],
        language: Language,
        wanted: &mut dyn FnMut(&StoreId) -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(Report),
        cancel: &Token,
    ) -> Result<End> {
        let mut seen = HashSet::new();
        let mut together: VecDeque<u32> =
            ids.iter().copied().filter(|id| seen.insert(*id)).collect();
        // Failed before. `ask_group` finds them once it's their turn, when
        // what's saved can't change any more.
        let mut alone = VecDeque::new();
        // Asked for together without an answer.
        let mut split = VecDeque::new();
        loop {
            let group: Vec<u32> = if let Some(id) = split.pop_front() {
                vec![id]
            } else if !together.is_empty() {
                together.drain(..together.len().min(steam::GROUP)).collect()
            } else if let Some(id) = alone.pop_front() {
                vec![id]
            } else {
                return Ok(End::Done);
            };
            match self.ask_group(&group, language, wanted, waiting, report, cancel)? {
                Step::Settled => {}
                Step::Split => split.extend(group),
                Step::Fewer {
                    together: still,
                    alone: failed,
                } => {
                    for id in still.into_iter().rev() {
                        together.push_front(id);
                    }
                    alone.extend(failed);
                }
                Step::End(end) => return Ok(end),
            }
        }
    }

    fn has_failed(&self, id: u32, language: Language) -> bool {
        saved::load(&self.paths, &StoreId::steam(id), language)
            .is_some_and(|saved| saved.failures > 0)
    }

    fn ask_group(
        &self,
        group: &[u32],
        language: Language,
        wanted: &mut dyn FnMut(&StoreId) -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(Report),
        cancel: &Token,
    ) -> Result<Step> {
        let is_alone = group.len() == 1;
        let mut fewer = None;
        let mut all_wanted = || {
            let (alone, together): (Vec<u32>, Vec<u32>) = group
                .iter()
                .filter(|id| wanted(&StoreId::steam(**id)))
                .partition(|id| !is_alone && self.has_failed(**id, language));
            let all = together.len() == group.len();
            if !all {
                fewer = Some(Step::Fewer { together, alone });
            }
            all
        };
        let mut reports = Vec::new();
        let mut is_split = false;
        let mut settle = |outcome: &Outcome| {
            let said = match outcome {
                Outcome::Answer(answer) => steam::parse(&answer.body, group),
                Outcome::Failed(reason) => Err(reason.clone()),
                // Of the whole request, so it isn't about any game.
                _ => Err(text!("core-details-malformed")),
            };
            let said = match said {
                Ok(said) => said,
                Err(reason) if is_alone => vec![(group[0], Said::Failed(reason))],
                Err(_) => Vec::new(),
            };
            let is_answered = said
                .iter()
                .any(|(_, said)| !matches!(said, Said::Failed(_)));
            // With nothing about any of several games, the request failed,
            // and there's no telling which of them it was.
            if !is_answered && !is_alone {
                is_split = true;
                return None;
            }
            for (id, said) in said {
                reports.push(self.keep(&StoreId::steam(id), language, said));
            }
            Some(is_answered)
        };
        let url = steam::url(group, language);
        let outcome = self.ask_and_settle(
            &Request::new(Source::Steam, &url),
            &mut all_wanted,
            waiting,
            &mut settle,
            cancel,
        )?;
        reports.into_iter().for_each(report);
        Ok(if let Some(end) = End::of(&outcome) {
            Step::End(end)
        } else if let Some(fewer) = fewer {
            fewer
        } else if is_split {
            Step::Split
        } else {
            Step::Settled
        })
    }

    /// Looks up one game on GamesDB, which has English only, and reports it
    /// once it's saved. The callbacks are as for `ask_steam`.
    pub fn ask_gamesdb(
        &self,
        id: &StoreId,
        wanted: &mut dyn FnMut(&StoreId) -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(Report),
        cancel: &Token,
    ) -> Result<End> {
        // Saved under the same name, it would take the place of Steam's own.
        assert_ne!(
            id.store(),
            Store::Steam,
            "Steam's games are asked for there"
        );
        let url = id.gamesdb_url().expect("a StoreId can be asked for");
        let mut kept = None;
        let outcome = self.ask_and_settle(
            &Request::new(Source::GamesDb, &url),
            &mut || wanted(id),
            waiting,
            &mut |outcome| {
                let said = match outcome {
                    Outcome::Answer(answer) => {
                        match gamesdb::parse(&answer.body, id.platform(), id.as_str()) {
                            Some(release) => Said::about(Record::from_gamesdb(release)),
                            None => Said::Failed(text!("core-details-malformed")),
                        }
                    }
                    Outcome::Unknown => Said::Unknown,
                    Outcome::Failed(reason) => Said::Failed(reason.clone()),
                    _ => return None,
                };
                kept = Some(self.keep(id, Language::English, said));
                None
            },
            cancel,
        )?;
        kept.into_iter().for_each(report);
        Ok(End::of(&outcome).unwrap_or(End::Done))
    }

    fn keep(&self, id: &StoreId, language: Language, said: Said) -> Report {
        let answered = match &said {
            Said::Known(_) => Answered::Found,
            Said::Unknown => Answered::Unknown,
            Said::Failed(reason) => Answered::Failed(reason.clone()),
        };
        let (saved, unsaved) = saved::keep(&self.paths, id, language, said, Timestamp::now());
        Report {
            id: id.clone(),
            answered,
            saved,
            unsaved,
        }
    }
}

impl End {
    fn of(outcome: &Outcome) -> Option<Self> {
        match *outcome {
            Outcome::SlowDown { until } => Some(Self::SlowDown { until }),
            Outcome::NoConnection { until } => Some(Self::NoConnection { until }),
            Outcome::Paused { until } => Some(Self::Paused { until }),
            Outcome::Canceled => Some(Self::Canceled),
            Outcome::Answer(_)
            | Outcome::Unchanged
            | Outcome::Unknown
            | Outcome::Failed(_)
            | Outcome::NotNeeded => None,
        }
    }
}
