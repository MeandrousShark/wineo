use std::process::ExitCode;

use anyhow::bail;
use wineo_core::paths::Paths;
use wineo_core::trash::{self, Selector};

use crate::cancel;
use crate::language::tr;
use crate::prompt;

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("selection").required(true).args(["id", "older_than", "all"])))]
pub struct Args {
    /// Delete one trash entry by ID
    #[arg(conflicts_with_all = ["older_than", "all"], add = clap_complete::ArgValueCompleter::new(crate::completion::trash_ids))]
    id: Option<String>,

    /// Delete entries strictly older than a positive number of days, e.g. 30d
    #[arg(long, value_name = "DAYS", conflicts_with = "all")]
    older_than: Option<String>,

    /// Delete every restorable trash entry
    #[arg(long)]
    all: bool,

    /// Confirm deletion without a terminal
    #[arg(long)]
    yes: bool,
}

fn parse_age(text: &str) -> anyhow::Result<u32> {
    let Some(days) = text.strip_suffix('d') else {
        bail!(tr!("prune-age-form"));
    };
    if days.starts_with('0') || days.is_empty() || !days.bytes().all(|b| b.is_ascii_digit()) {
        bail!(tr!("prune-age-form"));
    }
    let days: u32 = days.parse()?;
    if days == 0 {
        bail!(tr!("prune-age-positive"));
    }
    Ok(days)
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let selection = match (&args.id, &args.older_than, args.all) {
        (Some(id), None, false) => Selector::Id(id),
        (None, Some(age), false) => Selector::OlderThan(parse_age(age)?),
        (None, None, true) => Selector::All,
        _ => bail!(tr!("prune-select")),
    };
    let review = trash::review_prune(paths, selection)?;
    for (id, error) in &review.errors {
        eprintln!(
            "{}",
            tr!(
                "prune-review-failed",
                id = id.as_str(),
                error = error.to_string()
            )
        );
    }
    if review.entries.is_empty() && review.unreadable.is_empty() {
        println!("{}", tr!("prune-none-selected"));
        return Ok(if review.errors.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    println!("{}", tr!("prune-heading"));
    for entry in &review.entries {
        let id = entry.id.as_str();
        let name = entry.name.as_str();
        let removed = entry.removed_at.as_str();
        if entry.include_prefix {
            println!(
                "{}",
                tr!(
                    "prune-entry-with-prefix",
                    id = id,
                    name = name,
                    removed = removed
                )
            );
        } else {
            println!(
                "{}",
                tr!("prune-entry", id = id, name = name, removed = removed)
            );
        }
    }
    for entry in &review.unreadable {
        println!(
            "{}",
            tr!(
                "prune-entry-unreadable",
                id = entry.id.as_str(),
                scope = entry.scope().to_string(),
                reason = entry.reason.to_string()
            )
        );
    }
    if !args.yes {
        if !prompt::interactive() {
            bail!(tr!("prune-needs-terminal"));
        }
        if !prompt::confirm_once(&tr!("prune-question"), false)? {
            println!("{}", tr!("prune-canceled"));
            return Ok(cancel::exit_code());
        }
    }
    let mut failed = review.errors.len();
    for (id, result) in trash::prune_reviewed(paths, &review) {
        match result {
            Ok(()) => println!("{}", tr!("prune-pruned", id = id.as_str())),
            Err(err) => {
                failed += 1;
                eprintln!(
                    "{}",
                    tr!("prune-failed", id = id.as_str(), error = format!("{err:#}"))
                );
            }
        }
    }
    if failed > 0 {
        eprintln!("{}", tr!("prune-need-attention", count = failed));
    }
    Ok(if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::parse_age;

    #[test]
    fn age_requires_positive_whole_days() {
        assert_eq!(parse_age("30d").unwrap(), 30);
        for bad in ["0d", "-1d", "1.5d", "1w", "01d", "d", "4294967296d"] {
            assert!(parse_age(bad).is_err(), "{bad}");
        }
    }
}
