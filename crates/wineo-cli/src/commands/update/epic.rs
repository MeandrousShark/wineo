//! `wineo update` for Epic games: their rows in `--check`, updating and
//! repairing one game, and their part of `--all`. Legendary does the work;
//! wineo checks what it did, as an install does.

use std::process::ExitCode;
use wineo_core::text::Message;
use wineo_core::text::Worded;

use serde_json::{Value, json};
use wineo_core::config::GlobalConfig;
use wineo_core::epic::game::Work;
use wineo_core::epic::legendary::Legendary;
use wineo_core::epic::owned::Owned;
use wineo_core::epic::update::{
    self as core_update, Batch, CheckError, DlcState, Plan, Planned, Status, Updated,
};
use wineo_core::paths::Paths;

use super::Args;
use crate::commands::gog_support::{update_label, warn, warn_core};
use crate::commands::hinted;
use crate::commands::import_epic::install::{Progress, stall};
use crate::commands::import_epic::setup::{self, Found};
use crate::commands::import_epic::{self, list};
use crate::commands::table;
use crate::commands::transfer::Cancellation;
use crate::language::{self, tr};
use crate::prompt::{self, Canceled, Reply, terminal};
use crate::style;

/// The GOG-only flag given, in the order they're named, for refusing it on
/// an Epic game.
pub(super) fn gog_flag(args: &Args) -> Option<&'static str> {
    [
        (args.reinstall, "--reinstall"),
        (args.track.is_some(), "--track"),
        (args.branch.is_some(), "--branch"),
        (args.default_branch, "--default-branch"),
        (args.build.is_some(), "--build"),
        (args.latest, "--latest"),
        (args.builds, "--builds"),
        (args.password_stdin, "--password-stdin"),
    ]
    .into_iter()
    .find_map(|(given, flag)| given.then_some(flag))
}

/// Whether `name` is an Epic game's environment, as far as its config says.
pub(super) fn is_epic(paths: &Paths, name: &str) -> bool {
    paths.portable_root().is_none()
        && (wineo_core::epic::game::epic_id_of(paths, name).is_some()
            || wineo_core::epic::game::names_epic_id(paths, name))
}

/// Whether any environment owns an Epic game, so `update` checks Epic too.
pub(super) fn has_games(paths: &Paths) -> anyhow::Result<bool> {
    Ok(!core_update::environments(paths)?.is_empty())
}

/// The owned list to check against, never asking to download Legendary:
/// Legendary's, else the saved one with a warning, else why there is none.
/// The warnings are the second part.
pub(super) fn offered(
    paths: &Paths,
    refresh: bool,
) -> anyhow::Result<(Result<Owned, Message>, list::Warnings)> {
    let global = GlobalConfig::load(paths)?;
    let mut warnings = Vec::new();
    let found = match setup::find(paths, &global) {
        Ok(found) => found,
        Err(error) if stopped(&error) => return Err(error),
        Err(error) => return Ok((Err(Message::of(&error)), warnings)),
    };
    let owned = match found {
        Found::Usable(legendary) => match list::load(&legendary, refresh) {
            Ok(owned) => Ok(owned),
            Err(error) if stopped(&error) => return Err(error),
            Err(error) => Err(Message::of(&error)),
        },
        Found::Unusable { missing } => match wineo_core::epic::owned::cached(paths) {
            Some(owned) => {
                warnings.push(list::saved_list_warning(missing.as_ref()));
                Ok(owned)
            }
            None => Err(Message::top_error(&list::not_listed(missing.as_ref()))),
        },
    };
    if let Ok(owned) = &owned {
        warnings.extend(
            owned
                .warning
                .iter()
                .map(|warning| (warning.to_string(), language::message(warning))),
        );
    }
    Ok((owned, warnings))
}

/// Every Epic game's status against `offered`.
pub(super) fn check_all(paths: &Paths, offered: &Result<Owned, Message>) -> anyhow::Result<Batch> {
    core_update::check_all(paths, offered.as_ref())
}

