//! The Heroic import's worker side: preparing, planning, applying, and copy progress.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use wineo_core::hooks::Phase;

use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::download::{Client, Progress, Provider};
use wineo_core::environment::{Currency, EnvironmentIdentity};
use wineo_core::heroic::{
    HeroicCandidate, HeroicGameKind, HeroicListing, HeroicSource, SettingsReview,
};
use wineo_core::heroic_import::{
    self, Game, LibraryOptions, Options, Playtime, Policy, Registered, RunnerCopy,
    RunnerSuggestion, Warning,
};
use wineo_core::import;
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;

use crate::download_progress::{Throttle, download_line};
use crate::flow::{artwork, posters};
use crate::language::{self, Saying, tr};
use crate::runner_label::{self, Choice};
use wineo_core::capabilities::Capabilities;

use super::{BatchOptions, Draft, Prepared, Refreshed, Review};

pub(super) fn prepare_game(
    paths: &Paths,
    source: &HeroicSource,
    candidate: HeroicCandidate,
) -> Result<Prepared, Saying> {
    let global = GlobalConfig::load(paths).map_err(|e| Saying::top(&e))?;
    let (runners, names) = runner_choices(paths, &global, true)?;
    let (
        suggested,
        runner,
        raw_arguments,
        working_directory,
        environment,
        gamemode,
        wayland,
        mangohud,
        gamescope,
        hook_paths,
        hdr,
    ) = if candidate.kind == HeroicGameKind::Windows {
        let imported = source.inspect(&candidate.id).map_err(|e| Saying::top(&e))?;
        let (suggestion, runner) = suggest(paths, &global, &runners, &names, &imported)?;
        let hook_paths = hook_paths(&imported.settings_review);
        (
            Some(suggestion),
            runner,
            imported.launcher_args,
            imported
                .cwd
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
            imported
                .env
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect(),
            imported.gamemode,
            Some(imported.enable_wine_wayland),
            imported.mangohud,
            imported.gamescope,
            hook_paths,
            imported.enable_hdr,
        )
    } else {
        let imported = source
            .inspect_native(&candidate.id)
            .map_err(|e| Saying::top(&e))?;
        let hook_paths = hook_paths(&imported.settings_review);
        (
            None,
            String::new(),
            imported.launcher_args,
            String::new(),
            imported
                .env
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect(),
            imported.gamemode,
            None,
            imported.mangohud,
            imported.gamescope,
            hook_paths,
            false,
        )
    };
    let (arguments, unparsed_arguments) =
        match wineo_core::heroic::parse_launcher_args(&raw_arguments) {
            Ok(arguments) => (arguments, None),
            Err(_) => (Vec::new(), Some(raw_arguments)),
        };
    Ok(Prepared {
        candidate,
        runners: names,
        suggested,
        runner,
        // Heroic import is only offered on the Linux list.
        offer: runner_label::offer(paths, &global, Capabilities::LINUX),
        arguments,
        unparsed_arguments,
        working_directory,
        environment,
        gamemode,
        wayland,
        mangohud,
        gamescope,
        hook_paths,
        hdr,
    })
}

/// Installed runners as the pickers show them, with the system wine first
/// when it's wanted and there is one.
pub(crate) fn runner_choices(
    paths: &Paths,
    global: &GlobalConfig,
    system: bool,
) -> Result<(Runners, Vec<Choice>), Saying> {
    let runners = Runners::new(paths, global).map_err(|e| Saying::top(&e))?;
    let mut choices: Vec<Choice> = runners
        .list()
        .map_err(|e| Saying::top(&e))?
        .runners
        .iter()
        .map(|runner| Choice::of(paths, runner))
        .collect();
    if system && runners.resolve("wine").is_ok() {
        choices.insert(0, Choice::plain("wine"));
    }
    Ok((runners, choices))
}

