//! The library as `wineo list` shows it: each environment of an overview with
//! its playtime, and the order they go in.

use std::cmp::Ordering;

use jiff::Timestamp;

use super::OverviewEnvironment;
use crate::details::clean_name;
use crate::library::{self, Library, SortFields, SortKey};
use crate::refresh::RefreshSnapshot;
use crate::source::Source;
use crate::stats;
use crate::text::Message;

/// One environment of an overview, with what the overview doesn't read.
#[derive(Debug, Clone)]
pub struct Game {
    pub environment: OverviewEnvironment,
    /// None when it can't be read.
    pub seconds: Option<i64>,
    pub last_played: Option<Timestamp>,
    pub added: Option<Timestamp>,
    pub favorite: bool,
}

/// Adds the playtime to `environments`, which `overview_from_snapshot` gave
/// for the same snapshot, so its configs, Steam's files, and each run's state
/// aren't read again. Whoever filters does it before this, since each game's
/// play log is read here. A log that can't be read is a warning.
pub fn games(
    snapshot: &RefreshSnapshot<'_>,
    environments: Vec<OverviewEnvironment>,
    library: &Library,
    now: Timestamp,
) -> (Vec<Game>, Vec<Message>) {
    let paths = snapshot.paths();
    let steam: Vec<_> = environments
        .iter()
        .map(|environment| {
            stats::steam_totals(snapshot.lenient_config(&environment.name), snapshot.steam())
        })
        .collect();
    let logs: Vec<_> = environments
        .iter()
        .zip(&steam)
        .filter(|(_, steam)| steam.is_none())
        .map(|(environment, _)| {
            (
                paths.stats_log(&environment.name),
                stats::running_of(&environment.status),
            )
        })
        .collect();
    let mut read = stats::totals_of(&logs, now).into_iter();
    let mut warnings = Vec::new();
    let games = environments
        .into_iter()
        .zip(steam)
        .map(|(environment, steam)| {
            let totals = steam
                .map(Ok)
                .or_else(|| read.next())
                .expect("every game without Steam's totals has a log read")
                .unwrap_or_else(|error| {
                    warnings.push(Message::of_error(&error));
                    stats::Totals {
                        seconds: None,
                        last_played: None,
                    }
                });
            let entry = library.environments.get(&environment.name);
            Game {
                seconds: totals.seconds,
                last_played: totals.last_played,
                added: entry.and_then(|entry| entry.added),
                favorite: entry.is_some_and(|entry| entry.favorite),
                environment,
            }
        })
        .collect();
    (games, warnings)
}

/// `title` on one line of a table, where two spaces end a column. `name`
/// stands in when nothing of it can be shown.
pub fn shown_title(title: &str, name: &str) -> String {
    let spaced = title.replace(char::is_control, " ");
    let title = clean_name(&spaced).unwrap_or_else(|| name.to_owned());
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// None is the environment's name, not its title.
    pub key: Option<SortKey>,
    /// Turns around the direction the key starts in.
    pub reverse: bool,
    pub favorites_first: bool,
}

/// Puts `games` in `order`. `label` words a source, so sorting by it goes by
/// what's shown.
pub fn sort(games: &mut Vec<Game>, order: Order, label: impl Fn(&Source) -> Option<String>) {
    let Some(key) = order.key else {
        games.sort_by(|a, b| {
            let favorites = if order.favorites_first {
                b.favorite.cmp(&a.favorite)
            } else {
                Ordering::Equal
            };
            let names = a.environment.name.cmp(&b.environment.name);
            favorites.then(if order.reverse {
                names.reverse()
            } else {
                names
            })
        });
        return;
    };
    // What's compared is worked out once a game, not once a comparison.
    struct Keyed {
        title: String,
        source: Option<String>,
        tags: Vec<String>,
        game: Game,
    }
    let mut keyed: Vec<Keyed> = games
        .drain(..)
        .map(|game| {
            let environment = &game.environment;
            let mut tags: Vec<String> = environment
                .tags
                .iter()
                .map(|tag| tag.to_lowercase())
                .collect();
            tags.sort_unstable();
            Keyed {
                title: shown_title(&environment.title, &environment.name).to_lowercase(),
                source: environment
                    .source
                    .as_ref()
                    .and_then(&label)
                    .map(|label| label.to_lowercase()),
                tags,
                game,
            }
        })
        .collect();
    let descending = key.starts_descending() != order.reverse;
    keyed.sort_by(|a, b| {
        library::compare(
            &fields(a),
            &fields(b),
            key,
            descending,
            order.favorites_first,
        )
    });
    games.extend(keyed.into_iter().map(|keyed| keyed.game));

    fn fields(keyed: &Keyed) -> SortFields<'_> {
        SortFields {
            title: &keyed.title,
            name: &keyed.game.environment.name,
            seconds: keyed.game.seconds.unwrap_or_default(),
            playtime_unknown: keyed.game.seconds.is_none(),
            last_played: keyed.game.last_played,
            added: keyed.game.added,
            source: keyed.source.as_deref(),
            tags: &keyed.tags,
            favorite: keyed.game.favorite,
        }
    }
}

#[cfg(test)]
mod tests;
