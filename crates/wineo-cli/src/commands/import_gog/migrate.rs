//! Moving the games Heroic installed into wineo, one at a time, all at once,
//! or picked from a list, and forgetting a game folder's saved state.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;
use wineo_core::text::Worded;

use wineo_core::config::GlobalConfig;
use wineo_core::gog::folder::{self, Journal, Platform};
use wineo_core::gog::migrate::{
    self, MigrateError, Migration, Outcome, Plan, ReviewLabel, StateChange, Target,
};
use wineo_core::gog::update;
use wineo_core::heroic::{
    self, HeroicGogConflict, HeroicGogEntry, HeroicGogLookup, HeroicImport, HeroicRunnerKind,
    HeroicSource,
};
use wineo_core::heroic_import::{self, RunnerSuggestion, suggest_runner};
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;

use super::Args;
use super::extras::Batch;
use crate::commands::gog_support::{Account, finish_command, usage_error, warn, warn_core};
use crate::commands::import::{ReturnToSourceMenu, check_review};
use crate::commands::import_heroic::{
    ChosenRunner, ensure_components_available, finish_registered, pick_runner, report_playtime,
};
use crate::commands::transfer::Cancellation;
use crate::language::{self, tr};
use crate::picker;
use crate::prompt::{self, Ask, Canceled, Prompt, Reply, Terminal, numbered, terminal};
use crate::style;
use crate::text;

fn host_only(paths: &Paths) -> anyhow::Result<()> {
    if paths.portable_root().is_some() {
        return Err(MigrateError::Portable.into());
    }
    Ok(())
}

fn not_installed(id: &str) -> String {
    tr!("gog-migrate-not-in-heroic", id = id)
}

/// Refuses the install options for a game Heroic has, since `--game`
/// migrates it instead.
fn refuse_install_options(args: &Args, title: &str) -> Option<ExitCode> {
    let given: Vec<&str> = [
        (args.platform.is_some(), "--platform"),
        (args.track.is_some(), "--track"),
        (args.branch.is_some(), "--branch"),
        (args.build.is_some(), "--build"),
        (args.language.is_some(), "--language"),
        (args.runner.is_some(), "--runner"),
        (args.arch.is_some(), "--arch"),
        (args.dir.is_some(), "--dir"),
    ]
    .into_iter()
    .filter_map(|(given, flag)| given.then_some(flag))
    .collect();
    if given.is_empty() {
        return None;
    }
    let flags = super::listed(&given);
    Some(usage_error(tr!(
        "gog-migrate-install-flags",
        title = title,
        flags = flags
    )))
}

/// Every Heroic configuration found, in the places Heroic keeps one.
struct Heroic {
    sources: Vec<HeroicSource>,
}

impl Heroic {
    fn load(paths: &Paths) -> anyhow::Result<Self> {
        Ok(Self {
            sources: heroic_import::sources(paths, None)?,
        })
    }

    /// The configuration that installed game `id`, None when no Heroic did.
    /// Refuses a game the configs put in different folders.
    fn find(&self, paths: &Paths, id: &str) -> anyhow::Result<Option<HeroicGogEntry<'_>>> {
        match heroic::find_gog_game(&self.sources, id)? {
            HeroicGogLookup::NotInstalled => Ok(None),
            HeroicGogLookup::Found(entry) => Ok(Some(entry)),
            HeroicGogLookup::Conflict(conflict) => {
                let (id, places) = (id.to_owned(), conflict_text(paths, &conflict));
                Err(language::told(move || {
                    tr!(
                        "gog-migrate-conflict",
                        id = id.as_str(),
                        conflict = places()
                    )
                }))
            }
        }
    }

    /// Every GOG game Heroic installed, once each, and what couldn't be used.
    fn games(&self, paths: &Paths) -> (Vec<HeroicGogEntry<'_>>, Vec<Unreadable>) {
        let listing = heroic::gog_games(&self.sources);
        let mut unreadable: Vec<Unreadable> = listing
            .problems
            .into_iter()
            .map(|problem| Unreadable {
                subject: problem
                    .id
                    .map_or_else(|| Subject::Titled("Heroic".to_owned()), Subject::Id),
                message: language::message(&problem.message),
            })
            .collect();
        unreadable.extend(listing.conflicts.iter().map(|conflict| Unreadable {
            subject: Subject::Id(conflict.id.clone()),
            message: language::as_one(conflict_text(paths, conflict)),
        }));
        (listing.games, unreadable)
    }
}

