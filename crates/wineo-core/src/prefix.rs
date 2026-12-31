use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus, Stdio};
use std::time::Duration;

use rustix::process::Signal;

use crate::cancel::Token;
use crate::config::Arch;
use crate::error::{Error, IoContext, Result, Work};
use crate::installer::Output;
use crate::paths::{self, Paths};
use crate::process::{Ended, Escalation};
use crate::runner::{Family, Runner};
use crate::text::text;

const CHILD_POLL: Duration = Duration::from_millis(25);

const CANCEL_GRACE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub enum PrefixEvent {
    Started { dir: PathBuf },
    Finished,
}

pub fn is_prefix(dir: &Path) -> bool {
    dir.join("system.reg").is_file()
}

/// True when `dir` holds a wine prefix directly, or a Proton one in `pfx/`,
/// or is a CrossOver bottle, even one with only its `cxbottle.conf`. Used
/// where the runner isn't known, such as removing a broken environment.
pub fn holds_prefix(dir: &Path) -> bool {
    wine_prefix_in(dir).is_some()
}

/// The three ways a configured prefix folder can be laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// A wine prefix in the folder itself.
    Wine,
    /// Proton's compatdata, with the wine prefix in `pfx/`.
    Proton,
    /// A CrossOver bottle, as `crossover::bottle::is_bottle` tells one.
    Bottle,
}

impl Layout {
    /// The layout a runner of `family` uses.
    pub fn of(family: Family) -> Self {
        match family {
            Family::Wine => Self::Wine,
            Family::Proton => Self::Proton,
            Family::CrossOver => Self::Bottle,
        }
    }

    /// What `core-error-prefix-layout` picks its words by.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Wine => "wine",
            Self::Proton => "proton",
            Self::Bottle => "bottle",
        }
    }
}

/// What a runner needs instead of the layout a folder has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needed {
    Wine,
    Proton,
    Bottle,
    /// Wine's or Proton's, for a runner known only by its name.
    Either,
    /// Wine's where Proton's was found: "needs a Wine one".
    WineOne,
    /// Proton's where Wine's was found.
    ProtonOne,
}

impl Needed {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Wine => "wine",
            Self::Proton => "proton",
            Self::Bottle => "bottle",
            Self::Either => "either",
            Self::WineOne => "wine-one",
            Self::ProtonOne => "proton-one",
        }
    }
}

/// What `dir` holds, read from the folder alone. A bottle also holds a wine
/// prefix directly, so it is looked for first, and one in `pfx/`, even
/// through a symlink, is still a bottle, never a Proton prefix.
pub fn layout(dir: &Path) -> Option<Layout> {
    if crate::crossover::bottle::marks(dir) {
        Some(Layout::Bottle)
    } else if is_prefix(dir) {
        Some(Layout::Wine)
    } else if is_prefix(&dir.join("pfx")) {
        Some(Layout::Proton)
    } else {
        None
    }
}

/// Refuses `dir` when it holds another kind of runner's layout: a bottle
/// with a runner that isn't CrossOver, and a Wine or Proton prefix with
/// CrossOver, as well as Wine and Proton prefixes swapped. It reads the
/// folder, so it works whatever the runner is or wherever it was found.
pub fn check_layout(runner: &Runner, dir: &Path) -> Result<()> {
    let needed = Layout::of(runner.family());
    let found = match layout(dir) {
        // A folder with both a direct prefix and `pfx/` suits either.
        Some(Layout::Wine) if needed == Layout::Proton && is_prefix(&dir.join("pfx")) => {
            return Ok(());
        }
        Some(found) if found != needed => found,
        _ => return Ok(()),
    };
    Err(layout_error(dir, runner, found, needed))
}

