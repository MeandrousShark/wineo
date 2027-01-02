//! `wineo details --missing`: every game with details or a rating missing, one
//! request at a time.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::IsTerminal as _;
use std::process::ExitCode;
use std::rc::Rc;

use jiff::Timestamp;
use wineo_core::config::GlobalConfig;
use wineo_core::details::{
    self, Answered, End, Game, Language, RatingNeed, RatingProblem, Report, Source, StoreId, load,
};
use wineo_core::environment::{self, Environment};
use wineo_core::library::AppId;
use wineo_core::paths::Paths;
use wineo_core::report::SteamPlatforms;
use wineo_core::source::Platform;
use wineo_core::text::Worded;

use super::{
    Asking, Need, ask, failed, language, rating_unsaved, source_of, stopped, unrated, unsaved,
};
use crate::cancel;
use crate::commands::library_state;
use crate::language::{self as words, tr};
use crate::style;

pub fn run(paths: &Paths) -> anyhow::Result<ExitCode> {
    let mut work = Work::new(paths, language());
    let library = library_state::lenient(paths);
    // Only for where Steam is, which shows what its games run on.
    let global = GlobalConfig::load(paths).unwrap_or_default();
    let platforms = SteamPlatforms::new(paths, &global);
    let mut can_warn = false;
    for name in environment::names(paths)? {
        match Environment::load(paths, &name) {
            Ok(environment) => {
                let platform = platforms.of(&environment);
                let is_rated = details::can_be_rated(&environment.config, platform);
                can_warn |= is_rated;
                let entry = library.environments.get(&name);
                work.add(Item {
                    app_id: entry.and_then(|entry| entry.app_id),
                    environment,
                    platform,
                    is_rated,
                });
            }
            Err(error) => work.problem(&error.into()),
        }
    }
    let asks_list = can_warn && details::is_anticheat_due(paths);
    if (asks_list || work.has_left()) && look_up(paths, &mut work, asks_list)? == End::Canceled {
        work.line.end();
        return Ok(cancel::exit_code());
    }
    Ok(work.finish())
}

fn look_up(paths: &Paths, work: &mut Work<'_>, asks_list: bool) -> anyhow::Result<End> {
    let asking = Asking::new(paths)?;
    work.show();
    let asked = ask_all(&asking, work, asks_list);
    if asking.is_canceled() {
        return Ok(End::Canceled);
    }
    // The turn couldn't be taken, so no other could be.
    if let Err(error) = asked {
        work.problem(&error);
    }
    Ok(End::Done)
}

fn ask_all(asking: &Asking<'_>, work: &mut Work<'_>, asks_list: bool) -> anyhow::Result<()> {
    // No game is less looked up without the list, so it's only a warning.
    if asks_list {
        match asking.list(&mut |text| work.say(text)) {
            Ok(None) => {}
            Ok(Some(problem)) => work.warning(&problem),
            Err(error) if !work.has_left() => work.warning(&error),
            Err(error) => return Err(error),
        }
    }
    // Steam's come many at a time, so they go first.
    ask_details(asking, work, &work.steam_left())?;
    for at in 0..work.games.len() {
        if asking.is_canceled() || work.is_stuck {
            break;
        }
        let game = &work.games[at];
        let source = source_of(&game.id);
        if game.details == Part::Left && source != Source::Steam && !work.is_stopped(source) {
            let id = game.id.clone();
            ask_details(asking, work, &[id])?;
        }
        if !asking.is_canceled() && !work.is_stuck {
            ask_rating(asking, work, at)?;
        }
    }
    Ok(())
}

/// `ids` are all from one store.
fn ask_details(asking: &Asking<'_>, work: &mut Work<'_>, ids: &[StoreId]) -> anyhow::Result<()> {
    let Some(first) = ids.first() else {
        return Ok(());
    };
    let language = work.language;
    let shared = RefCell::new(&mut *work);
    let end = ask(
        &asking.online,
        ids,
        language,
        &mut |id| shared.borrow_mut().wants(id),
        &mut |wait| asking.waiting(wait, &mut |text| shared.borrow_mut().say(text)),
        &mut |report| shared.borrow_mut().settle(&report),
        &asking.cancellation.token,
    );
    asking.has_asked.set(true);
    work.stop(source_of(first), end?);
    Ok(())
}