/// The folders of a conflict, worded each time it's asked for, so the sentence
/// around them is in the same language.
fn conflict_text(
    paths: &Paths,
    conflict: &HeroicGogConflict,
) -> impl Fn() -> String + Send + Sync + 'static {
    let count = conflict.places.len();
    let places = conflict.places_text(|folder| style::path(paths, folder));
    move || {
        tr!(
            "gog-migrate-places",
            count = count,
            places = language::text(&places)
        )
    }
}

/// Something in Heroic's records that can't be used, and what it is.
struct Unreadable {
    subject: Subject,
    message: Worded,
}

/// What a failure is about, worded with it.
enum Subject {
    Titled(String),
    /// A game GOG's id is all that's known of.
    Id(String),
}

impl Subject {
    fn shown(&self) -> String {
        match self {
            Self::Titled(title) => title.clone(),
            Self::Id(id) => tr!("gog-game", id = id.as_str()),
        }
    }
}

enum Planned {
    Already {
        environment: String,
        folder: std::path::PathBuf,
    },
    Ready(Box<Migration>),
}

fn plan_one(paths: &Paths, source: &HeroicSource, id: &str) -> anyhow::Result<Planned> {
    match migrate::plan(paths, source, id)? {
        Plan::NotInstalled { gog_id } => anyhow::bail!(not_installed(&gog_id)),
        Plan::AlreadyMigrated {
            environment,
            folder,
        } => Ok(Planned::Already {
            environment,
            folder,
        }),
        Plan::Migrate(migration) => Ok(Planned::Ready(Box::new(migration))),
    }
}

fn say_already(paths: &Paths, environment: &str, folder: &Path) {
    println!(
        "{}",
        tr!(
            "gog-migrate-already",
            name = environment,
            path = style::path(paths, folder)
        )
    );
}

/// Settles what a migration still needs: a runner for a new Windows
/// environment, and the checks `apply` would fail on anyway, so a dry run or
/// a question never comes before them. With `ask`, a person picks the runner;
/// without one, Heroic's own is used when wineo has it, or else the newest
/// Proton.
fn prepare(
    paths: &Paths,
    global: &GlobalConfig,
    migration: &mut Migration,
    mut ask: Option<&mut Ask>,
    verbose: bool,
) -> anyhow::Result<()> {
    if let Target::Windows {
        imported,
        plan: None,
    } = migration.target()
    {
        let imported = imported.clone();
        let chosen = match ask.as_deref_mut() {
            Some(prompt) => pick_runner(paths, global, &imported, None, prompt, verbose)?,
            None => automatic_runner(paths, global, &imported, &migration.game().title)?,
        };
        migration.plan_runner(paths, global, &chosen.name, None, None)?;
        if let Some(plan) = migration.game_plan_mut() {
            plan.set_runner_dependencies(chosen.dependencies);
        }
    }
    // A new environment gets desktop entries like a Heroic import's, except
    // in a portable root. An attached one keeps its own setting.
    let desktop = paths.portable_root().is_none();
    if let Some(plan) = migration.native_plan_mut() {
        plan.set_desktop_enabled(desktop);
    }
    if let Some(plan) = migration.game_plan_mut() {
        plan.set_desktop_enabled(desktop);
        match ask {
            Some(prompt) => ensure_components_available(paths, global, plan, prompt)?,
            None => plan.check_builds(paths, global)?,
        }
        check_review(paths, global, plan.request(), plan.inspection())?;
    }
    if migration.name_taken(paths) {
        let name = migration.environment().unwrap_or_default();
        return Err(wineo_core::Error::EnvironmentExists(name.to_owned()).into());
    }
    Ok(())
}

