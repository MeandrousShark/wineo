//! `wineo details --missing`: every game with nothing saved, one request at a
//! time.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::IsTerminal as _;
use std::process::ExitCode;

use wineo_core::details::{
    Answered, End, Game, Language, Online, Report, Store, StoreId, Wait, load,
};
use wineo_core::environment::{self, Environment};
use wineo_core::paths::Paths;
use wineo_core::text::Worded;

use super::{Need, ask, failed, language, stopped, unsaved};
use crate::cancel;
use crate::commands::library_state;
use crate::commands::transfer::Cancellation;
use crate::language::{self as words, tr};
use crate::style;

pub fn run(paths: &Paths) -> anyhow::Result<ExitCode> {
    let mut work = Work::new(paths, language());
    let mut queues = [Vec::new(), Vec::new()];
    let library = library_state::lenient(paths);
    for name in environment::names(paths)? {
        match Environment::load(paths, &name) {
            Ok(environment) => {
                let entry = library.environments.get(&name);
                let app_id = entry.and_then(|entry| entry.app_id);
                if let Some(id) = Game::new(&environment.config, app_id).store_id()
                    && work.add(&id, name)
                {
                    // Steam's come many at a time, so they go first.
                    queues[usize::from(id.store() != Store::Steam)].push(id);
                }
            }
            Err(error) => work.problem(&error.into()),
        }
    }
    if !work.left.is_empty() && look_up(paths, &mut work, &queues)? == End::Canceled {
        work.line.end();
        return Ok(cancel::exit_code());
    }
    Ok(work.finish())
}

fn look_up(paths: &Paths, work: &mut Work<'_>, queues: &[Vec<StoreId>; 2]) -> anyhow::Result<End> {
    let online = Online::new(paths)?;
    let cancellation = Cancellation::new()?;
    work.show();
    let language = work.language;
    for queue in queues.iter().filter(|queue| !queue.is_empty()) {
        let shared = RefCell::new(&mut *work);
        let told = Cell::new(false);
        let asked = ask(
            &online,
            queue,
            language,
            &mut |id| shared.borrow_mut().wants(id),
            &mut |wait| {
                // Its own requests leave a gap too, which isn't worth a word.
                if wait == Wait::Turn && !told.replace(true) {
                    shared.borrow_mut().say(&tr!("details-waiting"));
                }
            },
            &mut |report| shared.borrow_mut().settle(&report),
            &cancellation.token,
        );
        match asked {
            Ok(End::Canceled) => return Ok(End::Canceled),
            Ok(end) => {
                if let Some(problem) = stopped(queue[0].store(), end) {
                    work.problem(&problem);
                }
            }
            // The turn couldn't be taken, so the other source's can't be.
            Err(error) => {
                work.problem(&error);
                break;
            }
        }
        if work.is_stuck {
            break;
        }
    }
    Ok(End::Done)
}

struct Work<'a> {
    paths: &'a Paths,
    language: Language,
    /// The games still to ask about, each with its environments: a game can
    /// be there twice.
    left: HashMap<StoreId, Vec<String>>,
    /// Counted by environment, like everything below.
    total: usize,
    looked_up: usize,
    /// How many of those no source knows.
    unknown: usize,
    /// Those that failed before and have to wait.
    later: usize,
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
            left: HashMap::new(),
            total: 0,
            looked_up: 0,
            unknown: 0,
            later: 0,
            has_problem: false,
            is_stuck: false,
            line: Line::new(),
        }
    }

    /// Whether the game is new and has to be asked about.
    fn add(&mut self, id: &StoreId, name: String) -> bool {
        self.total += 1;
        if let Some(names) = self.left.get_mut(id) {
            names.push(name);
            return false;
        }
        match Need::of(self.paths, id, self.language) {
            Need::Ask => {
                self.left.insert(id.clone(), vec![name]);
                true
            }
            Need::Nothing => false,
            Need::Later(_) => {
                self.later += 1;
                false
            }
        }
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
                let count = self.take(id).len();
                self.looked_up += count;
                if saved.is_some_and(|saved| saved.copy.is_none()) {
                    self.unknown += count;
                }
            }
            Need::Later(_) => self.later += self.take(id).len(),
        }
        self.show();
        false
    }

    fn settle(&mut self, report: &Report) {
        let names = self.take(&report.id);
        for name in &names {
            if let Some(problem) = failed(name, report) {
                self.problem(&problem);
            }
        }
        if let Some(said) = names.first().and_then(|name| unsaved(name, report)) {
            self.is_stuck = true;
            self.error(said);
        } else {
            match report.answered {
                Answered::Found => self.looked_up += names.len(),
                Answered::Unknown => {
                    self.looked_up += names.len();
                    self.unknown += names.len();
                }
                Answered::Failed(_) => {}
            }
        }
        self.show();
    }

    fn take(&mut self, id: &StoreId) -> Vec<String> {
        self.left.remove(id).unwrap_or_default()
    }

    fn not_asked(&self) -> usize {
        self.left.values().map(Vec::len).sum()
    }

    fn show(&mut self) {
        let tried = self.total - self.not_asked();
        self.line
            .show(&tr!("details-progress", tried = tried, count = self.total));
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

    fn problem(&mut self, error: &anyhow::Error) {
        self.error(words::error(error));
    }

    fn finish(mut self) -> ExitCode {
        self.line.clear();
        self.line.is_on = false;
        println!("{}", tr!("details-looked-up", count = self.looked_up));
        if self.unknown > 0 {
            println!("{}", tr!("details-not-known", count = self.unknown));
        }
        if self.later > 0 {
            self.error(tr!("details-wait-longer", count = self.later).into());
        }
        let not_asked = self.not_asked();
        if not_asked > 0 {
            self.error(tr!("details-not-asked", count = not_asked).into());
        }
        if self.has_problem {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }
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
