//! ProtonDB's ratings: one small file for each Steam number, so games that
//! share a number share it, and none is ever shown for another number.

use std::path::PathBuf;

use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ask::{Answered, End};
use super::game::Game;
use super::saved;
use super::{Online, Outcome, Request, Source, Wait, again};
use crate::cancel::Token;
use crate::capabilities::Capabilities;
use crate::config::{EnvironmentConfig, Kind};
use crate::paths::Paths;
use crate::source::Platform;
use crate::text::{Message, Text, text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Platinum,
    Gold,
    Silver,
    Bronze,
    Borked,
}

impl Tier {
    /// As ProtonDB and `--json` have it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Platinum => "platinum",
            Self::Gold => "gold",
            Self::Silver => "silver",
            Self::Bronze => "bronze",
            Self::Borked => "borked",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "platinum" => Self::Platinum,
            "gold" => Self::Gold,
            "silver" => Self::Silver,
            "bronze" => Self::Bronze,
            "borked" => Self::Borked,
            _ => return None,
        })
    }
}

/// What ProtonDB said about a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rating {
    Rated {
        tier: Tier,
        /// The one from recent reports, when wineo knows it.
        recent: Option<Tier>,
        reports: u64,
    },
    /// Too few reports for a rating yet.
    Pending { reports: u64 },
    /// ProtonDB doesn't have the game.
    NoReports,
    /// A tier wineo doesn't know, so there's nothing to show.
    OtherTier,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingCopy {
    pub fetched: Timestamp,
    pub rating: Rating,
}

/// What asking ProtonDB about a number has come to so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRating {
    /// None when there was no answer yet.
    pub copy: Option<RatingCopy>,
    /// How many times in a row asking has failed since an answer.
    pub failures: u32,
    pub ask_again: Timestamp,
}

impl SavedRating {
    pub fn is_due(&self, now: Timestamp) -> bool {
        again::is_rating_due(self.ask_again, self.failures, now)
    }
}

#[derive(Serialize, Deserialize)]
struct Contents {
    app_id: u32,
    #[serde(flatten)]
    saved: SavedRating,
}

#[derive(Debug, Clone)]
pub struct RatingReport {
    pub app_id: u32,
    /// `Found` for anything ProtonDB said, `Unknown` when it has no reports.
    pub answered: Answered,
    /// What's kept now, which may be an older rating.
    pub saved: SavedRating,
    /// Why it couldn't be written to the cache folder.
    pub unsaved: Option<Message>,
}

/// Where a game's Steam number is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberFrom {
    /// It's a Steam game.
    Steam,
    /// The same game was found on Steam.
    Match,
    /// Someone gave it to the game, which goes before the match.
    You,
}

/// A game's Steam number and what's saved of its rating.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rated {
    pub app_id: u32,
    pub from: NumberFrom,
    pub rating: Option<RatingCopy>,
}

/// Whether a game gets a rating: one that runs on Linux through Wine or
/// Proton. `steam_platform` is what a Steam game runs on, when Steam shows it.
pub fn can_be_rated(config: &EnvironmentConfig, steam_platform: Option<Platform>) -> bool {
    can_be_rated_on(Capabilities::current(), config, steam_platform)
}

pub(super) fn can_be_rated_on(
    capabilities: Capabilities,
    config: &EnvironmentConfig,
    steam_platform: Option<Platform>,
) -> bool {
    !capabilities.is_macos()
        && match config.kind {
            Kind::Wine(_) => true,
            // Emulated games too.
            Kind::Native => false,
            Kind::Proxied(_) => steam_platform != Some(Platform::Native),
        }
}

/// The rating to show for a game, None for one that gets none or whose
/// number isn't known. Never goes online.
pub fn rated(paths: &Paths, game: Game<'_>, steam_platform: Option<Platform>) -> Option<Rated> {
    rated_on(Capabilities::current(), paths, game, steam_platform)
}

