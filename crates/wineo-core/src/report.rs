use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use jiff::Timestamp;
use serde::Serialize;

use crate::components::{Builds, Component, LATEST};
use crate::config::{EnvironmentConfig, GlobalConfig, Kind, Launcher, Target};
use crate::desktop;
use crate::details::{self, StoreId};
use crate::environment::Environment;
use crate::error::{IoContext, Result};
use crate::install::{self, Wanted};
use crate::library::{Library, Progress};
use crate::operation::{Locks, Operation};
use crate::paths::Paths;
use crate::refresh::{RefreshSnapshot, SteamFiles};
use crate::runners::Runners;
use crate::runtime::{RunStatus, Runtime, State, Status};
use crate::source::{Platform, Source};
use crate::stats;
use crate::text::{Message, Text, text};
use crate::time::LocalZone;
use crate::winetricks;

mod games;

pub use games::{Game, Order, games, shown_title, sort};

/// Everything `wineo status <name>` shows, gathered here so `--json` stays
/// cheap to add later.
#[derive(Debug, Clone, Serialize)]
pub struct EnvironmentReport {
    pub name: String,
    pub tags: Vec<String>,
    pub winetricks: Vec<String>,
    pub winetricks_missing: Vec<String>,
    pub status: Status,
    pub kind: KindReport,
    /// None for a native or proxied environment, which has no runner or prefix.
    pub runner: Option<String>,
    pub runner_resolved: Option<String>,
    pub runner_version: Option<String>,
    /// The prefix as stored in the config, e.g. `~/.local/share/wineo/prefixes/notepad`.
    pub prefix: Option<String>,
    /// The exe of the run's target in the current config. None if there's no
    /// run, or its target was removed from the config since.
    pub target_exe: Option<String>,
    /// An operation holding the environment right now, like a winetricks install.
    pub busy: Option<Operation>,
    /// An installer never confirmed that everything it started had stopped,
    /// so other work is refused until `wineo stop` cleans up.
    pub unresolved: bool,
    /// Whether the last run's target, or the environment itself, asks for gamemode.
    pub gamemode: bool,
    /// Whether the same target, or the environment, asks for these.
    pub gamescope: bool,
    #[serde(skip)]
    pub hooks: Option<crate::config::Hooks>,
    pub mangohud: bool,
    /// Whether Wine's Wayland driver is asked for. Always false for native.
    pub wayland: bool,
    /// What umu is told to look protonfixes up by, when this environment asked
    /// for them.
    pub gameid: Option<String>,
    pub store: Option<String>,
    /// The Direct3D builds this environment asks for, when it asks for any.
    pub dxvk: Option<ComponentReport>,
    pub vkd3d: Option<ComponentReport>,
    /// Targets that have a desktop entry on disk right now.
    pub desktop: Vec<String>,
    /// None if the environment has never been played.
    pub played: Option<Played>,
    pub emulation: Option<crate::config::Emulation>,
    /// From the library the report was given. None when there's no value,
    /// or `library.toml` couldn't be read.
    pub progress: Option<Progress>,
    #[serde(skip)]
    pub notes: Option<Arc<str>>,
    /// A lost CrossOver run's bottle still runs something, by `wineserver
    /// -k0`. False when it's idle, when that can't be told, and for every
    /// other run.
    pub bottle_busy: bool,
}

/// What an environment runs on, for `status` and `list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum KindReport {
    Wine,
    Native,
    Proxied {
        launcher: Launcher,
        app_id: String,
        title: Option<String>,
        install: InstallReport,
    },
}

impl KindReport {
    pub fn new(kind: &Kind) -> Self {
        match kind {
            Kind::Wine(_) => Self::Wine,
            Kind::Native => Self::Native,
            Kind::Proxied(proxied) => Self::Proxied {
                launcher: proxied.launcher,
                app_id: proxied.app_id.clone(),
                title: proxied.title.clone(),
                install: InstallReport::from(crate::steam::AppState::Unknown(text!(
                    "core-app-steam-not-found"
                ))),
            },
        }
    }

