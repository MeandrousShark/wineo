use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use serde_json::{Value, json};
use wineo_core::gog::api::OwnedProduct;
use wineo_core::gog::folder::{InstallSources, InstallState};
use wineo_core::gog::owned;
use wineo_core::gog::update::{self, Batch, Status};
use wineo_core::heroic_import;
use wineo_core::paths::Paths;
use wineo_core::text::Worded;

use super::Args;
use crate::commands::gog_support::{Account, dlc_json, error_json, reason_json, state_label, warn};
use crate::commands::table::render_columns;
use crate::language::{self, tr};

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    NotInstalled,
    Heroic,
    /// Its install stopped before it finished.
    Unfinished,
    Imported,
    /// Installed by wineo rather than migrated.
    Installed,
}

impl State {
    fn json(self) -> &'static str {
        match self {
            Self::NotInstalled => "not_installed",
            Self::Heroic => "heroic",
            Self::Unfinished => "unfinished",
            Self::Imported => "imported",
            Self::Installed => "installed",
        }
    }

    fn label(self) -> String {
        match self {
            Self::NotInstalled => tr!("install-not-installed"),
            Self::Heroic => tr!("gog-list-in-heroic"),
            Self::Unfinished => tr!("epic-state-unfinished"),
            Self::Imported => tr!("gog-list-imported"),
            Self::Installed => tr!("install-installed"),
        }
    }
}

struct Row<'a> {
    game: &'a OwnedProduct,
    state: State,
    /// The environment that records the game, whether or not it could be
    /// checked, or the one an unfinished install will get.
    environment: Option<String>,
    status: Option<&'a Status>,
}

