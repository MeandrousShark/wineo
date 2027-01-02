use std::io::{self, Write};
use std::process::ExitCode;
use wineo_core::text::Message;

use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::download::{Https, Lazy, Transport};
use wineo_core::environment::EnvironmentIdentity;
use wineo_core::key_store::{Keyring, SystemKeyring};
use wineo_core::paths::Paths;
use wineo_core::steam::api::SteamApi;
use wineo_core::steam::owned;
use wineo_core::steam::{self, InstallState};
use wineo_core::steam_import::{
    self, Applied, ApplyOutcome, Applying, BatchReport, EntryState, OwnedData as Data, OwnedGames,
    Plan, PlanOutcome, Planned, Wanted,
};
use wineo_core::steamgriddb::Key;

use super::art::{self, KeyCheck};
use super::import::ReturnToSourceMenu;
use super::table::render_columns;
use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::prompt::{self, Canceled, Input, NoInput, Prompt, Reply, Terminal, numbered};
use crate::style;
use crate::text;

/// Flags that mean nothing next to `--key` or `--remove-key`.
const KEY_CONFLICTS: [&str; 9] = [
    "list", "game", "name", "all", "owned", "yes", "art", "dry_run", "refresh",
];

#[derive(clap::Args, Default)]
pub struct Args {
    /// List Steam games without prompting
    #[arg(long)]
    pub list: bool,
    /// Steam app id
    #[arg(long)]
    pub game: Option<String>,
    /// Name for the new environment
    #[arg(short, long)]
    pub name: Option<String>,
    /// Import every installed Steam game
    #[arg(long, conflicts_with_all = ["game", "name", "list"])]
    pub all: bool,
    /// Also import the games you own but haven't installed
    #[arg(long, requires = "all")]
    pub owned: bool,
    /// Skip the bulk confirmation
    #[arg(short, long)]
    pub yes: bool,
    /// Fetch missing art from SteamGridDB by Steam app id
    #[arg(long)]
    pub art: bool,
    /// Fetch the owned games again instead of using the saved list
    #[arg(long)]
    pub refresh: bool,
    /// Review the import without changing anything
    #[arg(long, conflicts_with = "list")]
    pub dry_run: bool,
    /// Save a Steam Web API key, to see the games you haven't installed
    #[arg(long, conflicts_with = "remove_key", conflicts_with_all = KEY_CONFLICTS)]
    pub key: bool,
    /// Delete the saved Steam Web API key
    #[arg(long, conflicts_with_all = KEY_CONFLICTS)]
    pub remove_key: bool,
}

pub fn run(paths: &Paths, args: Args, first_question: bool) -> anyhow::Result<ExitCode> {
    anyhow::ensure!(
        paths.portable_root().is_none(),
        tr!("import-steam-not-portable")
    );
    let global = GlobalConfig::load(paths)?;
    let result = (|| {
        if args.key || args.remove_key {
            key(paths, &global, args.remove_key)
        } else if args.list {
            list(paths, &global, &args)
        } else if args.all {
            bulk(paths, &global, &args)
        } else if let Some(app_id) = &args.game {
            single(paths, &global, &args, app_id)
        } else {
            anyhow::ensure!(
                !args.dry_run && prompt::interactive(),
                tr!("import-steam-needs-terminal")
            );
            let mut out = Prompt::new(Terminal::open()?, crate::output::stdout());
            guided(paths, &global, &args, &mut out, first_question)
        }
    })();
    match result {
        Err(error) if canceled(&error) => {
            eprintln!("{}", tr!("import-canceled-period"));
            Ok(cancel::exit_code())
        }
        other => other,
    }
}

