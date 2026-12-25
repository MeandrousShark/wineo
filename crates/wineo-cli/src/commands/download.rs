use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};

use wineo_core::config::GlobalConfig;
use wineo_core::download::{Client, Progress, Provider, Release, Transport};
use wineo_core::paths::Paths;

use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::prompt::{self, Choice, Input, Prompt, Reply, Terminal, numbered};
use crate::style;

pub const PROVIDERS: [Provider; 4] = [
    Provider::GeProton,
    Provider::ProtonCachyos,
    Provider::Dxvk,
    Provider::Vkd3d,
];
pub const RUNNERS: [Provider; 2] = [Provider::GeProton, Provider::ProtonCachyos];

/// How many releases to list before letting go to `more`.
const SHORT_LIST: usize = 3;

// The old `wineo download`, which stays as a hidden command until 2.0.
#[derive(clap::Args)]
pub struct Args {
    /// ge-proton, proton-cachyos, dxvk, or vkd3d; omit for guided selection
    provider: Option<Provider>,
    /// List available stable releases without downloading
    #[arg(long, requires = "provider", conflicts_with = "version")]
    list: bool,
    /// Release listing page
    #[arg(long, default_value_t = 1, requires = "list", value_parser = clap::value_parser!(u32).range(1..))]
    page: u32,
    /// Exact upstream release tag
    #[arg(long, requires = "provider")]
    version: Option<String>,
}

/// `wineo runners download`.
#[derive(clap::Args)]
pub struct RunnerArgs {
    /// ge-proton or proton-cachyos; omit for guided selection
    #[arg(value_parser = runner_provider_parser())]
    provider: Option<Provider>,
    /// List available stable releases without downloading
    #[arg(long, requires = "provider", conflicts_with = "version")]
    list: bool,
    /// Release listing page
    #[arg(long, default_value_t = 1, requires = "list", value_parser = clap::value_parser!(u32).range(1..))]
    page: u32,
    /// Exact upstream release tag
    #[arg(long, requires = "provider")]
    version: Option<String>,
}

/// `wineo dxvk download` and `wineo vkd3d download`.
#[derive(clap::Args)]
pub struct ComponentArgs {
    /// List available stable releases without downloading
    #[arg(long, conflicts_with = "version")]
    list: bool,
    /// Release listing page
    #[arg(long, default_value_t = 1, requires = "list", value_parser = clap::value_parser!(u32).range(1..))]
    page: u32,
    /// Exact upstream release tag; the newest stable release by default
    #[arg(long)]
    version: Option<String>,
}

/// Accepts all four providers, so a graphics component can be refused with
/// the command that downloads it, but offers only the runners to completion.
fn runner_provider_parser() -> impl TypedValueParser<Value = Provider> {
    PossibleValuesParser::new(
        PROVIDERS
            .map(|provider| PossibleValue::new(provider.id()).hide(!RUNNERS.contains(&provider))),
    )
    .map(|id| id.parse().expect("only a possible value gets here"))
}

/// What one download command was asked for.
struct Request<'a> {
    provider: Option<Provider>,
    list: bool,
    page: u32,
    version: Option<&'a str>,
    /// What the guided picker offers when no provider is named.
    offered: &'a [Provider],
    /// How to name a provider's download when the picker has no terminal.
    unguided: String,
}

/// The command that downloads `provider`, as typed after `wineo`.
pub(crate) fn command(provider: Provider) -> &'static str {
    match provider {
        Provider::GeProton | Provider::ProtonCachyos => "runners download",
        Provider::Dxvk => "dxvk download",
        Provider::Vkd3d => "vkd3d download",
    }
}

/// `command` with the provider a runner download needs named.
pub(crate) fn invocation(provider: Provider) -> String {
    match provider {
        Provider::GeProton | Provider::ProtonCachyos => format!("{} {provider}", command(provider)),
        _ => command(provider).to_owned(),
    }
}