/// What to do about a Windows game's runner, and the runner that starts out
/// picked for it.
pub(crate) fn suggest(
    paths: &Paths,
    global: &GlobalConfig,
    runners: &Runners,
    choices: &[Choice],
    imported: &wineo_core::heroic::HeroicImport,
) -> Result<(RunnerSuggestion, String), Saying> {
    let suggestion = heroic_import::suggest_runner(paths, global, imported, None)
        .map_err(|e| Saying::top(&e))?;
    let runner = match &suggestion {
        RunnerSuggestion::Use(name) => name.clone(),
        RunnerSuggestion::Copy(_) => String::new(),
        RunnerSuggestion::Choose { proton, .. } => choices
            .iter()
            .find(|choice| {
                runners
                    .resolve(&choice.name)
                    .is_ok_and(|runner| runner.is_proton() == *proton)
            })
            .map(|choice| choice.name.clone())
            .unwrap_or_default(),
    };
    Ok((suggestion, runner))
}

pub(super) fn batch_options(paths: &Paths) -> Result<BatchOptions, Saying> {
    let global = GlobalConfig::load(paths).map_err(|e| Saying::top(&e))?;
    let (runners, choices) = runner_choices(paths, &global, false)?;
    let runner = runners
        .newest_proton()
        .map_err(|e| Saying::top(&e))?
        .map(|runner| runner.selection().to_owned())
        .unwrap_or_default();
    Ok(BatchOptions {
        runner,
        runners: choices,
        art_fetch_enabled: !global.art.fetch.kinds().is_empty(),
        offer: runner_label::offer(paths, &global, Capabilities::LINUX),
    })
}

pub(super) fn refresh(
    paths: &Paths,
    single: Option<(HeroicSource, HeroicCandidate)>,
) -> Result<Refreshed, Saying> {
    let Some((source, candidate)) = single else {
        return batch_options(paths).map(Refreshed::Batch);
    };
    let global = GlobalConfig::load(paths).map_err(|e| Saying::top(&e))?;
    let (runners, choices) = runner_choices(paths, &global, true)?;
    let imported = source.inspect(&candidate.id).map_err(|e| Saying::top(&e))?;
    let (suggested, runner) = suggest(paths, &global, &runners, &choices, &imported)?;
    Ok(Refreshed::Single {
        runners: choices,
        suggested: Some(suggested),
        runner,
    })
}

/// The review's runner line, naming the launcher when the build isn't
/// wineo's, like `Runner: GE-Proton-latest (Heroic)`.
pub(super) fn runner_line(paths: &Paths, runner: &wineo_core::runner::Runner) -> String {
    tr!(
        "flow-heroic-review-runner",
        runner = runner_label::labeled(runner.selection(), runner_label::launcher(paths, runner))
    )
}

