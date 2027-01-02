//! `wineo details`: what the stores say about a game, looked up when nothing
//! is saved yet.

use std::collections::HashSet;
use std::process::ExitCode;

use anyhow::{anyhow, bail};
use jiff::Timestamp;
use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::details::{
    self, Answered, Day, Details, End, Game, Genre, Language, Online, Report, Store, StoreId, Wait,
};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::report;
use wineo_core::text::Worded;
use wineo_core::time::{LocalZone, clock};
use wineo_core::view::{LookedUpOutput, NamedDetailsOutput};

use super::gog_support::warn;
use super::json;
use super::library_state::{self, NONE};
use super::table::aligned_rows;
use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::style;

mod missing;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to show
    #[arg(
        required_unless_present = "missing",
        add = clap_complete::ArgValueCompleter::new(crate::completion::environments)
    )]
    name: Option<String>,
    /// Ask again now instead of using the saved copy
    #[arg(long)]
    refresh: bool,
    /// Look up every game that has nothing saved
    #[arg(long, conflicts_with_all = ["name", "refresh", "json"])]
    missing: bool,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    match &args.name {
        Some(name) => one(paths, name, &args),
        None => missing::run(paths),
    }
}

/// The language to ask in and to show.
pub fn language() -> Language {
    Language::for_tag(wineo_l10n::active().tag)
}

/// Whether a game is to be asked about, going by what's saved.
enum Need {
    Ask,
    /// It has been answered, if only with that the source doesn't know it.
    Nothing,
    /// It failed, and isn't asked about again before then.
    Later(Timestamp),
}

impl Need {
    fn of(paths: &Paths, id: &StoreId, language: Language) -> Self {
        match details::load(paths, id, id.kept_in(language)) {
            None => Self::Ask,
            Some(saved) if saved.copy.is_some() => Self::Nothing,
            Some(saved) if saved.is_due(Timestamp::now()) => Self::Ask,
            Some(saved) if saved.failures == 0 => Self::Nothing,
            Some(saved) => Self::Later(saved.ask_again),
        }
    }
}