fn automatic_runner(
    paths: &Paths,
    global: &GlobalConfig,
    imported: &HeroicImport,
    title: &str,
) -> anyhow::Result<ChosenRunner> {
    if let RunnerSuggestion::Use(name) = suggest_runner(paths, global, imported, None)? {
        return Ok(ChosenRunner::named(name));
    }
    if imported.runner.kind == HeroicRunnerKind::Proton {
        return match Runners::new(paths, global)?.newest_proton()? {
            Some(runner) => Ok(ChosenRunner::named(runner.selection().to_owned())),
            None => anyhow::bail!(tr!("gog-migrate-needs-proton", title = title)),
        };
    }
    anyhow::bail!(tr!(
        "gog-migrate-needs-wine",
        title = title,
        runner = imported.runner.name.as_str()
    ))
}

const REVIEW_LABEL_WIDTH: usize = 13;

/// Review rows with their values lined up: at least the width English has
/// always used, wider when a translated label needs it, and never with the
/// label touching its value.
fn padded_review_rows(rows: Vec<(String, String)>) -> Vec<String> {
    let width = text::widest(rows.iter().map(|(label, _)| label.as_str()))
        .saturating_add(1)
        .max(REVIEW_LABEL_WIDTH);
    rows.into_iter()
        .map(|(label, value)| format!("  {}{value}", text::pad(&label, width)))
        .collect()
}

fn review_lines(paths: &Paths, migration: &Migration, entry: &HeroicGogEntry) -> Vec<String> {
    let show = |path: &Path| style::path(paths, path);
    let game = migration.game();
    let mut lines = vec![tr!(
        "gog-migrate-heading",
        title = game.title.as_str(),
        id = game.id.as_str()
    )];
    lines.extend(padded_review_rows(
        migration
            .review_rows(migrate::heroic_note(entry, show), show)
            .into_iter()
            .map(|(label, value)| (review_label(label), language::text(&value)))
            .collect(),
    ));
    lines
}

fn review_label(label: ReviewLabel) -> String {
    match label {
        ReviewLabel::Environment => tr!("gog-review-environment"),
        ReviewLabel::Folder => tr!("update-review-folder"),
        ReviewLabel::Heroic => tr!("gog-review-heroic"),
        ReviewLabel::Track => tr!("update-review-track"),
        ReviewLabel::Version => tr!("update-review-version"),
        ReviewLabel::Language => tr!("gog-review-language"),
        ReviewLabel::Dlc => tr!("update-review-dlc"),
        // One DLC per line; the rest sit under the first one's value.
        ReviewLabel::MoreDlc => String::new(),
        ReviewLabel::Runner => tr!("gog-review-runner"),
        ReviewLabel::Prefix => tr!("gog-review-prefix"),
        ReviewLabel::FolderState => tr!("gog-review-folder-state"),
    }
}

fn print_review(paths: &Paths, migration: &Migration, entry: &HeroicGogEntry) {
    for line in review_lines(paths, migration, entry) {
        println!("{line}");
    }
}

fn apply(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    migration: &Migration,
) -> anyhow::Result<Outcome> {
    let cancellation = Cancellation::new()?;
    // A migration that finished stays done even if Ctrl+C came at the end.
    cancellation.published_result(migrate::apply(
        paths,
        global,
        source,
        migration,
        &cancellation.token,
        |_| {},
    ))
}

