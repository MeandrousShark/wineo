//! Applying updates: `wineo update NAME` for one game and `--all` for every
//! game with an update, with a review first, progress while it works, and
//! what changed after. A game on the installer track is rebuilt from its
//! packages; a Galaxy game is updated, repaired, or moved file by file.

use std::process::ExitCode;
use wineo_core::text::{Message, Text};

use wineo_core::gog::account::{AccountError, Session};
use wineo_core::gog::api::Secret;
use wineo_core::gog::folder::{FolderError, JournalKind, Platform, Track};
use wineo_core::gog::migrate::MigrateError;
use wineo_core::gog::update::galaxy::{self as core_galaxy, GalaxyError, PlannedUpdate};
use wineo_core::gog::update::windows::{Event, SetupError};
use wineo_core::gog::update::{
    self, Check, Options, Pending, Plan, ReviewLabel, UpdateError, Updated,
};
use wineo_core::paths::Paths;

use super::Args;
use super::epic;
use crate::cancel;
use crate::commands::galaxy;
use crate::commands::gog_support::{
    Account, Reporter, ask_password, ask_wizard, logged_out_message, needs_password, offers_wizard,
    password_from_stdin, usage_error, warn, warn_core, with_finish_hint,
};
use crate::commands::setup::watched_message;
use crate::commands::table;
use crate::commands::transfer::Cancellation;
use crate::language::{self, Later, tr};
use crate::prompt::{self, Ask, Canceled, Reply, terminal};
use crate::style;

/// The en-US words for a missing graphical session, which tests expect.
#[cfg(test)]
const NEEDS_DESKTOP: &str =
    "Updating a Windows game needs a graphical session. Run this from your desktop.";

/// Ctrl+C stopped an update after it had started changing the game folder,
/// which `wineo update` finishes.
#[derive(Debug)]
struct Interrupted {
    name: String,
    /// Whether it was finishing an interrupted install.
    install: bool,
}

impl std::fmt::Display for Interrupted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}",
            tr!("update-interrupted-while", name = self.name.as_str())
        )
    }
}

impl std::error::Error for Interrupted {}

/// An update ready to review and apply, on the track the game is on.
#[allow(clippy::large_enum_variant)]
enum Ready {
    Installer(Pending),
    Galaxy(core_galaxy::update::Plan),
    /// Only the branch or pin changes.
    Follow(core_galaxy::FollowPlan),
}

impl Ready {
    fn environment(&self) -> &str {
        match self {
            Self::Installer(pending) => pending.environment(),
            Self::Galaxy(plan) => plan.environment(),
            Self::Follow(plan) => plan.environment(),
        }
    }

    fn kind(&self) -> JournalKind {
        match self {
            Self::Installer(pending) => pending.kind(),
            Self::Galaxy(plan) => plan.kind(),
            Self::Follow(_) => JournalKind::Update,
        }
    }

    fn is_recovery(&self) -> bool {
        match self {
            Self::Installer(pending) => pending.is_recovery(),
            Self::Galaxy(plan) => plan.is_recovery(),
            Self::Follow(_) => false,
        }
    }

    fn warnings(&self) -> &[Message] {
        match self {
            Self::Installer(pending) => pending.warnings(),
            Self::Galaxy(plan) => plan.warnings(),
            Self::Follow(plan) => plan.warnings(),
        }
    }

    fn finished(&self) -> Text {
        match self {
            Self::Installer(pending) => pending.finished(),
            Self::Galaxy(plan) => plan.finished(),
            Self::Follow(plan) => plan.finished(),
        }
    }
}

/// What planning an update found.
#[allow(clippy::large_enum_variant)]
enum Planned {
    UpToDate(Vec<Message>),
    /// A pinned game, with what to say instead of updating it.
    Pinned(Message, Vec<Message>),
    Ready(Ready),
}

