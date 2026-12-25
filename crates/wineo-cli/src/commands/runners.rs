use std::process::ExitCode;

use clap::Subcommand;
use wineo_core::capabilities::Feature;
use wineo_core::config::GlobalConfig;
use wineo_core::external_runners::Source;
use wineo_core::paths::Paths;
use wineo_core::runner::Runner;
use wineo_core::runners::{CandidateKind, Runners};

use crate::language::{self, tr};
use crate::text;

#[derive(clap::Args)]
pub struct Args {
    /// Also list directories that aren't usable as runners, and why
    #[arg(long)]
    all: bool,

    #[command(subcommand)]
    action: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Remove an installed runner
    #[command(visible_alias = "rm")]
    Remove(RemoveArgs),
    /// Download a runner: GE-Proton or Proton-CachyOS
    Download(super::download::RunnerArgs),
    /// Download newer builds of what wineo downloaded
    #[command(long_about = UPDATE_ABOUT)]
    Update(super::build_update::Args),
    /// Move every environment that uses one runner to another
    Switch(SwitchArgs),
}

#[derive(clap::Args)]
struct SwitchArgs {
    /// Runner the environments use now
    #[arg(value_name = "FROM")]
    from: String,
    /// Runner to move them to
    #[arg(value_name = "TO")]
    to: String,
}

const UPDATE_ABOUT: &str = "Download the newest release of each family wineo has a build of: \
GE-Proton, Proton-CachyOS, DXVK, and vkd3d-proton. This one command covers the graphics \
components too, so there is nothing to run per kind.

Name families to update only those. Older builds stay; the summary names the ones nothing \
uses and how to remove them. With --check, ask GitHub what is newer and download nothing; \
--json prints that as JSON. Exits 1 when a family couldn't be checked or downloaded, after \
the rest ran.";

#[derive(clap::Args)]
struct RemoveArgs {
    /// Runner to remove
    #[arg(value_name = "NAME", add = clap_complete::ArgValueCompleter::new(crate::completion::removable_build_names))]
    name: String,

    /// Confirm removal without a terminal
    #[arg(long)]
    yes: bool,
}

/// One line: what it's called, what it is, whose it is, what version, and a
/// last column. That's the path for the system wine, the only build not in a
/// folder, and a note about a hidden different build for the rest.
struct Row {
    name: String,
    kind: String,
    source: String,
    detail: String,
    last: String,
}