/// `wineo download`: warns once, then does what the new commands do.
pub fn run_deprecated(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    let replacement = match args.provider {
        Some(provider) => command(provider).to_owned(),
        None => {
            let mut all: Vec<&str> = Vec::new();
            for provider in PROVIDERS {
                if !all.contains(&command(provider)) {
                    all.push(command(provider));
                }
            }
            let (last, rest) = all.split_last().expect("there are providers");
            format!("{}, {} {last}", language::list(rest), tr!("join-or"))
        }
    };
    eprintln!(
        "{}",
        style::warning_stderr(tr!(
            "warning-line",
            message = tr!("download-deprecated", replacement = replacement)
        ))
    );
    run(
        paths,
        Request {
            provider: args.provider,
            list: args.list,
            page: args.page,
            version: args.version.as_deref(),
            offered: &PROVIDERS,
            unguided: tr!("download-unguided-all"),
        },
        verbose,
    )
}

pub fn run_runners(paths: &Paths, args: RunnerArgs, verbose: bool) -> anyhow::Result<ExitCode> {
    if let Some(provider @ (Provider::Dxvk | Provider::Vkd3d)) = args.provider {
        anyhow::bail!(tr!(
            "download-elsewhere",
            provider = provider.label(),
            command = command(provider)
        ));
    }
    run(
        paths,
        Request {
            provider: args.provider,
            list: args.list,
            page: args.page,
            version: args.version.as_deref(),
            offered: &RUNNERS,
            unguided: "`wineo runners download <provider> [--version <tag>]`".to_owned(),
        },
        verbose,
    )
}

pub fn run_component(
    paths: &Paths,
    provider: Provider,
    args: ComponentArgs,
    verbose: bool,
) -> anyhow::Result<ExitCode> {
    run(
        paths,
        Request {
            provider: Some(provider),
            list: args.list,
            page: args.page,
            version: args.version.as_deref(),
            offered: &[],
            unguided: String::new(),
        },
        verbose,
    )
}

fn run(paths: &Paths, request: Request<'_>, verbose: bool) -> anyhow::Result<ExitCode> {
    match run_inner(paths, request, verbose) {
        Err(error) if cancel::prompted(&error) => {
            eprintln!("{}", style::warning_stderr(tr!("download-canceled")));
            Ok(cancel::exit_code())
        }
        other => other,
    }
}

fn run_inner(paths: &Paths, request: Request<'_>, verbose: bool) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    let result = match request.provider {
        Some(provider) => {
            let cancellation = Cancellation::new()?;
            let client = Client::new()?;
            if request.list {
                list_to(
                    &client,
                    provider,
                    request.page,
                    verbose,
                    &cancellation,
                    &mut crate::output::stdout(),
                    &mut crate::output::stderr(),
                )?;
                return Ok(ExitCode::SUCCESS);
            }
            let release = cancellation.result(client.select(provider, request.version))?;
            eprintln!(
                "{}",
                describe(paths, &global, &release, style::stderr_enabled())?
            );
            install(paths, &global, &client, &release, &cancellation).map(|_| ())
        }
        None => {
            anyhow::ensure!(
                prompt::interactive(),
                tr!(
                    "download-needs-terminal",
                    commands = request.unguided.as_str()
                )
            );
            let mut prompt = Prompt::new(Terminal::open()?, crate::output::stdout())
                .with_color(style::stdout_enabled());
            choose_and_install(paths, &global, &mut prompt, request.offered, verbose).map(|_| ())
        }
    };
    match result {
        Err(error) if cancel::prompted(&error) => {
            eprintln!("{}", style::warning_stderr(tr!("download-canceled")));
            Ok(cancel::exit_code())
        }
        other => other.map(|()| ExitCode::SUCCESS),
    }
}

