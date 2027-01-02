use crate::config::Emulation;
use crate::details::{
    AntiCheat, Day, Details, Genres, NumberFrom, Rated, Rating, Shown, Tier, protondb_page,
};
use crate::library::Progress;
use crate::operation::Operation;
use crate::report::{ComponentReport, EnvironmentReport, KindReport, Played};
use crate::runtime::{RunMode, RunState, State, Status};
use crate::stats::{Longest, Session, Summary, TagBreakdown, TagTotals, TargetSummary};
use crate::text::{Message, Text};
use jiff::Timestamp;
use jiff::civil::Date;
use serde::Serialize;

#[derive(Serialize)]
pub struct RunOutput<'a> {
    pub target: &'a str,
    pub mode: RunMode,
    pub pid: Option<u32>,
    pub started_at: Timestamp,
    pub program_exited_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    pub exit_code: Option<i32>,
}

impl<'a> From<&'a RunState> for RunOutput<'a> {
    fn from(run: &'a RunState) -> Self {
        Self {
            target: &run.target,
            mode: run.mode,
            pid: run.phase.is_none().then_some(run.pid),
            started_at: run.started_at,
            program_exited_at: run.program_exited_at,
            ended_at: run.ended_at,
            exit_code: run.exit_code,
        }
    }
}

#[derive(Serialize)]
pub struct StatusOutput<'a> {
    pub name: &'a str,
    pub tags: &'a [String],
    /// Null when there's no value, or `library.toml` couldn't be read.
    pub progress: Option<Progress>,
    pub state: State,
    pub lost: bool,
    pub busy: Option<Operation>,
    pub unresolved: bool,
    pub hooks: Option<HooksOutput>,
    pub run: Option<RunOutput<'a>>,
    /// `wine`, `native`, or `proxied`. None when the config can't be read.
    pub kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launcher: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_by: Option<Option<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_problem: Option<&'a Text>,
    /// Present for Steam games, and null unless an install has a percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_progress: Option<Option<u8>>,
    /// Present for an environment with `[emulation]`, as its config holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emulation: Option<&'a Emulation>,
    /// Only in a list, where nothing else of a game's details is. One
    /// environment's status has them in `details`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genres: Option<Vec<&'static str>>,
}

impl<'a> StatusOutput<'a> {
    pub fn new(
        name: &'a str,
        status: &'a Status,
        busy: Option<Operation>,
        unresolved: bool,
        tags: &'a [String],
        kind: Option<&'a KindReport>,
    ) -> Self {
        let proxied = match kind {
            Some(KindReport::Proxied {
                launcher,
                app_id,
                install,
                ..
            }) => Some((launcher.as_str(), app_id.as_str(), install)),
            Some(KindReport::Wine | KindReport::Native) | None => None,
        };
        Self {
            name,
            tags,
            progress: None,
            state: status.state,
            lost: status.lost || status.run.as_ref().is_some_and(|run| run.lost),
            busy,
            unresolved,
            hooks: None,
            run: status.run.as_ref().map(RunOutput::from),
            kind: kind.map(KindReport::as_str),
            launcher: proxied.map(|(launcher, _, _)| launcher),
            app_id: proxied.map(|(_, app_id, _)| app_id),
            started_by: proxied.map(|_| match status.state {
                State::SteamRunning => Some("steam"),
                State::Starting | State::Running => Some("wineo"),
                State::Exited | State::Failed | State::Stopped | State::Inactive => None,
            }),
            install: proxied.map(|(_, _, install)| install.state),
            install_problem: proxied.and_then(|(_, _, install)| install.problem.as_ref()),
            install_progress: proxied.map(|(_, _, install)| install.progress),
            emulation: None,
            genres: None,
        }
    }
}

/// One environment of `list`: its status, and what only a list says beside it.
#[derive(Serialize)]
pub struct ListedOutput<'a> {
    #[serde(flatten)]
    pub status: StatusOutput<'a>,
    /// As it's written, or the name.
    pub title: &'a str,
    /// Null when the config can't be read.
    pub source: Option<&'static str>,
    /// Null when it can't be read.
    pub playtime_seconds: Option<i64>,
    pub last_played: Option<Timestamp>,
    pub added: Option<Timestamp>,
}

