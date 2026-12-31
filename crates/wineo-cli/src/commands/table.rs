use std::collections::HashMap;

use jiff::Timestamp;
use wineo_core::details::{self, Genres, StoreId};
use wineo_core::library::Progress;
use wineo_core::operation::Operation;
use wineo_core::paths::Paths;
use wineo_core::report::{InstallReport, KindReport, Overview};
use wineo_core::runtime::{State, Status};
use wineo_core::view::{CollectionError, CollectionOutput, StatusOutput, genre_keys};

use wineo_core::time::{Zone, clock};

use crate::language::{self, tr};
use crate::text;
use crate::words::{self, relative};

/// One line of `wineo status` without a name: name, state, target, and time.
pub struct Row {
    name: String,
    state: String,
    target: String,
    time: String,
    status: Status,
    busy: Option<Operation>,
    unresolved: bool,
    tags: Vec<String>,
    hooks: Option<wineo_core::view::HooksOutput>,
    kind: Option<KindReport>,
    emulation: Option<wineo_core::config::Emulation>,
    progress: Option<Progress>,
    store_id: Option<StoreId>,
}

impl Row {
    fn new(
        name: &str,
        status: &Status,
        busy: Option<Operation>,
        unresolved: bool,
        tags: &[String],
        now: Timestamp,
        tz: &dyn Zone,
    ) -> Self {
        let state = match busy {
            Some(operation) => words::operation(operation),
            // What either left running is still to be cleaned up.
            None if unresolved || status.lost => tr!("state-unresolved"),
            None => words::state(status.state),
        };
        Self {
            name: name.to_owned(),
            state,
            target: status
                .run
                .as_ref()
                .map(|run| run.target.clone())
                .unwrap_or_default(),
            time: time_column(status, now, tz),
            status: status.clone(),
            busy,
            unresolved,
            tags: tags.to_vec(),
            hooks: None,
            kind: None,
            emulation: None,
            progress: None,
            store_id: None,
        }
    }
}

/// The games' saved genres, read once so that a filter and what's printed
/// agree while another wineo is looking games up.
#[derive(Default)]
pub struct SavedGenres {
    by_id: HashMap<StoreId, Genres>,
    /// For a game without an id.
    none: Genres,
}

impl SavedGenres {
    pub fn read<'a>(paths: &Paths, ids: impl Iterator<Item = &'a StoreId>) -> Self {
        let mut by_id = HashMap::new();
        for id in ids {
            // Two environments may hold the same game.
            if !by_id.contains_key(id) {
                by_id.insert(id.clone(), details::genres(paths, id));
            }
        }
        Self {
            by_id,
            none: Genres::default(),
        }
    }

    pub fn of(&self, id: Option<&StoreId>) -> &Genres {
        id.and_then(|id| self.by_id.get(id)).unwrap_or(&self.none)
    }
}

pub fn print_errors(errors: &[CollectionError]) {
    for error in errors {
        eprintln!(
            "{}",
            language::message(&error.message)
                .within(|message| tr!("error-line", message = message))
        );
    }
}

pub struct Gathered {
    pub rows: Vec<Row>,
    pub errors: Vec<CollectionError>,
}

impl Gathered {
    pub fn failed(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn print_errors(&self) {
        print_errors(&self.errors);
    }

    pub fn store_ids(&self) -> impl Iterator<Item = &StoreId> {
        self.rows.iter().filter_map(|row| row.store_id.as_ref())
    }

    pub fn json(&self, genres: &SavedGenres) -> CollectionOutput<'_> {
        CollectionOutput {
            environments: self
                .rows
                .iter()
                .map(|row| StatusOutput {
                    hooks: row.hooks.clone(),
                    emulation: row.emulation.as_ref(),
                    progress: row.progress,
                    genres: Some(genre_keys(genres.of(row.store_id.as_ref()))),
                    ..StatusOutput::new(
                        &row.name,
                        &row.status,
                        row.busy,
                        row.unresolved,
                        &row.tags,
                        row.kind.as_ref(),
                    )
                })
                .collect(),
            errors: &self.errors,
        }
    }
}

pub fn format_overview(overview: Overview, now: Timestamp, tz: &dyn Zone) -> Gathered {
    let rows = overview
        .environments
        .iter()
        .map(|environment| {
            let mut row = Row::new(
                &environment.name,
                &environment.status,
                environment.busy,
                environment.unresolved,
                &environment.tags,
                now,
                tz,
            );
            row.hooks = environment.hooks.clone();
            row.kind = environment.kind.clone();
            row.emulation = environment.emulation.clone();
            row.progress = environment.progress;
            row.store_id = environment.store_id.clone();
            if environment.busy.is_none()
                && !environment.unresolved
                && !environment.status.lost
                && let Some(install) = row
                    .kind
                    .as_ref()
                    .and_then(|kind| unfinished_install(environment.status.state, kind))
            {
                row.state = words::install_progress(install);
            }
            row
        })
        .collect();
    let errors = overview
        .errors
        .into_iter()
        .map(|error| CollectionError {
            name: error.name,
            message: error.message,
        })
        .collect();
    Gathered { rows, errors }
}

