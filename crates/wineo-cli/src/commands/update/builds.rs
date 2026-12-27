//! `wineo update NAME --builds`: the builds GOG offers for a Galaxy game,
//! read only.

use std::process::ExitCode;

use serde_json::json;
use wineo_core::gog::migrate::MigrateError;
use wineo_core::gog::update::galaxy::listing::{self, Listed, Listing};
use wineo_core::paths::Paths;
use wineo_core::text::listed;

use super::Args;
use crate::commands::gog_support::{Account, warn_core};
use crate::commands::table::render_columns;
use crate::language::{self, tr};

pub(super) fn run(paths: &Paths, args: &Args) -> anyhow::Result<ExitCode> {
    if paths.portable_root().is_some() {
        return Err(MigrateError::Portable.into());
    }
    // clap requires a name with --builds.
    let name = args.name.as_deref().unwrap_or_default();
    let account = Account::new();
    let mut session = account.session(paths)?;
    let listing = listing::list(paths, &mut session, name, None, args.refresh, false)?;
    for warning in &listing.warnings {
        warn_core(warning);
    }
    if args.json {
        crate::commands::json::print(&listing_json(&listing))?;
    } else {
        print_table(&listing);
    }
    Ok(ExitCode::SUCCESS)
}

fn listing_json(listing: &Listing) -> serde_json::Value {
    json!({
        "environment": listing.environment,
        "id": listing.gog_id.to_string(),
        "track": "galaxy",
        "branch": listing.follow.branch,
        "pinned": listing.follow.pinned,
        "installed": listing.installed,
        "private_branches": listing.private_branches,
        "builds": listing.builds.iter().map(|build| json!({
            "branch": build.branch,
            "build": build.build,
            "version": build.version,
            "published": build.published,
            "latest": build.latest,
            "private": build.private,
        })).collect::<Vec<_>>(),
    })
}

/// The marks that apply to a build, in the order the app shows them.
fn marks(build: &Listed) -> String {
    let marks: Vec<String> = [
        (build.installed, tr!("update-builds-mark-installed")),
        (build.latest, tr!("update-builds-mark-latest")),
        (build.pinned, tr!("update-builds-mark-pinned")),
        (build.followed, tr!("update-builds-mark-followed")),
        (build.private, tr!("update-builds-mark-private")),
    ]
    .into_iter()
    .filter_map(|(on, mark)| on.then_some(mark))
    .collect();
    if marks.is_empty() {
        return String::new();
    }
    language::text(&listed(&marks))
}

fn print_table(listing: &Listing) {
    if listing.builds.is_empty() {
        println!(
            "{}",
            tr!("update-builds-none", title = listing.title.as_str())
        );
    } else {
        let mut table = vec![[
            tr!("update-builds-column-branch"),
            tr!("update-builds-column-build"),
            tr!("update-builds-column-version"),
            tr!("update-builds-column-published"),
            String::new(),
        ]];
        table.extend(listing.builds.iter().map(|build| {
            [
                build
                    .branch
                    .clone()
                    .unwrap_or_else(|| tr!("update-builds-default-branch")),
                build.build.clone(),
                build.version.clone().unwrap_or_else(|| "-".to_owned()),
                build.published_date().unwrap_or("-").to_owned(),
                marks(build),
            ]
        }));
        for line in render_columns(&table) {
            println!("{line}");
        }
    }
    if listing.private_branches {
        println!("{}", tr!("update-builds-private"));
    }
}
