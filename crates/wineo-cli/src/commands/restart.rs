use std::process::ExitCode;

use wineo_core::environment::Environment;
use wineo_core::launch::{self, StopAction};
use wineo_core::paths::Paths;
use wineo_core::runtime::Runtime;

use crate::cancel;
use crate::commands::run::LaunchArgs;
use crate::commands::start;
use crate::commands::transfer::Cancellation;
use crate::language::{self, tr};

#[derive(clap::Args)]
pub struct Args {
    /// Environment to restart
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    #[command(flatten)]
    launch: LaunchArgs,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let global = wineo_core::config::GlobalConfig::load(paths)?;
    let environment = Environment::load(paths, &args.name)?;
    let name = &environment.name;
    let overrides = if args.launch.is_empty() {
        Runtime::new(paths, name)
            .read_state()?
            .map(|run| run.overrides())
            .unwrap_or_default()
    } else {
        args.launch.into_overrides()
    };
    // What this platform can't do is refused before the running game is
    // stopped, whatever hooks there are.
    let target = launch::resolve_target(&environment, overrides.target.as_deref())
        .ok()
        .map(|(_, target)| target);
    wineo_core::capabilities::check_environment(
        wineo_core::capabilities::Capabilities::current(),
        &environment.config,
        target,
    )?;
    // Path checks must follow before, which may mount the target's files.
    let before = if environment.config.hooks.is_some()
        || environment
            .config
            .targets
            .values()
            .any(|target| target.hooks.is_some())
    {
        launch::resolve_target(&environment, overrides.target.as_deref())
            .ok()
            .and_then(|(_, target)| launch::hooks(&environment, Some(target)))
            .and_then(|hooks| hooks.before.as_ref())
    } else {
        None
    };
    if before.is_none() {
        let cancellation = Cancellation::new()?;
        let result = launch::prepare_target(
            paths,
            &global,
            &environment,
            &overrides,
            &cancellation.token,
            |event| crate::commands::build::print_event(paths, name, event),
        );
        // Dropped before stopping, so Ctrl+C can still abort a slow stop.
        drop(cancellation);
        match result {
            Err(err) if cancel::core(&err) => {
                return Ok(cancel::exit_code());
            }
            result => result?,
        }
        launch::Launch::target(paths, &global, &environment, &overrides)?;
    }
    // A game folder that can't be launched from must not lose its run.
    launch::precheck(paths, &global, &environment, &overrides)?;

    let token = wineo_core::cancel::Token::new();
    let mut cancellation = None;
    let mut signal_error = None;
    let result = launch::stop_run_with(paths, name, false, &token, |event| match event {
        launch::StopEvent::WaitingHook => match Cancellation::with_token(&token) {
            Ok(listener) => cancellation = Some(listener),
            Err(err) => {
                signal_error = Some(err);
                token.cancel();
            }
        },
        launch::StopEvent::WaitingAfter => eprintln!("{}", tr!("stop-waiting-after")),
    });
    drop(cancellation);
    if let Some(err) = signal_error {
        return Err(err);
    }
    let stopped = match result {
        Err(err) if cancel::core(&err) => {
            return Ok(cancel::exit_code());
        }
        result => result?,
    };
    for message in stopped.messages() {
        eprintln!("{}", language::message(message).whole());
    }
    let was_running = matches!(
        stopped,
        launch::StopOutcome::Stopped {
            action: StopAction::Run,
            ..
        }
    );
    match start::start(paths, name, overrides) {
        Ok(true) => {
            if was_running {
                println!("{}", tr!("restart-restarted", name = name));
            } else {
                println!("{}", tr!("start-started", name = name));
            }
        }
        Ok(false) => {}
        Err(err) if cancel::core(&err) => {
            return Ok(cancel::exit_code());
        }
        Err(err) => return Err(err),
    }
    Ok(ExitCode::SUCCESS)
}