    /// The `kind` value as written in a config.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Wine => "wine",
            Self::Native => "native",
            Self::Proxied { .. } => "proxied",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallReport {
    pub state: &'static str,
    pub problem: Option<Text>,
    /// How far an install is, from 0 to 100. None when there's no percent or
    /// the game isn't installing.
    pub progress: Option<u8>,
}

impl InstallReport {
    pub fn display(&self) -> &'static str {
        match self.state {
            "not_installed" => "not installed",
            "install_queued" => "install queued",
            other => other,
        }
    }

    /// `display` with the percent, like `installing 42%`.
    pub fn label(&self) -> String {
        match (self.state, self.progress) {
            ("installing", Some(percent)) => format!("installing {percent}%"),
            _ => self.display().to_owned(),
        }
    }
}

impl From<crate::steam::AppState> for InstallReport {
    fn from(state: crate::steam::AppState) -> Self {
        use crate::steam::AppState;
        let mut progress = None;
        let (state, problem) = match state {
            AppState::Installed => ("installed", None),
            AppState::Updating => ("updating", None),
            AppState::NotInstalled => ("not_installed", None),
            AppState::Installing(percent) => {
                progress = percent;
                ("installing", None)
            }
            AppState::InstallQueued => ("install_queued", None),
            AppState::Uninstalling => ("uninstalling", None),
            AppState::Unavailable(path) => {
                ("unavailable", Some(text!("core-app-steam-library", path)))
            }
            AppState::Unknown(reason) => ("unknown", Some(reason)),
        };
        Self {
            state,
            problem,
            progress,
        }
    }
}

fn kind_report(paths: &Paths, global: &GlobalConfig, kind: &Kind) -> KindReport {
    let steam = matches!(kind, Kind::Proxied(_)).then(|| {
        let install = crate::steam::active_for(paths, global);
        let scan = install.as_ref().map(crate::steam::scan);
        SteamOverview::new(install, scan)
    });
    kind_report_with_steam(kind, steam.as_ref())
}

fn kind_report_with_steam(kind: &Kind, steam: Option<&SteamOverview>) -> KindReport {
    let mut report = KindReport::new(kind);
    if let KindReport::Proxied {
        app_id,
        title,
        install,
        ..
    } = &mut report
    {
        let active = steam.and_then(|steam| steam.install.as_ref());
        *install = match steam.and_then(|steam| steam.scan.as_ref()) {
            Some(scan) => scan.app_state(active, app_id),
            None => crate::steam::app_state(active, app_id),
        }
        .into();
        if let Some(manifest) = steam
            .into_iter()
            .flat_map(|steam| &steam.manifests)
            .find(|entry| entry.app_id == *app_id)
            .and_then(|entry| entry.manifest.as_ref().ok())
        {
            *title = Some(manifest.name.clone());
        }
    }
    report
}

impl SteamOverview {
    fn new(install: Option<crate::steam::Install>, scan: Option<crate::steam::Scan>) -> Self {
        Self {
            install,
            manifests: scan
                .as_ref()
                .map(|scan| scan.manifests.clone())
                .unwrap_or_default(),
            scan,
        }
    }
}

/// The little of `stats::Summary` that `status` shows: enough to say how much
/// was played and when, without the per-target and longest-session detail
/// `wineo stats` has room for.
#[derive(Debug, Clone, Serialize)]
pub struct Played {
    pub seconds: i64,
    pub sessions: usize,
    pub last_played: Option<Timestamp>,
    #[serde(skip)]
    pub source: stats::Source,
    #[serde(skip)]
    pub playtime_unknown: bool,
}