pub(super) fn run(paths: &Paths, args: &Args) -> anyhow::Result<ExitCode> {
    if paths.portable_root().is_some() {
        return Err(MigrateError::Portable.into());
    }
    let result = if args.all {
        all(paths, args)
    } else if let Some(name) = &args.name {
        if epic::is_epic(paths, name) {
            epic::one(paths, args, name)
        } else {
            one(paths, args, name)
        }
    } else {
        Ok(usage_error(tr!("update-name-a-game")))
    };
    match result {
        Err(error) => match stopped(&error) {
            Some(Stop::Interrupted(name)) => {
                eprintln!("{}", tr!("update-interrupted"));
                eprintln!("{}", tr!("update-finish-update", name = name.as_str()));
                Ok(cancel::exit_code())
            }
            Some(Stop::InstallInterrupted(name)) => {
                eprintln!("{}", tr!("update-install-interrupted"));
                eprintln!("{}", tr!("update-finish-install", name = name.as_str()));
                Ok(cancel::exit_code())
            }
            Some(Stop::Canceled) => {
                eprintln!("{}", tr!("update-canceled"));
                Ok(cancel::exit_code())
            }
            Some(Stop::Epic) => {
                if let Some(interrupted) = error.downcast_ref::<epic::Interrupted>() {
                    interrupted.say();
                }
                Ok(cancel::exit_code())
            }
            None => Err(error),
        },
        other => other,
    }
}

enum Stop {
    Canceled,
    Interrupted(String),
    InstallInterrupted(String),
    /// An Epic update or repair stopped after its mark, which says itself
    /// how to finish it.
    Epic,
}

/// Whether Ctrl+C or a refused question ended the command, and how far the
/// update had got.
fn stopped(error: &anyhow::Error) -> Option<Stop> {
    if let Some(Interrupted { name, install }) = error.downcast_ref() {
        return Some(if *install {
            Stop::InstallInterrupted(name.clone())
        } else {
            Stop::Interrupted(name.clone())
        });
    }
    if error.downcast_ref::<epic::Interrupted>().is_some() {
        return Some(Stop::Epic);
    }
    if epic::stopped(error) {
        return Some(Stop::Canceled);
    }
    let canceled = cancel::prompted(error)
        || matches!(
            error.downcast_ref::<UpdateError>(),
            Some(UpdateError::Canceled { .. })
        )
        || matches!(
            error.downcast_ref::<SetupError>(),
            Some(SetupError::Canceled { .. })
        )
        || matches!(
            error.downcast_ref::<FolderError>(),
            Some(FolderError::Canceled)
        )
        || cancel::core(error);
    canceled.then_some(Stop::Canceled)
}

