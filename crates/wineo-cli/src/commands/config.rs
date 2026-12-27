use std::fs;
use std::io;
use std::process::ExitCode;

use crate::language::{Told, tr};
use anyhow::bail;
use wineo_core::environment::Environment;
use wineo_core::name;
use wineo_core::paths::Paths;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to show, or the global config if left out
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: Option<String>,

    /// Print the file's path instead of its contents
    #[arg(long)]
    path: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    // Deliberately doesn't parse the file, so a broken config can still be found and fixed.
    let file = match &args.name {
        Some(env) if !name::is_valid(env) => bail!(wineo_core::Error::InvalidName(env.clone())),
        Some(env) => {
            Environment::ensure_exists(paths, env)?;
            let file = paths.environment_config(env);
            if !file.exists() {
                bail!(wineo_core::Error::UnknownEnvironment(env.clone()));
            }
            file
        }
        None => paths.global_config(),
    };

    if args.path {
        println!("{}", file.display());
        return Ok(ExitCode::SUCCESS);
    }
    match fs::read_to_string(&file) {
        Ok(text) => print!("{text}"),
        Err(err) if err.kind() == io::ErrorKind::NotFound && args.name.is_none() => {
            eprintln!(
                "{}",
                tr!("config-no-global", path = file.display().to_string())
            );
        }
        Err(err) => {
            return Err(err).told({
                let path = file.display().to_string();
                move || tr!("notes-file-unreadable", path = path.as_str())
            });
        }
    }
    Ok(ExitCode::SUCCESS)
}