/// `check_layout` for a runner known only by its configured name, such as
/// a config coming back from the trash: only whether it's CrossOver can be
/// told, so this refuses a bottle without CrossOver and anything else with
/// it.
pub fn check_layout_named(runner: &str, dir: &Path) -> Result<()> {
    let crossover = crate::crossover::names_crossover(runner);
    let (found, needed) = match layout(dir) {
        Some(Layout::Bottle) if !crossover => (Layout::Bottle, Needed::Either),
        Some(found) if crossover && found != Layout::Bottle => (found, Needed::Bottle),
        _ => return Ok(()),
    };
    Err(Error::PrefixLayout {
        path: dir.to_owned(),
        runner: runner.to_owned(),
        found,
        needed,
    })
}

/// `PrefixLayout`, worded "needs a Proton one" between two kinds of prefix
/// and naming both in full when a bottle is one of them.
pub(crate) fn layout_error(dir: &Path, runner: &Runner, found: Layout, needed: Layout) -> Error {
    let needed = match (found, needed) {
        (_, Layout::Bottle) => Needed::Bottle,
        (Layout::Bottle, Layout::Wine) => Needed::Wine,
        (Layout::Bottle, Layout::Proton) => Needed::Proton,
        (_, Layout::Wine) => Needed::WineOne,
        (_, Layout::Proton) => Needed::ProtonOne,
    };
    Error::PrefixLayout {
        path: dir.to_owned(),
        runner: runner.name().to_owned(),
        found,
        needed,
    }
}

/// Refuses a folder `new` can't make an environment in with `runner`, before
/// anything is built or adopted: another runner's layout, and for CrossOver
/// a bottle already there (that's `import`'s) or any folder at all, since
/// `cxbottle` makes each bottle in a new one.
pub fn check_new(runner: &Runner, dir: &Path) -> Result<()> {
    check_layout(runner, dir)?;
    if !runner.is_crossover() {
        return Ok(());
    }
    if crate::crossover::bottle::is_bottle(dir) {
        return Err(Error::CrossOver(crate::crossover::text::use_import(dir)));
    }
    if dir.symlink_metadata().is_ok() {
        return Err(Error::CrossOver(crate::crossover::text::folder_exists(dir)));
    }
    Ok(())
}

/// The wine prefix inside a configured prefix directory, worked out from the
/// layout rather than from the runner, so a verb that only reads still works
/// when the configured runner has gone missing.
pub fn wine_prefix_in(dir: &Path) -> Option<PathBuf> {
    let proton = dir.join("pfx");
    if is_prefix(dir) || crate::crossover::bottle::is_bottle(dir) {
        Some(dir.to_owned())
    } else if is_prefix(&proton) || crate::crossover::bottle::is_bottle(&proton) {
        Some(proton)
    } else {
        None
    }
}

/// Reads the arch wine records in the registry header, e.g. `#arch=win64`.
pub fn detect_arch(dir: &Path) -> Result<Option<Arch>> {
    let path = dir.join("system.reg");
    let file = File::open(&path).context(|| text!("core-files-read", path))?;
    for line in BufReader::new(file).lines().take(10) {
        let line = line.context(|| text!("core-files-read", path))?;
        if let Some(arch) = line.strip_prefix("#arch=") {
            return Ok(arch.trim().parse().ok());
        }
    }
    Ok(None)
}

/// What a configured prefix dir needs before wine can use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildPlan {
    /// It already holds a prefix of the runner's layout.
    Ready,
    /// It is missing or empty, and safe to build a prefix in.
    Build,
}

