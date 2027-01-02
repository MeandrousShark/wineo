//! `wineo details`: what the stores say about a game, looked up when nothing
//! is saved yet.

use std::cell::Cell;
use std::collections::HashSet;
use std::process::ExitCode;

use anyhow::anyhow;
use jiff::Timestamp;
use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::details::{
    self, Answered, AntiCheatReport, AskedRating, Day, Details, End, Game, Genre, Language, Online,
    Rated, RatingNeed, RatingProblem, Report, Saved, Source, Store, StoreId, Wait,
};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::report;
use wineo_core::source::Platform;
use wineo_core::text::{Message, Worded};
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
mod number;
pub mod rows;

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
    /// Look up every game with details or a rating missing
    #[arg(long, conflicts_with_all = ["name", "refresh", "json"])]
    missing: bool,
    /// Give the game its number on Steam, or `auto` to take it back
    #[arg(
        long,
        value_name = "NUMBER",
        requires = "name",
        conflicts_with_all = ["missing", "refresh", "json"]
    )]
    app_id: Option<String>,
    /// Use the number without a question, and without a terminal
    #[arg(long, requires = "app_id")]
    yes: bool,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    match (&args.name, &args.app_id) {
        (Some(name), Some(number)) => number::run(paths, name, number, args.yes),
        (Some(name), None) => one(paths, name, &args),
        (None, _) => missing::run(paths),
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
    let mut library = library_state::lenient(paths);
    let entry = library.environments.remove(name).unwrap_or_default();
    let game = Game::new(&environment.config, entry.app_id);
    // Only for where Steam is, which names a Steam game.
    let global = GlobalConfig::load(paths).unwrap_or_default();
    let platform = report::steam_platform_of(paths, &global, &environment);
    let can_be_rated = details::can_be_rated(&environment.config, platform);
    let language = language();
    let wanted = Wanted {
        name,
        game,
        platform,
        can_be_rated,
        language,
        is_refresh: args.refresh,
    };
    let Some(looked_up) = wanted.look_up(paths) else {
        return Ok(cancel::exit_code());
    };
    let LookedUp {
        fresh,
        problem,
        mut others,
        rated,
    } = looked_up;
    let title = report::title_of(paths, &global, &environment);
    let shown = details::show_with(
        paths,
        game,
        &title,
        language,
        fresh.as_ref(),
        Timestamp::now(),
    );
    let warning = details::warned(paths, &environment, &entry, || title.clone(), || platform);
    let anticheat = warning.as_ref().map(|warning| &warning.anticheat);
    let output = LookedUpOutput::new(&shown, rated.as_ref(), anticheat);
    if output.is_empty() {
        let error = if game.store_id().is_none() {
            anyhow!(tr!("details-no-id", name = name))
        } else if let Some(problem) = problem {
            problem
        } else if others.is_empty() {
            anyhow!(tr!("details-none", name = name))
        } else {
            others.remove(0)
        };
        others.iter().for_each(warn_of);
        return Err(error);
    }
    let details = shown.known();
    if let Some(problem) = problem {
        if details.is_some() {
            warn(
                language::error(&problem)
                    .inside(|reason| tr!("details-not-refreshed", reason = reason)),
            );
        } else {
            warn_of(&problem);
        }
    }
    others.iter().for_each(warn_of);
    if args.json {
        json::print(&NamedDetailsOutput {
            name,
            looked_up: output,
        })?;
        return Ok(ExitCode::SUCCESS);
    }
    let title = details::clean_name(&title).unwrap_or_else(|| name.to_owned());
    println!("{}", style::title(title));
    if let Some(summary) = details.and_then(|details| details.summary.as_ref()) {
        println!("{summary}");
    }
    let mut rows = details.map(rows).unwrap_or_default();
    rows.extend(rows::rows(rated.as_ref(), anticheat));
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

fn say(text: &str) {
    eprintln!("{text}");
}

fn warn_of(problem: &anyhow::Error) {
    warn(language::error(problem));
}

/// One game to look up.
struct Wanted<'a> {
    name: &'a str,
    game: Game<'a>,
    platform: Option<Platform>,
    can_be_rated: bool,
    language: Language,
    is_refresh: bool,
}