fn list_to<T: Transport, W: Write, E: Write>(
    client: &Client<T>,
    provider: Provider,
    page: u32,
    verbose: bool,
    cancellation: &Cancellation,
    output: &mut W,
    notices: &mut E,
) -> anyhow::Result<()> {
    let catalog = cancellation.result(client.list(provider, page))?;
    for release in catalog.releases {
        writeln!(output, "{}", row(&release, verbose))?;
    }
    if catalog.has_more {
        writeln!(
            notices,
            "{}",
            style::dim_stderr(tr!(
                "download-more",
                command = list_command(provider, page + 1)
            ))
        )?;
    }
    Ok(())
}

/// The command that lists a provider's releases from `page`.
fn list_command(provider: Provider, page: u32) -> String {
    format!("wineo {} --list --page {page}", invocation(provider))
}

pub fn choose_and_install<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    prompt: &mut Prompt<I, W>,
    providers: &[Provider],
    verbose: bool,
) -> anyhow::Result<Reply<String>> {
    loop {
        let provider = if providers.len() == 1 {
            providers[0]
        } else {
            match prompt.choose(
                &tr!("download-which-tool"),
                &tr!("download-tool-label"),
                &numbered(
                    providers
                        .iter()
                        .map(|provider| (provider.to_string(), *provider)),
                ),
                Some("1"),
                true,
            )? {
                Reply::Back => return Ok(Reply::Back),
                Reply::Value(provider) => provider,
            }
        };
        let client = Client::new()?;
        match pick_release(paths, global, prompt, provider, &client, verbose)? {
            Reply::Back => {
                if providers.len() == 1 {
                    return Ok(Reply::Back);
                }
            }
            Reply::Value(name) => return Ok(Reply::Value(name)),
        }
    }
}

/// Shows the newest few releases, with `m` opening the full paged list.
fn pick_release<I: Input, W: Write, T: Transport>(
    paths: &Paths,
    global: &GlobalConfig,
    prompt: &mut Prompt<I, W>,
    provider: Provider,
    client: &Client<T>,
    verbose: bool,
) -> anyhow::Result<Reply<String>> {
    loop {
        let catalog = match listed(client, provider, 1) {
            Ok(catalog) => catalog,
            Err(error) if cancel::prompted(&error) => return Err(error),
            Err(error) => {
                prompt.say(style::error(
                    language::error(&error)
                        .within(|error| tr!("download-list-failed", error = error)),
                ))?;
                return Ok(Reply::Back);
            }
        };
        #[derive(Clone)]
        enum Pick {
            Release(usize),
            More,
        }
        let top = &catalog.releases[..catalog.releases.len().min(SHORT_LIST)];
        let mut choices = numbered(top.iter().enumerate().map(|(index, release)| {
            let label = if index == 0 {
                tr!("download-latest-row", release = row(release, verbose))
            } else {
                row(release, verbose)
            };
            (label, Pick::Release(index))
        }));
        choices.push(Choice::letter('m', tr!("download-more-choice"), Pick::More));
        match prompt.choose(
            &tr!("download-releases", provider = provider.to_string()),
            &tr!("download-release-label"),
            &choices,
            Some("1"),
            true,
        )? {
            Reply::Back => return Ok(Reply::Back),
            Reply::Value(Pick::More) => {
                match pick_from_full_list(paths, global, prompt, provider, client, verbose)? {
                    Reply::Back => continue,
                    Reply::Value(name) => return Ok(Reply::Value(name)),
                }
            }
            Reply::Value(Pick::Release(index)) => {
                let release = &top[index];
                prompt.say(describe(paths, global, release, style::stdout_enabled())?)?;
                if !matches!(
                    prompt.confirm(&tr!("download-this-release"), true)?,
                    Reply::Value(true)
                ) {
                    continue;
                }
                match installed(paths, global, client, release) {
                    Ok(name) => return Ok(Reply::Value(name)),
                    Err(error) if cancel::prompted(&error) => return Err(error),
                    Err(error) => {
                        prompt.say(style::error(
                            language::error(&error)
                                .within(|error| tr!("download-failed", error = error)),
                        ))?;
                    }
                }
            }
        }
    }
}

