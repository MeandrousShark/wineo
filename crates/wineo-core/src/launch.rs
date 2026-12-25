use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::capabilities::{Capabilities, Feature};
use crate::config::{GamescopeSetting, GlobalConfig, Kind, Target, validate_env_var};
use crate::environment::Environment;
use crate::epic::launch::Secret;
use crate::error::{Error, Result};
use crate::gamescope::Gamescope;
use crate::paths::Paths;
use crate::prefix;
use crate::process::GroupOwnership;
use crate::runner::{self, Family, Runner, with_menu_builder_disabled};
use crate::runners::Runners;
use crate::text::Text;
use crate::winpath;

mod exec;
mod orchestration;
mod stop;
pub use exec::{BottleCancel, ExecEvent, Settled, Settling, cancel_in_bottle, exec, watch_settled};
pub use orchestration::{
    AfterHook, LaunchEvent, PreparedLaunch, StartOutcome, StartedHook, ensure_prefix,
    install_winetricks, precheck, prepare, prepare_target, protect, reconcile, runner,
    runner_locked, start,
};
pub(crate) use stop::{
    LostRunOutcome, busy_with, clean_up_installer, clean_up_lost_run, stop_timeout,
};
pub use stop::{
    StopAction, StopEvent, StopOutcome, force_stop_after, stop, stop_run_with, stop_with,
};

/// The binary gamemode ships, which is not what the setting is called.
pub(crate) const GAMEMODE: &str = "gamemoderun";
const GAMESCOPE: &str = "gamescope";
const MANGOHUD: &str = "mangohud";
/// What gamescope's `--mangoapp` runs, which ships with MangoHud.
const MANGOAPP: &str = "mangoapp";
/// Gamescope hides the session's Wayland display from the game unless asked.
const EXPOSE_WAYLAND: &str = "--expose-wayland";
/// What wineo hands umu itself on a Proton launch, so none of it can be
/// overridden from a config or the command line.
const MANAGED: [&str; 3] = ["PROTONPATH", "GAMEID", "STORE"];
/// Endings that mark a Windows program, which a native environment can't run.
pub(crate) const WINDOWS_EXTENSIONS: [&str; 4] = [".exe", ".msi", ".bat", ".lnk"];

/// Command line overrides for launching a target.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Overrides {
    pub target: Option<String>,
    pub env: BTreeMap<String, String>,
    pub args: Vec<String>,
}

/// How exec interprets Unix program paths and bare Wine names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecResolution {
    /// Terminal input can name files relative to the current directory.
    CurrentDirectory,
    /// Frontend input only accepts absolute or ~/ Unix paths. Bare names
    /// are always looked up by Wine, regardless of files in the current directory.
    ExplicitPaths,
}

impl ExecResolution {
    fn check(self, program: &str) -> Result<()> {
        if self == Self::ExplicitPaths
            && !winpath::is_windows_path(program)
            && is_path(program, false)
            && !Path::new(program).is_absolute()
            && !program.starts_with("~/")
        {
            return Err(Error::RelativeExe(program.to_owned()));
        }
        Ok(())
    }
}

/// What a launch runs on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Host {
    /// A Windows program, through wine or umu, in `prefix`.
    Wine { runner: Runner, prefix: PathBuf },
    /// A Linux program, run directly. Everything it starts shares its process
    /// group, which is how the run is tracked and ended.
    Native { exe: PathBuf },
    Proxied {
        install: crate::steam::Install,
        app_id: String,
        baseline: Option<crate::steam::Baseline>,
        /// What is asked of Steam. Absent in a request written before
        /// installs were handed off, which was always a launch.
        #[serde(default)]
        request: SteamRequest,
    },
}

/// What a request to the Steam client asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SteamRequest {
    #[default]
    Launch,
    /// Opens Steam's install dialog.
    Install,
    /// Opens Steam's uninstall confirmation.
    Uninstall,
}

impl Host {
    pub fn runner(&self) -> Option<&Runner> {
        match self {
            Host::Wine { runner, .. } => Some(runner),
            Host::Native { .. } | Host::Proxied { .. } => None,
        }
    }

    pub fn prefix(&self) -> Option<&Path> {
        match self {
            Host::Wine { prefix, .. } => Some(prefix),
            Host::Native { .. } | Host::Proxied { .. } => None,
        }
    }

    /// What is spawned, for naming it in an error.
    pub fn launcher(&self) -> String {
        match self {
            Host::Wine { runner, .. } => runner.launcher().to_owned(),
            Host::Native { exe } => exe.display().to_string(),
            Host::Proxied { .. } => "steam".to_owned(),
        }
    }

    /// Whether other processes can outlive the launched program. A native
    /// launcher can hand off to the game and exit, like a wine one.
    pub fn outlives_program(&self) -> bool {
        match self {
            Host::Wine { runner, .. } => runner.outlives_program(),
            Host::Native { .. } => true,
            Host::Proxied { .. } => false,
        }
    }

    /// Whether something the program started may still be running once it
    /// has exited, checked at that moment. umu usually waits for its game, so
    /// a Proton run only counts as outlived when something is still live in
    /// umu's process group.
    pub(crate) fn outlived_by(&self, identity: Option<&crate::process::Identity>) -> bool {
        match self {
            Host::Wine { runner, .. } => match runner.family() {
                Family::Proton => identity.is_some_and(|identity| {
                    crate::process::group_has_live_members(identity.group) == Some(true)
                }),
                Family::Wine | Family::CrossOver => runner.outlives_program(),
            },
            _ => self.outlives_program(),
        }
    }

    /// Whether `wait_idle` ends the run with its launcher only because there
    /// is no identity to watch the rest by, which a stop can't count as done.
    pub(crate) fn idles_unwatched(&self, identity: Option<&crate::process::Identity>) -> bool {
        identity.is_none() && matches!(self, Host::Wine { runner, .. } if runner.is_proton())
    }

