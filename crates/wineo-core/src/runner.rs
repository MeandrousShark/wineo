use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{Pid, Signal, kill_process_group};
use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result, Work};
use crate::external_runners::Source;
use crate::process::{GroupOwnership, Identity, TrackedChild};
use crate::text::{Text, text};

/// umu-launcher, which runs Proton the way Steam does.
const UMU: &str = "umu-run";
/// How often a wait first checks whether a Proton process group is gone.
const GROUP_POLL: Duration = Duration::from_millis(100);
/// Where the supervised wait settles when a group outlives its launcher, since
/// a whole game session can pass that way. Bounded and cleanup waits keep
/// `GROUP_POLL`, because a deadline can fall between two slow checks.
const GROUP_POLL_MAX: Duration = Duration::from_secs(1);
/// How long a killed group that lost its leader first gets to finish exiting.
/// Long enough for killed members to become zombies, and too short to wait
/// out anything still running, which stays unconfirmed.
const LEADERLESS_GRACE: Duration = Duration::from_millis(200);
/// How long a group wait keeps going through reads that say nothing, since
/// one can fail for a moment, like a macOS process table that grew while it
/// was read. Giving up at once would end a stop before its kill.
const UNREADABLE_GRACE: Duration = Duration::from_secs(1);

/// How long a group wait gives a group that lost its leader, and reads that
/// say nothing, before calling the group unconfirmed, and when it gives up
/// whatever it is waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Graces {
    pub leaderless: Duration,
    pub unreadable: Duration,
    /// None for a wait its caller bounds, or that has none.
    pub until: Option<Instant>,
}

impl Graces {
    /// For waits with an owner still around to stop the run in order.
    pub const LIVE: Self = Self {
        leaderless: LEADERLESS_GRACE,
        unreadable: UNREADABLE_GRACE,
        until: None,
    };

    /// For cleaning up after a lost run, which waits out its whole `bound`.
    /// Its group has no live leader by the time its kill lands, so a member
    /// still exiting reads as leaderless, and on a loaded Mac one can take
    /// longer than `LEADERLESS_GRACE` to go. Nothing is signaled while it
    /// waits, so waiting longer only delays the answer. The wait ends when
    /// `bound` from now runs out, as its caller's does, so a wait run on a
    /// thread of its own doesn't go on polling after the cleanup returned.
    pub fn lost(bound: Duration) -> Self {
        Self {
            leaderless: bound,
            unreadable: bound,
            until: Instant::now().checked_add(bound),
        }
    }
}
/// How long `wait_idle_noting` waits quietly. A prefix with nothing running
/// answers well within this.
const IDLE_NOTE_AFTER: Duration = Duration::from_millis(250);

/// How long `stop_server` waits for a killed wineserver to be gone.
const SERVER_STOP_WAIT: Duration = Duration::from_secs(10);

/// What ending a lost run found to kill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Killed {
    /// Whatever the run left behind has been killed.
    Done,
    /// The run's process group was already gone.
    Gone,
    /// The run recorded no process group, so there is nothing to signal.
    Untracked,
}

/// The wine build an environment runs with.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Runner {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selection: Option<String>,
    kind: Kind,
    // Resolution context is not part of persisted runner identity.
    #[serde(skip)]
    directory: Option<PathBuf>,
    #[serde(skip)]
    source: Source,
}

impl PartialEq for Runner {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.selection == other.selection && self.kind == other.kind
    }
}

impl Eq for Runner {}

/// Proton is driven entirely through umu, so it shares no executables with a
/// plain wine build rather than being another way to reach the same ones.
/// CrossOver is reached through its own wrapper, which takes a bottle rather
/// than `WINEPREFIX`; `wineserver` is its arm64 server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Wine {
        wine: PathBuf,
        wineserver: PathBuf,
    },
    Proton {
        root: PathBuf,
    },
    CrossOver {
        app: PathBuf,
        wine: PathBuf,
        wineserver: PathBuf,
    },
}

/// Which kind of runner a `Runner` is, for callers that act differently on
/// each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Wine,
    Proton,
    CrossOver,
}

impl Runner {
    pub(crate) fn with_directory(mut self, directory: &Path) -> Self {
        self.directory = Some(directory.to_owned());
        self
    }

    pub(crate) fn directory(&self) -> Option<&Path> {
        self.directory.as_deref().or_else(|| match &self.kind {
            Kind::Proton { root } => Some(root.as_path()),
            Kind::Wine { wine, .. } => wine.parent(),
            Kind::CrossOver { app, .. } => Some(app.as_path()),
        })
    }

    /// Which launcher's folder the build was found in.
    pub fn source(&self) -> Source {
        self.source
    }

    /// Who to name as the build's owner in a list or review. That's `source`,
    /// except that a build in a runners root inside a launcher's folder is
    /// really that launcher's. Launching and `source` don't change.
    pub fn owner(&self, paths: &crate::paths::Paths) -> Source {
        if self.source != Source::Wineo {
            return self.source;
        }
        self.directory()
            .and_then(Path::parent)
            .and_then(|root| crate::external_runners::root_owner(paths, root))
            .unwrap_or(Source::Wineo)
    }

    pub(crate) fn with_source(mut self, source: Source) -> Self {
        self.source = source;
        self
    }

    pub fn selection(&self) -> &str {
        self.selection.as_deref().unwrap_or(&self.name)
    }

    pub(crate) fn with_selection(mut self, selection: &str) -> Self {
        self.selection = Some(selection.to_owned());
        self
    }

    /// The reserved name meaning whatever wine is on `PATH`.
    pub const SYSTEM: &'static str = "wine";

