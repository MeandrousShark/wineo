use std::time::Duration;

use anyhow::{Context, bail};

use crate::cancel::Token;
use crate::config::{DEFAULT_STOP_TIMEOUT, GlobalConfig};
use crate::environment::Environment;
use crate::error::{Result, Work, warning_line};
use crate::hooks::Phase;
use crate::installer::{self, Cleaned};
use crate::operation::{Locks, Operation};
use crate::paths::Paths;
use crate::process::Identity;
use crate::runtime::{LostRunCleanup, RunState, RunStatus, Runtime};
use crate::steam;
use crate::supervisor;
use crate::text::{Message, Text};

/// The result of stopping an environment.
#[derive(Debug)]
pub enum StopOutcome {
    Stopped {
        messages: Vec<Message>,
        action: StopAction,
    },
    NotRunning {
        messages: Vec<Message>,
    },
    CleanedUp {
        messages: Vec<Message>,
    },
    Unresolved {
        messages: Vec<Message>,
    },
}

impl StopOutcome {
    pub fn messages(&self) -> &[Message] {
        match self {
            StopOutcome::Stopped { messages, .. }
            | StopOutcome::NotRunning { messages }
            | StopOutcome::CleanedUp { messages }
            | StopOutcome::Unresolved { messages } => messages,
        }
    }
}

/// What stop actually did before returning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopAction {
    Run,
    BeforeCanceled,
    AfterWaited,
    AfterKilled,
}

/// Kills only the after hook identified when a confirmation was opened.
pub fn force_stop_after(
    paths: &Paths,
    name: &str,
    expected: &Identity,
) -> anyhow::Result<StopOutcome> {
    let locks = Locks::new(paths);
    if !locks.request_hook_force_for(name, expected)? {
        return Ok(StopOutcome::NotRunning {
            messages: Vec::new(),
        });
    }
    let token = Token::new();
    while locks.hook_group(name)? == Some((Phase::After, expected.clone())) {
        token.wait_timeout(Duration::from_millis(20));
    }
    Ok(StopOutcome::Stopped {
        messages: Vec::new(),
        action: StopAction::AfterKilled,
    })
}

/// Stops an environment, cleaning up a lost run or installer when needed.
pub fn stop(paths: &Paths, name: &str, force: bool) -> anyhow::Result<StopOutcome> {
    stop_with(paths, name, force, &Token::new(), |_| {})
}

#[derive(Debug)]
pub enum StopEvent {
    WaitingHook,
    WaitingAfter,
}

pub fn stop_with(
    paths: &Paths,
    name: &str,
    force: bool,
    token: &Token,
    events: impl FnMut(StopEvent),
) -> anyhow::Result<StopOutcome> {
    let outcome = stop_run_with(paths, name, force, token, events)?;
    let StopOutcome::NotRunning { mut messages } = outcome else {
        return Ok(outcome);
    };

    let (cleaned, warning) = clean_up_installer_with(paths, name, global_for_stop(paths))
        .with_context(|| {
        let record = Runtime::new(paths, name).operation_path();
        format!(
            "failed to clean up after {name}'s last installer. If nothing it started is running any more, delete {} to clear this",
            record.display()
        )
    })?;
    append_unique_warning(&mut messages, warning);
    match cleaned {
        Some(Cleaned::Stopped) => {
            messages.push(Text::plain(format!(
                "wineo could not confirm that {name}'s last installer had finished, so it stopped anything left behind"
            )).into());
            Ok(StopOutcome::CleanedUp { messages })
        }
        Some(Cleaned::Gone) => {
            messages.push(Text::plain(format!(
                "wineo could not confirm that {name}'s last installer had finished, and what it started had already exited"
            )).into());
            Ok(StopOutcome::CleanedUp { messages })
        }
        Some(Cleaned::Untracked | Cleaned::Unresolved) => {
            messages.push(installer::unresolved_message(paths, name).into());
            Ok(StopOutcome::Unresolved { messages })
        }
        None => Ok(StopOutcome::NotRunning { messages }),
    }
}