    /// Waits until the run is over: the prefix is idle, or for a Proton or
    /// native run, its whole process group is gone.
    pub(crate) fn wait_idle(
        &self,
        identity: Option<&crate::process::Identity>,
        unbounded: bool,
    ) -> Result<()> {
        match self {
            // umu's exit doesn't end the run: what it handed off to can still
            // be running in its group. Without a recorded identity there is
            // nothing to watch, so the run ends with umu as it always has.
            // Erroring instead would leave the run marked live for good over
            // a rare failure to read /proc.
            Host::Wine { runner, prefix } => match runner.family() {
                Family::Proton => match identity {
                    Some(_) => runner::wait_for_live_group(identity, unbounded),
                    None => Ok(()),
                },
                // CrossOver's run ends at `wineserver-arm64 -w`, as Wine's
                // does at `wineserver -w`.
                Family::Wine | Family::CrossOver => runner.wait_idle(prefix),
            },
            Host::Native { .. } => runner::wait_for_live_group(identity, unbounded),
            Host::Proxied { .. } => Err(Error::Unsettled(
                Text::plain("Steam runs require a reaper watch").into(),
            )),
        }
    }

    pub(crate) fn wait_settled_live(
        &self,
        identity: Option<&crate::process::Identity>,
        unbounded: bool,
    ) -> Result<()> {
        match self {
            Host::Wine { runner, prefix } => runner.wait_settled_live(prefix, identity, unbounded),
            Host::Native { .. } => runner::wait_for_live_group(identity, unbounded),
            Host::Proxied { .. } => Err(Error::Unsettled(
                Text::plain("Steam runs require a reaper watch").into(),
            )),
        }
    }

    /// Asks programs to close. A native run gets SIGTERM to its group.
    /// Closing `tracked` ends a request still running and calls off one to come.
    pub(crate) fn end_session_live(
        &self,
        identity: Option<&crate::process::Identity>,
        tracked: &crate::process::TrackedChild,
    ) -> Result<GroupOwnership> {
        match self {
            Host::Wine { runner, prefix } => runner.end_session_live(prefix, identity, tracked),
            Host::Proxied { .. } => Err(Error::Unsettled(
                Text::plain("Steam runs require a tree stop").into(),
            )),
            Host::Native { .. } => {
                runner::signal_tracked_group(identity, rustix::process::Signal::TERM, tracked)
            }
        }
    }

    /// Kills whatever is left. A native run gets SIGKILL to its group.
    /// Closing `tracked` ends a kill still running and calls off one to come.
    pub(crate) fn kill_live(
        &self,
        identity: Option<&crate::process::Identity>,
        tracked: &crate::process::TrackedChild,
    ) -> Result<GroupOwnership> {
        match self {
            Host::Wine { runner, prefix } => runner.kill_live(prefix, identity, tracked),
            Host::Proxied { .. } => Err(Error::Unsettled(
                Text::plain("Steam runs require a tree stop").into(),
            )),
            Host::Native { .. } => {
                runner::signal_tracked_group(identity, rustix::process::Signal::KILL, tracked)
            }
        }
    }
}

/// The programs a game launch runs under. Paths are kept rather than flags,
/// so a detached run cannot end up resolving a different one from a
/// different PATH.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wrappers {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gamescope: Option<PathBuf>,
    /// Everything before gamescope's `--`, `--mangoapp` included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gamescope_args: Vec<String>,
    /// Only set when MangoHud is not already gamescope's `--mangoapp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mangohud: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gamemode: Option<PathBuf>,
    /// `env`, set when Wine's Wayland driver runs under gamescope. Gamescope
    /// always hands the game its own X display, so `DISPLAY` has to be
    /// dropped inside it for Wine to fall back to Wayland.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<PathBuf>,
    /// Gamescope exits when its direct child exits, even if Wine handed off
    /// to another process. Keep that child alive until this runner's prefix is
    /// idle; both paths are resolved before handing the launch to a supervisor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sh: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wineserver: Option<PathBuf>,
}

impl Wrappers {
    /// The command line in front of the program, in Heroic's order.
    pub fn command_line(&self) -> Vec<OsString> {
        let mut line = Vec::new();
        if let Some(gamescope) = &self.gamescope {
            line.push(gamescope.into());
            line.extend(self.gamescope_args.iter().map(OsString::from));
            line.push("--".into());
        }
        if let Some(env) = &self.env {
            line.extend([env.into(), "-u".into(), "DISPLAY".into()]);
        }
        if let (Some(sh), Some(wineserver)) = (&self.sh, &self.wineserver) {
            line.extend([
                sh.into(),
                "-c".into(),
                "\"$@\"; status=$?; \"$0\" -w; exit $status".into(),
                wineserver.into(),
            ]);
        }
        if let Some(mangohud) = &self.mangohud {
            // A no-op on current MangoHud, which older versions need to hook
            // OpenGL games. Heroic passes it too.
            line.extend([mangohud.into(), "--dlsym".into()]);
        }
        if let Some(gamemode) = &self.gamemode {
            line.push(gamemode.into());
        }
        line
    }
}

/// Whether a launch runs on Wine's Wayland driver.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wayland {
    #[default]
    Off,
    On,
    /// Asked for, but wineo itself isn't in a Wayland session, so the launch
    /// runs on X11 instead.
    NoSession,
}

/// A fully resolved program launch inside an environment.
#[derive(Debug, Serialize, Deserialize)]
pub struct Launch {
    pub host: Host,
    pub target: Option<String>,
    /// Everything passed to `wine`, or to a native program.
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Merged from the global config, the environment, and the overrides.
    pub env: BTreeMap<String, String>,
    /// What runs in front of wine, umu, or a native program.
    #[serde(default)]
    pub wrappers: Wrappers,
    #[serde(default)]
    pub wayland: Wayland,
    /// What umu looks protonfixes up by. Only a game launch carries these: a
    /// tool has no reason to trigger a game's fix script, which can install
    /// things. Heroic draws the same line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gameid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
    /// Epic's own arguments, after all the others. Carried on the pipe to a
    /// detached run's supervisor, which is the only place a `Launch` is
    /// written out with them; nothing saves it.
    #[serde(default, skip_serializing_if = "Secret::is_empty")]
    pub epic: Secret,
    #[serde(skip)]
    pub build_guards: Vec<crate::build_lock::Guard>,
}

impl Launch {
    pub fn target(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        overrides: &Overrides,
    ) -> Result<Self> {
        Self::target_in(
            paths,
            global,
            environment,
            overrides,
            wayland_session(),
            runner::find_on_path,
        )
    }