/// The complete, paged release list, reached from `pick_release` with `m`.
fn pick_from_full_list<I: Input, W: Write, T: Transport>(
    paths: &Paths,
    global: &GlobalConfig,
    prompt: &mut Prompt<I, W>,
    provider: Provider,
    client: &Client<T>,
    verbose: bool,
) -> anyhow::Result<Reply<String>> {
    let mut page = 1;
    loop {
        let catalog = match listed(client, provider, page) {
            Ok(catalog) => catalog,
            Err(error) if cancel::prompted(&error) => return Err(error),
            Err(error) => {
                prompt.say(style::error(
                    language::error(&error)
                        .within(|error| tr!("download-list-failed", error = error)),
                ))?;
                return Ok(Reply::Back);
            }
        };
        #[derive(Clone)]
        enum Pick {
            Release(usize),
            Next,
            Previous,
        }
        let mut choices = numbered(
            catalog
                .releases
                .iter()
                .enumerate()
                .map(|(i, r)| (row(r, verbose), Pick::Release(i))),
        );
        if catalog.has_more {
            choices.push(Choice::letter('n', tr!("download-next-page"), Pick::Next));
        }
        if page > 1 {
            choices.push(Choice::letter(
                'p',
                tr!("download-previous-page"),
                Pick::Previous,
            ));
        }
        match prompt.choose(
            &tr!(
                "download-releases-page",
                provider = provider.to_string(),
                page = page
            ),
            &tr!("download-release-label"),
            &choices,
            None,
            true,
        )? {
            Reply::Back => return Ok(Reply::Back),
            Reply::Value(Pick::Next) => page += 1,
            Reply::Value(Pick::Previous) => page -= 1,
            Reply::Value(Pick::Release(index)) => {
                let release = &catalog.releases[index];
                prompt.say(describe(paths, global, release, style::stdout_enabled())?)?;
                if !matches!(
                    prompt.confirm(&tr!("download-this-release"), true)?,
                    Reply::Value(true)
                ) {
                    continue;
                }
                match installed(paths, global, client, release) {
                    Ok(name) => return Ok(Reply::Value(name)),
                    Err(error) if cancel::prompted(&error) => return Err(error),
                    Err(error) => {
                        prompt.say(style::error(
                            language::error(&error)
                                .within(|error| tr!("download-failed", error = error)),
                        ))?;
                    }
                }
            }
        }
    }
}

// The handler is scoped to each network step rather than the whole guided
// flow, so Ctrl+C at a prompt takes the prompt's own path.
fn listed<T: Transport>(
    client: &Client<T>,
    provider: Provider,
    page: u32,
) -> anyhow::Result<wineo_core::download::Catalog> {
    let cancellation = Cancellation::new()?;
    cancellation.result(client.list(provider, page))
}

fn installed<T: Transport>(
    paths: &Paths,
    global: &GlobalConfig,
    client: &Client<T>,
    release: &Release,
) -> anyhow::Result<String> {
    let cancellation = Cancellation::new()?;
    install(paths, global, client, release, &cancellation)
}

/// A release's listing row: tag and size, with the installed name added by
/// `-v`.
fn row(release: &Release, verbose: bool) -> String {
    release_row(&release.tag, release.size, &release.installed_name, verbose)
}

fn release_row(tag: &str, size: u64, installed_name: &str, verbose: bool) -> String {
    if verbose {
        format!("{tag}  {}  {installed_name}", style::size(size))
    } else {
        format!("{tag}  {}", style::size(size))
    }
}

