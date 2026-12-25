use std::process::ExitCode;

use anyhow::bail;
use clap::Subcommand;
use clap_complete::ArgValueCompleter;
use wineo_core::capabilities::Feature;
use wineo_core::config::{GlobalConfig, Kind};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::snapshot::{self, CreateInspection, RestoreInspection};

use super::transfer::{self, Cancellation};
use crate::cancel;
use crate::language::tr;
use crate::prompt;
use crate::words;

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Save the prefix and config under a new label
    Create {
        /// Environment to snapshot
        #[arg(add = ArgValueCompleter::new(crate::completion::environments))]
        env: String,
        /// Name for the new snapshot
        label: String,
    },
    /// List an environment's snapshots
    List {
        /// Environment whose snapshots to list
        #[arg(add = ArgValueCompleter::new(crate::completion::environments))]
        env: String,
    },
    /// Restore the saved prefix and config
    Restore {
        /// Environment to restore
        #[arg(add = ArgValueCompleter::new(crate::completion::environments))]
        env: String,
        /// Snapshot to restore
        #[arg(add = ArgValueCompleter::new(crate::completion::snapshots))]
        label: String,
        /// Accept the reviewed restore without a terminal prompt
        #[arg(long)]
        yes: bool,
    },
    /// Remove a named snapshot
    #[command(visible_alias = "rm", alias = "delete")]
    Remove {
        /// Environment the snapshot belongs to
        #[arg(add = ArgValueCompleter::new(crate::completion::environments))]
        env: String,
        /// Snapshot to remove
        #[arg(add = ArgValueCompleter::new(crate::completion::snapshots))]
        label: String,
    },
    /// Roll back an interrupted restore
    Recover {
        /// Environment to roll back
        #[arg(add = ArgValueCompleter::new(crate::completion::environments))]
        env: String,
    },
}