pub(super) fn rated_on(
    capabilities: Capabilities,
    paths: &Paths,
    game: Game<'_>,
    steam_platform: Option<Platform>,
) -> Option<Rated> {
    if !can_be_rated_on(capabilities, game.config, steam_platform) {
        return None;
    }
    let (app_id, from) = game.lookup()?.number(paths)?;
    Some(Rated {
        app_id,
        from,
        rating: load(paths, app_id).and_then(|saved| saved.copy),
    })
}

pub(super) fn path(paths: &Paths, app_id: u32) -> PathBuf {
    paths.details_dir().join(format!("protondb-{app_id}.json"))
}

/// What's saved for a Steam number. Never goes online.
pub(super) fn load(paths: &Paths, app_id: u32) -> Option<SavedRating> {
    let contents: Contents = saved::read(&path(paths, app_id))?;
    (contents.app_id == app_id).then_some(contents.saved)
}

/// Saves what ProtonDB said. A failure leaves the last rating as it was.
pub(super) fn keep(
    paths: &Paths,
    app_id: u32,
    said: Result<Rating, Text>,
    now: Timestamp,
) -> (SavedRating, Option<Message>) {
    let saved = match said {
        Ok(rating) => SavedRating {
            copy: Some(RatingCopy {
                fetched: now,
                rating,
            }),
            failures: 0,
            ask_again: again::rating_again(0, now),
        },
        Err(_) => {
            let old = load(paths, app_id);
            let failures = old.as_ref().map_or(0, |old| old.failures).saturating_add(1);
            SavedRating {
                copy: old.and_then(|old| old.copy),
                failures,
                ask_again: again::rating_again(failures, now),
            }
        }
    };
    let contents = Contents { app_id, saved };
    let unsaved = saved::write(&path(paths, app_id), &contents);
    (contents.saved, unsaved)
}

/// ProtonDB's page about a Steam number.
pub fn page(app_id: u32) -> String {
    format!("https://www.protondb.com/app/{app_id}")
}

fn url(app_id: u32) -> String {
    format!("https://www.protondb.com/api/v1/reports/summaries/{app_id}.json")
}

/// None when it's in the wrong shape.
fn parse(body: &[u8]) -> Option<Rating> {
    let json: Value = serde_json::from_slice(body).ok()?;
    let tier = json.get("tier")?.as_str()?;
    let reports = json.get("total")?.as_u64()?;
    if tier == "pending" || reports == 0 {
        return Some(Rating::Pending { reports });
    }
    let Some(tier) = Tier::from_id(tier) else {
        return Some(Rating::OtherTier);
    };
    let recent = json.get("trendingTier").and_then(Value::as_str);
    Some(Rating::Rated {
        tier,
        recent: recent.and_then(Tier::from_id),
        reports,
    })
}

impl Online {
    /// Asks ProtonDB about one Steam number, and reports it once it's saved.
    /// `wanted` and `waiting` are as for `ask`.
    pub fn ask_rating(
        &self,
        app_id: u32,
        wanted: &mut dyn FnMut() -> bool,
        waiting: &mut dyn FnMut(Wait),
        report: &mut dyn FnMut(RatingReport),
        cancel: &Token,
    ) -> Result<End> {
        let mut kept = None;
        let mut is_dropped = false;
        let outcome = self.ask_and_settle(
            &Request::new(Source::ProtonDb, &url(app_id)),
            wanted,
            &|| true,
            waiting,
            &mut |outcome| {
                let said = match outcome {
                    Outcome::Answer(answer) => {
                        parse(&answer.body).ok_or_else(|| text!("core-details-malformed"))
                    }
                    Outcome::Unknown => Ok(Rating::NoReports),
                    Outcome::Failed(reason) => Err(reason.clone()),
                    _ => return None,
                };
                if !self.is_allowed() {
                    is_dropped = true;
                    return None;
                }
                let answered = match &said {
                    Ok(Rating::NoReports) => Answered::Unknown,
                    Ok(_) => Answered::Found,
                    Err(reason) => Answered::Failed(reason.clone()),
                };
                let (saved, unsaved) = keep(&self.paths, app_id, said, Timestamp::now());
                kept = Some(RatingReport {
                    app_id,
                    answered,
                    saved,
                    unsaved,
                });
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
}

#[cfg(test)]
mod tests;
