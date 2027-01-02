//! `list`'s table: what each game's columns say, and which of them fit the
//! window.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use wineo_core::library::SortKey;
use wineo_core::operation::Operation;
use wineo_core::report::{Game, InstallReport, shown_title};
use wineo_core::runtime::State;
use wineo_core::time::Zone;
use wineo_l10n::shared::count as grouped;

use crate::commands::table::unfinished_install;
use crate::language::{self, tr};
use crate::style;
use crate::text;
use crate::words::{self, day_label_with_year, duration_hm};

/// What a column holds for a game that has nothing to put there.
const NOTHING: &str = "-";
const GAP: &str = "  ";
/// How narrow titles are cut before a column goes.
const TITLE_MIN: usize = 16;
/// How long a failed run is worth saying instead of the day.
const FAILED_FOR: SignedDuration = SignedDuration::from_hours(24);

const COLUMNS: usize = 5;
const TITLE: usize = 0;
const SOURCE: usize = 2;
const PLAYED: usize = 3;
const LAST_PLAYED: usize = 4;

/// The terminal the table is printed to.
#[derive(Debug, Clone, Copy)]
pub struct Terminal {
    /// None when it doesn't say.
    pub width: Option<usize>,
}

impl Terminal {
    /// None when stdout is anything else.
    pub fn stdout() -> Option<Self> {
        use std::io::IsTerminal as _;
        let stdout = std::io::stdout();
        stdout.is_terminal().then(|| Self {
            width: rustix::termios::tcgetwinsize(&stdout)
                .ok()
                .map(|size| usize::from(size.ws_col))
                .filter(|width| *width > 0),
        })
    }
}

/// What takes the place of the day a game was last played.
#[derive(Debug, Clone, Copy)]
enum Now<'a> {
    Busy(Operation),
    Unresolved,
    Install(&'a InstallReport),
    Running(Option<Timestamp>),
    SteamRunning,
    Starting,
    Failed,
}

impl<'a> Now<'a> {
    /// In the order `status` puts them.
    fn of(game: &'a Game, now: Timestamp) -> Option<Self> {
        let game = &game.environment;
        let status = &game.status;
        if let Some(operation) = game.busy {
            return Some(Self::Busy(operation));
        }
        if game.unresolved || status.lost {
            return Some(Self::Unresolved);
        }
        let install = game.kind.as_ref();
        if let Some(install) = install.and_then(|kind| unfinished_install(status.state, kind)) {
            return Some(Self::Install(install));
        }
        let run = status.run.as_ref();
        match status.state {
            State::Running => Some(Self::Running(run.map(|run| run.started_at))),
            State::SteamRunning => Some(Self::SteamRunning),
            State::Starting => Some(Self::Starting),
            State::Failed => run
                .map(|run| run.ended_at.unwrap_or(run.started_at))
                .is_none_or(|ended| now.duration_since(ended) <= FAILED_FOR)
                .then_some(Self::Failed),
            State::Inactive | State::Exited | State::Stopped => None,
        }
    }

    fn cell(self, now: Timestamp) -> String {
        match self {
            Self::Busy(operation) => words::operation(operation),
            Self::Unresolved => tr!("state-unresolved"),
            Self::Install(install) => words::install_progress(install),
            Self::Running(Some(since)) => {
                // A run in its first second isn't one of no time at all.
                let seconds = now.duration_since(since).as_secs().max(1);
                tr!("list-running-for", time = duration_hm(seconds))
            }
            Self::Running(None) => words::state(State::Running),
            Self::SteamRunning => words::state(State::SteamRunning),
            Self::Starting => words::state(State::Starting),
            Self::Failed => words::state(State::Failed),
        }
    }

    /// What the last line counts it as, and where among the others.
    fn counted(self) -> (u8, String) {
        match self {
            Self::Running(_) | Self::SteamRunning => (0, words::state(State::Running)),
            Self::Starting => (1, words::state(State::Starting)),
            Self::Failed => (2, words::state(State::Failed)),
            Self::Unresolved => (3, tr!("state-unresolved")),
            Self::Busy(_) => (4, tr!("list-count-busy")),
            Self::Install(install) => (5, words::install(install)),
        }
    }

    fn painted(self, cell: &str) -> String {
        match self {
            Self::Running(_) | Self::SteamRunning => style::success(cell),
            Self::Failed | Self::Unresolved => style::error(cell),
            Self::Busy(_) | Self::Install(_) | Self::Starting => cell.to_owned(),
        }
    }
}

struct Row<'a> {
    cells: [String; COLUMNS],
    now: Option<Now<'a>>,
}

pub struct Table<'a> {
    rows: Vec<Row<'a>>,
    /// How many of the rows are the favorites that lead, when they do.
    leading: usize,
}

