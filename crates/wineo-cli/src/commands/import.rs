use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::config::{Arch, GlobalConfig};
use wineo_core::environment::Environment;
use wineo_core::import::{self, ImportRequest, ImportedSettings, Inspection};
use wineo_core::paths::Paths;
use wineo_core::runner::Family;
use wineo_core::runners::Runners;

use super::transfer::{self, Cancellation};
use super::{
    download, external_runners, import_epic, import_gog, import_heroic, import_roms, import_steam,
    setup,
};
use crate::cancel;
use crate::language::{self, tr};
use crate::picker;
use crate::prompt::{self, Canceled, Choice, Input, NoInput, Prompt, Reply, Terminal, numbered};
use crate::words;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    fn label(self) -> String {
        match self {
            ImportAs::Game => tr!("import-as-game"),
            ImportAs::Software => tr!("import-as-software"),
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

impl Args {
    /// What the source needs that some platforms don't have.
    pub fn needs(&self) -> Option<Feature> {
        match self.source {
            Some(Source::Heroic(_)) => Some(Feature::HeroicImport),
            Some(Source::Steam(_)) => Some(Feature::Steam),
            Some(Source::Gog(_)) => Some(Feature::Gog),
            Some(Source::Epic(_)) => Some(Feature::Epic),
            Some(Source::Roms(_)) => Some(Feature::Emulators),
            Some(Source::Prefix(_)) | None => None,
        }
    }
}

/// The sources the guided import offers, leaving out what this platform
/// can't do.
fn sources(capabilities: Capabilities) -> Vec<(String, Menu)> {
    [
        (tr!("import-where-prefix"), Menu::Prefix, None),
        (
            tr!("import-where-heroic"),
            Menu::Heroic,
            Some(Feature::HeroicImport),
        ),
        (tr!("import-where-steam"), Menu::Steam, Some(Feature::Steam)),
        (tr!("import-where-gog"), Menu::Gog, Some(Feature::Gog)),
        (tr!("import-where-epic"), Menu::Epic, Some(Feature::Epic)),
        (
            tr!("import-where-roms"),
            Menu::Roms,
            Some(Feature::Emulators),
        ),
    ]
    .into_iter()
    .filter(|(_, _, needs)| needs.is_none_or(|feature| capabilities.has(feature)))
    .map(|(label, menu, _)| (label, menu))
    .collect()
}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    match args.source {
        Some(Source::Heroic(args)) => import_heroic::run(paths, args, verbose, true),
        Some(Source::Steam(args)) => import_steam::run(paths, args, true),
        Some(Source::Gog(args)) => import_gog::run(paths, args, verbose, true),
        Some(Source::Epic(args)) => import_epic::run(paths, args),
        Some(Source::Prefix(args)) => prefix(paths, args, verbose, true),
        Some(Source::Roms(args)) => import_roms::run(paths, args, true),
        None => {
            anyhow::ensure!(prompt::interactive(), tr!("import-needs-terminal"));
            loop {
                let choice = {
                    let mut prompt = Prompt::new(Terminal::open()?, crate::output::stdout())
                        .with_first_question(true);
                    prompt.choose(
                        &tr!("import-where"),
                        &tr!("import-where-label"),
                        &numbered(sources(Capabilities::current())),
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
                        eprintln!("{}", tr!("import-canceled"));
                        return Ok(cancel::exit_code());
                    }
                    Err(error) if cancel::prompted(&error) => {
                        eprintln!("{}", tr!("import-canceled"));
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
            println!("{}", tr!("import-dry-run"));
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
                    "{}",
                    tr!("import-prefix-imported", name = environment.name.as_str())
                );
                Ok(ExitCode::SUCCESS)
            }
            Err(error) if cancel::prompted(&error) => {
                eprintln!("{}", tr!("import-canceled"));
                Ok(cancel::exit_code())
            }
            Err(error) => Err(error),
        };
    }
    anyhow::ensure!(
        !args.dry_run && prompt::interactive(),
        tr!("import-prefix-needs-terminal")
    );
    let mut prompt =
        Prompt::new(Terminal::open()?, crate::output::stdout()).with_first_question(first_question);
    let result = guided_prefix(paths, &global, args, &mut prompt, verbose, first_question);
    match result {
        Err(error) if cancel::prompted(&error) => {
            eprintln!("{}", tr!("import-canceled"));
            Ok(cancel::exit_code())
        }
        other => other,
    }
}

pub(super) fn check_name(paths: &Paths, name: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        wineo_core::name::is_valid(name),
        tr!("import-invalid-name", name = name)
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
                match prompt.text(&tr!("import-prefix-label"), Some(&source), |text| {
                    let path = paths
                        .absolute(&picker::clean_path(text))
                        .map_err(|err| language::top(&err).whole())?;
                    if !path.is_dir() {
                        return Err(tr!("import-prefix-not-a-directory"));
                    }
                    check_bottle(paths, global, &path, runner.as_deref(), arch)
                        .map_err(|err| language::error(&err).whole())?;
                    Ok(path.display().to_string())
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
                    &tr!("wizard-name-label"),
                    Some(if name.is_empty() { &suggested } else { &name }),
                    |text| {
                        if let Some(problem) = picker::name_problem(text) {
                            return Err(problem);
                        }
                        if paths.environment_config(text).symlink_metadata().is_ok() {
                            return Err(tr!("import-name-taken", name = text));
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
                    &tr!("import-as-question"),
                    &tr!("import-as-label"),
                    &numbered([
                        (ImportAs::Game.label(), ImportAs::Game),
                        (ImportAs::Software.label(), ImportAs::Software),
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
                    &tr!("import-mode-question"),
                    &tr!("import-mode-label"),
                    &numbered([
                        (tr!("import-mode-copy"), false),
                        (tr!("import-mode-adopt"), true),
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
                    &tr!("import-destination-label"),
                    Some(dir.as_deref().unwrap_or(&default)),
                    |text| {
                        paths
                            .absolute(&picker::clean_path(text))
                            .map(|p| p.display().to_string())
                            .map_err(|err| language::top(&err).whole())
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
                // The bottle marker first: a bottle never offers Wine or
                // Proton, even when inspecting it without a runner fails.
                let family = if wineo_core::crossover::bottle::marks(std::path::Path::new(&source))
                {
                    Some(Family::CrossOver)
                } else {
                    import::inspect(&source, None, arch).ok().map(|i| {
                        if i.layout == import::ImportLayout::Proton {
                            Family::Proton
                        } else {
                            Family::Wine
                        }
                    })
                };
                match choose_runner(prompt, paths, global, runner.as_deref(), family, verbose)? {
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
                        prompt.say(
                            language::error(&error)
                                .within(|error| tr!("import-cant", error = error)),
                        )?;
                        if error.downcast_ref::<import::ArchUnknown>().is_some() {
                            match prompt.choose(
                                &tr!("import-arch-question"),
                                &tr!("import-arch-label"),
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
                    &tr!("import-ready"),
                    &prompt::choice_label(),
                    &numbered([
                        (tr!("import-review-import"), Review::Import),
                        (tr!("import-review-source"), Review::Source),
                        (tr!("import-review-name"), Review::Name),
                        (tr!("import-review-as"), Review::GameOrSoftware),
                        (tr!("import-review-mode"), Review::Mode),
                        (tr!("import-review-runner"), Review::Runner),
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
                                prompt
                                    .say(language::error(&error).within(|error| {
                                        tr!("import-failed-error", error = error)
                                    }))?;
                                step = Step::Source;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Refuses a bottle where CrossOver's names aren't reserved, since no runner
/// there takes one and the runner question would have nothing to offer. It
/// says what the import would with the runner asked for, or the default.
fn check_bottle(
    paths: &Paths,
    global: &GlobalConfig,
    source: &std::path::Path,
    runner: Option<&str>,
    arch: Option<Arch>,
) -> anyhow::Result<()> {
    if wineo_core::crossover::reserved() || !wineo_core::crossover::bottle::marks(source) {
        return Ok(());
    }
    let name = runner.unwrap_or(&global.defaults.runner);
    if let Ok(runner) = Runners::new(paths, global)?.resolve(name) {
        import::inspect(source, Some(&runner), arch)?;
    }
    // A runner that isn't installed can't take it either.
    wineo_core::prefix::check_layout_named(name, source)?;
    Ok(())
}

pub(crate) fn choose_runner<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    global: &GlobalConfig,
    current: Option<&str>,
    family: Option<Family>,
    verbose: bool,
) -> anyhow::Result<Reply<String>> {
    let capabilities = Capabilities::current();
    let linux = capabilities.has(Feature::LinuxRunners);
    // Without Linux runners only a CrossOver bottle has anything to run on.
    if !linux && family.is_some_and(|family| family != Family::CrossOver) {
        capabilities.check(Feature::LinuxRunners)?;
    }
    loop {
        let runners = Runners::new(paths, global)?;
        let mut entries = Vec::new();
        let listing = runners.list()?;
        let candidates = runners.candidates(&listing);
        for runner in candidates
            .into_iter()
            .filter_map(|candidate| candidate.runner.ok())
        {
            if family.is_some_and(|expected| expected != runner.family())
                || (!linux && runner.family() != Family::CrossOver)
            {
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
        // Only Proton builds are downloaded.
        if family.is_none_or(|family| family == Family::Proton)
            && capabilities.has(Feature::RunnerDownloads)
        {
            choices.push(Choice::letter('d', tr!("import-download-proton"), None));
        }
        match prompt.choose(
            &tr!("wizard-runner-question"),
            &tr!("wizard-runner-label"),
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
    let (source, destination) = (
        inspection.source_root.display().to_string(),
        destination.display().to_string(),
    );
    let runner = external_runners::with_owner(paths, &runner, runner.name().to_owned());
    // The arch is core's name for it, like win64.
    let (layout, arch) = (
        words::prefix_layout(inspection.layout),
        inspection.arch.to_string(),
    );
    let (name, selection, kind) = (
        request.name.as_str(),
        request.runner.as_str(),
        import_as.label(),
    );
    prompt.say(if request.adopt {
        tr!(
            "import-prefix-review-adopt",
            name = name,
            kind = kind,
            source = source,
            destination = destination,
            selection = selection,
            runner = runner,
            layout = layout,
            arch = arch
        )
    } else {
        tr!(
            "import-prefix-review-copy",
            name = name,
            kind = kind,
            source = source,
            destination = destination,
            selection = selection,
            runner = runner,
            layout = layout,
            arch = arch
        )
    })?;
    for line in transfer::external_link_lines(
        &tr!("links-external"),
        &inspection.external_dependencies,
        verbose,
        &tr!("links-kept-in-place"),
    ) {
        prompt.say(line)?;
    }
    prompt.say(tr!("import-prefix-idle"))?;
    prompt.say(if request.adopt {
        tr!("import-prefix-adopt-note")
    } else {
        tr!("import-prefix-copy-note")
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
    let name = environment.name.as_str();
    prompt.say(tr!("import-continue-later", name = name))?;
    let result = (|| match prompt.confirm(&tr!("import-set-up-now"), true)? {
        Reply::Value(true) => setup::setup(paths, global, &environment.name, prompt),
        _ => Ok(ExitCode::SUCCESS),
    })();
    if result
        .as_ref()
        .is_err_and(|error: &anyhow::Error| error.is::<Canceled>())
    {
        prompt.say(tr!("import-kept", name = name))?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guided_import_offers_only_prefixes_on_macos() {
        let menus = |capabilities| {
            sources(capabilities)
                .into_iter()
                .map(|(_, menu)| menu)
                .collect::<Vec<_>>()
        };
        assert_eq!(menus(Capabilities::MACOS), [Menu::Prefix]);
        assert_eq!(
            menus(Capabilities::LINUX),
            [
                Menu::Prefix,
                Menu::Heroic,
                Menu::Steam,
                Menu::Gog,
                Menu::Epic,
                Menu::Roms
            ]
        );
    }
}
