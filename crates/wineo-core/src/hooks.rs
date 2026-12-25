//! Shell hooks, separate from the program's environment and run state.

use std::fs::File;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

use rustix::process::Signal;
use serde::{Deserialize, Serialize};

use crate::cancel::Token;
use crate::error::{Error, IoContext, Result, Work};
use crate::operation::Guard;
use crate::paths::{PORTABLE_VAR, Paths};
use crate::process::{self, Identity};
use crate::runner::Runner;
use crate::text::Text;

const VARIABLES: [&str; 11] = [
    "WINEO_LAUNCHER",
    "WINEO_APP_ID",
    "WINEPREFIX",
    "WINEO_ENVIRONMENT",
    "WINEO_TARGET",
    "WINEO_EXE",
    "WINEO_PREFIX",
    "WINEO_HOOK",
    "WINEO_END",
    "WINEO_EXIT_CODE",
    "WINEO_SECONDS",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Before,
    After,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Exited,
    Failed,
    Stopped,
}

impl End {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exited => "exited",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ending {
    pub end: End,
    pub exit_code: Option<i32>,
    pub seconds: u64,
}

#[derive(Debug, Clone, Copy)]
pub enum Hook {
    Before,
    After(Ending),
}

impl Hook {
    pub fn phase(self) -> Phase {
        match self {
            Self::Before => Phase::Before,
            Self::After(_) => Phase::After,
        }
    }
}

/// Uses the configured exe and prefix, before target path checks have run.
#[derive(Debug)]
pub struct Context<'a> {
    pub environment: &'a str,
    pub target: &'a str,
    pub exe: &'a str,
    pub wine: Option<(&'a Runner, &'a Path)>,
    pub steam: Option<&'a Steam>,
    pub hook: Hook,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Steam {
    pub app_id: String,
    pub prefix: Option<std::path::PathBuf>,
}

impl Steam {
    pub fn new(install: &crate::steam::Install, app_id: &str) -> Self {
        let prefix = crate::steam::manifests(install)
            .into_iter()
            .find(|entry| entry.app_id == app_id)
            .map(|entry| {
                entry
                    .library
                    .join("steamapps/compatdata")
                    .join(app_id)
                    .join("pfx")
            });
        Self {
            app_id: app_id.to_owned(),
            prefix,
        }
    }
}

#[derive(Debug)]
pub enum Output {
    Inherit,
    File(File),
}

impl Output {
    fn apply(self, command: &mut Command) -> Result<()> {
        match self {
            Output::Inherit => {
                command.stdout(Stdio::inherit()).stderr(Stdio::inherit());
            }
            Output::File(file) => {
                let stderr = file
                    .try_clone()
                    .context(|| Text::plain("failed to clone hook output"))?;
                command.stdout(file).stderr(stderr);
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum Outcome {
    Finished(ExitStatus),
    /// A TERM trap exiting successfully must still cancel the launch.
    Canceled(ExitStatus),
}

fn command(paths: &Paths, context: &Context<'_>, text: &str) -> Command {
    let mut command = Command::new("sh");
    configure(&mut command, paths, context, text);
    command
}

fn configure(command: &mut Command, paths: &Paths, context: &Context<'_>, text: &str) {
    let ending = match context.hook {
        Hook::Before => None,
        Hook::After(ending) => Some(ending),
    };
    let variables = Variables {
        environment: context.environment,
        target: context.target,
        exe: context.exe,
        wine: context.wine,
        steam: context.steam,
        hook: context.hook.phase().as_str(),
        ending,
    };
    configure_variables(command, paths, &variables, text);
}

/// Everything a hook's shell is told, whichever hook it is.
struct Variables<'a> {
    environment: &'a str,
    target: &'a str,
    exe: &'a str,
    wine: Option<(&'a Runner, &'a Path)>,
    steam: Option<&'a Steam>,
    hook: &'static str,
    ending: Option<Ending>,
}

fn configure_variables(command: &mut Command, paths: &Paths, context: &Variables<'_>, text: &str) {
    command
        .args(["-c", text])
        .current_dir(paths.home())
        .process_group(0)
        .stdin(Stdio::null());
    for variable in VARIABLES {
        command.env_remove(variable);
    }
    command.env_remove(PORTABLE_VAR);
    command
        .env("WINEO_ENVIRONMENT", context.environment)
        .env("WINEO_TARGET", context.target)
        .env("WINEO_HOOK", context.hook);
    if let Some(steam) = context.steam {
        command
            .env("WINEO_LAUNCHER", "steam")
            .env("WINEO_APP_ID", &steam.app_id);
        if let Some(prefix) = &steam.prefix
            && prefix.is_dir()
        {
            command.env("WINEO_PREFIX", prefix);
        }
    } else {
        command.env("WINEO_EXE", context.exe);
    }
    if let Some((runner, prefix)) = context.wine {
        command.env("WINEO_PREFIX", runner.wine_prefix(prefix));
    }
    if let Some(root) = paths.portable_root() {
        command.env(PORTABLE_VAR, root);
    }
    if let Some(ending) = context.ending {
        command
            .env("WINEO_END", ending.end.as_str())
            .env(
                "WINEO_EXIT_CODE",
                ending
                    .exit_code
                    .map(|code| code.to_string())
                    .unwrap_or_default(),
            )
            .env("WINEO_SECONDS", ending.seconds.to_string());
    }
}

/// Runs under the caller's exclusive Hook guard. A forced token kills at once.
pub fn run(
    text: &str,
    paths: &Paths,
    context: &Context<'_>,
    guard: &Guard,
    token: &Token,
    stop_timeout: Duration,
    output: Output,
) -> Result<Outcome> {
    if token.is_canceled() {
        return Err(Error::Canceled(Work::Hook));
    }
    guard.record_hook(context.hook.phase(), None)?;
    let mut command = command(paths, context, text);
    output.apply(&mut command)?;
    let child = command
        .spawn()
        .context(|| Text::plain("failed to start hook"))?;
    process::quiet_core_dumps(&child);
    let mut spawned = Spawned {
        child,
        finished: false,
        gave_up: false,
    };
    let group = spawned.child.id();
    let running = Identity {
        group,
        boot_id: process::boot_id().ok_or_else(|| {
            Error::Unsettled(Text::plain("could not read hook boot identity").into())
        })?,
        leader_start: process::start_time(group).ok_or_else(|| {
            Error::Unsettled(Text::plain("could not read hook process identity").into())
        })?,
    };
    guard.record_hook(context.hook.phase(), Some(&running))?;
    let stopped = wait_for_exit_requested(
        &spawned.child,
        token,
        stop_timeout,
        process::group_has_live_members,
        || guard.hook_request(token),
        &mut spawned.gave_up,
    )?;
    let status = spawned
        .child
        .wait()
        .context(|| Text::plain("failed to wait for hook"))?;
    spawned.finished = true;
    guard.record_hook(context.hook.phase(), None)?;
    Ok(if stopped {
        Outcome::Canceled(status)
    } else {
        Outcome::Finished(status)
    })
}

#[cfg(test)]
fn wait_for_exit(
    child: &Child,
    token: &Token,
    stop_timeout: Duration,
    group_members: impl Fn(u32) -> Option<bool>,
) -> Result<bool> {
    wait_for_exit_requested(
        child,
        token,
        stop_timeout,
        group_members,
        || Ok(()),
        &mut false,
    )
}

const REQUEST_POLL: Duration = Duration::from_millis(20);
const UNCONFIRMED: &str = "the hook's processes could not be confirmed stopped";

/// The unreaped child pins its group number until the whole group settles,
/// so stopping it needs no `/proc` identity check.
fn wait_for_exit_requested(
    child: &Child,
    token: &Token,
    stop_timeout: Duration,
    group_members: impl Fn(u32) -> Option<bool>,
    mut request: impl FnMut() -> Result<()>,
    gave_up: &mut bool,
) -> Result<bool> {
    let mut escalation = process::Escalation::new(stop_timeout, None);
    let ended = process::stop_group_probed(
        child,
        Signal::TERM,
        &mut escalation,
        token,
        // A stop can also be asked for through the lock file.
        Some(REQUEST_POLL),
        |step| step.map_or_else(&mut request, |_| Ok(())),
        group_members,
    )
    .context(|| Text::plain("failed to stop the hook process group"))?
    // `Spawned` kills and reaps the group as `run` returns an error.
    .map_err(|(err, ended)| {
        *gave_up = true;
        process::failed_stop(err, ended == process::Ended::Stopped, UNCONFIRMED)
    })?;
    match ended {
        process::Ended::Exited => Ok(false),
        process::Ended::Stopped => Ok(true),
        // The leader is still unreaped here, so `Spawned` can kill the group
        // again safely as `run` returns this.
        process::Ended::Unconfirmed => Err(Error::Unsettled(Text::plain(UNCONFIRMED).into())),
    }
}

struct Spawned {
    child: Child,
    finished: bool,
    /// The stop gave up, having killed the group until none was left or its
    /// bound ran out.
    gave_up: bool,
}

impl Drop for Spawned {
    fn drop(&mut self) {
        if !self.finished {
            // This child is never reaped before cleanup, so its group number
            // cannot have been reused even if saving its identity failed.
            // Bounded, so a leader stuck in uninterruptible sleep can't hang.
            if self.gave_up {
                process::kill_once_and_reap(&mut self.child);
            } else {
                process::kill_and_reap(&mut self.child);
            }
        }
    }
}

/// What the started hook is told about its run: what `before` is told,
/// with `WINEO_HOOK=started`.
#[derive(Debug)]
pub struct StartedContext<'a> {
    pub environment: &'a str,
    pub target: &'a str,
    pub exe: &'a str,
    pub wine: Option<(&'a Runner, &'a Path)>,
    pub steam: Option<&'a Steam>,
}

/// Starts the started hook without waiting for it. It takes no lock: the
/// run it belongs to is what keeps others out.
pub fn spawn_started(
    text: &str,
    paths: &Paths,
    context: &StartedContext<'_>,
    output: Output,
) -> Result<Running> {
    let mut command = Command::new("sh");
    let variables = Variables {
        environment: context.environment,
        target: context.target,
        exe: context.exe,
        wine: context.wine,
        steam: context.steam,
        hook: "started",
        ending: None,
    };
    configure_variables(&mut command, paths, &variables, text);
    output.apply(&mut command)?;
    let child = command
        .spawn()
        .context(|| Text::plain("failed to start the started hook"))?;
    process::quiet_core_dumps(&child);
    let mut running = Running {
        child,
        identity: None,
        finished: false,
        gave_up: false,
        members: process::group_has_live_members,
    };
    // Read while the shell is unreaped, so the identity can't be a stranger's.
    running.identity = Identity::of(running.child.id());
    if running.identity.is_none() {
        return Err(Error::Unsettled(
            Text::plain("could not read the started hook's process identity, so it was stopped")
                .into(),
        ));
    }
    Ok(running)
}

/// A started hook wineo holds for its whole run. Its shell is never reaped
/// before the end, so its group number can't be reused meanwhile, and the
/// whole group ends with the run, even what the shell left in the
/// background. Dropping it kills the group.
#[derive(Debug)]
pub struct Running {
    child: Child,
    identity: Option<Identity>,
    finished: bool,
    /// The stop gave up, having killed the group until none was left or its
    /// bound ran out.
    gave_up: bool,
    /// Reads the group's live members; tests stand in for it.
    members: fn(u32) -> Option<bool>,
}

impl Running {
    pub fn identity(&self) -> &Identity {
        self.identity
            .as_ref()
            .expect("a running hook has its identity")
    }

    /// Ends the hook's whole group: TERM, then KILL once `stop_timeout` has
    /// passed or `force` says so. `forced` kills at once. Returns once
    /// nothing in the group is left. Err is a warning: a shell that had
    /// already exited non-zero by itself, or a group that couldn't be
    /// confirmed stopped. A hook that wineo itself stopped gets none.
    pub fn stop(
        mut self,
        stop_timeout: Duration,
        forced: bool,
        mut force: impl FnMut() -> bool,
    ) -> Result<()> {
        let exited_first = process::leader_exited(&self.child).unwrap_or(false);
        // The hook's own token: the run's requests are read through `force`.
        let token = Token::new();
        token.cancel();
        if forced {
            token.force();
        }
        let mut escalation = process::Escalation::new(stop_timeout, None);
        let mut killed_at = None;
        let ended = process::stop_group_probed(
            &self.child,
            Signal::TERM,
            &mut escalation,
            &token,
            Some(REQUEST_POLL),
            |step| {
                match step {
                    Some(process::Step::Kill | process::Step::Rekill) => {
                        killed_at.get_or_insert_with(std::time::Instant::now);
                    }
                    Some(process::Step::Ask) => {}
                    None => {
                        // A process stuck in uninterruptible sleep can
                        // outlast SIGKILL, and the run mustn't wait on it
                        // for good.
                        if killed_at.is_some_and(|at: std::time::Instant| {
                            at.elapsed() >= process::CLEANUP_BOUND
                        }) {
                            return Err(Error::Unsettled(Text::plain(STARTED_UNCONFIRMED).into()));
                        }
                        if !token.is_forced() && force() {
                            token.force();
                        }
                    }
                }
                Ok(())
            },
            self.members,
        )
        .context(|| Text::plain("failed to stop the started hook's process group"))?;
        let ended = match ended {
            Ok(ended) => ended,
            // The drop kills the group once more and reaps what it can.
            Err((err, _)) => {
                self.gave_up = true;
                return Err(err);
            }
        };
        let status = self
            .child
            .wait()
            .context(|| Text::plain("failed to wait for the started hook"))?;
        self.finished = true;
        if ended == process::Ended::Unconfirmed {
            return Err(Error::Unsettled(Text::plain(STARTED_UNCONFIRMED).into()));
        }
        if exited_first && !status.success() {
            return Err(Error::StartFailed(
                Text::plain(format!(
                    "the started hook exited with code {}.",
                    crate::runtime::exit_code(status)
                ))
                .into(),
            ));
        }
        Ok(())
    }
}

pub(crate) const STARTED_UNCONFIRMED: &str =
    "the started hook's processes could not be confirmed stopped";

/// What the drop says when a member outlived its kills. Dropping has no
/// channel to return it on, like `launch/orchestration.rs`'s warnings.
pub(crate) const STARTED_OUTLIVED: &str =
    "the started hook's processes were still running after wineo stopped them";

/// Ends a started hook that was never reaped, within `bound`. True when it
/// ran out of time with a member still alive. A stop that gave up already
/// reported its own error, so it is never true then.
fn end_started(
    child: &mut Child,
    gave_up: bool,
    bound: Duration,
    members: impl Fn(u32) -> Option<bool>,
) -> bool {
    if gave_up {
        process::kill_once_and_reap(child);
        false
    } else {
        process::kill_and_reap_report(child, bound, members).member_left
    }
}

/// [`end_started`], writing the warning to `out` when a member outlived it.
/// Write errors are ignored: a drop must never panic over a closed stderr.
fn end_started_and_warn(
    child: &mut Child,
    gave_up: bool,
    bound: Duration,
    members: impl Fn(u32) -> Option<bool>,
    out: &mut impl Write,
) {
    if end_started(child, gave_up, bound, members) {
        let _ = writeln!(out, "warning: {STARTED_OUTLIVED}.");
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.finished {
            // Still unreaped, so the group number is still the hook's.
            end_started_and_warn(
                &mut self.child,
                self.gave_up,
                process::CLEANUP_BOUND,
                self.members,
                &mut std::io::stderr(),
            );
        }
    }
}

#[cfg(test)]
mod tests;