/// Reads what updating `name` would do. Logged out, a game with a journal
/// and its packages still cached can finish; anything else needs the login.
fn plan(
    paths: &Paths,
    session: &mut Option<Session<'_>>,
    name: &str,
    args: &Args,
    wizard: bool,
    password: Option<&Secret>,
    cancellation: &Cancellation,
) -> anyhow::Result<Planned> {
    let logged_out = session.is_none();
    let planned = core_galaxy::plan_update(
        paths,
        session.as_mut(),
        name,
        Options {
            reinstall: args.reinstall,
            repair: args.repair,
            track: args.track.map(Into::into),
            // Finishing what the wizard question interrupted carries its
            // own branch and pin in its journal.
            choice: if wizard {
                core_galaxy::Choice::Keep
            } else {
                args.choice().0
            },
            password: password.cloned(),
            refresh: args.refresh,
            // A dry run caches nothing and records nothing.
            read_only: args.dry_run,
            wizard,
        },
        &cancellation.token,
    )
    .map_err(|error| {
        // The caller asks for the password and plans again.
        if needs_password(&error).is_some() {
            return error;
        }
        let canceled = stopped(&error).is_some();
        if logged_out
            && matches!(
                error.downcast_ref::<AccountError>(),
                Some(AccountError::LoggedOut)
            )
        {
            // Logging in comes first, and says so.
            let error = anyhow::anyhow!(logged_out_message());
            return with_finish_hint(paths, error, name, None, false);
        }
        let error = if matches!(
            error.downcast_ref::<SetupError>(),
            Some(SetupError::NoGraphicalSession)
        ) {
            // Core's own wording is an install's.
            anyhow::anyhow!(tr!("update-needs-desktop"))
        } else if args.repair
            && matches!(
                error.downcast_ref::<UpdateError>(),
                Some(UpdateError::NotGalaxy { .. })
            )
        {
            anyhow::anyhow!(tr!("update-repair-galaxy-only", name = name))
        } else if matches!(
            error.downcast_ref::<GalaxyError>(),
            Some(GalaxyError::NoBuild { .. })
        ) && !(args.reinstall && args.track.is_some())
        {
            // A Galaxy game GOG has no Galaxy build of is left to its
            // installers, as the check says.
            update::Reason::Galaxy {
                name: name.to_owned(),
                branch: None,
            }
            .note()
            .into()
        } else {
            error
        };
        with_finish_hint(paths, error, name, None, canceled)
    })?;
    Ok(match planned {
        PlannedUpdate::Installer(Plan::UpToDate { warnings, .. })
        | PlannedUpdate::Galaxy(core_galaxy::update::Planned::UpToDate { warnings, .. }) => {
            Planned::UpToDate(warnings)
        }
        PlannedUpdate::Installer(Plan::Update(pending)) => {
            Planned::Ready(Ready::Installer(pending))
        }
        PlannedUpdate::Galaxy(core_galaxy::update::Planned::Update(plan)) => {
            Planned::Ready(Ready::Galaxy(plan))
        }
        PlannedUpdate::Galaxy(core_galaxy::update::Planned::Follow(plan)) => {
            Planned::Ready(Ready::Follow(plan))
        }
        PlannedUpdate::Galaxy(core_galaxy::update::Planned::Pinned(pinned)) => {
            Planned::Pinned(pinned.message(), pinned.warnings)
        }
    })
}

fn one(paths: &Paths, args: &Args, name: &str) -> anyhow::Result<ExitCode> {
    let account = Account::new();
    let mut session = account.open(paths)?;
    // Read before anything else, so a script feeding it isn't left waiting.
    let mut password = if args.password_stdin {
        Some(password_from_stdin()?)
    } else {
        None
    };
    let planned = loop {
        match plan(
            paths,
            &mut session,
            name,
            args,
            false,
            password.as_ref(),
            &Cancellation::new()?,
        ) {
            // A followed private branch whose password isn't saved, or a
            // branch named that is one: ask once, then plan again.
            Err(error) if password.is_none() => match needs_password(&error) {
                Some(needed) => password = Some(ask_password(&needed, args.branch.is_some())?),
                None => return Err(error),
            },
            other => break other?,
        }
    };
    let ready = match planned {
        Planned::UpToDate(warnings) => {
            for warning in &warnings {
                warn_core(warning);
            }
            println!("{}", tr!("update-up-to-date"));
            return Ok(ExitCode::SUCCESS);
        }
        // Nothing to change, and the way to unpin.
        Planned::Pinned(message, warnings) => {
            for warning in &warnings {
                warn_core(warning);
            }
            println!("{}", language::message(&message).whole());
            return Ok(ExitCode::SUCCESS);
        }
        Planned::Ready(ready) => ready,
    };
    let asking = !args.yes && !args.dry_run;
    if asking && !prompt::interactive() {
        anyhow::bail!(tr!("update-needs-yes"));
    }
    print_review(paths, &ready);
    if args.dry_run {
        println!("{}", tr!("update-dry-run"));
        return Ok(ExitCode::SUCCESS);
    }
    if asking {
        confirm(&mut terminal()?, &ready)?;
    }
    let cancellation = Cancellation::new()?;
    let (ready, updated) = match apply_raw(paths, &mut session, &ready, &cancellation) {
        Ok(updated) => (ready, updated),
        Err(error) => {
            let Some(label) = offers_wizard(&error).filter(|_| asking) else {
                return Err(stopped_as(paths, error, &ready));
            };
            if !ask_wizard(&mut terminal()?, &label)? {
                return Err(stopped_as(paths, error, &ready));
            }
            drop(cancellation);
            // The first attempt dropped its journal, or kept it to finish,
            // so the update is planned again before it runs as a wizard.
            let cancellation = Cancellation::new()?;
            let again = match plan(
                paths,
                &mut session,
                name,
                args,
                true,
                password.as_ref(),
                &cancellation,
            )? {
                Planned::Ready(ready) => ready,
                Planned::UpToDate(_) | Planned::Pinned(..) => {
                    println!("{}", tr!("update-up-to-date"));
                    return Ok(ExitCode::SUCCESS);
                }
            };
            let updated = apply(paths, &mut session, &again, &cancellation)?;
            (again, updated)
        }
    };
    report(paths, &ready, &updated);
    Ok(ExitCode::SUCCESS)
}

