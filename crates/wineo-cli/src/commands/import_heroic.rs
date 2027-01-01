use anyhow::bail;
use std::io::{self, Write};
use std::process::ExitCode;
use wineo_core::config::{Arch, GlobalConfig};
use wineo_core::heroic::{
    EXTERNAL_FILES_FIELD, HeroicGameKind, HeroicIssue, HeroicOrigin, HeroicRunnerKind, HeroicSource,
};
use wineo_core::heroic_import::{
    self, GamePlan, Options, Playtime, Policy, Registered, apply, blocker, inspect_copyable_runner,
    listing, plan_game, write_import_log,
};
use wineo_core::paths::Paths;
use wineo_core::steamgriddb::Key;
use wineo_core::text::Message;

use super::art::{Access, AutoFetch, KeyCheck, Pick};
use super::desktop;
use super::external_runners;
use super::import::{ReturnToSourceMenu, finish_guided};
use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::picker;
use crate::prompt::{self, Canceled, Input, NoInput, Prompt, Reply, Terminal, numbered};
use crate::style;

mod bulk;
mod dry_run;
mod native;
mod review;
mod runner;
mod summary;

use bulk::run_all;
use review::{ReviewContext, final_review, reject_unresolved, review_settings};
pub(crate) use runner::{ChosenRunner, ensure_components_available, pick_runner};
use summary::{final_facts_text, show_game_summary};

#[derive(clap::Args, Default)]
pub struct Args {
    /// Read Heroic's config from this directory
    #[arg(long, value_hint = clap::ValueHint::DirPath)]
    pub config_dir: Option<String>,
    /// List Heroic sideload candidates without prompting
    #[arg(long)]
    pub list: bool,
    /// Heroic game id
    #[arg(long)]
    pub game: Option<String>,
    /// Name for the new environment
    #[arg(short, long)]
    pub name: Option<String>,
    /// Installed runner or runner-family alias
    #[arg(long)]
    pub runner: Option<String>,
    /// Keep the Heroic prefix at its original location
    #[arg(long, conflicts_with = "dir")]
    pub adopt: bool,
    /// Copy destination, defaults to the configured prefix root, or DIR/prefixes with --portable
    #[arg(long, value_hint = clap::ValueHint::DirPath)]
    pub dir: Option<String>,
    /// Resolve a missing registry architecture marker
    #[arg(long)]
    pub arch: Option<Arch>,
    /// Create a desktop entry, named after the Heroic title
    #[arg(short, long)]
    pub desktop: bool,
    /// Review and edit choices even when flags supply all required values
    #[arg(long)]
    pub interactive: bool,
    /// Import every importable Heroic sideload at once
    #[arg(long, conflicts_with_all = ["game", "name", "list", "dir", "interactive"])]
    pub all: bool,
    /// Skip the confirmation and allow running without a terminal
    #[arg(short, long)]
    pub yes: bool,
    /// Fetch art from SteamGridDB, searching the Heroic title
    #[arg(long)]
    pub art: bool,
    /// Review the import without changing anything
    #[arg(long, conflicts_with_all = ["interactive", "list"])]
    pub dry_run: bool,
}

impl Args {
    /// Whether a flag answers part of the guided import, which marks a
    /// scripted run that never gets the one-time runner question. Choosing
    /// the config folder, listing, and forcing the review don't answer one.
    fn answers_questions(&self) -> bool {
        self.game.is_some()
            || self.name.is_some()
            || self.runner.is_some()
            || self.adopt
            || self.dir.is_some()
            || self.arch.is_some()
            || self.desktop
            || self.art
            || self.yes
    }
}

/// Whether to fetch SteamGridDB art once the import is registered, and the
/// search for it. Kept apart from `HeroicImport` like `DesktopChoice`.
struct ArtChoice {
    /// Art can only be turned on when a key was found.
    key: Option<Key>,
    enabled: bool,
    term: String,
}

impl ArtChoice {
    fn off() -> Self {
        Self {
            key: None,
            enabled: false,
            term: String::new(),
        }
    }

    /// On when the check found a key.
    fn checked(check: KeyCheck, term: &str) -> Self {
        let key = match check {
            KeyCheck::Found(key) => Some(key),
            KeyCheck::Missing | KeyCheck::Failed(_) => None,
        };
        Self {
            enabled: key.is_some(),
            key,
            term: term.to_owned(),
        }
    }