/// What the desktop app and `wineo list`'s search call an environment: a
/// Steam game's name, then the person's `title`, then the default target's
/// desktop-entry name, then the environment name. `steam_name` is set for a
/// Steam game: Steam's own name, or the import's fallback when Steam doesn't
/// know the game. A Steam game's `title` key is that fallback, so it never
/// comes ahead of Steam's name.
pub fn title(
    name: &str,
    config: &EnvironmentConfig,
    steam_name: Option<Option<&str>>,
    default_target: Option<&str>,
) -> String {
    if let Some(steam_name) = steam_name {
        return steam_name
            .filter(|title| !title.is_empty())
            .unwrap_or(name)
            .to_owned();
    }
    // Loading takes any title, so one that would show blank is passed over.
    match config.title.as_deref().map(str::trim) {
        Some(title) if !title.is_empty() => title.to_owned(),
        _ => display_title(name, &config.targets, default_target),
    }
}

/// `title` for one environment, with Steam's name for a Steam game.
pub fn title_of(paths: &Paths, global: &GlobalConfig, environment: &Environment) -> String {
    // Only this game's manifest is read, since every start may ask for it.
    let steam_name = match &environment.config.kind {
        Kind::Proxied(proxied) => {
            let install = crate::steam::active_for(paths, global);
            let (_, manifest) = crate::steam::app_details(install.as_ref(), &proxied.app_id);
            let name = manifest.map(|manifest| manifest.name);
            Some(name.or_else(|| proxied.title.clone()))
        }
        Kind::Wine(_) | Kind::Native => None,
    };
    title(
        &environment.name,
        &environment.config,
        steam_name.as_ref().map(Option::as_deref),
        crate::launch::default_target(environment).ok(),
    )
}

/// What a Steam game runs on. None for any other game, and when Steam doesn't
/// show it. It looks through all of Steam's libraries.
pub fn steam_platform_of(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &Environment,
) -> Option<Platform> {
    SteamPlatforms::new(paths, global).of(environment)
}

/// `steam_platform_of` for many games, with Steam's libraries read once.
pub struct SteamPlatforms<'a>(SteamFiles<'a>);

impl<'a> SteamPlatforms<'a> {
    pub fn new(paths: &'a Paths, global: &'a GlobalConfig) -> Self {
        Self(SteamFiles::with_global(paths, global))
    }

    pub fn of(&self, environment: &Environment) -> Option<Platform> {
        match &environment.config.kind {
            Kind::Proxied(proxied) => self.0.platform(&proxied.app_id),
            Kind::Wine(_) | Kind::Native => None,
        }
    }
}

fn display_title(
    name: &str,
    targets: &BTreeMap<String, Target>,
    default_target: Option<&str>,
) -> String {
    default_target
        .and_then(|target| targets.get(target))
        .filter(|target| target.desktop)
        .and_then(|target| target.name.as_deref())
        .filter(|title| !title.is_empty())
        .unwrap_or(name)
        .to_owned()
}

/// What `wineo list` and `wineo status` without a name need from every
/// environment.
#[derive(Debug, Clone)]
pub struct OverviewEnvironment {
    pub name: String,
    /// What the library calls it, from `title`; the name when the config
    /// can't be read.
    pub title: String,
    /// None when the config can't be read.
    pub kind: Option<KindReport>,
    pub status: Status,
    pub busy: Option<Operation>,
    pub unresolved: bool,
    pub tags: Vec<String>,
    pub hooks: Option<crate::view::HooksOutput>,
    pub emulation: Option<crate::config::Emulation>,
    /// From the library the overview was given, like `EnvironmentReport`'s.
    pub progress: Option<Progress>,
    /// What its details are looked up by, for whoever shows some of them.
    pub store_id: Option<StoreId>,
    /// None when the config can't be read.
    pub source: Option<Source>,
}

impl OverviewEnvironment {
    /// Whether its game runs or is starting, whoever started it. One that's
    /// only held by an operation, or was lost, doesn't count.
    pub fn is_running(&self) -> bool {
        matches!(
            self.status.state,
            State::Running | State::Starting | State::SteamRunning
        )
    }

