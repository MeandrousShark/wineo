use std::process::ExitCode;

use jiff::Timestamp;
use wineo_core::environment::Environment;
use wineo_core::heroic::HeroicSource;
use wineo_core::paths::Paths;
use wineo_core::stats::{self, HeroicImportResult, Log, Overview, OverviewOptions, Summary};
use wineo_core::view::{CollectionError, StatsCollectionOutput, StatsOutput, TagBreakdownOutput};

use super::table::label_line;
use super::{json, table};
use wineo_core::time::{LocalZone, Zone};

use crate::language::{self, tr};
use crate::text::{self, pad_left};
use crate::words::{day_label_with_year, duration_hm};

#[derive(clap::Args)]
pub struct Args {
    /// Environment to show, every environment's overview if left out
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: Option<String>,
    /// Show environments with every given tag
    #[arg(
        long = "tag",
        value_name = "TAG",
        conflicts_with_all = ["name", "import_heroic"],
        add = clap_complete::ArgValueCompleter::new(crate::completion::tags)
    )]
    tags: Vec<String>,
    /// Show playtime and membership grouped by tag
    #[arg(long, conflicts_with_all = ["name", "import_heroic"])]
    by_tag: bool,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
    /// Include the raw session log, only with NAME and --json
    #[arg(long, requires_all = ["name", "json"])]
    sessions: bool,
    /// Update every environment's Heroic playtime and exit
    #[arg(long, conflicts_with_all = ["name", "json", "sessions"])]
    import_heroic: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    if args.import_heroic {
        return import_heroic(paths);
    }
    match args.name {
        Some(name) => named(
            paths,
            &name,
            Timestamp::now(),
            &LocalZone::new(),
            args.json,
            args.sessions,
        ),
        None => overview(paths, args.json, &args.tags, args.by_tag),
    }
}