    fn display(&self) -> String {
        if self.enabled {
            tr!("wizard-review-art", term = self.term.as_str())
        } else {
            tr!("wizard-none")
        }
    }

    /// The import log's line, which stays English like the rest of the log.
    fn log_line(&self) -> String {
        if self.enabled {
            format!(
                "  art: fetch from SteamGridDB, searching \"{}\"\n",
                self.term
            )
        } else {
            "  art: none\n".to_owned()
        }
    }
}

/// Checks for a key once, before the review, saying why art is off without one.
fn review_art<I: Input, W: Write>(
    global: &GlobalConfig,
    access: &Access,
    prompt: &mut Prompt<I, W>,
    title: &str,
) -> io::Result<ArtChoice> {
    if global.art.fetch.kinds().is_empty() {
        return Ok(ArtChoice::off());
    }
    let check = (access.check_key)();
    if let Some(line) = check.skip_line() {
        prompt.say(line)?;
    }
    Ok(ArtChoice::checked(check, title))
}

/// Fetches art for a registered import, into the environment its
/// registration returned the identity of. Callers run it before the desktop
/// reconcile, so the entry has the art icon from the start. Only a canceled
/// pick list is an error.
fn fetch_art<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    access: &Access,
    registered: &Registered,
    art: &ArtChoice,
    pick: Pick<I, W>,
    err: &mut dyn Write,
) -> Result<(), Canceled> {
    let Some(key) = art.key.as_ref().filter(|_| art.enabled) else {
        return Ok(());
    };
    let request = AutoFetch {
        env: &registered.environment.name,
        term: &art.term,
        kinds: global.art.fetch,
    };
    access.fetch(paths, key, &request, registered.identity, pick, err)
}

pub fn run(
    paths: &Paths,
    args: Args,
    verbose: bool,
    first_question: bool,
) -> anyhow::Result<ExitCode> {
    let access = Access::steamgriddb(paths);
    run_with_access(paths, args, verbose, &access, first_question)
}

