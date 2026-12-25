use std::process::ExitCode;
use wineo_core::text::Message;

use clap::Subcommand;
use clap_complete::ArgValueCompleter;
use wineo_core::environment::Environment;
use wineo_core::library::{self, Guarded, Library, Progress};
use wineo_core::paths::Paths;
use wineo_core::view::{CollectionError, ProgressOutput};

use super::{json, library_state};
use crate::language::tr;
use crate::style;

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set where you are with environments: playing, on-hold, plan-to-play,
    /// beaten, completed, or abandoned
    Set(Set),
    /// Remove environments' progress
    Clear(Names),
}

#[derive(clap::Args)]
struct Set {
    /// Where you are: playing, on-hold, plan-to-play, beaten, completed, or
    /// abandoned
    #[arg(value_name = "VALUE", add = ArgValueCompleter::new(crate::completion::progress_values))]
    value: String,
    #[command(flatten)]
    names: Names,
}

#[derive(clap::Args)]
struct Names {
    /// Environments to change
    #[arg(
        value_name = "ENV",
        required = true,
        add = ArgValueCompleter::new(crate::completion::progress_environments)
    )]
    names: Vec<String>,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let (progress, args) = match &args.command {
        // Checked once up front, so a bad value writes nothing anywhere.
        Command::Set(set) => (Some(library_state::parse(&set.value)?), &set.names),
        Command::Clear(names) => (None, names),
    };
    let library = library_state::strict(paths)?;
    let mut output = ProgressOutput {
        progress,
        changed: Vec::new(),
        unchanged: Vec::new(),
        errors: Vec::new(),
    };
    // Each environment stands alone, so one that fails leaves the rest changed.
    for name in &args.names {
        let result = set(paths, &library, name, progress);
        if !args.json {
            report(&result, progress, name);
        }
        match result {
            Ok(true) => output.changed.push(name),
            Ok(false) => output.unchanged.push(name),
            Err(error) => output.errors.push(CollectionError {
                name: name.clone(),
                message: Message::of(&error),
            }),
        }
    }
    if args.json {
        json::print(&output)?;
    }
    Ok(if output.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Whether it changed anything.
fn set(
    paths: &Paths,
    library: &Library,
    name: &str,
    progress: Option<Progress>,
) -> anyhow::Result<bool> {
    Environment::ensure_exists(paths, name)?;
    let added = library.environments.get(name).and_then(|entry| entry.added);
    match library::set_progress_for(paths, name, added, progress)? {
        Guarded::Set(changed) => Ok(changed),
        Guarded::Gone => Err(library_state::Gone {
            name: name.to_owned(),
            saving: library_state::Saving::Progress,
        }
        .into()),
    }
}

/// One line for `name` as soon as it's done, like `tag`'s.
fn report(result: &anyhow::Result<bool>, progress: Option<Progress>, name: &str) {
    match (result, progress) {
        (Ok(true), Some(progress)) => {
            println!(
                "{}",
                tr!("progress-set", name = name, progress = progress.as_str())
            );
        }
        (Ok(true), None) => println!("{}", tr!("progress-cleared", name = name)),
        (Ok(false), Some(progress)) => {
            eprintln!(
                "{}",
                tr!(
                    "progress-already",
                    name = name,
                    progress = progress.as_str()
                )
            );
        }
        (Ok(false), None) => eprintln!("{}", tr!("progress-none", name = name)),
        (Err(error), _) => eprintln!(
            "{}",
            style::error_stderr(tr!("error-line", message = library_state::shown(error)))
        ),
    }
}