    /// False only for a Steam game Steam doesn't have ready to play.
    pub fn is_installed(&self) -> bool {
        match &self.kind {
            Some(KindReport::Proxied { install, .. }) => {
                matches!(install.state, "installed" | "updating")
            }
            Some(KindReport::Wine | KindReport::Native) | None => true,
        }
    }
}

/// An environment that could not be included in an overview.
#[derive(Debug, Clone)]
pub struct OverviewError {
    pub name: String,
    pub message: Message,
}

/// Environments and per-environment errors from an overview query.
#[derive(Debug, Default, Clone)]
pub struct Overview {
    pub environments: Vec<OverviewEnvironment>,
    pub errors: Vec<OverviewError>,
    /// How many environments there would be without the tags filter.
    pub total: usize,
    /// Steam data shared by proxied environments in this overview.
    pub steam: Option<SteamOverview>,
}

/// The active Steam install and its manifests, scanned at most once per overview.
#[derive(Debug, Clone)]
pub struct SteamOverview {
    pub install: Option<crate::steam::Install>,
    pub manifests: Vec<crate::steam::ManifestEntry>,
    /// What `manifests` came from. None when there's no install.
    scan: Option<crate::steam::Scan>,
}

/// Optional filters shared by the list and running-status queries.
#[derive(Debug, Clone, Copy, Default)]
pub struct OverviewFilter<'a> {
    pub tags: Option<&'a [String]>,
    pub running_only: bool,
}

/// What a config asks for against what its prefix actually has.
#[derive(Debug, Clone)]
pub struct ComponentReport {
    /// The config value, which may be `latest`.
    pub configured: String,
    /// What `configured` names right now. None when nothing is installed to pick.
    pub resolved: Option<String>,
    /// What the prefix's manifest records.
    pub installed: Option<String>,
    /// Whether the prefix already has what the config asks for.
    pub current: bool,
}

// JSON writes the config value as both `configured` and its old name
// `wanted` until 2.0, so scripts written against `wanted` keep working.
impl Serialize for ComponentReport {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct as _;
        let mut object = serializer.serialize_struct("ComponentReport", 5)?;
        object.serialize_field("configured", &self.configured)?;
        object.serialize_field("wanted", &self.configured)?;
        object.serialize_field("resolved", &self.resolved)?;
        object.serialize_field("installed", &self.installed)?;
        object.serialize_field("current", &self.current)?;
        object.end()
    }
}

impl EnvironmentReport {
    /// `load_with_warnings` with `library.toml` read here.
    pub fn load(paths: &Paths, global: &GlobalConfig, environment: &Environment) -> Result<Self> {
        let library = crate::library::load(paths);
        Self::load_with_warnings(paths, global, environment, &library).0
    }

    /// Progress and notes come from `library`, which is the caller's to
    /// read, so one that keeps the file cached never reads it again here.
    pub fn load_with_warnings(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        library: &Library,
    ) -> (Result<Self>, Vec<Message>) {
        let mut warnings = Vec::new();
        let report = Self::load_inner(paths, global, environment, library, &mut warnings);
        (report, warnings)
    }