    /// The system wine, found on `PATH`.
    pub fn system() -> Result<Self> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        Ok(Self {
            name: Self::SYSTEM.to_owned(),
            selection: None,
            directory: None,
            source: Source::Wineo,
            kind: Kind::Wine {
                wine: find_in_path(&path, "wine").ok_or(Error::ProgramNotFound("wine"))?,
                wineserver: find_in_path(&path, "wineserver")
                    .ok_or(Error::ProgramNotFound("wineserver"))?,
            },
        })
    }

    /// An installed wine build, with its executables already located.
    pub(crate) fn wine_build(name: String, wine: PathBuf, wineserver: PathBuf) -> Self {
        Self {
            name,
            selection: None,
            directory: None,
            source: Source::Wineo,
            kind: Kind::Wine { wine, wineserver },
        }
    }

    /// An installed Proton build. Only its root matters, since umu takes that
    /// as `PROTONPATH` and runs everything itself.
    pub(crate) fn proton(name: String, root: PathBuf) -> Self {
        Self {
            name,
            selection: None,
            directory: None,
            source: Source::Wineo,
            kind: Kind::Proton { root },
        }
    }

    /// A CrossOver app, by the runner name that found it. The caller has
    /// checked the app's layout.
    pub(crate) fn crossover(name: String, app: PathBuf) -> Self {
        let bin = app.join("Contents/SharedSupport/CrossOver/bin");
        Self {
            name,
            selection: None,
            directory: None,
            source: Source::Wineo,
            kind: Kind::CrossOver {
                wine: bin.join("wine"),
                wineserver: bin.join("wineserver-arm64"),
                app,
            },
        }
    }

    /// A runner whose `wine` and `wineserver` both resolve to `true` on PATH,
    /// so tests can run real commands without wine installed.
    #[cfg(test)]
    pub(crate) fn fake(name: &str) -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let true_bin = find_in_path(&path, "true").expect("`true` must be on PATH");
        Self::wine_build(name.to_owned(), true_bin.clone(), true_bin)
    }

    /// A CrossOver runner whose app isn't there, for tests that only need its
    /// kind or its command line.
    #[cfg(test)]
    pub(crate) fn fake_crossover(name: &str) -> Self {
        Self::crossover(
            name.to_owned(),
            PathBuf::from("/Applications/CrossOver.app"),
        )
    }

    /// A Proton runner pointing nowhere, for tests that only need its kind.
    #[cfg(test)]
    pub(crate) fn fake_proton(name: &str) -> Self {
        Self::proton(name.to_owned(), PathBuf::from("/nonexistent"))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Wine { .. } => "wine",
            Kind::Proton { .. } => "proton",
            Kind::CrossOver { .. } => "crossover",
        }
    }

    pub fn family(&self) -> Family {
        match self.kind {
            Kind::Wine { .. } => Family::Wine,
            Kind::Proton { .. } => Family::Proton,
            Kind::CrossOver { .. } => Family::CrossOver,
        }
    }

    pub fn is_proton(&self) -> bool {
        matches!(self.kind, Kind::Proton { .. })
    }

    /// The CrossOver app folder. None for any other kind.
    pub fn app(&self) -> Option<&Path> {
        match &self.kind {
            Kind::CrossOver { app, .. } => Some(app),
            Kind::Wine { .. } | Kind::Proton { .. } => None,
        }
    }

    pub fn is_crossover(&self) -> bool {
        matches!(self.kind, Kind::CrossOver { .. })
    }

    /// Refuses work CrossOver can't do, which only exists on macOS, with the
    /// platform's one message.
    pub(crate) fn not_on_crossover(&self) -> Result<()> {
        if self.is_crossover() {
            return Err(Error::Unavailable);
        }
        Ok(())
    }

    /// What wineo actually spawns, for naming it in an error.
    pub fn launcher(&self) -> &'static str {
        match self.kind {
            Kind::Wine { .. } | Kind::CrossOver { .. } => "wine",
            Kind::Proton { .. } => UMU,
        }
    }

    /// Whether other processes are expected to outlive the launched program,
    /// so a run records when the program exited. Wine keeps a prefix alive
    /// after a launcher hands off. umu usually waits for its game, so for
    /// Proton that is decided at umu's exit by whether anything is still live
    /// in its process group (`Host::outlived_by`).
    pub fn outlives_program(&self) -> bool {
        match self.family() {
            // CrossOver's wrapper returns when a launcher hands off, as Wine's does.
            Family::Wine | Family::CrossOver => true,
            Family::Proton => false,
        }
    }

    /// The resolved executables, for handing to a program that runs wine
    /// itself. Absolute, so a different PATH can't select another build.
    /// None for Proton, which has no wine wineo is meant to run directly, and
    /// for CrossOver, whose wrapper takes a bottle rather than `WINEPREFIX`.
    pub fn wine_path(&self) -> Option<&Path> {
        match &self.kind {
            Kind::Wine { wine, .. } => Some(wine),
            Kind::Proton { .. } | Kind::CrossOver { .. } => None,
        }
    }

    /// CrossOver's arm64 wineserver takes `WINEPREFIX` the way Wine's does.
    pub fn wineserver_path(&self) -> Option<&Path> {
        match &self.kind {
            Kind::Wine { wineserver, .. } | Kind::CrossOver { wineserver, .. } => Some(wineserver),
            Kind::Proton { .. } => None,
        }
    }

    /// The wine prefix inside a configured prefix directory. Proton is given
    /// the compatdata directory and keeps its prefix in `pfx/` under it.
    pub fn wine_prefix(&self, prefix: &Path) -> PathBuf {
        match self.kind {
            // A CrossOver environment's prefix is the bottle itself.
            Kind::Wine { .. } | Kind::CrossOver { .. } => prefix.to_owned(),
            Kind::Proton { .. } => prefix.join("pfx"),
        }
    }

    /// Whether this build has Wine's Wayland driver. Proton also has to know
    /// the variable that turns it on, which older builds ignore.
    pub fn supports_wayland(&self) -> bool {
        match &self.kind {
            Kind::Wine { wine, .. } => {
                let Some(root) = wine.parent().and_then(Path::parent) else {
                    return false;
                };
                ["lib", "lib64"].iter().any(|lib| {
                    root.join(lib)
                        .join("wine/x86_64-unix/winewayland.so")
                        .is_file()
                })
            }
            Kind::Proton { root } => std::fs::read(root.join("proton"))
                .is_ok_and(|script| contains(&script, b"PROTON_ENABLE_WAYLAND")),
            Kind::CrossOver { .. } => false,
        }
    }

    /// A command that runs a Windows program in `prefix`, through wine or
    /// through umu. The caller appends the program and its arguments. Also
    /// blocks wine's own menu builder, unless the inherited environment already
    /// opts back in. `prefix` is the configured directory, not `wine_prefix`:
    /// umu makes `pfx/` underneath it itself. CrossOver's command ends in
    /// the `--` that closes the wrapper's options, so the program has to be a
    /// Windows path (`crossover::windows_path`) or a built-in name.
    pub fn command(&self, prefix: &Path, wrappers: &[OsString]) -> Result<Command> {
        self.command_with(prefix, wrappers, |key| std::env::var(key).ok())
    }

    /// `command`, with `inherited` reading wineo's own environment.
    fn command_with(
        &self,
        prefix: &Path,
        wrappers: &[OsString],
        inherited: impl Fn(&str) -> Option<String>,
    ) -> Result<Command> {
        let mut command = match &self.kind {
            Kind::CrossOver { wine, .. } => {
                if !wrappers.is_empty() {
                    // Every wrapper is refused on CrossOver before a launch
                    // gets here.
                    return Err(Error::Unavailable);
                }
                let dll = with_menu_builder_disabled(inherited("WINEDLLOVERRIDES").as_deref());
                let debugmsg = inherited("WINEDEBUG");
                return Ok(crate::crossover::command(
                    wine,
                    prefix,
                    &dll,
                    debugmsg.as_deref(),
                    None,
                ));
            }
            Kind::Wine { wine, .. } => wrapped(wine, wrappers),
            Kind::Proton { root } => {
                let umu = find_umu().ok_or(Error::ProgramNotFound(UMU))?;
                let mut command = wrapped(&umu, wrappers);
                command.env("PROTONPATH", root);
                command
            }
        };
        let overrides = with_menu_builder_disabled(inherited("WINEDLLOVERRIDES").as_deref());
        command
            .env("WINEPREFIX", prefix)
            .env("WINEDLLOVERRIDES", overrides);
        Ok(command)
    }

    /// CrossOver's wrapper bound to the bottle `prefix`, up to the `--` before
    /// the program (`crossover::command`). None for any other kind.
    pub(crate) fn crossover_command(
        &self,
        prefix: &Path,
        dll: &str,
        debugmsg: Option<&str>,
        workdir: Option<&Path>,
    ) -> Option<Command> {
        match &self.kind {
            Kind::CrossOver { wine, .. } => Some(crate::crossover::command(
                wine, prefix, dll, debugmsg, workdir,
            )),
            Kind::Wine { .. } | Kind::Proton { .. } => None,
        }
    }

    /// A `wineserver` invocation bound to `prefix`. Proton has no wineserver
    /// wineo can reach, so its runs are ended through the process group instead.
    fn wineserver(&self, prefix: &Path) -> Option<Command> {
        match &self.kind {
            Kind::Proton { .. } => None,
            Kind::Wine { wineserver, .. } | Kind::CrossOver { wineserver, .. } => {
                let mut command = Command::new(wineserver);
                command.env("WINEPREFIX", self.wine_prefix(prefix));
                Some(command)
            }
        }
    }

    /// Blocks until every process in the prefix has exited and wineserver has
    /// shut down. Proton has no wineserver to wait on, so this returns at once
    /// without saying anything about the prefix: a Proton game may still be
    /// running in it. Callers rely on the operation locks a live run holds to
    /// keep them out, and a Proton run itself waits on umu's process group.
    pub fn wait_idle(&self, prefix: &Path) -> Result<()> {
        let Some(mut command) = self.wineserver(prefix) else {
            return Ok(());
        };
        let status = on_its_own(command.arg("-w"))
            .status()
            .context(|| text!("core-runners-run", command = "wineserver -w"))?;
        if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
            return Err(Error::Unsettled(
                text!("core-runners-wineserver-signal", signal).into(),
            ));
        }
        Ok(())
    }

    /// Like `wait_idle`, but runs `on_wait` if wine is still up after a moment,
    /// so a caller can say why it paused.
    pub fn wait_idle_noting(&self, prefix: &Path, on_wait: impl FnOnce()) -> Result<()> {
        let Some(mut command) = self.wineserver(prefix) else {
            return Ok(());
        };
        let mut child = quietly(command.arg("-w"))
            .spawn()
            .context(|| text!("core-runners-run", command = "wineserver -w"))?;
        let deadline = Instant::now() + IDLE_NOTE_AFTER;
        while Instant::now() < deadline {
            if child
                .try_wait()
                .context(|| text!("core-runners-wait", command = "wineserver -w"))?
                .is_some()
            {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
        on_wait();
        child
            .wait()
            .context(|| text!("core-runners-wait", command = "wineserver -w"))?;
        Ok(())
    }

    /// Waits for a copy source to become idle. Cancellation stops only the
    /// waiter, leaving applications using the source prefix alone.
    pub fn wait_idle_for_copy(&self, prefix: &Path, token: &crate::cancel::Token) -> Result<()> {
        self.wait_idle_for_copy_noting(prefix, token, || {})
    }

    pub(crate) fn wait_idle_for_copy_noting(
        &self,
        prefix: &Path,
        token: &crate::cancel::Token,
        on_wait: impl FnOnce(),
    ) -> Result<()> {
        if token.is_canceled() {
            return Err(Error::Canceled(Work::SourcePrefix));
        }
        let Some(mut command) = self.wineserver(prefix) else {
            return Ok(());
        };
        let command = quietly(command.arg("-w"));
        command.stdin(Stdio::null()).process_group(0);
        let child = command
            .spawn()
            .context(|| text!("core-runners-run", command = "wineserver -w"))?;
        crate::process::quiet_core_dumps(&child);
        let deadline = Instant::now() + IDLE_NOTE_AFTER;
        // Left unreaped, so a cancel can still signal its group safely.
        while !token.is_canceled()
            && !crate::process::leader_exited(&child)
                .context(|| text!("core-runners-wait", command = "wineserver -w"))?
        {
            if Instant::now() >= deadline {
                on_wait();
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let status =
            crate::prefix::wait_for_child(child, token, || Ok(())).map_err(
                |error| match error {
                    Error::Canceled(_) => Error::Canceled(Work::SourcePrefix),
                    other => other,
                },
            )?;
        if !status.success() {
            return Err(Error::Unsettled(
                text!(
                    "core-runners-wineserver-failed",
                    status = status.to_string()
                )
                .into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn wait_idle_cancellable(
        &self,
        prefix: &Path,
        token: &crate::cancel::Token,
    ) -> Result<()> {
        let Some(mut command) = self.wineserver(prefix) else {
            return Ok(());
        };
        let command = quietly(command.arg("-w"));
        command.stdin(Stdio::null()).process_group(0);
        let child = command
            .spawn()
            .context(|| text!("core-runners-run", command = "wineserver -w"))?;
        crate::process::quiet_core_dumps(&child);
        let status =
            crate::prefix::wait_for_child(child, token, || self.kill(prefix, None).map(|_| ()))?;
        if !status.success() {
            return Err(Error::Unsettled(
                text!(
                    "core-runners-wineserver-failed",
                    status = status.to_string()
                )
                .into(),
            ));
        }
        Ok(())
    }

    /// Requires the recorded process-group identity before it can confirm that
    /// the group is gone.
    pub fn wait_settled_owned(
        &self,
        prefix: &Path,
        identity: Option<&Identity>,
        graces: Graces,
    ) -> Result<()> {
        self.wait_server_gone(prefix)?;
        wait_for_recorded_group_within(identity, graces)
    }

    /// `wineserver -w` for a runner that has one: the part of
    /// [`wait_settled_owned`](Self::wait_settled_owned) before the group's.
    pub(crate) fn wait_server_gone(&self, prefix: &Path) -> Result<()> {
        if let Some(mut command) = self.wineserver(prefix) {
            let status = on_its_own(command.arg("-w"))
                .status()
                .context(|| text!("core-runners-run", command = "wineserver -w"))?;
            if !status.success() {
                return Err(Error::Unsettled(
                    text!(
                        "core-runners-wineserver-failed",
                        status = status.to_string()
                    )
                    .into(),
                ));
            }
        }
        Ok(())
    }

    /// Settlement for the owner that still holds the live operation lock.
    pub fn wait_settled_live(
        &self,
        prefix: &Path,
        identity: Option<&Identity>,
        unbounded: bool,
    ) -> Result<()> {
        if let Some(mut command) = self.wineserver(prefix) {
            let status = on_its_own(command.arg("-w"))
                .status()
                .context(|| text!("core-runners-run", command = "wineserver -w"))?;
            if !status.success() {
                return Err(Error::Unsettled(
                    text!(
                        "core-runners-wineserver-failed",
                        status = status.to_string()
                    )
                    .into(),
                ));
            }
        }
        wait_for_live_group(identity, unbounded)
    }

    /// Asks running programs to close: a Windows logoff for wine, SIGTERM to
    /// umu's process group for Proton, which has no wineserver to talk to.
    pub fn end_session(&self, prefix: &Path, group: Option<u32>) -> Result<()> {
        match self.family() {
            Family::Proton => {
                signal_group(group, Signal::TERM)?;
                return Ok(());
            }
            // CrossOver logs off through its wrapper, as the plan's stop does.
            Family::Wine | Family::CrossOver => {}
        }
        on_its_own(
            self.command(prefix, &[])?
                .args(["wineboot", "--end-session"]),
        )
        .status()
        .context(|| text!("core-runners-run", command = "wineboot --end-session"))?;
        Ok(())
    }

    /// Ends a session while the caller still owns the operation and prefix.
    /// `wineboot --end-session` can outlast that ownership, so it runs in
    /// `tracked`, which lets the caller end it, or stop it from starting, first.
    pub(crate) fn end_session_live(
        &self,
        prefix: &Path,
        identity: Option<&Identity>,
        tracked: &TrackedChild,
    ) -> Result<GroupOwnership> {
        match self.family() {
            Family::Proton => return signal_tracked_group(identity, Signal::TERM, tracked),
            Family::Wine | Family::CrossOver => {}
        }
        let ownership = crate::process::group_ownership(identity);
        if ownership != GroupOwnership::Owned {
            return Ok(ownership);
        }
        tracked
            .run(on_its_own(
                self.command(prefix, &[])?
                    .args(["wineboot", "--end-session"]),
            ))
            .context(|| text!("core-runners-run", command = "wineboot --end-session"))?;
        Ok(GroupOwnership::Owned)
    }

    /// Kills whatever is left without giving programs a chance to clean up.
    pub fn kill(&self, prefix: &Path, group: Option<u32>) -> Result<Killed> {
        let mut command = match (self.family(), self.wineserver(prefix)) {
            (Family::Proton, _) => return signal_group(group, Signal::KILL),
            (Family::Wine | Family::CrossOver, Some(command)) => command,
            (Family::Wine | Family::CrossOver, None) => {
                unreachable!("Wine and CrossOver always have a wineserver")
            }
        };
        on_its_own(command.arg("-k"))
            .status()
            .context(|| text!("core-runners-run", command = "wineserver -k"))?;
        Ok(Killed::Done)
    }

    /// Stops the wineserver of a prefix nothing else uses, and waits a bounded
    /// time for it to exit. Wineserver and its services sit outside the process
    /// group a canceled `wineboot` is signaled through, so they would keep
    /// writing the prefix after the caller cleaned it up. Proton has no
    /// wineserver to reach; wineo signals umu's whole process group instead.
    pub(crate) fn stop_server(&self, prefix: &Path, token: &crate::cancel::Token) -> Result<()> {
        let Some(mut command) = self.wineserver(prefix) else {
            return Ok(());
        };
        quietly(command.arg("-k"))
            .status()
            .context(|| text!("core-runners-run", command = "wineserver -k"))?;
        let Some(mut command) = self.wineserver(prefix) else {
            return Ok(());
        };
        let mut child = quietly(command.arg("-w"))
            .spawn()
            .context(|| text!("core-runners-run", command = "wineserver -w"))?;
        crate::process::quiet_core_dumps(&child);
        let deadline = Instant::now() + SERVER_STOP_WAIT;
        // A second Ctrl+C gives up waiting rather than holding the exit.
        while !token.is_forced() && Instant::now() < deadline {
            if child
                .try_wait()
                .context(|| text!("core-runners-wait", command = "wineserver -w"))?
                .is_some()
            {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
        Ok(())
    }

    /// Kills only work whose recorded leader still proves ownership.
    pub fn kill_owned(&self, prefix: &Path, identity: Option<&Identity>) -> Result<GroupOwnership> {
        let Some(identity) = identity else {
            return Ok(GroupOwnership::Unknown);
        };
        let ownership = identity.ownership();
        if ownership != GroupOwnership::Owned {
            return Ok(ownership);
        }
        match self.family() {
            Family::Proton => {
                return identity
                    .signal_if_owned(Signal::KILL)
                    .context(|| text!("core-runners-signal-tracked"));
            }
            Family::Wine | Family::CrossOver => {}
        }
        self.kill(prefix, Some(identity.group))?;
        Ok(GroupOwnership::Owned)
    }

    /// Kills tracked work while the caller still owns its active operation.
    /// `wineserver -k` can hang, so it runs in `tracked`, which lets the caller
    /// end it, or stop it from starting, before giving up that ownership.
    pub(crate) fn kill_live(
        &self,
        prefix: &Path,
        identity: Option<&Identity>,
        tracked: &TrackedChild,
    ) -> Result<GroupOwnership> {
        match self.family() {
            Family::Proton => return signal_tracked_group(identity, Signal::KILL, tracked),
            Family::Wine | Family::CrossOver => {}
        }
        let Some(identity) = identity else {
            return Ok(GroupOwnership::Unknown);
        };
        let ownership = identity.ownership();
        if ownership != GroupOwnership::Owned {
            return Ok(ownership);
        }
        if let Some(mut command) = self.wineserver(prefix) {
            tracked
                .run(on_its_own(command.arg("-k")))
                .context(|| text!("core-runners-run", command = "wineserver -k"))?;
        }
        Ok(GroupOwnership::Owned)
    }

    /// The version this runner reports: what wine prints, or what Proton
    /// records in its own `version` file.
    pub fn version(&self) -> Option<String> {
        match &self.kind {
            Kind::Wine { wine, .. } => {
                let output = Command::new(wine)
                    .arg("--version")
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .ok()?;
                let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                (output.status.success() && !version.is_empty()).then_some(version)
            }
            // Proton writes a build timestamp and a name, like `1717451631 GE-Proton9-4`.
            Kind::Proton { root } => {
                let text = std::fs::read_to_string(root.join("version")).ok()?;
                let version = text.split_whitespace().next_back()?.to_owned();
                (!version.is_empty()).then_some(version)
            }
            Kind::CrossOver { app, .. } => crate::crossover::version(app),
        }
    }
}

/// Signals a whole process group, so umu's container and everything under it
/// go together. A run recorded before wineo kept the group has none.
fn signal_group(group: Option<u32>, signal: Signal) -> Result<Killed> {
    let Some(pid) = group
        .and_then(|group| i32::try_from(group).ok())
        .and_then(Pid::from_raw)
    else {
        return Ok(Killed::Untracked);
    };
    match kill_process_group(pid, signal) {
        Ok(()) => Ok(Killed::Done),
        Err(Errno::SRCH) => Ok(Killed::Gone),
        // macOS refuses a group left with only zombies, which have nothing
        // left to kill.
        Err(Errno::PERM) if crate::os::refused_for_zombies(pid.as_raw_nonzero().get() as u32) => {
            Ok(Killed::Gone)
        }
        Err(err) => Err(io::Error::from(err))
            .context(|| text!("core-runners-signal-group", group = format!("{pid:?}"))),
    }
}

/// Signals a group a live owner established, the way a Proton run, or a
/// native one, is asked to close or killed.
pub(crate) fn signal_live_group(
    identity: Option<&Identity>,
    signal: Signal,
) -> Result<GroupOwnership> {
    let Some(identity) = identity else {
        return Ok(GroupOwnership::Unknown);
    };
    identity
        .signal_if_live(signal)
        .context(|| text!("core-runners-signal-tracked"))
}

/// Signals a group a live owner established, unless `tracked` has closed.
pub(crate) fn signal_tracked_group(
    identity: Option<&Identity>,
    signal: Signal,
    tracked: &TrackedChild,
) -> Result<GroupOwnership> {
    tracked
        .unless_closed(|| signal_live_group(identity, signal))
        .unwrap_or(Ok(GroupOwnership::Gone))
}

/// Waits for a recorded group to be gone, for cleaning up after a run whose
/// owner died. Only an identified group can be confirmed.
pub fn wait_for_recorded_group(identity: Option<&Identity>) -> Result<()> {
    wait_for_recorded_group_within(identity, Graces::LIVE)
}

/// [`wait_for_recorded_group`], giving up on the group after `graces`.
pub fn wait_for_recorded_group_within(identity: Option<&Identity>, graces: Graces) -> Result<()> {
    let Some(identity) = identity else {
        return Err(Error::Unsettled(
            text!("core-runners-group-no-identity").into(),
        ));
    };
    // Callers bound this with a timeout, so it keeps a steady cadence.
    wait_for_owned_group(identity, GROUP_POLL, graces)
}

pub(crate) fn wait_for_live_group(identity: Option<&Identity>, unbounded: bool) -> Result<()> {
    let Some(identity) = identity else {
        return Err(Error::Unsettled(
            text!("core-runners-group-no-identity").into(),
        ));
    };
    wait_for_owned_group(identity, live_poll_cap(unbounded), Graces::LIVE)
}

/// Back off only in a wait with no deadline, where the run can last a whole
/// game session. A wait bounded by a timeout, `give_up`, or `recv_timeout`
/// keeps the fixed cadence, since its deadline can fall between two slow checks.
fn live_poll_cap(unbounded: bool) -> Duration {
    if unbounded {
        GROUP_POLL_MAX
    } else {
        GROUP_POLL
    }
}

/// The next wait after `poll`, doubling up to `max`. A `max` of `GROUP_POLL`
/// keeps the cadence fixed.
fn backed_off(poll: Duration, max: Duration) -> Duration {
    (poll * 2).min(max)
}

/// Polls until an owned group has nothing live left. A killed group can lose
/// its leader a moment before the rest, which leaves ownership unknown, so it
/// gets the leaderless grace from then to finish exiting.
fn wait_for_owned_group(identity: &Identity, max_poll: Duration, graces: Graces) -> Result<()> {
    wait_for_owned_group_graced(
        identity.group,
        max_poll,
        graces,
        || identity.ownership(),
        crate::process::group_has_live_members,
        crate::process::leaderless_group_settled,
    )
}

/// `wait_for_owned_group` with its reads given: the group's ownership,
/// whether it has live members, and whether a leaderless one has settled.
#[cfg(test)]
fn wait_for_owned_group_by(
    group: u32,
    max_poll: Duration,
    ownership: impl Fn() -> GroupOwnership,
    live: impl Fn(u32) -> Option<bool>,
    settled: impl Fn(u32) -> Option<bool>,
) -> Result<()> {
    wait_for_owned_group_graced(group, max_poll, Graces::LIVE, ownership, live, settled)
}

/// `wait_for_owned_group_by` at the steady cadence a bounded wait keeps,
/// giving up after `graces`.
pub(crate) fn wait_for_owned_group_within(
    group: u32,
    graces: Graces,
    ownership: impl Fn() -> GroupOwnership,
    live: impl Fn(u32) -> Option<bool>,
    settled: impl Fn(u32) -> Option<bool>,
) -> Result<()> {
    wait_for_owned_group_graced(group, GROUP_POLL, graces, ownership, live, settled)
}

/// `wait_for_owned_group_by`, giving up after `graces`.
fn wait_for_owned_group_graced(
    group: u32,
    max_poll: Duration,
    graces: Graces,
    ownership: impl Fn() -> GroupOwnership,
    live: impl Fn(u32) -> Option<bool>,
    settled: impl Fn(u32) -> Option<bool>,
) -> Result<()> {
    // Counted from the read that finds the leader gone, since a wait can
    // start long before its kill lands, and started over if the leader
    // reads as present again.
    let mut leaderless_deadline = None;
    let mut unreadable_since = None;
    let mut last = None;
    let mut poll = GROUP_POLL;
    loop {
        if graces.until.is_some_and(|until| Instant::now() >= until) {
            return Err(Error::Unsettled(
                text!("core-runners-group-unconfirmed-late").into(),
            ));
        }
        let ownership = ownership();
        // Reads that said nothing about one state don't count against the
        // other.
        if last.is_some_and(|last| last != ownership) {
            unreadable_since = None;
        }
        last = Some(ownership);
        match ownership {
            GroupOwnership::Gone => return Ok(()),
            GroupOwnership::Owned => {
                leaderless_deadline = None;
                let read_at = Instant::now();
                match live(group) {
                    Some(false) => return Ok(()),
                    Some(true) => {
                        unreadable_since = None;
                        pause(poll, graces.until);
                        poll = backed_off(poll, max_poll);
                    }
                    None => unreadable(&mut unreadable_since, read_at, graces, || {
                        text!("core-runners-group-uninspected")
                    })?,
                }
            }
            GroupOwnership::Unknown => {
                // Only a read begun before the deadline can be followed by
                // another, so a slow one that runs past it gets one more, and
                // the first is always in time.
                let read_at = Instant::now();
                let deadline = *leaderless_deadline.get_or_insert(read_at + graces.leaderless);
                match settled(group) {
                    Some(true) => return Ok(()),
                    Some(false) if read_at < deadline => {
                        unreadable_since = None;
                        pause(GROUP_POLL, graces.until);
                    }
                    Some(false) => {
                        return Err(Error::Unsettled(
                            text!("core-runners-group-unconfirmed").into(),
                        ));
                    }
                    None => unreadable(&mut unreadable_since, read_at, graces, || {
                        text!("core-runners-group-unconfirmed")
                    })?,
                }
            }
        }
    }
}

/// Waits a moment after a read begun at `read_at` that said nothing, or
/// fails with `message` once reads begun since `since` for the unreadable
/// grace have said nothing, so a slow read is judged by when it began.
fn unreadable(
    since: &mut Option<Instant>,
    read_at: Instant,
    graces: Graces,
    message: impl FnOnce() -> Text,
) -> Result<()> {
    if read_at.saturating_duration_since(*since.get_or_insert(read_at)) >= graces.unreadable {
        return Err(Error::Unsettled(message().into()));
    }
    pause(GROUP_POLL, graces.until);
    Ok(())
}

/// Sleeps for `wait`, cut short at `until`.
fn pause(wait: Duration, until: Option<Instant>) {
    let left = until.map_or(wait, |until| {
        wait.min(until.saturating_duration_since(Instant::now()))
    });
    std::thread::sleep(left);
}

/// `program`, or `wrappers... program` when something like gamemoderun
/// wraps it. `wrappers` is a whole command line, flags included.
pub(crate) fn wrapped(program: &Path, wrappers: &[OsString]) -> Command {
    match wrappers.split_first() {
        Some((first, rest)) => {
            let mut command = Command::new(first);
            command.args(rest).arg(program);
            command
        }
        None => Command::new(program),
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// Adds `winemenubuilder.exe=d` to a `WINEDLLOVERRIDES` value, unless it
/// already mentions winemenubuilder, so a user's own override always wins.
pub fn with_menu_builder_disabled(current: Option<&str>) -> String {
    const DISABLED: &str = "winemenubuilder.exe=d";
    match current {
        None | Some("") => DISABLED.to_owned(),
        Some(current) if mentions_menu_builder(current) => current.to_owned(),
        Some(current) => format!("{current};{DISABLED}"),
    }
}

/// Wine's `WINEDLLOVERRIDES` syntax is `name1,name2=order;name3=order2`.
fn mentions_menu_builder(overrides: &str) -> bool {
    overrides.split(';').any(|entry| {
        let names = entry.split_once('=').map_or(entry, |(names, _)| names);
        names.split(',').any(|name| {
            let name = name.trim();
            name.eq_ignore_ascii_case("winemenubuilder")
                || name.eq_ignore_ascii_case("winemenubuilder.exe")
        })
    })
}

fn quietly(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// `quietly`, in a process group of its own. A terminal's Ctrl+C reaches
/// wineo's whole group, and a run's waiter or the stop it asks for must
/// outlive that, since wineo handles it by stopping the run in order.
fn on_its_own(command: &mut Command) -> &mut Command {
    quietly(command).process_group(0)
}

/// The test-only switch that lets Linux runners (Wine, Proton, umu) run on
/// macOS. Unpromised, like every `WINEO_TEST_*` variable.
#[cfg(debug_assertions)]
const LINUX_RUNNERS_SWITCH: &str = "WINEO_TEST_LINUX_RUNNERS";

/// Whether a Linux runner may run here: always on Linux, and on macOS only
/// with `WINEO_TEST_LINUX_RUNNERS=1`. Nothing refuses on it yet. The macOS
/// refusals (plan 0078 step 9) gate on this, so the suite of fake Wine and
/// umu runners keeps covering the Darwin process layer, while their own
/// tests leave it unset.
pub fn linux_runners_allowed() -> bool {
    // Read only in debug builds, like the other test overrides.
    #[cfg(debug_assertions)]
    let switch = std::env::var_os(LINUX_RUNNERS_SWITCH);
    #[cfg(not(debug_assertions))]
    let switch: Option<std::ffi::OsString> = None;
    linux_runners_allowed_by(switch.as_deref())
}

fn linux_runners_allowed_by(switch: Option<&OsStr>) -> bool {
    cfg!(target_os = "linux") || switch == Some(OsStr::new("1"))
}

/// Looks `program` up on the current PATH.
pub fn find_on_path(program: &str) -> Option<PathBuf> {
    find_in_path(&std::env::var_os("PATH").unwrap_or_default(), program)
}

pub(crate) fn find_in_path(path_var: &OsStr, program: &str) -> Option<PathBuf> {
    find_in_path_as_found(path_var, program).and_then(|found| std::fs::canonicalize(found).ok())
}

/// The first executable `program` on `path_var`, without following
/// symlinks: a wrapper like Gentoo's python-exec picks what to run by the
/// name it was started as, so it has to be started by that name.
pub(crate) fn find_in_path_as_found(path_var: &OsStr, program: &str) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

pub(crate) fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// Where umu-run is, by the name it was found under. Gentoo's is a symlink
/// to a wrapper that refuses to run under any other name.
fn find_umu() -> Option<PathBuf> {
    find_in_path_as_found(&std::env::var_os("PATH").unwrap_or_default(), UMU)
}

#[cfg(test)]
mod tests {
    use crate::test_script::write_script;
    use std::ffi::OsString;
    use std::fs;

    use super::*;

    /// A CrossOver command is the wrapper on the bottle with the menu builder
    /// off, and a launch wrapper in front of it is refused until runs arrive.
    #[test]
    fn a_crossover_command_runs_the_wrapper_and_refuses_launch_wrappers() {
        let runner = Runner::fake_crossover("crossover");
        let command = runner
            .command_with(Path::new("/bottles/game"), &[], |_| None)
            .unwrap();
        assert_eq!(
            command.get_program(),
            "/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine"
        );
        let args = |command: &Command| -> Vec<String> {
            command
                .get_args()
                .map(|arg| arg.to_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(
            args(&command),
            [
                "--bottle",
                "/bottles/game",
                "--no-gui",
                "--no-convert",
                "--dll",
                "winemenubuilder.exe=d",
                "--"
            ]
        );
        // What wineo inherited becomes the flags, and a menu builder
        // override of its own is kept.
        let inherited = runner
            .command_with(Path::new("/bottles/game"), &[], |key| match key {
                "WINEDLLOVERRIDES" => Some("winemenubuilder.exe=n".to_owned()),
                "WINEDEBUG" => Some("-all".to_owned()),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            args(&inherited)[4..],
            ["--dll", "winemenubuilder.exe=n", "--debugmsg", "-all", "--"]
        );
        let prefix = command
            .get_envs()
            .find(|(key, _)| *key == "WINEPREFIX")
            .map(|(_, value)| value);
        assert_eq!(prefix, Some(None), "the wrapper sets the bottle itself");

        let err = runner
            .command(Path::new("/bottles/game"), &[OsString::from("gamemoderun")])
            .unwrap_err();
        assert_eq!(err.to_string(), "Not available on macOS.");
    }

    #[test]
    fn linux_runners_run_on_linux_and_on_macos_only_with_the_switch() {
        let linux = cfg!(target_os = "linux");
        assert_eq!(linux_runners_allowed_by(None), linux);
        assert_eq!(linux_runners_allowed_by(Some(OsStr::new("0"))), linux);
        assert_eq!(linux_runners_allowed_by(Some(OsStr::new(""))), linux);
        assert!(linux_runners_allowed_by(Some(OsStr::new("1"))));
    }

    /// macOS refuses a signal to a group of only zombies with `EPERM`, which
    /// the group's end has nothing left to kill. Linux delivers it.
    #[test]
    fn a_group_of_only_zombies_is_signalled_without_an_error() {
        let child = crate::test_script::KillOnDrop::group(
            std::process::Command::new("sh")
                .args(["-c", "exit 0"])
                .process_group(0)
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while !crate::process::leader_exited(child.child()).unwrap() {
            assert!(Instant::now() < deadline, "the leader never exited");
            std::thread::sleep(Duration::from_millis(10));
        }
        let expected = if cfg!(target_os = "macos") {
            Killed::Gone
        } else {
            Killed::Done
        };
        for signal in [Signal::TERM, Signal::KILL] {
            assert_eq!(
                signal_group(Some(child.id()), signal).unwrap(),
                expected,
                "{signal:?}"
            );
        }
    }

    /// A read that fails for a moment doesn't end the wait, which would end
    /// a stop before its kill. One that keeps failing still does.
    #[test]
    fn a_group_wait_rides_out_reads_that_fail_for_a_moment() {
        let reads = std::cell::Cell::new(0);
        let flaky = |_| {
            reads.set(reads.get() + 1);
            (reads.get() > 3).then_some(false)
        };
        let owned = || GroupOwnership::Owned;
        let never = |_| -> Option<bool> { panic!("the group was owned") };
        wait_for_owned_group_by(1, GROUP_POLL, owned, flaky, never).unwrap();
        assert_eq!(reads.get(), 4);

        let leaderless = || GroupOwnership::Unknown;
        reads.set(0);
        let settles = |_| {
            reads.set(reads.get() + 1);
            (reads.get() > 3).then_some(true)
        };
        wait_for_owned_group_by(1, GROUP_POLL, leaderless, never, settles).unwrap();

        let began = Instant::now();
        let broken = wait_for_owned_group_by(1, GROUP_POLL, owned, |_| None, never);
        assert!(matches!(broken, Err(Error::Unsettled(_))), "{broken:?}");
        assert!(began.elapsed() >= UNREADABLE_GRACE);
        // A live read in between starts the grace over. Timed from that read,
        // not from the start, since a slow runner stretches every poll.
        reads.set(0);
        let read_at = std::cell::Cell::new(None);
        let mostly_broken = |_| {
            reads.set(reads.get() + 1);
            if reads.get() == 2 {
                read_at.set(Some(Instant::now()));
                Some(true)
            } else {
                None
            }
        };
        let broken = wait_for_owned_group_by(1, GROUP_POLL, owned, mostly_broken, never);
        assert!(broken.is_err());
        let since_read = read_at.get().expect("the live read happened").elapsed();
        assert!(
            since_read >= UNREADABLE_GRACE,
            "gave up {since_read:?} after it"
        );

        // So does a leaderless read that says the group is still settling.
        reads.set(0);
        let read_at = std::cell::Cell::new(None);
        let began = Instant::now();
        let settling_once = |_| {
            reads.set(reads.get() + 1);
            if reads.get() == 2 {
                read_at.set(Some(Instant::now()));
                Some(false)
            } else {
                None
            }
        };
        let broken = wait_for_owned_group_by(1, GROUP_POLL, leaderless, never, settling_once);
        assert!(broken.is_err());
        let read_at = read_at.get().expect("the settling read happened");
        // A runner too slow to reach that read within the leaderless grace
        // ends the wait at it, by design, and can't show the reset.
        if read_at - began < LEADERLESS_GRACE {
            let since_read = read_at.elapsed();
            assert!(
                since_read >= UNREADABLE_GRACE,
                "gave up {since_read:?} after it"
            );
        }
    }

    /// A wait that starts well before its kill lands still gives the group
    /// the whole leaderless grace, from the first read that found the
    /// leader gone.
    #[test]
    fn the_leaderless_grace_counts_from_the_first_read_without_the_leader() {
        let reads = std::cell::Cell::new(0);
        // Each owned read waits a poll, so the leader goes after more than
        // the whole grace.
        let ownership = || {
            reads.set(reads.get() + 1);
            if reads.get() <= 4 {
                GroupOwnership::Owned
            } else {
                GroupOwnership::Unknown
            }
        };
        let settled_reads = std::cell::Cell::new(0);
        let settles_second = |_| {
            settled_reads.set(settled_reads.get() + 1);
            Some(settled_reads.get() > 1)
        };
        let began = Instant::now();
        let waited =
            wait_for_owned_group_by(1, GROUP_POLL, ownership, |_| Some(true), settles_second);
        assert!(began.elapsed() > LEADERLESS_GRACE);
        waited.unwrap();
        assert_eq!(settled_reads.get(), 2);
    }

    /// A read begun before the deadline that only answers after it doesn't
    /// end the wait: one more read follows, and finds a group that settled
    /// right at the deadline. Timed from the first read, however late a
    /// stalled runner makes it.
    #[test]
    fn a_group_settling_at_the_leaderless_deadline_gets_a_read_after_it() {
        let starts = std::cell::RefCell::new(Vec::<Instant>::new());
        let settled = |_| {
            let start = Instant::now();
            let first = *starts.borrow().first().unwrap_or(&start);
            starts.borrow_mut().push(start);
            let settles_at = first + LEADERLESS_GRACE;
            if start >= settles_at {
                return Some(true);
            }
            // A slow read, still saying what it saw when it began.
            let answered = settles_at + Duration::from_millis(100);
            std::thread::sleep(answered.saturating_duration_since(Instant::now()));
            Some(false)
        };
        let never = |_| -> Option<bool> { panic!("the group was never owned") };
        wait_for_owned_group_by(1, GROUP_POLL, || GroupOwnership::Unknown, never, settled).unwrap();
        let starts = starts.into_inner();
        assert_eq!(starts.len(), 2, "{starts:?}");
        assert!(starts[1] >= starts[0] + LEADERLESS_GRACE);
    }

    /// A slow ownership read doesn't eat into the grace: it counts from the
    /// settlement read that follows.
    #[test]
    fn the_leaderless_grace_starts_at_the_settlement_read() {
        let ownership = || {
            std::thread::sleep(LEADERLESS_GRACE + Duration::from_millis(100));
            GroupOwnership::Unknown
        };
        let reads = std::cell::Cell::new(0);
        let settles_second = |_| {
            reads.set(reads.get() + 1);
            Some(reads.get() > 1)
        };
        let never = |_| -> Option<bool> { panic!("the group was never owned") };
        wait_for_owned_group_by(1, GROUP_POLL, ownership, never, settles_second).unwrap();
        assert_eq!(reads.get(), 2);
    }

    /// The leader reading as present again starts the grace over, so an
    /// earlier read that couldn't find it doesn't use up the grace its
    /// real exit gets.
    #[test]
    fn the_leaderless_grace_starts_over_once_the_leader_reads_present() {
        let reads = std::cell::Cell::new(0);
        // Leaderless once, then owned for longer than the grace, then gone.
        let ownership = || {
            reads.set(reads.get() + 1);
            match reads.get() {
                1 => GroupOwnership::Unknown,
                2..=5 => GroupOwnership::Owned,
                _ => GroupOwnership::Unknown,
            }
        };
        let settled_reads = std::cell::Cell::new(0);
        let settles_third = |_| {
            settled_reads.set(settled_reads.get() + 1);
            Some(settled_reads.get() > 2)
        };
        wait_for_owned_group_by(1, GROUP_POLL, ownership, |_| Some(true), settles_third).unwrap();
        assert_eq!(settled_reads.get(), 3);
    }

    /// Reads that said nothing while the group was owned don't count
    /// against the leaderless one, nor the other way round.
    #[test]
    fn unreadable_time_starts_over_when_ownership_changes() {
        for owned_first in [true, false] {
            let began = Instant::now();
            let switched = move || began.elapsed() >= Duration::from_millis(700);
            let ownership = || match (owned_first, switched()) {
                (true, false) | (false, true) => GroupOwnership::Owned,
                _ => GroupOwnership::Unknown,
            };
            // Nothing readable until well after the first state's reads
            // would have used up the grace.
            let readable = move || began.elapsed() >= Duration::from_millis(1500);
            let live = |_| readable().then_some(false);
            let settled = |_| readable().then_some(true);
            wait_for_owned_group_by(1, GROUP_POLL, ownership, live, settled)
                .unwrap_or_else(|err| panic!("owned first: {owned_first}: {err:?}"));
        }
    }

    /// A read that says nothing is judged by when it began, so one begun
    /// inside the unreadable grace that answers after it gets one more.
    #[test]
    fn a_slow_settlement_read_that_says_nothing_is_judged_by_when_it_began() {
        // The second read, begun a poll after the first, answers only once
        // the grace has passed since the first; the third settles.
        let starts = std::cell::RefCell::new(Vec::<Instant>::new());
        let settled = |_| {
            let mut starts = starts.borrow_mut();
            starts.push(Instant::now());
            match starts.len() {
                1 => None,
                2 => {
                    let answered = starts[0] + UNREADABLE_GRACE + Duration::from_millis(100);
                    drop(starts);
                    std::thread::sleep(answered.saturating_duration_since(Instant::now()));
                    None
                }
                _ => Some(true),
            }
        };
        let never = |_| -> Option<bool> { panic!("the group was never owned") };
        wait_for_owned_group_by(1, GROUP_POLL, || GroupOwnership::Unknown, never, settled).unwrap();
    }

    #[test]
    fn group_polling_backs_off_to_the_cap() {
        let sequence = |max| {
            let mut poll = GROUP_POLL;
            let mut seen = Vec::new();
            for _ in 0..6 {
                seen.push(poll.as_millis());
                poll = backed_off(poll, max);
            }
            seen
        };
        assert_eq!(sequence(GROUP_POLL_MAX), [100, 200, 400, 800, 1000, 1000]);
        // Bounded and cleanup waits pass GROUP_POLL and never slow down.
        assert_eq!(sequence(GROUP_POLL), [100; 6]);
        assert_eq!(live_poll_cap(true), GROUP_POLL_MAX);
        assert_eq!(live_poll_cap(false), GROUP_POLL);
    }

    #[test]
    fn finds_first_executable_on_path() {
        let first = crate::test_script::tempdir();
        let second = crate::test_script::tempdir();
        // Not executable, so it must be skipped.
        fs::write(first.path().join("wine"), "").unwrap();
        let wine = second.path().join("wine");
        write_script(&wine, "");

        let path_var = std::env::join_paths([
            "relative",
            first.path().to_str().unwrap(),
            second.path().to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(find_in_path(&path_var, "wine"), Some(wine));
        assert_eq!(find_in_path(&path_var, "wineserver"), None);
        assert_eq!(find_in_path(&OsString::new(), "wine"), None);
    }

    fn touch(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn canceling_a_copy_idle_wait_does_not_kill_the_source_prefix() {
        let root = crate::test_script::tempdir();
        let server = root.path().join("wineserver");
        let started = root.path().join("started");
        let killed = root.path().join("killed");
        write_script(
            &server,
            format!(
                "#!/bin/sh\nif [ \"$1\" = -k ]; then\n  touch '{}'\nelse\n  touch '{}'\n  exec sleep 30\nfi\n",
                killed.display(),
                started.display()
            ),
        );
        let runner = Runner::wine_build("fake".to_owned(), server.clone(), server);
        let token = crate::cancel::Token::new();
        let cancel = token.clone();
        let thread = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(3);
            while !started.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            cancel.force();
        });
        let result = runner.wait_idle_for_copy(root.path(), &token);
        thread.join().unwrap();
        assert!(matches!(result, Err(Error::Canceled(Work::SourcePrefix))));
        assert!(
            !killed.exists(),
            "copy cancellation must not run wineserver -k"
        );
    }

    #[test]
    fn a_wine_build_supports_wayland_when_it_ships_the_driver() {
        let root = crate::test_script::tempdir();
        let build = |name: &str, lib: Option<&str>| {
            let dir = root.path().join(name);
            touch(&dir.join("bin/wine"), "");
            if let Some(lib) = lib {
                touch(&dir.join(lib).join("wine/x86_64-unix/winewayland.so"), "");
            }
            Runner::wine_build(
                name.to_owned(),
                dir.join("bin/wine"),
                dir.join("bin/wineserver"),
            )
        };
        assert!(build("lib", Some("lib")).supports_wayland());
        assert!(build("lib64", Some("lib64")).supports_wayland());
        assert!(!build("none", None).supports_wayland());
        assert!(!build("elsewhere", Some("share")).supports_wayland());
    }

    #[test]
    fn a_proton_build_supports_wayland_when_its_script_knows_the_variable() {
        let root = crate::test_script::tempdir();
        let build = |name: &str, script: Option<&str>| {
            let dir = root.path().join(name);
            fs::create_dir_all(&dir).unwrap();
            if let Some(script) = script {
                touch(&dir.join("proton"), script);
            }
            Runner::proton(name.to_owned(), dir)
        };
        let script = "#!/usr/bin/env python3\nif 'PROTON_ENABLE_WAYLAND' in env:\n    pass\n";
        assert!(build("GE-Proton11-7", Some(script)).supports_wayland());
        assert!(!build("proton-9.0", Some("#!/usr/bin/env python3\n")).supports_wayland());
        assert!(!build("broken", None).supports_wayland());
    }

    #[test]
    fn wrappers_go_in_front_in_order() {
        let command = wrapped(
            Path::new("/usr/bin/wine"),
            &["/usr/bin/gamescope".into(), "-f".into(), "--".into()],
        );
        assert_eq!(command.get_program(), "/usr/bin/gamescope");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["-f", "--", "/usr/bin/wine"]);
        assert_eq!(
            wrapped(Path::new("/usr/bin/wine"), &[]).get_program(),
            "/usr/bin/wine"
        );
    }

    #[test]
    fn menu_builder_is_disabled_when_overrides_are_unset() {
        assert_eq!(with_menu_builder_disabled(None), "winemenubuilder.exe=d");
        assert_eq!(
            with_menu_builder_disabled(Some("")),
            "winemenubuilder.exe=d"
        );
    }

    #[test]
    fn menu_builder_override_is_appended_to_existing_overrides() {
        assert_eq!(
            with_menu_builder_disabled(Some("foo.dll=n")),
            "foo.dll=n;winemenubuilder.exe=d"
        );
    }

    #[test]
    fn existing_menu_builder_mentions_are_left_alone() {
        for value in [
            "winemenubuilder.exe=n",
            "WineMenuBuilder=b",
            "foo.dll=n;winemenubuilder.exe=n",
            "foo,winemenubuilder.exe=n",
            " winemenubuilder.exe =n",
        ] {
            assert_eq!(with_menu_builder_disabled(Some(value)), value, "{value}");
        }
    }

    #[test]
    fn substring_matches_do_not_count_as_a_mention() {
        assert_eq!(
            with_menu_builder_disabled(Some("winemenubuilderextra.exe=n")),
            "winemenubuilderextra.exe=n;winemenubuilder.exe=d"
        );
        assert_eq!(
            with_menu_builder_disabled(Some("extrawinemenubuilder.exe=n")),
            "extrawinemenubuilder.exe=n;winemenubuilder.exe=d"
        );
    }

    #[test]
    fn a_killed_group_that_loses_its_leader_first_still_settles() {
        use std::os::unix::process::CommandExt;

        let mut leader = Command::new("sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap();
        let group = leader.id();
        let boot = crate::process::boot_id().unwrap();
        let leader_start = crate::process::start_time(group).unwrap();
        let mut member = Command::new("sleep")
            .arg("30")
            .process_group(group as i32)
            .spawn()
            .unwrap();
        leader.kill().unwrap();
        leader.wait().unwrap();
        member.kill().unwrap();

        let settled = wait_for_recorded_group(Some(&Identity {
            group,
            boot_id: boot,
            leader_start,
        }));
        member.wait().unwrap();
        settled.unwrap();
    }
}