    /// `target` with the session and the PATH lookup passed in, so tests
    /// needn't change wineo's own environment.
    fn target_in(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        overrides: &Overrides,
        session: bool,
        find: impl Fn(&str) -> Option<PathBuf>,
    ) -> Result<Self> {
        if is_proxied(environment) {
            check_capabilities(environment, None)?;
            return steam_target(paths, global, environment, overrides);
        }
        let (name, target) = resolve_target(environment, overrides.target.as_deref())?;
        check_capabilities(environment, Some(target))?;
        let wine = match &environment.config.kind {
            Kind::Wine(wine) => wine,
            Kind::Native => {
                return native_target(paths, global, environment, name, target, overrides, find);
            }
            Kind::Proxied(_) => unreachable!("refused above"),
        };
        let (runner, prefix, mut build_guards) = open(paths, global, environment)?;
        build_guards.extend(crate::build_lock::config(
            paths,
            global,
            None,
            environment.wine()?.dxvk.as_deref(),
            environment.wine()?.vkd3d.as_deref(),
        )?);
        // Windows paths and drive_c live in the wine prefix, which is `pfx/`
        // under a Proton environment's configured one.
        let wine_prefix = runner.wine_prefix(&prefix);
        let program = resolve_program(paths, &wine_prefix, &target.exe, false)?;
        let cwd = match &target.cwd {
            Some(cwd) => resolve_cwd(paths, &wine_prefix, cwd)?,
            None => program.default_cwd(&wine_prefix),
        };
        let mut args = program.wine_args;
        args.extend(target.args.iter().cloned());
        args.extend(overrides.args.iter().cloned());
        // Resolved here rather than at spawn time, so `start` refuses before it
        // hands anything to a supervisor. CrossOver runs none: its own
        // settings were refused above, and global defaults are left out.
        let mut wrappers = if runner.is_crossover() {
            Wrappers::default()
        } else {
            resolve_wrappers(global, environment, target, &find)?
        };
        if wrappers.gamescope.is_some()
            && let Some(wineserver) = runner.wineserver_path()
        {
            wrappers.sh = Some(find("sh").unwrap_or_else(|| PathBuf::from("sh")));
            wrappers.wineserver = Some(wineserver.to_owned());
        }
        let wayland = if runner.is_crossover() {
            Wayland::Off
        } else {
            check_wayland(global, environment, target, &runner)?
        };
        // Only the session decides this, so an X11 login doesn't break every
        // game with the setting.
        let wayland = match wayland {
            Wayland::On if !session => Wayland::NoSession,
            wayland => wayland,
        };
        if wayland == Wayland::On && wrappers.gamescope.is_some() {
            if !wrappers
                .gamescope_args
                .iter()
                .any(|arg| arg == EXPOSE_WAYLAND)
            {
                wrappers.gamescope_args.push(EXPOSE_WAYLAND.to_owned());
            }
            match runner.family() {
                Family::Wine => {
                    wrappers.env = Some(find("env").unwrap_or_else(|| PathBuf::from("env")));
                }
                Family::Proton => {}
                // `check_capabilities` refuses Wayland on CrossOver, which has
                // no Wayland driver.
                Family::CrossOver => return Err(Error::Unavailable),
            }
        }
        Ok(Self {
            env: merge_env(&runner, global, environment, &overrides.env)?,
            gameid: runner.is_proton().then(|| wine.gameid.clone()).flatten(),
            store: runner.is_proton().then(|| wine.store.clone()).flatten(),
            epic: Secret::default(),

            build_guards,
            host: Host::Wine { runner, prefix },
            target: Some(name.to_owned()),
            args,
            cwd,
            wrappers,
            wayland,
        })
    }

    /// What `target` checks that doesn't need the prefix, so a typo or a bad
    /// config fails before a missing prefix is built. A native launch needs no
    /// prefix or runner, so it is checked in full and `runner` is unused.
    pub fn check_target(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        runner: &Runner,
        overrides: &Overrides,
    ) -> Result<()> {
        match &environment.config.kind {
            Kind::Wine(_) => {}
            Kind::Native => {
                return Self::check_native_target(paths, global, environment, overrides);
            }
            Kind::Proxied(_) => {
                return Self::target(paths, global, environment, overrides).map(|_| ());
            }
        }
        let (_, target) = resolve_target(environment, overrides.target.as_deref())?;
        check_capabilities(environment, Some(target))?;
        check_unix_program(paths, &target.exe, false)?;
        if let Some(cwd) = &target.cwd
            && !winpath::is_windows_path(cwd)
            && !paths.config_path(cwd)?.is_dir()
        {
            return Err(Error::CwdNotFound(cwd.to_owned()));
        }
        if !runner.is_crossover() {
            resolve_wrappers(global, environment, target, &runner::find_on_path)?;
            check_wayland(global, environment, target, runner)?;
        }
        merge_env(runner, global, environment, &overrides.env)?;
        Ok(())
    }

    /// Everything `target` checks for a native environment, which is all of it.
    pub fn check_native_target(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        overrides: &Overrides,
    ) -> Result<()> {
        Self::target(paths, global, environment, overrides).map(|_| ())
    }

    /// What `exec` checks that doesn't need the prefix, like `check_target`.
    pub fn check_exec(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        runner: &Runner,
        program: &str,
        env: &BTreeMap<String, String>,
    ) -> Result<()> {
        Self::check_exec_with_resolution(
            paths,
            global,
            environment,
            runner,
            program,
            env,
            ExecResolution::CurrentDirectory,
        )
    }

    /// Checks exec input using the same resolution policy as command construction.
    pub fn check_exec_with_resolution(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        runner: &Runner,
        program: &str,
        env: &BTreeMap<String, String>,
        resolution: ExecResolution,
    ) -> Result<()> {
        resolution.check(program)?;
        check_unix_program(
            paths,
            program,
            resolution == ExecResolution::CurrentDirectory,
        )?;
        merge_env(runner, global, environment, env)?;
        Ok(())
    }

    /// Runs an arbitrary program. Relative paths are resolved against the
    /// current directory, since that's where the user typed them.
    pub fn exec(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        program: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
    ) -> Result<Self> {
        Self::exec_with_resolution(
            paths,
            global,
            environment,
            program,
            args,
            env,
            ExecResolution::CurrentDirectory,
        )
    }

