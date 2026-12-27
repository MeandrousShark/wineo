//! Steam games can't be watched or stopped here: finding a game's reaper
//! reads `/proc` and signals through pidfds, which only Linux has. Every call
//! fails with a plain error.

use std::collections::HashMap;
use std::io;
use std::time::Duration;

use rustix::fd::OwnedFd;

use super::Install;
pub use super::reaper::{Baseline, ClientState, Reaper};
use crate::text::text;

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        text!("core-steam-process-unsupported"),
    )
}

pub fn matching_reapers(_install: &Install, _app_id: &str) -> io::Result<Vec<Reaper>> {
    Err(unsupported())
}

pub fn reapers_by_app(
    _install: &Install,
    app_ids: &[String],
) -> io::Result<HashMap<String, Vec<Reaper>>> {
    // As on Linux, asking about no games needs no scan.
    if app_ids.is_empty() {
        return Ok(HashMap::new());
    }
    Err(unsupported())
}

pub fn client_state(_install: &Install) -> io::Result<ClientState> {
    Err(unsupported())
}

pub fn baseline(_install: &Install, _app_id: &str) -> io::Result<(Baseline, Vec<Reaper>)> {
    Err(unsupported())
}

pub fn eligible_reapers(
    _install: &Install,
    _app_id: &str,
    _baseline: &Baseline,
) -> io::Result<Vec<Reaper>> {
    Err(unsupported())
}

pub fn open_reaper(_reaper: &Reaper) -> io::Result<Option<OwnedFd>> {
    Err(unsupported())
}

pub fn wait_pidfd_exit(_pidfd: &OwnedFd) -> io::Result<()> {
    Err(unsupported())
}

pub fn reaper_exited(_pidfd: &OwnedFd) -> io::Result<bool> {
    Err(unsupported())
}

pub fn stop_tree(
    _reaper: &Reaper,
    _timeout: Duration,
    _force: bool,
    _escalate: impl FnMut() -> bool,
) -> io::Result<()> {
    Err(unsupported())
}