fn describe(
    paths: &Paths,
    global: &GlobalConfig,
    release: &Release,
    color: bool,
) -> anyhow::Result<String> {
    Ok([
        style::title_with_color(&release.tag, color),
        tr!(
            "download-asset",
            asset = release.asset_name.as_str(),
            size = style::size(release.size)
        ),
        tr!(
            "download-verification",
            verification = language::text(&release.verification())
        ),
        tr!(
            "download-destination",
            path = style::path_with_color(paths, &release.destination(paths, global)?, color)
        ),
    ]
    .join("\n"))
}

/// Also used by `import heroic --all` to fetch a GE-Proton build when no
/// Proton runner is installed.
pub(crate) fn install<T: Transport>(
    paths: &Paths,
    global: &GlobalConfig,
    client: &Client<T>,
    release: &Release,
    cancellation: &Cancellation,
) -> anyhow::Result<String> {
    let mut last = Instant::now() - Duration::from_secs(1);
    let result =
        client.install(
            paths,
            global,
            release,
            &cancellation.token,
            |progress| match progress {
                Progress::Downloading { received, total }
                    if last.elapsed() >= Duration::from_secs(1) =>
                {
                    eprintln!(
                        "{}",
                        tr!(
                            "download-progress",
                            received = style::size(received),
                            total = style::size(total)
                        )
                    );
                    last = Instant::now();
                }
                Progress::Verifying => eprintln!("{}", tr!("download-verifying")),
                Progress::Extracting => eprintln!("{}", tr!("download-extracting")),
                Progress::Installed(path) => eprintln!(
                    "{}",
                    tr!(
                        "download-installed",
                        path = style::path_stderr(paths, &path)
                    )
                ),
                Progress::AlreadyInstalled(path) => eprintln!(
                    "{}",
                    tr!(
                        "download-already-installed",
                        path = style::path_stderr(paths, &path)
                    )
                ),
                _ => {}
            },
        );
    cancellation.published_result(result)?;
    if matches!(release.provider, Provider::Dxvk | Provider::Vkd3d) {
        eprintln!("{}", tr!("download-latest-picks-up"));
    } else {
        eprintln!("{}", tr!("download-unpinned-can-select"));
    }
    Ok(release.installed_name.clone())
}

/// Downloads the newest stable release for `provider`, with no picking: for
/// callers that already decided what they want and just need it fetched,
/// like a missing Proton runner or DXVK/vkd3d-proton build offered a quick
/// download instead of the full picker.
pub(crate) fn install_latest(
    paths: &Paths,
    global: &GlobalConfig,
    provider: Provider,
) -> anyhow::Result<String> {
    let cancellation = Cancellation::new()?;
    let client = Client::new()?;
    install_selected(
        paths,
        global,
        Selection {
            provider,
            tag: None,
            expected_name: None,
        },
        &client,
        &cancellation,
        &mut crate::output::stderr(),
    )
}

pub(crate) fn install_component_version(
    paths: &Paths,
    global: &GlobalConfig,
    provider: Provider,
    installed_name: &str,
) -> anyhow::Result<String> {
    let cancellation = Cancellation::new()?;
    let client = Client::new()?;
    install_selected(
        paths,
        global,
        Selection {
            provider,
            tag: None,
            expected_name: Some(installed_name),
        },
        &client,
        &cancellation,
        &mut crate::output::stderr(),
    )
}

struct Selection<'a> {
    provider: Provider,
    tag: Option<&'a str>,
    expected_name: Option<&'a str>,
}

fn install_selected<T: Transport, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    selection: Selection<'_>,
    client: &Client<T>,
    cancellation: &Cancellation,
    output: &mut W,
) -> anyhow::Result<String> {
    let release = cancellation.result(match selection.expected_name {
        Some(installed_name) => client.select_pinned(selection.provider, installed_name),
        None => client.select(selection.provider, selection.tag),
    })?;
    writeln!(
        output,
        "{}",
        describe(paths, global, &release, style::stderr_enabled())?
    )?;
    install(paths, global, client, &release, cancellation)
}

#[cfg(test)]
mod tests;