pub(super) fn run(paths: &Paths, args: &Args) -> anyhow::Result<ExitCode> {
    let account = Account::new();
    let mut session = account.session(paths)?;
    let owned = owned::load(&mut session, args.refresh)?;
    // Each warning as `--json` says it, in English, and as stderr says it.
    let mut warnings: Vec<(String, Worded)> = owned
        .warning
        .iter()
        .map(|warning| (warning.to_string(), language::message(warning)))
        .collect();
    // GOG games live in the host library, so a portable folder has none to
    // check.
    let batch = if paths.portable_root().is_none() {
        update::check_all(&mut session, args.refresh)?
    } else {
        Batch::default()
    };
    for status in &batch.statuses {
        warnings.extend(
            status
                .warnings
                .iter()
                .map(|warning| (warning.to_string(), language::message(warning))),
        );
    }
    let in_heroic = heroic_ids(paths, &mut warnings);
    // Migrated is decided by what the environments record, so a game whose
    // update check failed is still listed as imported.
    let recorded = update::recorded_games(paths);
    // Read on first use, which is after the update check that can write
    // states. Once for the listing instead of once per game.
    let sources = LazyCell::new(|| InstallSources::read(paths));
    // Reversed so the first status of a game wins, as a linear search would.
    let checked: BTreeMap<u64, &Status> = batch
        .statuses
        .iter()
        .rev()
        .map(|status| (status.gog_id, status))
        .collect();

    let mut games: Vec<&OwnedProduct> = owned.games.iter().collect();
    games.sort_by_cached_key(|game| (game.title.to_lowercase(), game.id));
    let rows: Vec<Row> = games
        .into_iter()
        .map(|game| {
            let status = checked.get(&game.id).copied();
            let recorded = status
                .map(|status| status.environment.clone())
                .or_else(|| recorded.get(&game.id).cloned());
            let configless = || {
                sources
                    .unfinished_without_config(game.id)
                    .map(str::to_owned)
            };
            let (environment, state) = if let Some(name) = recorded {
                let state = match sources.state(&name, game.id) {
                    InstallState::Unfinished => State::Unfinished,
                    InstallState::Installed => State::Installed,
                    InstallState::Imported => State::Imported,
                };
                (Some(name), state)
            } else if let Some(name) = configless() {
                (Some(name), State::Unfinished)
            } else if in_heroic.contains(&game.id.to_string()) {
                (None, State::Heroic)
            } else {
                (None, State::NotInstalled)
            };
            Row {
                game,
                state,
                environment,
                status,
            }
        })
        .collect();

    // On stderr in both modes, and in the JSON for scripts.
    for (_, shown) in &warnings {
        warn(shown.clone());
    }
    if args.json {
        let warnings: Vec<&String> = warnings.iter().map(|(json, _)| json).collect();
        crate::commands::json::print(&json!({
            "games": rows.iter().map(game_json).collect::<Vec<_>>(),
            "errors": batch.errors.iter().map(error_json).collect::<Vec<_>>(),
            "warnings": warnings,
        }))?;
    } else {
        print_table(&rows);
        for error in &batch.errors {
            eprintln!(
                "{}",
                language::as_one(|| language::message(&error.message).within(|reason| tr!(
                    "update-failed",
                    name = language::text(&error.subject()),
                    reason = reason
                )))
                .whole()
            );
        }
    }
    Ok(if batch.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The ids of the GOG games Heroic installed. A Heroic that can't be read
/// only means none are marked.
fn heroic_ids(paths: &Paths, warnings: &mut Vec<(String, Worded)>) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let sources = match heroic_import::sources(paths, None) {
        Ok(sources) => sources,
        Err(error) => {
            warnings.push((
                format!("Couldn't read Heroic's games: {error:#}"),
                language::top(&error)
                    .inside(|error| tr!("gog-list-heroic-unreadable", error = error)),
            ));
            return ids;
        }
    };
    for source in sources {
        match source.gog_installed() {
            Ok(listing) => ids.extend(listing.games.into_iter().map(|game| game.id)),
            Err(error) => {
                warnings.push((
                    format!("Couldn't read Heroic's GOG games: {error:#}"),
                    language::top(&error)
                        .inside(|error| tr!("gog-list-heroic-gog-unreadable", error = error)),
                ));
            }
        }
    }
    ids
}

fn game_json(row: &Row) -> Value {
    let platforms = &row.game.works_on;
    let platforms: Vec<&str> = [
        (platforms.windows, "windows"),
        (platforms.mac, "mac"),
        (platforms.linux, "linux"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    let status = row.status;
    json!({
        "id": row.game.id.to_string(),
        "title": row.game.title,
        "platforms": platforms,
        "state": row.state.json(),
        "environment": row.environment,
        "track": status.map(|status| status.track.as_str()),
        "version": status.and_then(|status| status.installed.as_deref()),
        "branch": status.and_then(|status| status.branch.as_deref()),
        "pinned": status.and_then(|status| status.pinned.as_deref()),
        "update": status.map(|status| status.state.as_str()),
        "applicable": status.is_some_and(|status| status.applicable),
        "reason": status.map_or(Value::Null, |status| reason_json(&status.reason)),
        "unfinished": row.state == State::Unfinished
            || status.is_some_and(|status| status.unfinished),
        "dlc": status.map(|status| dlc_json(&status.dlc)).unwrap_or_default(),
    })
}

fn print_table(rows: &[Row]) {
    if rows.is_empty() {
        println!("{}", tr!("gog-list-none"));
        return;
    }
    let mut table = vec![[
        tr!("gog-list-column-id"),
        tr!("import-steam-column-title"),
        tr!("update-column-state"),
        tr!("gog-list-column-environment"),
        tr!("gog-list-column-track"),
        tr!("update-builds-column-version"),
        tr!("gog-list-column-update"),
    ]];
    for row in rows {
        let status = row.status;
        table.push([
            row.game.id.to_string(),
            row.game.title.clone(),
            row.state.label(),
            row.environment.clone().unwrap_or_default(),
            status
                .map(|status| status.track.as_str().to_owned())
                .unwrap_or_default(),
            // A Galaxy build reads by GOG's name for it, else by its id, as
            // `wineo update --check` shows it. JSON keeps the id.
            status
                .and_then(|status| status.installed_name.clone().or(status.installed.clone()))
                .unwrap_or_default(),
            status.map(state_label).unwrap_or_default(),
        ]);
    }
    for line in render_columns(&table) {
        println!("{line}");
    }
}