pub(super) fn quote_args(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| format!("'{}'", argument.replace('\'', "'\"'\"'")))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn plan_review(
    paths: &Paths,
    listing: &HeroicListing,
    selected: Option<usize>,
    draft: &Draft,
) -> Result<Review, Saying> {
    let global = GlobalConfig::load(paths).map_err(|e| Saying::top(&e))?;
    if draft.desktop {
        wineo_core::desktop::supported(paths).map_err(|e| Saying::top(&e))?;
    }
    if draft.batch {
        let has_windows = listing.candidates.iter().any(|candidate| {
            draft.games.contains(&candidate.id) && candidate.kind == HeroicGameKind::Windows
        });
        let runner = if has_windows {
            if draft.runner.trim().is_empty() {
                return Err(tr!("flow-heroic-runner-needed-windows").into());
            }
            Some(draft.runner.as_str())
        } else {
            None
        };
        let mut library = heroic_import::plan_selection(
            paths,
            &global,
            listing,
            &draft.games,
            runner,
            &LibraryOptions {
                adopt: draft.adopt,
                arch: None,
            },
        )
        .map_err(|e| Saying::of(&e))?;
        library.recheck(paths, &global);
        return Ok(Review::Batch(library));
    }
    let candidate = selected
        .and_then(|index| listing.candidates.get(index))
        .ok_or_else(|| tr!("flow-heroic-game-needed"))?;
    if draft.name.trim().is_empty() {
        return Err(tr!("flow-heroic-name-needed").into());
    }
    if let Some(problem) = wineo_core::name::problem(&draft.name) {
        return Err(tr!(
            "flow-heroic-name-invalid",
            problem = language::text(&problem)
        )
        .into());
    }
    if paths.environment_config(&draft.name).exists() {
        return Err(tr!("flow-heroic-name-taken", name = draft.name.as_str()).into());
    }
    let source = &listing.source;
    let mut missing_build = None;
    let game = if candidate.kind == HeroicGameKind::Native {
        let mut plan = heroic_import::plan_native(source, &candidate.id, Some(draft.name.clone()))
            .map_err(|e| Saying::top(&e))?;
        plan.set_executable(PathBuf::from(&draft.executable))
            .map_err(|e| Saying::top(&e))?;
        plan.set_launcher_args(&quote_args(&draft.arguments))
            .map_err(|e| Saying::top(&e))?;
        plan.set_working_directory(
            (!draft.working_directory.trim().is_empty())
                .then(|| PathBuf::from(&draft.working_directory)),
        );
        if draft.environment_dirty {
            plan.set_environment(&draft.environment)
                .map_err(|e| Saying::top(&e))?;
        }
        if draft.gamemode_dirty {
            plan.set_gamemode(draft.gamemode);
        }
        if draft.mangohud_dirty {
            plan.set_mangohud(draft.mangohud);
        }
        if draft.gamescope.dirty {
            plan.set_gamescope(draft.gamescope.resolved()?);
        }
        plan.set_desktop_enabled(draft.desktop);
        plan.reject_invalid().map_err(|e| Saying::top(&e))?;
        plan.check_exe(paths, &global)
            .map_err(|e| Saying::top(&e))?;
        Game::Native(plan)
    } else {
        if draft.runner.trim().is_empty() {
            return Err(tr!("flow-heroic-runner-needed").into());
        }
        let mut plan = heroic_import::plan_game(
            paths,
            &global,
            source,
            &candidate.id,
            &draft.runner,
            Options {
                name: Some(draft.name.clone()),
                adopt: draft.adopt,
                ..Options::default()
            },
        )
        .map_err(|e| Saying::of(&e))?;
        let exe = plan
            .resolve_path(paths, &draft.executable)
            .map_err(|e| Saying::top(&e))?;
        plan.set_executable(exe).map_err(|e| Saying::top(&e))?;
        let cwd = if draft.working_directory.trim().is_empty() {
            None
        } else {
            Some(
                plan.resolve_path(paths, &draft.working_directory)
                    .map_err(|e| Saying::top(&e))?,
            )
        };
        plan.set_working_directory(cwd);
        plan.set_launcher_args(&quote_args(&draft.arguments))
            .map_err(|e| Saying::top(&e))?;
        if draft.environment_dirty {
            let mut entries = draft.environment.clone();
            let hdr_key = if plan.runner().is_proton() {
                "PROTON_ENABLE_HDR"
            } else {
                "DXVK_HDR"
            };
            if plan.resolved().enable_hdr
                && !entries
                    .iter()
                    .any(|entry| entry.starts_with(&format!("{hdr_key}=")))
                && let Some(value) = plan.resolved().env.get(hdr_key)
            {
                entries.push(format!("{hdr_key}={value}"));
            }
            plan.set_environment(&entries)
                .map_err(|e| Saying::top(&e))?;
        }
        if draft.gamemode_dirty {
            plan.set_gamemode(draft.gamemode);
        }
        if draft.mangohud_dirty {
            plan.set_mangohud(draft.mangohud);
        }
        if draft.gamescope.dirty {
            plan.set_gamescope(draft.gamescope.resolved()?);
        }
        if draft.wayland_dirty {
            plan.set_wayland(draft.wayland)
                .map_err(|e| Saying::top(&e))?;
        }
        if draft.hdr_dirty {
            plan.set_hdr(draft.hdr).map_err(|e| Saying::top(&e))?;
        }
        plan.set_desktop_enabled(draft.desktop);
        plan.resolve(Policy::Defaults);
        if let Some(finding) = plan.blocking().next() {
            return Err(finding.issue.message.clone().into());
        }
        missing_build = plan
            .missing_build(paths, &global)
            .map_err(|e| Saying::top(&e))?
            .map(|missing| (missing.component, missing.version));
        Game::Windows(plan)
    };
    let runner_line = match &game {
        Game::Windows(plan) => Some(runner_line(paths, plan.runner())),
        Game::Native(_) => None,
    };
    Ok(Review::Single {
        game: Box::new(game),
        missing_build,
        runner_line,
    })
}

