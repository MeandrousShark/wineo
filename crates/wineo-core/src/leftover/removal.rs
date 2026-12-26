//! Moving a prefix nothing uses to the trash.
//!
//! It's given an ordinary config first, and then removed like any other
//! environment, so the trash gives it back like one too. `review` says what
//! that would do and changes nothing. `move_to_trash` does it, and only when
//! everything it looks at again, with the locks held, is still what was shown.
//!
//! A prefix that's being made has no config yet, but `new` and `import` hold
//! its path's lock from before the first file until the config is written.

use std::convert::Infallible;
use std::path::{Path, PathBuf};

use anyhow::Result;
use jiff::Timestamp;
use rustix::fs::{Access, AtFlags, CWD, accessat};
use rustix::io::Errno;

use crate::cancel::Token;
use crate::capabilities::{Capabilities, Feature};
use crate::config::{Arch, EnvironmentConfig, GlobalConfig};
use crate::files::is_gone;
use crate::import::{config_text, write_config_once};
use crate::operation::{Guard, Locks, Operation};
use crate::paths::{self, Paths};
use crate::prefix;
use crate::runner::Runner;
use crate::runner_alias::ALIASES;
use crate::runners::{CandidateKind, Runners};
use crate::text::{Say, Text, fail, lines, text};
use crate::trash::{self, Before, Held, Identity, RemoveEvent, failpoint};
use crate::validate::{argument, scan_skipped, ways};

use super::naming::{self, Naming};
use super::{Item, Leftover, Why, contents, find, find_beside, is_prefix, running, shown};

/// What moving a prefix to the trash would do.
#[derive(Debug, Clone)]
pub struct Review {
    pub path: PathBuf,
    /// Without following links.
    pub size: u64,
    /// When Windows last changed something in it.
    pub changed: Option<Timestamp>,
    /// What's in it that isn't Windows' own, the largest first.
    pub items: Vec<Item>,
    identity: Identity,
    naming: Naming,
}

impl Review {
    /// The name it gets in the trash.
    pub fn name(&self) -> &str {
        &self.naming.name
    }

    /// The folder of its snapshots, which goes along.
    pub fn snapshots(&self) -> Option<&Path> {
        self.naming.snapshots.as_deref()
    }

    /// The labels of the snapshots that go along.
    pub fn snapshot_labels(&self) -> &[String] {
        &self.naming.labels
    }

    /// Folders with snapshots of it that stay where they are.
    pub fn snapshots_staying(&self) -> &[PathBuf] {
        &self.naming.staying
    }
}

/// Looks at the leftover prefix in the folder `name`, and at everything that
/// would stop it from being moved. The token can stop the measuring.
pub fn review(paths: &Paths, name: &str, token: &Token) -> Result<Review> {
    let leftover = leftover(paths, name, None)?;
    let naming = naming::choose(paths, &leftover.path)?;
    let contents = unused(paths, &leftover.path, &naming, token)?;
    Ok(Review {
        size: contents.size,
        changed: contents::last_change(&leftover.path),
        items: contents.items,
        identity: leftover.identity,
        naming,
        path: leftover.path,
    })
}

/// Why a prefix didn't get to the trash, and what that left.
#[derive(Debug)]
pub struct Stopped {
    pub error: anyhow::Error,
    pub left: Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// No environment, and nothing to recover: everything is as it was, or a
    /// failure right at the end came after it was all in the trash.
    Nothing,
    /// An ordinary environment with the prefix, called what the review said.
    Environment,
    /// A trash entry that was begun, to recover.
    Unfinished,
}

/// Moves the prefix that was shown to the trash, with its snapshots. It's
/// refused when anything isn't as it was in `review` any more. Stopped part
/// way, it leaves an ordinary environment, and the error says how to go on.
pub fn move_to_trash(
    paths: &Paths,
    review: &Review,
    token: &Token,
    events: impl FnMut(RemoveEvent),
) -> Result<trash::Entry> {
    move_or_stop(paths, review, token, events).map_err(|stopped| stopped.error)
}

/// `move_to_trash`, for a caller that goes by what's left.
pub fn move_or_stop(
    paths: &Paths,
    review: &Review,
    token: &Token,
    mut events: impl FnMut(RemoveEvent),
) -> Result<trash::Entry, Stopped> {
    let nothing = |error| Stopped {
        error,
        left: Left::Nothing,
    };
    let (guard, config) = prepare(paths, review, token).map_err(nothing)?;
    let name = review.name();
    let mut moving = false;
    register(paths, name, &config)
        .and_then(|()| {
            remove(paths, review, guard, token, |event| {
                moving |= event == RemoveEvent::Moving;
                events(event);
            })
        })
        .map_err(|error| stopped(paths, name, &config, moving, error))
}