fn overview(
    paths: &Paths,
    json_output: bool,
    tags: &[String],
    by_tag: bool,
) -> anyhow::Result<ExitCode> {
    let overview = stats::overview_with_options(
        paths,
        OverviewOptions {
            tags: (!tags.is_empty()).then_some(tags),
            load_tags: by_tag,
        },
    )?;
    for warning in &overview.warnings {
        eprintln!("{}", language::warning_line(warning));
    }
    if json_output {
        let errors: Vec<CollectionError> = overview
            .errors
            .iter()
            .map(|error| CollectionError {
                name: error.name.clone(),
                message: error.message.clone(),
            })
            .collect();
        if by_tag {
            let breakdown = stats::by_tag(&overview);
            json::print(&TagBreakdownOutput::new(&breakdown, &errors))?;
        } else {
            let environments = overview
                .rows
                .iter()
                .map(|(name, summary)| StatsOutput::new(name, summary, None))
                .collect();
            json::print(&StatsCollectionOutput {
                environments,
                errors: &errors,
            })?;
        }
        return Ok(if overview.errors.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    for error in &overview.errors {
        eprintln!(
            "{}",
            language::message(&error.message)
                .within(|message| tr!("error-line", message = message))
        );
    }
    if overview.rows.is_empty() && !tags.is_empty() {
        println!(
            "{}",
            tr!("list-none-tagged", tags = tags.join(&tr!("list-and")))
        );
    } else if by_tag {
        print_by_tag(&overview);
    } else {
        print_overview(&overview, &overview.tz);
    }
    Ok(if overview.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn print_by_tag(overview: &Overview) {
    let breakdown = stats::by_tag(overview);
    let untagged = tr!("stats-untagged");
    let totals: Vec<_> = breakdown
        .tags
        .iter()
        .map(|(tag, totals)| (tag.as_str(), totals))
        .chain(
            breakdown
                .untagged
                .as_ref()
                .map(|totals| (untagged.as_str(), totals)),
        )
        .collect();
    if totals.is_empty() {
        return;
    }
    let sessions = tr!("stats-sessions");
    let sessions_w = totals
        .iter()
        .map(|(_, totals)| text::width(&totals.sessions.to_string()))
        .max()
        .unwrap_or(0)
        .max(text::width(&sessions));
    let mut rows = vec![[
        String::new(),
        tr!("stats-played"),
        pad_left(&sessions, sessions_w),
        tr!("stats-played-by"),
        tr!("stats-last-played"),
    ]];
    rows.extend(totals.iter().map(|(tag, totals)| {
        [
            (*tag).to_owned(),
            duration_hm(totals.seconds),
            pad_left(&totals.sessions.to_string(), sessions_w),
            tr!(
                "stats-played-by-value",
                played = totals.played_environments,
                total = totals.environments
            ),
            totals
                .last_played
                .map(|ts| day_label_with_year(overview.now, ts, &overview.tz))
                .unwrap_or_default(),
        ]
    }));
    for line in table::render_columns(&rows) {
        println!("{line}");
    }
    if overview.tags.values().any(|tags| tags.len() > 1) {
        println!("{}", tr!("stats-several-tags"));
    }
    print_steam_notes(overview);
}

fn print_overview(overview: &Overview, tz: &dyn Zone) {
    if overview.rows.is_empty() {
        return;
    }
    let played: Vec<&(String, Summary)> = overview
        .played
        .iter()
        .map(|&index| &overview.rows[index])
        .collect();
    if !played.is_empty() {
        let name_w = text::widest(played.iter().map(|(name, _)| name.as_str()));
        let played_header = tr!("stats-played");
        let sessions_header = tr!("stats-sessions");
        let played_w = played
            .iter()
            .map(|(_, s)| text::width(&duration_hm(s.seconds)))
            .max()
            .unwrap_or(0)
            .max(text::width(&played_header));
        let sessions_w = played
            .iter()
            .map(|(_, summary)| text::width(&overview_sessions(summary)))
            .max()
            .unwrap_or(0)
            .max(text::width(&sessions_header));
        println!(
            "{}  {}  {}  {}",
            text::pad("", name_w),
            text::pad(&played_header, played_w),
            pad_left(&sessions_header, sessions_w),
            tr!("stats-last-played")
        );
        for (name, summary) in &played {
            let mut last = summary
                .last_played
                .map(|ts| day_label_with_year(overview.now, ts, tz))
                .unwrap_or_default();
            if summary.running {
                last.push_str(&tr!("stats-running-suffix"));
            }
            println!(
                "{}  {}  {}  {last}",
                text::pad(name, name_w),
                text::pad(&duration_hm(summary.seconds), played_w),
                pad_left(&overview_sessions(summary), sessions_w),
            );
        }
    }
    println!(
        "{}",
        tr!(
            "stats-never-played-total",
            count = overview.never_played,
            total = duration_hm(overview.total_seconds)
        )
    );
    print_steam_notes(overview);
}

fn overview_sessions(summary: &Summary) -> String {
    if summary.source == stats::Source::Steam {
        "-".to_owned()
    } else {
        summary.sessions.to_string()
    }
}

fn print_steam_notes(overview: &Overview) {
    if overview.steam_games > 0 {
        println!("{}", tr!("stats-steam-note"));
    }
    match overview.unknown_steam_games {
        0 => {}
        count => println!("{}", tr!("stats-steam-unknown", count = count)),
    }
}

fn named(
    paths: &Paths,
    name: &str,
    now: Timestamp,
    tz: &dyn Zone,
    json_output: bool,
    include_sessions: bool,
) -> anyhow::Result<ExitCode> {
    Environment::ensure_exists(paths, name)?;
    let (summary, log, warnings) = stats::summary_with_log(paths, name, now, tz)?;
    for warning in &warnings {
        eprintln!("{}", language::warning_line(warning));
    }
    if json_output {
        let sessions_log = include_sessions
            .then(|| log.as_ref().map(|log| log.sessions.as_slice()))
            .flatten();
        json::print(&StatsOutput::new(name, &summary, sessions_log))?;
    } else {
        print!("{}", render_named(name, log.as_ref(), &summary, now, tz));
    }
    Ok(ExitCode::SUCCESS)
}

fn render_named(
    name: &str,
    log: Option<&Log>,
    summary: &Summary,
    now: Timestamp,
    tz: &dyn Zone,
) -> String {
    let mut lines = vec![name.to_owned()];
    if summary.source == stats::Source::Steam {
        if summary.playtime_unknown {
            lines.push(label_line(
                &tr!("status-played"),
                &tr!("stats-steam-unreadable"),
            ));
        } else {
            let mut value = tr!("status-played-steam", time = duration_hm(summary.seconds));
            if let Some(last) = summary.last_played {
                value.push_str(&tr!(
                    "status-played-last",
                    day = day_label_with_year(now, last, tz)
                ));
            }
            lines.push(label_line(&tr!("status-played"), &value));
        }
        return lines.join("\n") + "\n";
    }
    if summary.seconds == 0 {
        lines.push(label_line(&tr!("status-played"), &tr!("stats-never")));
        return lines.join("\n") + "\n";
    }
    let time = duration_hm(summary.seconds);
    let played = if summary.sessions == 0 {
        tr!("stats-played-heroic", time = time)
    } else if summary.imported_seconds > 0 {
        tr!(
            "stats-played-sessions-heroic",
            time = time,
            count = summary.sessions,
            heroic = duration_hm(summary.imported_seconds)
        )
    } else {
        tr!(
            "status-played-sessions",
            time = time,
            count = summary.sessions
        )
    };
    lines.push(label_line(&tr!("status-played"), &played));
    if let Some(average) = summary.average_seconds {
        lines.push(label_line(&tr!("stats-average"), &duration_hm(average)));
    }
    if let Some(longest) = &summary.longest {
        lines.push(label_line(
            &tr!("stats-longest"),
            &tr!(
                "stats-time-on-day",
                time = duration_hm(longest.seconds),
                day = day_label_with_year(now, longest.started_at, tz)
            ),
        ));
    }
    if let Some(first) = summary.first_played {
        lines.push(label_line(
            &tr!("stats-first"),
            &day_label_with_year(now, first, tz),
        ));
    }
    if let Some(last) = summary.last_played {
        let day = day_label_with_year(now, last, tz);
        let mut value = match log.and_then(|log| stats::last_session_seconds(log, summary, now)) {
            Some(seconds) => tr!("stats-day-for-time", day = day, time = duration_hm(seconds)),
            None => day,
        };
        if summary.running {
            value.push_str(&tr!("stats-running-suffix"));
        }
        lines.push(label_line(&tr!("stats-last"), &value));
    }
    lines.push(label_line(
        &tr!("stats-this-week"),
        &duration_hm(summary.this_week_seconds),
    ));
    lines.push(label_line(
        &tr!("stats-this-month"),
        &duration_hm(summary.this_month_seconds),
    ));
    if summary.targets.len() > 1 {
        let targets = summary
            .targets
            .iter()
            .map(|target| {
                tr!(
                    "stats-target",
                    target = target.target.as_str(),
                    time = duration_hm(target.seconds),
                    sessions = target.sessions
                )
            })
            .collect::<Vec<_>>();
        lines.push(label_line(&tr!("stats-targets"), &language::list(&targets)));
    }
    lines.join("\n") + "\n"
}

/// `wineo stats --import-heroic`: refreshes the `imported` line of every
/// environment with a `heroic_id`, printing one terse line for each it
/// updated. One environment's problem is warned about and skipped rather than
/// stopping the rest, and the command exits 1 if any of them failed.
fn import_heroic(paths: &Paths) -> anyhow::Result<ExitCode> {
    let sources = HeroicSource::discover_from_env()?;
    let mut failed = false;
    for result in stats::import_heroic_all(paths, &sources)? {
        match result {
            HeroicImportResult::EnvironmentError { name, error } => {
                let line = language::error(&error.into()).within(|error| {
                    tr!(
                        "warning-line",
                        message = tr!(
                            "stats-heroic-unreadable-environment",
                            name = name.as_str(),
                            error = error
                        )
                    )
                });
                eprintln!("{line}");
                failed = true;
            }
            HeroicImportResult::PlaytimeError { name, error } => {
                let line = language::error(&error.into()).within(|error| {
                    tr!(
                        "warning-line",
                        message = tr!(
                            "stats-heroic-unreadable-playtime",
                            name = name.as_str(),
                            error = error
                        )
                    )
                });
                eprintln!("{line}");
            }
            HeroicImportResult::ImportError { name, error } => {
                let line = language::error(&error.into()).within(|error| {
                    tr!(
                        "warning-line",
                        message = tr!(
                            "stats-heroic-import-failed",
                            name = name.as_str(),
                            error = error
                        )
                    )
                });
                eprintln!("{line}");
                failed = true;
            }
            HeroicImportResult::Imported { name, seconds } => {
                println!(
                    "{}",
                    tr!(
                        "stats-heroic-imported",
                        name = name.as_str(),
                        time = duration_hm(seconds)
                    )
                );
            }
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
mod tests;