pub(super) fn apply_game(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    game: &Game,
    token: &Token,
    mut progress: impl FnMut(import::ImportProgress),
) -> anyhow::Result<Registered> {
    if token.is_canceled() {
        anyhow::bail!(tr!("flow-heroic-import-canceled"));
    }
    match game {
        Game::Windows(plan) => {
            let mut warnings = Vec::new();
            let mut registered =
                heroic_import::apply(paths, global, source, plan, token, |event| match event {
                    import::ImportProgress::Warning(warning) => warnings.push(warning),
                    event => progress(event),
                })?;
            registered.warnings.extend(warnings);
            Ok(registered)
        }
        Game::Native(plan) => heroic_import::apply_native(paths, source, plan),
    }
}

pub(super) fn heroic_id(game: &Game) -> &str {
    match game {
        Game::Windows(plan) => &plan.heroic().id,
        Game::Native(plan) => &plan.heroic().id,
    }
}

/// Brings an imported environment's desktop entries in line, only while it
/// is still the environment `identity` names: a replacement's are left
/// alone. When `library.toml` can't be read nothing is written, and the
/// error is the entries sentence, except on a portable root, which has no
/// entries. Ok(None) when they were left alone.
pub(super) fn finish_entries(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    registered: &Registered,
    identity: Option<EnvironmentIdentity>,
) -> Result<Option<Vec<wineo_core::desktop::Change>>, artwork::EntriesError> {
    match identity.map(|held| held.is_current(paths, name)) {
        None | Some(Currency::Current) => registered
            .finish(paths, global)
            .map(Some)
            .map_err(|error| artwork::EntriesError::Failed(Saying::top(&error))),
        Some(Currency::Changed) => Ok(None),
        Some(Currency::LibraryUnreadable) if wineo_core::desktop::supported(paths).is_ok() => Err(
            artwork::EntriesError::LibraryUnreadable(artwork::entries_unreadable(name).into()),
        ),
        Some(Currency::LibraryUnreadable) => Ok(None),
    }
}

/// What a batch does for one game once it registered: its Heroic poster,
/// its art when `fetch` is given, then its desktop entries, all with the
/// identity the import returned. `status` names each phase. Returns the
/// game's notes.
#[allow(clippy::too_many_arguments)]
pub(super) fn finish_batch_game(
    paths: &Paths,
    global: &GlobalConfig,
    (name, app): (&str, &str),
    poster: Option<&BatchPoster>,
    registered: &Registered,
    fetch: Option<&dyn Fn(Option<EnvironmentIdentity>) -> artwork::Fetched>,
    token: &Token,
    mut status: impl FnMut(Saying),
) -> Vec<Saying> {
    let mut notes = Vec::new();
    status(Saying::said(|| tr!("flow-heroic-phase-art")));
    let identity = registered.identity;
    notes.extend(store_heroic_poster(paths, name, app, poster, identity));
    if let Some(fetch) = fetch {
        notes.extend(
            super::art_notes(fetch(identity).art, token)
                .into_iter()
                .map(Saying::from),
        );
    }
    status(Saying::said(|| tr!("flow-heroic-phase-entries")));
    match finish_entries(paths, global, name, registered, identity) {
        Ok(_) => {}
        Err(artwork::EntriesError::LibraryUnreadable(sentence)) => notes.push(sentence),
        Err(artwork::EntriesError::Failed(error)) => {
            notes.push(error.framed(|error| tr!("flows-desktop-entry-error", error = error)));
        }
    }
    notes
}