/// Stops an app run or cleans up after one that wineo lost track of.
pub fn stop_run_with(
    paths: &Paths,
    name: &str,
    force: bool,
    token: &Token,
    mut events: impl FnMut(StopEvent),
) -> anyhow::Result<StopOutcome> {
    Environment::ensure_exists(paths, name)?;
    if let Some(operation) = busy_with(paths, name)? {
        if matches!(operation, Operation::Hook(_)) {
            return Ok(
                match wait_hook(paths, name, force, false, token, &mut events)? {
                    Some(action) => StopOutcome::Stopped {
                        messages: Vec::new(),
                        action,
                    },
                    None => StopOutcome::NotRunning {
                        messages: Vec::new(),
                    },
                },
            );
        }
        bail!(
            "{name} is busy: {}, so there is no run to stop. Finish or cancel it in its terminal",
            operation.describe()
        );
    }

    let (stop_timeout, mut messages) = stop_timeout(paths);
    let runtime = Runtime::new(paths, name);
    // Stop must still work with a broken config or state file, even one
    // that other commands refuse (an unknown key or newer version): that is
    // deliberate under plan 0053, so it stops on the default timeout with the
    // warning from `stop_timeout`. Only a known
    // after hook can extend the wait beyond the ordinary run deadline.
    let has_after = Environment::load(paths, name)
        .ok()
        .is_some_and(|environment| {
            let Some(run) = runtime.read_state().ok().flatten() else {
                return false;
            };
            let target = environment.config.targets.get(&run.target);
            super::hooks(&environment, target).is_some_and(|hooks| hooks.after.is_some())
        });
    let grace = if force { 0 } else { stop_timeout };
    // A started hook gets its own grace once the game has ended. Read from
    // the run, so a config changed or broken since the launch can't shorten it.
    let hooked = runtime
        .read_state()
        .ok()
        .flatten()
        .is_some_and(|run| run.started.is_some());
    let hook_grace = if hooked { grace } else { 0 };
    let timeout = Duration::from_secs(u64::from(grace) + u64::from(hook_grace) + 10);
    if stop_supervisor(&runtime, force, timeout, has_after)
        .with_context(|| format!("failed to stop {name}"))?
        == Some(false)
    {
        // A finished state precedes the Hook handoff, which still holds the
        // run lock. Wait through it before checking the Hook lock.
        while has_after && runtime.is_running()? {
            if token.is_canceled() {
                return Err(crate::error::Error::Canceled(Work::Stop).into());
            }
            token.wait_timeout(Duration::from_millis(20));
        }
        wait_hook(paths, name, false, true, token, &mut events)?;
        return Ok(StopOutcome::Stopped {
            messages,
            action: StopAction::Run,
        });
    }

    let mut cleaned_proxied_run = false;
    match clean_up_lost_run(paths, name, timeout)? {
        LostRunOutcome::NotLost => {}
        LostRunOutcome::Unresolved {
            warning,
            message,
            hook,
        } => {
            append_warning(&mut messages, hook);
            append_warning(&mut messages, warning);
            messages.push(message.into());
            return Ok(StopOutcome::Unresolved { messages });
        }
        LostRunOutcome::Gone { warning, hook } => {
            append_warning(&mut messages, hook);
            append_warning(&mut messages, warning);
            if !Environment::load(paths, name)
                .ok()
                .is_some_and(|environment| {
                    matches!(environment.config.kind, crate::config::Kind::Proxied(_))
                })
            {
                messages.push(Text::plain(format!(
                    "wineo lost track of {name}'s last run, and what it started had already exited"
                )).into());
                return Ok(StopOutcome::CleanedUp { messages });
            }
            cleaned_proxied_run = true;
        }
        LostRunOutcome::Killed { warning, hook } => {
            append_warning(&mut messages, hook);
            append_warning(&mut messages, warning);
            messages.push(
                Text::plain(format!(
                    "wineo lost track of {name}'s last run, so it killed anything left behind"
                ))
                .into(),
            );
            return Ok(StopOutcome::CleanedUp { messages });
        }
    }
    if let Ok(environment) = Environment::load(paths, name)
        && let crate::config::Kind::Proxied(proxied) = environment.config.kind
    {
        // Stop never refuses over the global config (plan 0053). It only picks
        // which Steam install to look in, so a default can at worst miss the
        // game, and the warning says why.
        let loaded = global_for_stop(paths);
        append_unique_warning(&mut messages, loaded.warning);
        if let Some(install) = steam::active_for(paths, &loaded.config) {
            let mut reapers = steam::matching_reapers(&install, &proxied.app_id)
                .with_context(|| format!("failed to scan Steam processes for {name}"))?;
            if reapers.len() > 1 {
                bail!("More than one Steam process matches {name}.");
            }
            if let Some(reaper) = reapers.pop() {
                steam::stop_tree(
                    &reaper,
                    Duration::from_secs(u64::from(stop_timeout)),
                    force,
                    || token.is_canceled(),
                )
                .with_context(|| format!("failed to stop {name}"))?;
                return Ok(StopOutcome::Stopped {
                    messages,
                    action: StopAction::Run,
                });
            }
        }
    }
    if cleaned_proxied_run {
        messages.push(Text::plain(format!("wineo lost track of {name}'s last run")).into());
        Ok(StopOutcome::CleanedUp { messages })
    } else {
        Ok(StopOutcome::NotRunning { messages })
    }
}