/// Says what a finished migration did. Returns whether it migrated anything.
fn report(
    paths: &Paths,
    global: &GlobalConfig,
    migration: &Migration,
    outcome: Outcome,
    extras: &mut super::extras::Batch<'_>,
) -> anyhow::Result<bool> {
    match outcome {
        Outcome::AlreadyMigrated {
            environment,
            folder,
        } => {
            say_already(paths, &environment, &folder);
            Ok(false)
        }
        Outcome::Migrated(migrated) => {
            if let Some(registered) = &migrated.registered {
                report_playtime(&registered.playtime);
                for warning in &registered.warnings {
                    warn_core(warning);
                }
            }
            // Before the desktop entries, so a new icon is in them.
            let game = migration.game();
            let icon = game.id.parse().is_ok_and(|gog_id| {
                extras.import(paths, global, &migrated.environment, gog_id, &game.title)
            });
            match &migrated.registered {
                Some(registered) => finish_registered(paths, global, registered)?,
                None if icon => {
                    if let Err(error) =
                        crate::commands::art::apply_desktop(paths, &migrated.environment)
                    {
                        warn(
                            language::error(&error)
                                .inside(|error| tr!("update-desktop-failed", error = error)),
                        );
                    }
                }
                None => {}
            }
            println!(
                "{}",
                tr!(
                    "gog-migrate-migrated",
                    title = migration.game().title.as_str(),
                    name = migrated.environment.as_str()
                )
            );
            if matches!(migrated.state, StateChange::Reclaim { journal: true }) {
                let journal = update::journal_for(paths, &migrated.environment, None);
                println!("{}", finish_hint(journal.as_ref(), &migrated.environment));
            }
            println!("{}", tr!("gog-migrate-heroic-note"));
            Ok(true)
        }
    }
}

/// How the interrupted work a reclaimed folder came back with is finished,
/// by its journal: a Galaxy first install only by installing again.
fn finish_hint(journal: Option<&Journal>, name: &str) -> String {
    match journal {
        Some(journal) if journal.galaxy_install().is_some() => tr!(
            "update-epic-finish-install",
            command = finish_command(journal, name)
        ),
        _ => tr!("update-finish-update", name = name),
    }
}

/// The question for a game named on the command line, where there is no
/// earlier question to go back to.
fn confirm(prompt: &mut Ask) -> anyhow::Result<()> {
    prompt.confirm_hint(false)?;
    match prompt.confirm(&tr!("gog-migrate-it"), true)? {
        Reply::Value(true) => Ok(()),
        _ => Err(Canceled.into()),
    }
}

