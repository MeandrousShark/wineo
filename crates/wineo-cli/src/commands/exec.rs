use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use anyhow::{Context, bail};
use signal_hook::consts::SIGINT;
use wineo_core::config::GlobalConfig;
use wineo_core::environment::Environment;
use wineo_core::launch::{self, Host, Launch, Settling, parse_env_assignment};
use wineo_core::operation::{Guard, Locks, Operation};
use wineo_core::paths::Paths;
use wineo_core::process;
use wineo_core::runtime::{Runtime, exit_code};
use wineo_core::supervisor::Supervisor;

use crate::cancel;
use crate::commands::build;
use crate::commands::transfer::Cancellation;
use crate::language::{self, tr};

#[derive(clap::Args)]
pub struct Args {
    /// Environment to run the program in
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    /// Set an environment variable, overriding the config
    #[arg(short, long = "env", value_name = "KEY=VALUE", value_parser = parse_env_assignment)]
    env: Vec<(String, String)>,

    /// Windows path, Unix path, or a name wine knows like winecfg
    #[arg(value_hint = clap::ValueHint::FilePath)]
    program: String,

    /// Arguments passed to the program
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    let environment = Environment::load(paths, &args.name)?;
    let env = args.env.into_iter().collect();
    // A store game macOS can't run says what it is before its runner or
    // prefix are looked at.
    wineo_core::capabilities::check_kind(
        wineo_core::capabilities::Capabilities::current(),
        &environment.config,
    )?;
    let (runner, _build_guard) = launch::runner_locked(paths, &global, &environment)?;
    Launch::check_exec(paths, &global, &environment, &runner, &args.program, &env)?;
    let cancellation = Cancellation::new()?;
    match launch::ensure_prefix(
        paths,
        &global,
        &environment,
        &runner,
        &cancellation.token,
        |event| build::print_event(paths, &environment.name, event),
    ) {
        Err(err) if cancel::core(&err) => {
            return Ok(cancel::exit_code());
        }
        Err(err) => return Err(err),
        Ok(()) => {}
    }
    drop(cancellation);
    let launch = Launch::exec(
        paths,
        &global,
        &environment,
        &args.program,
        &args.args,
        &env,
    )?;
    let Host::Wine { prefix, .. } = &launch.host else {
        unreachable!("exec launches always run in a prefix");
    };
    let locks = Locks::new(paths);
    let mut guard = Some(locks.acquire(Operation::Launch, &environment.name, &[prefix])?);
    Environment::ensure_exists(paths, &environment.name)?;
    Runtime::new(paths, &environment.name).check_resolved(&environment.name)?;
    // Claiming a folder can wait on its state lock, so Ctrl+C still works
    // until the program starts and takes Ctrl+C itself.
    let cancellation = Cancellation::new()?;
    let folders = launch::protect(paths, &environment, &launch, &cancellation.token);
    drop(cancellation);
    let folders = match folders {
        Err(err) if cancel::core(&err) => {
            return Ok(cancel::exit_code());
        }
        result => result?,
    };
    launch::reconcile(paths, &global, &environment, &launch, |event| {
        build::print_event(paths, &environment.name, event)
    })?;

    let crossover = launch
        .host
        .runner()
        .is_some_and(|runner| runner.is_crossover());
    let stop_timeout = Duration::from_secs(global.stop_timeout.into());
    let code = if crossover {
        let name = &environment.name;
        // One listener for the wrapper and the bottle wait both, so a Ctrl+C
        // between them still counts.
        let cancellation = Cancellation::new()?;
        let token = &cancellation.token;
        let mut bottle = Bottle {
            paths,
            name,
            launch: &launch,
            program: &args.program,
            guard: &mut guard,
        };
        match run_in_bottle(&mut bottle, stop_timeout, token)? {
            // From a game folder, the folder stays in use until the bottle
            // is idle, as for Wine.
            Wrapped::Exited(code) if !folders.is_empty() => {
                test_gate();
                if wait_for_bottle(&mut bottle, token)? {
                    i32::from(cancel::EXIT)
                } else {
                    code
                }
            }
            Wrapped::Exited(code) => code,
            Wrapped::Stopped => i32::from(cancel::EXIT),
        }
    } else if folders.is_empty() {
        run_attached(&launch)?
    } else {
        run_settled(&launch, stop_timeout, &args.program)?
    };
    drop(folders);
    Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
}