    fn load_inner(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        library: &Library,
        warnings: &mut Vec<Message>,
    ) -> Result<Self> {
        let busy = Locks::new(paths).busy_with(&environment.name)?;
        let app_ids = match &environment.config.kind {
            Kind::Proxied(proxied) => vec![proxied.app_id.clone()],
            Kind::Wine(_) | Kind::Native => Vec::new(),
        };
        let steam = SteamFiles::with_global(paths, global);
        let probe = SteamProbe::new(&steam, app_ids, &crate::steam::reapers_by_app);
        let status = status(paths, &environment.name, busy, Some(environment), &probe)?;
        let wine = environment.config.wine();
        // An unresolvable runner is worth showing the rest of the status for.
        let operation_runner = Runtime::new(paths, &environment.name)
            .read_operation()
            .ok()
            .flatten()
            .map(|operation| operation.runner);
        let resolved = operation_runner
            .or_else(|| status.run.as_ref().and_then(|run| run.runner.clone()))
            .or_else(|| {
                let wine = wine?;
                Runners::new(paths, global)
                    .and_then(|runners| runners.resolve(&wine.runner))
                    .ok()
            });
        let runner_version = resolved.as_ref().and_then(|runner| runner.version());
        let runner_resolved = resolved.as_ref().map(|runner| runner.name().to_owned());
        let winetricks_missing = if environment.config.winetricks.is_empty() {
            Vec::new()
        } else {
            match resolved.as_ref().zip(environment.prefix(paths).ok()) {
                Some((runner, prefix)) => {
                    match winetricks::missing_for(runner, &prefix, &environment.config.winetricks) {
                        Ok(missing) => missing,
                        Err(err) => {
                            warnings.push(
                                text!(
                                    "core-app-winetricks-log",
                                    name = environment.name,
                                    error = Message::top_error(&err)
                                )
                                .into(),
                            );
                            environment.config.winetricks.clone()
                        }
                    }
                }
                None => environment.config.winetricks.clone(),
            }
        };
        let runner_name = wine.map(|wine| match &resolved {
            Some(runner) if runner.name() != wine.runner => {
                format!("{} -> {}", wine.runner, runner.name())
            }
            _ => wine.runner.clone(),
        });
        let target = status
            .run
            .as_ref()
            .and_then(|run| environment.config.targets.get(&run.target));
        let target_exe = target.map(|target| target.exe.clone());
        let components = components(paths, global, environment);
        let (summary, _) = stats::summary_for_config(
            paths,
            &environment.name,
            &environment.config,
            Timestamp::now(),
            &LocalZone::new(),
        )?;
        let played = (summary.source == stats::Source::Steam
            || summary.sessions > 0
            || summary.imported_seconds > 0)
            .then_some(Played {
                seconds: summary.seconds,
                sessions: summary.sessions,
                last_played: summary.last_played,
                source: summary.source,
                playtime_unknown: summary.playtime_unknown,
            });
        let bottle_busy = bottle_busy(&status);
        Ok(Self {
            bottle_busy,
            dxvk: components.0,
            vkd3d: components.1,
            unresolved: busy.is_none() && unresolved(paths, &environment.name),
            busy,
            gamemode: !matches!(environment.config.kind, Kind::Proxied(_))
                && crate::launch::gamemode(global, environment, target),
            gamescope: !matches!(environment.config.kind, Kind::Proxied(_))
                && crate::launch::gamescope(environment, target).is_some(),
            hooks: crate::launch::hooks(environment, target).cloned(),
            mangohud: !matches!(environment.config.kind, Kind::Proxied(_))
                && crate::launch::mangohud(global, environment, target),
            wayland: !matches!(environment.config.kind, Kind::Proxied(_))
                && crate::launch::wayland(global, environment, target),
            name: environment.name.clone(),
            tags: environment.config.tags.clone(),
            winetricks: environment.config.winetricks.clone(),
            winetricks_missing,
            kind: kind_report(paths, global, &environment.config.kind),
            runner: runner_name,
            runner_resolved,
            runner_version,
            prefix: wine.map(|wine| paths.shown(&wine.prefix)),
            gameid: wine.and_then(|wine| wine.gameid.clone()),
            store: wine.and_then(|wine| wine.store.clone()),
            target_exe,
            status,
            desktop: desktop::supported(paths)
                .and_then(|()| desktop::list(paths))
                .unwrap_or_default()
                .into_iter()
                .filter(|entry| entry.environment == environment.name)
                .map(|entry| entry.target)
                .collect(),
            played,
            emulation: environment.config.emulation.clone(),
            progress: library
                .environments
                .get(&environment.name)
                .and_then(|entry| entry.progress),
            notes: library
                .environments
                .get(&environment.name)
                .and_then(|entry| entry.notes.clone()),
        })
    }
}

