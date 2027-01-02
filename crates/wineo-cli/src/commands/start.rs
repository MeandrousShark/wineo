use std::process::ExitCode;

use wineo_core::config::GlobalConfig;
use wineo_core::environment::Environment;
use wineo_core::installer::Output;
use wineo_core::launch::{self, LaunchEvent, Overrides, StartOutcome};
use wineo_core::paths::Paths;

use crate::cancel;
use crate::commands::build;
use crate::commands::details::rows;
use crate::commands::run::LaunchArgs;
use crate::commands::transfer::Cancellation;
use crate::language::{Told, tr};

#[derive(clap::Args)]
pub struct Args {
    /// Environment to start
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    #[command(flatten)]
    launch: LaunchArgs,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    match start(paths, &args.name, args.launch.into_overrides()) {
        Ok(true) => println!("{}", tr!("start-started", name = args.name.as_str())),
        Ok(false) => {}
        Err(err) if cancel::core(&err) => {
            return Ok(cancel::exit_code());
        }
        Err(err) => return Err(err),
    }
    Ok(ExitCode::SUCCESS)
}

pub fn start(paths: &Paths, name: &str, overrides: Overrides) -> anyhow::Result<bool> {
    let exe = std::env::current_exe().told(|| tr!("start-binary-not-found"))?;
    let mut cancellation = Some(Cancellation::new()?);
    let token = cancellation.as_ref().unwrap().token.clone();
    let mut signal_error = None;
    let result = launch::start(
        paths,
        name,
        overrides.clone(),
        &exe,
        &token,
        wineo_core::hooks::Output::Inherit,
        Output::Inherit,
        |event| {
            if matches!(event, LaunchEvent::Starting) {
                // While Ctrl+C still cancels, which runs the after hook.
                warn(paths, name);
                // The supervisor reply does not use the token. Restore normal Ctrl+C first.
                cancellation.take();
            } else if let LaunchEvent::AfterHook(hook) = event {
                match Cancellation::after_hook_with(&hook, token.is_canceled()) {
                    Ok(listener) => cancellation = Some(listener),
                    Err(err) => {
                        signal_error = Some(err);
                        hook.force();
                    }
                }
            } else {
                build::print_event(paths, name, event);
            }
        },
    );
    if let Some(err) = signal_error {
        return Err(err);
    }
    let result = result?;
    match result {
        StartOutcome::SteamAlreadyRunning => {
            eprintln!("{}", tr!("start-steam-already-running", name = name));
        }
        StartOutcome::SteamRequested => {
            println!("{}", tr!("start-steam-requested", name = name));
        }
        StartOutcome::SteamAdopted => println!("{}", tr!("start-steam-adopted", name = name)),
        _ => {}
    }
    if result == StartOutcome::AlreadyRunning {
        already_running(name, &overrides);
    }
    Ok(result == StartOutcome::Started)
}

/// Says what's wrong with the game's anti-cheat, if anything is.
fn warn(paths: &Paths, name: &str) {
    // The launch has read both by now. If one can't be read any more, that's
    // nothing to hold it up for.
    let Ok(environment) = Environment::load(paths, name) else {
        return;
    };
    let global = GlobalConfig::load(paths).unwrap_or_default();
    rows::say_starting(paths, &global, &environment);
}

fn already_running(name: &str, overrides: &Overrides) {
    if overrides.env.is_empty() && overrides.args.is_empty() {
        eprintln!("{}", tr!("start-already-running", name = name));
    } else {
        eprintln!("{}", tr!("start-already-running-options", name = name));
    }
}
