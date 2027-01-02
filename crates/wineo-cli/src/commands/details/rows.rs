//! ProtonDB's rating and the anti-cheat warning in words, for `details`,
//! `status`, and the line before a game starts.

use std::io::Write as _;

use wineo_core::config::GlobalConfig;
use wineo_core::details::{self, AntiCheat, Rated, Rating, Tier};
use wineo_core::environment::Environment;
use wineo_core::library;
use wineo_core::paths::Paths;
use wineo_core::report;
use wineo_l10n::shared::count;

use crate::language::{self, tr};

/// A label and a value for each that there's something to say about.
pub fn rows(rated: Option<&Rated>, anticheat: Option<&AntiCheat>) -> Vec<(String, String)> {
    let rating = rated
        .and_then(rating)
        .map(|rating| ("ProtonDB".to_owned(), rating));
    let anticheat = anticheat.map(|found| (tr!("details-anticheat"), problem(found)));
    rating.into_iter().chain(anticheat).collect()
}

fn rating(rated: &Rated) -> Option<String> {
    Some(match rated.rating.as_ref()?.rating {
        Rating::Rated {
            tier,
            recent: Some(recent),
            reports,
        } if recent != tier => tr!(
            "details-rated-lately",
            tier = word(tier),
            recent = word(recent),
            count = reports,
            reports = count(reports)
        ),
        Rating::Rated { tier, reports, .. } => {
            tr!(
                "details-rated",
                tier = word(tier),
                count = reports,
                reports = count(reports)
            )
        }
        Rating::Pending { .. } => tr!("details-rating-pending"),
        Rating::NoReports => tr!("details-no-reports"),
        Rating::OtherTier => return None,
    })
}

fn word(tier: Tier) -> String {
    tr!("details-tier", tier = tier.id())
}

fn problem(anticheat: &AntiCheat) -> String {
    if anticheat.names.is_empty() {
        return tr!("details-anticheat-broken");
    }
    tr!(
        "details-anticheat-broken-named",
        names = language::list(&anticheat.names)
    )
}

/// Writes that line to stderr, if there's one. A game starts whoever reads
/// what wineo says, so this takes no notice of a closed pipe or a full disk,
/// which would end wineo from `eprintln!` or `crate::output`.
pub fn say_starting(paths: &Paths, global: &GlobalConfig, environment: &Environment) {
    if let Some(line) = starting(paths, global, environment) {
        let _ = writeln!(std::io::stderr(), "{line}");
    }
}

/// The line for a game that's about to start and whose anti-cheat doesn't
/// work on Linux. It goes by the saved list, so it never holds up a start.
/// Whether someone chose to start it anyway in the app changes nothing here.
fn starting(paths: &Paths, global: &GlobalConfig, environment: &Environment) -> Option<String> {
    let mut library = library::load(paths);
    let entry = library.environments.remove(&environment.name);
    let title = || report::title_of(paths, global, environment);
    let warning = details::warned(
        paths,
        environment,
        &entry.unwrap_or_default(),
        title,
        || report::steam_platform_of(paths, global, environment),
    )?;
    let title = details::clean_name(&title()).unwrap_or_else(|| environment.name.clone());
    let names = &warning.anticheat.names;
    let said = language::as_one(|| {
        if names.is_empty() {
            tr!("details-anticheat-start", title = title.as_str())
        } else {
            tr!(
                "details-anticheat-start-named",
                title = title.as_str(),
                names = language::list(names)
            )
        }
    });
    Some(said.within(|message| tr!("warning-line", message = message)))
}

#[cfg(test)]
mod tests {
    use wineo_core::details::AntiCheatStatus;

    use super::*;
    use crate::language::testing_tests::assert_all_english;

    /// The joining of a list is core's, and the test language has none.
    #[test]
    fn an_anticheat_row_is_in_one_language() {
        let anticheat = AntiCheat {
            status: AntiCheatStatus::Broken,
            names: vec!["Guard".to_owned(), "Shield".to_owned()],
            url: String::new(),
        };
        assert_all_english(|| problem(&anticheat));
    }
}