/// Whether a lost CrossOver run's bottle still runs something. Only `-k0`
/// saying so counts: a probe that can't tell claims nothing.
fn bottle_busy(status: &Status) -> bool {
    let Some(run) = status.run.as_ref().filter(|_| status.lost) else {
        return false;
    };
    match (&run.runner, &run.prefix) {
        (Some(runner), Some(prefix)) if runner.is_crossover() => {
            crate::crossover::bottle::in_use(runner, prefix).unwrap_or(false)
        }
        _ => false,
    }
}

/// Whether an installer left a record behind without anything holding the
/// environment, one that can't be read included. A lost run isn't one:
/// `Status::lost` says that. Only a momentary answer, like `busy`.
pub fn unresolved(paths: &Paths, name: &str) -> bool {
    !matches!(Runtime::new(paths, name).read_operation(), Ok(None))
}

/// Reapers for several apps from one Steam install, or the failure to find them.
type ReaperScan<'a> =
    dyn Fn(&crate::steam::Install, &[String]) -> std::io::Result<ReapersByApp> + 'a;
type ReapersByApp = HashMap<String, Vec<crate::steam::Reaper>>;

/// What `status` needs to know about Steam. Finding the install and sweeping
/// the process table cost far more than a single environment's share, so both
/// happen at most once, on the first environment that needs them, for every
/// proxied environment in the batch.
struct SteamProbe<'a> {
    steam: &'a SteamFiles<'a>,
    app_ids: Vec<String>,
    scan: &'a ReaperScan<'a>,
    // io::Error can't be cloned, and every environment that asks after a
    // failed scan should report it.
    reapers: OnceCell<std::result::Result<ReapersByApp, (std::io::ErrorKind, String)>>,
}

impl<'a> SteamProbe<'a> {
    fn new(steam: &'a SteamFiles<'a>, app_ids: Vec<String>, scan: &'a ReaperScan<'a>) -> Self {
        Self {
            steam,
            app_ids,
            scan,
            reapers: OnceCell::new(),
        }
    }

    /// None when the global config can't be read or Steam isn't installed,
    /// and on a platform without Steam, where a Steam game from a portable
    /// root is never looked for in the process table.
    fn install(&self) -> Option<&crate::steam::Install> {
        if !crate::capabilities::Capabilities::current().has(crate::capabilities::Feature::Steam) {
            return None;
        }
        self.steam.install()
    }

    fn game_running(&self, install: &crate::steam::Install, app_id: &str) -> std::io::Result<bool> {
        let reapers = self.reapers.get_or_init(|| {
            (self.scan)(install, &self.app_ids).map_err(|error| (error.kind(), error.to_string()))
        });
        match reapers {
            Ok(reapers) => Ok(reapers.get(app_id).is_some_and(|found| !found.is_empty())),
            Err((kind, message)) => Err(std::io::Error::new(*kind, message.clone())),
        }
    }
}

fn status(
    paths: &Paths,
    name: &str,
    busy: Option<Operation>,
    environment: Option<&Environment>,
    steam: &SteamProbe<'_>,
) -> Result<Status> {
    let runtime = Runtime::new(paths, name);
    let mut status = runtime.status()?;
    let proxied = environment.and_then(|environment| match &environment.config.kind {
        Kind::Proxied(config) => Some(config),
        Kind::Wine(_) | Kind::Native => None,
    });
    if proxied.is_some() && status.lost {
        let lost = runtime.clean_up_lost(std::time::Duration::ZERO, &paths.stats_log(name))?;
        // Nobody reading status asked for this, so it goes to the run's log.
        if let Some(warning) = lost.hook.warning() {
            runtime.log_warning(&warning.to_string());
        }
        status = runtime.status()?;
    }
    if busy == Some(Operation::Hook(crate::hooks::Phase::After))
        && let Some(run) = runtime.read_state()?
    {
        let state = match run.status {
            RunStatus::Exited => State::Exited,
            RunStatus::Failed => State::Failed,
            RunStatus::Stopped => State::Stopped,
            RunStatus::Running => return Ok(status),
        };
        return Ok(Status {
            state,
            run: Some(run),
            lost: false,
        });
    }
    if let Some(proxied) = proxied
        && busy.is_none()
        && !matches!(status.state, State::Running | State::Starting)
        && let Some(install) = steam.install()
        && steam
            .game_running(install, &proxied.app_id)
            .context(|| text!("core-launch-steam-scan", name))?
    {
        status.state = State::SteamRunning;
        status.run = None;
    }
    Ok(status)
}