/// Asks the run's supervisor to stop and waits for it to let go. None when
/// nothing was running; otherwise whether it left its run marked live.
fn stop_supervisor(
    runtime: &Runtime,
    force: bool,
    timeout: Duration,
    has_after: bool,
) -> Result<Option<bool>> {
    let Some(signalled) = supervisor::stop_with_after(runtime, force, timeout, has_after)? else {
        return Ok(None);
    };
    Ok(Some(left_live(runtime, signalled.run.as_ref())))
}

/// Whether the supervisor, signalled while the state read `signalled`, let
/// go with its run still marked running, which it does when it couldn't
/// confirm the run ended. That's a lost run now, to clean up as one rather
/// than call stopped. Told apart by the run, not the lock: another stop may
/// already hold the lock to clean it up.
fn left_live(runtime: &Runtime, signalled: Option<&RunState>) -> bool {
    let Some(run) = runtime
        .read_state()
        .ok()
        .flatten()
        .filter(|run| run.status == RunStatus::Running)
    else {
        return false;
    };
    match signalled.filter(|signalled| signalled.status == RunStatus::Running) {
        // The supervisor had published its run, so a different one has
        // started since.
        Some(signalled) => run.pid == signalled.pid && run.started_at == signalled.started_at,
        // It hadn't yet, so a live run now is most likely the one it
        // published after the signal. One started in the moment since can't
        // be told from it, and calling either stopped would be wrong.
        None => true,
    }
}

fn wait_hook(
    paths: &Paths,
    name: &str,
    force: bool,
    after_only: bool,
    token: &Token,
    events: &mut impl FnMut(StopEvent),
) -> Result<Option<StopAction>> {
    let locks = Locks::new(paths);
    let mut waiting = false;
    let mut listening = false;
    let mut requested = None;
    let mut action = None;
    while let Some(Operation::Hook(phase)) = locks.busy_with(name)? {
        if after_only && phase != Phase::After {
            break;
        }
        if !listening {
            events(StopEvent::WaitingHook);
            listening = true;
        }
        if token.is_canceled() {
            return Err(crate::error::Error::Canceled(Work::Stop));
        }
        if phase == Phase::After && !force && !waiting {
            events(StopEvent::WaitingAfter);
            waiting = true;
            if action != Some(StopAction::BeforeCanceled) {
                action = Some(StopAction::AfterWaited);
            }
        }
        if (phase == Phase::Before || force)
            && requested != Some(phase)
            && let Some(running) = locks.request_hook_stop(name, phase, force)?
        {
            requested = Some(phase);
            if force {
                crate::error::IoContext::context(running.kill_now(), || {
                    Text::plain("failed to signal the hook process group")
                })?;
            }
            action = Some(match phase {
                Phase::Before => StopAction::BeforeCanceled,
                Phase::After => StopAction::AfterKilled,
            });
        }
        token.wait_timeout(Duration::from_millis(20));
    }
    Ok(action)
}