/// Runs a program from a GOG game folder until the prefix is idle, the way
/// `wineo run` does, so the folder stays in use while anything it started
/// still runs. Its own process group keeps the terminal's Ctrl+C away from
/// it: the first asks the prefix's programs to close, the next forces them.
fn run_settled(launch: &Launch, stop_timeout: Duration, program: &str) -> anyhow::Result<i32> {
    // Listening before the program starts, so an early Ctrl+C still counts.
    let supervisor = Supervisor::listen()?;
    let child = launch
        .command()
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| tr!("run-launcher-failed", launcher = launch.host.launcher()))?;
    process::quiet_core_dumps(&child);
    let mut lines = WaitLines::default();
    let settled =
        launch::watch_settled(
            supervisor,
            &launch.host,
            child,
            stop_timeout,
            |seen| match seen {
                Settling::Warning(err) => note(
                    &language::error(&err.into())
                        .within(|message| tr!("warning-line", message = message)),
                ),
                seen => lines.see(&seen, program, note),
            },
        );
    Ok(exit_code(settled.finish()?))
}

/// The lines saying why exec is still waiting, and how to stop it.
#[derive(Default)]
struct WaitLines {
    waiting: bool,
    stopping: bool,
}

impl WaitLines {
    fn see(&mut self, seen: &Settling, program: &str, mut say: impl FnMut(&str)) {
        match seen {
            Settling::StillWaiting => {
                self.waiting = true;
                say(&tr!("exec-waiting", program = file_name(program)));
                // A Ctrl+C before this line has already begun stopping them.
                if self.stopping {
                    say(&tr!("exec-force-hint"));
                }
            }
            Settling::Stopping => {
                self.stopping = true;
                if self.waiting {
                    say(&tr!("exec-force-hint"));
                }
            }
            _ => {}
        }
    }
}

/// The en-US `exec-force-hint`, which the tests below expect.
#[cfg(test)]
const FORCE_HINT: &str = "Press Ctrl+C again to force them to stop.";

/// The last part of a program as given, Windows path or not.
fn file_name(program: &str) -> &str {
    program.rsplit(['/', '\\']).next().unwrap_or(program)
}

fn note(message: &str) {
    let _ = writeln!(crate::output::stderr(), "{message}");
}

/// Runs `launch` on CrossOver, whose wrapper is all of it in wineo's reach:
/// the program runs detached in the bottle, so Ctrl+C can't reach it the way
/// `run_attached` lets it. The wrapper gets a group of its own instead, and
/// Ctrl+C stops it and ends the bottle's programs with `wineserver -k`, or,
/// while the environment runs or something else uses the bottle, stops only
/// the wrapper and says the program may still be open, so nothing else is
/// ended with it.
fn run_in_bottle(
    exec: &mut Bottle,
    stop_timeout: Duration,
    token: &wineo_core::cancel::Token,
) -> anyhow::Result<Wrapped> {
    let launch = exec.launch;
    let mut child = launch
        .command()
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| tr!("run-launcher-failed", launcher = launch.host.launcher()))?;
    process::quiet_core_dumps(&child);
    let mut escalation = process::Escalation::new(stop_timeout, None);
    // A forced cancel starts at the kill, so the bottle is seen to on
    // whichever step comes first.
    let mut bottle: Option<anyhow::Result<()>> = None;
    let stopped = process::stop_group(
        &child,
        rustix::process::Signal::TERM,
        &mut escalation,
        token,
        None,
        |step| {
            if step.is_some() && bottle.is_none() {
                bottle = Some(cancel_bottle(exec));
            }
            Ok::<(), std::convert::Infallible>(())
        },
    );
    let ended = match stopped {
        Ok(Ok(ended)) => ended,
        Ok(Err((never, _))) => match never {},
        Err(err) => {
            process::kill_and_reap(&mut child);
            return Err(anyhow::Error::from(err).context(tr!("exec-crossover-stop-failed")));
        }
    };
    let status = child
        .wait()
        .with_context(|| tr!("run-launcher-failed", launcher = launch.host.launcher()))?;
    if ended == process::Ended::Unconfirmed {
        bail!(tr!("exec-crossover-stop-failed"));
    }
    bottle.transpose()?;
    if ended == process::Ended::Stopped {
        return Ok(Wrapped::Stopped);
    }
    Ok(Wrapped::Exited(exit_code(status)))
}