#[derive(Serialize)]
pub struct ListOutput<'a> {
    pub environments: Vec<ListedOutput<'a>>,
    pub errors: &'a [CollectionError],
}

#[derive(Serialize)]
pub struct RunnerOutput<'a> {
    pub configured: &'a str,
    pub resolved: Option<&'a str>,
    pub version: Option<&'a str>,
}

#[derive(Serialize)]
pub struct NamedOutput<'a> {
    #[serde(flatten)]
    pub status: StatusOutput<'a>,
    pub runner: Option<RunnerOutput<'a>>,
    pub prefix: Option<&'a str>,
    pub winetricks: &'a [String],
    pub winetricks_missing: &'a [String],
    pub target_exe: Option<&'a str>,
    pub gamemode: bool,
    pub gamescope: bool,
    pub mangohud: bool,
    pub wayland: bool,
    pub gameid: Option<&'a str>,
    pub store: Option<&'a str>,
    pub dxvk: Option<&'a ComponentReport>,
    vkd3d: Option<&'a ComponentReport>,
    pub desktop: &'a [String],
    pub played: Option<PlayedOutput>,
    /// Only here, not in every `StatusOutput` of a list. Null when there are
    /// none, or `library.toml` couldn't be read.
    pub notes: Option<&'a str>,
    /// Only for a lost CrossOver run whose bottle `-k0` finds busy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bottle_busy: bool,
    #[serde(flatten)]
    pub looked_up: LookedUpOutput<'a>,
}

/// What was looked up about a game, the same in `wineo details --json` and
/// `wineo status NAME --json`. Each is null when there's nothing.
#[derive(Serialize)]
pub struct LookedUpOutput<'a> {
    pub details: Option<DetailsOutput<'a>>,
    pub protondb: Option<ProtonDbOutput>,
    pub anticheat: Option<&'a AntiCheat>,
}

impl<'a> LookedUpOutput<'a> {
    pub fn new(shown: &'a Shown, rated: Option<&Rated>, anticheat: Option<&'a AntiCheat>) -> Self {
        Self {
            details: shown
                .known()
                .map(|details| DetailsOutput::new(details, shown.links.store.as_deref())),
            protondb: rated.and_then(ProtonDbOutput::new),
            anticheat,
        }
    }

    /// Whether every part is null.
    pub fn is_empty(&self) -> bool {
        self.details.is_none() && self.protondb.is_none() && self.anticheat.is_none()
    }
}

/// ProtonDB's rating for a game.
#[derive(Serialize)]
pub struct ProtonDbOutput {
    /// A tier, or `pending` for too few reports or none.
    pub tier: &'static str,
    /// Null when there's none, or wineo doesn't know it.
    pub recent_tier: Option<Tier>,
    pub reports: u64,
    /// Text, as a Steam game's own is.
    pub app_id: String,
    /// `steam`, `match`, or `you`.
    pub app_id_from: NumberFrom,
    pub url: String,
}

impl ProtonDbOutput {
    /// None without an answer, and for a tier wineo doesn't know.
    fn new(rated: &Rated) -> Option<Self> {
        let (tier, recent_tier, reports) = match rated.rating.as_ref()?.rating {
            Rating::Rated {
                tier,
                recent,
                reports,
            } => (tier.id(), recent, reports),
            Rating::Pending { reports } => ("pending", None, reports),
            Rating::NoReports => ("pending", None, 0),
            Rating::OtherTier => return None,
        };
        Some(Self {
            tier,
            recent_tier,
            reports,
            app_id: rated.app_id.to_string(),
            app_id_from: rated.from,
            // The title is only for a game without a number.
            url: protondb_page(Some(rated.app_id), ""),
        })
    }
}