fn all(paths: &Paths, args: &Args) -> anyhow::Result<ExitCode> {
    let asking = !args.yes && !args.dry_run;
    let epic_games = epic::has_games(paths)?;
    let account = Account::new();
    let mut session = account.open(paths)?;
    // Logged out of GOG, its games fail and Epic's still update.
    let mut gog_logged_out = Vec::new();
    let batch = match session.as_mut() {
        Some(session) => update::check_all_with(
            session,
            Check {
                refresh: args.refresh,
                read_only: args.dry_run,
            },
        )?,
        None if epic_games => {
            for name in wineo_core::environment::names(paths)? {
                if let Ok(Some(_)) = update::recorded_gog_id(paths, &name) {
                    gog_logged_out.push((
                        Text::plain(name),
                        std::sync::Arc::new(|| logged_out_message().into()) as Later,
                    ));
                }
            }
            update::Batch::default()
        }
        None => anyhow::bail!(logged_out_message()),
    };

    // A game that couldn't even be checked is a failure like one that can't
    // be planned, unless it has a journal: finishing one needs no check, and
    // may not need GOG at all.
    let mut failures: Vec<(Text, Later)> = gog_logged_out;
    let mut journaled: Vec<(String, wineo_core::gog::folder::Journal)> = Vec::new();
    for error in &batch.errors {
        match error
            .environment
            .as_deref()
            .and_then(|name| update::journal_of(paths, name).map(|journal| (name, journal)))
        {
            Some((name, journal)) => journaled.push((name.to_owned(), journal)),
            None => failures.push((error.subject(), language::later(&error.message))),
        }
    }
    let mut names = Vec::new();
    let mut skipped = Vec::new();
    let graphical = wineo_core::launch::graphical_session();
    // Every game to finish or update: by name, whether its journal is a
    // Galaxy first install, with its id, and whether it runs in a prefix.
    let mut wanted: Vec<(String, Option<u64>, bool)> = Vec::new();
    for status in &batch.statuses {
        // A game with a journal is finished whatever GOG offers now.
        let finishes = status.unfinished;
        if status.galaxy_install {
            wanted.push((status.environment.clone(), Some(status.gog_id), true));
        } else if status.applicable || finishes {
            wanted.push((
                status.environment.clone(),
                None,
                status.platform == Platform::Windows,
            ));
        } else if let Some(reason @ update::Reason::Password(_)) = &status.reason {
            // Unlike a game that can't be compared for good, this one has a
            // way forward, so it counts as a failure the rest don't wait on.
            failures.push((
                Text::plain(status.environment.as_str()),
                language::later(&reason.note()),
            ));
        } else if let Some(reason) = &status.reason {
            skipped.push(language::message(&reason.note()).within(|reason| {
                tr!(
                    "update-skipped",
                    name = status.environment.as_str(),
                    reason = reason
                )
            }));
        }
    }
    for (name, journal) in journaled {
        let install = journal.kind == JournalKind::Install && journal.target.track == Track::Galaxy;
        wanted.push((
            name,
            install.then_some(journal.target.gog_id),
            journal.target.platform == Platform::Windows,
        ));
    }
    for (name, galaxy_install, windows) in wanted {
        if let Some(id) = galaxy_install {
            // A Galaxy install that didn't finish is finished by installing
            // it again, which the update has no way to do.
            skipped.push(tr!(
                "update-skipped",
                name = name.as_str(),
                reason = tr!("update-finish-galaxy-install", id = id.to_string())
            ));
        } else if windows && !graphical {
            skipped.push(tr!(
                "update-skipped",
                name = name.as_str(),
                reason = tr!("update-needs-desktop")
            ));
        } else {
            names.push(name);
        }
    }

    let planning = Cancellation::new()?;
    let mut ready: Vec<Ready> = Vec::new();
    for name in &names {
        if planning.token.is_canceled() {
            return Err(Canceled.into());
        }
        match plan(paths, &mut session, name, args, false, None, &planning) {
            Ok(Planned::Ready(item)) => ready.push(item),
            Ok(Planned::UpToDate(_) | Planned::Pinned(..)) => {}
            Err(error) if stopped(&error).is_some() => return Err(error),
            Err(error) => failures.push((Text::plain(name.as_str()), language::below(&error))),
        }
    }
    drop(planning);
    let epic = epic::plan_all(paths, args)?;
    failures.extend(epic.failures.iter().map(|(name, reason)| {
        let reason = reason.clone();
        let reason: Later = std::sync::Arc::new(move || reason.clone());
        (Text::plain(name.as_str()), reason)
    }));

    // Only something to confirm needs a terminal, so a library with nothing
    // to update is fine without one.
    if asking && !(ready.is_empty() && epic.ready.is_empty()) && !prompt::interactive() {
        anyhow::bail!(tr!("update-needs-yes"));
    }
    for line in skipped.iter().chain(&epic.skipped) {
        println!("{line}");
    }
    for warning in &epic.warnings {
        warn_core(warning);
    }
    // A game being updated says its warnings in its review.
    for status in &batch.statuses {
        if !ready
            .iter()
            .any(|item| item.environment() == status.environment)
        {
            for warning in &status.warnings {
                warn(language::message(warning).inside(|warning| {
                    tr!(
                        "update-game-warning",
                        name = status.environment.as_str(),
                        warning = warning
                    )
                }));
            }
        }
    }
    for item in &ready {
        print_review(paths, item);
    }
    for plan in &epic.ready {
        epic::print_review(paths, plan);
    }
    let total = ready.len() + epic.ready.len();
    if total == 0 && failures.is_empty() {
        println!("{}", tr!("build-update-nothing"));
        return Ok(ExitCode::SUCCESS);
    }
    if args.dry_run {
        for (name, reason) in &failures {
            let line = language::as_one(|| {
                reason().within(|reason| {
                    tr!(
                        "update-would-fail",
                        name = language::text(name),
                        reason = reason
                    )
                })
            });
            eprintln!("{}", line.whole());
        }
        println!("{}", tr!("update-dry-run"));
        return Ok(failure_code(&failures));
    }
    if total > 0 && asking {
        match terminal()?.confirm(&tr!("update-many", count = total), true)? {
            Reply::Value(true) => {}
            _ => return Err(Canceled.into()),
        }
    }

    let cancellation = Cancellation::new()?;
    let mut done = 0;
    let mut stop = None;
    for item in &ready {
        if cancellation.token.is_canceled() {
            stop = Some(anyhow::Error::from(Canceled));
            break;
        }
        println!("{}", tr!("update-updating", name = item.environment()));
        match apply(paths, &mut session, item, &cancellation) {
            Ok(updated) => {
                done += 1;
                report(paths, item, &updated);
            }
            Err(error) if stopped(&error).is_some() => {
                stop = Some(error);
                break;
            }
            Err(error) => failures.push((Text::plain(item.environment()), language::below(&error))),
        }
    }
    for plan in &epic.ready {
        if stop.is_some() {
            break;
        }
        if cancellation.token.is_canceled() {
            stop = Some(anyhow::Error::from(Canceled));
            break;
        }
        println!("{}", tr!("update-updating", name = plan.environment()));
        match epic.apply(paths, plan) {
            Ok(updated) => {
                done += 1;
                epic::report(paths, plan, &updated);
            }
            Err(error) if stopped(&error).is_some() => {
                stop = Some(error);
                break;
            }
            Err(error) => failures.push((Text::plain(plan.environment()), language::below(&error))),
        }
    }
    for (name, reason) in &failures {
        let line = language::as_one(|| {
            reason().within(|reason| {
                tr!(
                    "update-failed",
                    name = language::text(name),
                    reason = reason
                )
            })
        });
        eprintln!("{}", line.whole());
    }
    if total > 0 {
        println!(
            "{}",
            tr!("update-updated-summary", done = done, total = total)
        );
    }
    if let Some(error) = stop {
        return Err(error);
    }
    if !failures.is_empty() {
        println!("{}", failed_summary(&failures));
    }
    Ok(failure_code(&failures))
}