/// Reads the state, lock, installer record, and tags needed for every
/// environment shown by `list` or `status` without a name. Progress comes
/// from `library`, as the caller read it.
pub fn overview(paths: &Paths, filter: OverviewFilter<'_>, library: &Library) -> Result<Overview> {
    overview_with(paths, filter, library, &crate::steam::reapers_by_app)
}

/// `overview` from a refresh's snapshot, for a caller that shares it with its
/// own reads. Run state isn't in the snapshot, so a lost Steam run is cleaned
/// up here as `overview` would, before anything that reads the state after.
pub fn overview_from_snapshot(
    snapshot: &RefreshSnapshot<'_>,
    filter: OverviewFilter<'_>,
    library: &Library,
) -> Overview {
    overview_from(snapshot, filter, library, &crate::steam::reapers_by_app)
}

fn overview_with(
    paths: &Paths,
    filter: OverviewFilter<'_>,
    library: &Library,
    scan: &ReaperScan,
) -> Result<Overview> {
    Ok(overview_from(
        &RefreshSnapshot::read(paths)?,
        filter,
        library,
        scan,
    ))
}

fn overview_from(
    snapshot: &RefreshSnapshot<'_>,
    filter: OverviewFilter<'_>,
    library: &Library,
    scan: &ReaperScan,
) -> Overview {
    let paths = snapshot.paths();
    let locks = Locks::new(paths);
    let steam = snapshot.steam();
    let mut overview = Overview::default();
    // Collected up front so one process sweep can look for every Steam game.
    let mut app_ids: Vec<String> = snapshot
        .environments()
        .filter_map(|(_, environment)| match &environment.ok()?.config.kind {
            Kind::Proxied(proxied) => Some(proxied.app_id.clone()),
            Kind::Wine(_) | Kind::Native => None,
        })
        .collect();
    app_ids.sort();
    app_ids.dedup();
    let probe = SteamProbe::new(steam, app_ids, scan);
    for (name, environment) in snapshot.environments() {
        let entry = library.environments.get(name);
        let progress = entry.and_then(|entry| entry.progress);
        let busy = locks.busy_with(name).unwrap_or(None);
        let current = status(paths, name, busy, environment.ok(), &probe);
        let unresolved = busy.is_none() && unresolved(paths, name);
        match current {
            Ok(status)
                if !filter.running_only
                    || matches!(
                        status.state,
                        State::Running | State::Starting | State::SteamRunning
                    )
                    || busy.is_some()
                    || status.lost
                    || unresolved =>
            {
                overview.total += 1;
                match environment {
                    Ok(environment) => {
                        let tags = &environment.config.tags;
                        if filter
                            .tags
                            .is_none_or(|filter| filter.iter().all(|tag| tags.contains(tag)))
                        {
                            let kind = match &environment.config.kind {
                                // Display only: without a readable global
                                // config there's no install to show, and
                                // nothing here writes or launches.
                                Kind::Proxied(_) if steam.global().is_ok() => {
                                    let steam = overview.steam.get_or_insert_with(|| {
                                        SteamOverview::new(
                                            probe.install().cloned(),
                                            probe.steam.scan().cloned(),
                                        )
                                    });
                                    kind_report_with_steam(&environment.config.kind, Some(steam))
                                }
                                kind => KindReport::new(kind),
                            };
                            let steam_name = match &kind {
                                KindReport::Proxied { title, .. } => Some(title.as_deref()),
                                KindReport::Wine | KindReport::Native => None,
                            };
                            let title = title(
                                name,
                                &environment.config,
                                steam_name,
                                crate::launch::default_target(environment).ok(),
                            );
                            overview.environments.push(OverviewEnvironment {
                                hooks: crate::view::HooksOutput::presence(crate::launch::hooks(
                                    environment,
                                    status.run.as_ref().and_then(|run| {
                                        environment.config.targets.get(&run.target)
                                    }),
                                )),
                                kind: Some(kind),
                                title,
                                name: name.to_owned(),
                                status,
                                busy,
                                unresolved,
                                tags: tags.clone(),
                                emulation: environment.config.emulation.clone(),
                                progress,
                                store_id: details::Game::new(
                                    &environment.config,
                                    entry.and_then(|entry| entry.app_id),
                                )
                                .store_id(),
                                source: Some(Source::of(&environment.config, None)),
                            });
                        }
                    }
                    Err(err) if filter.tags.is_some() => overview.errors.push(OverviewError {
                        name: name.to_owned(),
                        message: Message::of_error(err),
                    }),
                    Err(_) => overview.environments.push(OverviewEnvironment {
                        name: name.to_owned(),
                        title: name.to_owned(),
                        kind: None,
                        status,
                        busy,
                        unresolved,
                        tags: Vec::new(),
                        hooks: None,
                        emulation: None,
                        progress,
                        store_id: None,
                        source: None,
                    }),
                }
            }
            Ok(_) => {}
            Err(err) => overview.errors.push(OverviewError {
                name: name.to_owned(),
                message: Message::of_error(&err),
            }),
        }
    }
    overview
}

