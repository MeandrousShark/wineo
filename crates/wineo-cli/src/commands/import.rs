use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use wineo_core::config::{Arch, GlobalConfig};
use wineo_core::environment::Environment;
use wineo_core::import::{self, ImportRequest, ImportedSettings, Inspection};
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;

use super::transfer::{self, Cancellation};
use super::{
    download, external_runners, import_epic, import_gog, import_heroic, import_roms, import_steam,
    setup,
};
use crate::cancel;
use crate::language::tr;
use crate::picker;
use crate::prompt::{self, Canceled, Choice, Input, NoInput, Prompt, Reply, Terminal, numbered};

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    source: Option<Source>,
}

#[derive(clap::Subcommand)]
enum Source {
    /// Copy or adopt an existing Wine or Proton prefix
    Prefix(PrefixArgs),
    /// Import a manually added Heroic game
    Heroic(import_heroic::Args),
    /// Import a Steam game, installed or owned
    Steam(import_steam::Args),
    /// Log in to GOG, list your games, install them, or migrate the ones Heroic installed
    Gog(import_gog::Args),
    /// Log in to Epic, list your games, and install them
    Epic(import_epic::Args),
    /// Import emulated games from a folder of ROMs, or one game's file
    Roms(import_roms::Args),
}

/// The entries of "Import from where?".
#[derive(Clone, Copy)]
enum Menu {
    Prefix,
    Heroic,
    Steam,
    Gog,
    Epic,
    Roms,
}

#[derive(clap::Args, Default)]
struct PrefixArgs {
    /// Prefix directory, or a Proton compatdata directory
    #[arg(value_hint = clap::ValueHint::DirPath)]
    source: Option<String>,
    /// Name for the new environment
    #[arg(short, long)]
    name: Option<String>,
    /// Installed runner or runner-family alias
    #[arg(long)]
    runner: Option<String>,
    /// Keep the prefix at its original location instead of copying it
    #[arg(long, conflicts_with = "dir")]
    adopt: bool,
    /// Copy destination, defaults to the configured prefix root, or DIR/prefixes with --portable
    #[arg(long, value_hint = clap::ValueHint::DirPath)]
    dir: Option<String>,
    /// Resolve a missing registry architecture marker
    #[arg(long)]
    arch: Option<Arch>,
    /// Whether it's a game or software; without it a scripted import is software
    #[arg(long = "as", value_enum, value_name = "VALUE")]
    import_as: Option<ImportAs>,
    /// Review and edit choices even when flags supply all required values
    #[arg(long)]
    interactive: bool,
    /// Review the import without changing anything
    #[arg(long, conflicts_with = "interactive")]
    dry_run: bool,
}

/// What `--as` takes: the answer to "Is it a game or software?".
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum ImportAs {
    Game,
    Software,
}