/// Decides whether a prefix can be built in `dir` without hiding a real one
/// that just isn't reachable, like one on an unmounted drive. Changes nothing
/// on disk. An empty dir outside `prefix_root` can't be told apart from a
/// mount point, so it is refused with `EmptyPrefix` unless `empty_confirmed`.
/// So is a missing dir outside `prefix_root` whose parent is empty, and a
/// bottle the runner's app can't run.
pub fn build_plan(
    paths: &Paths,
    prefix_root: &Path,
    runner: &Runner,
    dir: &Path,
    empty_confirmed: bool,
) -> Result<BuildPlan> {
    check_layout(runner, dir)?;
    let ready = if runner.is_crossover() {
        crate::crossover::bottle::check_runs_if_made(runner.name(), dir)?;
        crate::crossover::bottle::is_bottle(dir)
    } else {
        is_prefix(&runner.wine_prefix(dir))
    };
    if ready {
        return Ok(BuildPlan::Ready);
    }
    paths.check_prefix(dir)?;

    let under_root = paths::resolve(dir)
        .strip_prefix(paths::resolve(prefix_root))
        .is_ok_and(|rest| !rest.as_os_str().is_empty());
    match fs::read_dir(dir) {
        // Even an empty one, since cxbottle makes the folder itself.
        Ok(_) if runner.is_crossover() => {
            return Err(Error::CrossOver(crate::crossover::text::folder_exists(dir)));
        }
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(Error::NotAPrefix(dir.to_owned()));
            }
            if !under_root && !empty_confirmed {
                return Err(Error::EmptyPrefix(dir.to_owned()));
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            // A dangling symlink points at something unreachable, and
            // building through it would hide whatever was there.
            if dir.symlink_metadata().is_ok() {
                return Err(Error::MissingPrefix(dir.to_owned()));
            }
            if let Some(parent) = dir.parent()
                && !under_root
            {
                if !parent.exists() {
                    return Err(Error::PrefixParentMissing {
                        prefix: dir.to_owned(),
                        parent: parent.to_owned(),
                    });
                }
                if !empty_confirmed && is_empty_dir(parent) {
                    return Err(Error::EmptyPrefixParent {
                        prefix: dir.to_owned(),
                        parent: parent.to_owned(),
                    });
                }
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotADirectory => {
            return Err(Error::NotAPrefix(dir.to_owned()));
        }
        Err(err) => {
            return Err(err).context(|| text!("core-files-read", path = dir));
        }
    }
    Ok(BuildPlan::Build)
}

pub(crate) fn is_empty_dir(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none())
}

/// Makes sure `dir` can hold a new prefix. Returns true if this call created it.
pub fn prepare_dir(dir: &Path) -> Result<bool> {
    match fs::read_dir(dir) {
        Ok(mut entries) => match entries.next() {
            Some(_) => Err(Error::NotAPrefix(dir.to_owned())),
            None => Ok(false),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = dir.parent() {
                fs::create_dir_all(parent).context(|| text!("core-files-create", path = parent))?;
            }
            match fs::create_dir(dir) {
                Ok(()) => Ok(true),
                // Created by someone else in the meantime, so never ours to clean up.
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => prepare_dir(dir),
                Err(err) => Err(err).context(|| text!("core-files-create", path = dir)),
            }
        }
        Err(err) => Err(err).context(|| text!("core-files-read", path = dir)),
    }
}

