use std::process::ExitCode;

use jiff::Timestamp;
use wineo_core::details::Genre;
use wineo_core::library::{Progress, SortKey};
use wineo_core::paths::Paths;
use wineo_core::refresh::RefreshSnapshot;
use wineo_core::report::{self, Game, Order, OverviewEnvironment, OverviewFilter};
use wineo_core::search::{Field, Search};
use wineo_core::source::Source;
use wineo_core::time::LocalZone;
use wineo_core::view::{CollectionError, ListOutput, ListedOutput, StatusOutput, genre_keys};

use self::table::{Table, Terminal};
use super::table::{SavedGenres, print_errors};
use super::{details as looked_up, json, library_state};
use crate::language::{self, tr};
use crate::{style, words};

mod table;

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
    /// Show environments from any of the given stores or platforms, like
    /// steam or windows
    #[arg(
        long = "source",
        value_name = "SOURCE",
        add = clap_complete::ArgValueCompleter::new(crate::completion::list_sources)
    )]
    sources: Vec<String>,
    /// Leave out Steam games that aren't installed
    #[arg(long)]
    installed: bool,
    /// Show environments that are running or starting
    #[arg(long)]
    running: bool,
    /// Sort by name, last-played, playtime, added, source, or tags
    #[arg(
        long,
        value_name = "KEY",
        add = clap_complete::ArgValueCompleter::new(crate::completion::sort_keys)
    )]
    sort: Option<String>,
    /// Turn the order around
    #[arg(long)]
    reverse: bool,
    /// List favorites before the rest
    #[arg(
        long,
        value_name = "true|false",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        hide_possible_values = true
    )]
    favorites_first: Option<bool>,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
    /// Show environments whose title, name, or a tag matches these words
    #[arg(value_name = "SEARCH")]
    search: Vec<String>,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let filters = Filters::parse(&args)?;
    let sort = args.sort.as_deref().map(parse_sort).transpose()?;
    // Filtering or sorting on a file that can't be read would show the wrong
    // games, or the right ones in the wrong order.
    let needs_library = !filters.progress.is_empty()
        || sort == Some(SortKey::Added)
        || args.favorites_first == Some(true);
    let library = if needs_library {
        library_state::strict(paths)?
    } else {
        library_state::lenient(paths)
    };
    let now = Timestamp::now();
    let snapshot = RefreshSnapshot::read(paths)?;
    let mut overview = report::overview_from_snapshot(
        &snapshot,
        OverviewFilter {
            tags: filters.needs_config().then_some(filters.tags.as_slice()),
            running_only: false,
        },
        &library,
    );
    let mut environments = std::mem::take(&mut overview.environments);
    environments.retain(|environment| filters.match_without_genres(environment));
    // Read last, and once for the filter and what's printed, so the two agree
    // while another wineo is looking games up.
    let saved = if filters.genres.is_empty() && !args.json {
        SavedGenres::default()
    } else {
        let games = environments.iter();
        SavedGenres::read(paths, games.filter_map(|game| game.store_id.as_ref()))
    };
    environments
        .retain(|environment| filters.match_genres(&saved.of(environment.store_id.as_ref()).known));
    let (mut games, warnings) = report::games(&snapshot, environments, &library, now);
    let errors: Vec<CollectionError> = overview
        .errors
        .into_iter()
        .map(|error| CollectionError {
            name: error.name,
            message: error.message,
        })
        .collect();
    for warning in &warnings {
        eprintln!("{}", style::warning_stderr(language::warning_line(warning)));
    }
    if args.json {
        // What's saved never changes what a script gets.
        let order = Order {
            key: sort,
            reverse: args.reverse,
            favorites_first: args.favorites_first.unwrap_or(false),
        };
        report::sort(&mut games, order, |source| {
            source.label().map(str::to_owned)
        });
        json::print(&ListOutput {
            environments: games.iter().map(|game| listed(game, &saved)).collect(),
            errors: &errors,
        })?;
    } else {
        print_errors(&errors);
        let key = sort.unwrap_or(library.list.sort);
        let order = Order {
            key: Some(key),
            reverse: args.reverse,
            favorites_first: args.favorites_first.unwrap_or(library.list.favorites_first),
        };
        report::sort(&mut games, order, words::source);
        let terminal = Terminal::stdout();
        let table = Table::new(&games, order.favorites_first, now, &LocalZone::new());
        match terminal {
            _ if games.is_empty() => {
                if let Some(line) = filters.no_match() {
                    // A sentence on stdout would pass for a game to a script.
                    match terminal {
                        Some(_) => println!("{line}"),
                        None => eprintln!("{line}"),
                    }
                } else if errors.is_empty() {
                    eprintln!("{}", tr!("list-empty"));
                }
            }
            Some(terminal) => {
                for line in table.shown(terminal, key) {
                    println!("{line}");
                }
                let total = filters.any().then_some(overview.total);
                println!("\n{}", table.count(total));
            }
            None => {
                for line in table.piped() {
                    println!("{line}");
                }
            }
        }
    }
    Ok(if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn listed<'a>(game: &'a Game, genres: &SavedGenres) -> ListedOutput<'a> {
    let environment = &game.environment;
    ListedOutput {
        status: StatusOutput {
            hooks: environment.hooks.clone(),
            emulation: environment.emulation.as_ref(),
            progress: environment.progress,
            genres: Some(genre_keys(genres.of(environment.store_id.as_ref()))),
            ..StatusOutput::new(
                &environment.name,
                &environment.status,
                environment.busy,
                environment.unresolved,
                &environment.tags,
                environment.kind.as_ref(),
            )
        },
        title: &environment.title,
        source: environment.source.as_ref().and_then(Source::id),
        // Steam may have playtime for a game whose config can't say it's
        // Steam's, so a zero isn't known to be one.
        playtime_seconds: game
            .seconds
            .filter(|seconds| *seconds > 0 || game.environment.source.is_some()),
        last_played: game.last_played,
        added: game.added,
    }
}

