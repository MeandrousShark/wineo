use std::process::ExitCode;

use crate::language::{self, tr};
use clap::Subcommand;
use wineo_core::paths::Paths;
use wineo_core::trash::{self, Phase};

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// List retained entries and unfinished operations
    List,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    match args.action {
        None | Some(Action::List) => {
            let now = jiff::Timestamp::now();
            let survey = trash::survey(paths)?;
            let mut rows: Vec<_> = survey
                .entries
                .into_iter()
                .map(|entry| {
                    // A damaged manifest should still list, so show its raw time
                    let removed = match entry.removed_at.parse::<jiff::Timestamp>() {
                        Ok(at) => crate::words::relative(now, at),
                        Err(_) => entry.removed_at.clone(),
                    };
                    let state = match entry.phase {
                        Phase::Trashed if entry.prefix_present != Some(true) => String::new(),
                        Phase::Trashed => {
                            if entry.include_prefix {
                                tr!("trash-prefix-included")
                            } else {
                                tr!("trash-prefix-left")
                            }
                        }
                        Phase::Removing => tr!("trash-removal-interrupted"),
                        Phase::Restoring => tr!("trash-restoration-interrupted"),
                        Phase::Pruning => tr!("trash-prune-interrupted"),
                    };
                    [
                        entry.id,
                        entry.name,
                        tr!("trash-removed", ago = removed),
                        state,
                    ]
                })
                .collect();
            rows.extend(survey.unreadable.into_iter().map(|entry| {
                let scope = tr!("trash-blocks", scope = language::text(&entry.scope()));
                [
                    entry.id,
                    scope,
                    tr!("trash-unreadable"),
                    tr!(
                        "trash-unreadable-reason",
                        reason = language::message(&entry.reason).whole()
                    ),
                ]
            }));
            if rows.is_empty() {
                eprintln!("{}", tr!("trash-empty"));
            }
            for line in super::table::render_columns(&rows) {
                println!("{line}");
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
