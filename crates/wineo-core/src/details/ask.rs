//! Looking games up and saving what comes back.

use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::Result;
use jiff::Timestamp;
use wineo_gog::gamesdb;

use super::saved::{self, Heard, Label, Language, Record, Said, Saved, Store, StoreId};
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
    /// What Steam said of one that's `Unknown` only for having no more to it.
    pub(super) label: Option<Label>,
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

/// Steam's games still to ask for.
#[derive(Debug, Clone, Default)]
pub(super) struct SteamQueue {
    together: VecDeque<u32>,
    /// Failed before. `ask_group` finds more of them once it's their turn,
    /// when what's saved can't change any more.
    alone: VecDeque<u32>,
    /// Asked for together without an answer.
    split: VecDeque<u32>,
}

impl SteamQueue {
    /// Each of `ids` once, without 0, which is no game's number.
    pub(super) fn new(ids: &[u32]) -> Self {
        let mut seen = HashSet::from([0]);
        Self {
            together: ids.iter().copied().filter(|id| seen.insert(*id)).collect(),
            ..Self::default()
        }
    }

    /// Asks for these from now on. Those that failed together stay apart.
    pub(super) fn replace(&mut self, new: &[&StoreId], failed: &[&StoreId]) {
        let numbers = |ids: &[&StoreId]| -> Vec<u32> {
            let number = |id: &&StoreId| id.as_str().parse().expect("a Steam id is a number");
            ids.iter().map(number).collect()
        };
        let (mut new, failed) = (numbers(new), numbers(failed));
        self.split.retain(|id| new.contains(id));
        new.retain(|id| !self.split.contains(id));
        self.together = new.into();
        self.alone = failed.into();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.split.is_empty() && self.together.is_empty() && self.alone.is_empty()
    }

    pub(super) fn contains(&self, id: &StoreId) -> bool {
        let number = id.as_str().parse();
        id.store() == Store::Steam
            && number.is_ok_and(|number| {
                [&self.together, &self.alone, &self.split]
                    .into_iter()
                    .any(|ids| ids.contains(&number))
            })
    }

    fn next_group(&mut self) -> Option<Vec<u32>> {
        if let Some(id) = self.split.pop_front() {
            return Some(vec![id]);
        }
        if !self.together.is_empty() {
            let size = self.together.len().min(steam::GROUP);
            return Some(self.together.drain(..size).collect());
        }
        self.alone.pop_front().map(|id| vec![id])
    }
}