    /// Builds an exec command with an explicit program resolution policy.
    pub fn exec_with_resolution(
        paths: &Paths,
        global: &GlobalConfig,
        environment: &Environment,
        program: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
        resolution: ExecResolution,
    ) -> Result<Self> {
        resolution.check(program)?;
        crate::capabilities::check_kind(Capabilities::current(), &environment.config)?;
        let (runner, prefix, mut build_guards) = open(paths, global, environment)?;
        build_guards.extend(crate::build_lock::config(
            paths,
            global,
            None,
            environment.wine()?.dxvk.as_deref(),
            environment.wine()?.vkd3d.as_deref(),
        )?);
        let wine_prefix = runner.wine_prefix(&prefix);
        let program = resolve_program(
            paths,
            &wine_prefix,
            program,
            resolution == ExecResolution::CurrentDirectory,
        )?;
        let cwd = program.default_cwd(&wine_prefix);
        let mut wine_args = program.wine_args;
        wine_args.extend(args.iter().cloned());
        Ok(Self {
            env: merge_env(&runner, global, environment, env)?,
            host: Host::Wine { runner, prefix },
            target: None,
            args: wine_args,
            cwd,
            // Running a tool in the prefix is not playing a game, so neither
            // the wrappers, Wayland, nor the game's protonfixes apply.
            wrappers: Wrappers::default(),
            wayland: Wayland::Off,
            gameid: None,
            store: None,
            epic: Secret::default(),

            build_guards,
        })
    }

    /// A request to the Steam client, like opening its install dialog. It
    /// carries no baseline, since nothing waits for a game process.
    pub(crate) fn steam_request(
        paths: &Paths,
        install: crate::steam::Install,
        app_id: &str,
        request: SteamRequest,
    ) -> Self {
        Self {
            host: Host::Proxied {
                install,
                app_id: app_id.to_owned(),
                baseline: None,
                request,
            },
            target: None,
            args: Vec::new(),
            cwd: paths.home().to_owned(),
            env: BTreeMap::new(),
            wrappers: Wrappers::default(),
            wayland: Wayland::Off,
            gameid: None,
            store: None,
            epic: Secret::default(),

            build_guards: Vec::new(),
        }
    }

    /// Runs an Epic game's start in place of its target's program: the
    /// program first, then the game's own parameters ahead of the last
    /// `kept` arguments, the target's and the command line's, and Epic's
    /// after everything. Legendary's variables go under the launch's own,
    /// leaving out any wineo sets itself. A missing working folder becomes
    /// the program's.
    pub(crate) fn run_epic(
        &mut self,
        start: crate::epic::launch::Start,
        kept: usize,
        cwd_set: bool,
    ) {
        let kept = self.args.split_off(self.args.len() - kept);
        if let Some(program) = start.program {
            if !cwd_set && let Some(dir) = program.parent() {
                self.cwd = dir.to_owned();
            }
            self.args = vec![program.to_string_lossy().into_owned()];
        }
        self.args.extend(start.parameters);
        self.args.extend(kept);
        let managed = |key: &str| key == "WINEPREFIX" || MANAGED.contains(&key);
        let mut env: BTreeMap<String, String> = start
            .environment
            .into_iter()
            .filter(|(key, value)| !managed(key) && validate_env_var(key, value).is_ok())
            .collect();
        env.extend(std::mem::take(&mut self.env));
        self.env = env;
        self.epic = start.epic;
    }

    /// The host paths this launch names: its program, working directory, and
    /// every absolute path among its arguments, Windows ones translated
    /// through the prefix's drives. Bare names Wine resolves can't be seen.
    /// A Steam launch names none, since Steam finds the game itself.
    pub fn named_paths(&self) -> Vec<PathBuf> {
        let mut named = vec![self.cwd.clone()];
        let wine_prefix = match &self.host {
            Host::Wine { runner, prefix } => Some(runner.wine_prefix(prefix)),
            Host::Native { exe } => {
                named.push(exe.clone());
                None
            }
            Host::Proxied { .. } => return Vec::new(),
        };
        for arg in &self.args {
            match &wine_prefix {
                Some(prefix) if winpath::is_windows_path(arg) => {
                    named.extend(winpath::to_unix_lenient(prefix, arg));
                }
                _ if Path::new(arg).is_absolute() => named.push(PathBuf::from(arg)),
                _ => {}
            }
        }
        named
    }

    /// The command that starts Steam's client without opening its library
    /// window, for a launch to find running. Steam ignores `-silent` when
    /// `-applaunch` comes in the same cold start, so a launch is two steps:
    /// this, then `command()` once the client is up. None for a launch that
    /// isn't a Steam one.
    pub fn silent_start_command(&self) -> Option<Command> {
        let Host::Proxied { install, .. } = &self.host else {
            return None;
        };
        let mut command = steam_client_command(install);
        command
            .arg("-silent")
            .current_dir(&self.cwd)
            .envs(&self.env);
        Some(command)
    }

    pub fn command(&self) -> Command {
        let wrappers = self.wrappers.command_line();
        let mut command = match &self.host {
            Host::Wine { runner, prefix } if runner.is_crossover() => {
                let mut command =
                    crossover_command(runner, prefix, &self.cwd, &self.env, &self.args);
                command.args(self.epic.reveal());
                return command;
            }
            Host::Wine { runner, prefix } => runner
                .command(prefix, &wrappers)
                .expect("the runner was resolved when this launch was built"),
            Host::Native { exe } => runner::wrapped(exe, &wrappers),
            Host::Proxied {
                install,
                app_id,
                request,
                ..
            } => {
                let mut command = steam_client_command(install);
                match request {
                    SteamRequest::Launch => command.args(["-applaunch", app_id]),
                    SteamRequest::Install => command.arg(format!("steam://install/{app_id}")),
                    SteamRequest::Uninstall => command.arg(format!("steam://uninstall/{app_id}")),
                };
                command
            }
        };
        command
            .args(&self.args)
            .args(self.epic.reveal())
            .current_dir(&self.cwd)
            .envs(&self.env);
        // After `[env]`, so the setting wins over a stray DISPLAY there.
        if let (Wayland::On, Host::Wine { runner, .. }) = (self.wayland, &self.host) {
            with_wayland(&mut command, runner);
        }
        // Left unset when this launch has none, so umu falls back to
        // `umu-default` and applies no fixes.
        if let Some(gameid) = &self.gameid {
            command.env("GAMEID", gameid);
        }
        if let Some(store) = &self.store {
            command.env("STORE", store);
        }
        command
    }
}