/// Everything up to writing the config, with the locks it's written under.
fn prepare(paths: &Paths, review: &Review, token: &Token) -> Result<(Guard, String)> {
    let (path, name) = (&review.path, review.name());
    let guard = Locks::new(paths).acquire(Operation::Create, name, &[path])?;
    step("leftover.after_locks")?;
    let folder = path.file_name().unwrap_or_default().to_string_lossy();
    same_as_shown(review, &leftover(paths, &folder, None)?)?;
    if naming::choose(paths, path)? != review.naming {
        fail!("core-leftover-name-changed", path = shown(path));
    }
    unused(paths, path, &review.naming, token)?;
    let config = config(paths, path)?;
    step("leftover.before_config")?;
    trash::not_canceled(token)?;
    Ok((guard, config))
}

fn same_as_shown(review: &Review, leftover: &Leftover) -> Result<()> {
    if !review.identity.matches(leftover.identity) {
        fail!("core-leftover-changed", path = shown(&review.path));
    }
    Ok(())
}

fn remove(
    paths: &Paths,
    review: &Review,
    guard: Guard,
    token: &Token,
    events: impl FnMut(RemoveEvent),
) -> Result<trash::Entry> {
    step("leftover.after_config")?;
    let path = &review.path;
    let mut stamp = None;
    let mut check = |before| match before {
        Before::Waiting => check_running(paths, path),
        Before::Reading => {
            step("leftover.before_check")?;
            check_running(paths, path)?;
            stamp = Some(contents::stamp(path, token)?);
            step("leftover.before_move")
        }
        Before::Moving => {
            step("leftover.before_last")?;
            let folder = path.file_name().unwrap_or_default().to_string_lossy();
            same_as_shown(review, &leftover(paths, &folder, Some(review.name()))?)?;
            // The trash gives it back only as it was when it was read.
            if stamp != Some(contents::stamp(path, token)?) {
                fail!("core-leftover-written", path = shown(path));
            }
            check_running(paths, path)?;
            step("leftover.at_last")?;
            trash::not_canceled(token)
        }
    };
    let held = Held {
        guard,
        prefix: review.identity,
        check: &mut check,
    };
    trash::remove_held(paths, review.name(), held, token, events)
}

/// The leftover in the folder `name`, or why it isn't one that can be moved.
/// The environment `own` was made for it, and is no use of it.
fn leftover(paths: &Paths, name: &str, own: Option<&str>) -> Result<Leftover> {
    Capabilities::current().check(Feature::LinuxRunners)?;
    if name.contains('/') {
        fail!("core-leftover-path", name = shown(name));
    }
    let root = paths.default_prefix_root();
    let found = match own {
        Some(own) => find_beside(paths, name, own),
        None => find(paths, Some(name)),
    }
    .map_err(|skipped| match skipped.why {
        // The path of its marker would say nothing here.
        Why::Unfinished if own.is_some() => text!("core-leftover-other-unfinished"),
        _ => scan_skipped(&skipped),
    })?;
    let Some(leftover) = found.into_iter().next() else {
        let path = root.join(name);
        if name.is_empty() || name == "." || name == ".." || is_gone(&path) {
            fail!("core-leftover-none", name = shown(name), path = shown(root));
        }
        let real = path.symlink_metadata().is_ok_and(|meta| meta.is_dir());
        if real && !name.starts_with('.') && is_prefix(&path).unwrap_or(false) {
            fail!("core-leftover-used", path = shown(path));
        }
        fail!("core-leftover-not-prefix", path = shown(path));
    };
    if leftover.config_missing {
        let (path, ways) = (shown(&leftover.path), ways(paths, &leftover));
        fail!("core-leftover-config-missing", path, ways = lines(&ways));
    }
    Ok(leftover)
}

/// Everything about the prefix at `path` itself, and the snapshots that go
/// along, that keeps it where it is.
fn unused(
    paths: &Paths,
    path: &Path,
    naming: &Naming,
    token: &Token,
) -> Result<contents::Contents> {
    let snapshots = naming.snapshots.as_deref();
    for dir in [Some(path), snapshots].into_iter().flatten() {
        check_movable(dir)?;
        if let Some(mount) = trash::foreign_mount(dir, token)? {
            fail!("core-leftover-mounted", path = shown(mount));
        }
    }
    let contents = contents::measure(path, token)?;
    if let Some(dir) = snapshots {
        contents::check(dir, token)?;
    }
    check_running(paths, path)?;
    Ok(contents)
}

/// Moving a folder into another takes write access to both and to the folder
/// itself, which the trash would only find out half way.
fn check_movable(dir: &Path) -> Result<()> {
    let around = dir.parent().unwrap_or(dir);
    let trash = around.join(".wineo-trash");
    for dir in [dir, around, &trash] {
        let wanted = Access::WRITE_OK | Access::EXEC_OK;
        match accessat(CWD, dir, wanted, AtFlags::EACCESS) {
            Ok(()) => {}
            Err(Errno::NOENT) if dir == trash => {}
            Err(Errno::ACCESS | Errno::PERM | Errno::ROFS) => {
                fail!("core-leftover-locked", path = shown(dir));
            }
            Err(err) => {
                return Err(std::io::Error::from(err))
                    .say(|| text!("core-files-inspect", path = shown(dir)));
            }
        }
    }
    Ok(())
}