/// `wineo update --check NAME` for an Epic game. A failure is the error.
pub(super) fn check_one(paths: &Paths, args: &Args, name: &str) -> anyhow::Result<ExitCode> {
    let (offered, warnings) = offered(paths, args.refresh)?;
    let status = core_update::check(paths, name, offered.as_ref())?;
    for (_, shown) in &warnings {
        warn(shown.clone());
    }
    if args.json {
        let warnings: Vec<&String> = warnings.iter().map(|(json, _)| json).collect();
        crate::commands::json::print(&json!({
            "environments": [status_json(&status)],
            "errors": [],
            "warnings": warnings,
        }))?;
    } else {
        let mut rows = vec![[
            tr!("update-column-name"),
            tr!("update-column-installed"),
            tr!("update-column-available"),
            tr!("update-column-state"),
        ]];
        rows.push(table_row(&status));
        for line in table::render_columns(&rows) {
            println!("{line}");
        }
        for note in notes(&status) {
            println!("{note}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// An Epic row of `update --check --json`: GOG's fields, with GOG's own
/// track, branch, and pin null.
pub(super) fn status_json(status: &Status) -> Value {
    json!({
        "name": status.environment,
        "id": status.app_name,
        "store": "epic",
        "track": Value::Null,
        "installed": status.installed,
        "available": status.available,
        "branch": Value::Null,
        "pinned": Value::Null,
        "update": status.state.as_str(),
        "applicable": status.applicable,
        "reason": status.reason,
        "unfinished": status.unfinished.is_some(),
        "dlc": status.dlc.iter().map(|dlc| json!({
            "id": dlc.app_name,
            "title": dlc.title,
            "state": dlc.state.as_str(),
        })).collect::<Vec<_>>(),
    })
}

pub(super) fn error_json(error: &CheckError) -> Value {
    json!({
        "name": error.environment,
        "id": error.id,
        "message": error.message,
    })
}

/// A table row, as GOG's: a version not known reads as `-`.
pub(super) fn table_row(status: &Status) -> [String; 4] {
    let shown = |version: &Option<String>| version.clone().unwrap_or_else(|| "-".to_owned());
    [
        status.environment.clone(),
        shown(&status.installed),
        shown(&status.available),
        update_label(status.state),
    ]
}

/// The lines under a game's row: why it can't be compared, what finishes
/// work left on it, and its DLC that aren't up to date.
pub(super) fn notes(status: &Status) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(reason) = &status.reason {
        notes.push(format!("  {}", language::message(reason).whole()));
    }
    if let (Some(work), Some(command)) = (status.unfinished, status.finish_command()) {
        notes.push(format!("  {}", finish_line(work, &command)));
    }
    for dlc in &status.dlc {
        let what = match dlc.state {
            DlcState::UpToDate | DlcState::Unknown => continue,
            DlcState::Available => format!(
                "{} -> {}",
                dlc.installed.as_deref().unwrap_or("?"),
                dlc.available.as_deref().unwrap_or("?")
            ),
            DlcState::CantCompare => tr!("update-state-cant-compare"),
            DlcState::Failed => tr!("dlc-failed"),
            DlcState::Unavailable => tr!("dlc-unavailable"),
            DlcState::NotInstalled => tr!("dlc-not-installed"),
        };
        let label = dlc.title.as_deref().unwrap_or(&dlc.app_name);
        notes.push(format!(
            "  {}",
            tr!("dlc-note", label = label, state = what)
        ));
    }
    notes
}

/// How to finish the interrupted `work`.
fn finish_line(work: Work, command: &str) -> String {
    match work {
        Work::Install => tr!("update-epic-finish-install", command = command),
        Work::Update => tr!("update-epic-finish-update", command = command),
        Work::Repair | Work::Unknown => tr!("update-epic-finish-repair", command = command),
    }
}

/// Ctrl+C stopped an Epic update or repair after its mark was written, so
/// `wineo update` finishes it.
#[derive(Debug)]
pub(super) struct Interrupted {
    pub name: String,
    pub work: Work,
}

impl std::fmt::Display for Interrupted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = self.name.as_str();
        let line = if self.work == Work::Repair {
            tr!("update-interrupted-while-repairing", name = name)
        } else {
            tr!("update-interrupted-while", name = name)
        };
        write!(formatter, "{line}")
    }
}

impl std::error::Error for Interrupted {}

impl Interrupted {
    /// What the command says as it exits with the cancel's code.
    pub fn say(&self) {
        eprintln!(
            "{}",
            match self.work {
                Work::Install => tr!("update-install-interrupted"),
                Work::Update => tr!("update-interrupted"),
                Work::Repair | Work::Unknown => tr!("update-repair-interrupted"),
            }
        );
        let command = core_update::finish_command(&self.name, "", self.work);
        eprintln!("{}", finish_line(self.work, &command));
    }
}

/// Whether `error` is a cancel: Ctrl+C, or a question answered no.
pub(super) fn stopped(error: &anyhow::Error) -> bool {
    crate::cancel::prompted(error)
        || crate::cancel::core(error)
        || core_update::is_cancel(error)
        || error
            .downcast_ref::<wineo_core::epic::Error>()
            .is_some_and(wineo_core::epic::Error::is_canceled)
        || error.downcast_ref::<Interrupted>().is_some()
}

/// The import flags `setup` reads, for finding Legendary from `update`.
fn import_args(args: &Args) -> import_epic::Args {
    import_epic::Args {
        yes: args.yes,
        dry_run: args.dry_run,
        refresh: args.refresh,
        ..import_epic::Args::default()
    }
}

/// The owned list a dry run uses: the saved one, since a dry run fetches
/// nothing. None after saying why there's nothing to show.
fn dry_run_owned(paths: &Paths, args: &Args) -> anyhow::Result<Option<Owned>> {
    let global = GlobalConfig::load(paths)?;
    if let Found::Unusable {
        missing: Some(missing),
    } = setup::find(paths, &global)?
    {
        setup::check_can_download()?;
        setup::say_dry_run(&missing);
        return Ok(None);
    }
    let mut warnings = Vec::new();
    let owned = list::dry_run(paths, &global, &import_args(args), &mut warnings)?;
    for (_, shown) in &warnings {
        warn(shown.clone());
    }
    Ok(owned)
}

/// `wineo update NAME` for an Epic game: an update, or with `--repair` a
/// check of every file, either finishing work left on it.
pub(super) fn one(paths: &Paths, args: &Args, name: &str) -> anyhow::Result<ExitCode> {
    // wineo's own refusals come before Legendary is looked for.
    core_update::precheck(paths, name, args.repair)?;
    let (legendary, owned) = if args.dry_run {
        match dry_run_owned(paths, args)? {
            Some(owned) => (None, owned),
            None => return Ok(ExitCode::SUCCESS),
        }
    } else {
        let global = GlobalConfig::load(paths)?;
        let legendary =
            setup::obtain(paths, &global, &import_args(args))?.expect("only a dry run stops");
        let owned = list::load(&legendary, args.refresh)?;
        if let Some(warning) = &owned.warning {
            warn_core(warning);
        }
        (Some(legendary), owned)
    };
    let plan = match core_update::plan(paths, name, Some(&owned), args.repair)? {
        Planned::UpToDate => {
            println!("{}", tr!("update-up-to-date"));
            return Ok(ExitCode::SUCCESS);
        }
        Planned::Ready(plan) => plan,
    };
    let asking = !args.yes && !args.dry_run;
    if asking && !prompt::interactive() {
        anyhow::bail!(tr!("update-needs-yes"));
    }
    print_review(paths, &plan);
    if args.dry_run {
        println!("{}", tr!("update-dry-run"));
        return Ok(ExitCode::SUCCESS);
    }
    if asking {
        confirm(&plan)?;
    }
    let legendary = legendary.expect("a real run has Legendary");
    let updated = apply(paths, &legendary, &plan)?;
    report(paths, &plan, &updated);
    Ok(ExitCode::SUCCESS)
}

/// The Epic part of `update --all`: what to update, what was skipped and
/// why, what failed, and the Legendary to update with.
#[derive(Default)]
pub(super) struct All {
    pub ready: Vec<Plan>,
    pub skipped: Vec<String>,
    pub failures: Vec<(String, Worded)>,
    pub warnings: Vec<Message>,
    legendary: Option<Box<Legendary>>,
}

/// Checks every Epic game and plans each one with an update or with work
/// left to finish. Asks to download Legendary as an Epic command does,
/// unless this is a dry run. A failure to get the owned list fails each
/// game, and the GOG games carry on.
pub(super) fn plan_all(paths: &Paths, args: &Args) -> anyhow::Result<All> {
    let mut all = All::default();
    let games = core_update::environments(paths)?;
    if games.is_empty() {
        return Ok(all);
    }
    let fail_all = |all: &mut All, message: Worded| {
        for (name, _) in &games {
            all.failures.push((name.clone(), message.clone()));
        }
    };
    let owned = if args.dry_run {
        match dry_run_owned(paths, args) {
            Ok(Some(owned)) => owned,
            Ok(None) => return Ok(all),
            Err(error) if stopped(&error) => return Err(error),
            Err(error) => {
                fail_all(&mut all, language::error(&error));
                return Ok(all);
            }
        }
    } else {
        let global = GlobalConfig::load(paths)?;
        let got = setup::obtain(paths, &global, &import_args(args))
            .map(|legendary| legendary.expect("only a dry run stops"))
            .and_then(|legendary| {
                let owned = list::load(&legendary, args.refresh)?;
                Ok((legendary, owned))
            });
        match got {
            Ok((legendary, owned)) => {
                all.legendary = Some(legendary);
                owned
            }
            Err(error) if stopped(&error) => return Err(error),
            Err(error) => {
                fail_all(&mut all, language::error(&error));
                return Ok(all);
            }
        }
    };
    all.warnings.extend(owned.warning.iter().cloned());
    let batch = core_update::check_all(paths, Ok(&owned))?;
    for error in batch.errors {
        all.failures
            .push((error.environment, language::message(&error.message)));
    }
    for status in &batch.statuses {
        let name = &status.environment;
        match status.unfinished {
            // An install that didn't finish is finished by installing again.
            Some(Work::Install) => {
                all.skipped.push(tr!(
                    "update-skipped",
                    name = name.as_str(),
                    reason =
                        finish_line(Work::Install, &status.finish_command().unwrap_or_default())
                ));
                continue;
            }
            Some(_) => {}
            None if status.applicable => {}
            None => {
                if let Some(reason) = &status.reason {
                    all.skipped.push(language::message(reason).within(|reason| {
                        tr!("update-skipped", name = name.as_str(), reason = reason)
                    }));
                }
                continue;
            }
        }
        match core_update::plan(paths, name, Some(&owned), false) {
            Ok(Planned::Ready(plan)) => all.ready.push(*plan),
            Ok(Planned::UpToDate) => {}
            Err(error) => all.failures.push((name.clone(), language::error(&error))),
        }
    }
    Ok(all)
}

impl All {
    /// Updates one planned game, for `--all`.
    pub(super) fn apply(&self, paths: &Paths, plan: &Plan) -> anyhow::Result<Updated> {
        let legendary = self.legendary.as_deref().expect("a real run has Legendary");
        apply(paths, legendary, plan)
    }
}

fn confirm(plan: &Plan) -> anyhow::Result<()> {
    let question = match (plan.work(), plan.resumes()) {
        (_, true) => tr!("update-finish-it"),
        (Work::Repair, false) => tr!("update-repair-it"),
        _ => tr!("update-it"),
    };
    let mut prompt = terminal()?;
    prompt.confirm_hint(false)?;
    match prompt.confirm(&question, true)? {
        Reply::Value(true) => Ok(()),
        _ => Err(Canceled.into()),
    }
}

/// The review's first line, which names the game.
fn action(plan: &Plan) -> String {
    let name = plan.environment();
    match (plan.work(), plan.resumes()) {
        (Work::Repair, false) => tr!("update-epic-action-repair", name = name),
        (Work::Repair, true) => tr!("update-epic-action-finish-repair", name = name),
        (_, true) => tr!("update-epic-action-finish-update", name = name),
        (_, false) => tr!("update-epic-action-update", name = name),
    }
}

fn finished(plan: &Plan) -> String {
    let name = plan.environment();
    match (plan.work(), plan.resumes()) {
        (Work::Repair, false) => tr!("update-epic-repaired", name = name),
        (Work::Repair, true) => tr!("update-epic-finished-repair", name = name),
        (_, true) => tr!("update-epic-finished-update", name = name),
        (_, false) => tr!("update-epic-updated", name = name),
    }
}

fn version(version: Option<&str>) -> String {
    version.map_or_else(|| tr!("update-version-unknown"), str::to_owned)
}

pub(super) fn review_lines(paths: &Paths, plan: &Plan) -> Vec<String> {
    let mut rows = vec![(
        tr!("update-review-folder"),
        style::path(paths, plan.folder()),
    )];
    if plan.rebuilds() {
        rows.push((
            tr!("update-review-record"),
            tr!("update-review-record-rebuilt"),
        ));
    }
    let repair = plan.work() == Work::Repair;
    for run in &plan.runs()[plan.first()..] {
        let value = if repair {
            version(run.from.as_deref())
        } else if run.new {
            format!(
                "{} -> {}",
                tr!("dlc-not-installed"),
                version(run.to.as_deref())
            )
        } else {
            format!(
                "{} -> {}",
                version(run.from.as_deref()),
                version(run.to.as_deref())
            )
        };
        rows.push((run.title.clone(), value));
    }
    if repair {
        rows.push((tr!("update-review-check"), tr!("update-review-every-file")));
        rows.push((
            tr!("update-review-download"),
            tr!("update-review-only-damaged"),
        ));
    }
    let mut lines = vec![action(plan)];
    lines.extend(table::aligned_rows(rows));
    lines
}

pub(super) fn print_review(paths: &Paths, plan: &Plan) {
    for line in review_lines(paths, plan) {
        println!("{line}");
    }
}

/// Runs the update or repair with progress, and says how a cancel left it.
fn apply(paths: &Paths, legendary: &Legendary, plan: &Plan) -> anyhow::Result<Updated> {
    let cancellation = Cancellation::new()?;
    let repair = plan.work() == Work::Repair;
    let mut progress = Progress::new(repair);
    let applied = core_update::apply(legendary, plan, stall(), &cancellation.token, |event| {
        progress.show(&event)
    });
    let left = core_update::left_unfinished(paths, plan.app_name());
    match applied {
        Ok(updated) => Ok(updated),
        Err(error) if stopped(&error) || cancellation.token.is_canceled() => match left {
            Some(work) => Err(Interrupted {
                name: plan.environment().to_owned(),
                work,
            }
            .into()),
            None => Err(Canceled.into()),
        },
        Err(error) if core_update::is_in_use(&error) => Err(error),
        Err(error) => match left {
            Some(work) => {
                let command = core_update::finish_command(plan.environment(), "", work);
                Err(hinted(error, command))
            }
            None => Err(error),
        },
    }
}

/// Says what the update or repair did.
pub(super) fn report(paths: &Paths, plan: &Plan, updated: &Updated) {
    println!("{}", finished(plan));
    let repair = plan.work() == Work::Repair;
    let rows: Vec<(String, String)> = updated
        .changes
        .iter()
        .map(|change| {
            let value = if repair {
                version(change.to.as_deref())
            } else {
                let from = match (&change.from, change.dlc) {
                    (Some(from), _) => from.clone(),
                    (None, true) => tr!("dlc-not-installed"),
                    (None, false) => tr!("update-version-unknown"),
                };
                format!("{from} -> {}", version(change.to.as_deref()))
            };
            (change.title.clone(), value)
        })
        .collect();
    for line in table::aligned_rows(rows) {
        println!("{line}");
    }
    if updated.program_changed {
        // The entry's window class and icon come from the program.
        if let Err(error) = crate::commands::art::apply_desktop(paths, &updated.environment) {
            warn(
                language::error(&error).inside(|error| tr!("update-desktop-failed", error = error)),
            );
        }
    }
    if updated.program_changed
        && let Ok(environment) =
            wineo_core::environment::Environment::load(paths, &updated.environment)
        && let Some(target) = environment
            .config
            .targets
            .get(wineo_core::epic::install::TARGET)
    {
        println!(
            "{}",
            tr!(
                "update-main-program",
                name = updated.environment.as_str(),
                path = style::path(paths, std::path::Path::new(&target.exe))
            )
        );
    }
    for warning in &updated.warnings {
        warn_core(warning);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wineo_core::epic::update::{DlcStatus, UpdateState};

    #[test]
    fn a_dlcs_line_is_worded_whole() {
        let status = Status {
            environment: "game".to_owned(),
            app_name: "App".to_owned(),
            title: "Game".to_owned(),
            installed: None,
            available: None,
            state: UpdateState::UpToDate,
            applicable: false,
            reason: None,
            unfinished: None,
            dlc: vec![DlcStatus {
                app_name: "Extra".to_owned(),
                title: None,
                installed: Some("1".to_owned()),
                available: Some("2".to_owned()),
                state: DlcState::Available,
            }],
        };
        assert_eq!(notes(&status), ["  DLC Extra: 1 -> 2"]);
        let worded = wineo_l10n::with_language("en-x-pseudo", || notes(&status));
        let line = wineo_l10n::with_language("en-x-pseudo", || {
            tr!("dlc-note", label = "Extra", state = "1 -> 2")
        });
        assert_eq!(worded, [format!("  {line}")]);
    }
}