/// A Heroic poster a batch may store, and whether the grid decoded it.
#[derive(Debug, Clone)]
pub(super) struct BatchPoster {
    pub(super) path: PathBuf,
    pub(super) decoded: bool,
}

/// Stores Heroic's cached poster as a batch-imported environment's Grid art.
/// It runs before SteamGridDB, which then only fills what's still missing. Art
/// never undoes an import, so a failure is only a note. Runs on a worker,
/// since a poster the grid hadn't decoded yet is decoded here.
pub(super) fn store_heroic_poster(
    paths: &Paths,
    name: &str,
    app: &str,
    poster: Option<&BatchPoster>,
    identity: Option<EnvironmentIdentity>,
) -> Option<Saying> {
    let poster = poster.filter(|poster| decodes(paths, poster))?;
    let identity = match identity {
        Some(identity) => identity,
        // Only with a poster to store, so an import with none never gives
        // the environment an id. A name core would refuse, or a missing
        // environment, gets that error.
        None => match EnvironmentIdentity::acquire_existing(paths, name) {
            Ok(identity) => identity,
            Err(error) => return Some(poster_failed(&error)),
        },
    };
    store_decoded_poster(paths, name, app, poster, identity)
}

/// `store_heroic_poster`, stored only while the environment is still the one
/// `identity` was read from, which is checked under the art lock.
#[cfg(test)]
pub(super) fn store_heroic_poster_for(
    paths: &Paths,
    name: &str,
    app: &str,
    poster: Option<&BatchPoster>,
    identity: EnvironmentIdentity,
) -> Option<Saying> {
    let poster = poster.filter(|poster| decodes(paths, poster))?;
    store_decoded_poster(paths, name, app, poster, identity)
}

/// Whether the poster decodes, since core only checks the signature.
fn decodes(paths: &Paths, poster: &BatchPoster) -> bool {
    poster.decoded
        || posters::decode_waiting(&poster.path, &paths.art_cache_dir(), None)
            .is_some_and(|decoded| decoded.is_ok())
}

fn store_decoded_poster(
    paths: &Paths,
    name: &str,
    app: &str,
    poster: &BatchPoster,
    identity: EnvironmentIdentity,
) -> Option<Saying> {
    match heroic_import::store_poster(paths, name, app, &poster.path, identity) {
        Ok(_) => None,
        Err(wineo_core::Error::ArtEnvironmentChanged(_)) => Some(artwork::changed_message(
            name,
            identity.id().is_some(),
            artwork::NOT_STORED,
        )),
        Err(error) => Some(poster_failed(&error)),
    }
}

fn poster_failed(error: &wineo_core::Error) -> Saying {
    Saying::top(error).framed(|error| tr!("flow-heroic-poster-failed", error = error))
}

/// How often copy progress reaches the UI. Core reports every copied file,
/// and a message per file floods the channel on a large prefix.
pub(super) const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Turns core's import progress into a readable phase, throttled.
#[derive(Debug, Default)]
pub(super) struct CopyProgress {
    total: u64,
    copied: u64,
    sent: Option<Instant>,
}

impl CopyProgress {
    /// The phase to show for `progress`, or None when it's too soon after
    /// the last one.
    pub(super) fn record(
        &mut self,
        progress: &import::ImportProgress,
        now: Instant,
    ) -> Option<Saying> {
        self.due(progress, now).then(|| self.phase(progress))
    }

    /// Counts `progress` and says whether it should show. The last copied
    /// file always shows.
    fn due(&mut self, progress: &import::ImportProgress, now: Instant) -> bool {
        if let import::ImportProgress::Started { entries } = progress {
            self.total = *entries;
            self.copied = 0;
        }
        if let import::ImportProgress::Copied { .. } = progress {
            self.copied += 1;
            let due = self.copied >= self.total
                || self
                    .sent
                    .is_none_or(|sent| now.duration_since(sent) >= PROGRESS_INTERVAL);
            if !due {
                return false;
            }
        }
        self.sent = Some(now);
        true
    }