fn run_with_access(
    paths: &Paths,
    args: Args,
    verbose: bool,
    access: &Access,
    first_question: bool,
) -> anyhow::Result<ExitCode> {
    let return_to_source_menu = !first_question;
    if args.desktop {
        wineo_core::desktop::supported(paths)?;
    }
    let global = GlobalConfig::load(paths)?;
    if args.list {
        let sources = sources(paths, args.config_dir.as_deref())?;
        for (index, source) in sources.iter().enumerate() {
            if index > 0 {
                println!();
            }
            list(paths, &global, source)?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    if args.all {
        return match run_all(paths, &global, access, args, verbose) {
            Ok(code) => Ok(code),
            Err(error) if cancel::prompted(&error) => {
                eprintln!("{}", tr!("import-canceled"));
                Ok(cancel::exit_code())
            }
            Err(error) => Err(error),
        };
    }
    if !args.interactive
        && let (Some(game), Some(_)) = (&args.game, &args.name)
    {
        let source = source(paths, args.config_dir.as_deref())?;
        let is_native = source
            .list_candidates()?
            .candidates
            .iter()
            .any(|candidate| candidate.id == *game && candidate.kind == HeroicGameKind::Native);
        if is_native {
            return native::direct(paths, &global, access, &source, &args);
        }
    }
    let needs_guided =
        args.interactive || args.game.is_none() || args.name.is_none() || args.runner.is_none();
    if !needs_guided {
        let source = source(paths, args.config_dir.as_deref())?;
        let game_id = args.game.as_deref().unwrap();
        let name = args.name.clone().unwrap();
        let runner_name = args.runner.clone().unwrap();
        let mut plan = plan_game(
            paths,
            &global,
            &source,
            game_id,
            &runner_name,
            plan_options(paths, &args, Some(name))?,
        )?;
        plan.check_builds(paths, &global)?;
        plan.set_desktop_enabled(args.desktop);
        let art = if !args.dry_run && args.art && !global.art.fetch.kinds().is_empty() {
            let check = (access.check_key)();
            check.print_skip();
            ArtChoice::checked(check, &plan.resolved().title)
        } else {
            ArtChoice::off()
        };
        let mut output = Prompt::new(NoInput, crate::output::stdout());
        show_game_summary(&mut output, paths, plan.resolved(), verbose)?;
        let ctx = ReviewContext {
            paths,
            global: &global,
            source: &source,
            verbose,
        };
        output.say(final_facts_text(&ctx, &plan, verbose))?;
        plan.resolve(Policy::Strict);
        reject_unresolved(&plan)?;
        if args.dry_run {
            super::import::check_review(paths, &global, plan.request(), plan.inspection())?;
            if args.art {
                access.review(
                    &plan.heroic().title,
                    global.art.fetch,
                    &mut crate::output::stdout(),
                    &mut crate::output::stderr(),
                );
            }
            println!("{}", tr!("import-dry-run"));
            return Ok(ExitCode::SUCCESS);
        }
        let log_body = verbose.then(|| plan.log_text(&global, &source) + &art.log_line());
        let registered = match apply_plan(paths, &global, &source, &plan) {
            Ok(registered) => registered,
            Err(error) if cancel::prompted(&error) => {
                eprintln!("{}", tr!("import-canceled"));
                return Ok(cancel::exit_code());
            }
            Err(error) => return Err(error),
        };
        report_playtime(&registered.playtime);
        for warning in &registered.warnings {
            eprintln!("{}", language::warning_line(warning));
        }
        let environment = &registered.environment;
        let mut prompt = (art.enabled && prompt::interactive())
            .then(|| Terminal::open().ok())
            .flatten()
            .map(|input| Prompt::new(input, crate::output::stdout()));
        let mut stdout = crate::output::stdout();
        let pick = match &mut prompt {
            Some(prompt) => Pick::Ask(prompt),
            None => Pick::Top(&mut stdout),
        };
        let fetched = fetch_art(
            paths,
            &global,
            access,
            &registered,
            &art,
            pick,
            &mut crate::output::stderr(),
        );
        drop(prompt);
        finish_registered(paths, &global, &registered)?;
        if fetched.is_err() {
            let name = &environment.name;
            eprintln!(
                "{}",
                tr!("import-heroic-canceled-kept", name = name.as_str())
            );
            return Ok(cancel::exit_code());
        }
        println!(
            "{}",
            tr!("import-heroic-imported", name = environment.name.as_str())
        );
        if let Some(body) = log_body {
            print_log_path(paths, &environment.name, &body);
        }
        return Ok(ExitCode::SUCCESS);
    }
    if !args.dry_run
        && !prompt::interactive()
        && args.runner.is_none()
        && let Some(game) = args.game.as_deref()
    {
        let source = source(paths, args.config_dir.as_deref())?;
        let imported = source.inspect(game)?;
        if imported.runner.source.is_some()
            && let Err(error) = inspect_copyable_runner(&imported)
        {
            let said = Message::of(&error);
            return Err(language::told(move || {
                language::message(&said)
                    .within(|error| tr!("import-heroic-runner-not-copyable", error = error))
            }));
        }
    }
    anyhow::ensure!(
        !args.dry_run && prompt::interactive(),
        tr!("import-heroic-needs-terminal")
    );
    let mut prompt = Prompt::new(Terminal::open()?, crate::output::stdout())
        .with_color(style::stdout_enabled())
        .with_first_question(first_question);
    let result = source_guided(
        paths,
        args.config_dir.as_deref(),
        &mut prompt,
        return_to_source_menu,
    )
    .and_then(|source| guided(paths, &global, access, source, args, &mut prompt, verbose));
    match result {
        Ok(code) => Ok(code),
        Err(error) if cancel::prompted(&error) => {
            eprintln!("{}", tr!("import-canceled"));
            Ok(cancel::exit_code())
        }
        Err(error) => Err(error),
    }
}

fn sources(paths: &Paths, explicit: Option<&str>) -> anyhow::Result<Vec<HeroicSource>> {
    let sources = heroic_import::sources(paths, explicit)?;
    anyhow::ensure!(!sources.is_empty(), tr!("import-heroic-no-config"));
    Ok(sources)
}

fn source(paths: &Paths, explicit: Option<&str>) -> anyhow::Result<HeroicSource> {
    let sources = sources(paths, explicit)?;
    if sources.len() > 1 {
        bail!(tr!("import-heroic-several-configs"));
    }
    Ok(sources.into_iter().next().unwrap())
}

struct GuidedSource {
    source: HeroicSource,
    return_to_source_menu: bool,
}

fn source_guided<I: Input, W: Write>(
    paths: &Paths,
    explicit: Option<&str>,
    prompt: &mut Prompt<I, W>,
    return_to_source_menu: bool,
) -> anyhow::Result<GuidedSource> {
    let sources = sources(paths, explicit)?;
    if sources.len() == 1 {
        return Ok(GuidedSource {
            source: sources.into_iter().next().unwrap(),
            return_to_source_menu,
        });
    }
    let choices = numbered(sources.iter().map(|source| {
        (
            format!(
                "{}: {}",
                origin_word(source.origin()),
                source.config_dir().display()
            ),
            source.clone(),
        )
    }));
    match prompt.choose(
        &tr!("heroic-which-config"),
        &tr!("import-where-label"),
        &choices,
        Some("1"),
        true,
    )? {
        Reply::Value(source) => Ok(GuidedSource {
            source,
            return_to_source_menu,
        }),
        Reply::Back if return_to_source_menu => Err(ReturnToSourceMenu.into()),
        Reply::Back => Err(anyhow::anyhow!(Canceled)),
    }
}

fn origin_word(origin: HeroicOrigin) -> String {
    match origin {
        HeroicOrigin::Native => tr!("import-heroic-origin-native"),
        HeroicOrigin::Flatpak => "Flatpak".to_owned(),
        HeroicOrigin::Explicit => tr!("import-heroic-origin-explicit"),
    }
}

fn game_word(kind: HeroicGameKind) -> String {
    match kind {
        HeroicGameKind::Windows => "Windows".to_owned(),
        HeroicGameKind::Native => tr!("import-heroic-kind-native"),
        HeroicGameKind::Browser => tr!("import-heroic-kind-browser"),
        HeroicGameKind::Unknown => tr!("import-heroic-kind-unknown"),
    }
}

fn runner_word(kind: HeroicRunnerKind) -> String {
    match kind {
        HeroicRunnerKind::Wine => "Wine".to_owned(),
        HeroicRunnerKind::Proton => "Proton".to_owned(),
        HeroicRunnerKind::System => tr!("import-heroic-kind-system"),
        HeroicRunnerKind::Unknown => tr!("import-heroic-kind-unknown"),
    }
}

fn list(paths: &Paths, global: &GlobalConfig, source: &HeroicSource) -> anyhow::Result<()> {
    let listing = listing(paths, global, source)?;
    println!(
        "{}",
        tr!(
            "import-heroic-source",
            path = source.config_dir().display().to_string(),
            origin = origin_word(source.origin())
        )
    );
    for issue in &listing.issues {
        print_issue(|| tr!("import-heroic-label-source"), issue);
    }
    for candidate in listing.candidates {
        println!(
            "{}  {}  {}",
            candidate.id,
            candidate.title,
            game_word(candidate.kind)
        );
        if candidate.kind == HeroicGameKind::Native {
            native::list_lines(&candidate);
            continue;
        }
        if let Some(prefix) = candidate.prefix {
            println!(
                "{}",
                tr!(
                    "import-heroic-list-prefix",
                    path = prefix.display().to_string()
                )
            );
        }
        if let Some(runner) = candidate.runner {
            println!(
                "{}",
                tr!(
                    "import-heroic-list-runner",
                    runner = runner.name.as_str(),
                    kind = runner_word(runner.kind)
                )
            );
        }
        for issue in candidate.issues {
            print_issue(|| format!("  {}", tr!("import-heroic-label-issue")), &issue);
        }
    }
    Ok(())
}

fn guided<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    access: &Access,
    source: GuidedSource,
    args: Args,
    prompt: &mut Prompt<I, W>,
    verbose: bool,
) -> anyhow::Result<ExitCode> {
    let GuidedSource {
        source,
        return_to_source_menu,
    } = source;
    let listing = listing(paths, global, &source)?;
    let candidates: Vec<_> = listing
        .candidates
        .iter()
        .filter(|candidate| blocker(candidate).is_none())
        .cloned()
        .collect();
    anyhow::ensure!(
        !candidates.is_empty(),
        tr!(
            "import-heroic-no-sideloads",
            path = source.config_dir().display().to_string()
        )
    );
    let game = if let Some(game) = args.game.clone() {
        candidates
            .iter()
            .find(|candidate| candidate.id == game)
            .cloned()
            .ok_or_else(|| {
                anyhow::anyhow!(tr!("import-heroic-not-importable", game = game.as_str()))
            })?
    } else {
        let choices = numbered(candidates.iter().map(|candidate| {
            (
                format!("{} ({})", candidate.title, candidate.id),
                candidate.id.clone(),
            )
        }));
        let Reply::Value(game_id) = prompt.choose(
            &tr!("heroic-which-game"),
            &tr!("heroic-game-label"),
            &choices,
            None,
            true,
        )?
        else {
            return if return_to_source_menu {
                Err(ReturnToSourceMenu.into())
            } else {
                Err(Canceled.into())
            };
        };
        candidates
            .into_iter()
            .find(|candidate| candidate.id == game_id)
            .unwrap()
    };
    if game.kind == HeroicGameKind::Native {
        return native::guided(paths, global, access, &source, &game, &args, prompt);
    }
    let (imported, shared) = source.inspect_with_shared_prefix(&game.id)?;
    show_game_summary(prompt, paths, &imported, verbose)?;

    let suggested_name =
        wineo_core::targets::suggest_name(&imported.title, &imported.exe.to_string_lossy());
    let name_default = args.name.as_deref().unwrap_or(&suggested_name);
    let name = match prompt.text(&tr!("heroic-edit-name"), Some(name_default), |value| {
        if let Some(problem) = picker::name_problem(value) {
            Err(problem)
        } else {
            Ok(value.to_owned())
        }
    })? {
        Reply::Value(value) => value,
        Reply::Back => return Err(Canceled.into()),
    };

    // Asking here, before the suggestion, lets Heroic's own build be used in
    // place.
    let reloaded;
    let global = if !args.answers_questions() && external_runners::due(paths, global) {
        match external_runners::offer(prompt, paths)? {
            Reply::Value(_) => {
                reloaded = GlobalConfig::load(paths)?;
                &reloaded
            }
            Reply::Back => return Err(Canceled.into()),
        }
    } else {
        global
    };

    let chosen = pick_runner(
        paths,
        global,
        &imported,
        args.runner.as_deref(),
        prompt,
        verbose,
    )?;
    let mut plan = GamePlan::new(
        paths,
        global,
        imported,
        shared,
        &chosen.name,
        plan_options(paths, &args, Some(name))?,
    )?;
    plan.set_runner_dependencies(chosen.dependencies);
    ensure_components_available(paths, global, &plan, prompt)?;
    review_settings(prompt, &mut plan)?;
    if !args.adopt && args.dir.is_none() {
        match prompt.choose(
            &tr!("heroic-mode-question"),
            &tr!("import-mode-label"),
            &numbered([
                (tr!("heroic-mode-copy"), false),
                (tr!("heroic-mode-adopt"), true),
            ]),
            Some("1"),
            true,
        )? {
            Reply::Value(true) => plan.set_adopt(),
            Reply::Value(false) => {}
            Reply::Back => return Err(Canceled.into()),
        }
    }
    plan.set_desktop_enabled(paths.portable_root().is_none());
    let mut art = review_art(global, access, prompt, &plan.resolved().title)?;
    let ctx = ReviewContext {
        paths,
        global,
        source: &source,
        verbose,
    };
    final_review(&ctx, &mut plan, &mut art, prompt)?;
    let log_body = verbose.then(|| plan.log_text(global, &source) + &art.log_line());
    let registered = apply_plan(paths, global, &source, &plan)?;
    report_playtime(&registered.playtime);
    for warning in &registered.warnings {
        eprintln!("{}", language::warning_line(warning));
    }
    let environment = &registered.environment;
    let fetched = fetch_art(
        paths,
        global,
        access,
        &registered,
        &art,
        Pick::Ask(prompt),
        &mut crate::output::stderr(),
    );
    finish_registered(paths, global, &registered)?;
    if fetched.is_err() {
        prompt.say(tr!("import-kept", name = environment.name.as_str()))?;
        return Err(Canceled.into());
    }
    if let Some(body) = log_body {
        print_log_path(paths, &environment.name, &body);
    }
    finish_guided(paths, global, environment, prompt)
}

/// Applies `plan`, stopping cleanly when a signal asks it to.
fn apply_plan(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    plan: &GamePlan,
) -> anyhow::Result<Registered> {
    let cancellation = Cancellation::new()?;
    apply_plan_with_cancellation(paths, global, source, plan, &cancellation)
}

fn apply_plan_with_cancellation(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    plan: &GamePlan,
    cancellation: &Cancellation,
) -> anyhow::Result<Registered> {
    let result = apply(
        paths,
        global,
        source,
        plan,
        &cancellation.token,
        super::transfer::copy_progress(),
    );
    // A completed registration is retained even if cancellation arrives at the end.
    match result {
        Ok(registered) => Ok(registered),
        Err(error) => cancellation.result(Err(error)),
    }
}

/// Says what went wrong with carrying over Heroic's playtime, if anything.
pub(super) fn report_playtime(playtime: &Playtime) {
    match playtime {
        Playtime::None | Playtime::Imported => {}
        Playtime::Unreadable(reason) => {
            let line = language::message(reason).within(|reason| {
                tr!(
                    "warning-line",
                    message = tr!("import-heroic-playtime-unreadable", reason = reason)
                )
            });
            eprintln!("{line}");
        }
        Playtime::NotRecorded(reason) => {
            let line = language::message(reason).within(|reason| {
                tr!(
                    "warning-line",
                    message = tr!("import-heroic-playtime-not-recorded", reason = reason)
                )
            });
            eprintln!("{line}");
        }
    }
}

/// Writes the desktop entries for a registered import, and says what changed.
pub(super) fn finish_registered(
    paths: &Paths,
    global: &GlobalConfig,
    registered: &Registered,
) -> anyhow::Result<()> {
    for change in registered.finish(paths, global)? {
        eprintln!(
            "{}",
            desktop::describe(&change, &registered.environment.name)
        );
    }
    Ok(())
}

fn plan_options(paths: &Paths, args: &Args, name: Option<String>) -> anyhow::Result<Options> {
    Ok(Options {
        name,
        adopt: args.adopt,
        destination: if args.adopt {
            None
        } else {
            args.dir
                .as_deref()
                .map(|dir| paths.absolute(dir))
                .transpose()?
        },
        arch: args.arch,
    })
}

/// A setting's name is Heroic's own and stays as it is.
fn field_label(field: &str) -> String {
    match field {
        EXTERNAL_FILES_FIELD => tr!("heroic-label-external-files"),
        field => field.to_owned(),
    }
}

fn print_issue(prefix: impl Fn() -> String, issue: &HeroicIssue) {
    let line = language::as_one(|| issue_line(&prefix(), issue));
    eprintln!("{}", line.whole());
}

fn issue_line(prefix: &str, issue: &HeroicIssue) -> String {
    format!(
        "{prefix}: {}{}",
        issue
            .field
            .as_deref()
            .map(|field| format!("{}: ", field_label(field)))
            .unwrap_or_default(),
        language::message(&issue.message).whole()
    )
}

fn print_log_path(paths: &Paths, name: &str, body: &str) {
    match write_import_log(paths, name, body) {
        Ok(path) => println!(
            "{}",
            tr!("import-heroic-log", path = style::path(paths, &path))
        ),
        Err(error) => eprintln!(
            "{}",
            tr!(
                "warning-line",
                message = language::error(&error)
                    .within(|error| tr!("import-heroic-log-failed", error = error))
            )
        ),
    }
}

/// Test helpers shared with `native`'s tests.
#[cfg(test)]
mod test_access {
    use super::{Access, KeyCheck};
    use crate::commands::art::fake::Fake;
    use wineo_core::steamgriddb::{Key, KeySource};

    fn key_check(found: bool) -> KeyCheck {
        if found {
            KeyCheck::Found(Key {
                value: "k".into(),
                source: KeySource::Variable,
            })
        } else {
            KeyCheck::Missing
        }
    }

    /// An access whose key check answers `found` and counts its calls, and
    /// whose SteamGridDB is `fake`.
    pub(super) fn access<'a>(
        found: bool,
        lookups: &'a std::cell::Cell<usize>,
        fake: Fake,
    ) -> Access<'a> {
        Access {
            check_key: Box::new(move || {
                lookups.set(lookups.get() + 1);
                key_check(found)
            }),
            key_saved: Box::new(|| unreachable!("only guided `new` asks this")),
            transport: Box::new(move || Ok(Box::new(fake.clone()))),
        }
    }
}

#[cfg(test)]
mod tests;