impl ImportAs {
    fn label(self) -> &'static str {
        match self {
            ImportAs::Game => "Game",
            ImportAs::Software => "Software",
        }
    }

    /// Software passes nothing, so its config is what an import always wrote.
    fn settings(self) -> Option<ImportedSettings> {
        match self {
            ImportAs::Game => Some(ImportedSettings {
                tags: vec!["game".to_owned()],
                ..ImportedSettings::default()
            }),
            ImportAs::Software => None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct ReturnToSourceMenu;

impl std::fmt::Display for ReturnToSourceMenu {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("return to the import source menu")
    }
}

impl std::error::Error for ReturnToSourceMenu {}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    match args.source {
        Some(Source::Heroic(args)) => import_heroic::run(paths, args, verbose, true),
        Some(Source::Steam(args)) => import_steam::run(paths, args, true),
        Some(Source::Gog(args)) => import_gog::run(paths, args, verbose, true),
        Some(Source::Epic(args)) => import_epic::run(paths, args),
        Some(Source::Prefix(args)) => prefix(paths, args, verbose, true),
        Some(Source::Roms(args)) => import_roms::run(paths, args, true),
        None => {
            anyhow::ensure!(
                prompt::interactive(),
                "guided import needs a terminal; use `wineo import prefix <path> -n <name> --runner <runner>` or list games with `wineo import heroic --list` or `wineo import steam --list`"
            );
            loop {
                let choice = {
                    let mut prompt = Prompt::new(Terminal::open()?, crate::output::stdout())
                        .with_first_question(true);
                    prompt.choose(
                        "Import from where?",
                        "Source",
                        &numbered([
                            ("An existing prefix".to_owned(), Menu::Prefix),
                            ("A manually added Heroic game".to_owned(), Menu::Heroic),
                            ("A Steam game".to_owned(), Menu::Steam),
                            ("A GOG game".to_owned(), Menu::Gog),
                            ("An Epic game".to_owned(), Menu::Epic),
                            ("Emulated games".to_owned(), Menu::Roms),
                        ]),
                        Some("1"),
                        true,
                    )
                };
                match choice {
                    Ok(Reply::Value(Menu::Prefix)) => {
                        match prefix(paths, PrefixArgs::default(), verbose, false) {
                            Err(error) if error.is::<ReturnToSourceMenu>() => continue,
                            result => return result,
                        }
                    }
                    Ok(Reply::Value(Menu::Heroic)) => {
                        match import_heroic::run(
                            paths,
                            import_heroic::Args::default(),
                            verbose,
                            false,
                        ) {
                            Err(error) if error.is::<ReturnToSourceMenu>() => continue,
                            result => return result,
                        }
                    }
                    Ok(Reply::Value(Menu::Steam)) => {
                        match import_steam::run(paths, import_steam::Args::default(), false) {
                            Err(error) if error.is::<ReturnToSourceMenu>() => continue,
                            result => return result,
                        }
                    }
                    Ok(Reply::Value(Menu::Gog)) => {
                        match import_gog::run(paths, import_gog::Args::default(), verbose, false) {
                            Err(error) if error.is::<ReturnToSourceMenu>() => continue,
                            result => return result,
                        }
                    }
                    Ok(Reply::Value(Menu::Epic)) => {
                        return import_epic::run(paths, import_epic::Args::default());
                    }
                    Ok(Reply::Value(Menu::Roms)) => {
                        match import_roms::run(paths, import_roms::Args::default(), false) {
                            Err(error) if error.is::<ReturnToSourceMenu>() => continue,
                            result => return result,
                        }
                    }
                    Ok(Reply::Back) => {
                        eprintln!("Import canceled");
                        return Ok(cancel::exit_code());
                    }
                    Err(error) if cancel::prompted(&error) => {
                        eprintln!("Import canceled");
                        return Ok(cancel::exit_code());
                    }
                    Err(error) => return Err(error),
                }
            }
        }
    }
}

fn prefix(
    paths: &Paths,
    args: PrefixArgs,
    verbose: bool,
    first_question: bool,
) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    let guided =
        args.interactive || args.name.is_none() || args.runner.is_none() || args.source.is_none();
    if !guided {
        let request = ImportRequest {
            source: paths.absolute(&picker::clean_path(args.source.as_deref().unwrap()))?,
            name: args.name.unwrap(),
            runner: args.runner.unwrap(),
            destination: args
                .dir
                .as_deref()
                .map(|dir| paths.absolute(&picker::clean_path(dir)))
                .transpose()?,
            adopt: args.adopt,
            arch: args.arch,
        };
        let import_as = args.import_as.unwrap_or(ImportAs::Software);
        let runner = Runners::new(paths, &global)?.resolve(&request.runner)?;
        let inspection = import::inspect(&request.source, Some(&runner), request.arch)?;
        print_review(
            paths,
            &global,
            &request,
            &inspection,
            import_as,
            &mut Prompt::new(NoInput, crate::output::stdout()),
            verbose,
        )?;
        if args.dry_run {
            check_review(paths, &global, &request, &inspection)?;
            println!("Dry run, nothing was imported.");
            return Ok(ExitCode::SUCCESS);
        }
        return match import_reviewed(
            paths,
            &global,
            request,
            &inspection,
            import_as.settings().as_ref(),
        ) {
            Ok(environment) => {
                println!(
                    "Imported {}. Add targets with `wineo setup {}`",
                    environment.name, environment.name
                );
                Ok(ExitCode::SUCCESS)
            }
            Err(error) if cancel::prompted(&error) => {
                eprintln!("Import canceled");
                Ok(cancel::exit_code())
            }
            Err(error) => Err(error),
        };
    }
    anyhow::ensure!(
        !args.dry_run && prompt::interactive(),
        "guided import needs a terminal; specify a source, -n <name>, and --runner <runner> for noninteractive import"
    );
    let mut prompt =
        Prompt::new(Terminal::open()?, crate::output::stdout()).with_first_question(first_question);
    let result = guided_prefix(paths, &global, args, &mut prompt, verbose, first_question);
    match result {
        Err(error) if cancel::prompted(&error) => {
            eprintln!("Import canceled");
            Ok(cancel::exit_code())
        }
        other => other,
    }
}

