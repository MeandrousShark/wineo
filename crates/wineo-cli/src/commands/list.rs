use std::process::ExitCode;

use jiff::Timestamp;
use wineo_core::details::Genre;
use wineo_core::library::Progress;
use wineo_core::paths::Paths;
use wineo_core::report::{self, OverviewFilter};
use wineo_core::search::{Field, Search};
use wineo_core::time::LocalZone;

use super::table::{self, SavedGenres};
use super::{details as looked_up, json, library_state};
use crate::language::tr;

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
    /// Show environments with every given genre, or `none` for those without
    /// one
    #[arg(
        long = "genre",
        value_name = "GENRE",
        add = clap_complete::ArgValueCompleter::new(crate::completion::list_genres)
    )]
    genres: Vec<String>,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
    /// Show environments whose title, name, or a tag matches these words
    #[arg(value_name = "SEARCH")]
    search: Vec<String>,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let genres = args
        .genres
        .iter()
        .map(|value| looked_up::parse_genre(value))
        .collect::<anyhow::Result<Vec<_>>>()?;
    // No tags at all still make a config that can't be read an error, since
    // there's no telling whether its game has the genre.
    let tags = (!args.tags.is_empty() || !genres.is_empty()).then_some(args.tags.as_slice());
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
    let saved = if genres.is_empty() && !args.json {
        SavedGenres::default()
    } else {
        let games = overview.environments.iter();
        SavedGenres::read(paths, games.filter_map(|game| game.store_id.as_ref()))
    };
    if !genres.is_empty() {
        overview.environments.retain(|environment| {
            let known = &saved.of(environment.store_id.as_ref()).known;
            genres.iter().all(|wanted| match wanted {
                Some(genre) => known.contains(genre),
                None => known.is_empty(),
            })
        });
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
        json::print(&gathered.json(&saved))?;
    } else {
        gathered.print_errors();
        for line in table::render(&gathered.rows) {
            println!("{line}");
        }
        if gathered.rows.is_empty() && !genres.is_empty() {
            let only = args.tags.is_empty() && progress.is_empty() && search.is_empty();
            println!("{}", no_genre_match(&genres, only));
        } else if gathered.rows.is_empty() && !progress.is_empty() {
            let tags = (!args.tags.is_empty()).then(|| args.tags.join(&tr!("list-and")));
            let typed = (!search.is_empty()).then_some(typed);
            println!("{}", no_progress_match(tags.as_deref(), &progress, typed));
        } else if gathered.rows.is_empty() && !search.is_empty() {
            if args.tags.is_empty() {
                println!("{}", tr!("list-no-match", typed = typed));
            } else {
                println!(
                    "{}",
                    tr!(
                        "list-no-tagged-match",
                        tags = args.tags.join(&tr!("list-and")),
                        typed = typed
                    )
                );
            }
        } else if gathered.rows.is_empty() && !args.tags.is_empty() {
            println!(
                "{}",
                tr!("list-none-tagged", tags = args.tags.join(&tr!("list-and")))
            );
        } else if gathered.rows.is_empty() && !gathered.failed() {
            // On stderr like `status`, so piped output stays empty.
            eprintln!("{}", tr!("list-empty"));
        }
    }
    Ok(if gathered.failed() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// What `list --genre` says when nothing matched. `only` is whether there was
/// no other kind of filter.
fn no_genre_match(genres: &[Option<Genre>], only: bool) -> String {
    let mut keys: Vec<&str> = Vec::new();
    for key in genres.iter().flatten().map(|genre| genre.key()) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    match (only, keys.is_empty(), genres.contains(&None)) {
        (true, false, false) => tr!("list-genre", keys = keys.join(&tr!("list-and"))),
        (true, true, _) => tr!("list-without-genre"),
        _ => tr!("list-no-filtered-match"),
    }
}

/// What `list --progress` says when nothing matched, one whole sentence for
/// each combination of filters.
fn no_progress_match(
    tags: Option<&str>,
    progress: &[Option<Progress>],
    typed: Option<&str>,
) -> String {
    let mut keys: Vec<&str> = Vec::new();
    for key in progress.iter().flatten().map(|progress| progress.as_str()) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let keys = keys.join(&tr!("list-or"));
    let none = progress.contains(&None);
    match (tags, keys.is_empty(), none, typed) {
        (None, false, false, None) => tr!("list-progress", keys = keys),
        (None, true, _, None) => tr!("list-without-progress"),
        (None, false, true, None) => tr!("list-progress-or-without", keys = keys),
        (Some(tags), false, false, None) => tr!("list-tagged-progress", tags = tags, keys = keys),
        (Some(tags), true, _, None) => tr!("list-tagged-without-progress", tags = tags),
        (Some(tags), false, true, None) => {
            tr!("list-tagged-progress-or-without", tags = tags, keys = keys)
        }
        (None, false, false, Some(typed)) => {
            tr!("list-progress-match", keys = keys, typed = typed)
        }
        (None, true, _, Some(typed)) => tr!("list-without-progress-match", typed = typed),
        (None, false, true, Some(typed)) => {
            tr!("list-progress-or-without-match", keys = keys, typed = typed)
        }
        (Some(tags), false, false, Some(typed)) => tr!(
            "list-tagged-progress-match",
            tags = tags,
            keys = keys,
            typed = typed
        ),
        (Some(tags), true, _, Some(typed)) => {
            tr!(
                "list-tagged-without-progress-match",
                tags = tags,
                typed = typed
            )
        }
        (Some(tags), false, true, Some(typed)) => tr!(
            "list-tagged-progress-or-without-match",
            tags = tags,
            keys = keys,
            typed = typed
        ),
    }
}
