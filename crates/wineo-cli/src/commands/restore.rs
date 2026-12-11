use std::process::ExitCode;

use crate::language::tr;
use anyhow::bail;
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::trash::{self, Phase};

#[derive(clap::Args)]
pub struct Args {
    /// Trash entry ID
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::trash_ids))]
    id: String,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let entry = trash::inspect(paths, &args.id)?;
    if entry.phase != Phase::Trashed {
        bail!(tr!("restore-interrupted", id = args.id.as_str()));
    }
    for warning in trash::restore(paths, &args.id)? {
        eprintln!("{}", tr!("warning-line", message = warning.to_string()));
    }
    println!(
        "{}",
        tr!(
            "restore-restored",
            name = entry.name.as_str(),
            id = args.id.as_str()
        )
    );
    if Environment::load(paths, &entry.name).is_err() {
        eprintln!(
            "{}",
            tr!("restore-config-invalid", name = entry.name.as_str())
        );
    }
    Ok(ExitCode::SUCCESS)
}