/// Reading the manifest needs the runner and the prefix, and neither is
/// worth failing a whole status over, so an unreadable one reports nothing.
fn components(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &Environment,
) -> (Option<ComponentReport>, Option<ComponentReport>) {
    let wanted = Wanted::from_config(&environment.config);
    let resolved = environment
        .wine()
        .and_then(|wine| Runners::new(paths, global)?.resolve(&wine.runner))
        .ok()
        .zip(environment.prefix(paths).ok());

    let report = |component: Component| {
        let asked = wanted.get(component)?.to_owned();
        let build = Builds::new(paths, global, component)
            .and_then(|builds| builds.resolve(&asked))
            .ok()
            .map(|build| build.name().to_owned());
        let installed = resolved
            .as_ref()
            .and_then(|(runner, prefix)| install::installed(runner, prefix, component).ok())
            .flatten();
        // A pinned build whose directory was removed still counts as current,
        // since its DLLs are in the prefix either way.
        let current = installed.as_deref() == build.as_deref()
            || installed.as_deref() == Some(asked.as_str());
        Some(ComponentReport {
            configured: asked,
            resolved: build,
            installed,
            current,
        })
    };
    (report(Component::Dxvk), report(Component::Vkd3d))
}

/// The spelling `status` uses for a component line.
pub fn component_value(report: &ComponentReport) -> Text {
    let asked = &report.configured;
    match (&report.resolved, report.current) {
        (Some(build), true) if asked == LATEST => text!("core-app-component-picked", asked, build),
        (Some(build), false) if asked == LATEST => {
            text!("core-app-component-picked-pending", asked, build)
        }
        (None, true) if asked == LATEST => text!("core-app-component-none", asked),
        (None, false) if asked == LATEST => text!("core-app-component-none-pending", asked),
        // A build's name, and nothing to word.
        (_, true) => Text::plain(asked),
        (_, false) => text!("core-app-component-pending", asked),
    }
}

#[cfg(test)]
mod tests;