impl<'a> Table<'a> {
    pub fn new(games: &'a [Game], favorites_first: bool, now: Timestamp, tz: &dyn Zone) -> Self {
        let rows = games
            .iter()
            .map(|game| {
                let state = Now::of(game, now);
                let environment = &game.environment;
                Row {
                    cells: [
                        shown_title(&environment.title, &environment.name),
                        environment.name.clone(),
                        environment
                            .source
                            .as_ref()
                            .and_then(words::source)
                            .unwrap_or_else(|| NOTHING.to_owned()),
                        match game.seconds {
                            None => "?".to_owned(),
                            Some(0) => NOTHING.to_owned(),
                            Some(seconds) => duration_hm(seconds),
                        },
                        match (state, game.last_played) {
                            (Some(state), _) => state.cell(now),
                            (None, Some(last)) => day_label_with_year(now, last, tz),
                            (None, None) => NOTHING.to_owned(),
                        },
                    ],
                    now: state,
                }
            })
            .collect();
        Self {
            rows,
            leading: if favorites_first {
                games.iter().take_while(|game| game.favorite).count()
            } else {
                0
            },
        }
    }

    /// A line a game, with nothing cut and nothing around them.
    pub fn piped(&self) -> Vec<String> {
        let shape = Shape::whole(self.widths(None));
        self.rows.iter().map(|row| shape.line(row)).collect()
    }

    /// The table with its header, fitted to `terminal`. The column it's
    /// sorted by stays.
    pub fn shown(&self, terminal: Terminal, sort: SortKey) -> Vec<String> {
        let header = Row {
            cells: [
                tr!("list-column-title"),
                tr!("list-column-name"),
                tr!("list-column-source"),
                tr!("list-column-played"),
                tr!("list-column-last-played"),
            ],
            now: None,
        };
        let stays = |column| match column {
            SOURCE => sort == SortKey::Source,
            PLAYED => sort == SortKey::Playtime,
            LAST_PLAYED => {
                sort == SortKey::LastPlayed || self.rows.iter().any(|row| row.now.is_some())
            }
            _ => true,
        };
        let shape = Shape::fitted(self.widths(Some(&header)), terminal.width, stays);
        let mut lines = vec![shape.line(&header)];
        for (index, row) in self.rows.iter().enumerate() {
            if index > 0 && index == self.leading {
                lines.push(String::new());
            }
            lines.push(shape.line(row));
        }
        lines
    }

    /// The last line. `total` is how many games there are when a filter left
    /// some out.
    pub fn count(&self, total: Option<usize>) -> String {
        let count = self.rows.len();
        let mut parts = vec![match total {
            Some(total) => tr!(
                "list-count-of",
                count = count,
                total = total,
                shown = grouped(count as u64),
                all = grouped(total as u64)
            ),
            None => tr!("list-count", count = count, shown = grouped(count as u64)),
        }];
        let mut states = BTreeMap::<(u8, String), usize>::new();
        for state in self.rows.iter().filter_map(|row| row.now) {
            *states.entry(state.counted()).or_default() += 1;
        }
        parts.extend(states.into_iter().map(|((_, state), count)| {
            tr!(
                "list-count-state",
                count = grouped(count as u64),
                state = state
            )
        }));
        language::list(&parts)
    }

    fn widths(&self, header: Option<&Row<'_>>) -> [usize; COLUMNS] {
        std::array::from_fn(|column| {
            let rows = header.into_iter().chain(&self.rows);
            text::widest(rows.map(|row| row.cells[column].as_str()))
        })
    }
}

/// How wide each column is, or None for one that's left out.
#[derive(Debug, PartialEq, Eq)]
struct Shape([Option<usize>; COLUMNS]);

impl Shape {
    fn whole(widths: [usize; COLUMNS]) -> Self {
        Self(widths.map(Some))
    }

    /// Titles are cut first, then columns go one at a time, and titles get
    /// back what room that leaves.
    fn fitted(
        widths: [usize; COLUMNS],
        window: Option<usize>,
        stays: impl Fn(usize) -> bool,
    ) -> Self {
        let mut shape = Self::whole(widths);
        let Some(window) = window else {
            return shape;
        };
        let title = widths[TITLE];
        let mut going = [SOURCE, PLAYED, LAST_PLAYED]
            .into_iter()
            .filter(|column| !stays(*column));
        loop {
            let over = shape.width().saturating_sub(window);
            let cut = title.saturating_sub(over).max(TITLE_MIN).min(title);
            shape.0[TITLE] = Some(cut);
            if shape.width() <= window {
                return shape;
            }
            let Some(column) = going.next() else {
                return shape;
            };
            shape.0[column] = None;
            shape.0[TITLE] = Some(title);
        }
    }

    fn width(&self) -> usize {
        let shown = self.0.iter().flatten();
        shown.clone().sum::<usize>() + GAP.len() * (shown.count() - 1)
    }

    fn line(&self, row: &Row<'_>) -> String {
        let mut line = String::new();
        // Spaces wait for the next column, so a line never ends in any.
        let mut spaces = 0;
        for (column, cell) in row.cells.iter().enumerate() {
            let Some(width) = self.0[column] else {
                continue;
            };
            if column > 0 {
                line.push_str(&" ".repeat(spaces));
                line.push_str(GAP);
            }
            let cell = text::cut(cell, width);
            spaces = width.saturating_sub(text::width(&cell));
            match row.now.filter(|_| column == LAST_PLAYED) {
                Some(now) => line.push_str(&now.painted(&cell)),
                None => line.push_str(&cell),
            }
        }
        line
    }
}

#[cfg(test)]
mod tests;