/// The install of a Steam game to show in place of its run state, when Steam
/// isn't running it and the game isn't installed yet.
pub fn unfinished_install(state: State, kind: &KindReport) -> Option<&InstallReport> {
    match kind {
        KindReport::Proxied { install, .. }
            if !matches!(
                state,
                State::Starting | State::Running | State::SteamRunning
            ) && install.state != "installed" =>
        {
            Some(install)
        }
        _ => None,
    }
}

fn time_column(status: &Status, now: Timestamp, tz: &dyn Zone) -> String {
    let Some(run) = &status.run else {
        return String::new();
    };
    match status.state {
        State::Running | State::Starting => tr!(
            "table-since",
            at = clock(now, run.started_at, tz),
            ago = relative(now, run.started_at)
        ),
        State::Failed if status.lost => tr!("table-started", ago = relative(now, run.started_at)),
        State::Exited | State::Stopped | State::Failed => {
            let ended = run.ended_at.unwrap_or(run.started_at);
            tr!("table-ended", ago = relative(now, ended))
        }
        State::Inactive | State::SteamRunning => String::new(),
    }
}

/// Aligns columns, padded to the widest value in that column with two spaces
/// between them, with trailing spaces trimmed off each line.
pub fn render(rows: &[Row]) -> Vec<String> {
    let columns: Vec<_> = rows
        .iter()
        .map(|row| {
            [
                row.name.clone(),
                row.state.clone(),
                row.target.clone(),
                row.time.clone(),
            ]
        })
        .collect();
    render_columns(&columns)
}

/// Aligns arbitrary fixed-width rows with two spaces between columns.
pub fn render_columns<const N: usize>(rows: &[[String; N]]) -> Vec<String> {
    let widths: [usize; N] =
        std::array::from_fn(|column| text::widest(rows.iter().map(|row| row[column].as_str())));
    rows.iter()
        .map(|row| {
            let mut line = String::new();
            for (column, value) in row.iter().enumerate() {
                if column > 0 {
                    line.push_str("  ");
                }
                if column + 1 < N {
                    line.push_str(&text::pad(value, widths[column]));
                } else {
                    line.push_str(value);
                }
            }
            line.trim_end().to_owned()
        })
        .collect()
}

/// Width of the label column in the detail lines of `status <name>` and
/// `stats <name>`, wide enough for the longest label either has.
pub const LABEL_WIDTH: usize = 10;
/// Spaces before the label, and between the label and its value.
pub const LABEL_INDENT: usize = 2;
pub const LABEL_GAP: usize = 2;

pub fn label_line(label: &str, value: &str) -> String {
    format!(
        "{}{}{}{value}",
        " ".repeat(LABEL_INDENT),
        text::pad(label, LABEL_WIDTH),
        " ".repeat(LABEL_GAP),
    )
}

/// Indented `label  value` lines with the labels padded to the longest.
pub fn aligned_rows(rows: Vec<(String, String)>) -> Vec<String> {
    let width = text::widest(rows.iter().map(|(label, _)| label.as_str()));
    rows.into_iter()
        .map(|(label, value)| format!("  {}  {value}", text::pad(&label, width)))
        .collect()
}