/// A launch through CrossOver's wrapper. The program becomes a Windows path,
/// since `--no-convert` keeps the wrapper from rewriting game arguments and so
/// makes it refuse a Unix path. `WINEDLLOVERRIDES` and `WINEDEBUG`, from the
/// `env` table or inherited, go to `--dll` and `--debugmsg`, since the
/// wrapper drops the one and overwrites the other. Wrappers like gamemode
/// aren't used: plan 0078 step 9 refuses them on CrossOver.
fn crossover_command(
    runner: &Runner,
    prefix: &Path,
    cwd: &Path,
    env: &BTreeMap<String, String>,
    args: &[String],
) -> Command {
    crossover_command_by(runner, prefix, cwd, env, args, |key| {
        std::env::var(key).ok()
    })
}

/// `crossover_command`, with `inherited` reading wineo's own environment.
fn crossover_command_by(
    runner: &Runner,
    prefix: &Path,
    cwd: &Path,
    env: &BTreeMap<String, String>,
    args: &[String],
    inherited: impl Fn(&str) -> Option<String>,
) -> Command {
    let from_env = |key: &str| env.get(key).cloned().or_else(|| inherited(key));
    let dll = with_menu_builder_disabled(from_env("WINEDLLOVERRIDES").as_deref());
    let debugmsg = from_env("WINEDEBUG");
    let mut command = runner
        .crossover_command(prefix, &dll, debugmsg.as_deref(), Some(cwd))
        .expect("a CrossOver runner");
    if let Some((program, rest)) = args.split_first() {
        let mut rest = rest.to_vec();
        // An installer is `msiexec /i PACKAGE`, and with `--no-convert` its
        // package needs a Windows path as much as a program does.
        if program.eq_ignore_ascii_case("msiexec")
            && rest
                .first()
                .is_some_and(|flag| flag.eq_ignore_ascii_case("/i"))
            && let Some(package) = rest.get_mut(1)
        {
            *package = crate::crossover::windows_path(package);
        }
        command
            .arg(crate::crossover::windows_path(program))
            .args(rest);
    }
    command.current_dir(cwd).envs(
        env.iter()
            .filter(|(key, _)| !matches!(key.as_str(), "WINEDLLOVERRIDES" | "WINEDEBUG")),
    );
    command
}

fn steam_client_command(install: &crate::steam::Install) -> Command {
    match install.kind() {
        crate::steam::InstallKind::Native => Command::new("steam"),
        crate::steam::InstallKind::Flatpak => {
            let mut command = Command::new("flatpak");
            command.args(["run", "com.valvesoftware.Steam"]);
            command
        }
    }
}

/// Refuses what this platform's capability list, or CrossOver, can't do,
/// from the config alone, so a `start` says so before its `before` hook runs
/// or its bottle is made, and never fails on these grounds after either.
/// `target` is the one being started, when it resolves.
pub(crate) fn check_capabilities(environment: &Environment, target: Option<&Target>) -> Result<()> {
    crate::capabilities::check_environment(Capabilities::current(), &environment.config, target)
}

/// Refuses a variable wineo manages on CrossOver, from the global or the
/// environment's `[env]` or an override, as a launch's merge would, so it
/// can be refused before a `before` hook runs.
pub(crate) fn check_crossover_env(
    global: &GlobalConfig,
    environment: &Environment,
    overrides: &Overrides,
) -> Result<()> {
    let keys = (global.env.keys())
        .chain(environment.config.env.keys())
        .chain(overrides.env.keys());
    crossover_env_errors(keys).next().map_or(Ok(()), Err)
}

/// The refusal for each of `keys` that wineo manages on CrossOver.
pub(crate) fn crossover_env_errors<'a>(
    keys: impl Iterator<Item = &'a String>,
) -> impl Iterator<Item = Error> {
    keys.filter(|key| crate::crossover::MANAGED.contains(&key.as_str()))
        .map(|key| managed(key))
}

/// A global default for `feature`, which a platform without it ignores, so
/// one `config.toml` works on Linux and macOS alike.
fn global_default(value: Option<bool>, feature: Feature) -> Option<bool> {
    value.filter(|_| Capabilities::current().has(feature))
}

/// Whether a launch runs under gamemode: the target's setting wins over the
/// environment's, which wins over the global one, and unset everywhere is off.
pub fn gamemode(global: &GlobalConfig, environment: &Environment, target: Option<&Target>) -> bool {
    !is_proxied(environment)
        && target
            .and_then(|target| target.gamemode)
            .or(environment.config.gamemode)
            .or(global_default(global.gamemode, Feature::Gamemode))
            .unwrap_or(false)
}

/// Whether a launch shows MangoHud, decided like `gamemode`.
pub fn mangohud(global: &GlobalConfig, environment: &Environment, target: Option<&Target>) -> bool {
    !is_proxied(environment)
        && target
            .and_then(|target| target.mangohud)
            .or(environment.config.mangohud)
            .or(global_default(global.mangohud, Feature::Mangohud))
            .unwrap_or(false)
}

/// Whether a launch asks for Wine's Wayland driver, decided like `gamemode`.
/// Always off for a native environment, which has no Wine to switch.
pub fn wayland(global: &GlobalConfig, environment: &Environment, target: Option<&Target>) -> bool {
    environment.config.wine().is_some()
        && target
            .and_then(|target| target.wayland)
            .or(environment.config.wayland)
            .or(global_default(global.wayland, Feature::Wayland))
            .unwrap_or(false)
}

/// The gamescope settings a launch runs with. A target's setting replaces the
/// environment's whole, so what's in the file is what runs.
pub fn gamescope<'a>(
    environment: &'a Environment,
    target: Option<&'a Target>,
) -> Option<&'a Gamescope> {
    target
        .and_then(|target| target.gamescope.as_ref())
        .or(environment.config.gamescope.as_ref())
        .and_then(GamescopeSetting::on)
}

/// A target's hooks replace the environment's whole table, including when off.
pub fn hooks<'a>(
    environment: &'a Environment,
    target: Option<&'a Target>,
) -> Option<&'a crate::config::Hooks> {
    target
        .and_then(|target| target.hooks.as_ref())
        .or(environment.config.hooks.as_ref())
        .and_then(crate::config::HooksSetting::on)
}