/// `wineo details NAME --json`'s shape.
#[derive(Serialize)]
pub struct NamedDetailsOutput<'a> {
    pub name: &'a str,
    #[serde(flatten)]
    pub looked_up: LookedUpOutput<'a>,
}

/// The text is the source's, and may be in wineo's language.
#[derive(Serialize)]
pub struct DetailsOutput<'a> {
    pub summary: Option<&'a str>,
    pub genres: Vec<&'static str>,
    /// Those wineo has no key for.
    pub other_genres: &'a [String],
    pub developers: &'a [String],
    pub publishers: &'a [String],
    /// Null too when only the day it came to Steam is known.
    pub released: Option<Date>,
    pub on_steam_since: Option<Date>,
    pub store_url: Option<&'a str>,
    /// `steam` or `gamesdb`.
    pub source: &'static str,
    pub language: &'static str,
}

impl<'a> DetailsOutput<'a> {
    fn new(details: &'a Details, store_url: Option<&'a str>) -> Self {
        let (released, on_steam_since) = match details.day {
            Some(Day::Released(day)) => (Some(day), None),
            Some(Day::OnSteamSince(day)) => (None, Some(day)),
            None => (None, None),
        };
        Self {
            summary: details.summary.as_deref(),
            genres: genre_keys(&details.genres),
            other_genres: &details.genres.others,
            developers: &details.developers,
            publishers: &details.publishers,
            released,
            on_steam_since,
            store_url,
            source: details.source.id(),
            language: details.language.tag(),
        }
    }
}

pub fn genre_keys(genres: &Genres) -> Vec<&'static str> {
    genres.known.iter().map(|genre| genre.key()).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct HooksOutput {
    pub before: bool,
    pub started: bool,
    pub after: bool,
}

impl HooksOutput {
    pub fn presence(hooks: Option<&crate::config::Hooks>) -> Option<Self> {
        hooks
            .filter(|hooks| {
                hooks.before.is_some() || hooks.started.is_some() || hooks.after.is_some()
            })
            .map(|hooks| Self {
                before: hooks.before.is_some(),
                started: hooks.started.is_some(),
                after: hooks.after.is_some(),
            })
    }
}

#[derive(Serialize)]
pub struct PlayedOutput {
    pub seconds: Option<i64>,
    pub sessions: Option<usize>,
    pub last_played: Option<Timestamp>,
}

impl From<&Played> for PlayedOutput {
    fn from(played: &Played) -> Self {
        Self {
            seconds: (!played.playtime_unknown).then_some(played.seconds),
            sessions: (played.source != crate::stats::Source::Steam).then_some(played.sessions),
            last_played: played.last_played,
        }
    }
}

impl<'a> NamedOutput<'a> {
    pub fn new(
        report: &'a EnvironmentReport,
        configured_runner: Option<&'a str>,
        looked_up: LookedUpOutput<'a>,
    ) -> Self {
        Self {
            status: StatusOutput {
                hooks: HooksOutput::presence(report.hooks.as_ref()),
                emulation: report.emulation.as_ref(),
                progress: report.progress,
                ..StatusOutput::new(
                    &report.name,
                    &report.status,
                    report.busy,
                    report.unresolved,
                    &report.tags,
                    Some(&report.kind),
                )
            },
            runner: configured_runner.map(|configured| RunnerOutput {
                configured,
                resolved: report.runner_resolved.as_deref(),
                version: report.runner_version.as_deref(),
            }),
            prefix: report.prefix.as_deref(),
            winetricks: &report.winetricks,
            winetricks_missing: &report.winetricks_missing,
            target_exe: report.target_exe.as_deref(),
            gamemode: report.gamemode,
            gamescope: report.gamescope,
            mangohud: report.mangohud,
            wayland: report.wayland,
            gameid: report.gameid.as_deref(),
            store: report.store.as_deref(),
            dxvk: report.dxvk.as_ref(),
            vkd3d: report.vkd3d.as_ref(),
            desktop: &report.desktop,
            played: report.played.as_ref().map(PlayedOutput::from),
            notes: report.notes.as_deref(),
            bottle_busy: report.bottle_busy,
            looked_up,
        }
    }
}