    /// Words the count when it's drawn, so it holds the numbers.
    fn counts(&self) -> impl Fn() -> String + Send + Sync + 'static {
        let (copied, total) = (self.copied, self.total);
        move || {
            tr!(
                "flow-heroic-files-of",
                copied = grouped(copied),
                total = total,
                shown = grouped(total)
            )
        }
    }

    fn phase(&self, progress: &import::ImportProgress) -> Saying {
        match progress {
            import::ImportProgress::Started { .. } | import::ImportProgress::Copied { .. } => {
                let counts = self.counts();
                Saying::said(move || tr!("flow-heroic-phase-copying", counts = counts()))
            }
            import::ImportProgress::Checking { entries } => {
                let entries = *entries;
                Saying::said(move || {
                    tr!(
                        "flow-heroic-phase-checking",
                        count = entries,
                        shown = grouped(entries)
                    )
                })
            }
            import::ImportProgress::Finished { .. } => {
                Saying::said(|| tr!("flow-heroic-phase-finishing"))
            }
            import::ImportProgress::Warning(warning) => warning.clone().into(),
        }
    }
}

/// `import_status` around a phase, worded when it's drawn.
pub(super) fn import_line(
    title: &str,
    position: Option<(usize, usize)>,
    phase: Option<Saying>,
) -> Saying {
    let title = title.to_owned();
    match phase {
        Some(phase) => phase.framed(move |phase| import_status(&title, position, Some(&phase))),
        None => Saying::said(move || import_status(&title, position, None)),
    }
}

/// "(2 of 5) Importing Title: phase", without the position for a single game
/// and with an ellipsis before the first phase.
pub(super) fn import_status(
    title: &str,
    position: Option<(usize, usize)>,
    phase: Option<&str>,
) -> String {
    match (position, phase) {
        (Some((index, count)), Some(phase)) => tr!(
            "flow-heroic-importing-phase-of",
            position = index,
            count = count,
            title = title,
            phase = phase
        ),
        (Some((index, count)), None) => tr!(
            "flow-import-importing-one-of",
            position = index,
            count = count,
            title = title
        ),
        (None, Some(phase)) => tr!("flow-heroic-importing-phase", title = title, phase = phase),
        (None, None) => tr!("flow-import-importing-one", title = title),
    }
}

/// `n` with comma thousands separators.
pub(super) fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Which of Heroic's launch scripts a path belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hook {
    Before,
    After,
}

impl Hook {
    /// The review line for the script at `path`.
    pub(super) fn line(self, path: &str) -> String {
        match self {
            Self::Before => tr!("flow-heroic-hook-before", path = path),
            Self::After => tr!("flow-heroic-hook-after", path = path),
        }
    }
}

pub(super) fn hook_paths(review: &SettingsReview) -> Vec<(Hook, String)> {
    review
        .hooks()
        .into_iter()
        .map(|(phase, path)| {
            let hook = match phase {
                Phase::Before => Hook::Before,
                Phase::After => Hook::After,
            };
            (hook, path)
        })
        .collect()
}

/// The review only calls out anti-cheat, once even when both EAC and
/// BattlEye are on, since the game may not run without it.
pub(crate) fn review_warnings(warnings: &[Warning]) -> Vec<String> {
    if warnings.contains(&Warning::AntiCheatNotImported) {
        vec![tr!("flow-heroic-anti-cheat")]
    } else {
        Vec::new()
    }
}

/// `playtime_saying` worded now, for GOG's flow.
pub(crate) fn playtime_note(playtime: &Playtime) -> Option<String> {
    playtime_saying(playtime).map(|note| note.whole())
}

pub(super) fn playtime_saying(playtime: &Playtime) -> Option<Saying> {
    let note = |reason: &wineo_core::text::Message, sentence: fn(String) -> String| {
        let reason = reason.clone();
        Some(Saying::made(move || {
            language::message(&reason).within(sentence).into()
        }))
    };
    match playtime {
        Playtime::None | Playtime::Imported => None,
        Playtime::Unreadable(reason) => note(reason, |reason| {
            tr!("flow-heroic-playtime-unreadable", reason = reason)
        }),
        Playtime::NotRecorded(reason) => note(reason, |reason| {
            tr!("flow-heroic-playtime-not-recorded", reason = reason)
        }),
    }
}