fn ask_rating(asking: &Asking<'_>, work: &mut Work<'_>, at: usize) -> anyhow::Result<()> {
    if work.games[at].rating != Part::Left {
        return Ok(());
    }
    // Another game may have had the same number, and the details may have
    // said that there's none.
    let need = work.games[at].rating_need(work.paths);
    if need != RatingNeed::Ask {
        let game = &mut work.games[at];
        game.rating = need.into();
        game.was_asked = true;
        work.show();
        return Ok(());
    }
    if work.is_stopped(Source::ProtonDb) {
        return Ok(());
    }
    let item = Rc::clone(&work.games[at].item);
    let asked = asking.rating(item.game(), item.platform, false, &mut |text| {
        work.say(text)
    })?;
    let game = &mut work.games[at];
    game.was_asked = true;
    let name = item.environment.name.as_str();
    if let Some(reason) = asked.unsaved {
        game.rating = Part::Failed;
        work.is_stuck = true;
        work.error(rating_unsaved(name, &reason));
    } else {
        match asked.problem {
            None => game.rating = Part::Done,
            Some(RatingProblem::Later(_)) => game.rating = Part::Later,
            Some(RatingProblem::Stopped { source, end }) => work.stop(source, end),
            Some(why @ RatingProblem::Failed { .. }) => {
                game.rating = Part::Failed;
                if let Some(problem) = unrated(name, why) {
                    work.problem(&problem);
                }
            }
        }
    }
    work.show();
    Ok(())
}

/// One environment.
struct Item {
    environment: Environment,
    app_id: Option<AppId>,
    platform: Option<Platform>,
    is_rated: bool,
}

impl Item {
    fn game(&self) -> Game<'_> {
        Game::new(&self.environment.config, self.app_id)
    }
}

/// How far one part of a game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Still to be asked for.
    Left,
    Done,
    /// It failed before, and has to wait.
    Later,
    Failed,
}

impl From<RatingNeed> for Part {
    fn from(need: RatingNeed) -> Self {
        match need {
            RatingNeed::Ask => Self::Left,
            RatingNeed::Nothing => Self::Done,
            RatingNeed::Later(_) => Self::Later,
        }
    }
}

struct Looked {
    item: Rc<Item>,
    id: StoreId,
    details: Part,
    rating: Part,
    /// Whether anything about it was missing at first and has been tried.
    was_asked: bool,
    /// The source had no details of it just now.
    is_unknown: bool,
}

impl Looked {
    fn rating_need(&self, paths: &Paths) -> RatingNeed {
        if self.item.is_rated {
            details::rating_need(paths, self.item.game(), Timestamp::now())
        } else {
            RatingNeed::Nothing
        }
    }

    fn is(&self, part: Part) -> bool {
        self.details == part || self.rating == part
    }
}

struct Work<'a> {
    paths: &'a Paths,
    language: Language,
    /// Every environment that can be looked up. Two may be the same game.
    games: Vec<Looked>,
    /// Sources that aren't asked any more, each said once.
    stopped: Vec<Source>,
    has_problem: bool,
    /// An answer couldn't be saved, so nothing more is asked. Others from the
    /// same request may still have been, and count.
    is_stuck: bool,
    line: Line,
}

impl<'a> Work<'a> {
    fn new(paths: &'a Paths, language: Language) -> Self {
        Self {
            paths,
            language,
            games: Vec::new(),
            stopped: Vec::new(),
            has_problem: false,
            is_stuck: false,
            line: Line::new(),
        }
    }

    fn add(&mut self, item: Item) {
        let Some(id) = item.game().store_id() else {
            return;
        };
        let details = match Need::of(self.paths, &id, self.language) {
            Need::Ask => Part::Left,
            Need::Nothing => Part::Done,
            Need::Later(_) => Part::Later,
        };
        let mut game = Looked {
            item: Rc::new(item),
            id,
            details,
            rating: Part::Done,
            was_asked: false,
            is_unknown: false,
        };
        // Its details may say what its number is.
        game.rating = if game.item.is_rated && details == Part::Left {
            Part::Left
        } else {
            game.rating_need(self.paths).into()
        };
        self.games.push(game);
    }

    fn has_left(&self) -> bool {
        self.games.iter().any(|game| game.is(Part::Left))
    }

    /// Steam's games whose details are missing, each once.
    fn steam_left(&self) -> Vec<StoreId> {
        let mut seen = HashSet::new();
        let left = self.games.iter().filter(|game| game.details == Part::Left);
        left.map(|game| &game.id)
            .filter(|id| source_of(id) == Source::Steam && seen.insert(*id))
            .cloned()
            .collect()
    }

    /// Right before a request: whether it's still needed. The app may have
    /// asked about a game since.
    fn wants(&mut self, id: &StoreId) -> bool {
        if self.is_stuck {
            return false;
        }
        match Need::of(self.paths, id, self.language) {
            Need::Ask => return true,
            Need::Nothing => {
                let saved = load(self.paths, id, id.kept_in(self.language));
                let is_unknown = saved.is_some_and(|saved| saved.copy.is_none());
                self.set_details(id, Part::Done, is_unknown);
            }
            Need::Later(_) => self.set_details(id, Part::Later, false),
        }
        false
    }