/// Whether wineo itself runs in a Wayland session, which a Wayland launch
/// needs to have anything to connect to.
pub fn wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
}

/// Whether wineo runs in a graphical session at all, Wayland or X, which a
/// Windows installer's windows need.
pub fn graphical_session() -> bool {
    wayland_session() || std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty())
}

fn resolve_wrappers(
    global: &GlobalConfig,
    environment: &Environment,
    target: &Target,
    find: &impl Fn(&str) -> Option<PathBuf>,
) -> Result<Wrappers> {
    let name = &environment.name;
    let mangohud = mangohud(global, environment, Some(target));
    let mut wrappers = Wrappers::default();
    if let Some(gamescope) = gamescope(environment, Some(target)) {
        wrappers.gamescope =
            Some(find(GAMESCOPE).ok_or_else(|| Error::GamescopeMissing(name.clone()))?);
        if mangohud && find(MANGOAPP).is_none() {
            return Err(Error::MangohudMissing(name.clone()));
        }
        wrappers.gamescope_args = gamescope.args(mangohud);
    } else if mangohud {
        wrappers.mangohud =
            Some(find(MANGOHUD).ok_or_else(|| Error::MangohudMissing(name.clone()))?);
    }
    if gamemode(global, environment, Some(target)) {
        wrappers.gamemode =
            Some(find(GAMEMODE).ok_or_else(|| Error::GamemodeMissing(name.clone()))?);
    }
    Ok(wrappers)
}

/// `Wayland::On` when a launch asks for it, before the session is looked at.
fn check_wayland(
    global: &GlobalConfig,
    environment: &Environment,
    target: &Target,
    runner: &Runner,
) -> Result<Wayland> {
    if !wayland(global, environment, Some(target)) {
        return Ok(Wayland::Off);
    }
    if !runner.supports_wayland() {
        return Err(Error::WaylandUnsupported {
            environment: environment.name.clone(),
            runner: runner.name().to_owned(),
        });
    }
    Ok(Wayland::On)
}

/// Proton turns the driver on from a variable. Plain Wine falls back to it
/// when there is no X display to use.
fn with_wayland(command: &mut Command, runner: &Runner) {
    match runner.family() {
        Family::Proton => {
            command.env("PROTON_ENABLE_WAYLAND", "1");
        }
        Family::Wine => {
            command.env_remove("DISPLAY");
        }
        // No Wayland driver, so `check_wayland` never turns it on.
        Family::CrossOver => {}
    }
}

/// Parses a `-e KEY=VALUE` flag for a command that always runs in a prefix.
pub fn parse_env_assignment(assignment: &str) -> Result<(String, String)> {
    let (key, value) = parse_launch_env_assignment(assignment)?;
    check_override(true, &key, &value)?;
    Ok((key, value))
}

/// Parses a `-e KEY=VALUE` flag for launching a target. `WINEPREFIX` is only
/// refused once the launch turns out to need a prefix.
pub fn parse_launch_env_assignment(assignment: &str) -> Result<(String, String)> {
    let (key, value) = assignment
        .split_once('=')
        .ok_or_else(|| Error::InvalidEnvAssignment(assignment.to_owned()))?;
    check_override(false, key, value)?;
    Ok((key.to_owned(), value.to_owned()))
}

fn check_override(wine: bool, key: &str, value: &str) -> Result<()> {
    if wine && key == "WINEPREFIX" {
        return Err(managed(key));
    }
    validate_env_var(key, value).map_err(Error::InvalidEnv)
}

fn managed(key: &str) -> Error {
    Error::InvalidEnv(Text::plain(format!(
        "{key} is managed by wineo and can't be overridden"
    )))
}

fn open(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &Environment,
) -> Result<(Runner, PathBuf, Vec<crate::build_lock::Guard>)> {
    let wine = environment.wine()?;
    let prefix = crate::paths::resolve(&environment.prefix(paths)?);
    let (runner, guard) = Runners::new(paths, global)?.resolve_locked(paths, &wine.runner)?;
    prefix::check_layout(&runner, &prefix)?;
    if runner.is_crossover() {
        crate::crossover::bottle::check_runs_if_made(runner.name(), &prefix)?;
    }
    // Wine would silently create a fresh prefix here otherwise.
    if !prefix::is_prefix(&runner.wine_prefix(&prefix)) {
        return Err(Error::MissingPrefix(prefix));
    }
    Ok((runner, prefix, guard.into_iter().collect()))
}