impl Args {
    /// What the action needs that some platforms don't have.
    pub fn needs(&self) -> Option<Feature> {
        match self.action {
            Some(Action::Download(_) | Action::Update(_)) => Some(Feature::RunnerDownloads),
            Some(Action::Remove(_) | Action::Switch(_)) | None => None,
        }
    }
}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    match args.action {
        Some(Action::Remove(args)) => {
            return super::remove_build::run(
                paths,
                &args.name,
                super::remove_build::What::Runner,
                wineo_core::build_lock::Kind::Runner,
                args.yes,
                |paths, name| Ok(wineo_core::runners::size(paths, name)?),
                |paths, name| Ok(wineo_core::runners::remove(paths, name)?),
            );
        }
        Some(Action::Download(args)) => return super::download::run_runners(paths, args, verbose),
        Some(Action::Update(args)) => return super::build_update::run(paths, args),
        Some(Action::Switch(args)) => return switch(paths, &args.from, &args.to),
        None => {}
    }

    let global = GlobalConfig::load(paths)?;
    let runners = Runners::new(paths, &global)?;
    let listing = runners.list()?;

    let candidates = runners.candidates(&listing);
    // A usable CrossOver app is a runner a Mac can use without extracting one.
    let crossover = candidates
        .iter()
        .any(|candidate| candidate.kind == CandidateKind::CrossOver && candidate.runner.is_ok());
    // The system wine leads, since that is what every config starts out using.
    let mut rows: Vec<_> = candidates
        .into_iter()
        .map(|candidate| match (candidate.kind, candidate.runner) {
            (CandidateKind::System, Ok(runner)) => Row {
                name: candidate.name,
                kind: runner.kind_name().to_owned(),
                source: String::new(),
                detail: version(&runner),
                last: runner
                    .wine_path()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
            },
            (CandidateKind::Installed, Ok(runner)) => Row {
                name: candidate.name,
                kind: runner.kind_name().to_owned(),
                source: runner.owner(paths).to_string(),
                detail: version(&runner),
                last: different_note(&listing.different_builds(runner.name())),
            },
            // An app, not a folder in the runners root, so its path goes last
            // like the system wine's.
            (CandidateKind::CrossOver, Ok(runner)) => Row {
                name: candidate.name,
                kind: runner.kind_name().to_owned(),
                source: String::new(),
                detail: version(&runner),
                last: runner
                    .app()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
            },
            (CandidateKind::Alias, Ok(runner)) => Row {
                name: candidate.name,
                kind: tr!("runners-alias"),
                source: String::new(),
                detail: format!("-> {}", runner.name()),
                last: String::new(),
            },
            (kind, Err(err)) => Row {
                name: candidate.name,
                kind: if kind == CandidateKind::Alias {
                    tr!("runners-alias")
                } else {
                    String::new()
                },
                source: String::new(),
                detail: language::top(&err).whole(),
                last: String::new(),
            },
        })
        .collect();
    if args.all {
        rows.extend(listing.skipped.iter().map(|(name, reason)| Row {
            name: name.clone(),
            kind: String::new(),
            source: String::new(),
            detail: tr!("builds-skipped", reason = language::text(&reason.text())),
            last: String::new(),
        }));
        rows.extend(listing.external_skipped.iter().map(|skipped| {
            Row {
                name: skipped
                    .directory
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                kind: String::new(),
                source: skipped.source.to_string(),
                detail: tr!(
                    "builds-skipped",
                    reason = language::text(&skipped.reason.text())
                ),
                last: String::new(),
            }
        }));
    }

    // Display width, not bytes or chars, since a folder's name may be wide.
    let width = |column: fn(&Row) -> &str| text::widest(rows.iter().map(column));
    // A detail only needs padding when something follows it, so a long alias
    // error doesn't push the last column off the screen.
    let details = rows
        .iter()
        .filter(|row| !row.last.is_empty())
        .map(|row| text::width(&row.detail))
        .max()
        .unwrap_or_default();
    let (names, kinds, sources) = (
        width(|row| &row.name),
        width(|row| &row.kind),
        width(|row| &row.source),
    );
    for row in &rows {
        let line = format!(
            "{}  {}  {}  {}  {}",
            text::pad(&row.name, names),
            text::pad(&row.kind, kinds),
            text::pad(&row.source, sources),
            text::pad(&row.detail, details),
            row.last
        );
        println!("{}", line.trim_end());
    }

    if listing.runners.is_empty() && !crossover {
        eprintln!(
            "{}",
            tr!("runners-none", dir = runners.root().display().to_string())
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// Which launchers have a different build under the same name than the one
/// in use, since only the first copy is ever used.
fn different_note(sources: &[Source]) -> String {
    let mut names: Vec<String> = Vec::new();
    for source in sources {
        if !names.contains(&source.to_string()) {
            names.push(source.to_string());
        }
    }
    match names.as_slice() {
        [] => String::new(),
        [one] => tr!("runners-different-one", source = one.as_str()),
        [first, second] => tr!(
            "runners-different-two",
            first = first.as_str(),
            second = second.as_str()
        ),
        [rest @ .., last] => tr!(
            "runners-different-many",
            rest = language::list(rest),
            last = last.as_str()
        ),
    }
}

fn version(runner: &Runner) -> String {
    runner
        .version()
        .unwrap_or_else(|| tr!("runners-unknown-version"))
}

/// Moves the environments, then says how many and which were left: one line
/// on stdout, and one on stderr for each `set` refused. Exits 1 when any was
/// refused, after the rest moved.
fn switch(paths: &Paths, from: &str, to: &str) -> anyhow::Result<ExitCode> {
    let switched = wineo_core::runners::switch::switch(paths, from, to)?;
    if switched.is_empty() {
        println!("{}", tr!("runners-switch-none", from = from));
        return Ok(ExitCode::SUCCESS);
    }
    let mut line = tr!(
        "runners-switch-moved",
        count = switched.moved.len(),
        to = to
    );
    if !switched.running.is_empty() {
        line.push(' ');
        line.push_str(&tr!(
            "runners-switch-running",
            count = switched.running.len(),
            names = language::list(&switched.running)
        ));
    }
    println!("{line}");
    for name in &switched.changed {
        println!(
            "{}",
            tr!("runners-switch-changed", name = name.as_str(), from = from)
        );
    }
    for (name, error) in &switched.warned {
        eprintln!(
            "{}",
            language::error(error).within(|error| tr!(
                "runners-switch-warned",
                name = name.as_str(),
                to = to,
                error = error
            ))
        );
    }
    for (name, error) in &switched.refused {
        eprintln!(
            "{}",
            language::error(error).within(|error| tr!(
                "runners-switch-refused",
                name = name.as_str(),
                from = from,
                error = error
            ))
        );
    }
    Ok(
        if switched.refused.is_empty() && switched.warned.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        },
    )
}
