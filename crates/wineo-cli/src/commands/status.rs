use std::process::ExitCode;

use jiff::Timestamp;
use wineo_core::config::GlobalConfig;
use wineo_core::details::{self, Details, Game, clean_name};
use wineo_core::emulator::{Key, one_line};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::report::{self, EnvironmentReport, KindReport, OverviewFilter};
use wineo_core::runtime::{RunKind, RunMode, RunState, State};
use wineo_core::stats::Source;
use wineo_core::view::{LookedUpOutput, NamedOutput};

use super::table::{self, LABEL_GAP, LABEL_INDENT, LABEL_WIDTH, SavedGenres, label_line};
use super::{details as looked_up, json, library_state};
use wineo_core::time::{LocalZone, Zone, absolute};

use crate::language::{self, tr};
use crate::words::{self, day_label_with_year, duration_hm, relative};

#[derive(clap::Args)]
pub struct Args {
    /// Environment to show, every running environment if left out
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: Option<String>,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    match args.name {
        Some(name) => {
            let environment = Environment::load(paths, &name)?;
            // A broken global config only costs the runner version line.
            let global = GlobalConfig::load(paths).unwrap_or_else(|err| {
                // Every failure here is a fallback to defaults, so it reads
                // like the other commands' warning.
                eprintln!(
                    "{}",
                    language::warning_line(&wineo_core::config::default_settings_warning(&err))
                );
                GlobalConfig::default()
            });
            let library = library_state::lenient(paths);
            let (report, warnings) =
                EnvironmentReport::load_with_warnings(paths, &global, &environment, &library);
            for warning in warnings {
                eprintln!("{}", language::message(&warning).whole());
            }
            let report = report?;
            let now = Timestamp::now();
            let entry = library.environments.get(&name);
            let game = Game::new(&environment.config, entry.and_then(|entry| entry.app_id));
            let title = report::title_of(paths, &global, &environment);
            let shown = details::show(paths, game, &title, looked_up::language(), now);
            let platform = report::steam_platform_of(paths, &global, &environment);
            let rated = details::rated(paths, game, platform);
            let entry = entry.cloned().unwrap_or_default();
            let warning = details::warned(paths, &environment, &entry, || title, || platform);
            let anticheat = warning.as_ref().map(|warning| &warning.anticheat);
            if args.json {
                let configured = environment.config.wine().map(|wine| wine.runner.as_str());
                let looked_up = LookedUpOutput::new(&shown, rated.as_ref(), anticheat);
                json::print(&NamedOutput::new(&report, configured, looked_up))?;
            } else {
                print!("{}", render(&report, now, &LocalZone::new()));
                for line in shown.known().into_iter().flat_map(details_lines) {
                    println!("{line}");
                }
                for (label, value) in looked_up::rows::rows(rated.as_ref(), anticheat) {
                    println!("{}", label_line(&label, &value));
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        None => running(paths, args.json),
    }
}

fn running(paths: &Paths, json_output: bool) -> anyhow::Result<ExitCode> {
    let now = Timestamp::now();
    let tz = LocalZone::new();
    // Something holding an environment is happening now too, and so may be
    // whatever a lost run or an unresolved installer left, so all show here.
    let library = library_state::lenient(paths);
    let overview = report::overview(
        paths,
        OverviewFilter {
            tags: None,
            running_only: true,
        },
        &library,
    )?;
    let gathered = table::format_overview(overview, now, &tz);
    if json_output {
        let genres = SavedGenres::read(paths, gathered.store_ids());
        json::print(&gathered.json(&genres))?;
    } else {
        gathered.print_errors();
        if gathered.rows.is_empty() {
            eprintln!("{}", tr!("status-nothing-running"));
        } else {
            for line in table::render(&gathered.rows) {
                println!("{line}");
            }
        }
    }
    Ok(if gathered.failed() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Renders the full `status <name>` block, including its trailing newline.
fn render(report: &EnvironmentReport, now: Timestamp, tz: &dyn Zone) -> String {
    let mut lines = vec![header(report, now, tz)];
    let steam_title = |title: Option<&str>| {
        title.map(|title| clean_name(title).unwrap_or_else(|| report.name.clone()))
    };
    if report.bottle_busy {
        lines.push(format!("{:LABEL_INDENT$}{}", "", tr!("status-bottle-busy")));
    }
    if let Some(operation) = report.busy {
        lines.push(label_line(&tr!("status-busy"), &words::busy(operation)));
    } else if report.unresolved {
        lines.push(label_line(
            &tr!("status-busy"),
            &tr!("status-unresolved", name = report.name.as_str()),
        ));
    } else if report.status.lost {
        lines.push(label_line(
            &tr!("status-busy"),
            &tr!("status-lost-run", name = report.name.as_str()),
        ));
    }
    if let Some(run) = &report.status.run {
        let target_detail = match &report.kind {
            KindReport::Proxied { title, .. } => steam_title(title.as_deref()),
            KindReport::Wine | KindReport::Native => report.target_exe.clone(),
        };
        lines.push(label_line(
            &tr!("status-target"),
            &target_value(run, target_detail.as_deref()),
        ));
    }
    match &report.kind {
        KindReport::Wine => {}
        KindReport::Native => lines.push(label_line(&tr!("status-kind"), "native")),
        KindReport::Proxied {
            launcher,
            app_id,
            title,
            ..
        } => {
            lines.push(label_line(&tr!("status-kind"), "proxied"));
            lines.push(label_line(&tr!("status-launcher"), launcher.as_str()));
            lines.push(label_line(&tr!("status-app-id"), app_id));
            if let Some(title) = steam_title(title.as_deref()) {
                lines.push(label_line(&tr!("status-title"), &title));
            }
        }
    }
    if let Some(runner) = &report.runner {
        lines.push(label_line(
            &tr!("status-runner"),
            &runner_value(runner, report.runner_version.as_deref()),
        ));
    }
    if let Some(prefix) = &report.prefix {
        lines.push(label_line(&tr!("status-prefix"), prefix));
    }
    if !report.tags.is_empty() {
        lines.push(label_line(
            &tr!("status-tags"),
            &language::list(&report.tags),
        ));
    }
    if let Some(progress) = report.progress {
        lines.push(label_line(&tr!("status-progress"), progress.as_str()));
    }
    if let Some(notes) = report.notes.as_deref().and_then(notes_value) {
        lines.push(label_line(&tr!("status-notes"), &notes));
    }
    if !report.winetricks.is_empty() {
        let verbs: Vec<_> = report
            .winetricks
            .iter()
            .map(|verb| {
                if report.winetricks_missing.contains(verb) {
                    tr!("status-verb-missing", verb = verb.as_str())
                } else {
                    verb.clone()
                }
            })
            .collect();
        lines.push(label_line("winetricks", &language::list(&verbs)));
    }
    if report.gamemode {
        lines.push(label_line("gamemode", &tr!("status-on")));
    }
    for (label, enabled) in [
        ("gamescope", report.gamescope),
        ("mangohud", report.mangohud),
        ("wayland", report.wayland),
    ] {
        if enabled {
            lines.push(label_line(label, &tr!("status-on")));
        }
    }
    if let Some(hooks) = &report.hooks {
        let phases: Vec<_> = [
            ("before", &hooks.before),
            ("started", &hooks.started),
            ("after", &hooks.after),
        ]
        .into_iter()
        .filter_map(|(phase, command)| command.as_ref().map(|_| phase))
        .collect();
        if !phases.is_empty() {
            lines.push(label_line(&tr!("status-hooks"), &language::list(&phases)));
        }
    }
    if let Some(gameid) = &report.gameid {
        lines.push(label_line("gameid", gameid));
    }
    if let Some(store) = &report.store {
        lines.push(label_line(&tr!("status-store"), store));
    }
    for (label, component) in [("dxvk", &report.dxvk), ("vkd3d", &report.vkd3d)] {
        if let Some(component) = component {
            lines.push(label_line(
                label,
                &language::text(&report::component_value(component)),
            ));
        }
    }
    if let Some(emulation) = &report.emulation {
        for key in Key::ALL {
            if let Some(value) = key.value(emulation) {
                // The whole name is wider than the column.
                let label = match key {
                    Key::AspectRatio => "aspect",
                    key => key.name(),
                };
                lines.push(label_line(label, &one_line(&value)));
            }
        }
        for (name, value) in &emulation.options {
            lines.push(label_line("options", &one_line(&format!("{name}={value}"))));
        }
    }
    if !report.desktop.is_empty() {
        lines.push(label_line(
            &tr!("status-desktop"),
            &language::list(&report.desktop),
        ));
    }
    if let Some(played) = &report.played {
        lines.push(label_line(
            &tr!("status-played"),
            &played_value(played, now, tz),
        ));
    }
    if report.status.state == State::Running
        && let Some(run) = &report.status.run
    {
        lines.extend(pid_lines(&report.name, run, now));
    }
    lines.join("\n") + "\n"
}

fn header(report: &EnvironmentReport, now: Timestamp, tz: &dyn Zone) -> String {
    let name = &report.name;
    let status = &report.status;
    if let Some(install) = table::unfinished_install(status.state, &report.kind) {
        return match &install.problem {
            Some(reason) => language::message(&reason.clone().into()).within(|reason| {
                tr!(
                    "status-header-install-problem",
                    name = name.as_str(),
                    state = words::install_progress(install),
                    reason = reason
                )
            }),
            None => tr!(
                "status-header",
                name = name.as_str(),
                state = words::install_progress(install)
            ),
        };
    }
    match (status.state, &status.run) {
        (State::Inactive | State::SteamRunning | State::Starting | State::Running, None)
        | (State::Inactive | State::SteamRunning, Some(_)) => tr!(
            "status-header",
            name = name.as_str(),
            state = words::state(status.state)
        ),
        (State::Starting, Some(run)) => tr!(
            "status-header-starting",
            name = name.as_str(),
            at = absolute(run.started_at, tz),
            ago = relative(now, run.started_at)
        ),
        (State::Running, Some(run)) => {
            let at = absolute(run.started_at, tz);
            let ago = relative(now, run.started_at);
            if run.mode == RunMode::Attached {
                tr!(
                    "status-header-running-attached",
                    name = name.as_str(),
                    at = at,
                    ago = ago
                )
            } else {
                tr!(
                    "status-header-running",
                    name = name.as_str(),
                    at = at,
                    ago = ago
                )
            }
        }
        (State::Failed, Some(run)) if status.lost => tr!(
            "status-header-failed-lost",
            name = name.as_str(),
            at = absolute(run.started_at, tz),
            ago = relative(now, run.started_at)
        ),
        (State::Stopped, Some(run)) if run.lost => {
            let ended = run.ended_at.unwrap_or(run.started_at);
            tr!(
                "status-header-stopped-lost",
                name = name.as_str(),
                at = absolute(ended, tz),
                ago = relative(now, ended)
            )
        }
        (state, Some(run)) => {
            let ended = run.ended_at.unwrap_or(run.started_at);
            let at = absolute(ended, tz);
            let ago = relative(now, ended);
            let name = name.as_str();
            // `stopped` never shows a code: it can carry one from a program that
            // happened to exit right as the stop was requested.
            match (state, run.exit_code) {
                (State::Exited, Some(code)) => {
                    tr!(
                        "status-header-exited-code",
                        name = name,
                        code = code,
                        at = at,
                        ago = ago
                    )
                }
                (State::Exited, None) => {
                    tr!("status-header-exited", name = name, at = at, ago = ago)
                }
                (State::Failed, Some(code)) => {
                    tr!(
                        "status-header-failed-code",
                        name = name,
                        code = code,
                        at = at,
                        ago = ago
                    )
                }
                (State::Failed, None) => {
                    tr!("status-header-failed", name = name, at = at, ago = ago)
                }
                (State::Stopped, _) => {
                    tr!("status-header-stopped", name = name, at = at, ago = ago)
                }
                (State::Running | State::Starting | State::SteamRunning | State::Inactive, _) => {
                    unreachable!("handled above")
                }
            }
        }
        (_, None) => unreachable!("running and inactive are the only states without a run"),
    }
}

/// What's saved of a game's details, with only the start of the summary.
fn details_lines(details: &Details) -> Vec<String> {
    let about = details.summary.as_deref().and_then(notes_value);
    about
        .map(|about| (tr!("details-about"), about))
        .into_iter()
        .chain(looked_up::rows(details))
        .map(|(label, value)| label_line(&label, &value))
        .collect()
}

/// How much of the first line of the notes `status` shows.
const NOTES_LINE_MAX_CHARS: usize = 60;

/// The first line of the notes or a summary, cut, and how many lines follow it. Blank
/// lines at either end, which only a hand edit can leave, aren't counted.
fn notes_value(notes: &str) -> Option<String> {
    let notes = wineo_core::library::clean_notes(notes)?;
    let mut lines = notes.lines();
    let first = lines.next()?;
    let mut value = if first.chars().count() > NOTES_LINE_MAX_CHARS {
        let cut: String = first.chars().take(NOTES_LINE_MAX_CHARS).collect();
        format!("{cut}...")
    } else {
        first.to_owned()
    };
    let more = lines.count();
    if more > 0 {
        value.push_str(&tr!("status-notes-more", count = more));
    }
    Some(value)
}

fn target_value(run: &RunState, exe: Option<&str>) -> String {
    match exe {
        Some(exe) => format!("{} ({exe})", run.target),
        None => run.target.clone(),
    }
}

fn played_value(played: &report::Played, now: Timestamp, tz: &dyn Zone) -> String {
    if played.source == Source::Steam {
        return if played.playtime_unknown {
            tr!("status-played-unknown")
        } else {
            tr!("status-played-steam", time = duration_hm(played.seconds))
        };
    }
    // With no sessions, all of it came from a Heroic import.
    let mut value = if played.sessions == 0 {
        tr!("status-played-heroic", time = duration_hm(played.seconds))
    } else {
        tr!(
            "status-played-sessions",
            time = duration_hm(played.seconds),
            count = played.sessions
        )
    };
    if let Some(last_played) = played.last_played {
        value.push_str(&tr!(
            "status-played-last",
            day = day_label_with_year(now, last_played, tz)
        ));
    }
    value
}

fn runner_value(name: &str, version: Option<&str>) -> String {
    match version {
        Some(version) => format!("{name} ({version})"),
        None => name.to_owned(),
    }
}

fn pid_lines(name: &str, run: &RunState, now: Timestamp) -> Vec<String> {
    match run.program_exited_at {
        None => vec![label_line(&tr!("status-pid"), &run.pid.to_string())],
        Some(exited_at) => {
            let ago = relative(now, exited_at);
            let value = match run.exit_code {
                Some(code) => tr!(
                    "status-pid-exited-code",
                    pid = run.pid.to_string(),
                    ago = ago,
                    code = code
                ),
                None => tr!("status-pid-exited", pid = run.pid.to_string(), ago = ago),
            };
            vec![
                label_line(&tr!("status-pid"), &value),
                continuation_line(&match run.kind() {
                    RunKind::Native | RunKind::Proxied(_) => {
                        tr!("status-kept-running", name = name)
                    }
                    RunKind::Wine => tr!("status-prefix-kept-running"),
                }),
            ]
        }
    }
}

fn continuation_line(text: &str) -> String {
    format!(
        "{:width$}{text}",
        "",
        width = LABEL_INDENT + LABEL_WIDTH + LABEL_GAP
    )
}

#[cfg(test)]
mod tests;
