use std::process::ExitCode;

use jiff::Timestamp;
use wineo_core::paths::Paths;
use wineo_core::report::{self, OverviewFilter};
use wineo_core::search::{Field, Search};
use wineo_core::time::LocalZone;

use super::table;
use super::{json, library_state};

#[derive(clap::Args)]
pub struct Args {
    /// Show environments with every given tag
    #[arg(
        long = "tag",
        value_name = "TAG",
        add = clap_complete::ArgValueCompleter::new(crate::completion::tags)
    )]
    tags: Vec<String>,
    /// Show environments with any of the given progress values, or `none`
    /// for those without one
    #[arg(
        long = "progress",
        value_name = "VALUE",
        add = clap_complete::ArgValueCompleter::new(crate::completion::list_progress_values)
    )]
    progress: Vec<String>,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
    /// Show environments whose title, name, or a tag matches these words
    #[arg(value_name = "SEARCH")]
    search: Vec<String>,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let tags = (!args.tags.is_empty()).then_some(args.tags.as_slice());
    let progress = args
        .progress
        .iter()
        .map(|value| library_state::parse_filter(value))
        .collect::<anyhow::Result<Vec<_>>>()?;
    // Filtering on a file that can't be read would show the wrong games.
    let library = if progress.is_empty() {
        library_state::lenient(paths)
    } else {
        library_state::strict(paths)?
    };
    let now = Timestamp::now();
    let tz = LocalZone::new();
    let mut overview = report::overview(
        paths,
        OverviewFilter {
            tags,
            running_only: false,
        },
        &library,
    )?;
    // A game has one value, so any of those given matches.
    if !progress.is_empty() {
        overview
            .environments
            .retain(|environment| progress.contains(&environment.progress));
    }
    let typed = args.search.join(" ");
    let typed = typed.trim();
    let search = Search::new(typed);
    // Errors stay whatever the search, so a broken config still fails the run.
    if !search.is_empty() {
        overview.environments.retain(|environment| {
            [&environment.title, &environment.name]
                .into_iter()
                .chain(&environment.tags)
                .any(|text| search.matches(&Field::new(text)))
        });
    }
    let gathered = table::format_overview(overview, now, &tz);
    if args.json {
        json::print(&gathered.json())?;
    } else {
        gathered.print_errors();
        for line in table::render(&gathered.rows) {
            println!("{line}");
        }
        let with_progress = if args.progress.is_empty() {
            String::new()
        } else {
            format!(" with progress {}", args.progress.join(" or "))
        };
        if gathered.rows.is_empty() && !search.is_empty() {
            if args.tags.is_empty() {
                println!("No environments{with_progress} match \"{typed}\".");
            } else {
                println!(
                    "No environments tagged {}{with_progress} match \"{typed}\".",
                    args.tags.join(" and ")
                );
            }
        } else if gathered.rows.is_empty() && !args.progress.is_empty() {
            if args.tags.is_empty() {
                println!("No environments{with_progress}");
            } else {
                println!(
                    "No environments tagged {}{with_progress}",
                    args.tags.join(" and ")
                );
            }
        } else if gathered.rows.is_empty() && !args.tags.is_empty() {
            println!("No environments are tagged {}", args.tags.join(" and "));
        } else if gathered.rows.is_empty() && !gathered.failed() {
            // On stderr like `status`, so piped output stays empty.
            eprintln!("No environments. Create one with: wineo new");
        }
    }
    Ok(if gathered.failed() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