fn one(paths: &Paths, name: &str, args: &Args) -> anyhow::Result<ExitCode> {
    let environment = Environment::load(paths, name)?;
    let library = library_state::lenient(paths);
    let entry = library.environments.get(name);
    let game = Game::new(&environment.config, entry.and_then(|entry| entry.app_id));
    let Some(id) = game.store_id() else {
        bail!(tr!("details-no-id", name = name));
    };
    let language = language();
    let need = Need::of(paths, &id, language);
    let mut fresh = None;
    let mut problem = None;
    if args.refresh || matches!(need, Need::Ask) {
        match ask_one(paths, &id, language, args.refresh) {
            Ok((End::Canceled, _)) => return Ok(cancel::exit_code()),
            Ok((end, report)) => {
                problem = stopped(id.store(), end);
                if let Some(report) = report {
                    problem = problem.or_else(|| failed(name, &report));
                    if let Some(said) = unsaved(name, &report) {
                        warn(said);
                    }
                    fresh = Some(report.saved);
                }
            }
            Err(error) => problem = Some(error),
        }
    } else if let Need::Later(at) = need {
        problem = Some(anyhow!(tr!(
            "details-failed-before",
            name = name,
            when = when(at)
        )));
    }
    // Only for where Steam is, which names a Steam game.
    let global = GlobalConfig::load(paths).unwrap_or_default();
    let title = report::title_of(paths, &global, &environment);
    let shown = details::show_with(
        paths,
        game,
        &title,
        language,
        fresh.as_ref(),
        Timestamp::now(),
    );
    let Some(details) = shown.known() else {
        return Err(problem.unwrap_or_else(|| anyhow!(tr!("details-none", name = name))));
    };
    if let Some(problem) = problem {
        warn(
            language::error(&problem)
                .inside(|reason| tr!("details-not-refreshed", reason = reason)),
        );
    }
    if args.json {
        json::print(&NamedDetailsOutput {
            name,
            looked_up: LookedUpOutput::new(&shown),
        })?;
        return Ok(ExitCode::SUCCESS);
    }
    let title = details::clean_name(&title).unwrap_or_else(|| name.to_owned());
    println!("{}", style::title(title));
    if let Some(summary) = &details.summary {
        println!("{summary}");
    }
    let mut rows = rows(details);
    if let Some(store) = shown.links.store {
        rows.push((tr!("details-store-page"), store));
    }
    rows.push(("PCGamingWiki".to_owned(), shown.links.pcgamingwiki));
    println!();
    for line in aligned_rows(rows) {
        println!("{line}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Asks about one game. There's no report when it wasn't asked about after
/// all.
fn ask_one(
    paths: &Paths,
    id: &StoreId,
    language: Language,
    refresh: bool,
) -> anyhow::Result<(End, Option<Report>)> {
    let online = Online::new(paths)?;
    let cancellation = Cancellation::new()?;
    let mut found = None;
    let end = ask(
        &online,
        std::slice::from_ref(id),
        language,
        // The app may have asked while this waited for its turn.
        &mut |id| refresh || matches!(Need::of(paths, id, language), Need::Ask),
        &mut |_| eprintln!("{}", tr!("details-waiting")),
        &mut |report| found = Some(report),
        &cancellation.token,
    )?;
    Ok((end, found))
}

/// Asks the source of `ids`, which are all from one store, until all have been
/// asked about or the source has to wait. The callbacks are core's.
fn ask(
    online: &Online,
    ids: &[StoreId],
    language: Language,
    wanted: &mut dyn FnMut(&StoreId) -> bool,
    waiting: &mut dyn FnMut(Wait),
    report: &mut dyn FnMut(Report),
    token: &Token,
) -> anyhow::Result<End> {
    let end = ask_all(online, ids, language, wanted, waiting, report, token);
    // Core says so only before an answer. Ctrl+C may also come while the
    // last one is saved.
    if token.is_canceled() {
        return Ok(End::Canceled);
    }
    end
}

fn ask_all(
    online: &Online,
    ids: &[StoreId],
    language: Language,
    wanted: &mut dyn FnMut(&StoreId) -> bool,
    waiting: &mut dyn FnMut(Wait),
    report: &mut dyn FnMut(Report),
    token: &Token,
) -> anyhow::Result<End> {
    if ids.first().is_some_and(|id| id.store() == Store::Steam) {
        let numbers: Vec<u32> = ids
            .iter()
            .map(|id| id.as_str().parse().expect("a Steam id is a number"))
            .collect();
        return online.ask_steam(&numbers, language, wanted, waiting, report, token);
    }
    for id in ids {
        let end = online.ask_gamesdb(id, wanted, waiting, report, token)?;
        if end != End::Done {
            return Ok(end);
        }
    }
    Ok(End::Done)
}

/// Why asking a store's source ended early. None when it didn't, or for
/// Ctrl+C.
fn stopped(store: Store, end: End) -> Option<anyhow::Error> {
    let source = match store {
        Store::Steam => "Steam",
        // GamesDB is GOG's, and Settings in the app calls it that too.
        Store::Gog | Store::Epic => "GOG",
    };
    let said = match end {
        End::Done | End::Canceled => return None,
        End::SlowDown { until } => {
            tr!("details-slow-down", source = source, when = when(until))
        }
        End::NoConnection { until } => {
            tr!("details-unreachable", source = source, when = when(until))
        }
        End::Paused { until } => tr!("details-paused", source = source, when = when(until)),
    };
    Some(anyhow!(said))
}

fn failed(name: &str, report: &Report) -> Option<anyhow::Error> {
    let Answered::Failed(reason) = &report.answered else {
        return None;
    };
    let (name, reason, again) = (name.to_owned(), reason.clone(), report.saved.ask_again);
    Some(language::told(move || {
        tr!(
            "details-failed",
            name = name.as_str(),
            reason = language::text(&reason),
            when = when(again)
        )
    }))
}

fn unsaved(name: &str, report: &Report) -> Option<Worded> {
    let reason = report.unsaved.as_ref()?;
    Some(
        language::message(reason)
            .inside(|reason| tr!("details-unsaved", name = name, reason = reason)),
    )
}

fn when(at: Timestamp) -> String {
    clock(Timestamp::now(), at, &LocalZone::new())
}

/// What's known besides the summary, each with its label. A row with nothing
/// to show is left out.
pub fn rows(details: &Details) -> Vec<(String, String)> {
    let known = details.genres.known.iter();
    let mut genres: Vec<String> = known.map(|genre| language::text(&genre.name())).collect();
    genres.extend(details.genres.others.iter().cloned());
    // GamesDB may have a genre and a theme of the same name.
    let mut seen = HashSet::new();
    genres.retain(|genre| seen.insert(genre.to_lowercase()));
    let mut rows: Vec<(String, String)> = [
        (tr!("details-developer"), &details.developers),
        (tr!("details-publisher"), &details.publishers),
        (tr!("details-genres"), &genres),
    ]
    .into_iter()
    .filter(|(_, items)| !items.is_empty())
    .map(|(label, items)| (label, language::list(items)))
    .collect();
    match details.day {
        Some(Day::Released(day)) => rows.push((tr!("details-released"), day.to_string())),
        Some(Day::OnSteamSince(day)) => rows.push((
            tr!("details-on-steam"),
            tr!("details-since", date = day.to_string()),
        )),
        None => {}
    }
    rows
}

/// A value for `list --genre`, where `none` is a game without one.
pub fn parse_genre(value: &str) -> anyhow::Result<Option<Genre>> {
    if value == NONE {
        return Ok(None);
    }
    Genre::from_key(value).map(Some).ok_or_else(|| {
        let value = value.to_owned();
        language::told(move || {
            tr!(
                "details-unknown-genre",
                value = value.as_str(),
                keys = language::list(&Genre::ALL.map(Genre::key)),
                none = NONE
            )
        })
    })
}
