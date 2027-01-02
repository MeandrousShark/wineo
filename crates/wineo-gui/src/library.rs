use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use iced::Color;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use wineo_core::art::{self, ArtConfig};
use wineo_core::capabilities::{self, Capabilities, Feature};
use wineo_core::config::Kind;
use wineo_core::details::{Genre, GenreCache, StoreId};
use wineo_core::launch;
use wineo_core::paths::Paths;
use wineo_core::refresh::RefreshSnapshot;
use wineo_core::report::{self, OverviewFilter};
use wineo_core::runtime::State;
use wineo_core::source::{Facts, Source};
use wineo_core::trash::PendingScan;
use wineo_core::{stats, steam};

use crate::language::{self, Saying, tr};
use crate::theme::Palette;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ArtPaths {
    pub(super) hero: Option<ArtFile>,
    pub(super) logo: Option<ArtFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct ArtIdentity {
    pub(super) modified: SystemTime,
    pub(super) len: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct ArtFile {
    pub(super) path: PathBuf,
    pub(super) identity: ArtIdentity,
}

impl ArtFile {
    fn resolve(path: PathBuf) -> Option<Self> {
        let metadata = fs::metadata(&path).ok()?;
        Some(Self {
            path,
            identity: ArtIdentity {
                modified: metadata.modified().ok()?,
                len: metadata.len(),
            },
        })
    }
}

/// What a card's environment runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardKind {
    Wine,
    Native,
    Proxied,
}

impl CardKind {
    fn new(kind: &Kind) -> Self {
        match kind {
            Kind::Wine(_) => Self::Wine,
            Kind::Native => Self::Native,
            Kind::Proxied(_) => Self::Proxied,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct SteamDetails {
    pub(super) app_id: String,
    pub(super) install: report::InstallReport,
    pub(super) proton: Option<String>,
    pub(super) size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Card {
    pub(super) name: String,
    /// None when the config can't be read.
    pub(super) kind: Option<CardKind>,
    pub(super) display_title: String,
    pub(super) steam: Option<SteamDetails>,
    /// What its details are looked up by.
    pub(super) store_id: Option<StoreId>,
    /// The Steam number it was given in `library.toml`.
    pub(super) app_id: Option<wineo_core::library::AppId>,
    /// Those wineo knows, from what's saved about that id.
    pub(super) genres: Vec<Genre>,
    pub(super) state: State,
    pub(super) lost: bool,
    pub(super) prefix: Option<PathBuf>,
    pub(super) busy: bool,
    pub(super) busy_holder: Option<wineo_core::operation::Operation>,
    pub(super) unresolved: bool,
    pub(super) error: Option<Saying>,
    /// Raw values, which `view` words in the language showing and against
    /// today's date, so a quiet rescan finds no change and a switch of
    /// language words them again.
    pub(super) seconds: i64,
    pub(super) playtime_unknown: bool,
    /// Sessions logged, or None when Steam's total stands in and counts
    /// none.
    pub(super) sessions: Option<usize>,
    pub(super) last_played_at: Option<Timestamp>,
    /// No stats came back for a Steam game, so when it last played isn't
    /// known either.
    pub(super) last_played_unknown: bool,
    /// Text a test shows in place of the playtime, longer than any real one.
    #[cfg(test)]
    pub(super) playtime_text: Option<String>,
    /// From `library.toml`.
    pub(super) id: Option<wineo_core::library::Id>,
    pub(super) added: Option<Timestamp>,
    pub(super) favorite: bool,
    pub(super) hidden: bool,
    pub(super) progress: Option<wineo_core::library::Progress>,
    /// The cache's copy, shared rather than copied on every rescan.
    pub(super) notes: Option<std::sync::Arc<str>>,
    pub(super) source: Source,
    pub(super) tags: Vec<String>,
    pub(super) targets: Vec<String>,
    /// What each of them runs.
    pub(super) runs: std::sync::Arc<std::collections::BTreeMap<String, crate::pressed::Runs>>,
    pub(super) default_target: Option<String>,
    pub(super) art: Option<ArtFile>,
    pub(super) panel_art: HashMap<String, ArtPaths>,
    /// GOG facts read from disk: whether it is a GOG game, and whether an
    /// interrupted update stops it from launching.
    pub(super) gog: Option<crate::gog_library::GogCard>,
    /// Epic facts from wineo's record: the game, and work left to finish.
    pub(super) epic: Option<crate::epic_library::EpicCard>,
    /// What this platform can't do that the game needs, which makes it
    /// Linux only here: shown, but never started.
    pub(super) refused: Option<Feature>,
}

/// An environment's targets as its config has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Targets {
    pub(crate) name: String,
    targets: Vec<String>,
    runs: std::sync::Arc<std::collections::BTreeMap<String, crate::pressed::Runs>>,
    default_target: Option<String>,
}

impl Targets {
    /// None when the config can't be read.
    pub(crate) fn read(paths: &Paths, name: &str) -> Option<Self> {
        let environment = wineo_core::environment::Environment::load(paths, name).ok()?;
        Some(Self::of(paths, &environment))
    }

    fn of(paths: &Paths, environment: &wineo_core::environment::Environment) -> Self {
        let runs = crate::pressed::Runs::all(paths, &environment.config);
        Self {
            name: environment.name.clone(),
            targets: runs.keys().cloned().collect(),
            runs: runs.into(),
            default_target: launch::default_target(environment).ok().map(str::to_owned),
        }
    }

    pub(crate) fn show_on(&self, card: &mut Card) {
        card.targets.clone_from(&self.targets);
        card.runs = self.runs.clone();
        card.default_target.clone_from(&self.default_target);
    }
}

impl Card {
    /// Whether this is a game; core owns the rule so copies agree with it.
    pub(super) fn is_game(&self) -> bool {
        self.source.counts_as_game(&self.tags)
    }

    /// "Play" for a game, "Launch" for anything else.
    pub(super) fn launch_button_label(&self) -> String {
        if self.is_game() {
            tr!("panel-play")
        } else {
            tr!("panel-launch")
        }
    }

    pub(super) fn active(&self) -> bool {
        matches!(
            self.state,
            State::Starting | State::Running | State::SteamRunning
        )
    }

    pub(super) fn not_installed(&self) -> bool {
        self.steam
            .as_ref()
            // A queued install has nothing on disk yet, so it dims like a game
            // Steam doesn't have.
            .is_some_and(|steam| matches!(steam.install.state, "not_installed" | "install_queued"))
    }

    /// Install takes Play's place for a game Steam doesn't have on disk.
    pub(super) fn installable(&self) -> bool {
        self.not_installed()
    }

    /// Its GOG side, unless it's Linux only: nothing store-side shows or
    /// runs for those.
    pub(super) fn gog_here(&self) -> Option<&crate::gog_library::GogCard> {
        self.gog.as_ref().filter(|_| self.refused.is_none())
    }

    /// Its Epic side, as `gog_here`.
    pub(super) fn epic_here(&self) -> Option<&crate::epic_library::EpicCard> {
        self.epic.as_ref().filter(|_| self.refused.is_none())
    }

    /// Only games Steam has fully installed offer Uninstall.
    pub(super) fn uninstallable(&self) -> bool {
        self.steam
            .as_ref()
            .filter(|_| self.refused.is_none())
            .is_some_and(|steam| matches!(steam.install.state, "installed" | "updating"))
    }

    /// How far Steam's install is, for the poster's bar.
    pub(super) fn install_progress(&self) -> Option<u8> {
        self.steam
            .as_ref()
            .filter(|steam| steam.install.state == "installing")
            .and_then(|steam| steam.install.progress)
    }

    pub(super) fn install_allows_play(&self) -> bool {
        self.steam
            .as_ref()
            .is_none_or(|steam| matches!(steam.install.state, "installed" | "updating"))
    }

    /// Whether an interrupted GOG update stops this from launching: its own,
    /// or another game's whose folder it runs from.
    pub(super) fn gog_blocks_play(&self) -> bool {
        self.gog
            .as_ref()
            .is_some_and(|gog| gog.unfinished || gog.blocked_by.is_some())
    }

    /// Work left on an Epic game stops it from starting until finished.
    pub(super) fn epic_unfinished(&self) -> bool {
        self.epic_here()
            .is_some_and(|epic| epic.unfinished.is_some())
    }

    /// A lost run or an unfinished installer may have left programs running,
    /// so the panel offers Clean up.
    pub(super) fn needs_cleanup(&self) -> bool {
        self.lost || self.unresolved
    }

    /// Finish update takes Play's place for the owner of a GOG game whose
    /// update was interrupted.
    pub(super) fn finish_update(&self) -> bool {
        self.gog_here().is_some_and(|gog| gog.unfinished)
    }

    /// Core's problem, else the install's word.
    pub(super) fn install_warning(&self) -> Option<String> {
        self.steam
            .as_ref()
            .filter(|steam| matches!(steam.install.state, "unavailable" | "unknown"))
            .map(|steam| {
                steam
                    .install
                    .problem
                    .as_ref()
                    .map_or_else(|| crate::words::install(&steam.install), language::text)
            })
    }

    /// Where the state row's word comes from.
    fn state_shown(&self) -> StateShown<'_> {
        if self.error.is_some() {
            StateShown::Error
        } else if self.busy {
            StateShown::Busy
        } else if self.refused.is_some() {
            StateShown::LinuxOnly
        } else if !self.active()
            && let Some(steam) = &self.steam
            && steam.install.state != "installed"
        {
            StateShown::Install(&steam.install)
        } else {
            StateShown::Run(self.state)
        }
    }

    pub(super) fn state_word(&self) -> String {
        let shown = self.state_shown();
        let key = match shown {
            StateShown::Error => Shown::Error,
            StateShown::Busy => Shown::Busy,
            StateShown::LinuxOnly => Shown::LinuxOnly,
            StateShown::Install(install) => Shown::Install(install.state),
            StateShown::Run(state) => Shown::Run(state as u8),
        };
        memo(Memo::State(key), || match shown {
            StateShown::Error => tr!("card-state-error"),
            StateShown::Busy => tr!("card-state-busy"),
            StateShown::LinuxOnly => crate::linux_only::label(),
            StateShown::Install(install) => crate::words::install(install),
            StateShown::Run(state) => crate::words::state(state),
        })
    }

    /// `state_word` with an install's percent, for the panel.
    pub(super) fn state_label(&self) -> String {
        match self.state_shown() {
            StateShown::Install(install) => crate::words::install_progress(install),
            _ => self.state_word(),
        }
    }
    pub(super) fn dot(&self, palette: Palette) -> Color {
        if self.warns() {
            palette.warning
        } else if self.active() {
            palette.success
        } else {
            palette.muted
        }
    }
    fn warns(&self) -> bool {
        self.error.is_some()
            || self.busy
            || self.state == State::Failed
            || self.install_warning().is_some()
    }
    /// Nothing to tell at a glance: the state row shows no activity or
    /// warning, only a resting state (inactive, exited, stopped, or not
    /// installed). The poster's status chip shows for anything else.
    pub(super) fn idle(&self) -> bool {
        !self.warns() && !self.active() && !self.steam_working()
    }
    /// Steam is changing the install, which the state row names with a
    /// muted dot.
    fn steam_working(&self) -> bool {
        self.steam.as_ref().is_some_and(|steam| {
            matches!(
                steam.install.state,
                "updating" | "installing" | "install_queued" | "uninstalling"
            )
        })
    }
    pub(super) fn playtime(&self) -> String {
        #[cfg(test)]
        if let Some(text) = &self.playtime_text {
            return text.clone();
        }
        if self.playtime_unknown {
            memo(Memo::PlaytimeUnknown, || tr!("card-playtime-unknown"))
        } else {
            memo(Memo::Playtime(self.seconds), || {
                playtime_label(self.seconds)
            })
        }
    }
    pub(super) fn sessions_label(&self) -> String {
        self.sessions
            .map_or_else(|| "-".to_owned(), |sessions| sessions.to_string())
    }
    pub(super) fn last_played_label(&self) -> String {
        match self.last_played_at {
            Some(when) => {
                let (zone, today) = zone_and_today();
                let day = when.to_zoned(zone.clone()).date();
                memo(Memo::LastPlayed(day, today), || {
                    wineo_l10n::shared::day_label(crate::clock::timestamp(), when, &zone)
                })
            }
            None if self.last_played_unknown => {
                memo(Memo::LastPlayedUnknown, || tr!("card-last-played-unknown"))
            }
            None => memo(Memo::LastPlayedNever, || tr!("card-last-played-never")),
        }
    }
}

/// A card's words, which the grid and the list ask for each frame for every
/// card they draw, keyed by what they're made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Memo {
    State(Shown),
    Playtime(i64),
    PlaytimeUnknown,
    /// The day it last played and the day it is, which "today" and
    /// "yesterday" depend on.
    LastPlayed(jiff::civil::Date, jiff::civil::Date),
    LastPlayedUnknown,
    LastPlayedNever,
}

/// `StateShown` as a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Shown {
    Error,
    Busy,
    LinuxOnly,
    Install(&'static str),
    Run(u8),
}

/// Words made once per language and key on this thread, since formatting
/// them for every card on every frame showed in the list view's bench.
fn memo(key: Memo, make: impl FnOnce() -> String) -> String {
    use std::cell::RefCell;
    use std::collections::HashMap;
    // Plenty for a large library's distinct playtimes and days.
    const LIMIT: usize = 4096;
    thread_local! {
        static WORDS: RefCell<HashMap<(&'static str, Memo), String>> =
            RefCell::new(HashMap::new());
    }
    let key = (crate::language::key(), key);
    if let Some(words) = WORDS.with_borrow(|words| words.get(&key).cloned()) {
        return words;
    }
    let words = make();
    WORDS.with_borrow_mut(|cache| {
        if cache.len() >= LIMIT {
            cache.clear();
        }
        cache.insert(key, words.clone());
    });
    words
}

/// The system's time zone and today in it, worked out once a second, so
/// each card's last played day doesn't ask for the zone again.
fn zone_and_today() -> (TimeZone, jiff::civil::Date) {
    use std::cell::RefCell;
    thread_local! {
        static TODAY: RefCell<Option<(i64, TimeZone, jiff::civil::Date)>> =
            const { RefCell::new(None) };
    }
    let now = crate::clock::timestamp();
    TODAY.with_borrow_mut(|today| match today {
        Some((second, zone, date)) if *second == now.as_second() => (zone.clone(), *date),
        _ => {
            let zone = TimeZone::system();
            let date = now.to_zoned(zone.clone()).date();
            *today = Some((now.as_second(), zone.clone(), date));
            (zone, date)
        }
    })
}

pub(super) fn playtime_label(seconds: i64) -> String {
    if seconds <= 0 {
        tr!("card-playtime-never")
    } else {
        wineo_l10n::shared::duration_hm(seconds)
    }
}

/// What a card's state row names.
enum StateShown<'a> {
    Error,
    Busy,
    /// A game this platform can't run, from a portable folder made on Linux.
    LinuxOnly,
    /// Steam's install, when the game isn't running and isn't fully installed.
    Install(&'a report::InstallReport),
    Run(State),
}

/// A card's playtime fields.
#[derive(Clone)]
struct Played {
    seconds: i64,
    playtime_unknown: bool,
    sessions: Option<usize>,
    last_played_at: Option<Timestamp>,
    last_played_unknown: bool,
}

/// Playtime, sessions, and last played when no stats summary came back:
/// never played, or for Steam, whose playtime isn't known then, unknown
/// rather than zero.
fn fallback_played(kind: Option<CardKind>) -> Played {
    let steam = kind == Some(CardKind::Proxied);
    Played {
        seconds: 0,
        playtime_unknown: steam,
        sessions: (!steam).then_some(0),
        last_played_at: None,
        last_played_unknown: steam,
    }
}

pub(crate) fn trash_blocked() -> String {
    tr!("card-trash-blocked")
}

/// What a card says when `name` can't load.
fn load_error(paths: &Paths, pending: &PendingScan, name: &str, error: Saying) -> Saying {
    match pending.blocking_unreadable(paths, name) {
        Some(_) => Saying::said(trash_blocked),
        None => error,
    }
}

/// What one library read found: the cards, and what's new in Steam, which
/// shows on no card.
#[derive(Debug, Clone)]
pub(super) struct Loaded {
    pub(super) cards: Vec<Card>,
    pub(super) discovery: steam::Discovery,
}

/// `load_read` for tests, which mostly want the cards.
#[cfg(test)]
pub(super) fn load_library(paths: &Paths) -> anyhow::Result<Vec<Card>> {
    load_read(paths).map(|loaded| loaded.cards)
}

/// `load_read_on` with the Linux list, as most tests want.
#[cfg(test)]
pub(super) fn load_read(paths: &Paths) -> anyhow::Result<Loaded> {
    load_read_on(paths, Capabilities::LINUX)
}

#[cfg(test)]
pub(super) fn load_read_on(paths: &Paths, capabilities: Capabilities) -> anyhow::Result<Loaded> {
    load_library_and_saved(paths, capabilities, &GenreCache::default()).0
}

#[cfg(test)]
pub(super) fn load_library_and_problem(
    paths: &Paths,
) -> (anyhow::Result<Loaded>, Option<wineo_core::library::Problem>) {
    let genres = GenreCache::default();
    let (loaded, saved) = load_library_and_saved(paths, Capabilities::LINUX, &genres);
    (loaded, saved.problem)
}

/// `load_read_on` with `library.toml` from the same read, so an explicit
/// reload shows or clears its banner and brings its presets itself.
pub(super) fn load_library_and_saved(
    paths: &Paths,
    capabilities: Capabilities,
    genres: &GenreCache,
) -> (anyhow::Result<Loaded>, wineo_core::library::Library) {
    let saved = wineo_core::library::load(paths);
    let loaded = load_library_caching(paths, capabilities, &saved, None, None, genres);
    (loaded, saved)
}

/// `load_library` with `library.toml` already read and, when given, the
/// stats logs and Steam's `appinfo.vdf` read through caches, so a caller that
/// reads often can skip what didn't change.
#[cfg(test)]
pub(super) fn load_library_with(
    paths: &Paths,
    saved: &wineo_core::library::Library,
    stats: Option<&mut stats::Cache>,
    appinfo: Option<&steam::AppInfoCache>,
) -> anyhow::Result<Loaded> {
    load_library_on(paths, Capabilities::LINUX, saved, stats, appinfo)
}

/// `load_library_with` for the platform `capabilities` describes.
#[cfg(test)]
pub(super) fn load_library_on(
    paths: &Paths,
    capabilities: Capabilities,
    saved: &wineo_core::library::Library,
    stats: Option<&mut stats::Cache>,
    appinfo: Option<&steam::AppInfoCache>,
) -> anyhow::Result<Loaded> {
    let genres = GenreCache::default();
    load_library_caching(paths, capabilities, saved, stats, appinfo, &genres)
}

/// The read behind all of these. `genres` is the app's one cache, for an
/// explicit reload too, since it always goes by the files as they are.
pub(super) fn load_library_caching(
    paths: &Paths,
    capabilities: Capabilities,
    saved: &wineo_core::library::Library,
    stats: Option<&mut stats::Cache>,
    appinfo: Option<&steam::AppInfoCache>,
    genres: &GenreCache,
) -> anyhow::Result<Loaded> {
    // The overviews and every card share one read of the trash, the configs,
    // and Steam's files. The report comes first: its lost-run cleanup rewrites
    // the run state that everything after it goes by.
    let snapshot = RefreshSnapshot::read_with(paths, appinfo)?;
    let pending = snapshot.pending();
    let overview = report::overview_from_snapshot(&snapshot, OverviewFilter::default(), saved);
    let tools = overview
        .steam
        .as_ref()
        .and_then(|steam| steam.install.as_ref())
        .map(steam::compat_tools)
        .unwrap_or_default();
    let stats = stats::overview_from_snapshot(&snapshot, stats);
    let played: HashMap<_, _> = stats
        .rows
        .into_iter()
        .map(|(name, summary)| {
            let played = Played {
                seconds: summary.seconds,
                playtime_unknown: summary.playtime_unknown,
                sessions: (summary.source != wineo_core::stats::Source::Steam)
                    .then_some(summary.sessions),
                last_played_at: summary.last_played,
                last_played_unknown: false,
            };
            (name, played)
        })
        .collect();
    let gog = crate::gog_library::Folders::read(paths);
    // One answer for each id, so its games never disagree.
    let genres = {
        let ids = overview.environments.iter();
        genres.known(paths, ids.filter_map(|item| item.store_id.as_ref()))
    };
    let mut cards = Vec::new();
    for item in overview.environments {
        let mut steam_platform = None;
        let steam = if let Some(report::KindReport::Proxied {
            app_id, install, ..
        }) = &item.kind
        {
            let entry = overview
                .steam
                .as_ref()
                .and_then(|steam| steam.manifests.iter().find(|entry| entry.app_id == *app_id));
            // appinfo is only read if this game's placement gets that far.
            let placement = steam::place(entry, &tools, app_id, || {
                snapshot.appinfo().and_then(|read| read.as_ref().ok())
            });
            steam_platform = placement.platform;
            Some(SteamDetails {
                app_id: app_id.clone(),
                install: install.clone(),
                proton: placement.proton,
                size: entry
                    .and_then(|entry| entry.manifest.as_ref().ok())
                    .map(|manifest| manifest.size_on_disk),
            })
        } else {
            None
        };
        let mut prefix = None;
        let mut kind = None;
        let mut targets = Targets::default();
        // The overview works the title out from the same snapshot.
        let title = item.title.clone();
        let mut panel_art = HashMap::new();
        let mut gog_card = None;
        let mut epic_card = None;
        let mut refused = None;
        // The overview's kind, for when the config can't be loaded here.
        let mut source = Source::new(Facts {
            steam: matches!(item.kind, Some(report::KindReport::Proxied { .. })),
            native: matches!(item.kind, Some(report::KindReport::Native)),
            steam_platform,
            ..Facts::default()
        });
        let loaded = snapshot
            .environment(&item.name)
            .expect("the overview lists the snapshot's environments");
        let (error, art) = match loaded {
            Ok(env) => {
                // On Linux it would name what CrossOver itself lacks, and
                // nothing there is Linux only.
                if capabilities.is_macos() {
                    refused = capabilities::first_refused(capabilities, &env.config, None);
                }
                kind = Some(CardKind::new(&env.config.kind));
                source = Source::of(&env.config, steam_platform);
                gog_card = gog.card(paths, env);
                epic_card = crate::epic_library::card(paths, env);
                prefix = env.prefix(paths).ok();
                targets = Targets::of(paths, env);
                let dir = paths.art_dir(&item.name);
                let resolved = (|| {
                    let config = ArtConfig::load(&dir)?;
                    for target in &targets.targets {
                        let hero = art::resolve(&dir, &config, Some(target), art::Kind::Hero)
                            .ok()
                            .flatten()
                            .and_then(|found| ArtFile::resolve(found.found.path));
                        let logo = art::resolve(&dir, &config, Some(target), art::Kind::Logo)
                            .ok()
                            .flatten()
                            .and_then(|found| ArtFile::resolve(found.found.path));
                        panel_art.insert(target.clone(), ArtPaths { hero, logo });
                    }
                    Ok::<_, wineo_core::Error>(
                        art::resolve(
                            &dir,
                            &config,
                            targets.default_target.as_deref(),
                            art::Kind::Grid,
                        )?
                        .and_then(|found| ArtFile::resolve(found.found.path)),
                    )
                })();
                match resolved {
                    Ok(path) => (None, path),
                    Err(error) => (Some(Saying::top(&error)), None),
                }
            }
            Err(error) => (
                Some(load_error(paths, pending, &item.name, Saying::top(error))),
                None,
            ),
        };
        let played = played
            .get(&item.name)
            .cloned()
            .unwrap_or_else(|| fallback_played(kind));
        let entry = saved.environments.get(&item.name);
        cards.push(Card {
            seconds: played.seconds,
            playtime_unknown: played.playtime_unknown,
            sessions: played.sessions,
            last_played_at: played.last_played_at,
            last_played_unknown: played.last_played_unknown,
            #[cfg(test)]
            playtime_text: None,
            id: entry.and_then(|entry| entry.id),
            added: entry.and_then(|entry| entry.added),
            favorite: entry.is_some_and(|entry| entry.favorite),
            hidden: entry.is_some_and(|entry| entry.hidden),
            progress: entry.and_then(|entry| entry.progress),
            notes: entry.and_then(|entry| entry.notes.clone()),
            source,
            tags: item.tags,
            name: item.name,
            kind,
            display_title: title,
            steam,
            genres: item
                .store_id
                .as_ref()
                .and_then(|id| genres.get(id))
                .cloned()
                .unwrap_or_default(),
            store_id: item.store_id,
            app_id: entry.and_then(|entry| entry.app_id),
            state: item.status.state,
            lost: item.status.lost,
            prefix,
            busy: item.busy.is_some() || item.status.lost || item.unresolved,
            busy_holder: item.busy,
            unresolved: item.unresolved,
            error,
            art,
            targets: targets.targets,
            runs: targets.runs,
            default_target: targets.default_target,
            panel_art,
            gog: gog_card,
            epic: epic_card,
            refused,
        });
    }
    for error in overview.errors {
        if cards.iter().any(|card| card.name == error.name) {
            continue;
        }
        let played = played
            .get(&error.name)
            .cloned()
            .unwrap_or_else(|| fallback_played(None));
        let entry = saved.environments.get(&error.name);
        let title = error.name.clone();
        let message = load_error(paths, pending, &error.name, error.message.into());
        cards.push(Card {
            seconds: played.seconds,
            playtime_unknown: played.playtime_unknown,
            sessions: played.sessions,
            last_played_at: played.last_played_at,
            last_played_unknown: played.last_played_unknown,
            #[cfg(test)]
            playtime_text: None,
            id: entry.and_then(|entry| entry.id),
            added: entry.and_then(|entry| entry.added),
            favorite: entry.is_some_and(|entry| entry.favorite),
            hidden: entry.is_some_and(|entry| entry.hidden),
            progress: entry.and_then(|entry| entry.progress),
            notes: entry.and_then(|entry| entry.notes.clone()),
            source: Source::new(Facts::default()),
            tags: Vec::new(),
            name: error.name,
            kind: None,
            display_title: title,
            steam: None,
            store_id: None,
            app_id: entry.and_then(|entry| entry.app_id),
            genres: Vec::new(),
            state: State::Inactive,
            lost: false,
            prefix: None,
            busy: false,
            busy_holder: None,
            unresolved: false,
            error: Some(message),
            art: None,
            targets: Vec::new(),
            runs: std::sync::Arc::default(),
            default_target: None,
            panel_art: HashMap::new(),
            gog: None,
            epic: None,
            refused: None,
        });
    }
    cards.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Loaded {
        cards,
        discovery: snapshot.discovery(saved),
    })
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