/// Initializes a prefix, allowing a caller to cancel and follow the child.
/// CrossOver's `cxbottle` makes the bottle folder itself, so `dir` mustn't
/// exist for it, and `name` goes in the bottle's description.
#[allow(clippy::too_many_arguments)]
pub fn create(
    runner: &Runner,
    dir: &Path,
    name: &str,
    arch: Arch,
    log: &Path,
    token: &Token,
    output: Output<'_>,
    mut events: impl FnMut(PrefixEvent),
) -> Result<()> {
    if token.is_canceled() {
        return Err(Error::Canceled(Work::PrefixCreation));
    }
    let error_log = match output {
        Output::Inherit => log,
        Output::Log(path) => path,
    };
    let mut started = false;
    let result = (|| {
        if let Output::Inherit = output {
            File::create(log).context(|| text!("core-files-create", path = log))?;
        }
        // umu creates the prefix when it is handed an empty program, and waits for
        // it. Proton prefixes are always win64, so WINEARCH means nothing there.
        let mut command = match runner.family() {
            Family::Proton => {
                let mut command = runner.command(dir, &[])?;
                command.arg("");
                command
            }
            Family::Wine => {
                let mut command = runner.command(dir, &[])?;
                command
                    .env("WINEARCH", arch.as_str())
                    .args(["wineboot", "--init"]);
                command
            }
            Family::CrossOver => crate::crossover::bottle::create_command(runner, dir, name)?,
        };
        command.stdin(Stdio::null()).process_group(0);
        if let Output::Log(path) = output {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).context(|| text!("core-files-create", path = parent))?;
            }
            let file = File::create(path).context(|| text!("core-files-create", path))?;
            let stderr = file
                .try_clone()
                .context(|| text!("core-files-open", path))?;
            command.stdout(file).stderr(stderr);
        }
        events(PrefixEvent::Started {
            dir: dir.to_owned(),
        });
        started = true;
        let child = command.spawn().context(|| {
            text!(
                "core-process-run",
                program = if runner.is_crossover() {
                    "cxbottle"
                } else {
                    "wineboot"
                }
            )
        })?;
        crate::process::quiet_core_dumps(&child);
        let status = wait_for_child(child, token, || Ok(()))?;
        if token.is_canceled() {
            return Err(Error::Canceled(Work::PrefixCreation));
        }
        // Success is cxbottle's exit status. Its template writes the
        // settings checked here, and already ignores menus.
        if runner.is_crossover() {
            if !status.success() {
                return Err(Error::CrossOver(crate::crossover::text::bottle_failed(
                    last_line(error_log).as_deref(),
                    error_log,
                )));
            }
            crate::crossover::bottle::check_runs(runner.name(), dir)?;
            return crate::crossover::bottle::check_menus(dir);
        }

        // A missing or failed prefix would make another wine command create a
        // fresh one, so only write the override once wineboot has initialized it.
        // Its own error is folded into the check below since wine is still
        // running either way and must be allowed to shut down. umu makes the
        // prefix and then fails to run the empty program, so its exit code says
        // nothing and the prefix itself is checked instead.
        let initialized = match runner.family() {
            Family::Proton => true,
            Family::Wine => status.success(),
            Family::CrossOver => unreachable!("a bottle returned above"),
        };
        let menu_builder_disabled = if initialized {
            match disable_menu_builder(runner, dir, log, token, output) {
                Ok(()) => true,
                Err(err @ Error::Canceled(_)) => return Err(err),
                Err(_) => false,
            }
        } else {
            false
        };

        // Wine only writes the registry files once wineserver shuts down.
        runner.wait_idle_cancellable(dir, token)?;
        if token.is_canceled() {
            return Err(Error::Canceled(Work::PrefixCreation));
        }

        if menu_builder_disabled && is_prefix(&runner.wine_prefix(dir)) {
            Ok(())
        } else {
            Err(Error::PrefixCreation {
                reason: last_wine_message(error_log),
                log: error_log.to_owned(),
            })
        }
    })();
    if started {
        // Best effort, and before the caller cleans up: wineserver would refill
        // the directory otherwise. A failed bottle is removed whatever ended
        // it, so its server goes too.
        if matches!(result, Err(Error::Canceled(_))) || (result.is_err() && runner.is_crossover()) {
            let _ = runner.stop_server(dir, token);
        }
        events(PrefixEvent::Finished);
    }
    result
}