#[derive(Serialize)]
pub struct CollectionOutput<'a> {
    pub environments: Vec<StatusOutput<'a>>,
    pub errors: &'a [CollectionError],
}

#[derive(Serialize)]
pub struct CollectionError {
    pub name: String,
    pub message: Message,
}

/// `wineo tag add|remove --json`'s shape. Names keep the order they were given.
#[derive(Serialize)]
pub struct TagOutput<'a> {
    pub tag: &'a str,
    pub changed: Vec<&'a str>,
    pub unchanged: Vec<&'a str>,
    pub errors: Vec<CollectionError>,
}

/// `wineo progress set|clear --json`'s shape, like `TagOutput`'s. `progress`
/// is null for `clear`.
#[derive(Serialize)]
pub struct ProgressOutput<'a> {
    pub progress: Option<Progress>,
    pub changed: Vec<&'a str>,
    pub unchanged: Vec<&'a str>,
    pub errors: Vec<CollectionError>,
}

/// `wineo notes clear --json`'s shape, like `ProgressOutput`'s without a
/// value.
#[derive(Serialize)]
pub struct NotesClearOutput<'a> {
    pub changed: Vec<&'a str>,
    pub unchanged: Vec<&'a str>,
    pub errors: Vec<CollectionError>,
}

/// `wineo notes show --json`'s shape. `notes` is null when there are none.
#[derive(Serialize)]
pub struct NotesOutput<'a> {
    pub name: &'a str,
    pub notes: Option<&'a str>,
}

/// `wineo notes set --json`'s shape: the notes as stored, and whether
/// saving them changed anything.
#[derive(Serialize)]
pub struct NotesSavedOutput<'a> {
    pub name: &'a str,
    pub notes: Option<&'a str>,
    pub changed: bool,
}

/// `wineo stats [NAME] --json`'s shape, named or as one of a collection's
/// `environments`. This week's and this month's totals are text-only: they
/// depend on the local time zone and the current time, and scripts can work
/// them out from `sessions_log`.
#[derive(Serialize)]
pub struct StatsOutput<'a> {
    pub name: &'a str,
    pub seconds: Option<i64>,
    pub sessions: Option<usize>,
    pub average_seconds: Option<i64>,
    pub longest: Option<Longest>,
    pub first_played: Option<Timestamp>,
    pub last_played: Option<Timestamp>,
    pub running: bool,
    pub imported_seconds: i64,
    pub targets: Vec<TargetSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions_log: Option<&'a [Session]>,
    pub source: &'static str,
}

impl<'a> StatsOutput<'a> {
    pub fn new(name: &'a str, summary: &Summary, sessions_log: Option<&'a [Session]>) -> Self {
        let steam = summary.source == crate::stats::Source::Steam;
        Self {
            name,
            seconds: (!summary.playtime_unknown).then_some(summary.seconds),
            sessions: (!steam).then_some(summary.sessions),
            average_seconds: summary.average_seconds,
            longest: summary.longest,
            first_played: summary.first_played,
            last_played: summary.last_played,
            running: summary.running,
            imported_seconds: summary.imported_seconds,
            targets: summary.targets.clone(),
            sessions_log: (!steam).then_some(sessions_log).flatten(),
            source: summary.source.as_str(),
        }
    }
}

#[derive(Serialize)]
pub struct StatsCollectionOutput<'a> {
    pub environments: Vec<StatsOutput<'a>>,
    pub errors: &'a [CollectionError],
}

#[derive(Serialize)]
pub struct TagTotalsOutput {
    pub seconds: i64,
    pub sessions: usize,
    pub environments: usize,
    pub played_environments: usize,
    pub last_played: Option<Timestamp>,
}

impl From<&TagTotals> for TagTotalsOutput {
    fn from(totals: &TagTotals) -> Self {
        Self {
            seconds: totals.seconds,
            sessions: totals.sessions,
            environments: totals.environments,
            played_environments: totals.played_environments,
            last_played: totals.last_played,
        }
    }
}