/// For tests, which can't otherwise reach the moment between a CrossOver
/// exec's wrapper and its bottle wait: in debug builds, with
/// `WINEO_TEST_EXEC_BOTTLE_GATE` set to a path, exec makes that file there
/// and waits, ten seconds at most, for it to go. Unpromised, like every
/// `WINEO_TEST_*` variable.
fn test_gate() {
    #[cfg(debug_assertions)]
    {
        let Some(gate) = std::env::var_os("WINEO_TEST_EXEC_BOTTLE_GATE") else {
            return;
        };
        let gate = std::path::Path::new(&gate);
        if std::fs::write(gate, "").is_err() {
            return;
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while gate.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// A CrossOver exec as its cancel needs it.
struct Bottle<'a> {
    paths: &'a Paths,
    name: &'a str,
    launch: &'a Launch,
    program: &'a str,
    /// The exec's own launch locks, gone once a cancel has seen to the
    /// bottle.
    guard: &'a mut Option<Guard>,
}

/// How an exec's CrossOver wrapper ended.
enum Wrapped {
    Exited(i32),
    /// Canceled, and its bottle seen to.
    Stopped,
}

/// The bottle half of cancelling an exec on CrossOver: the program runs
/// detached there, out of the wrapper's group. Notes when a run's game or
/// another program kept it from being ended, and fails when it couldn't be
/// confirmed ended.
fn cancel_bottle(exec: &mut Bottle) -> anyhow::Result<()> {
    match launch::cancel_in_bottle(exec.paths, exec.name, &exec.launch.host, exec.guard) {
        Ok(Some(launch::BottleCancel::WrapperOnly)) => note(&tr!(
            "exec-crossover-left-open",
            program = file_name(exec.program),
            name = exec.name
        )),
        Ok(Some(launch::BottleCancel::Shared)) => note(&tr!(
            "exec-crossover-left-open-shared",
            program = file_name(exec.program)
        )),
        Ok(Some(launch::BottleCancel::Unconfirmed)) => bail!(tr!("exec-crossover-stop-failed")),
        Ok(Some(launch::BottleCancel::Ended) | None) => {}
        Err(err) => note(
            &language::error(&err.into()).within(|message| tr!("warning-line", message = message)),
        ),
    }
    Ok(())
}

/// Waits for the bottle to be idle after a CrossOver exec from a game folder
/// returned. True when Ctrl+C ended the wait, after seeing to the bottle as
/// a cancel during the wrapper does.
fn wait_for_bottle(exec: &mut Bottle, token: &wineo_core::cancel::Token) -> anyhow::Result<bool> {
    let Host::Wine { runner, prefix } = &exec.launch.host else {
        return Ok(false);
    };
    match runner.wait_idle_for_copy(prefix, token) {
        Err(wineo_core::error::Error::Canceled(_)) => {
            cancel_bottle(exec)?;
            Ok(true)
        }
        other => {
            other?;
            Ok(false)
        }
    }
}

/// Runs `launch` attached to the terminal.
fn run_attached(launch: &Launch) -> anyhow::Result<i32> {
    // The program shares our process group and gets Ctrl+C itself. wineo keeps
    // waiting instead of exiting out from under it.
    signal_hook::flag::register(SIGINT, Arc::new(AtomicBool::new(false)))
        .with_context(|| tr!("signal-setup-failed"))?;
    let mut child = launch
        .command()
        .spawn()
        .with_context(|| tr!("run-launcher-failed", launcher = launch.host.launcher()))?;
    process::quiet_core_dumps(&child);
    let status = child
        .wait()
        .with_context(|| tr!("run-launcher-failed", launcher = launch.host.launcher()))?;
    Ok(exit_code(status))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAITING: &str = "Waiting for programs launcher.exe started. Press Ctrl+C to stop them.";

    fn said(seen: &[Settling]) -> Vec<String> {
        let mut lines = WaitLines::default();
        let mut said = Vec::new();
        for seen in seen {
            lines.see(seen, "C:\\Games\\launcher.exe", |line| {
                said.push(line.to_owned())
            });
        }
        said
    }

    #[test]
    fn a_ctrl_c_during_the_wait_offers_to_force() {
        assert_eq!(
            said(&[Settling::Exited, Settling::StillWaiting, Settling::Stopping]),
            [WAITING, FORCE_HINT]
        );
    }

    #[test]
    fn a_ctrl_c_before_the_waiting_line_offers_to_force_right_after_it() {
        assert_eq!(
            said(&[Settling::Exited, Settling::Stopping, Settling::StillWaiting]),
            [WAITING, FORCE_HINT]
        );
    }

    #[test]
    fn nothing_is_said_when_the_wait_ends_at_once() {
        assert!(said(&[Settling::Exited, Settling::Tick]).is_empty());
        assert!(said(&[Settling::Stopping, Settling::Tick]).is_empty());
    }
}
