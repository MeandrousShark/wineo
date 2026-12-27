//! `wineo import epic --game` and `--forget`: a review from what Legendary
//! says about the game, progress while it downloads the game and each DLC,
//! and Epic's art after, like a GOG install.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use wineo_core::config::GlobalConfig;
use wineo_core::download::Lazy;
use wineo_core::epic;
use wineo_core::epic::install::{self, Event, Existing, InstallError, Installed, Plan, Request};
use wineo_core::epic::legendary::Legendary;
use wineo_core::epic::owned;
use wineo_core::paths::Paths;
use wineo_core::steamgriddb;
use wineo_core::text::listed;

use super::setup::{self, Found};
use super::{Args, host_only};
use crate::cancel;
use crate::commands::art::KeyCheck;
use crate::commands::gog_support::{usage_error, warn, warn_core};
use crate::commands::table;
use crate::commands::transfer::Cancellation;
use crate::language::{self, tr};
use crate::picker;
use crate::prompt::{self, Reply, terminal};
use crate::style;

pub(super) fn one(paths: &Paths, args: &Args, app: &str) -> anyhow::Result<ExitCode> {
    host_only(paths)?;
    if wineo_core::config::validate_epic_id(app).is_err() {
        return Ok(usage_error(tr!("epic-bad-id", id = format!("{app:?}"))));
    }
    // Whether wineo already has it is known without Epic or a question.
    let existing = install::existing(paths, app)?;
    if let Existing::Installed { name, folder } = &existing {
        println!(
            "{}",
            tr!(
                "gog-install-already-owns",
                name = name.as_str(),
                path = style::path(paths, folder)
            )
        );
        if args.dry_run {
            println!("{}", tr!("gog-install-dry-run"));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let asking = !args.yes && !args.dry_run;
    if asking && !prompt::interactive() {
        anyhow::bail!(tr!("gog-install-needs-yes"));
    }
    let global = GlobalConfig::load(paths)?;
    let Some(legendary) = setup::obtain(paths, &global, args)? else {
        return Ok(ExitCode::SUCCESS);
    };
    let owned = {
        let cancellation = Cancellation::new()?;
        let owned = owned::load(&legendary, false, &cancellation.token);
        cancellation.result(owned.map_err(anyhow::Error::from))?
    };
    if let Some(warning) = &owned.warning {
        warn_core(warning);
    }
    let Some(game) = owned.games.iter().find(|game| game.app_name == app) else {
        return Err(InstallError::NotOwned {
            app: app.to_owned(),
        }
        .into());
    };
    // An unfinished install carries on as it began.
    if let Existing::Unfinished { owner: Some(_), .. } = &existing {
        let ignored: Vec<&str> = [
            (args.runner.is_some(), "--runner"),
            (args.arch.is_some(), "--arch"),
        ]
        .into_iter()
        .filter_map(|(given, flag)| given.then_some(flag))
        .collect();
        if !ignored.is_empty() {
            return Ok(usage_error(tr!(
                "gog-install-resume-flags",
                title = game.title.as_str(),
                flags = ignored.join(&format!(" {} ", tr!("join-and")))
            )));
        }
    }
    let request = Request {
        app_name: app.to_owned(),
        dir: args
            .dir
            .as_deref()
            .map(|dir| paths.absolute(&picker::clean_path(dir)))
            .transpose()?,
        runner: args.runner.clone(),
        arch: args.arch,
        // New environments get desktop entries, as a GOG install's do.
        desktop: true,
    };
    let plan = {
        let cancellation = Cancellation::new()?;
        let planned = install::plan(&legendary, &request, game, &existing, &cancellation.token);
        match planned {
            Err(error) if install::is_cancel(&error) || cancellation.token.is_canceled() => {
                return Ok(canceled(paths, app));
            }
            other => other?,
        }
    };
    print_review(paths, &plan);
    if args.dry_run {
        println!("{}", tr!("gog-install-dry-run"));
        return Ok(ExitCode::SUCCESS);
    }
    if asking && !confirm(&plan)? {
        eprintln!("{}", tr!("gog-install-canceled"));
        return Ok(cancel::exit_code());
    }
    match apply(paths, &legendary, &plan) {
        Ok(installed) => {
            report(paths, &global, &plan, &installed);
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if install::is_cancel(&error) => Ok(canceled(paths, app)),
        // The mark there is the other install's, which is still going.
        Err(error) if matches!(error.downcast_ref(), Some(InstallError::Running { .. })) => {
            Err(error)
        }
        Err(error) if install::left_unfinished(paths, app) => {
            eprintln!(
                "{}",
                style::error_stderr(
                    language::error(&error).within(|message| tr!("error-line", message = message))
                )
            );
            say_finish(app);
            Ok(ExitCode::FAILURE)
        }
        Err(error) => Err(error),
    }
}

/// Says how a cancel left things, and exits with the cancel's code.
fn canceled(paths: &Paths, app: &str) -> ExitCode {
    if install::left_unfinished(paths, app) {
        eprintln!("{}", tr!("update-install-interrupted"));
        say_finish(app);
    } else {
        eprintln!("{}", tr!("gog-install-canceled"));
    }
    cancel::exit_code()
}

fn say_finish(app: &str) {
    eprintln!("{}", tr!("epic-finish-install", app = app));
}

fn confirm(plan: &Plan) -> anyhow::Result<bool> {
    let mut prompt = terminal()?;
    let question = if plan.resumes() {
        tr!("epic-install-finish-it")
    } else {
        tr!("epic-install-it")
    };
    prompt.confirm_hint(false)?;
    Ok(matches!(
        prompt.confirm(&question, true)?,
        Reply::Value(true)
    ))
}

fn size(bytes: Option<u64>, dlc: usize) -> String {
    let size = bytes.map_or_else(|| tr!("update-version-unknown"), style::size);
    match dlc {
        0 => size,
        count => tr!("epic-size-plus-dlc", size = size, count = count),
    }
}

fn review_lines(paths: &Paths, plan: &Plan) -> Vec<String> {
    let kind = if plan.creation().is_some() {
        tr!("gog-install-new-windows")
    } else {
        String::new()
    };
    let mut rows = vec![
        (
            tr!("gog-review-environment"),
            format!("{}{kind}", plan.environment()),
        ),
        (
            tr!("update-review-folder"),
            style::path(paths, plan.folder()),
        ),
    ];
    if let Some(creation) = plan.creation() {
        rows.push((
            tr!("gog-review-runner"),
            creation.runner().name().to_owned(),
        ));
        rows.push((tr!("gog-review-arch"), creation.resolved_arch().to_string()));
        let downloads: Vec<String> = creation
            .downloads()
            .into_iter()
            .map(str::to_owned)
            .collect();
        if !downloads.is_empty() {
            rows.push((
                tr!("gog-review-downloads"),
                language::text(&listed(&downloads)),
            ));
        }
        if creation.gamemode_off() {
            rows.push((tr!("gog-review-gamemode"), tr!("gog-review-gamemode-off")));
        }
    }
    rows.push((
        tr!("update-review-version"),
        plan.version()
            .map_or_else(|| tr!("update-version-unknown"), str::to_owned),
    ));
    // One DLC per line; the rest sit under the first one's value.
    for (index, dlc) in plan.dlc().iter().enumerate() {
        let label = if index == 0 {
            tr!("update-review-dlc")
        } else {
            String::new()
        };
        rows.push((label, dlc.title.clone()));
    }
    // Legendary can't say a DLC's size ahead.
    rows.push((
        tr!("update-review-download"),
        size(plan.download_size(), plan.dlc().len()),
    ));
    rows.push((
        tr!("gog-review-installed"),
        size(plan.install_size(), plan.dlc().len()),
    ));
    let (title, id) = (plan.title(), plan.app_name());
    let heading = if plan.resumes() {
        tr!("gog-install-finish-heading", title = title, id = id)
    } else {
        tr!("gog-install-heading", title = title, id = id)
    };
    let mut lines = vec![heading];
    lines.extend(table::aligned_rows(rows));
    lines
}

fn print_review(paths: &Paths, plan: &Plan) {
    for line in review_lines(paths, plan) {
        println!("{line}");
    }
    for warning in plan.warnings() {
        warn_core(warning);
    }
}

/// How long a download may go without progress before it is said. A debug
/// build reads `WINEO_TEST_EPIC_STALL_SECONDS`, so tests needn't wait five
/// minutes; release builds never look.
pub(crate) fn stall() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(seconds) = std::env::var("WINEO_TEST_EPIC_STALL_SECONDS")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
    {
        return Duration::from_secs(seconds);
    }
    install::STALL
}

fn apply(paths: &Paths, legendary: &Legendary, plan: &Plan) -> anyhow::Result<Installed> {
    let cancellation = Cancellation::new()?;
    let name = plan.environment().to_owned();
    let mut progress = Progress::default();
    let applied = install::apply(
        legendary,
        plan,
        stall(),
        &cancellation.token,
        |event| match event {
            Event::Create(event) => {
                crate::commands::import_gog::install::created(paths, &name, event)
            }
            event => progress.show(&event),
        },
    );
    if cancellation.token.is_canceled() && applied.is_err() {
        return Err(InstallError::Canceled {
            marked: install::left_unfinished(paths, plan.app_name()),
        }
        .into());
    }
    applied
}

/// Prints a line as each run starts, then its percentage about once a
/// second.
pub(crate) struct Progress {
    /// Whether each line starts with `Repairing` instead of `Downloading`.
    repair: bool,
    last: Option<Instant>,
    /// The whole percentage last said, for the run it was said for.
    said: Option<(usize, u64)>,
}

impl Default for Progress {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Progress {
    pub(crate) fn new(repair: bool) -> Self {
        Self {
            repair,
            last: None,
            said: None,
        }
    }

    fn label(&self, index: usize, total: usize) -> String {
        if total == 1 {
            if self.repair {
                tr!("epic-repairing")
            } else {
                tr!("epic-downloading")
            }
        } else if self.repair {
            tr!("epic-repairing-of", index = index, total = total)
        } else {
            tr!("epic-downloading-of", index = index, total = total)
        }
    }

    pub(crate) fn show(&mut self, event: &Event) {
        match *event {
            Event::Started {
                index,
                total,
                ref title,
            } => {
                eprintln!("{}: {title}", self.label(index, total));
                self.last = None;
            }
            Event::Progress {
                index,
                total,
                percent,
            } => {
                let whole = percent.floor() as u64;
                let due = self
                    .last
                    .is_none_or(|last| last.elapsed() >= Duration::from_secs(1));
                if self.said == Some((index, whole)) || !(due || whole == 100) {
                    return;
                }
                self.said = Some((index, whole));
                self.last = Some(Instant::now());
                eprintln!("{}: {whole}%", self.label(index, total));
            }
            Event::Stalled { minutes, .. } => warn(tr!("epic-stalled", minutes = minutes)),
            // The run's first line already says it is downloading, and
            // Legendary prints several lines a second that aren't progress.
            Event::Working { .. } | Event::DlcFailed { .. } | Event::Create(_) => {}
        }
    }
}

/// Says what the install did, then adds Epic's art and the desktop entries.
fn report(paths: &Paths, global: &GlobalConfig, plan: &Plan, installed: &Installed) {
    for warning in &installed.warnings {
        warn_core(warning);
    }
    let name = installed.environment.as_str();
    art(paths, global, plan, name);
    if let Err(error) = crate::commands::art::apply_desktop(paths, name) {
        warn(language::error(&error).within(|error| tr!("update-desktop-failed", error = error)));
    }
    if installed.resumed {
        println!("{}", tr!("gog-install-finished", name = name));
    } else {
        println!(
            "{}",
            tr!(
                "gog-install-installed",
                title = installed.title.as_str(),
                name = name
            )
        );
    }
}

/// Epic's art, when the owned list has addresses for it, and SteamGridDB's
/// for what Epic has none of, with a key. The install has already
/// succeeded, so a failure here is a warning.
fn art(paths: &Paths, global: &GlobalConfig, plan: &Plan, name: &str) {
    let kinds = global.art.fetch.kinds();
    if kinds.is_empty() {
        return;
    }
    // The key is only for what Epic has no image for, so a keyring that
    // is locked or failing isn't asked about when Epic covers everything.
    let key = if epic::art::covers(plan.images(), &kinds) {
        None
    } else {
        match crate::commands::art::check_key(paths) {
            KeyCheck::Found(key) => Some(key.value),
            KeyCheck::Missing => None,
            failed @ KeyCheck::Failed(_) => {
                failed.print_skip();
                None
            }
        }
    };
    if plan.images().is_empty() && key.is_none() {
        return;
    }
    let https = Lazy::new();
    let transport = match https.https() {
        Ok(transport) => transport,
        Err(error) => {
            warn(language::error(&error).within(|error| tr!("epic-art-skipped", error = error)));
            return;
        }
    };
    let Ok(cancellation) = Cancellation::new() else {
        return;
    };
    let language = steamgriddb::language(|var| std::env::var_os(var));
    let request = epic::art::Request {
        name,
        app_name: plan.app_name(),
        images: plan.images(),
        kinds: &kinds,
        transport,
        title: plan.title(),
        steamgriddb_key: key.as_deref(),
        language: &language,
    };
    match epic::art::import(paths, &request, &cancellation.token) {
        Ok(report) => {
            for line in report.lines() {
                println!("{}", language::text(&line));
            }
            for note in &report.notes {
                warn_core(note);
            }
        }
        Err(error) => {
            warn(language::error(&error).within(|error| tr!("epic-art-skipped", error = error)))
        }
    }
}

/// `--forget`: drops wineo's and Legendary's records of a game no
/// environment owns. Never asks to download Legendary; without one, only a
/// game Legendary has no record of can be forgotten.
pub(super) fn forget(paths: &Paths, app: &str) -> anyhow::Result<ExitCode> {
    host_only(paths)?;
    if wineo_core::config::validate_epic_id(app).is_err() {
        return Ok(usage_error(tr!("epic-bad-id", id = format!("{app:?}"))));
    }
    let global = GlobalConfig::load(paths)?;
    let legendary = match setup::find(paths, &global)? {
        Found::Usable(legendary) => Some(legendary),
        Found::Unusable { .. } => None,
    };
    let cancellation = Cancellation::new()?;
    let forgotten = install::forget(paths, legendary.as_deref(), app, &cancellation.token);
    let forgotten = cancellation.result(forgotten)?;
    println!(
        "{}",
        tr!(
            "epic-forgot",
            app = app,
            path = style::path(paths, &forgotten.folder)
        )
    );
    Ok(ExitCode::SUCCESS)
}