/// Result of cleaning up state left behind by a lost app run. `hook` warns
/// about a started hook that was left alone, apart from the game's warning.
#[derive(Debug)]
pub(crate) enum LostRunOutcome {
    NotLost,
    Unresolved {
        warning: Option<Message>,
        message: Text,
        hook: Option<Message>,
    },
    Gone {
        warning: Option<Message>,
        hook: Option<Message>,
    },
    Killed {
        warning: Option<Message>,
        hook: Option<Message>,
    },
}

pub(crate) fn busy_with(paths: &Paths, name: &str) -> Result<Option<Operation>> {
    Locks::new(paths).busy_with(name)
}

/// Cleans up after a lost run without deciding how its result is presented.
pub(crate) fn clean_up_lost_run(
    paths: &Paths,
    name: &str,
    settle_timeout: Duration,
) -> Result<LostRunOutcome> {
    let runtime = Runtime::new(paths, name);
    let lost = runtime.clean_up_lost(settle_timeout, &paths.stats_log(name))?;
    let hook = lost.hook.warning();
    Ok(match lost.run {
        LostRunCleanup::NotLost => LostRunOutcome::NotLost,
        LostRunCleanup::Unresolved { warning } => LostRunOutcome::Unresolved {
            warning,
            message: runtime.unresolved_run_message(name),
            hook,
        },
        LostRunCleanup::Gone { warning } => LostRunOutcome::Gone { warning, hook },
        LostRunCleanup::Killed { warning } => LostRunOutcome::Killed { warning, hook },
    })
}

/// Stops whatever an installer left running when wineo could not confirm it
/// was done.
///
/// The warning says the global config was passed over for defaults.
pub(crate) fn clean_up_installer(
    paths: &Paths,
    name: &str,
) -> Result<(Option<Cleaned>, Option<Message>)> {
    clean_up_installer_with(paths, name, GlobalConfig::load_or_default(paths)?)
}

/// The global config for a stop, which never refuses over it (plan 0053): one
/// that can't be used means defaults and a warning, an unknown key included.
fn global_for_stop(paths: &Paths) -> crate::config::Loaded {
    GlobalConfig::load_or_default(paths).unwrap_or_else(|err| crate::config::Loaded {
        config: GlobalConfig::default(),
        warning: Some(crate::config::default_settings_warning(&err)),
    })
}

fn clean_up_installer_with(
    paths: &Paths,
    name: &str,
    loaded: crate::config::Loaded,
) -> Result<(Option<Cleaned>, Option<Message>)> {
    let timeout = installer::clean_up_timeout(&loaded.config);
    let cleaned = installer::clean_up(paths, &loaded.config, name, timeout)?;
    Ok((cleaned, loaded.warning))
}

pub(crate) fn stop_timeout(paths: &Paths) -> (u32, Vec<Message>) {
    match GlobalConfig::load(paths) {
        Ok(global) => (global.stop_timeout, Vec::new()),
        Err(err) => (
            DEFAULT_STOP_TIMEOUT,
            vec![warning_line(&crate::config::default_settings_warning(&err))],
        ),
    }
}

/// `stop_timeout` words a global config fallback the same way, so the line is
/// only added when it isn't already there.
fn append_unique_warning(messages: &mut Vec<Message>, warning: Option<Message>) {
    if let Some(warning) = warning {
        let line = warning_line(&warning);
        if !messages.contains(&line) {
            messages.push(line);
        }
    }
}