impl Args {
    /// What the subcommand needs that some platforms don't have. Listing and
    /// removing only read and delete what's saved, and recovering an
    /// interrupted restore puts saved bytes back, so they work anywhere.
    pub fn needs(&self) -> Option<Feature> {
        match self.command {
            Command::Create { .. } | Command::Restore { .. } => Some(Feature::Snapshots),
            Command::List { .. } | Command::Remove { .. } | Command::Recover { .. } => None,
        }
    }
}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    let name = match &args.command {
        Command::Create { env, .. }
        | Command::List { env }
        | Command::Restore { env, .. }
        | Command::Remove { env, .. }
        | Command::Recover { env } => env,
    };
    // A launcher's prefix is never snapshotted, whatever the subcommand.
    if let Ok(environment) = Environment::load(paths, name)
        && let Kind::Proxied(_) = environment.config.kind
    {
        return Err(environment.config.no_prefix(name).into());
    }
    match args.command {
        Command::Create { env, label } => create(paths, &env, &label, verbose),
        Command::List { env } => {
            let snapshots = snapshot::list(paths, &env)?;
            if snapshots.is_empty() {
                println!("{}", tr!("snapshot-none", name = env.as_str()));
            } else {
                for item in snapshots {
                    println!("{}\t{}", item.label, item.created_at);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Restore { env, label, yes } => restore(paths, &env, &label, yes),
        Command::Remove { env, label } => {
            snapshot::delete(paths, &env, &label)?;
            println!(
                "{}",
                tr!(
                    "snapshot-removed",
                    label = label.as_str(),
                    name = env.as_str()
                )
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Recover { env } => {
            snapshot::recover(paths, &env)?;
            println!("{}", tr!("snapshot-recovered", name = env.as_str()));
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn create(paths: &Paths, env: &str, label: &str, verbose: bool) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    transfer::wait_idle(paths, &global, env)?;
    let reviewed = snapshot::inspect_create(paths, &global, env, label)?;
    print_create_review(&reviewed, verbose);
    let cancellation = Cancellation::new()?;
    let result = snapshot::create_reviewed(
        paths,
        &global,
        &reviewed,
        &cancellation.token,
        transfer::copy_progress(),
    );
    match result {
        Ok(item) => {
            println!(
                "{}",
                tr!("snapshot-created", label = item.label.as_str(), name = env)
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if error.is::<snapshot::Canceled>() => {
            eprintln!("{}", tr!("snapshot-canceled"));
            Ok(cancel::exit_code())
        }
        Err(error) => Err(error),
    }
}

fn restore(paths: &Paths, env: &str, label: &str, yes: bool) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    transfer::wait_idle(paths, &global, env)?;
    let reviewed = snapshot::inspect_restore(paths, &global, env, label)?;
    print_restore_review(paths, &reviewed);
    if !yes {
        if !prompt::interactive() {
            bail!(tr!("snapshot-restore-needs-terminal"));
        }
        if !prompt::confirm_once(
            &tr!("snapshot-restore-question", name = env, label = label),
            false,
        )? {
            println!("{}", tr!("snapshot-restore-canceled"));
            return Ok(cancel::exit_code());
        }
    }
    let cancellation = Cancellation::new()?;
    let result = snapshot::restore_reviewed(
        paths,
        &global,
        &reviewed,
        &cancellation.token,
        transfer::copy_progress(),
    );
    match result {
        Ok(outcome) => {
            println!("{}", tr!("snapshot-restored", name = env, label = label));
            if let Some(gog_id) = &outcome.gog_id_added {
                println!(
                    "{}",
                    tr!("snapshot-gog-id-back", id = gog_id.to_string(), name = env)
                );
            }
            if let Some(epic_id) = &outcome.epic_id_added {
                println!(
                    "{}",
                    tr!(
                        "snapshot-epic-id-back",
                        id = epic_id.to_string(),
                        name = env
                    )
                );
            }
            if let Some(path) = outcome.retained_old_prefix {
                println!(
                    "{}",
                    tr!("snapshot-old-subvolume", path = path.display().to_string())
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if error.is::<snapshot::Canceled>() => {
            eprintln!("{}", tr!("snapshot-restore-canceled"));
            Ok(cancel::exit_code())
        }
        Err(error) => Err(error),
    }
}

fn print_create_review(reviewed: &CreateInspection, verbose: bool) {
    for line in [
        tr!(
            "snapshot-review",
            name = reviewed.name.as_str(),
            label = reviewed.label.as_str()
        ),
        tr!(
            "review-prefix",
            path = reviewed.prefix.display().to_string()
        ),
        tr!(
            "review-save-to",
            path = reviewed.snapshot.display().to_string()
        ),
        tr!("review-runner", runner = reviewed.runner.to_string()),
        tr!(
            "review-layout",
            layout = words::prefix_layout(reviewed.layout)
        ),
    ] {
        println!("{line}");
    }
    transfer::print_external_links(
        &tr!("links-external"),
        &reviewed.external_dependencies,
        verbose,
        &tr!("links-not-included"),
    );
    println!("{}", tr!("snapshot-must-be-idle"));
}

fn print_restore_review(paths: &Paths, reviewed: &RestoreInspection) {
    let config = if reviewed.current_config == reviewed.saved_config {
        tr!("snapshot-review-config-unchanged")
    } else {
        tr!("snapshot-review-config-restored")
    };
    for line in [
        tr!(
            "snapshot-restore-review",
            name = reviewed.name.as_str(),
            label = reviewed.label.as_str()
        ),
        tr!(
            "snapshot-review-snapshot",
            path = reviewed.snapshot.display().to_string()
        ),
        tr!(
            "snapshot-review-replace-prefix",
            path = reviewed.prefix.display().to_string()
        ),
        tr!(
            "snapshot-review-restore-config",
            path = paths
                .environment_config(&reviewed.name)
                .display()
                .to_string()
        ),
        tr!(
            "review-layout",
            layout = words::prefix_layout(reviewed.layout)
        ),
        tr!(
            "snapshot-review-current-runner",
            runner = reviewed.current_runner.to_string()
        ),
        tr!(
            "snapshot-review-saved-runner",
            runner = reviewed.saved_runner.to_string()
        ),
        tr!("snapshot-review-config", config = config),
    ] {
        println!("{line}");
    }
    println!("{}", tr!("snapshot-restore-replaces"));
}