/// A native target: its exe run directly, with no prefix and no runner.
fn native_target(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &Environment,
    name: &str,
    target: &Target,
    overrides: &Overrides,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Launch> {
    let env = merge(None, global, environment, &overrides.env)?;
    let (exe, default_cwd) = resolve_native_exe(
        paths,
        &environment.name,
        &target.exe,
        &native_path_var(&env),
    )?;
    let cwd = match &target.cwd {
        Some(cwd) => Some(paths.config_path(cwd)?)
            .filter(|dir| dir.is_dir())
            .ok_or_else(|| Error::CwdNotFound(cwd.to_owned()))?,
        None => default_cwd,
    };
    let mut args = target.args.clone();
    args.extend(overrides.args.iter().cloned());
    let wrappers = resolve_wrappers(global, environment, target, &find)?;
    Ok(Launch {
        env,
        host: Host::Native { exe },
        target: Some(name.to_owned()),
        args,
        cwd,
        wrappers,
        wayland: Wayland::Off,
        gameid: None,
        store: None,
        epic: Secret::default(),

        build_guards: Vec::new(),
    })
}

/// Checks a native target's exe as it is written, resolving it the way a
/// launch would, on the PATH the global and environment `[env]` give it.
pub fn check_native_exe(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &str,
    env: &BTreeMap<String, String>,
    exe: &str,
) -> Result<PathBuf> {
    // Looked up in place: the environment's `[env]` wins over the global one.
    let path = env.get("PATH").or_else(|| global.env.get("PATH"));
    resolve_native_exe(paths, environment, exe, &path_or_inherited(path)).map(|(exe, _)| exe)
}

/// The PATH a native program gets: its own from `env`, or else wineo's, which
/// it inherits.
pub fn native_path_var(env: &BTreeMap<String, String>) -> OsString {
    path_or_inherited(env.get("PATH"))
}

pub(crate) fn path_or_inherited(path: Option<&String>) -> OsString {
    match path {
        Some(path) => OsString::from(path),
        None => std::env::var_os("PATH").unwrap_or_default(),
    }
}

/// Where a native target's exe is, and the directory it runs in unless the
/// target says otherwise: the exe's own, or home for one found on PATH.
pub fn resolve_native_exe(
    paths: &Paths,
    environment: &str,
    exe: &str,
    path_var: &OsStr,
) -> Result<(PathBuf, PathBuf)> {
    let lower = exe.to_ascii_lowercase();
    if winpath::is_windows_path(exe) || WINDOWS_EXTENSIONS.iter().any(|ext| lower.ends_with(ext)) {
        return Err(Error::NativeWindowsTarget(environment.to_owned()));
    }
    if !exe.contains('/') && !exe.starts_with('~') {
        let found =
            native_on_path(path_var, exe).ok_or_else(|| Error::NotOnPath(exe.to_owned()))?;
        return Ok((found, paths.expand("~")));
    }
    // Outside a portable folder a relative path would depend on where wineo
    // happened to run from, as a relative prefix would.
    if paths.portable_root().is_none() && !paths.expand(exe).is_absolute() {
        return Err(Error::RelativeExe(exe.to_owned()));
    }
    let path = paths.config_path(exe)?;
    // LaunchServices detaches an app it opens, so the run would end at once.
    if path.is_dir()
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
    {
        return Err(Error::AppBundle(exe.to_owned()));
    }
    if !path.is_file() {
        return Err(Error::ExeNotFound(exe.to_owned()));
    }
    if !runner::is_executable(&path) {
        let shown = paths
            .contract(&path)
            .unwrap_or_else(|_| path.display().to_string());
        return Err(Error::NotExecutable(shown));
    }
    let dir = path
        .parent()
        .map_or_else(|| paths.expand("~"), Path::to_owned);
    Ok((path, dir))
}

/// Looks a bare name up on PATH the way a shell would. Unlike
/// `runner::find_on_path`, symlinks are kept, since a program can behave
/// differently depending on the name it is run as.
pub(crate) fn native_on_path(path_var: &OsStr, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| runner::is_executable(candidate))
}

/// Returns the target a launch without `--target` would use.
pub fn default_target(environment: &Environment) -> Result<&str> {
    resolve_target(environment, None).map(|(name, _)| name)
}

pub fn resolve_target<'a>(
    environment: &'a Environment,
    requested: Option<&str>,
) -> Result<(&'a str, &'a Target)> {
    if is_proxied(environment) {
        if let Some(target) = requested
            && target != "steam"
        {
            return Err(Error::UnknownTarget {
                environment: environment.name.clone(),
                target: target.to_owned(),
            });
        }
        static TARGET: std::sync::LazyLock<Target> = std::sync::LazyLock::new(|| Target {
            exe: String::new(),
            args: Vec::new(),
            cwd: None,
            default: true,
            gamemode: None,
            wayland: None,
            mangohud: None,
            gamescope: None,
            hooks: None,
            desktop: false,
            name: None,
        });
        return Ok(("steam", &TARGET));
    }
    let targets = &environment.config.targets;
    if let Some(requested) = requested {
        return targets
            .get_key_value(requested)
            .map(|(name, target)| (name.as_str(), target))
            .ok_or_else(|| Error::UnknownTarget {
                environment: environment.name.clone(),
                target: requested.to_owned(),
            });
    }
    if let Some((name, target)) = targets.iter().find(|(_, target)| target.default) {
        return Ok((name, target));
    }
    let mut all = targets.iter();
    match (all.next(), all.next()) {
        (Some((name, target)), None) => Ok((name, target)),
        (None, _) => Err(Error::NoTargets(environment.name.clone())),
        (Some(_), Some(_)) => Err(Error::AmbiguousTarget {
            environment: environment.name.clone(),
            targets: targets.keys().cloned().collect(),
        }),
    }
}

/// Global launch defaults never reach a proxied environment, whose launcher
/// owns the launch.
fn is_proxied(environment: &Environment) -> bool {
    match environment.config.kind {
        Kind::Proxied(_) => true,
        Kind::Wine(_) | Kind::Native => false,
    }
}

pub(crate) fn check_steam_overrides(
    environment: &Environment,
    overrides: &Overrides,
) -> Result<()> {
    resolve_target(environment, overrides.target.as_deref())?;
    if !overrides.env.is_empty() || !environment.config.env.is_empty() {
        return Err(Error::StartFailed(
            Text::plain(format!(
                "{} is a Steam game, so set environment variables in its Steam launch options.",
                environment.name
            ))
            .into(),
        ));
    }
    Ok(())
}

fn steam_target(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &Environment,
    overrides: &Overrides,
) -> Result<Launch> {
    check_steam_overrides(environment, overrides)?;
    let Kind::Proxied(proxied) = &environment.config.kind else {
        unreachable!()
    };
    let install = crate::steam::active_for(paths, global);
    match crate::steam::app_state(install.as_ref(), &proxied.app_id) {
        crate::steam::AppState::Installed | crate::steam::AppState::Updating => {}
        // A queued install has nothing to play yet, so it reads as not installed.
        crate::steam::AppState::NotInstalled | crate::steam::AppState::InstallQueued => {
            return Err(Error::StartFailed(
                Text::plain(format!(
                    "Steam lists {} as not installed.",
                    environment.name
                ))
                .into(),
            ));
        }
        crate::steam::AppState::Installing(_) => {
            return Err(Error::StartFailed(
                Text::plain(format!("Steam is still installing {}.", environment.name)).into(),
            ));
        }
        crate::steam::AppState::Uninstalling => {
            return Err(Error::StartFailed(
                Text::plain(format!("Steam is uninstalling {}.", environment.name)).into(),
            ));
        }
        crate::steam::AppState::Unavailable(path) => {
            return Err(Error::StartFailed(
                Text::plain(format!(
                    "Steam's library at {} isn't available.",
                    path.display()
                ))
                .into(),
            ));
        }
        crate::steam::AppState::Unknown(reason) => {
            return Err(Error::StartFailed(reason.into()));
        }
    }
    let install = install.expect("an installed game has an install");
    Ok(Launch {
        host: Host::Proxied {
            install,
            app_id: proxied.app_id.clone(),
            baseline: None,
            request: SteamRequest::Launch,
        },
        target: Some("steam".to_owned()),
        args: overrides.args.clone(),
        cwd: paths.home().to_owned(),
        env: BTreeMap::new(),
        wrappers: Wrappers::default(),
        wayland: Wayland::Off,
        gameid: None,
        store: None,
        epic: Secret::default(),

        build_guards: Vec::new(),
    })
}