pub(super) fn one(paths: &Paths, args: &Args, id: &str, verbose: bool) -> anyhow::Result<ExitCode> {
    host_only(paths)?;
    let global = GlobalConfig::load(paths)?;
    let heroic = Heroic::load(paths)?;
    let Some(entry) = heroic.find(paths, id)? else {
        return super::install::one(paths, args, id);
    };
    if let Some(code) = refuse_install_options(args, &entry.game.title) {
        return Ok(code);
    }
    let source = entry.source;
    let mut migration = match plan_one(paths, source, id)? {
        Planned::Already {
            environment,
            folder,
        } => {
            say_already(paths, &environment, &folder);
            if args.dry_run {
                println!("{}", tr!("gog-migrate-dry-run"));
            }
            return Ok(ExitCode::SUCCESS);
        }
        Planned::Ready(migration) => *migration,
    };
    let asking = !args.yes && !args.dry_run;
    if asking && !prompt::interactive() {
        anyhow::bail!(tr!("gog-migrate-needs-yes"));
    }
    let mut prompt = if asking { Some(terminal()?) } else { None };
    prepare(paths, &global, &mut migration, prompt.as_mut(), verbose)?;
    print_review(paths, &migration, &entry);
    if args.dry_run {
        println!("{}", tr!("gog-migrate-dry-run"));
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(prompt) = prompt.as_mut() {
        confirm(prompt)?;
    }
    let outcome = apply(paths, &global, source, &migration)?;
    let account = Account::new();
    report(
        paths,
        &global,
        &migration,
        outcome,
        &mut Batch::new(&account),
    )?;
    Ok(ExitCode::SUCCESS)
}

pub(super) fn all(paths: &Paths, args: &Args, verbose: bool) -> anyhow::Result<ExitCode> {
    host_only(paths)?;
    let asking = !args.yes && !args.dry_run;
    if asking && !prompt::interactive() {
        anyhow::bail!(tr!("gog-migrate-needs-yes"));
    }
    let global = GlobalConfig::load(paths)?;
    let heroic = Heroic::load(paths)?;
    let (games, unreadable) = heroic.games(paths);
    // A record that can't be read is a game that can't be migrated.
    let mut failures: Vec<(Subject, Worded)> = unreadable
        .into_iter()
        .map(|entry| (entry.subject, entry.message))
        .collect();
    if games.is_empty() && failures.is_empty() {
        println!("{}", tr!("gog-migrate-no-games"));
        return Ok(ExitCode::SUCCESS);
    }
    let mut prompt = if asking { Some(terminal()?) } else { None };

    let mut ready: Vec<(HeroicGogEntry, Migration)> = Vec::new();
    let mut already: Vec<String> = Vec::new();
    let mut names = HashSet::new();
    for entry in games {
        let planned =
            plan_one(paths, entry.source, &entry.game.id).and_then(|planned| match planned {
                Planned::Ready(mut migration) => {
                    prepare(paths, &global, &mut migration, prompt.as_mut(), verbose)?;
                    let name = migration.environment().unwrap_or_default().to_owned();
                    if !names.insert(name.clone()) {
                        return Err(wineo_core::Error::EnvironmentExists(name).into());
                    }
                    Ok(Planned::Ready(migration))
                }
                already => Ok(already),
            });
        match planned {
            Ok(Planned::Already {
                environment,
                folder,
            }) => {
                say_already(paths, &environment, &folder);
                already.push(environment);
            }
            Ok(Planned::Ready(migration)) => {
                print_review(paths, &migration, &entry);
                ready.push((entry, *migration));
            }
            Err(error) if super::canceled(&error) => return Err(error),
            Err(error) => {
                failures.push((Subject::Titled(entry.game.title), language::error(&error)))
            }
        }
    }

    let total = ready.len();
    let mut done = 0;
    if args.dry_run {
        for (subject, reason) in &failures {
            let line = reason
                .clone()
                .within(|reason| tr!("update-would-fail", name = subject.shown(), reason = reason));
            eprintln!("{line}");
        }
        println!("{}", tr!("gog-migrate-dry-run"));
        return Ok(if failures.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    if !ready.is_empty() {
        if let Some(prompt) = prompt.as_mut() {
            match prompt.confirm(&tr!("gog-migrate-many", count = total), true)? {
                Reply::Value(true) => {}
                _ => return Err(Canceled.into()),
            }
        }
        // One login session and one set of HTTP clients for every game's extras.
        let account = Account::new();
        let mut extras = Batch::new(&account);
        for (entry, migration) in &ready {
            match apply(paths, &global, entry.source, migration)
                .and_then(|outcome| report(paths, &global, migration, outcome, &mut extras))
            {
                Ok(true) => done += 1,
                Ok(false) => {
                    already.push(migration.environment().unwrap_or_default().to_owned());
                }
                Err(error) if super::canceled(&error) => return Err(error),
                Err(error) => failures.push((
                    Subject::Titled(migration.game().title.clone()),
                    language::error(&error),
                )),
            }
        }
    }
    for (subject, reason) in &failures {
        let line = reason
            .clone()
            .within(|reason| tr!("update-failed", name = subject.shown(), reason = reason));
        eprintln!("{line}");
    }
    if total > 0 {
        println!("{}", tr!("gog-migrate-summary", done = done, total = total));
    } else if failures.is_empty() && already.is_empty() {
        println!("{}", tr!("gog-migrate-nothing"));
    }
    if !already.is_empty() {
        println!(
            "{}",
            tr!(
                "gog-migrate-already-summary",
                count = already.len(),
                names = language::list(&already)
            )
        );
    }
    if !failures.is_empty() {
        let titles: Vec<_> = failures
            .iter()
            .map(|(subject, _)| subject.shown())
            .collect();
        println!(
            "{}",
            tr!(
                "update-failed-summary",
                count = failures.len(),
                names = language::list(&titles)
            )
        );
    }
    Ok(if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Game,
    Confirm,
}

pub(super) fn guided(
    paths: &Paths,
    args: &Args,
    first_question: bool,
    verbose: bool,
) -> anyhow::Result<ExitCode> {
    anyhow::ensure!(prompt::interactive(), tr!("gog-migrate-needs-terminal"));
    host_only(paths)?;
    let global = GlobalConfig::load(paths)?;
    let heroic = Heroic::load(paths)?;
    let (games, unreadable) = heroic.games(paths);
    for entry in unreadable {
        let subject = entry.subject;
        warn(entry.message.inside(|warning| {
            tr!(
                "update-game-warning",
                name = subject.shown(),
                warning = warning
            )
        }));
    }
    let mut candidates: Vec<(HeroicGogEntry, Migration)> = Vec::new();
    for entry in games {
        match plan_one(paths, entry.source, &entry.game.id) {
            Ok(Planned::Ready(migration)) => candidates.push((entry, *migration)),
            Ok(Planned::Already { .. }) => {}
            Err(error) => warn(language::error(&error).inside(|warning| {
                tr!(
                    "update-game-warning",
                    name = entry.game.title.as_str(),
                    warning = warning
                )
            })),
        }
    }
    anyhow::ensure!(!candidates.is_empty(), tr!("gog-migrate-none"));
    candidates.sort_by_cached_key(|(_, migration)| migration.game().title.to_lowercase());

    let mut prompt = Prompt::new(Terminal::open()?, crate::output::stdout());
    let choices = numbered(
        candidates
            .iter()
            .enumerate()
            .map(|(index, (_, migration))| {
                let game = migration.game();
                let platform = match game.platform {
                    Platform::Linux => "Linux",
                    Platform::Windows => "Windows",
                };
                (format!("{} ({}, {platform})", game.title, game.id), index)
            }),
    );
    let mut step = Step::Game;
    let mut picked = 0;
    loop {
        prompt.set_first_question(step == Step::Game && first_question);
        match step {
            Step::Game => match prompt.choose(
                &tr!("gog-which-game"),
                &tr!("heroic-game-label"),
                &choices,
                None,
                true,
            )? {
                Reply::Value(index) => {
                    picked = index;
                    step = Step::Confirm;
                }
                Reply::Back if first_question => return Err(Canceled.into()),
                Reply::Back => return Err(ReturnToSourceMenu.into()),
            },
            Step::Confirm => {
                let (entry, planned) = &candidates[picked];
                let mut migration = planned.clone();
                // A dry run asks nothing that could write, and --yes
                // prepares the way it does everywhere else.
                let asking = !args.dry_run && !args.yes;
                if let Err(error) = prepare(
                    paths,
                    &global,
                    &mut migration,
                    asking.then_some(&mut prompt),
                    verbose,
                ) {
                    if super::canceled(&error) {
                        return Err(error);
                    }
                    prompt.say(
                        language::error(&error)
                            .within(|error| tr!("gog-migrate-cant", error = error)),
                    )?;
                    step = Step::Game;
                    continue;
                }
                for line in review_lines(paths, &migration, entry) {
                    prompt.say(line)?;
                }
                if args.dry_run {
                    prompt.say(tr!("gog-migrate-dry-run"))?;
                    return Ok(ExitCode::SUCCESS);
                }
                let answer = if args.yes {
                    Reply::Value(true)
                } else {
                    prompt.confirm_hint(true)?;
                    prompt.confirm(&tr!("gog-migrate-it"), true)?
                };
                match answer {
                    Reply::Back => step = Step::Game,
                    Reply::Value(false) => return Err(Canceled.into()),
                    Reply::Value(true) => {
                        let outcome = apply(paths, &global, entry.source, &migration)?;
                        let account = Account::new();
                        report(
                            paths,
                            &global,
                            &migration,
                            outcome,
                            &mut Batch::new(&account),
                        )?;
                        return Ok(ExitCode::SUCCESS);
                    }
                }
            }
        }
    }
}

pub(super) fn forget(paths: &Paths, path: &str) -> anyhow::Result<ExitCode> {
    host_only(paths)?;
    // The game's folder may be gone, which is why its state gets forgotten,
    // so the path can't be required to exist.
    let folder = wineo_core::paths::resolve(&paths.absolute(&picker::clean_path(path))?);
    let cancellation = Cancellation::new()?;
    let removed = cancellation.published_result(folder::forget(paths, &folder, &|| {
        cancellation.token.is_canceled()
    }))?;
    let shown = style::path(paths, &folder);
    if removed {
        println!("{}", tr!("gog-forgot", path = shown));
    } else {
        println!("{}", tr!("gog-forget-none", path = shown));
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::testing_tests::assert_all_english;
    use wineo_core::gog::folder::{JournalKind, Target, Track};

    /// Two Heroic configs that put one game in two folders.
    #[test]
    fn a_game_in_two_folders_is_worded_in_one_language() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths =
            Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
                .unwrap();
        let sources = ["one", "two"].map(|name| {
            let config = root.path().join(name);
            std::fs::create_dir_all(config.join("gog_store")).unwrap();
            std::fs::write(
                config.join("gog_store/installed.json"),
                format!(
                    r#"{{"installed":[{{"appName":"7","platform":"windows","install_path":"/games/{name}"}}]}}"#
                ),
            )
            .unwrap();
            HeroicSource::from_config_dir_with_home(config, root.path().to_owned())
        });
        let heroic = Heroic {
            sources: sources.into(),
        };
        // Listed with every game, and asked for by itself.
        assert_all_english(|| {
            let (_, unreadable) = heroic.games(&paths);
            let [entry] = unreadable.as_slice() else {
                panic!("expected the one conflict");
            };
            entry
                .message
                .clone()
                .within(|warning| tr!("update-game-warning", name = "hades", warning = warning))
        });
        assert_all_english(|| {
            let error = heroic.find(&paths, "7").map(|_| ()).unwrap_err();
            crate::error_message(&error)
        });
    }

    fn journal(kind: JournalKind, track: Track) -> Journal {
        Journal {
            operation: "op".to_owned(),
            kind,
            target: Target {
                gog_id: 1207658924,
                platform: Platform::Windows,
                language: "en-US".to_owned(),
                track,
                products: Vec::new(),
            },
            packages: Vec::new(),
            attempted: Vec::new(),
        }
    }

    fn row(label: &str, value: &str) -> (String, String) {
        (label.to_owned(), value.to_owned())
    }

    #[test]
    fn review_rows_keep_english_width_and_grow_for_a_longer_label() {
        assert_eq!(
            padded_review_rows(vec![row("folder state", "new"), row("track", "gog")]),
            ["  folder state new", "  track        gog"]
        );
        // 17 columns, so the old fixed 13 would run into the value.
        let long = "[\u{e9}\u{f1}\u{1e7d}\u{ee}\u{155}\u{f6}\u{f1}~~~~~~~~]";
        assert_eq!(text::width(long), 17);
        let lines = padded_review_rows(vec![row(long, "a"), row("track", "b")]);
        assert_eq!(lines[0], format!("  {long} a"));
        assert_eq!(lines[1], format!("  track{}b", " ".repeat(13)));
    }

    #[test]
    fn review_rows_line_up_by_display_width() {
        let lines = padded_review_rows(vec![row("\u{539f}\u{795e}", "a"), row("track", "b")]);
        let before_value = |line: &String| text::width(line.trim_end_matches(['a', 'b']));
        assert_eq!(before_value(&lines[0]), before_value(&lines[1]));
    }

    #[test]
    fn a_reclaimed_galaxy_install_is_finished_by_installing_again() {
        let galaxy = journal(JournalKind::Install, Track::Galaxy);
        assert_eq!(
            finish_hint(Some(&galaxy), "papers-please"),
            "Finish the interrupted install with: wineo import gog --game 1207658924"
        );
    }

    #[test]
    fn any_other_reclaimed_journal_is_finished_by_updating() {
        for journal in [
            journal(JournalKind::Update, Track::Galaxy),
            journal(JournalKind::Install, Track::Installer),
        ] {
            assert_eq!(
                finish_hint(Some(&journal), "rimworld"),
                "Finish the interrupted update with: wineo update rimworld"
            );
        }
        assert_eq!(
            finish_hint(None, "rimworld"),
            "Finish the interrupted update with: wineo update rimworld"
        );
    }
}