fn failure_code(failures: &[(Text, Later)]) -> ExitCode {
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn confirm(prompt: &mut Ask, ready: &Ready) -> anyhow::Result<()> {
    let question = match (ready.kind(), ready.is_recovery()) {
        _ if matches!(ready, Ready::Follow(_)) => tr!("update-change-it"),
        (_, true) => tr!("update-finish-it"),
        (JournalKind::Reinstall, false) => tr!("update-reinstall-it"),
        (JournalKind::Repair, false) => tr!("update-repair-it"),
        _ => tr!("update-it"),
    };
    prompt.confirm_hint(false)?;
    match prompt.confirm(&question, true)? {
        Reply::Value(true) => Ok(()),
        _ => Err(Canceled.into()),
    }
}

fn review_lines(paths: &Paths, ready: &Ready) -> Vec<String> {
    let pending = match ready {
        Ready::Installer(pending) => pending,
        Ready::Galaxy(plan) => return galaxy::update_review(paths, plan),
        Ready::Follow(plan) => return galaxy::follow_review(paths, plan),
    };
    let mut rows: Vec<(String, String)> = pending
        .review_rows(|path| style::path(paths, path))
        .into_iter()
        .map(|(label, value)| {
            let label = match label {
                ReviewLabel::Folder => tr!("update-review-folder"),
                ReviewLabel::Product(label) => language::text(&label),
                ReviewLabel::Owner => tr!("update-review-owner"),
                ReviewLabel::Download => tr!("update-review-download"),
                ReviewLabel::Unpacked => tr!("update-review-unpacked"),
            };
            (label, language::text(&value))
        })
        .collect();
    // A game moving off Galaxy says so, right after the folder.
    if let Some(from) = pending.moves_from() {
        rows.insert(
            1,
            (
                tr!("update-review-track"),
                tr!(
                    "update-review-track-move",
                    from = track_word(from),
                    to = track_word(pending.target().track)
                ),
            ),
        );
    }
    let mut lines = vec![language::text(&pending.heading())];
    lines.extend(table::aligned_rows(rows));
    lines
}

fn track_word(track: Track) -> String {
    match track {
        Track::Galaxy => tr!("update-track-galaxy"),
        Track::Installer => tr!("update-track-installer"),
    }
}

fn print_review(paths: &Paths, ready: &Ready) {
    for line in review_lines(paths, ready) {
        println!("{line}");
    }
    for warning in ready.warnings() {
        warn_core(warning);
    }
}

/// Runs the update, telling Ctrl+C after the first change apart from the
/// rest, since that one leaves something to finish.
fn apply(
    paths: &Paths,
    session: &mut Option<Session<'_>>,
    ready: &Ready,
    cancellation: &Cancellation,
) -> anyhow::Result<Updated> {
    apply_raw(paths, session, ready, cancellation).map_err(|error| stopped_as(paths, error, ready))
}

/// `setup_stopped`, naming an interrupted install as one, and saying how to
/// finish whatever else stopped it after the journal was written.
fn stopped_as(paths: &Paths, error: anyhow::Error, ready: &Ready) -> anyhow::Error {
    let mut error = setup_stopped(error, ready.environment(), ready.is_recovery());
    if ready.kind() == JournalKind::Install
        && let Some(interrupted) = error.downcast_mut::<Interrupted>()
    {
        interrupted.install = true;
    }
    let canceled = stopped(&error).is_some();
    with_finish_hint(paths, error, ready.environment(), None, canceled)
}

/// The update with core's own errors, so a Windows installer that never
/// started can still be told apart.
fn apply_raw(
    paths: &Paths,
    session: &mut Option<Session<'_>>,
    ready: &Ready,
    cancellation: &Cancellation,
) -> anyhow::Result<Updated> {
    match ready {
        Ready::Installer(pending) => {
            let mut progress = Reporter::new(pending.product_labels());
            update::apply(
                paths,
                session.as_mut(),
                pending,
                &cancellation.token,
                |step| {
                    progress.show(&step);
                    #[cfg(debug_assertions)]
                    crate::commands::gog_support::pause_for_test(
                        pending.environment(),
                        &step,
                        &cancellation.token,
                    );
                },
            )
        }
        Ready::Follow(plan) => core_galaxy::switch::apply(paths, plan, &cancellation.token),
        Ready::Galaxy(plan) => {
            let session = session
                .as_mut()
                .ok_or_else(|| anyhow::anyhow!(logged_out_message()))?;
            let mut progress = galaxy::Reporter::new(std::time::Duration::from_secs(1));
            core_galaxy::update::apply_with_events(
                paths,
                session,
                plan,
                &cancellation.token,
                |step| {
                    if let Some(line) = progress.line(&step) {
                        eprintln!("{}", language::text(&line));
                    }
                    #[cfg(debug_assertions)]
                    galaxy::pause_for_test(plan.environment(), &step, &cancellation.token);
                },
                |event| {
                    if let Event::Watched(watched) = event
                        && let Some(line) = watched_message(watched)
                    {
                        eprintln!("{line}");
                    }
                },
            )
        }
    }
}

/// Says how an update stopped when it had started changing the folder, and
/// how a Windows installer that stopped on its own left things. An
/// installer that never started on a first attempt changed nothing, since
/// the update drops its journal then; finishing one keeps it. A Galaxy
/// setup step that failed leaves the journal for `wineo update` to finish.
fn setup_stopped(error: anyhow::Error, name: &str, recovery: bool) -> anyhow::Error {
    let interrupted = || {
        Interrupted {
            name: name.to_owned(),
            install: false,
        }
        .into()
    };
    if let Some(UpdateError::Canceled { journal: true }) = error.downcast_ref() {
        return interrupted();
    }
    if let Some(GalaxyError::Setup {
        title,
        label,
        detail,
    }) = error.downcast_ref()
    {
        let (title, label, detail) = (title.clone(), label.clone(), detail.clone());
        let name = name.to_owned();
        return language::told(move || {
            tr!(
                "update-setup-stopped",
                title = title.as_str(),
                label = language::text(&label),
                detail = language::message(&detail).whole(),
                name = name.as_str()
            )
        });
    }
    match error.downcast_ref::<SetupError>() {
        Some(SetupError::NoGraphicalSession) => anyhow::anyhow!(tr!("update-needs-desktop")),
        Some(SetupError::Canceled { .. }) if recovery => interrupted(),
        Some(SetupError::NotStarted { label, code, .. }) => {
            let (label, code, name) = (label.clone(), code.to_string(), name.to_owned());
            language::told(move || {
                if recovery {
                    tr!(
                        "update-installer-not-started-finish",
                        label = language::text(&label),
                        code = code.as_str(),
                        name = name.as_str()
                    )
                } else {
                    tr!(
                        "update-installer-not-started",
                        label = language::text(&label),
                        code = code.as_str()
                    )
                }
            })
        }
        _ => error,
    }
}

/// The closing line naming each game that failed.
fn failed_summary(failures: &[(Text, Later)]) -> String {
    tr!(
        "update-failed-summary",
        count = failures.len(),
        names = language::list(
            &failures
                .iter()
                .map(|(name, _)| language::text(name))
                .collect::<Vec<_>>()
        )
    )
}

/// Says what an update changed, and the files of yours it touched.
fn report(paths: &Paths, ready: &Ready, updated: &Updated) {
    println!(
        "{}",
        tr!(
            "update-finished",
            finished = language::text(&ready.finished())
        )
    );
    let rows = match ready {
        Ready::Installer(pending) => galaxy::worded(pending.changes(updated)),
        Ready::Galaxy(plan) => galaxy::changes(plan, updated),
        Ready::Follow(_) => Vec::new(),
    };
    for line in table::aligned_rows(rows) {
        println!("{line}");
    }
    if updated.claimed {
        println!(
            "{}",
            tr!(
                "update-now-owns",
                name = updated.environment.as_str(),
                path = style::path(paths, &updated.folder)
            )
        );
    }
    match ready {
        Ready::Galaxy(plan) => {
            for line in galaxy::saved_lines(plan, &updated.saved) {
                println!("{line}");
            }
        }
        Ready::Follow(_) => {}
        Ready::Installer(_) => {
            if !updated.saved.is_empty() {
                println!("{}", tr!("update-moved-aside"));
                for saved in &updated.saved {
                    println!(
                        "{}",
                        tr!(
                            "update-moved-aside-file",
                            path = saved.path.as_str(),
                            saved = saved.saved_as.as_str()
                        )
                    );
                }
            }
        }
    }
    if !updated.kept.is_empty() {
        println!("{}", tr!("update-kept-changed"));
        for path in &updated.kept {
            println!("  {path}");
        }
    }
    if !updated.overwritten.is_empty() {
        println!("{}", tr!("update-overwrote"));
        for path in &updated.overwritten {
            println!("  {path}");
        }
    }
    for line in galaxy::restart_lines(&updated.needs_restart) {
        println!("{line}");
    }
    // The plan's warnings came first, and the review already showed them.
    for warning in updated.warnings.iter().skip(ready.warnings().len()) {
        warn_core(warning);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn not_started() -> anyhow::Error {
        SetupError::NotStarted {
            product: 1,
            label: Text::plain("Disco"),
            code: 3,
            wizard: true,
        }
        .into()
    }

    fn canceled() -> anyhow::Error {
        SetupError::Canceled {
            product: 1,
            label: Text::plain("Disco"),
        }
        .into()
    }

    #[test]
    fn an_installer_that_never_started_is_one_line() {
        assert_eq!(
            setup_stopped(not_started(), "disco", false).to_string(),
            "Disco's installer never started (exit code 3), so nothing changed."
        );
        assert_eq!(
            setup_stopped(not_started(), "disco", true).to_string(),
            "Disco's installer never started (exit code 3). Finish the update with: wineo update disco"
        );
    }

    #[test]
    fn a_missing_session_is_worded_as_an_update() {
        assert_eq!(
            setup_stopped(SetupError::NoGraphicalSession.into(), "disco", false).to_string(),
            NEEDS_DESKTOP
        );
    }

    #[test]
    fn an_installer_canceled_is_a_cancel_or_an_interruption() {
        assert!(matches!(
            stopped(&setup_stopped(canceled(), "disco", false)),
            Some(Stop::Canceled)
        ));
        assert!(matches!(
            stopped(&setup_stopped(canceled(), "disco", true)),
            Some(Stop::Interrupted(name)) if name == "disco"
        ));
    }

    #[test]
    fn the_failed_games_are_named_in_one_language() {
        // A subject of core's that the test language has no words for.
        let subject = wineo_core::text::listed(&["Disco".to_owned(), "Elysium".to_owned()]);
        let reason: Later = std::sync::Arc::new(|| "x".into());
        let failures = [(subject, reason)];
        crate::language::testing_tests::assert_all_english(|| failed_summary(&failures));
    }
}