impl Online {
    /// Looks up `ids` on Steam in `language`, many at a time, and reports
    /// each once it's saved.
    ///
    /// Games that have failed before go last, each alone. When a request for
    /// several fails, the same ones are asked for one at a time. So one game
    /// that Steam can't answer for never costs the others their details.
    /// 0 is no game's number, so it's neither asked for nor reported.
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
        let mut queue = SteamQueue::new(ids);
        while !queue.is_empty() {
            let end = self.ask_next_steam(
                &mut queue,
                &|| language,
                &|| true,
                wanted,
                waiting,
                report,
                cancel,
            )?;
            if end != End::Done {
                return Ok(end);
            }
        }
        Ok(End::Done)
    }

    /// `ask_steam` for at most one request, `Done` once it's over. Games it
    /// didn't get to ask about are still in `queue`.
    ///
    /// `goes` runs before `wanted` and for the request as a whole: with a no,
    /// nothing is sent, and it ends as if canceled. So it does when `language`
    /// has become another one by the time the request could go out.
    #[expect(clippy::too_many_arguments, reason = "ask_steam's, and two more")]
    pub(super) fn ask_next_steam(
        &self,
        queue: &mut SteamQueue,
        language: &dyn Fn() -> Language,
        goes: &dyn Fn() -> bool,
        wanted: &mut dyn FnMut(&StoreId) -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(Report),
        cancel: &Token,
    ) -> Result<End> {
        let before = queue.clone();
        let Some(group) = queue.next_group() else {
            return Ok(End::Done);
        };
        match self.ask_group(&group, language, goes, wanted, waiting, report, cancel)? {
            Step::Settled => {}
            Step::Split => queue.split.extend(group),
            Step::Fewer { together, alone } => {
                for id in together.into_iter().rev() {
                    queue.together.push_front(id);
                }
                queue.alone.extend(alone);
            }
            Step::End(end) => {
                *queue = before;
                return Ok(end);
            }
        }
        Ok(End::Done)
    }

    fn has_failed(&self, id: u32, language: Language) -> bool {
        saved::load(&self.paths, &StoreId::steam(id), language)
            .is_some_and(|saved| saved.failures > 0)
    }

    #[expect(clippy::too_many_arguments, reason = "as for ask_next_steam")]
    fn ask_group(
        &self,
        group: &[u32],
        current_language: &dyn Fn() -> Language,
        goes: &dyn Fn() -> bool,
        wanted: &mut dyn FnMut(&StoreId) -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(Report),
        cancel: &Token,
    ) -> Result<Step> {
        let language = current_language();
        let is_alone = group.len() == 1;
        let mut fewer = None;
        let mut has_yielded = false;
        let mut all_wanted = || {
            has_yielded = !goes();
            if has_yielded {
                return false;
            }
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
        let mut is_dropped = false;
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
            let unknown: Vec<u32> = said
                .iter()
                .filter(|(_, said)| *said == Said::Unknown)
                .map(|(id, _)| *id)
                .collect();
            let mut labels = match outcome {
                Outcome::Answer(answer) if !unknown.is_empty() => {
                    steam::labels(&answer.body, &unknown)
                }
                _ => HashMap::new(),
            };
            for (id, said) in said {
                let label = labels.remove(&id);
                let heard = Heard { said, label };
                let Some(report) = self.keep(&StoreId::steam(id), language, heard) else {
                    is_dropped = true;
                    return None;
                };
                reports.push(report);
            }
            Some(is_answered)
        };
        let url = steam::url(group, language);
        let outcome = self.ask_and_settle(
            &Request::new(Source::Steam, &url),
            &mut all_wanted,
            &|| current_language() == language,
            waiting,
            &mut settle,
            cancel,
        )?;
        reports.into_iter().for_each(report);
        Ok(if has_yielded || is_dropped {
            Step::End(End::Canceled)
        } else if let Some(end) = End::of(&outcome) {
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
        let mut is_dropped = false;
        let outcome = self.ask_and_settle(
            &Request::new(Source::GamesDb, &url),
            &mut || wanted(id),
            &|| true,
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
                kept = self.keep(id, Language::English, said.into());
                is_dropped = kept.is_none();
                // Most of the time there's a number to ask Steam about first.
                if let Err(reason) = self.decide_in_turn(id)
                    && let Some(report) = &mut kept
                {
                    report.unsaved.get_or_insert(reason);
                }
                None
            },
            cancel,
        )?;
        kept.into_iter().for_each(report);
        if is_dropped {
            return Ok(End::Canceled);
        }
        Ok(End::of(&outcome).unwrap_or(End::Done))
    }

    /// None when nothing may be saved any more. Asked for each game, since
    /// saving a whole group takes a while.
    fn keep(&self, id: &StoreId, language: Language, heard: Heard) -> Option<Report> {
        if !self.is_allowed() {
            return None;
        }
        let answered = match &heard.said {
            Said::Known(_) => Answered::Found,
            Said::Unknown => Answered::Unknown,
            Said::Failed(reason) => Answered::Failed(reason.clone()),
        };
        let label = heard.label.clone();
        let (saved, unsaved) = saved::keep(&self.paths, id, language, heard, Timestamp::now());
        Some(Report {
            id: id.clone(),
            answered,
            saved,
            unsaved,
            label,
        })
    }
}

impl End {
    pub(super) fn of(outcome: &Outcome) -> Option<Self> {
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