/// Waits for `child`, which leads its own group. A cancel asks the group to
/// stop and then runs `on_cancel`, which makes a waiter's target stop too.
pub(crate) fn wait_for_child(
    mut child: Child,
    token: &Token,
    mut on_cancel: impl FnMut() -> Result<()>,
) -> Result<ExitStatus> {
    let mut escalation = Escalation::new(CANCEL_GRACE, None);
    let mut canceled = false;
    let stopped =
        crate::process::stop_group(&child, Signal::TERM, &mut escalation, token, None, |step| {
            if step.is_none() || std::mem::replace(&mut canceled, true) {
                return Ok(());
            }
            on_cancel()
        })
        .context(|| text!("core-prefix-stop"));
    // The third value: the stop gave up, so it already killed the group
    // until none was left or its bound ran out.
    let failed = match stopped {
        Ok(Ok(ended)) => Ok(ended),
        Ok(Err((err, ended))) => Err((err, ended == Ended::Stopped, true)),
        Err(err) => Err((err, false, false)),
    };
    let ended = match failed {
        Ok(ended) => ended,
        Err((err, settled, gave_up)) => {
            let reaped = if gave_up {
                crate::process::kill_once_and_reap(&mut child)
            } else {
                crate::process::kill_and_reap(&mut child)
            };
            return Err(crate::process::failed_stop(
                err,
                settled && reaped,
                |error| text!("core-prefix-unconfirmed-after", error),
            ));
        }
    };
    let group = child.id();
    let status = child
        .wait()
        .context(|| text!("core-process-wait", program = "wineboot"))?;
    match ended {
        Ended::Exited => Ok(status),
        Ended::Stopped => Err(Error::Canceled(Work::PrefixCreation)),
        // Without `/proc`, wait for the group number itself to go, which needs
        // none, as this always did.
        Ended::Unconfirmed => loop {
            match crate::process::group_exists(group) {
                Some(false) => return Err(Error::Canceled(Work::PrefixCreation)),
                Some(true) => token.wait_timeout(CHILD_POLL),
                None => {
                    return Err(Error::Unsettled(
                        text!("core-prefix-canceled-unknown").into(),
                    ));
                }
            }
        },
    }
}

/// Writes `HKCU\Software\Wine\DllOverrides\winemenubuilder.exe=""`, so wine
/// run outside wineo doesn't build menu entries in this prefix either.
/// Shared by a freshly created prefix and one `new` adopts as is.
pub fn disable_menu_builder(
    runner: &Runner,
    dir: &Path,
    log: &Path,
    token: &Token,
    output: Output<'_>,
) -> Result<()> {
    // A bottle has no override to write: its own MenuMode and AssocMode
    // keep CrossOver from making menus, so they are checked instead.
    if runner.is_crossover() {
        return crate::crossover::bottle::check_menus(dir);
    }
    if let Output::Inherit = output {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .context(|| text!("core-files-open", path = log))?;
    }
    let mut command = runner.command(dir, &[])?;
    command.args([
        "reg",
        "add",
        r"HKCU\Software\Wine\DllOverrides",
        "/v",
        "winemenubuilder.exe",
        "/t",
        "REG_SZ",
        "/d",
        "",
        "/f",
    ]);
    command.stdin(Stdio::null()).process_group(0);
    if let Output::Log(path) = output {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context(|| text!("core-files-create", path = parent))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .context(|| text!("core-files-open", path))?;
        let stderr = file
            .try_clone()
            .context(|| text!("core-files-open", path))?;
        command.stdout(file).stderr(stderr);
    }
    let child = command
        .spawn()
        .context(|| text!("core-process-run", program = "wine reg add"))?;
    crate::process::quiet_core_dumps(&child);
    let status = wait_for_child(child, token, || runner.kill(dir, None).map(|_| ()))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::MenuBuilderOverride {
            log: log.to_owned(),
        })
    }
}

/// The last line with anything on it, for a tool like cxbottle that has no
/// marker on its fatal message.
fn last_line(log: &Path) -> Option<String> {
    let text = fs::read_to_string(log).ok()?;
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// Fatal loader errors are the lines wine prefixes with `wine: `, as opposed to
/// the thread-tagged fixme and err noise.
fn last_wine_message(log: &Path) -> Option<String> {
    let text = fs::read_to_string(log).ok()?;
    text.lines()
        .rev()
        .find_map(|line| line.strip_prefix("wine: "))
        .map(|message| message.trim().trim_end_matches('.').to_owned())
}

#[cfg(test)]
mod tests;