#[derive(Debug, PartialEq)]
struct Program {
    wine_args: Vec<String>,
    /// The Unix directory holding the program, when it's a path rather than a bare name.
    dir: Option<PathBuf>,
}

impl Program {
    fn default_cwd(&self, prefix: &Path) -> PathBuf {
        self.dir.clone().unwrap_or_else(|| prefix.join("drive_c"))
    }
}

fn resolve_program(
    paths: &Paths,
    prefix: &Path,
    exe: &str,
    relative_to_cwd: bool,
) -> Result<Program> {
    let not_found = || Error::ExeNotFound(exe.to_owned());
    let msi = exe.to_ascii_lowercase().ends_with(".msi");

    if winpath::is_windows_path(exe) {
        let unix = winpath::to_unix(prefix, exe)
            .filter(|unix| unix.is_file())
            .ok_or_else(not_found)?;
        return Ok(Program {
            wine_args: program_args(exe.to_owned(), msi),
            dir: unix.parent().map(Path::to_owned),
        });
    }

    if !is_path(exe, relative_to_cwd) {
        // Bare names like `notepad` or `winecfg` are looked up by wine itself.
        return Ok(Program {
            wine_args: program_args(exe.to_owned(), msi),
            dir: None,
        });
    }

    // A target comes from a config, so it resolves the way config paths do.
    let unix = if relative_to_cwd {
        paths.absolute(exe)?
    } else {
        paths.config_path(exe)?
    };
    if !unix.is_file() {
        return Err(not_found());
    }
    let arg = match msi.then(|| z_drive_path(prefix, &unix)).flatten() {
        Some(dos) => dos,
        None => unix
            .to_str()
            .ok_or_else(|| Error::NonUtf8Path(unix.clone()))?
            .to_owned(),
    };
    Ok(Program {
        wine_args: program_args(arg, msi),
        dir: unix.parent().map(Path::to_owned),
    })
}

fn is_path(exe: &str, relative_to_cwd: bool) -> bool {
    exe.contains('/') || exe.starts_with('~') || (relative_to_cwd && Path::new(exe).is_file())
}

/// Fails fast on an installer path that doesn't exist, before the prefix is
/// created. Windows paths and bare names aren't resolvable yet, so they pass;
/// `resolve_program` checks those for real once the prefix is open.
pub fn check_program_path(paths: &Paths, program: &str) -> Result<()> {
    check_unix_program(paths, program, true)
}

/// The Unix path half of `resolve_program`, which needs no prefix.
pub(crate) fn check_unix_program(paths: &Paths, exe: &str, relative_to_cwd: bool) -> Result<()> {
    if winpath::is_windows_path(exe) || !is_path(exe, relative_to_cwd) {
        return Ok(());
    }
    let unix = if relative_to_cwd {
        paths.absolute(exe)?
    } else {
        paths.config_path(exe)?
    };
    if unix.is_file() {
        Ok(())
    } else {
        Err(Error::ExeNotFound(exe.to_owned()))
    }
}

fn program_args(program: String, msi: bool) -> Vec<String> {
    if msi {
        vec!["msiexec".to_owned(), "/i".to_owned(), program]
    } else {
        vec![program]
    }
}

/// msiexec doesn't understand Unix paths the way the wine loader does, so an
/// installer outside the prefix is handed over through the `Z:` drive.
fn z_drive_path(prefix: &Path, unix: &Path) -> Option<String> {
    let root = fs::canonicalize(prefix.join("dosdevices/z:")).ok()?;
    if root != Path::new("/") {
        return None;
    }
    Some(format!("Z:{}", unix.to_str()?.replace('/', "\\")))
}

fn resolve_cwd(paths: &Paths, prefix: &Path, cwd: &str) -> Result<PathBuf> {
    let dir = if winpath::is_windows_path(cwd) {
        winpath::to_unix(prefix, cwd)
    } else {
        Some(paths.config_path(cwd)?)
    };
    dir.filter(|dir| dir.is_dir())
        .ok_or_else(|| Error::CwdNotFound(cwd.to_owned()))
}

/// The environment a program runs with: the global and environment `[env]`
/// tables, then the command line overrides.
pub fn merge_env(
    runner: &Runner,
    global: &GlobalConfig,
    environment: &Environment,
    overrides: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    merge(Some(runner), global, environment, overrides)
}

/// `merge_env` for a launch with or without a runner. Nothing is added or
/// rewritten for a native one, which gets no WINE variables.
fn merge(
    runner: Option<&Runner>,
    global: &GlobalConfig,
    environment: &Environment,
    overrides: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    // The global `[env]` never reaches a proxied environment.
    if is_proxied(environment) {
        check_steam_overrides(
            environment,
            &Overrides {
                env: overrides.clone(),
                ..Overrides::default()
            },
        )?;
        return Ok(BTreeMap::new());
    }
    for (key, value) in overrides {
        check_override(runner.is_some(), key, value)?;
    }
    let mut env = global.env.clone();
    env.extend(environment.config.env.clone());
    env.extend(overrides.clone());
    let Some(runner) = runner else {
        return Ok(env);
    };
    // Only a Proton launch has these, and wineo decides all of them: the
    // runner root it resolved, and the environment's own protonfixes settings.
    let managed_keys: &[&str] = match runner.family() {
        Family::Proton => &MANAGED,
        Family::CrossOver => &crate::crossover::MANAGED,
        Family::Wine => &[],
    };
    if let Some(key) = managed_keys.iter().find(|key| env.contains_key(**key)) {
        return Err(managed(key));
    }
    // Applied after Runner::wine, so a user-set value here would otherwise
    // override the one it adds.
    if let Some(value) = env.get_mut("WINEDLLOVERRIDES") {
        *value = with_menu_builder_disabled(Some(value));
    }
    Ok(env)
}

#[cfg(test)]
mod tests;