fn check_running(paths: &Paths, path: &Path) -> Result<()> {
    running::check(paths, Path::new("/proc"), path)
}

/// The config of an environment with the prefix at `path`, which doesn't need
/// its runner to be installed. A broken one would keep every other game's
/// prefix from being looked at, so it's read back here first.
fn config(paths: &Paths, path: &Path) -> Result<String> {
    let global = GlobalConfig::load_or_default(paths)?.config;
    let text = config_text(
        &paths.store_prefix(path)?,
        &runner(paths, &global, path)?,
        arch(path)?,
        None,
    )?;
    let read = EnvironmentConfig::parse(Path::new("<leftover>"), &text)?;
    let prefix = read.wine().map(|wine| paths.config_path(&wine.prefix));
    let same = |prefix: &PathBuf| paths::resolve(prefix) == paths::resolve(path);
    if !prefix.transpose()?.as_ref().is_some_and(same) {
        fail!("core-leftover-config-wrong", path = shown(path));
    }
    paths.check_prefix(path)?;
    Ok(text)
}

/// The default runner when it fits, else an installed one that does, else the
/// usual name of one.
fn runner(paths: &Paths, global: &GlobalConfig, path: &Path) -> Result<String> {
    let fits = |runner: &Runner| prefix::check_layout(runner, path).is_ok();
    let runners = Runners::new(paths, global)?;
    let default = &global.defaults.runner;
    if runners.resolve(default).is_ok_and(|runner| fits(&runner)) {
        return Ok(default.clone());
    }
    let proton = prefix::layout(path) == Some(prefix::Layout::Proton);
    let installed = if proton {
        runners.newest_proton()?.filter(fits)
    } else {
        runners
            .candidates(&runners.list()?)
            .into_iter()
            .filter(|candidate| candidate.kind != CandidateKind::Alias)
            .filter_map(|candidate| candidate.runner.ok())
            .find(fits)
    };
    Ok(match installed {
        Some(runner) => runner.name().to_owned(),
        None if proton => ALIASES[0].to_owned(),
        None => Runner::SYSTEM.to_owned(),
    })
}

/// What the registry says, or else what the Windows folder has.
fn arch(path: &Path) -> Result<Arch> {
    let wine = prefix::wine_prefix_in(path).unwrap_or_else(|| path.to_owned());
    if let Some(arch) = prefix::detect_arch(&wine)? {
        return Ok(arch);
    }
    let mut dir = wine.join("drive_c");
    for wanted in ["windows", "syswow64"] {
        let found = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .find(|entry| entry.file_name().eq_ignore_ascii_case(wanted));
        let Some(found) = found else {
            return Ok(Arch::Win32);
        };
        dir = found.path();
    }
    Ok(Arch::Win64)
}

fn register(paths: &Paths, name: &str, text: &str) -> Result<()> {
    let file = paths.environment_config(name);
    let _config = Locks::new(paths).config(&file)?;
    write_config_once(&file, text)
}

/// Says what's left when `error` stopped the move after its config was
/// written. A config that isn't the one meant for it is somebody else's.
fn stopped(paths: &Paths, name: &str, config: &str, moving: bool, error: anyhow::Error) -> Stopped {
    let command = argument(name);
    // No entry had the name before, so one that's pending now is this one's.
    if moving && trash::check_pending(paths, name, &[]).is_err() {
        let text = text!("core-leftover-stopped-moving", name, command);
        return Stopped {
            error: around(error, text),
            left: Left::Unfinished,
        };
    }
    let written = std::fs::read_to_string(paths.environment_config(name));
    if written.is_ok_and(|written| written == config) {
        let text = text!("core-leftover-stopped", name, command);
        return Stopped {
            error: around(error, text),
            left: Left::Environment,
        };
    }
    Stopped {
        error,
        left: Left::Nothing,
    }
}

fn around(error: anyhow::Error, text: Text) -> anyhow::Error {
    match Err::<Infallible, _>(error).say(|| text) {
        Err(error) => error,
        Ok(never) => match never {},
    }
}

/// Where a test can stop the move, or do something in the middle of it.
fn step(at: &'static str) -> Result<()> {
    #[cfg(test)]
    if let Some((_, hook)) = STEP.with(|step| step.borrow_mut().take_if(|(name, _)| *name == at)) {
        hook();
    }
    failpoint(at)
}

#[cfg(test)]
type Hook = Option<(&'static str, Box<dyn FnOnce()>)>;

#[cfg(test)]
thread_local! {
    pub(super) static STEP: std::cell::RefCell<Hook> = const { std::cell::RefCell::new(None) };
}