/// What came of it.
#[derive(Default)]
struct LookedUp {
    /// The details, if they were asked for.
    fresh: Option<Saved>,
    /// Why there are no newer details.
    problem: Option<anyhow::Error>,
    /// What went wrong with the rest.
    others: Vec<anyhow::Error>,
    rated: Option<Rated>,
}

impl Wanted<'_> {
    /// Asks for what isn't saved yet: the details, the anti-cheat list, and
    /// the rating, in that order. None for Ctrl+C.
    fn look_up(&self, paths: &Paths) -> Option<LookedUp> {
        let mut found = LookedUp::default();
        let id = self.game.store_id();
        let need = id.as_ref().map(|id| Need::of(paths, id, self.language));
        let asks_details = match need {
            None => false,
            Some(Need::Ask) => true,
            Some(Need::Nothing) => self.is_refresh,
            Some(Need::Later(at)) => {
                if !self.is_refresh {
                    found.problem = Some(anyhow!(tr!(
                        "details-failed-before",
                        name = self.name,
                        when = when(at)
                    )));
                }
                self.is_refresh
            }
        };
        let asks_list = self.can_be_rated && details::is_anticheat_due(paths);
        if asks_details || asks_list || self.needs_rating(paths) {
            let id = id.filter(|_| asks_details);
            let asked = match Asking::new(paths) {
                Ok(asking) => {
                    let asked = self.ask_all(&asking, id.as_ref(), asks_list, &mut found);
                    if asking.is_canceled() {
                        return None;
                    }
                    asked
                }
                Err(error) => Err(error),
            };
            if let Err(error) = asked {
                if asks_details && found.fresh.is_none() && found.problem.is_none() {
                    found.problem = Some(error);
                } else {
                    found.others.push(error);
                }
            }
        }
        if found.rated.is_none() {
            found.rated = details::rated(paths, self.game, self.platform);
        }
        Some(found)
    }

    fn needs_rating(&self, paths: &Paths) -> bool {
        let need = || details::rating_need(paths, self.game, Timestamp::now());
        self.can_be_rated && (self.is_refresh || need() != RatingNeed::Nothing)
    }

    /// An error means that a turn couldn't be taken, so no later one could be.
    fn ask_all(
        &self,
        asking: &Asking<'_>,
        id: Option<&StoreId>,
        asks_list: bool,
        found: &mut LookedUp,
    ) -> anyhow::Result<()> {
        if let Some(id) = id {
            self.ask_details(asking, id, found)?;
        }
        if asks_list && !asking.is_canceled() {
            found.others.extend(asking.list(&mut say)?);
        }
        // The details may have said which number it could be.
        if self.needs_rating(asking.paths) && !asking.is_canceled() {
            self.ask_rating(asking, found)?;
        }
        Ok(())
    }

    fn ask_details(
        &self,
        asking: &Asking<'_>,
        id: &StoreId,
        found: &mut LookedUp,
    ) -> anyhow::Result<()> {
        let mut report = None;
        let end = ask(
            &asking.online,
            std::slice::from_ref(id),
            self.language,
            // The app may have asked while this waited for its turn.
            &mut |id| {
                self.is_refresh || matches!(Need::of(asking.paths, id, self.language), Need::Ask)
            },
            &mut |wait| asking.waiting(wait, &mut say),
            &mut |said| report = Some(said),
            &asking.cancellation.token,
        );
        asking.has_asked.set(true);
        found.problem = stopped(source_of(id), end?).map(|said| anyhow!(said));
        if let Some(report) = report {
            if found.problem.is_none() {
                found.problem = failed(self.name, &report);
            }
            if let Some(said) = unsaved(self.name, &report) {
                warn(said);
            }
            found.fresh = Some(report.saved);
        }
        Ok(())
    }

    fn ask_rating(&self, asking: &Asking<'_>, found: &mut LookedUp) -> anyhow::Result<()> {
        let asked = asking.rating(self.game, self.platform, self.is_refresh, &mut say)?;
        found
            .others
            .extend(asked.problem.and_then(|why| unrated(self.name, why)));
        if let Some(reason) = asked.unsaved {
            warn(rating_unsaved(self.name, &reason));
        }
        found.rated = asked.rated;
        Ok(())
    }
}

/// Going online for one command, with what it has said of waiting.
struct Asking<'a> {
    paths: &'a Paths,
    online: Online,
    cancellation: Cancellation,
    has_asked: Cell<bool>,
    has_told: Cell<bool>,
}