    fn settle(&mut self, report: &Report) {
        let names = self.names_left(&report.id);
        for name in &names {
            if let Some(problem) = failed(name, report) {
                self.problem(&problem);
            }
        }
        let part = if let Some(said) = names.first().and_then(|name| unsaved(name, report)) {
            self.is_stuck = true;
            self.error(said);
            Part::Failed
        } else {
            match report.answered {
                Answered::Found | Answered::Unknown => Part::Done,
                Answered::Failed(_) => Part::Failed,
            }
        };
        self.set_details(&report.id, part, report.answered == Answered::Unknown);
    }

    fn names_left(&self, id: &StoreId) -> Vec<String> {
        let games = self.games.iter();
        games
            .filter(|game| game.details == Part::Left && game.id == *id)
            .map(|game| game.item.environment.name.clone())
            .collect()
    }

    fn set_details(&mut self, id: &StoreId, part: Part, is_unknown: bool) {
        for game in &mut self.games {
            if game.details == Part::Left && game.id == *id {
                game.details = part;
                game.was_asked = true;
                game.is_unknown = is_unknown;
                // So that the count goes on for one that needs nothing else.
                if game.rating == Part::Left {
                    game.rating = game.rating_need(self.paths).into();
                }
            }
        }
        self.show();
    }

    fn is_stopped(&self, source: Source) -> bool {
        self.stopped.contains(&source)
    }

    fn stop(&mut self, source: Source, end: End) {
        if let Some(said) = stopped(source, end)
            && !self.is_stopped(source)
        {
            self.stopped.push(source);
            self.error(said.into());
        }
    }

    fn count(&self, is_it: impl Fn(&Looked) -> bool) -> usize {
        self.games.iter().filter(|game| is_it(game)).count()
    }

    fn show(&mut self) {
        let tried = self.count(|game| !game.is(Part::Left));
        self.line.show(&tr!(
            "details-progress",
            tried = grouped(tried),
            count = self.games.len(),
            games = grouped(self.games.len())
        ));
    }

    /// A line of its own on stderr, with the count drawn again below it.
    fn say(&mut self, text: &str) {
        self.line.clear();
        eprintln!("{text}");
        if self.line.is_on {
            self.show();
        }
    }

    fn error(&mut self, message: Worded) {
        self.has_problem = true;
        let line = message.within(|message| tr!("error-line", message = message));
        self.say(&style::error_stderr(line));
    }

    /// Something that changes nothing about the exit code.
    fn warning(&mut self, error: &anyhow::Error) {
        let line = words::error(error).within(|message| tr!("warning-line", message = message));
        self.say(&style::warning_stderr(line));
    }

    fn problem(&mut self, error: &anyhow::Error) {
        self.error(words::error(error));
    }

    /// Each game counts once: one with a part that failed has had its line,
    /// then comes what wasn't asked for, and then what has to wait.
    fn finish(mut self) -> ExitCode {
        self.line.clear();
        self.line.is_on = false;
        let is_done = |game: &Looked| {
            game.was_asked && game.details == Part::Done && game.rating == Part::Done
        };
        let done = self.count(is_done);
        println!(
            "{}",
            tr!("details-looked-up", count = done, games = grouped(done))
        );
        let unknown = self.count(|game| is_done(game) && game.is_unknown);
        if unknown > 0 {
            println!("{}", tr!("details-not-known", count = grouped(unknown)));
        }
        let is_left = |game: &Looked| !game.is(Part::Failed) && game.is(Part::Left);
        let later = self
            .count(|game| !game.is(Part::Failed) && !game.is(Part::Left) && game.is(Part::Later));
        if later > 0 {
            self.error(tr!("details-wait-longer", count = later, games = grouped(later)).into());
        }
        let left = self.count(is_left);
        if left > 0 {
            self.error(tr!("details-not-asked", count = left, games = grouped(left)).into());
        }
        if self.has_problem {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }
}

fn grouped(count: usize) -> String {
    wineo_l10n::shared::count(count as u64)
}

/// The count, redrawn in place on a terminal and not shown anywhere else.
struct Line {
    is_terminal: bool,
    /// Whether the count is on the terminal's last line.
    is_on: bool,
}

impl Line {
    fn new() -> Self {
        Self {
            is_terminal: std::io::stderr().is_terminal(),
            is_on: false,
        }
    }

    fn show(&mut self, text: &str) {
        if self.is_terminal {
            eprint!("\r\x1b[K{text}");
            self.is_on = true;
        }
    }

    fn clear(&self) {
        if self.is_on {
            eprint!("\r\x1b[K");
        }
    }

    /// Leaves the count where it is.
    fn end(&mut self) {
        if std::mem::take(&mut self.is_on) {
            eprintln!();
        }
    }
}
