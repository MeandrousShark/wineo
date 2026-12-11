use std::process::ExitCode;

use wineo_core::paths::Paths;
use wineo_core::trash;

use crate::language::tr;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to remove
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    /// Also move the Wine prefix and snapshots to trash
    #[arg(long, alias = "delete-prefix")]
    include_prefix: bool,

    /// Remove it even when its GOG game is mid-update
    #[arg(long)]
    force: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let entry = trash::remove_with_force(
        paths,
        &args.name,
        args.include_prefix,
        args.force,
        &wineo_core::cancel::Token::new(),
        |event| {
            if event == trash::RemoveEvent::Waiting {
                eprintln!("{}", tr!("rm-waiting", name = args.name.as_str()));
            }
        },
    )?;
    for warning in &entry.warnings {
        eprintln!("{}", tr!("warning-line", message = warning.to_string()));
    }
    if args.include_prefix && entry.prefix_present == Some(false) {
        eprintln!("{}", tr!("rm-prefix-already-gone"));
    }
    if entry.desktop_removed > 0 {
        eprintln!(
            "{}",
            tr!("rm-desktop-entries", count = entry.desktop_removed)
        );
    }
    let prefix_was_left = !args.include_prefix && entry.prefix_present == Some(true);
    if args.include_prefix && entry.prefix_present == Some(true) {
        println!(
            "{}",
            tr!(
                "rm-removed-with-prefix",
                name = entry.name.as_str(),
                id = entry.id.as_str()
            )
        );
    } else {
        println!(
            "{}",
            tr!(
                "rm-removed",
                name = entry.name.as_str(),
                id = entry.id.as_str()
            )
        );
    }
    if let Some(prefix) = entry.prefix_left {
        if entry.prefix_present == Some(false) {
            println!(
                "{}",
                tr!("rm-prefix-absent", path = prefix.display().to_string())
            );
        } else {
            println!(
                "{}",
                tr!("rm-prefix-left", path = prefix.display().to_string())
            );
        }
    }
    if let Some(snapshots) = entry.snapshots_left
        && snapshots.is_dir()
        && std::fs::read_dir(&snapshots)?.next().is_some()
    {
        println!(
            "{}",
            tr!("rm-snapshots-left", path = snapshots.display().to_string())
        );
    }
    println!("{}", tr!("rm-restore-with", id = entry.id.as_str()));
    if prefix_was_left {
        println!("{}", tr!("rm-prune-prefix-stays", id = entry.id.as_str()));
    } else {
        println!("{}", tr!("rm-prune", id = entry.id.as_str()));
    }
    Ok(ExitCode::SUCCESS)
}