#[derive(Clone)]
pub(crate) enum Prerequisite {
    CopyRunner(RunnerCopy),
    Download(Provider, Option<String>),
}

impl Prerequisite {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::CopyRunner(copy) => tr!("flow-heroic-copying-runner", name = copy.name.as_str()),
            Self::Download(provider, _) => {
                tr!("flow-heroic-downloading", provider = provider.to_string())
            }
        }
    }
}

/// `download_line`, worded when it's drawn.
fn download_saying(provider: Provider, progress: Progress) -> Saying {
    match progress {
        Progress::Downloading { received, total } => {
            Saying::said(move || download_line(provider, Progress::Downloading { received, total }))
        }
        Progress::Verifying => Saying::said(move || download_line(provider, Progress::Verifying)),
        Progress::Extracting => Saying::said(move || download_line(provider, Progress::Extracting)),
        Progress::Installed(path) => {
            Saying::said(move || download_line(provider, Progress::Installed(path.clone())))
        }
        Progress::AlreadyInstalled(path) => {
            Saying::said(move || download_line(provider, Progress::AlreadyInstalled(path.clone())))
        }
    }
}

/// Installs what a review found missing, for GOG's flows as well as this one.
pub(crate) fn install_prerequisite(
    paths: &Paths,
    operation: Prerequisite,
    token: &Token,
    report: &dyn Fn(Saying),
) -> Result<String, Saying> {
    let global = GlobalConfig::load(paths).map_err(|e| Saying::top(&e))?;
    match operation {
        Prerequisite::CopyRunner(copy) => {
            let root = global.runner_root(paths).map_err(|e| Saying::top(&e))?;
            let _source_guard = copy
                .lock_source(paths, &global)
                .map_err(|e| Saying::top(&e))?;
            let mut files = CopyProgress::default();
            let receipt = import::copy_runner_reviewed(
                &copy.inspection,
                root,
                &copy.name,
                token,
                |progress| {
                    if files.due(&progress, Instant::now()) {
                        let name = copy.name.clone();
                        let line = match progress {
                            import::ImportProgress::Started { .. }
                            | import::ImportProgress::Copied { .. } => {
                                let counts = files.counts();
                                Saying::said(move || {
                                    tr!(
                                        "flow-heroic-runner-copying",
                                        name = name.as_str(),
                                        counts = counts()
                                    )
                                })
                            }
                            import::ImportProgress::Checking { entries } => {
                                Saying::said(move || {
                                    tr!(
                                        "flow-heroic-runner-checking",
                                        name = name.as_str(),
                                        count = entries,
                                        shown = grouped(entries)
                                    )
                                })
                            }
                            import::ImportProgress::Finished { .. } => Saying::said(move || {
                                tr!("flow-heroic-runner-finishing", name = name.as_str())
                            }),
                            import::ImportProgress::Warning(warning) => warning.into(),
                        };
                        report(line);
                    }
                },
            )
            .map_err(|e| Saying::of(&e))?;
            Ok(receipt.name)
        }
        Prerequisite::Download(provider, version) => {
            let client = Client::new().map_err(|e| Saying::top_of(&e))?;
            let release = match version {
                Some(name) => client.select_pinned(provider, &name),
                None => client.select(provider, None),
            }
            .map_err(|e| Saying::of(&e))?;
            let mut throttle = Throttle::new(PROGRESS_INTERVAL);
            client
                .install(paths, &global, &release, token, |progress| {
                    if throttle.pass(&progress) {
                        report(download_saying(release.provider, progress));
                    }
                })
                .map_err(|e| Saying::of(&e))?;
            Ok(release.installed_name)
        }
    }
}

#[cfg(test)]
mod english_text;