impl<'a> Asking<'a> {
    fn new(paths: &'a Paths) -> anyhow::Result<Self> {
        Ok(Self {
            paths,
            online: Online::new(paths)?,
            cancellation: Cancellation::new()?,
            has_asked: Cell::new(false),
            has_told: Cell::new(false),
        })
    }

    fn is_canceled(&self) -> bool {
        self.cancellation.token.is_canceled()
    }

    /// Says once that it waits for another lookup. Its own requests leave a
    /// gap too, which isn't worth a word.
    fn waiting(&self, wait: Wait, say: &mut dyn FnMut(&str)) {
        if (wait == Wait::Turn || !self.has_asked.get()) && !self.has_told.replace(true) {
            say(&tr!("details-waiting"));
        }
    }

    /// Gets the anti-cheat list, and says what went wrong.
    fn list(&self, say: &mut dyn FnMut(&str)) -> anyhow::Result<Option<anyhow::Error>> {
        let mut report = None;
        let end = self.online.ask_anticheat(
            &mut || true,
            &mut |wait| self.waiting(wait, say),
            &mut |said| report = Some(said),
            &self.cancellation.token,
        );
        self.has_asked.set(true);
        Ok(list_problem(end?, report))
    }

    fn rating(
        &self,
        game: Game<'_>,
        platform: Option<Platform>,
        is_refresh: bool,
        say: &mut dyn FnMut(&str),
    ) -> anyhow::Result<AskedRating> {
        let asked = self.online.ask_rating_of(
            game,
            platform,
            is_refresh,
            &mut |wait| self.waiting(wait, say),
            &self.cancellation.token,
        );
        self.has_asked.set(true);
        asked
    }
}

fn list_problem(end: End, report: Option<AntiCheatReport>) -> Option<anyhow::Error> {
    if let Some(said) = stopped(Source::GitHub, end) {
        return Some(anyhow!(said));
    }
    let report = report?;
    if let Answered::Failed(reason) = report.answered {
        return Some(language::told(move || {
            tr!(
                "details-list-failed",
                reason = language::text(&reason),
                when = when(report.ask_again)
            )
        }));
    }
    let reason = report.unsaved?;
    Some(language::told(move || {
        let reason = language::message(&reason);
        tr!("details-list-unsaved", reason = reason.whole())
    }))
}

/// Why a game's rating isn't there, or isn't newer. None for Ctrl+C.
fn unrated(name: &str, why: RatingProblem) -> Option<anyhow::Error> {
    match why {
        RatingProblem::Stopped { source, end } => stopped(source, end).map(|said| anyhow!(said)),
        RatingProblem::Later(at) => Some(anyhow!(tr!(
            "details-rating-failed-before",
            name = name,
            when = when(at)
        ))),
        RatingProblem::Failed { reason, ask_again } => {
            let name = name.to_owned();
            Some(language::told(move || {
                tr!(
                    "details-rating-failed",
                    name = name.as_str(),
                    reason = language::text(&reason),
                    when = when(ask_again)
                )
            }))
        }
    }
}

fn rating_unsaved(name: &str, reason: &Message) -> Worded {
    language::message(reason)
        .inside(|reason| tr!("details-rating-unsaved", name = name, reason = reason))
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

fn source_of(id: &StoreId) -> Source {
    match id.store() {
        Store::Steam => Source::Steam,
        Store::Gog | Store::Epic => Source::GamesDb,
    }
}

/// Why asking a source ended early. None when it didn't, or for Ctrl+C.
fn stopped(source: Source, end: End) -> Option<String> {
    let source = match source {
        Source::Steam => "Steam",
        // GamesDB is GOG's, and Settings in the app calls it that too.
        Source::GamesDb => "GOG",
        Source::ProtonDb => "ProtonDB",
        Source::GitHub => "GitHub",
    };
    Some(match end {
        End::Done | End::Canceled => return None,
        End::SlowDown { until } => {
            tr!("details-slow-down", source = source, when = when(until))
        }
        End::NoConnection { until } => {
            tr!("details-unreachable", source = source, when = when(until))
        }
        End::Paused { until } => tr!("details-paused", source = source, when = when(until)),
    })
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
