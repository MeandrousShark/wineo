//! The fake wine, wineserver, gamemoderun, and umu scripts, and a fixture
//! that points wineo's folders into a temporary root, shared by the test
//! files that drive wineo against them.

#![allow(dead_code)]

use std::ffi::OsString;
use std::fs;
use std::io::{ErrorKind, PipeWriter, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use wineo_core::runtime::Runtime;

#[path = "../../../wineo-core/tests/common/runners.rs"]
mod runners;
#[path = "../../../wineo-core/tests/common/test_script.rs"]
mod test_script;
#[path = "../../../wineo-core/tests/common/wineo_dirs.rs"]
pub mod wineo_dirs;
pub use runners::{FAKE_CMD, FAKE_GAMEMODERUN, FAKE_UMU, FAKE_WINE, FAKE_WINESERVER};
pub use test_script::{kill_fake_programs, write_script};
// Only some test files guard a spawned process or look at one.
#[allow(unused_imports)]
pub use runners::STATE_OF;
#[cfg(target_os = "linux")]
#[allow(unused_imports)]
pub use test_script::processes_with_environment;
#[allow(unused_imports)]
pub use test_script::{
    KillOnDrop, describe, has_word, kill_if, kill_owned, process_arguments, process_command_line,
    process_exists, process_running, process_state, processes_in, processes_in_explained, tempdir,
};
#[path = "../../../wineo-core/src/details/tests/server.rs"]
pub mod details_server;
#[cfg(target_os = "linux")]
pub mod epic;
pub mod gog_api;
pub mod gog_world;
pub mod pseudo;
pub mod pty;
pub mod releases_api;
#[allow(unused_imports)]
pub mod snapshot;
#[cfg(target_os = "linux")]
pub mod steam;
pub mod steam_api;

/// Whether `output` can share `input`'s data. Snapshots and reflink copies
/// are Linux-only, so on macOS the tests that need one skip, as on ext4.
#[cfg(target_os = "linux")]
pub fn reflinks(output: &fs::File, input: &fs::File) -> bool {
    rustix::fs::ioctl_ficlone(output, input).is_ok()
}

#[cfg(not(target_os = "linux"))]
pub fn reflinks(_output: &fs::File, _input: &fs::File) -> bool {
    false
}

pub struct Fixture {
    pub root: test_script::TempRoot,
    pub path_var: OsString,
    /// A PATH holding only the fakes and the handful of real tools they call.
    /// Nothing else is on it, so neither gamemoderun nor winetricks can be
    /// found however the machine running the tests is set up.
    pub sandbox: OsString,
    /// Whether `wineo` inherits `WINEO_TEST_CROSSOVER`, so a real-program
    /// test can name a real CrossOver. Only `real` does.
    inherit_crossover: bool,
}

/// The variable that points both CrossOver names at one app folder.
pub const CROSSOVER_SWITCH: &str = "WINEO_TEST_CROSSOVER";

impl Fixture {
    pub fn new() -> Self {
        Self::from_root(test_script::tempdir())
    }

    pub fn new_in(parent: &Path) -> Self {
        Self::from_root(test_script::tempdir_in(parent))
    }

    fn from_root(root: test_script::TempRoot) -> Self {
        let write_bin = |dir: &str, scripts: &[(&str, &str)]| {
            let bin = root.path().join(dir);
            fs::create_dir_all(&bin).unwrap();
            for (name, script) in scripts {
                let path = bin.join(name);
                write_script(&path, script);
            }
            bin
        };
        let wine = [("wine", FAKE_WINE), ("wineserver", FAKE_WINESERVER)];
        let bin = write_bin(
            "bin",
            &[
                wine[0],
                wine[1],
                ("gamemoderun", FAKE_GAMEMODERUN),
                ("umu-run", FAKE_UMU),
            ],
        );
        let sandbox = write_bin("bin-sandbox", &[wine[0], wine[1], ("umu-run", FAKE_UMU)]);
        // The machine running these tests may well have gamemode installed, so
        // the sandbox cannot inherit the real PATH. It gets links to the few
        // tools the fake scripts reach for instead.
        for tool in [
            "sh", "sleep", "rm", "mv", "kill", "printf", "seq", "touch", "head", "tr", "mkdir",
            // The fake wineserver asks ps where there is no /proc.
            "ps",
        ] {
            if let Some(real) = find_on_path(tool) {
                std::os::unix::fs::symlink(real, sandbox.join(tool)).unwrap();
            }
        }

        let inherited = std::env::var_os("PATH").unwrap_or_default();
        Self {
            path_var: std::env::join_paths(
                std::iter::once(bin).chain(std::env::split_paths(&inherited)),
            )
            .unwrap(),
            sandbox: sandbox.into_os_string(),
            root,
            inherit_crossover: false,
        }
    }

    /// Uses the wine installed on the system instead of the fakes.
    pub fn real() -> Self {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let root = test_script::tempdir();
        // umu's container bind-mounts the session bus path and refuses to start
        // when it's missing. A plain file mounts fine and still isn't a bus.
        fs::write(root.path().join("no-bus"), "").unwrap();
        Self {
            root,
            path_var: inherited.clone(),
            sandbox: inherited,
            inherit_crossover: true,
        }
    }

    pub fn wineo(&self) -> Command {
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_wineo"));
        command
            .envs(wineo_dirs::vars(root))
            .env_remove("WINEO_PORTABLE_DIR")
            // Assertions read en-US whatever the system locale says; tests of
            // another language remove the pin.
            .env("WINEO_LANGUAGE", "en-US")
            // The day a time falls on is the same wherever the tests run.
            .env("TZ", "UTC")
            .env_remove("WINEO_STEAMGRIDDB_KEY")
            .env_remove("WINEO_STEAM_KEY")
            .env_remove("WINEO_TEST_STEAM_API")
            .env_remove("WINEO_TEST_GOG_API")
            .env_remove("WINEO_TEST_RELEASES_API")
            .env_remove("WINEO_TEST_DETAILS_API")
            // Output is compared as it is, whatever colors the caller asks
            // for; tests of color set these themselves.
            .env_remove("CLICOLOR")
            .env_remove("CLICOLOR_FORCE")
            .env_remove("NO_COLOR")
            .envs([wineo_dirs::no_keyring()])
            // No session bus either, for whatever else a test runs.
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", root.join("no-bus").display()),
            )
            .env("PATH", &self.path_var)
            .stdin(Stdio::null());
        // A folder that isn't there, on every OS and whatever the harness
        // exported, so no test reaches a real CrossOver in /Applications and
        // both names behave alike everywhere; tests hand over the fake
        // (`crossover_app`) themselves.
        if !self.inherit_crossover {
            command.env(CROSSOVER_SWITCH, self.no_crossover());
        }
        command
    }

    /// What `wineo` gets as `WINEO_TEST_CROSSOVER` unless a test hands it
    /// the fake: a folder that isn't there.
    pub fn no_crossover(&self) -> PathBuf {
        wineo_dirs::no_crossover(self.root.path()).1
    }

    /// A fake CrossOver app in the fixture, for `WINEO_TEST_CROSSOVER`.
    pub fn crossover_app(&self) -> PathBuf {
        let app = self.root.path().join("CrossOver.app");
        runners::write_fake_crossover(&app, "27.0.0.41303");
        app
    }

    /// `wineo` with HOME inside the fixture, so what Steam, Heroic, and Lutris
    /// would have installed can be faked under it. Their folders are the
    /// ones `external_dir` names.
    pub fn wineo_at_home(&self) -> Command {
        let mut command = self.wineo();
        // A closed port, so nothing that reaches for GitHub gets there by
        // accident; `releases_command` points it at a fake instead. Not on
        // `wineo` itself, since a program wineo launches inherits the
        // variable and `native.rs` pins what WINE-prefixed variables it sees.
        command
            .env("HOME", self.root.path())
            .env("WINEO_TEST_RELEASES_API", releases_api::DEAD);
        command
    }

    /// `wineo_at_home` with GOG pointed at a closed port, for commands that
    /// may reach GOG but need no answer. Only these commands get the
    /// variable: programs wineo launches inherit it.
    pub fn gog_offline_command(&self) -> Command {
        let mut command = self.wineo_at_home();
        command.env("WINEO_TEST_GOG_API", "http://127.0.0.1:9");
        command
    }

    /// `path_var` with a second fake wine right after the fixture's own. A
    /// test that removes the first mid-run still leaves a `wine` for lookups
    /// by name, whether or not the host has one, while a runner already
    /// resolved to the first can no longer start.
    pub fn path_with_spare_wine(&self) -> OsString {
        let spare = self.root.path().join("bin-spare");
        fs::create_dir_all(&spare).unwrap();
        write_script(spare.join("wine"), FAKE_WINE);
        let mut dirs: Vec<PathBuf> = std::env::split_paths(&self.path_var).collect();
        dirs.insert(1, spare);
        std::env::join_paths(dirs).unwrap()
    }

    /// `wineo_at_home` talking to a fake release catalog instead of GitHub.
    pub fn releases_command(&self, api: &releases_api::ReleasesApi) -> Command {
        let mut command = self.wineo_at_home();
        command.env("WINEO_TEST_RELEASES_API", &api.base);
        command
    }

    /// `wineo_at_home` talking to a fake GOG instead of the real one.
    pub fn gog_command(&self, api: &gog_api::GogApi) -> Command {
        let mut command = self.wineo_at_home();
        command.env("WINEO_TEST_GOG_API", &api.base);
        command
    }

    /// Runs wineo at home against a fake GOG.
    pub fn gog(&self, api: &gog_api::GogApi, args: &[&str]) -> Output {
        gog_api::checked(
            self.gog_command(api)
                .args(args)
                .output()
                .expect("wineo should start"),
        )
    }

    pub fn run_at_home(&self, args: &[&str]) -> Output {
        self.wineo_at_home()
            .args(args)
            .output()
            .expect("wineo should start")
    }

    /// A launcher's folder of builds under the fixture's home.
    pub fn external_dir(&self, launcher: &str) -> PathBuf {
        let root = self.root.path();
        match launcher {
            "steam" => root.join(".local/share/Steam/compatibilitytools.d"),
            // The XDG config folder is inside the fixture, and Heroic only
            // counts once it has written its config.
            "heroic-proton" => root.join("config/heroic/tools/proton"),
            "heroic-wine" => root.join("config/heroic/tools/wine"),
            "lutris" => root.join("data/lutris/runners/wine"),
            other => panic!("no folder for {other}"),
        }
    }

    /// A Proton build in a launcher's folder, with the `version` file wineo
    /// compares same-named builds by.
    pub fn install_external_proton(&self, launcher: &str, name: &str, version: &str) {
        let dir = self.external_dir(launcher).join(name);
        fs::create_dir_all(dir.join("files/bin")).unwrap();
        let script = |path: PathBuf| {
            write_script(&path, "#!/bin/sh\nexit 0\n");
        };
        script(dir.join("proton"));
        script(dir.join("files/bin/wine"));
        script(dir.join("files/bin/wineserver"));
        fs::write(dir.join("version"), format!("1717451631 {version}\n")).unwrap();
        if launcher.starts_with("heroic") {
            fs::write(self.root.path().join("config/heroic/config.json"), "{}").unwrap();
        }
    }

    /// A wine build in a launcher's folder, made of the fake wine scripts.
    pub fn install_external_wine(&self, launcher: &str, name: &str) {
        let dir = self.external_dir(launcher).join(name);
        fs::create_dir_all(dir.join("bin")).unwrap();
        for file in ["wine", "wineserver"] {
            write_script(
                dir.join("bin").join(file),
                fs::read(self.root.path().join("bin").join(file)).unwrap(),
            );
        }
        if launcher.starts_with("heroic") {
            fs::write(self.root.path().join("config/heroic/config.json"), "{}").unwrap();
        }
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.wineo()
            .args(args)
            .output()
            .expect("wineo should start")
    }

    /// Installs the same fakes as a drop-in runner instead of putting them on
    /// PATH, so a test can prove resolution reaches the supervisor.
    pub fn install_runner(&self, name: &str) {
        let bin = self.data_dir().join("runners").join(name).join("bin");
        fs::create_dir_all(&bin).unwrap();
        for (file, script) in [("wine", FAKE_WINE), ("wineserver", FAKE_WINESERVER)] {
            let path = bin.join(file);
            write_script(&path, script);
        }
    }

    /// A DXVK or vkd3d build of stub DLLs, extracted into its drop-in root.
    /// The DLL bodies name where they came from, so a test can tell an
    /// installed file from what it replaced.
    pub fn install_build(&self, component: &str, name: &str, dirs: &[&str]) {
        let marker = if component == "dxvk" {
            "dxgi.dll"
        } else {
            "d3d12.dll"
        };
        let dir = self.data_dir().join(component).join(name);
        for arch in dirs {
            let arch = dir.join(arch);
            fs::create_dir_all(&arch).unwrap();
            for dll in [marker, "d3d11.dll"] {
                fs::write(arch.join(dll), format!("{name}/{arch:?}")).unwrap();
            }
        }
    }

    pub fn write_template(&self, name: &str, text: &str) {
        let dir = self.config_dir().join("templates");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{name}.toml")), text).unwrap();
    }

    pub fn created_config(&self, name: &str) -> String {
        fs::read_to_string(self.config_dir().join(format!("environments/{name}.toml")))
            .unwrap_or_default()
    }

    pub fn system32(&self, name: &str) -> PathBuf {
        self.root
            .path()
            .join("prefixes")
            .join(name)
            .join("drive_c/windows/system32")
    }

    pub fn manifest(&self, name: &str) -> String {
        fs::read_to_string(
            self.root
                .path()
                .join("prefixes")
                .join(name)
                .join(".wineo-components.toml"),
        )
        .unwrap_or_default()
    }

    pub fn reg_log(&self, name: &str) -> String {
        fs::read_to_string(self.root.path().join("prefixes").join(name).join("reg.log"))
            .unwrap_or_default()
    }

    /// A Proton runner: umu only needs the `proton` script to be there, and
    /// wineo reads the name out of the `version` file beside it.
    pub fn install_proton(&self, name: &str) {
        let dir = self.data_dir().join("runners").join(name);
        fs::create_dir_all(&dir).unwrap();
        let proton = dir.join("proton");
        write_script(&proton, "#!/bin/sh\nexit 0\n");
        fs::write(dir.join("version"), format!("1717451631 {name}\n")).unwrap();
        fs::create_dir_all(dir.join("files/bin")).unwrap();
        for exe in ["wine", "wineserver"] {
            let path = dir.join("files/bin").join(exe);
            write_script(&path, "#!/bin/sh\nexit 0\n");
        }
    }

    /// wineo with the fakes off PATH entirely, so anything that still reaches
    /// for the system wine fails loudly instead of quietly working.
    pub fn wineo_without_fakes(&self) -> Command {
        let mut command = self.wineo();
        command.env("PATH", std::env::var_os("PATH").unwrap_or_default());
        command
    }

    /// wineo with the fakes on PATH but nothing else, so a test can prove a
    /// command does not need gamemoderun or winetricks installed.
    pub fn run_sandboxed(&self, args: &[&str]) -> Output {
        self.wineo()
            .env("PATH", &self.sandbox)
            .args(args)
            .output()
            .expect("wineo should start")
    }

    pub fn run_without_gamemode(&self, args: &[&str]) -> Output {
        self.run_sandboxed(args)
    }

    pub fn run_without_fakes(&self, args: &[&str]) -> Output {
        self.wineo_without_fakes()
            .args(args)
            .output()
            .expect("wineo should start")
    }

    /// Writes an environment config with a fake prefix.
    pub fn environment(&self, name: &str, targets: &str) {
        self.environment_with_runner(name, "wine", targets);
    }

    pub fn environment_with_runner(&self, name: &str, runner: &str, targets: &str) {
        let prefix = self.root.path().join("prefixes").join(name);
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        // A win64 prefix, so both architectures have somewhere to go.
        fs::create_dir_all(prefix.join("drive_c/windows/system32")).unwrap();
        fs::create_dir_all(prefix.join("drive_c/windows/syswow64")).unwrap();
        fs::write(
            prefix.join("system.reg"),
            "WINE REGISTRY Version 2\n\n#arch=win64\n",
        )
        .unwrap();
        // CrossOver's prefix is a bottle, as the fake cxbottle makes one.
        if runner.starts_with("crossover") {
            write_bottle_conf(&prefix, name);
        }
        let config = self.config_dir().join(format!("environments/{name}.toml"));
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(
            config,
            format!(
                "prefix = \"{}\"\nrunner = \"{runner}\"\narch = \"win64\"\n\n{targets}",
                prefix.display()
            ),
        )
        .unwrap();
    }

    /// A Proton environment: its configured prefix is the compatdata directory
    /// and the wine prefix sits in `pfx/` inside it.
    pub fn proton_environment(&self, name: &str, runner: &str, targets: &str) {
        let prefix = self.root.path().join("prefixes").join(name);
        let pfx = prefix.join("pfx");
        fs::create_dir_all(pfx.join("drive_c")).unwrap();
        fs::create_dir_all(pfx.join("dosdevices")).unwrap();
        symlink("../drive_c", pfx.join("dosdevices/c:")).unwrap();
        fs::write(
            pfx.join("system.reg"),
            "WINE REGISTRY Version 2\n\n#arch=win64\n",
        )
        .unwrap();
        let config = self.config_dir().join(format!("environments/{name}.toml"));
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(
            config,
            format!(
                "prefix = \"{}\"\nrunner = \"{runner}\"\narch = \"win64\"\n\n{targets}",
                prefix.display()
            ),
        )
        .unwrap();
    }

    pub fn global_config(&self, text: &str) {
        let path = self.config_dir().join("config.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Where wineo looks for files in this fixture, for writing what only
    /// core can, like GOG folder state.
    pub fn paths(&self) -> wineo_core::paths::Paths {
        let root = self.root.path();
        wineo_core::paths::Paths::from_lookup(wineo_dirs::lookup(root, &root.join("home"))).unwrap()
    }

    /// Writes a GOG folder state for `folder` with a committed game, owned
    /// by `owner`, and with a journal when `mid_update`.
    pub fn gog_folder(&self, folder: &Path, owner: Option<&str>, gog_id: u64, mid_update: bool) {
        use wineo_core::gog::folder::{
            Committed, FolderLock, FolderState, Journal, JournalKind, Platform, Target, Track,
        };
        let target = Target {
            gog_id,
            platform: Platform::Linux,
            language: "en-US".to_owned(),
            track: Track::Installer,
            products: Vec::new(),
        };
        let state = FolderState {
            device: fs::metadata(folder).ok().map(|meta| {
                use std::os::unix::fs::MetadataExt;
                meta.dev()
            }),
            committed: Some(Committed {
                source: None,
                gog_id,
                platform: target.platform,
                language: target.language.clone(),
                track: target.track,
                products: Vec::new(),
                files: Vec::new(),
            }),
            journal: mid_update.then(|| Journal {
                operation: "op".to_owned(),
                kind: JournalKind::Update,
                target,
                packages: Vec::new(),
                attempted: Vec::new(),
            }),
            ..FolderState::new(folder.to_owned(), owner.map(str::to_owned))
        };
        FolderLock::exclusive(&self.paths(), folder, &|| false)
            .unwrap()
            .write(&state)
            .unwrap();
    }

    /// The GOG folder state for `folder`, if any.
    pub fn gog_state(&self, folder: &Path) -> Option<wineo_core::gog::folder::FolderState> {
        wineo_core::gog::folder::FolderLock::shared(&self.paths(), folder, &|| false)
            .unwrap()
            .read()
            .unwrap()
    }

    pub fn config_dir(&self) -> PathBuf {
        wineo_dirs::config_dir(self.root.path())
    }

    /// `path` as `wineo` prints it. On macOS its HOME is the fixture's root,
    /// so a path under the root reads from `~`.
    pub fn shown(&self, path: &Path) -> String {
        match path.strip_prefix(self.root.path()) {
            Ok(rest) if cfg!(target_os = "macos") => format!("~/{}", rest.display()),
            _ => path.display().to_string(),
        }
    }

    pub fn data_dir(&self) -> PathBuf {
        wineo_dirs::data_dir(self.root.path())
    }

    pub fn state_dir(&self) -> PathBuf {
        wineo_dirs::state_dir(self.root.path())
    }

    pub fn cache_dir(&self) -> PathBuf {
        wineo_dirs::cache_dir(self.root.path())
    }

    pub fn runtime(&self, name: &str) -> Runtime {
        Runtime::at(self.state_dir().join(name))
    }

    pub fn state(&self, name: &str) -> String {
        fs::read_to_string(self.runtime(name).dir().join("state.toml")).unwrap_or_default()
    }

    /// Waits for a run to end with `status`. The supervisor writes the final
    /// state before it appends the play log and releases the run lock, so
    /// the state alone doesn't mean `status` or the log has caught up.
    pub fn wait_for_run_end(&self, name: &str, status: &str) {
        let wanted = format!("status = \"{status}\"");
        let deadline = Instant::now() + WAIT_LIMIT;
        while !(self.state(name).contains(&wanted) && !self.runtime(name).is_running().unwrap()) {
            // A run that ended some other way never matches, so show how it ended.
            assert!(
                Instant::now() < deadline,
                "timed out waiting for the run to end with {status}\nstate:\n{}\nlog:\n{}",
                self.state(name),
                self.log(name)
            );
            thread::sleep(WAIT_POLL);
        }
    }

    pub fn log(&self, name: &str) -> String {
        fs::read_to_string(self.runtime(name).log_path()).unwrap_or_default()
    }

    pub fn stats_log(&self, name: &str) -> PathBuf {
        self.data_dir().join("stats").join(format!("{name}.jsonl"))
    }

    pub fn write_stats_log(&self, name: &str, text: &str) {
        let path = self.stats_log(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn read_stats_log(&self, name: &str) -> String {
        fs::read_to_string(self.stats_log(name)).unwrap_or_default()
    }

    pub fn fake_program_running(&self, name: &str) -> bool {
        self.root
            .path()
            .join("prefixes")
            .join(name)
            .join("fake-pids")
            .exists()
    }

    /// Whether anything in the process group the last run recorded still
    /// runs. The only way to tell for a program killed outright, which leaves
    /// no pid file. Panics when the run recorded no group.
    pub fn run_group_alive(&self, name: &str) -> bool {
        let state = self.state(name);
        let group = state
            .lines()
            .find_map(|line| line.strip_prefix("group = "))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .unwrap_or_else(|| panic!("the run of {name} recorded no group: {state:?}"));
        test_script::group_running(group)
    }
}

impl Fixture {
    /// A state dir left behind by an environment that no longer exists.
    pub fn stray_state(&self, name: &str) -> PathBuf {
        let dir = self.state_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("output.log"), "old run\n").unwrap();
        dir
    }

    /// A desktop entry wineo wrote for an environment that no longer exists.
    pub fn stray_entry(&self, name: &str) -> PathBuf {
        let dir = self.root.path().join("data/applications");
        fs::create_dir_all(&dir).unwrap();
        let entry = dir.join(format!("wineo-{name}-{name}.desktop"));
        fs::write(
            &entry,
            format!(
                "[Desktop Entry]\nName={name}\nX-Wineo-Environment={name}\nX-Wineo-Target={name}\n"
            ),
        )
        .unwrap();
        entry
    }
}

impl Drop for Fixture {
    /// A failed assertion must not leave supervisors or fake programs running.
    fn drop(&mut self) {
        // A CrossOver environment's stop needs the fake app to reach its bottle.
        let app = self.root.path().join("CrossOver.app");
        if let Ok(entries) = fs::read_dir(self.config_dir().join("environments")) {
            for entry in entries.flatten() {
                if let Some(name) = entry.path().file_stem().and_then(|stem| stem.to_str()) {
                    let mut stop = self.wineo();
                    if !self.inherit_crossover && app.is_dir() {
                        stop.env(CROSSOVER_SWITCH, &app);
                    }
                    let _ = stop
                        .args(["stop", "--force", name])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
        }
        // A stop by name can't reach an environment whose config is gone.
        kill_fake_programs(self.root.path());
    }
}

pub fn find_on_path(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

pub fn trash_id(output: &Output) -> String {
    stdout(output)
        .lines()
        .find_map(|line| line.strip_prefix("Restore with: wineo restore "))
        .expect("removal should print a restore command")
        .to_owned()
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[track_caller]
pub fn assert_success(output: &Output) {
    assert!(output.status.success(), "{}", stderr(output));
}

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const WAIT_POLL: Duration = Duration::from_millis(50);

pub fn wait_for(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(WAIT_POLL);
    }
}

/// The writing end of a pipe nobody reads, so a write to it fails.
///
/// Dropping the reader isn't enough by itself: a child another test forks in
/// between holds a copy of it until it execs.
pub fn closed_pipe() -> PipeWriter {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    wait_for_no_reader(&writer, Duration::from_secs(10));
    writer
}

/// Writes a byte every few milliseconds until a write says nobody reads the
/// pipe any more. Once that's so, no later fork can bring a reader back.
pub fn wait_for_no_reader(mut writer: &PipeWriter, limit: Duration) {
    let deadline = Instant::now() + limit;
    loop {
        match writer.write_all(b".") {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::BrokenPipe => return,
            Err(error) => panic!("writing to the pipe: {error}"),
        }
        assert!(Instant::now() < deadline, "something still reads the pipe");
        thread::sleep(Duration::from_millis(5));
    }
}

pub fn heroic_library(f: &Fixture, prefix: &std::path::Path) -> std::path::PathBuf {
    let config = f.root.path().join("heroic");
    fs::create_dir_all(config.join("sideload_apps")).unwrap();
    fs::create_dir_all(config.join("GamesConfig")).unwrap();
    let exe = prefix.join("drive_c/Games/Game.exe");
    fs::write(&exe, "game executable").unwrap();
    fs::write(
        config.join("config.json"),
        format!(
            r#"{{"defaultSettings":{{"winePrefix":"{}","wineVersion":{{"type":"wine","name":"System","bin":"wine"}}}}}}"#,
            prefix.display()
        ),
    )
    .unwrap();
    let entries: Vec<_> = [("a", "Alpha"), ("b", "Beta")]
        .into_iter()
        .map(|(id, title)| {
            fs::write(config.join(format!("GamesConfig/{id}.json")), format!(r#"{{"{id}":{{}}}}"#)).unwrap();
            format!(r#"{{"app_name":"{id}","title":"{title}","runner":"sideload","install":{{"platform":"Windows","executable":"{}"}}}}"#, exe.display())
        })
        .collect();
    fs::write(
        config.join("sideload_apps/library.json"),
        format!(r#"{{"games":[{}]}}"#, entries.join(",")),
    )
    .unwrap();
    config
}

/// The `cxbottle.conf` CrossOver writes for a new arm64 bottle, for tests
/// that make a bottle without the fake `cxbottle`.
pub fn write_bottle_conf(bottle: &Path, name: &str) {
    fs::write(
        bottle.join("cxbottle.conf"),
        format!(
            "[Bottle]\n\"BottleID\" = \"test-{name}\"\n\"Description\" = \"wineo: {name}\"\n\"WineArch\" = \"arm64\"\n\"Preview\" = \"1\"\n\"MenuMode\" = \"ignore\"\n\"AssocMode\" = \"ignore\"\n"
        ),
    )
    .unwrap();
}