fn parse_sort(value: &str) -> anyhow::Result<SortKey> {
    SortKey::parse(value).ok_or_else(|| {
        let value = value.to_owned();
        language::told(move || {
            tr!(
                "list-sort-unknown",
                value = value.as_str(),
                keys = language::list(&SortKey::ALL.map(SortKey::as_str))
            )
        })
    })
}

fn parse_source(value: &str) -> anyhow::Result<&'static str> {
    Source::ids().find(|id| *id == value).ok_or_else(|| {
        let value = value.to_owned();
        language::told(move || {
            tr!(
                "list-source-unknown",
                value = value.as_str(),
                ids = language::list(&Source::ids().collect::<Vec<_>>())
            )
        })
    })
}

struct Filters {
    progress: Vec<Option<Progress>>,
    genres: Vec<Option<Genre>>,
    sources: Vec<&'static str>,
    installed: bool,
    running: bool,
    tags: Vec<String>,
    typed: String,
    search: Search,
}

impl Filters {
    fn parse(args: &Args) -> anyhow::Result<Self> {
        let typed = args.search.join(" ").trim().to_owned();
        Ok(Self {
            genres: args
                .genres
                .iter()
                .map(|value| looked_up::parse_genre(value))
                .collect::<anyhow::Result<_>>()?,
            progress: args
                .progress
                .iter()
                .map(|value| library_state::parse_filter(value))
                .collect::<anyhow::Result<_>>()?,
            sources: args
                .sources
                .iter()
                .map(|value| parse_source(value))
                .collect::<anyhow::Result<_>>()?,
            installed: args.installed,
            running: args.running,
            tags: args.tags.clone(),
            search: Search::new(&typed),
            typed,
        })
    }

    /// Whether a config that can't be read is an error, since there's no
    /// telling whether its game matches.
    fn needs_config(&self) -> bool {
        !self.tags.is_empty()
            || !self.genres.is_empty()
            || !self.sources.is_empty()
            || self.installed
    }

    fn any(&self) -> bool {
        self.needs_config() || !self.progress.is_empty() || self.running || !self.search.is_empty()
    }

    fn match_without_genres(&self, environment: &OverviewEnvironment) -> bool {
        // A game has one progress and one source, so any of those given does.
        (self.progress.is_empty() || self.progress.contains(&environment.progress))
            && (self.sources.is_empty()
                || environment
                    .source
                    .as_ref()
                    .and_then(Source::id)
                    .is_some_and(|id| self.sources.contains(&id)))
            && (!self.installed || environment.is_installed())
            && (!self.running || environment.is_running())
            && (self.search.is_empty()
                || [&environment.title, &environment.name]
                    .into_iter()
                    .chain(&environment.tags)
                    .any(|text| self.search.matches(&Field::new(text))))
    }

    fn match_genres(&self, known: &[Genre]) -> bool {
        self.genres.iter().all(|wanted| match wanted {
            Some(genre) => known.contains(genre),
            None => known.is_empty(),
        })
    }

    /// What to say when nothing matched, or None without a filter.
    fn no_match(&self) -> Option<String> {
        if !self.any() {
            return None;
        }
        // Tags, progress, and a search have a sentence together; the others
        // have one each.
        let older = !self.tags.is_empty() || !self.progress.is_empty() || !self.search.is_empty();
        let others = [
            !self.genres.is_empty(),
            !self.sources.is_empty(),
            self.installed,
            self.running,
        ];
        let others = others.into_iter().filter(|given| *given).count();
        if others > 1 || (others == 1 && older) {
            return Some(tr!("list-no-filtered-match"));
        }
        if !self.genres.is_empty() {
            return Some(no_genre_match(&self.genres));
        }
        if !self.sources.is_empty() {
            let mut ids = self.sources.clone();
            ids.sort_unstable();
            ids.dedup();
            return Some(tr!("list-no-source", ids = ids.join(&tr!("list-or"))));
        }
        if self.installed {
            return Some(tr!("list-none-installed"));
        }
        if self.running {
            return Some(tr!("list-none-running"));
        }
        let tags = (!self.tags.is_empty()).then(|| self.tags.join(&tr!("list-and")));
        let typed = (!self.search.is_empty()).then_some(self.typed.as_str());
        Some(match (tags, typed) {
            (tags, typed) if !self.progress.is_empty() => {
                no_progress_match(tags.as_deref(), &self.progress, typed)
            }
            (Some(tags), Some(typed)) => {
                tr!("list-no-tagged-match", tags = tags, typed = typed)
            }
            (Some(tags), None) => tr!("list-none-tagged", tags = tags),
            (None, typed) => tr!("list-no-match", typed = typed.unwrap_or_default()),
        })
    }
}

/// What `list --genre` says when nothing matched.
fn no_genre_match(genres: &[Option<Genre>]) -> String {
    let mut keys: Vec<&str> = Vec::new();
    for key in genres.iter().flatten().map(|genre| genre.key()) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    match (keys.is_empty(), genres.contains(&None)) {
        (false, false) => tr!("list-genre", keys = keys.join(&tr!("list-and"))),
        (true, _) => tr!("list-without-genre"),
        (false, true) => tr!("list-no-filtered-match"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::testing_tests::assert_all_english;

    /// The joining of a list is core's, and the test language has none.
    #[test]
    fn an_unknown_sort_or_source_is_refused_in_one_language() {
        assert_all_english(|| crate::error_message(&parse_sort("nope").unwrap_err()));
        assert_all_english(|| crate::error_message(&parse_source("nope").unwrap_err()));
    }
}
