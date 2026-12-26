use std::process::ExitCode;

use anyhow::bail;
use wineo_core::leftover::{self, Review, shown};
use wineo_core::paths::Paths;
use wineo_core::trash;

use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::prompt;
use crate::style;
use crate::words;

/// How much of what's in a leftover prefix is listed without `--verbose`.
const FEW: usize = 10;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to remove, or with --leftover a prefix's folder name
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    /// Also move the Wine prefix and snapshots to trash
    #[arg(long, alias = "delete-prefix")]
    include_prefix: bool,

    /// Remove it even when its GOG game is mid-update
    #[arg(long)]
    force: bool,

    /// Move a prefix no environment uses to trash
    #[arg(long, conflicts_with_all = ["include_prefix", "force"])]
    leftover: bool,

    /// Move it without asking for confirmation
    #[arg(long, requires = "leftover")]
    yes: bool,
}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    if args.leftover {
        return match remove_leftover(paths, &args.name, args.yes, verbose) {
            // One that was stopped later says what it left.
            Err(error) if cancel::core(&error) && error.chain().count() == 1 => {
                eprintln!("{}", tr!("rm-leftover-canceled"));
                Ok(cancel::exit_code())
            }
            result => result,
        };
    }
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
        eprintln!("{}", language::warning_line(warning));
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

fn remove_leftover(
    paths: &Paths,
    name: &str,
    yes: bool,
    verbose: bool,
) -> anyhow::Result<ExitCode> {
    // Only while something is measured or moved, so that Ctrl+C ends the
    // question as it does any other.
    let review = {
        let cancellation = Cancellation::new()?;
        leftover::review(paths, name, &cancellation.token)?
    };
    print_review(&review, verbose);
    if !yes {
        if !prompt::interactive() {
            bail!(tr!("rm-leftover-needs-terminal"));
        }
        if !prompt::confirm_once(&tr!("rm-leftover-question"), false)? {
            println!("{}", tr!("rm-leftover-canceled"));
            return Ok(cancel::exit_code());
        }
    }
    let cancellation = Cancellation::new()?;
    let entry = leftover::move_to_trash(paths, &review, &cancellation.token, |event| {
        match event {
            trash::RemoveEvent::Waiting => {
                eprintln!("{}", tr!("rm-waiting", name = review.name()));
            }
            trash::RemoveEvent::Reading => eprintln!("{}", tr!("rm-leftover-moving")),
            // Nothing after the reading takes long.
            trash::RemoveEvent::Moving => {}
        }
    })?;
    for warning in &entry.warnings {
        eprintln!("{}", language::warning_line(warning));
    }
    println!(
        "{}",
        tr!(
            "rm-leftover-moved",
            path = shown(&review.path),
            id = entry.id.as_str(),
            name = entry.name.as_str()
        )
    );
    println!("{}", tr!("rm-restore-with", id = entry.id.as_str()));
    println!("{}", tr!("rm-prune", id = entry.id.as_str()));
    Ok(ExitCode::SUCCESS)
}

fn print_review(review: &Review, verbose: bool) {
    println!("{}", tr!("rm-leftover-review"));
    println!("{}", tr!("review-prefix", path = shown(&review.path)));
    println!(
        "{}",
        tr!("rm-leftover-size", size = style::size(review.size))
    );
    if let Some(changed) = review.changed {
        let when = words::relative(jiff::Timestamp::now(), changed);
        println!("{}", tr!("rm-leftover-changed", when = when));
    }
    if review.items.is_empty() {
        println!("{}", tr!("rm-leftover-items-none"));
    } else {
        println!("{}", tr!("rm-leftover-items"));
    }
    let most = if verbose { review.items.len() } else { FEW };
    for item in review.items.iter().take(most) {
        println!("    {}  {}", item.path, style::size(item.size));
    }
    if let Some(hidden) = review.items.len().checked_sub(most).filter(|&n| n > 0) {
        println!("{}", tr!("rm-leftover-items-more", count = hidden));
    }
    println!("{}", tr!("rm-leftover-name", name = review.name()));
    if let Some(snapshots) = review.snapshots() {
        println!(
            "{}",
            tr!(
                "rm-leftover-snapshots",
                labels = shown(review.snapshot_labels().join(", ")),
                path = shown(snapshots)
            )
        );
    }
    for path in review.snapshots_staying() {
        println!("{}", tr!("rm-leftover-snapshots-stay", path = shown(path)));
    }
    println!("{}", tr!("rm-leftover-unchecked"));
}