pub(super) fn check_name(paths: &Paths, name: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        wineo_core::name::is_valid(name),
        "invalid environment name `{name}`"
    );
    if paths.environment_config(name).symlink_metadata().is_ok() {
        return Err(wineo_core::error::Error::EnvironmentExists(name.to_owned()).into());
    }
    Ok(())
}

pub(super) fn check_review(
    paths: &Paths,
    global: &GlobalConfig,
    request: &ImportRequest,
    inspection: &Inspection,
) -> anyhow::Result<()> {
    import::preflight(paths, global, request, inspection).map(|_| ())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Source,
    Name,
    /// Game or software.
    GameOrSoftware,
    /// Copy or adopt in place.
    Mode,
    Destination,
    Runner,
    Review,
}

fn guided_prefix<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    args: PrefixArgs,
    prompt: &mut Prompt<I, W>,
    verbose: bool,
    first_question: bool,
) -> anyhow::Result<ExitCode> {
    let mut source = args.source.unwrap_or_default();
    let mut name = args.name.unwrap_or_default();
    let mut runner = args.runner;
    let mut import_as = args.import_as;
    let mut adopt = args.adopt;
    let mut dir = args.dir;
    let mut arch = args.arch;
    let mut step = Step::Source;
    loop {
        prompt.set_first_question(step == Step::Source && first_question);
        match step {
            Step::Source => {
                match prompt.text("Existing prefix", Some(&source), |text| {
                    let path = paths
                        .absolute(&picker::clean_path(text))
                        .map_err(|err| err.to_string())?;
                    if path.is_dir() {
                        Ok(path.display().to_string())
                    } else {
                        Err("Choose an existing prefix directory".to_owned())
                    }
                })? {
                    Reply::Value(value) => {
                        source = value;
                        step = Step::Name;
                    }
                    Reply::Back if first_question => return Err(Canceled.into()),
                    Reply::Back => return Err(ReturnToSourceMenu.into()),
                }
            }
            Step::Name => {
                let suggested = wineo_core::targets::suggest_name(
                    PathBuf::from(&source)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("imported"),
                    &source,
                );
                match prompt.text(
                    "Install name",
                    Some(if name.is_empty() { &suggested } else { &name }),
                    |text| {
                        if let Some(problem) = picker::name_problem(text) {
                            return Err(problem);
                        }
                        if paths.environment_config(text).symlink_metadata().is_ok() {
                            return Err(format!("`{text}` is already registered"));
                        }
                        Ok(text.to_owned())
                    },
                )? {
                    Reply::Value(value) => {
                        name = value;
                        step = Step::GameOrSoftware;
                    }
                    Reply::Back => step = Step::Source,
                }
            }
            Step::GameOrSoftware => {
                match prompt.choose(
                    "Is it a game or software?",
                    "Game or software",
                    &numbered([
                        (ImportAs::Game.label().to_owned(), ImportAs::Game),
                        (ImportAs::Software.label().to_owned(), ImportAs::Software),
                    ]),
                    Some(if import_as == Some(ImportAs::Software) {
                        "2"
                    } else {
                        "1"
                    }),
                    true,
                )? {
                    Reply::Value(value) => {
                        import_as = Some(value);
                        step = Step::Mode;
                    }
                    Reply::Back => step = Step::Name,
                }
            }
            Step::Mode => {
                match prompt.choose(
                    "Copy the prefix, or use its original files?",
                    "Mode",
                    &numbered([
                        ("Copy into wineo".to_owned(), false),
                        (
                            "Adopt in place (launches modify the original)".to_owned(),
                            true,
                        ),
                    ]),
                    Some(if adopt { "2" } else { "1" }),
                    true,
                )? {
                    Reply::Value(value) => {
                        adopt = value;
                        step = if adopt {
                            Step::Runner
                        } else {
                            Step::Destination
                        };
                    }
                    Reply::Back => step = Step::GameOrSoftware,
                }
            }
            Step::Destination => {
                let default = global.prefix_root(paths)?.join(&name).display().to_string();
                match prompt.text(
                    "Copy destination",
                    Some(dir.as_deref().unwrap_or(&default)),
                    |text| {
                        paths
                            .absolute(&picker::clean_path(text))
                            .map(|p| p.display().to_string())
                            .map_err(|e| e.to_string())
                    },
                )? {
                    Reply::Value(value) => {
                        dir = Some(value);
                        step = Step::Runner;
                    }
                    Reply::Back => step = Step::Mode,
                }
            }
            Step::Runner => {
                let detected = import::inspect(&source, None, arch).ok();
                let proton = detected
                    .as_ref()
                    .map(|i| i.layout == import::ImportLayout::Proton);
                match choose_runner(prompt, paths, global, runner.as_deref(), proton, verbose)? {
                    Reply::Value(value) => {
                        runner = Some(value);
                        step = Step::Review;
                    }
                    Reply::Back => {
                        step = if adopt { Step::Mode } else { Step::Destination };
                    }
                }
            }
            Step::Review => {
                let request = ImportRequest {
                    source: paths.absolute(&source)?,
                    name: name.clone(),
                    runner: runner.clone().unwrap(),
                    destination: if adopt {
                        None
                    } else {
                        dir.as_deref().map(|p| paths.absolute(p)).transpose()?
                    },
                    adopt,
                    arch,
                };
                let resolved = Runners::new(paths, global)?.resolve(&request.runner)?;
                let inspection = match import::inspect(&request.source, Some(&resolved), arch) {
                    Ok(value) => value,
                    Err(error) => {
                        prompt.say(format!("Can't import: {error:#}"))?;
                        if error.to_string().contains("#arch") {
                            match prompt.choose(
                                "The prefix has no architecture marker. Which architecture is it?",
                                "Architecture",
                                &numbered([
                                    ("win64".to_owned(), Arch::Win64),
                                    ("win32".to_owned(), Arch::Win32),
                                ]),
                                None,
                                true,
                            )? {
                                Reply::Value(value) => arch = Some(value),
                                Reply::Back => step = Step::Runner,
                            }
                        } else {
                            step = Step::Runner;
                        }
                        continue;
                    }
                };
                let answer = import_as.unwrap_or(ImportAs::Game);
                print_review(
                    paths,
                    global,
                    &request,
                    &inspection,
                    answer,
                    prompt,
                    verbose,
                )?;
                #[derive(Clone)]
                enum Review {
                    Import,
                    Source,
                    Name,
                    GameOrSoftware,
                    Mode,
                    Runner,
                }
                match prompt.choose(
                    "Ready to import?",
                    "Choice",
                    &numbered([
                        ("Import".to_owned(), Review::Import),
                        ("Change source".to_owned(), Review::Source),
                        ("Change name".to_owned(), Review::Name),
                        ("Change game or software".to_owned(), Review::GameOrSoftware),
                        ("Change destination or mode".to_owned(), Review::Mode),
                        ("Change runner".to_owned(), Review::Runner),
                    ]),
                    Some("1"),
                    true,
                )? {
                    Reply::Back | Reply::Value(Review::Runner) => step = Step::Runner,
                    Reply::Value(Review::Source) => step = Step::Source,
                    Reply::Value(Review::Name) => step = Step::Name,
                    Reply::Value(Review::GameOrSoftware) => step = Step::GameOrSoftware,
                    Reply::Value(Review::Mode) => step = Step::Mode,
                    Reply::Value(Review::Import) => {
                        match import_reviewed(
                            paths,
                            global,
                            request,
                            &inspection,
                            answer.settings().as_ref(),
                        ) {
                            Ok(environment) => {
                                return finish_guided(paths, global, &environment, prompt);
                            }
                            Err(error) if cancel::prompted(&error) => return Err(error),
                            Err(error) => {
                                prompt.say(format!("Import failed: {error:#}"))?;
                                step = Step::Source;
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn choose_runner<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    global: &GlobalConfig,
    current: Option<&str>,
    proton: Option<bool>,
    verbose: bool,
) -> anyhow::Result<Reply<String>> {
    loop {
        let runners = Runners::new(paths, global)?;
        let mut entries = Vec::new();
        let listing = runners.list()?;
        let candidates = runners.candidates(&listing);
        for runner in candidates
            .into_iter()
            .filter_map(|candidate| candidate.runner.ok())
        {
            if proton.is_some_and(|expected| expected != runner.is_proton()) {
                continue;
            }
            entries.push((
                if runner.selection() == runner.name() {
                    runner.name().to_owned()
                } else {
                    format!("{} -> {}", runner.selection(), runner.name())
                },
                Some(runner.selection().to_owned()),
            ));
        }
        let default = entries
            .iter()
            .position(|(_, name)| name.as_deref() == current)
            .map(|i| (i + 1).to_string());
        let mut choices = numbered(entries);
        if proton != Some(false) {
            choices.push(Choice::letter('d', "Download a Proton runner", None));
        }
        match prompt.choose(
            "Which runner?",
            "Runner",
            &choices,
            default.as_deref(),
            true,
        )? {
            Reply::Back => return Ok(Reply::Back),
            Reply::Value(Some(name)) => return Ok(Reply::Value(name)),
            Reply::Value(None) => {
                if let Reply::Value(name) = download::choose_and_install(
                    paths,
                    global,
                    prompt,
                    &download::RUNNERS,
                    verbose,
                )? {
                    return Ok(Reply::Value(name));
                }
            }
        }
    }
}

fn print_review<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    request: &ImportRequest,
    inspection: &Inspection,
    import_as: ImportAs,
    prompt: &mut Prompt<I, W>,
    verbose: bool,
) -> anyhow::Result<()> {
    let destination = if request.adopt {
        inspection.source_root.clone()
    } else {
        request
            .destination
            .clone()
            .unwrap_or(global.prefix_root(paths)?.join(&request.name))
    };
    let runner = Runners::new(paths, global)?.resolve(&request.runner)?;
    prompt.say(format!(
        "Import {}\n  game or software: {}\n  source: {}\n  {}: {}\n  runner: {} -> {}\n  layout: {:?}, {}",
        request.name,
        import_as.label(),
        inspection.source_root.display(),
        if request.adopt {
            "adopt in place"
        } else {
            "copy to"
        },
        destination.display(),
        request.runner,
        external_runners::with_owner(paths, &runner, runner.name().to_owned()),
        inspection.layout,
        inspection.arch
    ))?;
    for line in transfer::external_link_lines(
        &tr!("links-external"),
        &inspection.external_dependencies,
        verbose,
        &tr!("links-kept-in-place"),
    ) {
        prompt.say(line)?;
    }
    prompt.say("The source game and launcher must be idle. External game files and saves stay where they are.")?;
    prompt.say(if request.adopt {
        "Later launches modify the original prefix. `rm --include-prefix` moves that original to trash."
    } else {
        "The source prefix stays in place. `rm --include-prefix` moves the imported copy to trash."
    })?;
    Ok(())
}

pub(crate) fn import_reviewed(
    paths: &Paths,
    global: &GlobalConfig,
    request: ImportRequest,
    inspection: &Inspection,
    settings: Option<&ImportedSettings>,
) -> anyhow::Result<Environment> {
    let cancellation = Cancellation::new()?;
    let result = import::execute_reviewed(
        paths,
        global,
        request,
        Some(inspection),
        settings,
        &cancellation.token,
        super::transfer::copy_progress(),
    );
    // A completed registration is retained even if cancellation arrives at the end.
    match result {
        Ok((environment, _)) => Ok(environment),
        Err(error) => cancellation.result(Err(error)),
    }
}

pub(crate) fn finish_guided<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &Environment,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<ExitCode> {
    prompt.say(format!(
        "Imported {}. Continue later with `wineo setup {}`",
        environment.name, environment.name
    ))?;
    let result = (|| match prompt.confirm("Set up launch targets now?", true)? {
        Reply::Value(true) => setup::setup(paths, global, &environment.name, prompt),
        _ => Ok(ExitCode::SUCCESS),
    })();
    if result
        .as_ref()
        .is_err_and(|error: &anyhow::Error| error.is::<Canceled>())
    {
        prompt.say(format!(
            "Kept {} and its prefix. Continue with `wineo setup {}`",
            environment.name, environment.name
        ))?;
    }
    result
}