fn append_warning(messages: &mut Vec<Message>, warning: Option<Message>) {
    if let Some(warning) = warning {
        messages.push(warning_line(&warning));
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::thread;

    use super::*;
    use crate::paths::Paths;
    use crate::process;
    use crate::runners::Runners;
    use crate::runtime::RunMode;
    use crate::test_script::{KillOnDrop, write_script};

    #[test]
    fn the_same_fallback_warning_is_said_once() {
        let (_, mut messages) = {
            let root = tempfile::tempdir().unwrap();
            let home = root.path().to_owned();
            let paths = Paths::from_lookup(move |key| {
                (key == "HOME").then(|| OsString::from(home.as_os_str()))
            })
            .unwrap();
            fs::create_dir_all(paths.global_config().parent().unwrap()).unwrap();
            fs::write(paths.global_config(), "stop_timeout = [\n").unwrap();
            let timeout = stop_timeout(&paths);
            let loaded = GlobalConfig::load_or_default(&paths).unwrap();
            let mut messages = timeout.1.clone();
            append_unique_warning(&mut messages, loaded.warning);
            (timeout.0, messages)
        };
        assert_eq!(messages.len(), 1, "{messages:?}");
        append_unique_warning(&mut messages, Some(Text::plain("something else").into()));
        assert_eq!(messages.len(), 2, "{messages:?}");

        let mut unrelated = vec![Text::plain("warning: unrelated").into()];
        append_unique_warning(
            &mut unrelated,
            Some(Text::plain("using default settings: x").into()),
        );
        assert_eq!(unrelated.len(), 2, "{unrelated:?}");
    }

    fn paths(root: &std::path::Path) -> Paths {
        let root = root.to_owned();
        Paths::from_lookup(move |key| {
            let path = match key {
                "HOME" => root.clone(),
                "XDG_CONFIG_HOME" => root.join("config"),
                "XDG_DATA_HOME" => root.join("data"),
                "XDG_STATE_HOME" => root.join("state"),
                _ => return None,
            };
            Some(OsString::from(path.as_os_str()))
        })
        .unwrap()
    }

    fn stop_child(child: &mut Child) {
        if child.try_wait().unwrap().is_none() {
            let _ = child.kill();
        }
        let _ = child.wait();
    }

    #[test]
    fn stop_reports_an_environment_without_a_run() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let config = paths.environment_config("app");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(config, "kind = \"native\"\n").unwrap();

        let outcome = stop(&paths, "app", false).unwrap();

        assert!(matches!(outcome, StopOutcome::NotRunning { messages } if messages.is_empty()));
    }

    #[test]
    fn confirmed_after_kill_ignores_a_before_hook() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let locks = Locks::new(&paths);
        let guard = locks
            .acquire(Operation::Hook(Phase::Before), "app", &[])
            .unwrap();
        let running = Identity {
            group: 123,
            boot_id: "boot".to_owned(),
            leader_start: 456,
        };
        guard.record_hook(Phase::Before, Some(&running)).unwrap();
        assert!(matches!(
            force_stop_after(&paths, "app", &running).unwrap(),
            StopOutcome::NotRunning { .. }
        ));
        assert_eq!(
            locks.hook_group("app").unwrap(),
            Some((Phase::Before, running))
        );
    }

    #[test]
    fn a_lost_run_that_does_not_settle_keeps_its_state() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let runner_root = crate::test_dirs::data_dir(root.path()).join("runners");
        let bin = runner_root.join("fake/bin");
        fs::create_dir_all(&bin).unwrap();
        let release = root.path().join("release");
        let settled = root.path().join("settled");
        write_script(bin.join("wine"), "#!/bin/sh\nexit 0\n");
        // `-w` only returns once the test releases it, so cleanup can only come
        // back early through its settle bound. Giving up after about 10 s keeps
        // a broken bound from hanging the test.
        write_script(
            bin.join("wineserver"),
            format!(
                "#!/bin/sh\nif [ \"$1\" = \"-w\" ]; then\n  i=0\n  while [ ! -e '{}' ] && [ $i -lt 500 ]; do sleep 0.02; i=$((i + 1)); done\n  touch '{}'\nfi\nexit 0\n",
                release.display(),
                settled.display()
            ),
        );
        let runner = Runners::at(runner_root).resolve("fake").unwrap();

        let prefix = root.path().join("prefix");
        fs::create_dir_all(&prefix).unwrap();
        let prefix = fs::canonicalize(prefix).unwrap();
        let mut child = Command::new("sleep")
            .arg("60")
            .process_group(0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let mut run = RunState::running(
            RunMode::Detached,
            "app".to_owned(),
            pid,
            Some(pid),
            &Default::default(),
        );
        run.runner = Some(runner);
        run.prefix = Some(prefix);
        run.boot_id = process::boot_id();
        run.leader_start = process::start_time(pid);
        assert!(run.boot_id.is_some());
        assert!(run.leader_start.is_some());

        let runtime = Runtime::new(&paths, "app");
        runtime.write_state(&run).unwrap();
        let started = std::time::Instant::now();
        let outcome = clean_up_lost_run(&paths, "app", Duration::from_millis(30)).unwrap();
        let elapsed = started.elapsed();
        stop_child(&mut child);
        fs::write(&release, "").unwrap();

        let warning = match &outcome {
            LostRunOutcome::Unresolved { warning, .. } => warning
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            _ => panic!("expected an unresolved run, got {outcome:?}"),
        };
        assert!(
            warning
                .to_string()
                .contains("cleanup did not settle within 30 ms"),
            "{warning}"
        );
        // Far below the fake's own 10 s limit, yet loose enough for a loaded machine.
        assert!(
            elapsed < Duration::from_secs(5),
            "settling took {elapsed:?}"
        );
        // The abandoned settle check finishing late must not touch the state.
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while !settled.exists() {
            assert!(
                std::time::Instant::now() < deadline,
                "wineserver -w never returned"
            );
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(100));
        assert_eq!(
            runtime.read_state().unwrap().unwrap().status,
            RunStatus::Running
        );
        assert!(runtime.status().unwrap().lost);
        let guidance = runtime.unresolved_run_message("app");
        assert!(
            guidance
                .to_string()
                .contains("Verify its processes have stopped")
        );
        assert!(guidance.to_string().contains("state.toml"));
    }

    /// A Wine game whose leader exited before its kill answers the kill with
    /// `Unknown`, and the cleanup stops there: nothing proves the prefix is
    /// still the run's, so its wineserver is never told to kill anything.
    #[test]
    fn a_lost_wine_game_whose_kill_answers_unknown_never_runs_wineserver() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let runner_root = crate::test_dirs::data_dir(root.path()).join("runners");
        let bin = runner_root.join("fake/bin");
        fs::create_dir_all(&bin).unwrap();
        let calls = root.path().join("wineserver-calls");
        write_script(bin.join("wine"), "#!/bin/sh\nexit 0\n");
        write_script(
            bin.join("wineserver"),
            format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 0\n", calls.display()),
        );
        let runner = Runners::at(runner_root).resolve("fake").unwrap();
        let prefix = root.path().join("prefix");
        fs::create_dir_all(&prefix).unwrap();
        let prefix = fs::canonicalize(prefix).unwrap();

        // The leader waits on its stdin, so its identity is read while it
        // lives; then it exits and stays unreaped, leaving its member.
        let mut spawned = Command::new("sh")
            .args(["-c", "sleep 30 & read -r _"])
            .stdin(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let stdin = spawned.stdin.take().unwrap();
        let leader = KillOnDrop::group(spawned);
        let pid = leader.id();
        let identity = Identity::of(pid).unwrap();
        drop(stdin);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !process::leader_exited(leader.child()).unwrap() {
            assert!(
                std::time::Instant::now() < deadline,
                "the leader never exited"
            );
            thread::sleep(Duration::from_millis(5));
        }

        let mut run = running(pid);
        run.group = Some(pid);
        run.runner = Some(runner);
        run.prefix = Some(prefix);
        run.boot_id = Some(identity.boot_id.clone());
        run.leader_start = Some(identity.leader_start);
        let runtime = Runtime::new(&paths, "app");
        runtime.write_state(&run).unwrap();
        let outcome = clean_up_lost_run(&paths, "app", Duration::from_secs(5)).unwrap();
        assert!(!calls.exists(), "{}", fs::read_to_string(&calls).unwrap());
        assert!(
            matches!(outcome, LostRunOutcome::Unresolved { warning: None, .. }),
            "{outcome:?}"
        );
        assert!(runtime.status().unwrap().lost);
    }

    fn running(pid: u32) -> RunState {
        RunState::running(
            RunMode::Detached,
            "app".to_owned(),
            pid,
            None,
            &crate::launch::Overrides::default(),
        )
    }

    #[test]
    fn a_run_left_marked_running_is_live_whoever_holds_the_lock_now() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        let stopping = running(4242);
        runtime.write_state(&stopping).unwrap();
        assert!(left_live(&runtime, Some(&stopping)));
        // A second stop cleaning it up as lost holds the lock.
        let cleanup = runtime.try_lock().unwrap().unwrap();
        assert!(left_live(&runtime, Some(&stopping)));

        // A run that started since is another one.
        runtime.write_state(&running(4343)).unwrap();
        assert!(!left_live(&runtime, Some(&stopping)));
        drop(cleanup);
        let mut ended = stopping.clone();
        ended.finish(RunStatus::Stopped);
        runtime.write_state(&ended).unwrap();
        assert!(!left_live(&runtime, Some(&stopping)));
    }

    /// Stands in for a supervisor: the test holds the run lock, and the lock
    /// names a disposable child as its holder, so stop's signal goes there.
    fn name_holder(runtime: &Runtime) -> KillOnDrop {
        let holder = KillOnDrop::new(Command::new("sleep").arg("30").spawn().unwrap());
        let start = process::start_time(holder.id()).unwrap();
        fs::write(
            runtime.dir().join("lock"),
            format!("{} {start}\n", holder.id()),
        )
        .unwrap();
        holder
    }

    fn wait_signalled(holder: &mut KillOnDrop) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while holder.try_wait().unwrap().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the holder was never signalled"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn stop_in_background(
        runtime: &Runtime,
    ) -> thread::JoinHandle<crate::error::Result<Option<bool>>> {
        let runtime = runtime.clone();
        thread::spawn(move || stop_supervisor(&runtime, false, Duration::from_secs(10), false))
    }

    /// The stop reaches the supervisor before it has written its run, which
    /// it then gives up on and leaves marked running.
    #[test]
    fn a_run_published_after_the_signal_and_left_live_is_lost() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        let mut previous = running(4242);
        previous.finish(RunStatus::Stopped);
        runtime.write_state(&previous).unwrap();
        let lock = runtime.try_lock().unwrap().unwrap();
        let mut holder = name_holder(&runtime);

        let stopping = stop_in_background(&runtime);
        wait_signalled(&mut holder);
        // Long enough for the read after the signal to see the previous run.
        thread::sleep(Duration::from_millis(100));
        runtime.write_state(&running(4343)).unwrap();
        drop(lock);
        assert_eq!(stopping.join().unwrap().unwrap(), Some(true));
    }

    /// The run that was live when the stop began ended by itself, and the
    /// next supervisor had published its own before the stop reached it.
    #[test]
    fn the_run_left_live_is_the_signalled_supervisors_not_the_one_live_at_the_start() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        runtime.write_state(&running(4242)).unwrap();
        // A new holder that hasn't written its line yet.
        let lock = runtime.try_lock().unwrap().unwrap();
        fs::write(runtime.dir().join("lock"), "").unwrap();

        let stopping = stop_in_background(&runtime);
        // Long enough for a read when the stop began to see the first run.
        thread::sleep(Duration::from_millis(150));
        runtime.write_state(&running(4343)).unwrap();
        let mut holder = name_holder(&runtime);
        wait_signalled(&mut holder);
        drop(lock);
        assert_eq!(stopping.join().unwrap().unwrap(), Some(true));
    }
}