#[derive(Serialize)]
pub struct TagStatsOutput<'a> {
    pub tag: &'a str,
    #[serde(flatten)]
    pub totals: TagTotalsOutput,
}

#[derive(Serialize)]
pub struct TagBreakdownOutput<'a> {
    pub tags: Vec<TagStatsOutput<'a>>,
    pub untagged: Option<TagTotalsOutput>,
    pub errors: &'a [CollectionError],
}

impl<'a> TagBreakdownOutput<'a> {
    pub fn new(breakdown: &'a TagBreakdown, errors: &'a [CollectionError]) -> Self {
        Self {
            tags: breakdown
                .tags
                .iter()
                .map(|(tag, totals)| TagStatsOutput {
                    tag,
                    totals: totals.into(),
                })
                .collect(),
            untagged: breakdown.untagged.as_ref().map(Into::into),
            errors,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxied_json_reports_who_started_only_active_runs() {
        let kind = KindReport::Proxied {
            launcher: crate::config::Launcher::Steam,
            app_id: "289070".to_owned(),
            title: None,
            install: crate::report::InstallReport {
                state: "installed",
                problem: None,
                progress: None,
            },
        };
        for (state, started_by) in [
            (State::SteamRunning, Some("steam")),
            (State::Starting, Some("wineo")),
            (State::Running, Some("wineo")),
            (State::Exited, None),
            (State::Failed, None),
            (State::Stopped, None),
            (State::Inactive, None),
        ] {
            let status = Status {
                state,
                run: None,
                lost: false,
            };
            let output = StatusOutput::new("civ", &status, None, false, &[], Some(&kind));
            let json = serde_json::to_value(&output).unwrap();
            assert_eq!(json.get("started_by"), Some(&serde_json::json!(started_by)));
            let collection = CollectionOutput {
                environments: vec![output],
                errors: &[],
            };
            let json = serde_json::to_value(collection).unwrap();
            assert_eq!(
                json["environments"][0]["started_by"],
                serde_json::json!(started_by)
            );
        }
    }

    #[test]
    fn other_kinds_omit_started_by_even_while_running() {
        for kind in [Some(KindReport::Wine), Some(KindReport::Native), None] {
            for state in [State::Running, State::Inactive] {
                let status = Status {
                    state,
                    run: None,
                    lost: false,
                };
                let output = StatusOutput::new("game", &status, None, false, &[], kind.as_ref());
                let json = serde_json::to_value(output).unwrap();
                assert!(json.get("started_by").is_none());
            }
        }
    }

    #[test]
    fn played_sessions_are_null_only_for_steam() {
        for (source, sessions) in [
            (crate::stats::Source::Steam, None),
            (crate::stats::Source::Wineo, Some(2)),
        ] {
            let played = Played {
                seconds: 120,
                sessions: 2,
                last_played: None,
                source,
                playtime_unknown: false,
            };
            let json = serde_json::to_value(PlayedOutput::from(&played)).unwrap();
            assert_eq!(json["seconds"], 120);
            assert_eq!(json.get("sessions"), Some(&serde_json::json!(sessions)));
        }
    }

    #[test]
    fn unknown_steam_playtime_has_null_seconds() {
        let played = Played {
            seconds: 0,
            sessions: 0,
            last_played: None,
            source: crate::stats::Source::Steam,
            playtime_unknown: true,
        };
        let json = serde_json::to_value(PlayedOutput::from(&played)).unwrap();
        assert_eq!(json.get("seconds"), Some(&serde_json::Value::Null));
    }

    #[test]
    fn a_starting_run_has_a_null_pid_in_json() {
        let mut run = RunState::running(
            RunMode::Detached,
            "steam".to_owned(),
            0,
            None,
            &crate::launch::Overrides::default(),
        );
        run.starting();

        let output = serde_json::to_value(RunOutput::from(&run)).unwrap();

        assert_eq!(output["pid"], serde_json::Value::Null);
    }
}