/// The width of a label column whose values follow directly, two spaces past
/// the longest label.
pub fn label_column<'a>(labels: impl IntoIterator<Item = &'a str>) -> usize {
    text::widest(labels) + 2
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use jiff::tz::TimeZone;
    use wineo_core::details::Genre;
    use wineo_core::runtime::{RunMode, RunState, RunStatus};

    use super::*;

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn columns_line_up_by_display_width() {
        let rows = [
            ["Caf\u{e9}".to_owned(), "a".to_owned()],
            ["\u{539f}\u{795e}".to_owned(), "b".to_owned()],
            ["Plain".to_owned(), "c".to_owned()],
        ];
        assert_eq!(
            render_columns(&rows),
            ["Caf\u{e9}   a", "\u{539f}\u{795e}   b", "Plain  c"]
        );
    }

    #[test]
    fn label_lines_and_columns_count_display_width_not_bytes() {
        // Two CJK characters are six bytes, two chars, and four columns.
        assert_eq!(label_column(["\u{539f}\u{795e}", "ab"]), 4 + 2);
        assert_eq!(
            label_line("\u{539f}\u{795e}", "x"),
            format!("  \u{539f}\u{795e}{}  x", " ".repeat(LABEL_WIDTH - 4))
        );
    }

    fn run(status: RunStatus, target: &str) -> RunState {
        RunState {
            runner: None,
            prefix: None,
            native: false,
            launcher: None,
            status,
            lost: false,
            phase: None,
            mode: RunMode::Detached,
            target: target.to_owned(),
            pid: 1,
            group: Some(1),
            boot_id: None,
            leader_start: None,
            started_at: ts("2026-09-16T14:02:00Z"),
            running_at: None,
            heartbeat_at: None,
            program_exited_at: None,
            ended_at: None,
            exit_code: None,
            requested_target: None,
            args: Vec::new(),
            env: BTreeMap::new(),
            started: None,
        }
    }

    #[test]
    fn time_column_covers_every_state() {
        let now = ts("2026-09-16T14:05:00Z");
        let tz = TimeZone::UTC;

        let running = Status {
            state: State::Running,
            run: Some(run(RunStatus::Running, "notepad")),
            lost: false,
        };
        assert_eq!(time_column(&running, now, &tz), "since 14:02 (3 min ago)");

        let starting = Status {
            state: State::Running,
            run: None,
            lost: false,
        };
        assert_eq!(time_column(&starting, now, &tz), "");

        let mut exited_run = run(RunStatus::Exited, "notepad");
        exited_run.ended_at = Some(ts("2026-09-15T22:05:00Z"));
        let exited = Status {
            state: State::Exited,
            run: Some(exited_run),
            lost: false,
        };
        assert_eq!(time_column(&exited, now, &tz), "ended 16 h ago");

        let lost = Status {
            state: State::Failed,
            run: Some(run(RunStatus::Running, "notepad")),
            lost: true,
        };
        assert_eq!(time_column(&lost, now, &tz), "started 3 min ago");

        let inactive = Status {
            state: State::Inactive,
            run: None,
            lost: false,
        };
        assert_eq!(time_column(&inactive, now, &tz), "");
    }

    #[test]
    fn genres_are_read_once() {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        // What a wineo looking games up may do at any time.
        let hash = "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5";
        let file = paths.details_dir().join(format!("steam-{hash}-en.json"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let saved = serde_json::json!({
            "store": "steam", "id": "10", "language": "en", "failures": 0,
            "ask_again": "2027-01-15T12:00:00Z",
            "copy": {"fetched": "2027-01-15T12:00:00Z", "record": {"tags": [122]}},
        });
        std::fs::write(&file, saved.to_string()).unwrap();
        let status = Status {
            state: State::Inactive,
            run: None,
            lost: false,
        };
        let now = Timestamp::UNIX_EPOCH;
        let tz = jiff::tz::TimeZone::UTC;
        let row = |name, id| Row {
            store_id: id,
            ..Row::new(name, &status, None, false, &[], now, &tz)
        };
        let gathered = Gathered {
            rows: vec![row("game", Some(StoreId::steam(10))), row("plain", None)],
            errors: Vec::new(),
        };
        let genres = SavedGenres::read(&paths, gathered.store_ids());
        std::fs::remove_file(&file).unwrap();
        assert_eq!(genres.of(Some(&StoreId::steam(10))).known, [Genre::Rpg]);
        let shown = gathered.json(&genres).environments;
        assert_eq!(shown[0].genres, Some(vec!["rpg"]));
        assert_eq!(shown[1].genres, Some(Vec::new()));
    }

    #[test]
    fn render_pads_columns_and_trims_trailing_spaces() {
        let rows = vec![
            Row {
                name: "notepad".to_owned(),
                state: "running".to_owned(),
                target: "notepad".to_owned(),
                time: "since 14:02 (3 min ago)".to_owned(),
                status: Status {
                    state: State::Running,
                    run: None,
                    lost: false,
                },
                busy: None,
                unresolved: false,
                tags: Vec::new(),
                hooks: None,
                kind: None,
                emulation: None,
                progress: None,
                store_id: None,
            },
            Row {
                name: "photoshop".to_owned(),
                state: "exited".to_owned(),
                target: "photoshop".to_owned(),
                time: "ended 16 h ago".to_owned(),
                status: Status {
                    state: State::Exited,
                    run: None,
                    lost: false,
                },
                busy: None,
                unresolved: false,
                tags: Vec::new(),
                hooks: None,
                kind: None,
                emulation: None,
                progress: None,
                store_id: None,
            },
            Row {
                name: "winecfg".to_owned(),
                state: "inactive".to_owned(),
                target: String::new(),
                time: String::new(),
                status: Status {
                    state: State::Inactive,
                    run: None,
                    lost: false,
                },
                busy: None,
                unresolved: false,
                tags: Vec::new(),
                hooks: None,
                kind: None,
                emulation: None,
                progress: None,
                store_id: None,
            },
        ];
        assert_eq!(
            render(&rows),
            [
                "notepad    running   notepad    since 14:02 (3 min ago)",
                "photoshop  exited    photoshop  ended 16 h ago",
                "winecfg    inactive",
            ]
        );
    }
}
