//! `wineo runners switch FROM TO`: moving every environment that names one
//! runner to another, as `wineo set NAME runner=TO` would one at a time.

use crate::environment::{self, Environment};
use crate::error::Error;
use crate::operation::Operation;
use crate::paths::Paths;
use crate::settings::{self, ConfigFile};

/// What a switch did, each list sorted by name.
#[derive(Debug, Default)]
pub struct Switched {
    pub moved: Vec<String>,
    /// Running when its turn came, so left on `from`.
    pub running: Vec<String>,
    /// Refused by `set`'s own checks, with why, and left as they were.
    pub refused: Vec<(String, anyhow::Error)>,
    /// Named another runner by the time its lock was held, so left alone.
    pub changed: Vec<String>,
    /// Moved, and also in `moved`, but a step after the write failed.
    pub warned: Vec<(String, anyhow::Error)>,
}

impl Switched {
    /// No environment named `from`.
    pub fn is_empty(&self) -> bool {
        self.moved.is_empty()
            && self.running.is_empty()
            && self.refused.is_empty()
            && self.changed.is_empty()
    }
}

/// Moves every environment whose `runner` is exactly `from` to `to`. `to`
/// must resolve first, so a typo moves nothing. Each one goes through
/// `settings::apply`, under its own lock and with its own checks, and the
/// config keeps its comments and layout.
pub fn switch(paths: &Paths, from: &str, to: &str) -> anyhow::Result<Switched> {
    let global = crate::config::GlobalConfig::load(paths)?;
    super::Runners::new(paths, &global)?.resolve(to)?;
    let mut switched = Switched::default();
    for name in environment::names(paths)? {
        let Ok(environment) = Environment::load(paths, &name) else {
            continue;
        };
        if !environment
            .config
            .wine()
            .is_some_and(|wine| wine.runner == from)
        {
            continue;
        }
        test_gate();
        match settings::apply_expecting(
            paths,
            ConfigFile::Environment(&name),
            &[("runner", to)],
            &[],
            Some(from),
        ) {
            Ok(applied) => match applied.failed {
                None => switched.moved.push(name),
                Some(err) if applied.written => {
                    switched.moved.push(name.clone());
                    switched.warned.push((name, err));
                }
                Some(err) => switched.refused.push((name, err)),
            },
            // A running environment holds the lock `set` needs.
            Err(err) if is_running(&err) => switched.running.push(name),
            Err(err) if err.is::<settings::RunnerChanged>() => switched.changed.push(name),
            Err(err) => switched.refused.push((name, err)),
        }
    }
    Ok(switched)
}

/// For tests, which can't otherwise reach the moment between reading which
/// runner an environment names and taking its lock: in debug builds, with
/// `WINEO_TEST_SWITCH_GATE` set to a path, the switch makes that file there
/// and waits, ten seconds at most, for it to go. Unpromised, like every
/// `WINEO_TEST_*` variable.
fn test_gate() {
    #[cfg(debug_assertions)]
    {
        let Some(gate) = std::env::var_os("WINEO_TEST_SWITCH_GATE") else {
            return;
        };
        let gate = std::path::Path::new(&gate);
        if std::fs::write(gate, "").is_err() {
            return;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while gate.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn is_running(err: &anyhow::Error) -> bool {
    matches!(
        err.downcast_ref::<Error>(),
        Some(Error::Busy {
            holder: Some(Operation::Launch),
            ..
        }) | Some(Error::AlreadyRunning(_))
    )
}