fn single(
    paths: &Paths,
    global: &GlobalConfig,
    args: &Args,
    app_id: &str,
) -> anyhow::Result<ExitCode> {
    // Installed games import with no key and no network, so the list is only
    // loaded when nothing on disk settles the game.
    let data = if steam_import::needs_owned(paths, global, app_id) {
        let data = Data::load(paths, global, args.refresh, !args.dry_run)?;
        data.require()?;
        data
    } else {
        Data::Unloaded
    };
    let games = data.games();
    match steam_import::plan(paths, global, games, app_id, args.name.as_deref())? {
        PlanOutcome::AlreadyImported(name) => {
            println!("{}", tr!("import-already", name = name.as_str()));
            if args.dry_run {
                println!("{}", tr!("import-dry-run"));
            }
            Ok(ExitCode::SUCCESS)
        }
        PlanOutcome::Ready(plan) => {
            data.warn();
            let mut out = Prompt::new(NoInput, crate::output::stdout());
            let key = art_key(paths, global, args.art);
            review(&plan, key.is_some(), &mut out)?;
            if args.dry_run {
                println!("{}", tr!("import-dry-run"));
            } else {
                let cancellation = Cancellation::new()?;
                apply(
                    paths,
                    global,
                    games,
                    &plan,
                    key.as_ref(),
                    &Lazy::new(),
                    &cancellation.token,
                )?;
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// How the CLI reports what the owned list lacks.
trait Notes {
    fn require(&self) -> anyhow::Result<()>;
    fn notes(&self, hint: bool);
    fn warn(&self);
}

impl Notes for Data {
    /// For commands that can't go on without the list. A missing key is left
    /// to the import, which says a game isn't installed.
    fn require(&self) -> anyhow::Result<()> {
        match (self, self.problem()) {
            (Data::KeyFailed(_) | Data::Failed(_), Some(problem)) => Err(problem.into()),
            _ => Ok(()),
        }
    }

    /// Says what is wrong with the list, for commands that go on without it
    /// or with an old one. With `hint`, a missing key is said too.
    fn notes(&self, hint: bool) {
        if hint && matches!(self, Data::NoKey) {
            eprintln!("{}", tr!("import-steam-no-key"));
        } else if let Some(problem) = self.problem() {
            eprintln!(
                "{}",
                style::warning_stderr(language::message(&problem).whole())
            );
        }
    }

    fn warn(&self) {
        self.notes(false);
    }
}

fn canceled(error: &anyhow::Error) -> bool {
    cancel::prompted(error) || error.is::<wineo_core::import::Cancelled>() || cancel::core(error)
}

fn list(paths: &Paths, global: &GlobalConfig, args: &Args) -> anyhow::Result<ExitCode> {
    let data = Data::load(paths, global, args.refresh, true)?;
    let entries = steam_import::listing(paths, global, data.games())?;
    if !entries.is_empty() {
        let mut rows = vec![[
            tr!("import-steam-column-app-id"),
            tr!("import-steam-column-title"),
            tr!("import-steam-column-size"),
            tr!("import-steam-column-state"),
            tr!("import-steam-column-imported"),
        ]];
        rows.extend(entries.iter().map(|entry| {
            [
                entry.app_id.clone(),
                entry.title.clone().unwrap_or_else(|| "-".to_owned()),
                entry
                    .size_on_disk
                    .map(style::size)
                    .unwrap_or_else(|| "-".to_owned()),
                state_label(entry),
                entry.imported_as.clone().unwrap_or_default(),
            ]
        }));
        for line in render_columns(&rows) {
            println!("{line}");
        }
    }
    data.notes(true);
    Ok(ExitCode::SUCCESS)
}

fn state_label(entry: &steam_import::Entry) -> String {
    match (&entry.state, entry.install_progress) {
        (EntryState::Installed, _) => tr!("install-installed"),
        (EntryState::Updating, _) => tr!("install-updating"),
        (EntryState::Installing, Some(percent)) => {
            tr!("install-installing-percent", percent = percent)
        }
        (EntryState::Installing, None) => tr!("install-installing"),
        (EntryState::InstallQueued, _) => tr!("install-queued"),
        (EntryState::Uninstalling, _) => tr!("install-uninstalling"),
        (EntryState::NotInstalled, _) => tr!("install-not-installed"),
        (EntryState::Unreadable(_), _) => tr!("import-steam-unreadable-manifest"),
    }
}

fn keyring() -> Box<dyn Keyring> {
    Box::new(SystemKeyring::steam())
}

fn key_service() -> art::KeyService<'static> {
    art::KeyService {
        name: "Steam Web API",
        ask: tr!("art-key-ask-steam"),
        var: steam::key::KEY_VAR,
    }
}

/// Saves or removes the Steam Web API key, like `art key` does for
/// SteamGridDB's. The key is never printed.
fn key(paths: &Paths, global: &GlobalConfig, remove: bool) -> anyhow::Result<ExitCode> {
    art::manage_key(
        &key_service(),
        remove,
        || Ok(steam::key::remove_key(paths, &*keyring())?),
        |key| {
            let install = steam::active_for(paths, global)
                .ok_or_else(|| anyhow::anyhow!(tr!("import-steam-not-found")))?;
            let api = SteamApi::from_env().map_err(|error| Message::top_error(&error))?;
            owned::check_key(&api, &install, key).map_err(|error| {
                let said = Message::top_error(&error);
                language::told(move || {
                    language::message(&said)
                        .within(|error| tr!("import-steam-key-check-failed", error = error))
                })
            })
        },
        |key| Ok(steam::key::save_key(paths, &*keyring(), key)?),
    )?;
    Ok(ExitCode::SUCCESS)
}

fn review<I: Input, W: Write>(plan: &Plan, fetch: bool, out: &mut Prompt<I, W>) -> io::Result<()> {
    let labels = [
        tr!("steam-review-game"),
        tr!("steam-review-state"),
        tr!("steam-review-size"),
        tr!("steam-review-launcher"),
        tr!("steam-review-tags"),
        tr!("steam-review-desktop"),
        tr!("steam-review-art"),
    ];
    let width = text::widest(labels.iter().map(String::as_str));
    let [game, state, size, launcher, tags, desktop, art] = labels;
    let row = |label: &str, value: &str| format!("  {}  {value}", text::pad(label, width));
    out.say(tr!("steam-review-title", name = plan.name()))?;
    out.say(row(
        &game,
        &tr!(
            "steam-review-game-value",
            title = plan.title(),
            app_id = plan.app_id()
        ),
    ))?;
    if plan.state() == InstallState::NotInstalled {
        out.say(row(&state, &tr!("install-not-installed")))?;
    } else {
        out.say(row(&size, &style::size(plan.size_on_disk())))?;
    }
    out.say(row(&launcher, "Steam"))?;
    // The tag is saved as is.
    out.say(row(&tags, "game"))?;
    out.say(row(&desktop, &tr!("steam-review-off")))?;
    out.say(row(
        &art,
        &if fetch {
            tr!("steam-review-art-fetch")
        } else {
            tr!("steam-review-art-cache")
        },
    ))
}

fn art_key(paths: &Paths, global: &GlobalConfig, wanted: bool) -> Option<Key> {
    if !wanted || global.art.fetch.kinds().is_empty() {
        return None;
    }
    let check = art::check_key(paths);
    check.print_skip();
    match check {
        KeyCheck::Found(key) => Some(key),
        _ => None,
    }
}

fn apply(
    paths: &Paths,
    global: &GlobalConfig,
    games: OwnedGames<'_>,
    plan: &Plan,
    key: Option<&Key>,
    https: &Lazy<Https>,
    cancel: &Token,
) -> anyhow::Result<()> {
    match steam_import::apply(paths, global, games, plan, cancel)? {
        ApplyOutcome::Imported(applied) => {
            imported(paths, global, plan, &applied, key, &connect(https), cancel)
        }
        ApplyOutcome::AlreadyImported(name) => {
            println!("{}", tr!("import-already", name = name.as_str()));
            Ok(())
        }
    }
}

/// Opens the connection art is fetched over, which a test replaces.
type Connect<'a> = &'a dyn Fn() -> anyhow::Result<Box<dyn Transport>>;

/// One client for every game's art, shared by each connection it opens.
fn connect(https: &Lazy<Https>) -> impl Fn() -> anyhow::Result<Box<dyn Transport>> + '_ {
    move || Ok(Box::new(https.https()?.clone()))
}

/// Reports an imported game, then fetches its art.
fn imported(
    paths: &Paths,
    global: &GlobalConfig,
    plan: &Plan,
    applied: &Applied,
    key: Option<&Key>,
    connect: Connect<'_>,
    cancel: &Token,
) -> anyhow::Result<()> {
    for warning in &applied.warnings {
        eprintln!("{}", language::warning_line(warning));
    }
    println!(
        "{}",
        tr!("import-imported", name = applied.environment.name.as_str())
    );
    if cancel.is_canceled() {
        return Err(Canceled.into());
    }
    if let Some(key) = key {
        fetch_art(paths, global, plan, applied.identity, key, connect, cancel)?;
    }
    Ok(())
}

fn fetch_art(
    paths: &Paths,
    global: &GlobalConfig,
    plan: &Plan,
    identity: Option<EnvironmentIdentity>,
    key: &Key,
    connect: Connect<'_>,
    cancel: &Token,
) -> anyhow::Result<()> {
    if cancel.is_canceled() {
        return Err(Canceled.into());
    }
    let result = (|| {
        let transport = connect()?;
        let api = wineo_core::steamgriddb::Api::new(&*transport, &key.value);
        let app_id = plan
            .app_id()
            .parse()
            .map_err(|_| anyhow::anyhow!(tr!("art-app-id-invalid")))?;
        store_art(
            (paths, plan.name()),
            app_id,
            &global.art.fetch.kinds(),
            &api,
            identity,
            &mut crate::output::stderr(),
        );
        Ok::<(), anyhow::Error>(())
    })();
    if let Err(error) = result {
        eprintln!("{}", steamgriddb_failed(&Message::of(&error)));
    }
    if cancel.is_canceled() {
        return Err(Canceled.into());
    }
    Ok(())
}

/// Fetches the art Steam didn't have cached into `name`, which has to still
/// be the environment `identity` is, the identity its import returned, or
/// without one, the one acquired here. Whatever couldn't be fetched is a
/// warning on `err`, and a replaced environment is one line however many
/// kinds it stopped.
fn store_art(
    (paths, name): (&Paths, &str),
    app_id: u64,
    kinds: &[wineo_core::art::Kind],
    api: &wineo_core::steamgriddb::Api,
    identity: Option<EnvironmentIdentity>,
    err: &mut dyn Write,
) {
    let identity =
        match identity.map_or_else(|| EnvironmentIdentity::acquire_existing(paths, name), Ok) {
            Ok(identity) => identity,
            Err(error) => {
                let _ = writeln!(err, "{}", steamgriddb_failed(&Message::top_error(&error)));
                return;
            }
        };
    let language = wineo_core::steamgriddb::language(|var| std::env::var_os(var));
    let results =
        wineo_core::art_fetch::fetch_steam(paths, name, app_id, api, &language, kinds, identity);
    let mut changed = false;
    match results {
        Ok(results) => {
            for (kind, fetched) in results {
                match fetched {
                    Err(error) if art::environment_changed(&error) => changed = true,
                    Err(error) => {
                        let line = tr!(
                            "warning-line",
                            message = language::error(&error).within(|error| tr!(
                                "import-steam-kind-art-failed",
                                kind = kind.to_string(),
                                error = error
                            ))
                        );
                        let _ = writeln!(err, "{line}");
                    }
                    Ok(_) => {}
                }
            }
        }
        Err(error) if art::environment_changed(&error) => changed = true,
        Err(error) => {
            let _ = writeln!(err, "{}", steamgriddb_failed(&Message::of(&error)));
        }
    }
    if changed {
        art::warn_failed(
            &wineo_core::Error::ArtEnvironmentChanged(name.to_owned()).into(),
            err,
        );
    }
}

/// The unstyled warning for art that couldn't be fetched at all.
fn steamgriddb_failed(error: &Message) -> String {
    tr!(
        "warning-line",
        message =
            language::message(error).within(|error| tr!("import-steam-art-failed", error = error))
    )
}

fn bulk(paths: &Paths, global: &GlobalConfig, args: &Args) -> anyhow::Result<ExitCode> {
    anyhow::ensure!(
        args.dry_run || args.yes || prompt::interactive(),
        tr!("import-steam-bulk-needs-terminal")
    );
    // One fetch for the whole run. Without the owned games, only installed
    // ones are imported.
    let data = if args.owned {
        let data = Data::load(paths, global, args.refresh, !args.dry_run)?;
        match &data {
            Data::NoKey => anyhow::bail!(tr!("import-steam-needs-key")),
            other => other.require()?,
        }
        data.warn();
        data
    } else {
        Data::Unloaded
    };
    let games = data.games();
    let key = art_key(paths, global, args.art);
    let mut out = Prompt::new(NoInput, crate::output::stdout());
    let wanted = steam_import::listing(paths, global, games)?
        .into_iter()
        .map(|entry| Wanted {
            app_id: entry.app_id,
            title: entry.title,
            imported_as: entry.imported_as,
        });
    let batch = steam_import::plan_batch(paths, global, games, wanted, None, |planned| {
        match planned {
            Planned::Ready(plan) => review(plan, key.is_some(), &mut out)?,
            Planned::AlreadyImported(name) => {
                println!("{}", tr!("import-already", name = name.to_string()))
            }
        }
        Ok(())
    })?;
    let report =
        if args.dry_run {
            println!("{}", tr!("import-dry-run"));
            BatchReport::from(batch)
        } else if batch.ready.is_empty() {
            BatchReport::from(batch)
        } else {
            if !args.yes {
                let mut out = prompt::terminal()?;
                let question = tr!("steam-bulk-import", count = batch.ready.len());
                match out.confirm(&question, true)? {
                    Reply::Value(true) => {}
                    _ => return Err(Canceled.into()),
                }
            }
            let cancellation = Cancellation::new()?;
            let cancel = &cancellation.token;
            // One client for every game's art, not one per game.
            let https = Lazy::new();
            let report =
                steam_import::apply_batch(paths, global, games, batch, cancel, |applying| {
                    match applying {
                        Applying::Starting(_) => Ok(()),
                        Applying::Imported(plan, applied) => imported(
                            paths,
                            global,
                            plan,
                            applied,
                            key.as_ref(),
                            &connect(&https),
                            cancel,
                        ),
                        Applying::AlreadyImported(name) => {
                            println!("{}", tr!("import-already", name = name.to_string()));
                            Ok(())
                        }
                    }
                })?;
            if report.canceled {
                return Err(Canceled.into());
            }
            report
        };
    for failure in &report.failures {
        eprintln!(
            "{}",
            language::message(&failure.reason).within(|reason| tr!(
                "import-failed",
                name = failure.app_id.as_str(),
                reason = reason
            ))
        );
    }
    if !args.dry_run {
        println!(
            "{}",
            tr!(
                "import-imported-summary",
                done = report.done.len(),
                total = report.total
            )
        );
        if !report.already.is_empty() {
            println!(
                "{}",
                tr!(
                    "import-already-summary",
                    count = report.already.len(),
                    names = language::list(&report.already)
                )
            );
        }
        if !report.failures.is_empty() {
            let names: Vec<_> = report
                .failures
                .iter()
                .map(|failure| failure.name.as_str())
                .collect();
            println!(
                "{}",
                tr!(
                    "import-failed-summary",
                    count = report.failures.len(),
                    names = language::list(&names)
                )
            );
        }
    }
    Ok(if report.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Game,
    Name,
    Confirm,
}

fn guided<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    args: &Args,
    out: &mut Prompt<I, W>,
    first_question: bool,
) -> anyhow::Result<ExitCode> {
    let data = Data::load(paths, global, args.refresh, true)?;
    let games = data.games();
    let entries: Vec<_> = steam_import::listing(paths, global, games)?
        .into_iter()
        .filter(|entry| {
            entry.imported_as.is_none() && !matches!(entry.state, EntryState::Unreadable(_))
        })
        .collect();
    data.notes(true);
    anyhow::ensure!(!entries.is_empty(), tr!("import-steam-none"));
    let choices = numbered(entries.iter().map(|entry| {
        let title = entry.title.as_deref().unwrap_or("-");
        let label = if entry.state == EntryState::NotInstalled {
            tr!(
                "steam-choice-not-installed",
                title = title,
                app_id = entry.app_id.as_str()
            )
        } else {
            format!("{title} ({})", entry.app_id)
        };
        (label, entry.app_id.clone())
    }));
    let mut step = Step::Game;
    let mut game = String::new();
    let mut name = args.name.clone();
    loop {
        out.set_first_question(step == Step::Game && first_question);
        match step {
            Step::Game => match out.choose(
                &tr!("steam-which-game"),
                &tr!("heroic-game-label"),
                &choices,
                None,
                true,
            )? {
                Reply::Value(value) => {
                    game = value;
                    name = args.name.clone();
                    step = Step::Name;
                }
                Reply::Back if first_question => return Err(Canceled.into()),
                Reply::Back => return Err(ReturnToSourceMenu.into()),
            },
            Step::Name => {
                let entry = entries.iter().find(|entry| entry.app_id == game).unwrap();
                let default = wineo_core::heroic_import::default_name(
                    entry.title.as_deref().unwrap_or(""),
                    None,
                );
                match out.text(
                    &tr!("heroic-edit-name"),
                    Some(name.as_deref().unwrap_or(&default)),
                    |value| {
                        steam_import::plan(paths, global, games, &game, Some(value))
                            .map(|_| value.to_owned())
                            .map_err(|error| language::message(&Message::top(&error)).whole())
                    },
                )? {
                    Reply::Value(value) => {
                        name = Some(value);
                        step = Step::Confirm;
                    }
                    Reply::Back => step = Step::Game,
                }
            }
            Step::Confirm => {
                let plan = match steam_import::plan(paths, global, games, &game, name.as_deref())? {
                    PlanOutcome::Ready(plan) => plan,
                    PlanOutcome::AlreadyImported(name) => {
                        out.say(tr!("import-already", name = name.as_str()))?;
                        return Ok(ExitCode::SUCCESS);
                    }
                };
                let key = art_key(paths, global, args.art);
                review(&plan, key.is_some(), out)?;
                out.confirm_hint(true)?;
                match out.confirm(&tr!("steam-import-it"), true)? {
                    Reply::Back => step = Step::Name,
                    Reply::Value(false) => return Err(Canceled.into()),
                    Reply::Value(true) => {
                        let cancellation = Cancellation::new()?;
                        apply(
                            paths,
                            global,
                            games,
                            &plan,
                            key.as_ref(),
                            &Lazy::new(),
                            &cancellation.token,
                        )?;
                        return Ok(ExitCode::SUCCESS);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
