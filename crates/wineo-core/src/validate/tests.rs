use crate::test_script::write_script;
use std::ffi::OsString;
use std::os::unix::fs::symlink;

use jiff::Timestamp;

use super::*;
use crate::runtime::{OperationState, RunMode, RunState, RunStatus};

fn apply(
    paths: &Paths,
    fix: &Fix,
    download: impl FnOnce(Component, Option<&str>) -> anyhow::Result<()>,
) -> anyhow::Result<Vec<Note>> {
    super::apply(
        paths,
        fix,
        &crate::cancel::Token::new(),
        winetricks::EnsureOutput::Stderr,
        |_| {},
        download,
    )
}

#[test]
fn report_fixes_deduplicates_shared_downloads_in_problem_order() {
    let download = Fix::Download {
        component: Component::Dxvk,
        version: Some("2.7".to_owned()),
    };
    let cleanup = Fix::RemoveStateDir {
        environment: "oldgame".to_owned(),
    };
    let other = Fix::Download {
        component: Component::Dxvk,
        version: Some("2.6".to_owned()),
    };
    let report = Report {
        problems: [
            Some(download.clone()),
            None,
            Some(cleanup.clone()),
            Some(download.clone()),
            Some(other.clone()),
            Some(cleanup.clone()),
        ]
        .into_iter()
        .map(|fix| Problem::new(Code::BuildMissing, None, Text::plain("problem"), fix))
        .collect(),
        ..Report::default()
    };
    assert_eq!(report.fixes(), [download, cleanup, other]);
    assert!(Report::default().fixes().is_empty());
}

#[test]
fn a_winetricks_fix_with_log_output_reports_progress() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    fs::create_dir(&bin).unwrap();
    executable(
        &bin.join("winetricks"),
        "#!/bin/sh\nfor verb in \"$@\"; do\n  case \"$verb\" in -q) ;; *) echo \"Executing w_do_call $verb\" >&2 ;; esac\ndone\n",
    );
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "validate::tests::winetricks_fix_log_child",
            "--nocapture",
        ])
        .env("WINEO_VALIDATE_LOG_TEST", "1")
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn winetricks_fix_log_child() {
    if std::env::var_os("WINEO_VALIDATE_LOG_TEST").is_none() {
        return;
    }
    let f = Fixture::new();
    f.wine("game", "winetricks = ['corefonts', 'gdiplus']\n");
    f.global("");
    let log = f.root.join("install.log");
    fs::write(&log, "stale output\n").unwrap();
    let mut started = 0;
    let mut steps = Vec::new();
    let mut lines = Vec::new();
    super::apply(
        &f.paths,
        &Fix::InstallWinetricks {
            environment: "game".to_owned(),
        },
        &crate::cancel::Token::new(),
        winetricks::EnsureOutput::Log(&log),
        |event| match event {
            winetricks::WinetricksEvent::LogStarted => {
                started += 1;
                assert!(!fs::read_to_string(&log).unwrap().contains("stale output"));
            }
            winetricks::WinetricksEvent::Progress(step) => {
                assert_eq!(started, 1);
                steps.push(step);
            }
            winetricks::WinetricksEvent::OutputLine(line) => {
                assert_eq!(started, 1);
                lines.push(line);
            }
            _ => {}
        },
        no_download,
    )
    .unwrap();
    assert_eq!(started, 1);
    assert_eq!(
        steps,
        [
            winetricks::Step {
                verb: "corefonts".to_owned(),
                position: 1,
                total: 2
            },
            winetricks::Step {
                verb: "gdiplus".to_owned(),
                position: 2,
                total: 2
            },
        ]
    );
    assert_eq!(
        lines,
        [
            "Executing w_do_call corefonts",
            "Executing w_do_call gdiplus"
        ]
    );
    assert_eq!(
        fs::read_to_string(log).unwrap(),
        "Executing w_do_call corefonts\nExecuting w_do_call gdiplus\n"
    );
}

const HEALTHY: &str = "[targets.game]\nexe = 'C:\\Game\\game.exe'\n";

struct Fixture {
    _root: tempfile::TempDir,
    root: PathBuf,
    paths: Paths,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let paths = Self::xdg(&root, None);
        let fixture = Self {
            _root: dir,
            root,
            paths,
        };
        fixture.runner("fake");
        fixture
    }

    fn xdg(root: &Path, portable: Option<&Path>) -> Paths {
        let root = root.to_owned();
        Paths::select(
            move |key| {
                let path = match key {
                    "HOME" => root.clone(),
                    "XDG_CONFIG_HOME" => root.join("config"),
                    "XDG_DATA_HOME" => root.join("data"),
                    "XDG_STATE_HOME" => root.join("state"),
                    _ => return None,
                };
                Some(OsString::from(path.as_os_str()))
            },
            portable,
        )
        .unwrap()
    }

    /// A wine build of stub scripts, enough to resolve without wine.
    fn runner(&self, name: &str) {
        let bin = self.paths.default_runner_root().join(name).join("bin");
        fs::create_dir_all(&bin).unwrap();
        for program in ["wine", "wineserver"] {
            executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
        }
    }

    fn prefix_dir(&self, name: &str) -> PathBuf {
        self.paths.default_prefix_root().join(name)
    }

    /// A wine prefix holding `C:\Game\game.exe`.
    fn prefix(&self, name: &str) -> PathBuf {
        let prefix = self.prefix_dir(name);
        fs::create_dir_all(prefix.join("drive_c/Game")).unwrap();
        fs::create_dir_all(prefix.join("dosdevices")).unwrap();
        fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
        let _ = symlink("../drive_c", prefix.join("dosdevices/c:"));
        fs::write(prefix.join("drive_c/Game/game.exe"), b"").unwrap();
        prefix
    }

    fn write_config(&self, name: &str, text: &str) {
        let path = self.paths.environment_config(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A Wine environment on the fake runner, its prefix built.
    fn wine(&self, name: &str, rest: &str) {
        self.prefix(name);
        self.wine_at(name, &self.prefix_dir(name), rest);
    }

    fn wine_at(&self, name: &str, prefix: &Path, rest: &str) {
        self.write_config(
            name,
            &format!(
                "prefix = '{}'\nrunner = 'fake'\narch = 'win64'\n{rest}",
                prefix.display()
            ),
        );
    }

    fn native(&self, name: &str, targets: &str) {
        self.write_config(name, &format!("kind = 'native'\n{targets}"));
    }

    fn proxied(&self, name: &str, app_id: &str, desktop: bool) {
        self.write_config(
            name,
            &format!(
                "kind = 'proxied'\nlauncher = 'steam'\napp_id = '{app_id}'\ndesktop = {desktop}\n"
            ),
        );
    }

    fn steam_root(&self) -> PathBuf {
        let root = self.root.join(".local/share/Steam");
        fs::create_dir_all(root.join("steamapps")).unwrap();
        root
    }

    fn steam_manifest(&self, app_id: &str, text: &str) {
        let path = self
            .steam_root()
            .join("steamapps")
            .join(format!("appmanifest_{app_id}.acf"));
        fs::write(path, text).unwrap();
    }

    fn global(&self, text: &str) {
        let path = self.paths.global_config();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn template(&self, name: &str, text: &str) {
        let dir = self.paths.templates_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{name}.toml")), text).unwrap();
    }

    fn check(&self) -> Report {
        check_all(&self.paths).unwrap()
    }

    fn codes(&self) -> Vec<Code> {
        codes(&self.check())
    }

    fn only(&self, code: Code) -> Problem {
        let report = self.check();
        let found: Vec<&Problem> = report.problems.iter().filter(|p| p.code == code).collect();
        assert_eq!(found.len(), 1, "{:#?}", report.problems);
        found[0].clone()
    }

    /// A run whose owner died, in a group that is gone.
    fn lost_run(&self, name: &str) {
        let mut run = RunState::running(
            RunMode::Detached,
            "game".to_owned(),
            4242,
            Some(4242),
            &Default::default(),
        );
        run.native = true;
        run.boot_id = Some("an-earlier-boot".to_owned());
        run.leader_start = Some(1);
        Runtime::new(&self.paths, name).write_state(&run).unwrap();
    }

    fn unresolved_installer(&self, name: &str, group: Option<u32>) {
        let runner = Runners::at(self.paths.default_runner_root())
            .resolve("fake")
            .unwrap();
        let state = OperationState {
            operation: Operation::Install,
            program: "setup.exe".to_owned(),
            runner,
            prefix: self.prefix_dir(name),
            pid: group,
            group,
            boot_id: Some("an-earlier-boot".to_owned()),
            leader_start: Some(1),
            started_at: Timestamp::now(),
        };
        Runtime::new(&self.paths, name)
            .write_operation(&state)
            .unwrap();
    }

    fn art_dir(&self, name: &str) -> PathBuf {
        self.paths.art_dir(name)
    }

    fn stats_log(&self, name: &str) -> PathBuf {
        self.paths.stats_log(name)
    }

    #[cfg(target_os = "linux")]
    fn stray_entry(&self, environment: &str, target: &str) -> (PathBuf, PathBuf) {
        let entry = self
            .paths
            .applications_dir()
            .join(format!("wineo-{environment}-{target}.desktop"));
        fs::create_dir_all(entry.parent().unwrap()).unwrap();
        fs::write(
                &entry,
                format!(
                    "[Desktop Entry]\nName={target}\nX-Wineo-Environment={environment}\nX-Wineo-Target={target}\n"
                ),
            )
            .unwrap();
        let icon = self.paths.icons_dir().join(format!(
            "hicolor/256x256/apps/wineo-{environment}-{target}.png"
        ));
        fs::create_dir_all(icon.parent().unwrap()).unwrap();
        fs::write(&icon, b"png").unwrap();
        (entry, icon)
    }

    /// Every config file a user writes, with its bytes.
    fn user_configs(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        for dir in [self.paths.environments_dir(), self.paths.templates_dir()] {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                files.push((entry.path(), fs::read(entry.path()).unwrap()));
            }
        }
        if let Ok(bytes) = fs::read(self.paths.global_config()) {
            files.push((self.paths.global_config(), bytes));
        }
        files.sort();
        files
    }
}

fn executable(path: &Path, content: &str) {
    write_script(path, content);
}

fn codes(report: &Report) -> Vec<Code> {
    report.problems.iter().map(|problem| problem.code).collect()
}

fn no_download(_: Component, _: Option<&str>) -> anyhow::Result<()> {
    panic!("nothing should be downloaded")
}

fn fix(problem: &Problem) -> &Fix {
    problem.fix.as_ref().expect("a fix is offered")
}

#[test]
fn a_healthy_setup_has_no_problems() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    let tool = f.root.join("tool");
    executable(&tool, "#!/bin/sh\n");
    f.native(
        "tool",
        &format!("[targets.tool]\nexe = '{}'\n", tool.display()),
    );
    f.template("mine", "runner = 'fake'\ngamemode = false\n");

    let report = f.check();
    assert_eq!(report.problems, []);
    assert_eq!(report.environments, ["game", "tool"]);
    assert_eq!(report.templates, ["mine"]);
    assert_eq!((report.errors(), report.warnings()), (0, 0));
}

#[test]
fn a_bad_gog_language_is_a_global_config_error() {
    let f = Fixture::new();
    f.global("[gog]\nlanguage = \"english\"\n");
    assert_eq!(f.codes(), [Code::GlobalConfigInvalid]);
    f.global("[defaults]\ngames_root = \"~/Library\"\n[gog]\nlanguage = \"de-AT\"\n");
    assert_eq!(f.codes(), []);
}

/// The config folder as messages show it, with the fixture's root as home.
fn tilde_config() -> String {
    crate::test_dirs::config_dir(Path::new("~"))
        .display()
        .to_string()
}

#[test]
fn a_broken_global_config_is_an_error_and_the_rest_is_still_checked() {
    let f = Fixture::new();
    f.wine("game", "[targets.game]\nexe = 'C:\\Game\\missing.exe'\n");
    f.global("stop_timeuot = 3\n");
    assert_eq!(f.codes(), [Code::GlobalConfigInvalid, Code::ExeMissing]);
    let problem = f.only(Code::GlobalConfigInvalid);
    assert!(
        problem
            .message
            .to_string()
            .starts_with(&format!("invalid config {}/config.toml: ", tilde_config())),
        "{}",
        problem.message
    );
    assert_eq!(problem.environment, None);
    assert_eq!(problem.level, Level::Error);
    assert!(
        problem.message.to_string().contains("stop_timeuot"),
        "{}",
        problem.message
    );

    f.global("schema_version = 99\n");
    let problem = f.only(Code::GlobalConfigInvalid);
    assert!(
        problem
            .message
            .to_string()
            .contains("unsupported schema_version 99")
    );
}

#[test]
fn templates_are_parsed_and_their_picks_resolved() {
    let f = Fixture::new();
    f.template("broken", "prefix = '/x'\n");
    f.template("typo", "runer = 'fake'\n");
    f.template("gone", "runner = 'nope'\n");
    f.template("nodxvk", "runner = 'fake'\ndxvk = 'latest'\n");
    let report = f.check();
    assert_eq!(
        codes(&report),
        [
            Code::TemplateInvalid,
            Code::TemplateUnresolved,
            Code::TemplateUnresolved,
            Code::TemplateInvalid,
        ]
    );
    assert_eq!(report.errors(), 2);
    assert_eq!(report.warnings(), 2);
    assert!(
        report.problems[1]
            .message
            .to_string()
            .starts_with("template gone: ")
    );
    assert_eq!(report.problems[1].template.as_deref(), Some("gone"));
    assert_eq!(report.problems[3].template.as_deref(), Some("typo"));
    assert!(
        report.problems[2]
            .message
            .to_string()
            .starts_with("template nodxvk: ")
    );
    // The shipped template isn't the user's to fix.
    assert_eq!(report.templates, ["broken", "gone", "nodxvk", "typo"]);
}

#[test]
fn a_config_that_fails_to_parse_skips_its_other_checks() {
    let f = Fixture::new();
    f.wine("game", "prefx = 1\n[targets.a]\nexe = '/missing'\n");
    f.lost_run("game");
    let problem = f.only(Code::EnvironmentConfigInvalid);
    assert_eq!(f.codes(), [Code::EnvironmentConfigInvalid]);
    assert_eq!(problem.environment.as_deref(), Some("game"));
    assert!(problem.message.to_string().contains("prefx"));
}

#[test]
fn an_interrupted_restore_is_an_error_and_skips_the_rest() {
    let f = Fixture::new();
    f.wine("game", "prefx = 1\n");
    let marker = f.paths.restore_marker("game");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(&marker, "").unwrap();
    assert_eq!(f.codes(), [Code::SnapshotRestoreInterrupted]);
    let problem = f.only(Code::SnapshotRestoreInterrupted);
    assert!(
        problem
            .message
            .to_string()
            .contains("wineo snapshot recover game")
    );
    assert_eq!(
        problem.message,
        "a snapshot restore was interrupted. Recover it with `wineo snapshot recover game`. Invalid recovery marker: EOF while parsing a value at line 1 column 0"
    );
    assert_eq!(problem.fix, None);
}

#[test]
fn a_well_formed_restore_marker_offers_only_explicit_recovery() {
    use std::os::unix::fs::MetadataExt;

    let f = Fixture::new();
    f.wine("game", HEALTHY);
    let prefix = f.prefix_dir("game");
    let metadata = fs::metadata(&prefix).unwrap();
    let marker = f.paths.restore_marker("game");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    let saved_config = fs::read_to_string(f.paths.environment_config("game")).unwrap();
    let contents = serde_json::json!({
        "version": 1,
        "environment": "game",
        "prefix": prefix,
        "staging": prefix.parent().unwrap().join(".wineo-restore-test"),
        "old_directory": { "device": metadata.dev(), "inode": metadata.ino() },
        "old_fingerprint": crate::import::fingerprint(&prefix).unwrap(),
        "old_config": saved_config,
    });
    fs::write(&marker, serde_json::to_vec(&contents).unwrap()).unwrap();
    let problem = f.only(Code::SnapshotRestoreInterrupted);
    assert_eq!(
        problem.message,
        "a snapshot restore was interrupted. Recover it with `wineo snapshot recover game`"
    );
    let wanted = Fix::RecoverSnapshot {
        environment: "game".to_owned(),
    };
    assert_eq!(problem.fix, Some(wanted.clone()));
    assert_eq!(
        wanted.label().to_string(),
        "Roll back game's interrupted snapshot restore"
    );
    assert!(!wanted.is_batch_safe());
    let report = check_environment(&f.paths, "game").unwrap();
    assert!(report.fixes().is_empty());
    assert!(apply(&f.paths, &wanted, no_download).is_err());
    assert!(marker.exists());
}

#[test]
fn a_runner_that_does_not_resolve_is_an_error_with_a_hint() {
    let f = Fixture::new();
    f.prefix("game");
    f.write_config(
        "game",
        &format!(
            "prefix = '{}'\nrunner = 'nope'\narch = 'win64'\n{HEALTHY}",
            f.prefix_dir("game").display()
        ),
    );
    let problem = f.only(Code::RunnerMissing);
    assert_eq!(problem.level, Level::Error);
    assert_eq!(problem.area, Area::Wine);
    assert_eq!(problem.fix, None);
    assert!(
        problem
            .message
            .to_string()
            .contains("wineo runners download")
    );
    // The prefix is still there to check `C:\` paths against.
    assert_eq!(f.codes(), [Code::RunnerMissing]);
}

// On macOS the names look for the real apps, which may be there.
#[cfg(target_os = "linux")]
#[test]
fn a_crossover_runner_has_no_download_hint() {
    for runner in crate::crossover::NAMES {
        let f = Fixture::new();
        f.prefix("game");
        f.write_config(
            "game",
            &format!(
                "prefix = '{}'\nrunner = '{runner}'\narch = 'win64'\n{HEALTHY}",
                f.prefix_dir("game").display()
            ),
        );
        let message = f.only(Code::RunnerMissing).message;
        assert!(message.to_string().contains(runner), "{message}");
        assert!(!message.to_string().contains("download"), "{message}");
    }
}

#[test]
fn a_build_that_does_not_resolve_offers_a_download() {
    let f = Fixture::new();
    f.wine(
        "game",
        &format!("dxvk = 'latest'\nvkd3d = 'vkd3d-proton-2.14'\n{HEALTHY}"),
    );
    let report = f.check();
    assert_eq!(codes(&report), [Code::BuildMissing, Code::BuildMissing]);
    assert_eq!(
        report.problems[0].fix,
        Some(Fix::Download {
            component: Component::Dxvk,
            version: None,
        })
    );
    assert_eq!(
        report.problems[1].fix,
        Some(Fix::Download {
            component: Component::Vkd3d,
            version: Some("vkd3d-proton-2.14".to_owned()),
        })
    );
    assert_eq!(
        fix(&report.problems[0]).label().to_string(),
        "Download the latest DXVK"
    );
}

#[test]
fn the_download_fix_passes_the_pin_and_skips_a_build_already_there() {
    let f = Fixture::new();
    let wanted = Fix::Download {
        component: Component::Dxvk,
        version: Some("dxvk-2.7".to_owned()),
    };
    let mut asked = None;
    apply(&f.paths, &wanted, |component, version| {
        asked = Some((component, version.map(str::to_owned)));
        Ok(())
    })
    .unwrap();
    assert_eq!(asked, Some((Component::Dxvk, Some("dxvk-2.7".to_owned()))));

    let build = f.paths.default_dxvk_root().join("dxvk-2.7");
    for arch in ["x64", "x32"] {
        fs::create_dir_all(build.join(arch)).unwrap();
        fs::write(build.join(arch).join("dxgi.dll"), b"").unwrap();
    }
    apply(&f.paths, &wanted, no_download).unwrap();
}

#[test]
fn a_missing_prefix_start_would_build_is_a_warning_and_skips_windows_paths() {
    let f = Fixture::new();
    f.wine_at(
        "game",
        &f.prefix_dir("game"),
        "[targets.game]\nexe = 'C:\\Game\\missing.exe'\n",
    );
    let problem = f.only(Code::PrefixMissing);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(f.codes(), [Code::PrefixMissing]);
}

#[test]
fn a_prefix_start_would_refuse_is_an_error() {
    let f = Fixture::new();
    let full = f.root.join("full");
    fs::create_dir_all(&full).unwrap();
    fs::write(full.join("notes.txt"), "mine").unwrap();
    f.wine_at("full", &full, HEALTHY);

    let proton = f.prefix_dir("proton");
    fs::create_dir_all(proton.join("pfx")).unwrap();
    fs::write(proton.join("pfx/system.reg"), "").unwrap();
    f.wine_at("proton", &proton, HEALTHY);

    let empty = f.root.join("mnt/empty");
    fs::create_dir_all(&empty).unwrap();
    f.wine_at("empty", &empty, "");

    let report = f.check();
    assert_eq!(
        codes(&report),
        [
            Code::PrefixRefused,
            Code::PrefixRefused,
            Code::PrefixRefused
        ]
    );
    assert!(
        report.problems[0]
            .message
            .to_string()
            .contains("wineo setup empty")
    );
    assert!(report.problems[2].message.to_string().contains("Proton"));
}

#[test]
fn missing_exes_and_working_dirs_are_errors() {
    let f = Fixture::new();
    f.wine(
        "game",
        concat!(
            "[targets.windows]\nexe = 'C:\\Game\\missing.exe'\ncwd = 'C:\\nowhere'\n",
            "[targets.unix]\nexe = '/nonexistent/setup.exe'\n",
            "[targets.bare]\nexe = 'notepad'\ncwd = '/nonexistent'\ndefault = true\n",
            "[targets.fine]\nexe = 'C:\\Game\\game.exe'\n",
        ),
    );
    let report = f.check();
    let messages: Vec<(Code, &str)> = report
        .problems
        .iter()
        .map(|problem| (problem.code, problem.message.english()))
        .collect();
    assert_eq!(
        messages,
        [
            (
                Code::CwdMissing,
                "target bare: working directory /nonexistent not found"
            ),
            (
                Code::ExeMissing,
                "target unix: /nonexistent/setup.exe not found"
            ),
            (
                Code::ExeMissing,
                "target windows: C:\\Game\\missing.exe not found"
            ),
        ]
    );
    assert!(report.problems.iter().all(|p| p.area == Area::Target));
}

#[test]
fn gamemode_without_gamemoderun_is_an_error() {
    let f = Fixture::new();
    f.wine("game", &format!("gamemode = true\n{HEALTHY}"));
    let installed = runner::find_on_path(launch::GAMEMODE).is_some();
    let expected: &[Code] = if installed {
        &[]
    } else {
        &[Code::GamemodeMissing]
    };
    assert_eq!(f.codes(), expected);
}

#[test]
fn launch_checks_report_missing_wrappers_and_unsupported_wayland() {
    let f = Fixture::new();
    f.wine(
        "game",
        &format!("wayland = true\nmangohud = true\n[gamescope]\n{HEALTHY}"),
    );
    let report = f.check();
    let has = |code| report.problems.iter().find(|p| p.code == code);
    for (code, program) in [
        (Code::GamescopeMissing, "gamescope"),
        (Code::MangohudMissing, "mangoapp"),
    ] {
        if runner::find_on_path(program).is_none() {
            let problem = has(code).unwrap();
            assert!(problem.message.to_string().contains(program));
            assert_eq!(problem.area, Area::Target);
            assert_eq!(problem.level, Level::Error);
        }
    }
    let problem = has(Code::WaylandUnsupported).unwrap();
    assert!(
        problem
            .message
            .to_string()
            .contains("fake doesn't support it")
    );
    assert_eq!(problem.area, Area::Target);
    assert_eq!(problem.level, Level::Error);

    f.wine("game", &format!("mangohud = true\n{HEALTHY}"));
    let report = f.check();
    if runner::find_on_path("mangohud").is_none() {
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.code == Code::MangohudMissing
                    && p.message.to_string().contains("mangohud was not found"))
        );
    }
    assert!(
        !report
            .problems
            .iter()
            .any(|p| p.code == Code::WaylandUnsupported)
    );

    f.write_config(
        "game",
        &format!(
            "prefix = '{}'\nrunner = 'missing'\narch = 'win64'\nwayland = true\n{HEALTHY}",
            f.prefix_dir("game").display()
        ),
    );
    let report = f.check();
    assert!(
        report
            .problems
            .iter()
            .any(|p| p.code == Code::RunnerMissing)
    );
    assert!(
        !report
            .problems
            .iter()
            .any(|p| p.code == Code::WaylandUnsupported)
    );
}

#[test]
fn native_targets_are_resolved_like_a_launch() {
    let f = Fixture::new();
    let script = f.root.join("script");
    fs::write(&script, "#!/bin/sh\n").unwrap();
    f.native(
        "tool",
        &format!(
            concat!(
                "[targets.windows]\nexe = 'C:\\Games\\game.exe'\ndefault = true\n",
                "[targets.plain]\nexe = '{}'\n",
                "[targets.gone]\nexe = '/nonexistent/tool'\n",
            ),
            script.display()
        ),
    );
    let report = f.check();
    assert_eq!(
        codes(&report),
        [
            Code::NativeExeInvalid,
            Code::NativeExeInvalid,
            Code::NativeExeInvalid
        ]
    );
    assert!(report.problems[1].message.to_string().contains("chmod +x"));
    assert!(report.problems.iter().all(|p| p.area == Area::NativeTarget));
}

#[test]
fn an_emulated_rom_that_is_gone_is_a_warning() {
    let f = Fixture::new();
    let emulator = f.root.join("emulator");
    executable(&emulator, "#!/bin/sh\n");
    let config = |rom: &str| {
        format!(
            "[emulation]\nemulator = 'dolphin'\nrom = '{rom}'\n\
             [targets.game]\nexe = '{}'\ndefault = true\n",
            emulator.display()
        )
    };
    f.native("prime", &config("~/roms/Metroid Prime.rvz"));
    let problem = f.only(Code::EmulatedRomMissing);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(problem.area, Area::NativeTarget);
    assert_eq!(problem.environment.as_deref(), Some("prime"));
    assert_eq!(problem.message, "ROM ~/roms/Metroid Prime.rvz not found");

    // `~` is the home folder, and a folder game is a ROM too.
    fs::create_dir_all(f.root.join("roms")).unwrap();
    fs::write(f.root.join("roms/Metroid Prime.rvz"), b"").unwrap();
    assert_eq!(f.codes(), []);
    fs::create_dir_all(f.root.join("roms/Game")).unwrap();
    f.native("prime", &config("~/roms/Game"));
    assert_eq!(f.codes(), []);
}

#[test]
fn an_emulated_games_ignored_settings_are_warnings() {
    let f = Fixture::new();
    let emulator = f.root.join("emulator");
    executable(&emulator, "#!/bin/sh\n");
    let rom = f.root.join("a.rvz");
    fs::write(&rom, b"").unwrap();
    let check = |settings: &str, targets: &str| {
        f.native(
            "prime",
            &format!(
                "[emulation]\nemulator = 'dolphin'\nrom = '{}'\n{settings}\n{}",
                rom.display(),
                targets
                    .replace("EXE", &emulator.display().to_string())
                    .replace("ROM", &rom.display().to_string())
            ),
        );
        let report = f.check();
        for problem in &report.problems {
            assert_eq!(problem.code, Code::EmulatedSettingIgnored);
            assert_eq!(problem.level, Level::Warning);
            assert_eq!(problem.environment.as_deref(), Some("prime"));
        }
        report
            .problems
            .iter()
            .map(|problem| problem.message.to_string())
            .collect::<Vec<_>>()
    };
    let game = "[targets.game]\nexe = 'EXE'\nargs = ['-e', 'ROM']\ndefault = true\n";
    let tool = "[targets.tool]\nexe = 'EXE'\n";
    let none: [&str; 0] = [];
    assert_eq!(check("", game), none);
    assert_eq!(check("resolution = 4", &format!("{game}{tool}")), none);
    assert_eq!(
        check(
            "resolution = 40\nvsync = true\n[emulation.options]\nx = 'y'\n",
            game
        ),
        [
            "emulation.resolution is ignored: Dolphin takes 1 to 12, not `40`",
            "emulation.options.x is ignored: a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`",
        ]
    );
    let lost = "[targets.game]\nexe = 'EXE'\nargs = ['ROM']\ndefault = true\n";
    assert_eq!(
        check("resolution = 4", lost),
        [
            "target game: the game's emulator settings are ignored: it has no `-e` with the game's ROM"
        ]
    );
    // With none that apply, the target has nothing to miss.
    assert_eq!(check("", lost), none);
    // A ROM named from the target's own folder, which is where it runs.
    let near = format!(
        "[targets.game]\nexe = 'EXE'\nargs = ['-e', 'a.rvz']\ncwd = '{}'\ndefault = true\n",
        f.root.display()
    );
    assert_eq!(check("resolution = 4", &near), none);
    // The folder still counts when the target can't start.
    fs::remove_file(&emulator).unwrap();
    let report = {
        f.native(
            "prime",
            &format!(
                "[emulation]\nemulator = 'dolphin'\nrom = '{}'\nresolution = 4\n{}",
                rom.display(),
                near.replace("EXE", &emulator.display().to_string())
            ),
        );
        f.check()
    };
    assert_eq!(codes(&report), [Code::NativeExeInvalid]);
}

#[test]
fn an_uninstalled_flatpak_emulator_is_a_warning() {
    let f = Fixture::new();
    let system = f.root.join("flatpak/system");
    let user = f.root.join("flatpak/user");
    fs::create_dir_all(&system).unwrap();
    fs::create_dir_all(&user).unwrap();
    let exports = [system.clone(), user.clone()];
    let rom = f.root.join("a.iso");
    fs::write(&rom, b"").unwrap();
    let targets = concat!(
        "[targets.game]\nexe = 'flatpak'\n",
        "args = ['run', '--filesystem=/roms', 'net.pcsx2.PCSX2', '-batch', '--', '/roms/a.iso']\n",
        "default = true\n",
        "[targets.other]\nexe = '/usr/bin/flatpak'\nargs = ['run', 'org.DolphinEmu.dolphin-emu']\n",
    );
    let check = |emulation: &str| {
        f.native("ps2", &format!("{emulation}{targets}"));
        let environment = Environment::load(&f.paths, "ps2").unwrap();
        let mut report = Report::default();
        check_emulation(&f.paths, &environment, &exports, &mut report);
        report.problems
    };
    let emulation = format!(
        "[emulation]\nemulator = 'pcsx2'\nsystem = 'ps2'\nrom = '{}'\n",
        rom.display()
    );
    let problems = check(&emulation);
    assert_eq!(
        problems
            .iter()
            .map(|problem| (
                problem.code,
                problem.level,
                problem.area,
                problem.message.english()
            ))
            .collect::<Vec<_>>(),
        [
            (
                Code::EmulatedEmulatorMissing,
                Level::Warning,
                Area::NativeTarget,
                "target game: Flatpak app net.pcsx2.PCSX2 not found"
            ),
            (
                Code::EmulatedEmulatorMissing,
                Level::Warning,
                Area::NativeTarget,
                "target other: Flatpak app org.DolphinEmu.dolphin-emu not found"
            ),
        ]
    );
    fs::write(system.join("net.pcsx2.PCSX2"), b"").unwrap();
    fs::write(user.join("org.DolphinEmu.dolphin-emu"), b"").unwrap();
    assert!(check(&emulation).is_empty());
    // Only an emulated game is checked.
    fs::remove_file(system.join("net.pcsx2.PCSX2")).unwrap();
    assert!(check("").is_empty());
}

#[test]
fn a_native_retroarch_targets_missing_core_is_a_warning() {
    let f = Fixture::new();
    let rom = f.root.join("Game.gba");
    fs::write(&rom, b"").unwrap();
    let core = f.root.join("cores/mgba_libretro.so");
    let config = |emulator: &str, core: &str| {
        format!(
            "[emulation]\nemulator = '{emulator}'\nrom = '{}'\n\
             [targets.game]\nexe = '/bin/true'\ndefault = true\n\
             args = ['--appendconfig', '/x.cfg', '-f', '-L', '{core}', '{}']\n\
             [targets.alt]\nexe = '/bin/true'\nargs = ['--libretro={core}', '{}']\n",
            rom.display(),
            rom.display(),
            rom.display(),
        )
    };
    let check = |text: &str| {
        f.native("gba", text);
        let environment = Environment::load(&f.paths, "gba").unwrap();
        let mut report = Report::default();
        check_emulation(&f.paths, &environment, &[], &mut report);
        report
            .problems
            .iter()
            .map(|problem| {
                (
                    problem.code,
                    problem.level,
                    problem.area,
                    problem.message.to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    let shown = core.display();
    assert_eq!(
        check(&config("retroarch", &shown.to_string())),
        [
            (
                Code::EmulatedEmulatorMissing,
                Level::Warning,
                Area::NativeTarget,
                format!("target alt: RetroArch core {shown} not found")
            ),
            (
                Code::EmulatedEmulatorMissing,
                Level::Warning,
                Area::NativeTarget,
                format!("target game: RetroArch core {shown} not found")
            ),
        ]
    );
    fs::create_dir_all(core.parent().unwrap()).unwrap();
    fs::write(&core, b"").unwrap();
    assert!(check(&config("retroarch", &shown.to_string())).is_empty());
    // A bare file name is RetroArch's to find, and only RetroArch games are
    // checked.
    assert!(check(&config("retroarch", "gone_libretro.so")).is_empty());
    fs::remove_file(&core).unwrap();
    assert!(check(&config("mgba", &shown.to_string())).is_empty());
}

#[test]
fn a_flatpak_retroarch_targets_missing_core_is_a_warning_only_when_installed() {
    let f = Fixture::new();
    let exports = f.root.join("flatpak/exports");
    fs::create_dir_all(&exports).unwrap();
    let rom = f.root.join("Game.gba");
    fs::write(&rom, b"").unwrap();
    let config = |emulator: &str| {
        format!(
            "[emulation]\nemulator = '{emulator}'\nrom = '{}'\n\
             [targets.game]\nexe = 'flatpak'\ndefault = true\n\
             args = ['run', '--filesystem=/x', 'org.libretro.RetroArch', '-L', 'mgba_libretro.so', '{}']\n",
            rom.display(),
            rom.display(),
        )
    };
    let check = |text: &str| {
        f.native("gba", text);
        let environment = Environment::load(&f.paths, "gba").unwrap();
        let mut report = Report::default();
        check_emulation(
            &f.paths,
            &environment,
            std::slice::from_ref(&exports),
            &mut report,
        );
        report
            .problems
            .iter()
            .map(|problem| {
                (
                    problem.code,
                    problem.level,
                    problem.area,
                    problem.message.to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    // Not installed: only the app is reported.
    assert_eq!(
        check(&config("retroarch")),
        [(
            Code::EmulatedEmulatorMissing,
            Level::Warning,
            Area::NativeTarget,
            "target game: Flatpak app org.libretro.RetroArch not found".to_owned()
        )]
    );
    fs::write(exports.join("org.libretro.RetroArch"), b"").unwrap();
    let missing = [(
        Code::EmulatedEmulatorMissing,
        Level::Warning,
        Area::NativeTarget,
        "target game: RetroArch core mgba_libretro.so not found in the Flatpak's cores folder"
            .to_owned(),
    )];
    // Installed, with no cores folder yet.
    assert_eq!(check(&config("retroarch")), missing);
    let cores = f
        .root
        .join(".var/app/org.libretro.RetroArch/config/retroarch/cores");
    fs::create_dir_all(&cores).unwrap();
    assert_eq!(check(&config("retroarch")), missing);
    fs::write(cores.join("mgba_libretro.so"), b"").unwrap();
    assert!(check(&config("retroarch")).is_empty());
    // Only RetroArch games are checked.
    fs::remove_file(cores.join("mgba_libretro.so")).unwrap();
    assert!(check(&config("mgba")).is_empty());
    // A folder that can't be searched says nothing.
    let mode = |mode: u32| {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&cores, fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o000);
    let unreadable = check(&config("retroarch"));
    mode(0o755);
    assert!(unreadable.is_empty(), "{unreadable:?}");
}

#[test]
fn several_targets_without_a_default_is_a_warning() {
    let f = Fixture::new();
    let two = "[targets.a]\nexe = 'notepad'\n[targets.b]\nexe = 'notepad'\n";
    f.wine("game", two);
    let problem = f.only(Code::TargetAmbiguous);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(problem.area, Area::Environment);

    f.wine("game", &format!("{two}default = true\n"));
    assert_eq!(f.codes(), []);
}

#[test]
fn a_title_that_breaks_the_rules_is_a_warning_for_every_kind() {
    let f = Fixture::new();
    let long = "\u{e9}".repeat(121);
    for (title, reason) in [
        ("  Dusk ", "can't start or end with whitespace"),
        ("", "can't be empty"),
        ("Dusk\\nAscent", "can't contain control characters"),
        (long.as_str(), "can't be longer than 120 characters"),
    ] {
        let line = format!("title = \"{title}\"\n");
        for kind in ["wine", "native", "steam"] {
            match kind {
                "wine" => f.wine("game", &line),
                "native" => f.native("game", &line),
                _ => f.write_config(
                    "game",
                    &format!("kind = 'proxied'\nlauncher = 'steam'\napp_id = '77'\n{line}"),
                ),
            }
            let path = f.paths.environment_config("game");
            let before = fs::read(&path).unwrap();
            let problem = f.only(Code::TitleInvalid);
            assert_eq!(problem.level, Level::Warning);
            assert_eq!(problem.area, Area::EnvironmentConfig);
            assert_eq!(problem.environment.as_deref(), Some("game"));
            assert_eq!(
                problem.message,
                format!("Invalid title: {reason}."),
                "{kind}"
            );
            assert_eq!(problem.fix, None);
            // Reported, never rewritten.
            assert_eq!(fs::read(&path).unwrap(), before);
        }
    }

    f.wine("game", "title = 'Dusk: Ascent \u{1f3ae}'\n");
    assert_eq!(f.codes(), []);
    fs::remove_dir_all(f.prefix_dir("game")).unwrap();
    f.native("game", &format!("title = '{}'\n", "\u{e9}".repeat(120)));
    assert_eq!(f.codes(), []);
}

#[test]
fn proxied_validate_reports_steam_not_found_and_a_missing_selected_install() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    let problem = f.only(Code::SteamNotFound);
    assert_eq!(problem.level, Level::Error);
    assert_eq!(problem.area, Area::Steam);
    assert_eq!(problem.message, "Steam isn't found.");

    f.global("steam = 'flatpak'\n");
    let problem = f.only(Code::SteamInstallMissing);
    assert_eq!(problem.level, Level::Error);
    assert_eq!(problem.area, Area::Steam);
}

#[test]
fn proxied_validate_does_not_report_a_game_that_is_not_installed() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    f.steam_root();
    assert_eq!(f.codes(), []);
    // Queued, installing, and uninstalling are normal states too.
    for flags in [2, 1026, 4 | 2048] {
        f.steam_manifest(
            "77",
            &format!(
                "\"AppState\" {{ \"appid\" \"77\" \"name\" \"Game\" \"StateFlags\" \"{flags}\" }}"
            ),
        );
        assert_eq!(f.codes(), [], "flags {flags}");
    }
}

#[test]
fn a_not_installed_game_passes_while_an_unrelated_error_still_fails() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    f.proxied("broken", "78", false);
    f.steam_manifest(
        "78",
        "\"AppState\" { \"appid\" \"78\" \"StateFlags\" \"bad\" }",
    );
    let report = f.check();
    assert_eq!(codes(&report), [Code::SteamDataUnknown]);
    assert_eq!(report.problems[0].environment.as_deref(), Some("broken"));
    assert_eq!(report.errors(), 1);
}

#[test]
fn proxied_validate_warns_when_a_steam_library_is_unavailable() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    let root = f.steam_root();
    let missing = f.root.join("missing-library");
    fs::write(
        root.join("steamapps/libraryfolders.vdf"),
        format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} }}",
            missing.display()
        ),
    )
    .unwrap();
    let problem = f.only(Code::SteamLibraryUnavailable);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(problem.area, Area::Steam);
    assert!(
        problem
            .message
            .to_string()
            .ends_with("missing-library is unavailable.")
    );
}

#[test]
fn proxied_validate_reports_an_unreadable_manifest() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    f.steam_manifest(
        "77",
        "\"AppState\" { \"appid\" \"77\" \"StateFlags\" \"bad\" }",
    );
    let problem = f.only(Code::SteamDataUnknown);
    assert_eq!(problem.level, Level::Error);
    assert_eq!(problem.area, Area::Steam);
}

#[test]
fn a_healthy_proxied_environment_validates_cleanly() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    f.steam_manifest(
        "77",
        "\"AppState\" { \"appid\" \"77\" \"name\" \"Game\" \"StateFlags\" \"4\" }",
    );
    assert_eq!(f.codes(), []);
}

#[test]
fn implicit_steam_target_art_validates_cleanly() {
    let f = Fixture::new();
    f.proxied("game", "77", false);
    f.steam_manifest(
        "77",
        "\"AppState\" { \"appid\" \"77\" \"name\" \"Game\" \"StateFlags\" \"4\" }",
    );
    let art = f.art_dir("game");
    fs::create_dir_all(art.join("steam")).unwrap();
    fs::write(
        art.join("art.toml"),
        "schema_version = 1\n[targets.steam.icon]\nfile = 'icon.png'\nmanual = 'icon.png'\n",
    )
    .unwrap();
    fs::write(art.join("steam/icon.png"), b"icon").unwrap();

    assert_eq!(f.codes(), []);
}

// Desktop entries are Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn proxied_validate_checks_pending_desktop_entries_and_fixes_them() {
    let f = Fixture::new();
    f.proxied("game", "77", true);
    let problem = f.only(Code::DesktopOutdated);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(problem.area, Area::Desktop);
    apply(&f.paths, fix(&problem), no_download).unwrap();
    let entry = f.paths.applications_dir().join("wineo-game-steam.desktop");
    assert!(
        fs::read_to_string(entry)
            .unwrap()
            .contains("Exec=wineo start game\n")
    );
}

#[test]
fn a_lost_run_is_cleaned_up_like_stop_does() {
    let f = Fixture::new();
    f.native("tool", "");
    f.lost_run("tool");
    let problem = f.only(Code::LostRun);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(
        fix(&problem).label().to_string(),
        "Clean up tool's lost run"
    );

    apply(&f.paths, fix(&problem), no_download).unwrap();
    let run = Runtime::new(&f.paths, "tool")
        .read_state()
        .unwrap()
        .unwrap();
    assert_eq!(run.status, RunStatus::Stopped);
    assert_eq!(f.codes(), []);
}

#[test]
fn a_lost_run_reports_when_its_session_cannot_be_logged() {
    let f = Fixture::new();
    f.native("tool", "");
    f.lost_run("tool");
    fs::create_dir_all(f.paths.stats_log("tool")).unwrap();
    let problem = f.only(Code::LostRun);

    let notes = apply(&f.paths, fix(&problem), no_download).unwrap();
    assert_eq!(notes.len(), 1);
    assert!(
        matches!(&notes[0], Note::Warning(message) if message.to_string().starts_with("failed to open "))
    );
    let run = Runtime::new(&f.paths, "tool")
        .read_state()
        .unwrap()
        .unwrap();
    assert_eq!(run.status, RunStatus::Stopped);
}

#[test]
fn an_unresolved_installer_is_cleaned_up_like_stop_does() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    f.unresolved_installer("game", Some(4242));
    let problem = f.only(Code::InstallerUnresolved);
    assert_eq!(problem.level, Level::Warning);
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert!(!Runtime::new(&f.paths, "game").operation_path().exists());
    assert_eq!(f.codes(), []);
}

#[test]
fn an_installer_cleanup_that_cannot_be_confirmed_fails_and_keeps_the_record() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    f.unresolved_installer("game", None);
    let problem = f.only(Code::InstallerUnresolved);
    let err = apply(&f.paths, fix(&problem), no_download).unwrap_err();
    assert!(
        err.to_string().contains("could not confirm cleanup"),
        "{err}"
    );
    assert!(Runtime::new(&f.paths, "game").operation_path().exists());
}

#[test]
fn a_state_dir_without_an_environment_is_removed() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    let stray = f.paths.runtime_dir("oldgame");
    fs::create_dir_all(&stray).unwrap();
    fs::write(stray.join("output.log"), "log").unwrap();
    // wineo's own dirs aren't environments.
    fs::create_dir_all(f.paths.locks_dir()).unwrap();
    fs::create_dir_all(f.paths.import_log("x").parent().unwrap()).unwrap();
    fs::create_dir_all(f.paths.runtime_dir("imports")).unwrap();
    fs::create_dir_all(f.paths.runtime_dir("game")).unwrap();

    let problem = f.only(Code::StateDirStray);
    assert_eq!(f.codes(), [Code::StateDirStray]);
    assert_eq!(
        problem.message,
        format!(
            "state dir {}/oldgame has no environment",
            crate::test_dirs::state_dir(Path::new("~")).display()
        )
    );
    assert_eq!(problem.environment, None);
    assert_eq!(problem.stray.as_deref(), Some("oldgame"));
    assert_eq!(
        fix(&problem).label().to_string(),
        "Remove oldgame's leftover state"
    );
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert!(!stray.exists());
    assert_eq!(f.codes(), []);
}

#[test]
fn a_stats_log_without_an_environment_is_removed() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    let stray = f.stats_log("oldgame");
    fs::create_dir_all(stray.parent().unwrap()).unwrap();
    fs::write(&stray, "{}\n").unwrap();
    // A live environment's own log isn't a stray.
    fs::write(f.stats_log("game"), "{}\n").unwrap();

    let problem = f.only(Code::StatsStray);
    assert_eq!(f.codes(), [Code::StatsStray]);
    assert_eq!(problem.area, Area::Runtime);
    assert!(problem.message.to_string().contains("play stats"));
    assert!(problem.message.to_string().contains("has no environment"));
    assert_eq!(problem.environment, None);
    assert_eq!(problem.stray.as_deref(), Some("oldgame"));
    assert_eq!(
        fix(&problem).label().to_string(),
        "Remove oldgame's leftover play stats"
    );
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert!(!stray.exists());
    assert_eq!(f.codes(), []);
}

#[test]
fn a_state_dir_still_tracking_a_run_is_kept() {
    let f = Fixture::new();
    f.lost_run("oldgame");
    let problem = f.only(Code::StateDirStray);
    let err = apply(&f.paths, fix(&problem), no_download).unwrap_err();
    assert!(err.to_string().contains("last run was lost"), "{err}");
    assert!(f.paths.runtime_dir("oldgame").exists());
}

// Desktop entries are Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn a_desktop_entry_without_an_environment_is_removed_with_its_icons() {
    let f = Fixture::new();
    let (entry, icon) = f.stray_entry("oldgame", "oldgame");
    let problem = f.only(Code::DesktopEntryStray);
    assert_eq!(
        problem.message,
        "desktop entry wineo-oldgame-oldgame.desktop has no environment"
    );
    assert_eq!(problem.stray.as_deref(), Some("oldgame"));
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert!(!entry.exists());
    assert!(!icon.exists());
    assert_eq!(f.codes(), []);
}

// Desktop entries are Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn out_of_date_desktop_entries_are_rewritten() {
    let f = Fixture::new();
    f.wine("game", &format!("{HEALTHY}desktop = true\n"));
    let problem = f.only(Code::DesktopOutdated);
    assert_eq!(
        problem.message,
        "desktop entries for game are out of date with the config"
    );
    let entry = f.paths.applications_dir().join("wineo-game-game.desktop");
    assert!(!entry.exists());

    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert!(entry.exists());
    assert_eq!(f.codes(), []);

    f.wine("game", HEALTHY);
    assert_eq!(f.codes(), [Code::DesktopOutdated]);
    apply(&f.paths, fix(&f.only(Code::DesktopOutdated)), no_download).unwrap();
    assert!(!entry.exists());
}

// Desktop entries are Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn a_native_environments_entries_are_checked_too() {
    let f = Fixture::new();
    let tool = f.root.join("tool");
    executable(&tool, "#!/bin/sh\n");
    f.native(
        "tool",
        &format!(
            "[targets.tool]\nexe = '{}'\ndesktop = true\n",
            tool.display()
        ),
    );
    let problem = f.only(Code::DesktopOutdated);
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert_eq!(f.codes(), []);
}

// Desktop entries are Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn checking_every_environment_reads_the_desktop_entries_once() {
    let f = Fixture::new();
    for index in 0..6 {
        f.wine(
            &format!("game{index}"),
            &format!("{HEALTHY}desktop = true\n"),
        );
    }
    f.stray_entry("oldgame", "oldgame");
    desktop::LISTS.set(0);
    let report = f.check();
    assert_eq!(desktop::LISTS.get(), 1);
    assert!(
        report
            .problems
            .iter()
            .any(|problem| problem.code == Code::DesktopEntryStray)
    );
}

#[test]
fn portable_mode_checks_only_its_own_root_and_skips_desktop_checks() {
    let f = Fixture::new();
    // The host's entries are Linux-only.
    #[cfg(target_os = "linux")]
    f.stray_entry("oldgame", "oldgame");
    let usb = f.root.join("usb");
    let paths = Fixture::xdg(&f.root, Some(&usb));
    let config = paths.environment_config("game");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
            &config,
            "prefix = 'prefixes/game'\nrunner = 'fake'\narch = 'win64'\n[targets.game]\nexe = 'notepad'\ndesktop = true\n",
        )
        .unwrap();
    let report = check_all(&paths).unwrap();
    assert_eq!(codes(&report), [Code::PrefixMissing, Code::DesktopPortable]);
    assert_eq!(report.environments, ["game"]);
}

#[test]
fn art_records_whose_file_or_target_is_gone_are_dropped() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    let art = f.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    let text = concat!(
        "# kept by hand\n",
        "schema_version = 1\n\n",
        "[icon] # mine\n",
        "file = \"icon.png\"\n",
        "manual = \"icon.png\"\n\n",
        "[targets.old.grid]\n",
        "file = \"grid.png\"\n",
        "manual = \"grid.png\"\n",
    );
    fs::write(art.join("art.toml"), text).unwrap();

    let report = f.check();
    assert_eq!(
        codes(&report),
        [Code::ArtFileMissing, Code::ArtTargetUnknown]
    );
    assert_eq!(
        report.problems[0].message,
        "art: icon.png is recorded but missing"
    );
    assert_eq!(
        fix(&report.problems[0]).label().to_string(),
        "Drop game's missing icon record"
    );
    assert_eq!(
        fix(&report.problems[1]).label().to_string(),
        "Drop game's art records for old"
    );
    for problem in &report.problems {
        apply(&f.paths, fix(problem), no_download).unwrap();
    }
    assert_eq!(f.codes(), []);
    let after = fs::read_to_string(art.join("art.toml")).unwrap();
    assert_eq!(after, "# kept by hand\nschema_version = 1\n");
}

#[test]
fn a_dropped_record_whose_file_came_back_is_kept() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    let art = f.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    let text = "schema_version = 1\n[icon]\nfile = \"icon.png\"\nmanual = \"a.png\"\n";
    fs::write(art.join("art.toml"), text).unwrap();
    let problem = f.only(Code::ArtFileMissing);
    fs::write(art.join("icon.png"), b"png").unwrap();
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert_eq!(fs::read_to_string(art.join("art.toml")).unwrap(), text);
}

#[test]
fn an_unreadable_trash_manifest_is_reported_once_and_not_as_art() {
    let f = Fixture::new();
    f.wine("kept", "");
    f.wine("gone", "");
    let entry = crate::trash::remove(&f.paths, "gone", false).unwrap();
    let manifest = f.paths.trash_dir().join(&entry.id).join("manifest.toml");
    fs::write(&manifest, "this is not a manifest").unwrap();

    for report in [
        check_all(&f.paths).unwrap(),
        check_environment(&f.paths, "kept").unwrap(),
    ] {
        let errors: Vec<_> = report
            .problems
            .iter()
            .filter(|problem| problem.level == Level::Error)
            .map(|problem| (problem.code, problem.environment.clone()))
            .collect();
        assert_eq!(errors, [(Code::TrashInvalid, None)], "{report:#?}");
    }
}

#[test]
fn duplicate_art_stray_art_dirs_and_a_broken_art_toml_are_reported() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    f.wine("other", HEALTHY);
    let art = f.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("icon.png"), b"png").unwrap();
    fs::write(art.join("icon.ico"), b"ico").unwrap();
    fs::create_dir_all(f.art_dir("oldgame")).unwrap();
    fs::create_dir_all(f.art_dir(".wineo-art-staging")).unwrap();
    fs::create_dir_all(f.art_dir("other")).unwrap();
    fs::write(f.art_dir("other").join("art.toml"), "icon = 3\n").unwrap();

    let report = f.check();
    assert_eq!(
        codes(&report),
        [
            Code::ArtDuplicates,
            Code::ArtConfigInvalid,
            Code::ArtDirStray
        ]
    );
    assert_eq!(
        report.problems[0].message,
        "art: icon.png is used, so icon.ico is ignored"
    );
    assert_eq!(report.problems[0].fix, None);
    assert_eq!(report.problems[1].level, Level::Error);
    assert_eq!(report.problems[2].fix, None);
    assert_eq!(report.problems[2].stray.as_deref(), Some("oldgame"));
}

#[test]
fn a_fix_on_a_busy_environment_fails_without_stopping_the_others() {
    let f = Fixture::new();
    f.native("tool", "");
    f.lost_run("tool");
    f.native("idle", "");
    f.lost_run("idle");
    fs::create_dir_all(f.paths.runtime_dir("oldgame")).unwrap();
    // Desktop entries are Linux-only.
    let desktop = cfg!(target_os = "linux");
    #[cfg(target_os = "linux")]
    f.stray_entry("gone", "gone");

    let locks = Locks::new(&f.paths);
    let _tool = locks.acquire(Operation::Create, "tool", &[]).unwrap();
    let _oldgame = locks.acquire(Operation::Snapshot, "oldgame", &[]).unwrap();

    let report = f.check();
    let fixes: Vec<&Fix> = report
        .problems
        .iter()
        .filter_map(|p| p.fix.as_ref())
        .collect();
    assert_eq!(fixes.len(), 3 + usize::from(desktop));
    let results: Vec<(String, std::result::Result<(), String>)> = fixes
        .into_iter()
        .map(|fix| {
            let result = apply(&f.paths, fix, no_download)
                .map(|_| ())
                .map_err(|err| err.to_string());
            (fix.label().to_string(), result)
        })
        .collect();
    let mut expected = vec![
        ("Clean up idle's lost run".to_owned(), Ok(())),
        (
            "Clean up tool's lost run".to_owned(),
            Err("environment `tool` is busy: it is being created".to_owned()),
        ),
        (
            "Remove oldgame's leftover state".to_owned(),
            Err("environment `oldgame` is busy: a snapshot operation is running".to_owned()),
        ),
    ];
    if desktop {
        expected.push(("Remove gone's desktop entry".to_owned(), Ok(())));
    }
    assert_eq!(results, expected);
    assert!(f.paths.runtime_dir("oldgame").exists());
    assert!(Runtime::new(&f.paths, "tool").status().unwrap().lost);
}

#[test]
fn fixes_leave_the_users_configs_byte_for_byte_unchanged() {
    let f = Fixture::new();
    f.global("# mine\nstop_timeout = 5 # seconds\n");
    f.template("mine", "# notes\nrunner = 'fake'\n");
    f.wine(
        "game",
        &format!("# a comment\n{HEALTHY}desktop = true   # spacing kept\n"),
    );
    f.lost_run("game");
    f.unresolved_installer("game", Some(4242));
    let art = f.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    fs::write(
            art.join("art.toml"),
            "[icon]\nfile = \"icon.png\"\nmanual = \"a.png\"\n[targets.old.icon]\nfile = \"icon.png\"\nmanual = \"a.png\"\n",
        )
        .unwrap();
    fs::create_dir_all(f.paths.runtime_dir("oldgame")).unwrap();
    // Desktop entries are Linux-only: the stray one and the game's outdated
    // one are two of the fixes.
    let desktop = cfg!(target_os = "linux");
    #[cfg(target_os = "linux")]
    f.stray_entry("gone", "gone");
    let before = f.user_configs();

    let report = f.check();
    let fixes: Vec<&Fix> = report
        .problems
        .iter()
        .filter_map(|p| p.fix.as_ref())
        .collect();
    assert_eq!(
        fixes.len(),
        5 + 2 * usize::from(desktop),
        "{:#?}",
        report.problems
    );
    for fix in fixes {
        apply(&f.paths, fix, no_download).unwrap();
    }
    assert_eq!(f.user_configs(), before);
    assert_eq!(f.codes(), []);
}

#[test]
fn check_environment_checks_only_that_environment() {
    let f = Fixture::new();
    f.global("stop_timeuot = 3\n");
    f.wine("game", "[targets.game]\nexe = 'C:\\Game\\missing.exe'\n");
    f.wine("other", "[targets.game]\nexe = 'C:\\Game\\missing.exe'\n");
    fs::create_dir_all(f.paths.runtime_dir("oldgame")).unwrap();
    let report = check_environment(&f.paths, "game").unwrap();
    assert_eq!(codes(&report), [Code::ExeMissing]);
    assert_eq!(report.environments, ["game"]);
    assert!(matches!(
        check_environment(&f.paths, "nope"),
        Err(Error::UnknownEnvironment(_))
    ));
}

/// Prefix directories for the nesting tests, made in the fixture's root.
fn nested_fixture(layout: &[(&str, &str)]) -> Fixture {
    let f = Fixture::new();
    for (name, dir) in layout {
        let prefix = f.root.join(dir);
        f.wine_at(name, &prefix, "");
    }
    f
}

fn nested(report: &Report) -> Vec<(Option<String>, String)> {
    report
        .problems
        .iter()
        .filter(|problem| problem.code == Code::PrefixNested)
        .map(|problem| (problem.environment.clone(), problem.message.to_string()))
        .collect()
}

#[test]
fn a_nested_pair_is_reported_once_on_the_inner_environment() {
    let f = nested_fixture(&[("a", "pfx/a"), ("b", "pfx/a/drive_c/b")]);
    let report = f.check();
    assert_eq!(
        nested(&report),
        [(
            Some("b".to_owned()),
            "b's prefix is inside a's prefix. Move one of them first.".to_owned()
        )]
    );
    let problem = report
        .problems
        .iter()
        .find(|problem| problem.code == Code::PrefixNested)
        .unwrap();
    assert_eq!(problem.level, Level::Error);
    assert_eq!(problem.area, Area::Wine);
    assert!(problem.fix.is_none());
}

#[test]
fn every_nested_pair_is_reported_not_just_the_first() {
    let f = nested_fixture(&[
        ("a", "pfx/a"),
        ("b", "pfx/a/b"),
        ("c", "pfx/a/b/c"),
        ("d", "pfx/d"),
    ]);
    let messages: Vec<String> = nested(&f.check()).into_iter().map(|(_, m)| m).collect();
    assert_eq!(
        messages,
        [
            "b's prefix is inside a's prefix. Move one of them first.",
            "c's prefix is inside a's prefix. Move one of them first.",
            "c's prefix is inside b's prefix. Move one of them first.",
        ]
    );
}

#[test]
fn two_environments_on_the_same_prefix_are_not_nested() {
    let f = nested_fixture(&[("a", "pfx/shared"), ("b", "pfx/shared")]);
    assert_eq!(nested(&f.check()), []);
}

#[test]
fn a_prefix_that_only_shares_a_name_prefix_is_not_nested() {
    let f = nested_fixture(&[("a", "pfx/game"), ("b", "pfx/game2")]);
    assert_eq!(nested(&f.check()), []);
}

#[test]
fn environments_without_a_prefix_are_ignored_by_the_nesting_check() {
    let f = nested_fixture(&[("a", "pfx/a")]);
    f.native("tool", "");
    f.proxied("steamed", "220", false);
    assert_eq!(nested(&f.check()), []);
}

#[test]
fn an_unreadable_environment_is_left_to_its_own_check() {
    let f = nested_fixture(&[("a", "pfx/a"), ("b", "pfx/a/b")]);
    f.write_config("broken", "prefix = [\n");
    let report = f.check();
    assert_eq!(nested(&report).len(), 1);
    assert!(codes(&report).contains(&Code::EnvironmentConfigInvalid));
}

#[test]
fn nesting_is_compared_after_resolving_symlinks_and_dots() {
    let f = Fixture::new();
    let real = f.root.join("real");
    fs::create_dir_all(&real).unwrap();
    fs::create_dir_all(f.root.join("elsewhere")).unwrap();
    symlink(&real, f.root.join("link")).unwrap();
    f.wine_at("a", &real, "");
    f.wine_at("b", &f.root.join("link/b"), "");
    f.wine_at("c", &f.root.join("elsewhere/../link/c"), "");
    f.wine_at("d", &f.root.join("link"), "");
    let found: Vec<String> = nested(&f.check()).into_iter().map(|(_, m)| m).collect();
    assert_eq!(
        found,
        [
            "b's prefix is inside a's prefix. Move one of them first.",
            "c's prefix is inside a's prefix. Move one of them first.",
            // d is the same directory as a, so only sharing, and it holds b and c.
            "b's prefix is inside d's prefix. Move one of them first.",
            "c's prefix is inside d's prefix. Move one of them first.",
        ]
    );
}

#[test]
fn relative_prefixes_in_a_portable_folder_are_compared_by_where_they_land() {
    let f = Fixture::new();
    let usb = f.root.join("usb");
    let paths = Fixture::xdg(&f.root, Some(&usb));
    let dir = paths.environments_dir();
    fs::create_dir_all(&dir).unwrap();
    for (name, prefix) in [("a", "prefixes/a"), ("b", "prefixes/a/inner")] {
        fs::write(
            paths.environment_config(name),
            format!("prefix = '{prefix}'\nrunner = 'fake'\narch = 'win64'\n"),
        )
        .unwrap();
    }
    let report = check_all(&paths).unwrap();
    assert_eq!(
        nested(&report),
        [(
            Some("b".to_owned()),
            "b's prefix is inside a's prefix. Move one of them first.".to_owned()
        )]
    );
}

#[test]
fn proton_prefixes_are_compared_like_wine_ones() {
    let f = Fixture::new();
    let runner = f.paths.default_runner_root().join("GE-Proton9-1");
    fs::create_dir_all(runner.join("files/bin")).unwrap();
    executable(&runner.join("proton"), "#!/bin/sh\nexit 0\n");
    fs::write(runner.join("version"), "1717451631 GE-Proton9-1\n").unwrap();
    for program in ["wine", "wineserver"] {
        executable(
            &runner.join("files/bin").join(program),
            "#!/bin/sh\nexit 0\n",
        );
    }
    // The configured prefix is the compatdata directory, with pfx inside it.
    let compat = f.root.join("compat/outer");
    fs::create_dir_all(compat.join("pfx")).unwrap();
    for (name, prefix) in [
        ("outer", compat.clone()),
        ("inner", compat.join("pfx/drive_c/inner")),
    ] {
        f.write_config(
            name,
            &format!(
                "prefix = '{}'\nrunner = 'GE-Proton9-1'\narch = 'win64'\n",
                prefix.display()
            ),
        );
    }
    // A Wine environment inside the Proton one counts too.
    f.wine_at("plain", &compat.join("plain"), "");
    let report = f.check();
    assert!(
        report
            .problems
            .iter()
            .all(|p| p.code != Code::RunnerMissing),
        "{:#?}",
        report.problems
    );
    let messages: Vec<String> = nested(&report).into_iter().map(|(_, m)| m).collect();
    assert_eq!(
        messages,
        [
            "inner's prefix is inside outer's prefix. Move one of them first.",
            "plain's prefix is inside outer's prefix. Move one of them first.",
        ]
    );
}

#[test]
fn check_environment_reports_only_pairs_that_include_it() {
    let f = nested_fixture(&[
        ("outer", "pfx/outer"),
        ("inner", "pfx/outer/inner"),
        ("apart", "pfx/apart"),
        ("deep", "pfx/outer/inner/deep"),
    ]);
    let message = |inner: &str, outer: &str| {
        format!("{inner}'s prefix is inside {outer}'s prefix. Move one of them first.")
    };
    let report_for = |name: &str| {
        let report = check_environment(&f.paths, name).unwrap();
        nested(&report)
            .into_iter()
            .map(|(_, message)| message)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        report_for("inner"),
        [message("deep", "inner"), message("inner", "outer")]
    );
    assert_eq!(
        report_for("outer"),
        [message("deep", "outer"), message("inner", "outer")]
    );
    assert_eq!(report_for("apart"), Vec::<String>::new());
}

// The JSON output depends on these values, so changing one is a contract change.
#[rustfmt::skip]
    const RECORDED_CODES: [(Code, &str, &str, &str); 69] = [
        (Code::GlobalConfigInvalid, "global_config_invalid", "error", "global_config"),
        (Code::DefaultIgnored, "default_ignored", "warning", "global_config"),
        (Code::TemplateInvalid, "template_invalid", "error", "template"),
        (Code::TemplateUnresolved, "template_unresolved", "warning", "template"),
        (Code::EnvironmentConfigInvalid, "environment_config_invalid", "error", "environment_config"),
        (Code::TitleInvalid, "title_invalid", "warning", "environment_config"),
        (Code::RunnerMissing, "runner_missing", "error", "wine"),
        (Code::BuildMissing, "build_missing", "error", "wine"),
        (Code::WinetricksMissing, "winetricks_missing", "warning", "wine"),
        (Code::WinetricksUnavailable, "winetricks_unavailable", "error", "wine"),
        (Code::PrefixMissing, "prefix_missing", "warning", "wine"),
        (Code::PrefixRefused, "prefix_refused", "error", "wine"),
        (Code::PrefixNested, "prefix_nested", "error", "wine"),
        (Code::PrefixUnowned, "prefix_unowned", "warning", "wine"),
        (Code::PrefixScanSkipped, "prefix_scan_skipped", "warning", "wine"),
        (Code::BottleShared, "bottle_shared", "error", "wine"),
        (Code::RunnerRefused, "runner_refused", "error", "wine"),
        (Code::EnvManaged, "env_managed", "error", "wine"),
        (Code::UnavailableOnMacos, "unavailable_on_macos", "error", "environment_config"),
        (Code::ExeMissing, "exe_missing", "error", "target"),
        (Code::CwdMissing, "cwd_missing", "error", "target"),
        (Code::GamemodeMissing, "gamemode_missing", "error", "target"),
        (Code::GamescopeMissing, "gamescope_missing", "error", "target"),
        (Code::MangohudMissing, "mangohud_missing", "error", "target"),
        (Code::WaylandUnsupported, "wayland_unsupported", "error", "target"),
        (Code::NativeExeInvalid, "native_exe_invalid", "error", "native_target"),
        (Code::EmulatedRomMissing, "emulated_rom_missing", "warning", "native_target"),
        (Code::EmulatedEmulatorMissing, "emulated_emulator_missing", "warning", "native_target"),
        (Code::EmulatedSettingIgnored, "emulated_setting_ignored", "warning", "native_target"),
        (Code::TargetAmbiguous, "target_ambiguous", "warning", "environment"),
        (Code::LostRun, "lost_run", "warning", "runtime"),
        (Code::InstallerUnresolved, "installer_unresolved", "warning", "runtime"),
        (Code::SnapshotRestoreInterrupted, "snapshot_restore_interrupted", "error", "runtime"),
        (Code::StateDirStray, "state_dir_stray", "warning", "runtime"),
        (Code::DesktopEntryStray, "desktop_entry_stray", "warning", "desktop"),
        (Code::DesktopOutdated, "desktop_outdated", "warning", "desktop"),
        (Code::DesktopPortable, "desktop_portable", "warning", "desktop"),
        (Code::SteamNotFound, "steam_not_found", "error", "steam"),
        (Code::SteamInstallMissing, "steam_install_missing", "error", "steam"),
        (Code::SteamLibraryUnavailable, "steam_library_unavailable", "warning", "steam"),
        (Code::SteamDataUnknown, "steam_data_unknown", "error", "steam"),
        (Code::ArtConfigInvalid, "art_config_invalid", "error", "art"),
        (Code::ArtFileMissing, "art_file_missing", "warning", "art"),
        (Code::ArtTargetUnknown, "art_target_unknown", "warning", "art"),
        (Code::ArtDuplicates, "art_duplicates", "warning", "art"),
        (Code::ArtDirStray, "art_dir_stray", "warning", "art"),
        (Code::StatsStray, "stats_stray", "warning", "runtime"),
        (Code::TrashInterrupted, "trash_interrupted", "error", "trash"),
        (Code::TrashInvalid, "trash_invalid", "error", "trash"),
        (Code::GogStateInvalid, "gog_state_invalid", "error", "gog"),
        (Code::GogStateMissing, "gog_state_missing", "error", "gog"),
        (Code::GogFolderMissing, "gog_folder_missing", "warning", "gog"),
        (Code::GogFolderTaken, "gog_folder_taken", "error", "gog"),
        (Code::GogMidUpdate, "gog_mid_update", "error", "gog"),
        (Code::GogOwnerMissing, "gog_owner_missing", "warning", "gog"),
        (Code::GogFilesStray, "gog_files_stray", "warning", "gog"),
        (Code::EpicRecordInvalid, "epic_record_invalid", "error", "epic"),
        (Code::EpicRecordMissing, "epic_record_missing", "error", "epic"),
        (Code::EpicRecordMismatch, "epic_record_mismatch", "error", "epic"),
        (Code::EpicFolderMissing, "epic_folder_missing", "warning", "epic"),
        (Code::EpicUnfinished, "epic_unfinished", "error", "epic"),
        (Code::EpicIdTaken, "epic_id_taken", "error", "epic"),
        (Code::EpicLegendaryMissing, "epic_legendary_missing", "warning", "epic"),
        (Code::DeprecatedKey, "deprecated_key", "warning", "config"),
        (Code::LibraryInvalid, "library_invalid", "error", "library"),
        (Code::LibraryFieldInvalid, "library_field_invalid", "warning", "library"),
        (Code::LibraryKeyUnknown, "library_key_unknown", "warning", "library"),
        (Code::LibraryEntryStray, "library_entry_stray", "warning", "library"),
        (Code::ThemeInvalid, "theme_invalid", "warning", "library"),
    ];

#[test]
fn codes_match_the_recorded_table() {
    let listed = Code::ALL.map(|code| {
        (
            code,
            code.as_str(),
            code.level().as_str(),
            code.area().as_str(),
        )
    });
    assert_eq!(listed, RECORDED_CODES);
}

#[test]
fn codes_levels_and_areas_serialize_as_decision_six_shows() {
    for code in Code::ALL {
        let json = serde_json::to_value(code).unwrap();
        assert_eq!(json, code.as_str());
        assert_eq!(
            serde_json::to_value(code.area()).unwrap(),
            code.area().as_str()
        );
        assert_eq!(
            serde_json::to_value(code.level()).unwrap(),
            code.level().as_str()
        );
    }
    let f = Fixture::new();
    f.wine("zomboid", HEALTHY);
    let art = f.art_dir("zomboid");
    fs::create_dir_all(&art).unwrap();
    fs::write(
        art.join("art.toml"),
        "[icon]\nfile = \"icon.png\"\nmanual = \"a.png\"\n",
    )
    .unwrap();
    let problem = f.only(Code::ArtFileMissing);
    assert_eq!(
        serde_json::to_value(&problem).unwrap(),
        serde_json::json!({
            "environment": "zomboid",
            "area": "art",
            "level": "warning",
            "code": "art_file_missing",
            "message": "art: icon.png is recorded but missing",
            "fix": "Drop zomboid's missing icon record",
        })
    );
    let stray = Problem::stray(Code::ArtDirStray, "old", Text::plain("gone"), None);
    let json = serde_json::to_value(&stray).unwrap();
    assert_eq!(json["environment"], serde_json::Value::Null);
    assert_eq!(json["fix"], serde_json::Value::Null);
}

/// Every path under `dir` with its contents, symlinks unfollowed.
fn tree(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                stack.push(path.clone());
            }
            let bytes = kind.is_file().then(|| fs::read(&path).unwrap());
            found.push((path, bytes));
        }
    }
    found.sort();
    found
}

#[test]
fn checking_changes_nothing_on_disk() {
    let f = Fixture::new();
    f.global("stop_timeout = 5\n");
    f.wine(
        "game",
        &format!("dxvk = 'latest'\n{HEALTHY}desktop = true\n"),
    );
    f.lost_run("game");
    f.unresolved_installer("game", Some(4242));
    fs::create_dir_all(f.paths.runtime_dir("oldgame")).unwrap();
    // Desktop entries are Linux-only: the stray one and the game's outdated
    // one are two of the problems.
    let desktop = cfg!(target_os = "linux");
    #[cfg(target_os = "linux")]
    f.stray_entry("gone", "gone");
    let art = f.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    fs::write(
        art.join("art.toml"),
        "[icon]\nfile = \"icon.png\"\nmanual = \"a\"\n",
    )
    .unwrap();

    let before = tree(&f.root);
    let report = f.check();
    assert!(
        report.problems.len() >= 4 + 2 * usize::from(desktop),
        "{:#?}",
        report.problems
    );
    check_environment(&f.paths, "game").unwrap();
    assert_eq!(tree(&f.root), before);
}

mod gog {
    use std::collections::HashMap;
    use std::os::unix::fs::MetadataExt;

    use super::*;
    use crate::gog::folder::{
        Committed, FolderLock, Journal, JournalKind, Platform, Target, Track,
    };

    const NEVER: &dyn Fn() -> bool = &|| false;
    const ID: u64 = 1094900565;

    fn state(folder: &Path, owner: Option<&str>, journal: bool) -> FolderState {
        let target = Target {
            gog_id: ID,
            platform: Platform::Linux,
            language: "en-US".to_owned(),
            track: Track::Installer,
            products: Vec::new(),
        };
        FolderState {
            device: Some(7),
            committed: Some(Committed {
                source: None,
                gog_id: ID,
                platform: target.platform,
                language: target.language.clone(),
                track: target.track,
                products: Vec::new(),
                files: Vec::new(),
            }),
            journal: journal.then(|| Journal {
                operation: "op".to_owned(),
                kind: JournalKind::Update,
                target,
                packages: Vec::new(),
                attempted: Vec::new(),
            }),
            ..FolderState::new(folder.to_owned(), owner.map(str::to_owned))
        }
    }

    fn save(f: &Fixture, state: &FolderState) {
        FolderLock::exclusive(&f.paths, &state.folder, NEVER)
            .unwrap()
            .write(state)
            .unwrap();
    }

    fn gog_report(f: &Fixture, devices: &[(&Path, u64)]) -> Report {
        let map: HashMap<PathBuf, u64> = devices
            .iter()
            .map(|(path, device)| (path.to_path_buf(), *device))
            .collect();
        let device_of = move |path: &Path| {
            Ok(map
                .get(path)
                .map(|&device| crate::gog::folder::Filesystem { device, fsid: None }))
        };
        let names = environment::names(&f.paths).unwrap();
        let mut report = Report::default();
        check_gog(
            &f.paths,
            None,
            &names,
            &BTreeSet::new(),
            None,
            &device_of,
            &mut report,
        );
        report
    }

    fn apply_fix(f: &Fixture, fix: &Fix) -> anyhow::Result<Vec<Note>> {
        apply(&f.paths, fix, |_, _| Ok(()))
    }

    #[test]
    fn a_missing_folder_is_dropped_only_when_its_drive_is_mounted() {
        let f = Fixture::new();
        let folder = Path::new("/mnt/games/rimworld");
        save(&f, &state(folder, None, false));

        // Unmounted: the mount point sits on the root filesystem.
        let report = gog_report(&f, &[(Path::new("/"), 1), (Path::new("/mnt/games"), 1)]);
        assert_eq!(codes(&report), [Code::GogFolderMissing]);
        assert_eq!(
            report.problems[0].message,
            "GOG game folder /mnt/games/rimworld is missing."
        );
        assert_eq!(report.problems[0].fix, None);

        // Remounted with the folder there: nothing to report.
        let report = gog_report(
            &f,
            &[
                (Path::new("/"), 1),
                (Path::new("/mnt/games"), 7),
                (folder, 7),
            ],
        );
        assert!(report.problems.is_empty(), "{:#?}", report.problems);

        // Mounted and really deleted: offered, and nothing else.
        let report = gog_report(&f, &[(Path::new("/"), 1), (Path::new("/mnt/games"), 7)]);
        assert_eq!(
            report.problems[0].fix,
            Some(Fix::ForgetGogFolder {
                folder: folder.to_owned()
            })
        );
    }

    #[test]
    fn forgetting_a_deleted_folder_rechecks_it() {
        let f = Fixture::new();
        let folder = f.root.join("Games/gone");
        fs::create_dir_all(&folder).unwrap();
        let mut gone = state(&folder, None, false);
        gone.device = Some(fs::metadata(&folder).unwrap().dev());
        fs::remove_dir(&folder).unwrap();
        save(&f, &gone);
        let fix = f.only(Code::GogFolderMissing).fix.unwrap();
        apply_fix(&f, &fix).unwrap();
        assert!(folder::list(&f.paths).unwrap().is_empty());
        assert!(apply_fix(&f, &fix).is_err());
    }

    #[test]
    fn mid_update_folders_name_their_owner() {
        let f = Fixture::new();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        let folder = f.root.join("rimworld");
        fs::create_dir_all(&folder).unwrap();
        save(&f, &state(&folder, Some("rimworld"), true));
        let problem = f.only(Code::GogMidUpdate);
        assert_eq!(problem.environment.as_deref(), Some("rimworld"));
        assert_eq!(
            problem.message,
            "rimworld's game folder is mid-update. Finish it with wineo update rimworld."
        );
        assert_eq!(problem.level, Level::Error);
        assert_eq!(problem.area, Area::Gog);
        let one = check_environment(&f.paths, "rimworld").unwrap();
        assert_eq!(codes(&one), [Code::GogMidUpdate]);
    }

    #[test]
    fn a_galaxy_install_names_the_install_command() {
        let f = Fixture::new();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        let folder = f.root.join("rimworld");
        fs::create_dir_all(&folder).unwrap();
        let mut galaxy = state(&folder, Some("rimworld"), true);
        let journal = galaxy.journal.as_mut().unwrap();
        journal.kind = JournalKind::Install;
        journal.target.track = Track::Galaxy;
        save(&f, &galaxy);
        assert_eq!(
            f.only(Code::GogMidUpdate).message,
            "rimworld's GOG install didn't finish. Finish it with wineo import gog --game 1094900565."
        );
    }

    #[test]
    fn a_lost_state_is_reported_with_how_to_fix_it() {
        let f = Fixture::new();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        let problem = f.only(Code::GogStateMissing);
        assert_eq!(
            problem.message,
            "rimworld's GOG state is missing. Migrate it again with wineo import gog --game 1094900565, or stop tracking it with wineo set rimworld --unset gog_id."
        );
        assert_eq!(
            codes(&check_environment(&f.paths, "rimworld").unwrap()),
            [Code::GogStateMissing]
        );
    }

    #[test]
    fn an_ownerless_folder_is_left_for_claiming_and_another_owner_is_reported() {
        let f = Fixture::new();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        f.native("copy", "");
        let folder = f.root.join("rimworld");
        fs::create_dir_all(&folder).unwrap();
        save(&f, &state(&folder, None, false));
        assert!(f.check().problems.is_empty(), "{:#?}", f.check().problems);

        save(&f, &state(&folder, Some("copy"), false));
        let problem = f.only(Code::GogFolderTaken);
        assert_eq!(
            problem.message,
            "rimworld's GOG game folder ~/rimworld belongs to copy."
        );
    }

    #[test]
    fn a_missing_owner_is_released_by_fix_keeping_any_journal() {
        for journal in [false, true] {
            let f = Fixture::new();
            let folder = f.root.join("rimworld");
            fs::create_dir_all(&folder).unwrap();
            save(&f, &state(&folder, Some("rimworld"), journal));
            let problem = f.only(Code::GogOwnerMissing);
            assert_eq!(
                problem.message,
                "GOG game folder ~/rimworld names rimworld, which doesn't exist."
            );
            let fix = problem.fix.unwrap();
            assert!(f.check().fixes().contains(&fix));
            apply_fix(&f, &fix).unwrap();
            let released = FolderLock::shared(&f.paths, &folder, NEVER)
                .unwrap()
                .read()
                .unwrap()
                .unwrap();
            assert_eq!(released.owner, None);
            assert_eq!(released.journal.is_some(), journal);
            assert!(!codes(&f.check()).contains(&Code::GogOwnerMissing));
        }
    }

    /// A record whose folder was really deleted, as `f.check()` sees it.
    fn deleted(f: &Fixture, name: &str, owner: Option<&str>) -> PathBuf {
        let folder = f.root.join("Games").join(name);
        fs::create_dir_all(&folder).unwrap();
        let mut gone = state(&folder, owner, false);
        gone.stamp_filesystem(&folder).unwrap();
        fs::remove_dir(&folder).unwrap();
        save(f, &gone);
        folder
    }

    /// What `--fix` does, once.
    fn fix_all(f: &Fixture) {
        for fix in f.check().fixes() {
            apply_fix(f, &fix).unwrap();
        }
    }

    #[test]
    fn a_record_with_no_environment_and_no_folder_goes_in_one_run() {
        let f = Fixture::new();
        deleted(&f, "rimworld", Some("rimworld"));
        assert_eq!(f.codes(), [Code::GogFolderMissing, Code::GogOwnerMissing]);
        fix_all(&f);
        assert!(folder::list(&f.paths).unwrap().is_empty());
        assert_eq!(f.codes(), []);
    }

    #[test]
    fn a_deleted_folder_its_environment_still_owns_is_kept() {
        let f = Fixture::new();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        let folder = deleted(&f, "rimworld", Some("rimworld"));
        assert_eq!(f.check().fixes(), []);
        assert!(apply_fix(&f, &Fix::ForgetGogFolder { folder }).is_err());
        assert_eq!(folder::list(&f.paths).unwrap().len(), 1);
    }

    #[test]
    fn a_record_in_the_trash_waits_for_its_entry() {
        // Released by `rm`, the same game by its id alone, and an owner a
        // crash left.
        for (named, owner) in [(true, None), (false, None), (false, Some("rimworld"))] {
            let f = Fixture::new();
            let id = if named || owner.is_some() {
                "1"
            } else {
                "1094900565"
            };
            f.native("rimworld", &format!("gog_id = '{id}'\n"));
            let entry = crate::trash::remove(&f.paths, "rimworld", false).unwrap();
            let folder = deleted(&f, "rimworld", owner);
            if named {
                let manifest = f.paths.trash_dir().join(&entry.id).join("manifest.toml");
                let text = fs::read_to_string(&manifest).unwrap();
                let named = format!("gog_folders = ['{}']\n{text}", folder.display());
                fs::write(&manifest, named).unwrap();
            }
            let report = f.check();
            assert!(codes(&report).contains(&Code::GogFolderMissing));
            assert_eq!(report.fixes(), []);
            let forget = Fix::ForgetGogFolder {
                folder: folder.clone(),
            };
            assert!(apply_fix(&f, &forget).is_err());
            assert_eq!(folder::list(&f.paths).unwrap().len(), 1);

            fs::remove_dir_all(f.paths.trash_dir().join(&entry.id)).unwrap();
            fix_all(&f);
            assert!(folder::list(&f.paths).unwrap().is_empty());
        }
    }

    #[test]
    fn an_owner_in_the_trash_is_not_released() {
        let f = Fixture::new();
        f.native("rimworld", "");
        crate::trash::remove(&f.paths, "rimworld", false).unwrap();
        let folder = f.root.join("rimworld");
        fs::create_dir_all(&folder).unwrap();
        save(&f, &state(&folder, Some("rimworld"), false));
        assert_eq!(f.only(Code::GogOwnerMissing).fix, None);
        let release = Fix::ReleaseGogFolder {
            folder,
            owner: "rimworld".to_owned(),
        };
        assert!(apply_fix(&f, &release).is_err());
        let (_, kept) = folder::list(&f.paths).unwrap().remove(0);
        assert_eq!(kept.unwrap().owner.as_deref(), Some("rimworld"));
    }

    /// Galaxy files for a folder with no state, as `(key, record, support)`.
    fn side_files(f: &Fixture, folder: &Path) -> (String, PathBuf, PathBuf) {
        let key = folder::key(folder);
        let record = folder::sidecar_file(&f.paths, folder);
        fs::create_dir_all(record.parent().unwrap()).unwrap();
        fs::write(&record, "{}").unwrap();
        let support = f.paths.gog_support_dir(&key);
        fs::create_dir_all(support.join("1")).unwrap();
        fs::write(support.join("1/setup.exe"), "").unwrap();
        (key, record, support)
    }

    #[test]
    fn nothing_is_cleared_when_the_trash_cant_be_read() {
        let f = Fixture::new();
        let gone = deleted(&f, "gone", None);
        let folder = f.root.join("rimworld");
        fs::create_dir_all(&folder).unwrap();
        save(&f, &state(&folder, Some("rimworld"), false));
        let (key, record, _) = side_files(&f, &f.root.join("other"));
        assert_eq!(f.check().fixes().len(), 3);
        let bad = f.paths.trash_dir().join("20260926T183000Z-a1b2c3d4");
        fs::create_dir_all(&bad).unwrap();
        fs::write(bad.join("manifest.toml"), "not a manifest").unwrap();

        let report = f.check();
        for code in [
            Code::GogFolderMissing,
            Code::GogOwnerMissing,
            Code::GogFilesStray,
        ] {
            assert!(codes(&report).contains(&code), "{code}");
        }
        assert_eq!(report.fixes(), []);
        for fix in [
            Fix::ForgetGogFolder { folder: gone },
            Fix::ReleaseGogFolder {
                folder,
                owner: "rimworld".to_owned(),
            },
            Fix::RemoveGogFiles {
                key,
                path: record.clone(),
            },
        ] {
            let error = apply_fix(&f, &fix).unwrap_err().to_string();
            assert!(
                error.contains("whether the trash still needs this"),
                "{error}"
            );
        }
        assert_eq!(folder::list(&f.paths).unwrap().len(), 2);
        assert!(record.exists());
    }

    #[test]
    fn nothing_is_cleared_when_the_trash_is_a_dead_link() {
        // Also where its unfinished work is marked.
        for pending in [false, true] {
            let f = Fixture::new();
            let folder = deleted(&f, "gone", None);
            assert_eq!(f.check().fixes().len(), 1);
            let link = if pending {
                crate::trash::pending_dir(&f.paths)
            } else {
                f.paths.trash_dir()
            };
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink(f.root.join("unplugged"), &link).unwrap();
            let forget = Fix::ForgetGogFolder { folder };
            assert!(!f.check().fixes().contains(&forget));
            assert!(apply_fix(&f, &forget).is_err());
        }
    }

    #[test]
    fn side_files_with_no_record_are_reported_and_cleared() {
        for only in [None, Some("record"), Some("support")] {
            let f = Fixture::new();
            let (_, record, support) = side_files(&f, &f.root.join("gone"));
            match only {
                Some("record") => fs::remove_dir_all(&support).unwrap(),
                Some(_) => fs::remove_file(&record).unwrap(),
                None => {}
            }
            let problem = f.only(Code::GogFilesStray);
            let shown = if only == Some("support") {
                &support
            } else {
                &record
            };
            assert_eq!(
                problem.message.to_string(),
                format!(
                    "GOG files {} belong to a game folder with no record",
                    f.paths.contract(shown).unwrap()
                )
            );
            fix_all(&f);
            assert!(!record.exists() && !support.exists());
            assert_eq!(f.codes(), []);
        }
    }

    #[test]
    fn side_files_stay_with_a_record_even_one_that_cant_be_read() {
        for text in [None, Some("not a state")] {
            let f = Fixture::new();
            let folder = f.root.join("rimworld");
            fs::create_dir_all(&folder).unwrap();
            let (key, record, support) = side_files(&f, &folder);
            let path = record.clone();
            let fix = Fix::RemoveGogFiles { key, path };
            match text {
                Some(text) => fs::write(folder::state_path(&f.paths, &folder), text).unwrap(),
                None => save(&f, &state(&folder, None, false)),
            }
            assert!(!f.codes().contains(&Code::GogFilesStray));
            // One written since the report counts too.
            assert!(apply_fix(&f, &fix).is_err());
            assert!(record.exists() && support.join("1/setup.exe").exists());
        }
    }

    #[test]
    fn side_files_a_trash_entry_names_wait_for_it() {
        let f = Fixture::new();
        let folder = f.root.join("rimworld");
        fs::create_dir_all(&folder).unwrap();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        save(&f, &state(&folder, Some("rimworld"), false));
        crate::trash::remove(&f.paths, "rimworld", false).unwrap();
        fs::remove_file(folder::state_path(&f.paths, &folder)).unwrap();
        let (key, record, _) = side_files(&f, &folder);
        assert_eq!(f.only(Code::GogFilesStray).fix, None);
        let path = record.clone();
        assert!(apply_fix(&f, &Fix::RemoveGogFiles { key, path }).is_err());
        assert!(record.exists());
    }

    #[test]
    fn side_files_wait_for_whoever_holds_the_folder() {
        let f = Fixture::new();
        let folder = f.root.join("rimworld");
        let (key, record, _) = side_files(&f, &folder);
        let _held = FolderLock::exclusive(&f.paths, &folder, NEVER).unwrap();
        assert!(folder::remove_side_files(&f.paths, &key, &|| true).is_err());
        assert!(record.exists());
    }

    #[test]
    fn a_name_that_is_no_folders_key_is_left_alone() {
        let f = Fixture::new();
        let odd = f.paths.gog_support_dir("notes");
        fs::create_dir_all(&odd).unwrap();
        assert_eq!(f.codes(), []);
        assert!(!folder::remove_side_files(&f.paths, "notes", NEVER).unwrap());
        assert!(!folder::remove_side_files(&f.paths, "../support/notes", NEVER).unwrap());
        assert!(odd.exists());
    }

    #[test]
    fn an_unreadable_state_is_reported() {
        let f = Fixture::new();
        let dir = f.paths.gog_folders_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("bad.toml"), "version = 9\nfolder = '/x'\n").unwrap();
        f.only(Code::GogStateInvalid);
    }

    #[test]
    fn a_portable_root_skips_host_gog_checks() {
        let f = Fixture::new();
        save(
            &f,
            &state(Path::new("/gone/rimworld"), Some("nobody"), true),
        );
        let portable = Fixture::xdg(&f.root, Some(&f.root.join("usb")));
        let report = check_all(&portable).unwrap();
        assert!(
            !report
                .problems
                .iter()
                .any(|problem| problem.area == Area::Gog),
            "{:#?}",
            report.problems
        );
    }

    #[test]
    fn folders_that_cant_be_looked_at_still_give_a_full_report() {
        use std::os::unix::fs::PermissionsExt;

        let f = Fixture::new();
        f.native("lost", "gog_id = '2'\n");
        // A parent component that is now a file.
        let file = f.root.join("was-a-dir");
        fs::write(&file, "").unwrap();
        let not_a_dir = file.join("game");
        save(&f, &state(&not_a_dir, None, false));
        // A parent that can't be searched.
        let locked = f.root.join("locked");
        fs::create_dir_all(locked.join("game")).unwrap();
        let denied = locked.join("game");
        save(&f, &state(&denied, None, false));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::symlink_metadata(&denied).is_ok();

        let report = f.check();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let unchecked: Vec<&Problem> = report
            .problems
            .iter()
            .filter(|problem| problem.code == Code::GogFolderMissing)
            .collect();
        assert!(
            unchecked.iter().any(|problem| problem
                .message
                .to_string()
                .contains("was-a-dir/game can't be checked")),
            "{:#?}",
            report.problems
        );
        // Running as root sees through the permissions.
        if !readable {
            assert!(
                unchecked.iter().any(|problem| problem
                    .message
                    .to_string()
                    .contains("locked/game can't be checked")),
                "{:#?}",
                report.problems
            );
        }
        assert!(unchecked.iter().all(|problem| problem.fix.is_none()));
        assert!(codes(&report).contains(&Code::GogStateMissing));
    }

    #[test]
    fn validate_name_shows_an_unreadable_state_that_could_be_its_own() {
        let f = Fixture::new();
        f.native("rimworld", &format!("gog_id = '{ID}'\n"));
        f.native("plain", "");
        let dir = f.paths.gog_folders_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("bad.toml"), "version = 9\nfolder = '/x'\n").unwrap();
        let one = check_environment(&f.paths, "rimworld").unwrap();
        assert_eq!(codes(&one), [Code::GogStateInvalid, Code::GogStateMissing]);
        assert_eq!(
            one.problems[0]
                .message
                .to_string()
                .matches("bad.toml")
                .count(),
            1,
            "{}",
            one.problems[0].message
        );
        let plain = check_environment(&f.paths, "plain").unwrap();
        assert!(plain.problems.is_empty(), "{:#?}", plain.problems);
    }

    #[test]
    fn validate_name_shows_an_unreadable_state_when_its_config_doesnt_parse() {
        let f = Fixture::new();
        f.write_config("broken", "kind = [");
        let dir = f.paths.gog_folders_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("bad.toml"), "version = 9\nfolder = '/x'\n").unwrap();
        let one = check_environment(&f.paths, "broken").unwrap();
        assert_eq!(
            codes(&one),
            [Code::EnvironmentConfigInvalid, Code::GogStateInvalid]
        );
    }
}

#[test]
fn deprecated_keys_are_reported_in_every_kind_of_config() {
    let f = Fixture::new();
    f.global("test_old_stop_timeout = 3\n");
    f.template("coop", "test_old_tags = ['game']\n");
    f.wine(
        "zomboid",
        "test_old_gamemode = false\n[targets.game]\ntest_old_exe = 'C:\\Game\\game.exe'\n",
    );
    let art = f.art_dir("zomboid");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("art.toml"), "test_old_game = 5\n").unwrap();

    let report = f.check();
    let found: Vec<&Problem> = report
        .problems
        .iter()
        .filter(|problem| problem.code == Code::DeprecatedKey)
        .collect();
    assert_eq!(found.len(), 5, "{:#?}", report.problems);
    assert_eq!(report.errors(), 0, "{:#?}", report.problems);
    for problem in &found {
        assert_eq!(problem.level, Level::Warning);
        assert_eq!(problem.area, Area::Config);
    }
    let global = found
        .iter()
        .find(|problem| {
            problem
                .message
                .to_string()
                .contains("test_old_stop_timeout")
        })
        .unwrap();
    assert_eq!(global.environment, None);
    assert_eq!(
        global.message,
        format!(
            "{}/config.toml: `test_old_stop_timeout` is deprecated since wineo 0.0.0; use `stop_timeout`",
            tilde_config()
        )
    );
    assert_eq!(
        global.fix,
        Some(Fix::RenameDeprecatedKeys(deprecated::Config::Global))
    );
    let template = found
        .iter()
        .find(|problem| problem.message.to_string().contains("test_old_tags"))
        .unwrap();
    assert_eq!(template.template.as_deref(), Some("coop"));
    let target = found
        .iter()
        .find(|problem| {
            problem
                .message
                .to_string()
                .contains("targets.game.test_old_exe")
        })
        .unwrap();
    assert_eq!(target.environment.as_deref(), Some("zomboid"));
    assert!(
        target
            .message
            .to_string()
            .contains("use `targets.game.exe`")
    );
    let art = found
        .iter()
        .find(|problem| problem.message.to_string().contains("`test_old_game`"))
        .unwrap();
    assert_eq!(
        art.fix,
        Some(Fix::RenameDeprecatedKeys(deprecated::Config::Art(
            "zomboid".to_owned()
        )))
    );
    // One rename per file, however many keys it has.
    assert_eq!(
        report
            .fixes()
            .iter()
            .filter(|fix| matches!(fix, Fix::RenameDeprecatedKeys(_)))
            .count(),
        4
    );

    let report = check_environment(&f.paths, "zomboid").unwrap();
    assert_eq!(
        report
            .problems
            .iter()
            .filter(|problem| problem.code == Code::DeprecatedKey)
            .count(),
        3,
        "{:#?}",
        report.problems
    );

    for fix in f.check().fixes() {
        apply(&f.paths, &fix, no_download).unwrap();
    }
    let report = f.check();
    assert!(
        !codes(&report).contains(&Code::DeprecatedKey),
        "{:#?}",
        report.problems
    );
    assert_eq!(report.errors(), 0, "{:#?}", report.problems);
    assert_eq!(
        fs::read_to_string(f.paths.global_config()).unwrap(),
        "stop_timeout = 3\nschema_version = 1\n"
    );
    assert_eq!(
        fs::read_to_string(f.paths.templates_dir().join("coop.toml")).unwrap(),
        "tags = ['game']\nschema_version = 1\n"
    );
    assert_eq!(
        fs::read_to_string(f.art_dir("zomboid").join("art.toml")).unwrap(),
        "game = 5\nschema_version = 1\n"
    );
}

#[test]
fn both_spellings_are_the_files_invalid_config_error() {
    let f = Fixture::new();
    f.global("stop_timeout = 3\ntest_old_stop_timeout = 3\n");
    f.template("coop", "tags = []\ntest_old_tags = []\n");
    f.wine("zomboid", "gamemode = true\ntest_old_gamemode = true\n");
    let codes = f.codes();
    for code in [
        Code::GlobalConfigInvalid,
        Code::TemplateInvalid,
        Code::EnvironmentConfigInvalid,
    ] {
        assert!(codes.contains(&code), "{codes:?}");
    }
    assert!(!codes.contains(&Code::DeprecatedKey), "{codes:?}");
    let problem = f.only(Code::EnvironmentConfigInvalid);
    assert!(
        problem.message.to_string().contains("`test_old_gamemode`"),
        "{}",
        problem.message
    );
    assert!(
        problem.message.to_string().contains("`gamemode`"),
        "{}",
        problem.message
    );

    let f = Fixture::new();
    f.wine("zomboid", HEALTHY);
    let art = f.art_dir("zomboid");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("art.toml"), "game = 5\ntest_old_game = 5\n").unwrap();
    assert!(f.codes().contains(&Code::ArtConfigInvalid));
}

#[test]
fn the_rename_fix_keeps_comments_and_order() {
    let f = Fixture::new();
    f.wine(
        "zomboid",
        "# launch settings\ntest_old_gamemode = true # on\nmangohud = false\n\n[targets.game]\n# the game\ntest_old_exe = 'C:\\Game\\game.exe'\nargs = ['-x']\n",
    );
    let path = f.paths.environment_config("zomboid");
    let before = fs::read_to_string(&path).unwrap();
    let problem = f
        .check()
        .problems
        .into_iter()
        .find(|problem| problem.code == Code::DeprecatedKey)
        .unwrap();
    apply(&f.paths, fix(&problem), no_download).unwrap();
    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(
        after,
        before
            .replace("test_old_gamemode = true", "gamemode = true")
            .replace("test_old_exe =", "exe =")
            .replace(
                "mangohud = false\n",
                "mangohud = false\nschema_version = 1\n"
            )
    );
    assert!(!f.codes().contains(&Code::DeprecatedKey));
    // Nothing left to rename, so a second run changes nothing.
    apply(&f.paths, fix(&problem), no_download).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), after);
}

fn write_library(f: &Fixture, text: &str) {
    let path = f.paths.library_file();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn library_problems(report: &Report) -> Vec<(Code, Option<String>, Option<String>, String)> {
    report
        .problems
        .iter()
        .filter(|problem| problem.area == Area::Library)
        .map(|problem| {
            (
                problem.code,
                problem.environment.clone(),
                problem.stray.clone(),
                problem.message.to_string(),
            )
        })
        .collect()
}

#[test]
fn a_clean_library_reports_nothing() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    assert_eq!(library_problems(&f.check()), []);
    write_library(
        &f,
        "schema_version = 1\n[view]\nsort = \"added\"\n[environments.hades]\nfavorite = true\n",
    );
    assert_eq!(library_problems(&f.check()), []);
    assert_eq!(
        library_problems(&check_environment(&f.paths, "hades").unwrap()),
        []
    );
}

#[test]
fn bad_preset_fields_are_warnings_and_a_preset_is_never_a_stray_entry() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    write_library(
        &f,
        "schema_version = 1\n[presets.gone]\nsort = \"added\"\nstores = [\"itch\"]\nfuture = 1\n",
    );
    let report = f.check();
    assert_eq!(
        library_problems(&report),
        [
            (
                Code::LibraryFieldInvalid,
                None,
                None,
                "library.toml: presets.gone.stores: expected a list of store ids: steam, gog, epic, amazon, found \"itch\"".to_owned()
            ),
            (
                Code::LibraryKeyUnknown,
                None,
                None,
                "library.toml: presets.gone.future: unknown key, ignored".to_owned()
            ),
        ]
    );
    assert!(
        report
            .problems
            .iter()
            .filter(|problem| problem.area == Area::Library)
            .all(|problem| problem.fix.is_none())
    );
}

#[test]
fn library_fields_unknown_keys_and_stray_entries_are_reported() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    write_library(
        &f,
        "schema_version = 1\nzoom = 2\n[view]\nsort = \"random\"\n[environments.hades]\nfavorite = \"yes\"\nfuture_entry = \"x\"\n[environments.gone]\nfavorite = \"yes\"\n",
    );
    let report = f.check();
    let hades = Some("hades".to_owned());
    assert_eq!(
        library_problems(&report),
        [
            (
                Code::LibraryKeyUnknown,
                None,
                None,
                "library.toml: zoom: unknown key, ignored".to_owned()
            ),
            (
                Code::LibraryFieldInvalid,
                None,
                None,
                "library.toml: view.sort: expected one of name, last-played, playtime, added, source, tags, found \"random\"".to_owned()
            ),
            (
                Code::LibraryFieldInvalid,
                hades.clone(),
                None,
                "library.toml: environments.hades.favorite: expected true or false, found \"yes\"".to_owned()
            ),
            (
                Code::LibraryKeyUnknown,
                hades,
                None,
                "library.toml: environments.hades.future_entry: unknown key, ignored".to_owned()
            ),
            (
                Code::LibraryEntryStray,
                None,
                Some("gone".to_owned()),
                "library.toml has an entry for gone, which doesn't exist".to_owned()
            ),
        ]
    );
    let fixes: Vec<_> = report
        .problems
        .iter()
        .filter(|problem| problem.area == Area::Library)
        .map(|problem| problem.fix.clone())
        .collect();
    assert_eq!(
        fixes,
        [None, None, None, None, Some(Fix::RemoveStrayLibraryEntries)]
    );
}

#[test]
fn a_damaged_answer_about_game_details_is_reported() {
    let f = Fixture::new();
    write_library(
        &f,
        "[details]\nlookup = \"yes\"\nstrip_done = 1\nnewer = 3\n",
    );
    let report = check_all(&f.paths).unwrap();
    let said: Vec<String> = library_problems(&report)
        .into_iter()
        .map(|(_, _, _, said)| said)
        .collect();
    assert_eq!(
        said,
        [
            "library.toml: details.lookup: expected true or false, found \"yes\"",
            "library.toml: details.strip_done: expected true or false, found 1",
            "library.toml: details.newer: unknown key, ignored",
        ]
    );
    write_library(&f, "[details]\nlookup = false\nstrip_done = true\n");
    assert_eq!(library_problems(&check_all(&f.paths).unwrap()), []);
}

#[test]
fn a_damaged_steam_number_and_one_a_game_cannot_have_are_warnings() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    f.wine("halo", HEALTHY);
    fs::write(
        f.paths.environment_config("native"),
        "schema_version = 1\nkind = \"native\"\n",
    )
    .unwrap();
    write_library(
        &f,
        "[environments.hades]\napp_id = \"0007\"\n[environments.halo]\napp_id = \"7\"\n[environments.native]\napp_id = \"7\"\n",
    );
    let expected = [
        (
            Code::LibraryFieldInvalid,
            Some("hades".to_owned()),
            None,
            "library.toml: environments.hades.app_id: expected a Steam number in quotes, with no 0 in front, found \"0007\"".to_owned(),
        ),
        (
            Code::LibraryFieldInvalid,
            Some("native".to_owned()),
            None,
            "library.toml: environments.native.app_id: ignored. A native game can't be given a Steam number. Only Windows games can.".to_owned(),
        ),
    ];
    assert_eq!(library_problems(&f.check()), expected);
    let only = check_environment(&f.paths, "native").unwrap();
    assert_eq!(library_problems(&only), expected[1..]);
}

#[test]
fn check_environment_reports_only_its_own_library_entry() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    f.wine("celeste", HEALTHY);
    write_library(
        &f,
        "zoom = 2\n[view]\nlayout = 1\n[environments.hades]\nfavorite = 1\n[environments.celeste]\nhidden = 1\n[environments.gone]\n",
    );
    let report = check_environment(&f.paths, "hades").unwrap();
    assert_eq!(
        library_problems(&report),
        [(
            Code::LibraryFieldInvalid,
            Some("hades".to_owned()),
            None,
            "library.toml: environments.hades.favorite: expected true or false, found 1".to_owned()
        )]
    );

    write_library(
        &f,
        "[environments.hades]\nfavorite = true\n[environments.hades]\n",
    );
    let problem = check_environment(&f.paths, "hades")
        .unwrap()
        .problems
        .into_iter()
        .find(|problem| problem.code == Code::LibraryInvalid)
        .unwrap();
    assert_eq!(problem.fix, Some(Fix::RepairLibrary));
}

#[test]
fn an_unreadable_library_is_one_error_with_a_repair() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    write_library(
        &f,
        "schema_version = 1\n\n[environments.gone]\nfavorite true\n",
    );
    let report = f.check();
    let problems = library_problems(&report);
    assert_eq!(problems.len(), 1, "{problems:#?}");
    let (code, environment, _, message) = &problems[0];
    assert_eq!(
        (*code, environment.as_deref()),
        (Code::LibraryInvalid, None)
    );
    assert!(
        message.starts_with("library.toml can't be read (line 4: "),
        "{message}"
    );
    assert!(report.fixes().contains(&Fix::RepairLibrary));
}

#[test]
fn a_library_from_a_newer_wineo_offers_no_repair() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    write_library(&f, "schema_version = 3\n");
    let problem = f.only(Code::LibraryInvalid);
    assert_eq!(problem.fix, None);
    assert_eq!(
        problem.message,
        "library.toml was written by a newer wineo; update wineo to use it."
    );

    // A newer version still counts in a file that doesn't parse.
    write_library(
        &f,
        "schema_version = 2\n[environments.hades]\nfavorite = true\nbroken =\n",
    );
    assert_eq!(f.only(Code::LibraryInvalid).fix, None);

    write_library(&f, "schema_version = 0\n");
    assert_eq!(f.only(Code::LibraryInvalid).fix, Some(Fix::RepairLibrary));
}

#[test]
fn repairing_the_library_returns_its_report() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    let broken = "[environments.hades]\nfavorite = true\n[environments.hades]\n";
    write_library(&f, broken);
    let notes = apply(&f.paths, &Fix::RepairLibrary, no_download).unwrap();
    let [Note::LibraryRepaired(report)] = notes.as_slice() else {
        panic!("{notes:?}");
    };
    assert_eq!((report.entries, report.full), (1, 1));
    assert_eq!(fs::read_to_string(&report.backup).unwrap(), broken);
    assert!(notes[0].to_string().starts_with(
        "Recovered the one recognized entry.\nOriginal saved as library.toml.broken-"
    ));
    assert_eq!(library_problems(&f.check()), []);
    assert!(crate::library::load(&f.paths).environments["hades"].favorite);

    // Nothing left to repair.
    assert_eq!(
        apply(&f.paths, &Fix::RepairLibrary, no_download).unwrap(),
        []
    );
}

#[test]
fn entries_pending_in_the_trash_are_not_stray() {
    let f = Fixture::new();
    f.wine("kept", HEALTHY);
    f.wine("gone", HEALTHY);
    let entry = crate::trash::remove(&f.paths, "gone", false).unwrap();
    write_library(
        &f,
        "[environments.kept]\n[environments.gone]\nfavorite = 1\n",
    );
    let stray = f.only(Code::LibraryEntryStray);
    assert_eq!(stray.stray.as_deref(), Some("gone"));

    let manifest = f.paths.trash_dir().join(&entry.id).join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(text.contains("phase = \"trashed\""), "{text}");
    fs::write(
        &manifest,
        text.replace("phase = \"trashed\"", "phase = \"removing\""),
    )
    .unwrap();
    let report = f.check();
    assert!(
        report
            .problems
            .iter()
            .any(|problem| problem.code == Code::TrashInterrupted)
    );
    assert_eq!(library_problems(&report), []);

    // The fix works the names out again and keeps the pending one too.
    let before = fs::read_to_string(f.paths.library_file()).unwrap();
    apply(&f.paths, &Fix::RemoveStrayLibraryEntries, no_download).unwrap();
    assert_eq!(fs::read_to_string(f.paths.library_file()).unwrap(), before);
}

#[test]
fn removing_stray_entries_leaves_every_other_byte_alone() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    f.wine("celeste", HEALTHY);
    let text = r#"schema_version = 1
# my library
future = "kept"

[view]
sort = "added" # newest first

[environments.hades]
favorite = true
odd   =   "spacing"

[environments.gone]
hidden = true

[environments.celeste]
hidden = true

[environments."old demo"]
favorite = "yes"
"#;
    write_library(&f, text);
    let report = f.check();
    let strays: Vec<_> = report
        .problems
        .iter()
        .filter(|problem| problem.code == Code::LibraryEntryStray)
        .collect();
    assert_eq!(strays.len(), 2);
    assert_eq!(report.fixes(), [Fix::RemoveStrayLibraryEntries]);

    apply(&f.paths, &Fix::RemoveStrayLibraryEntries, no_download).unwrap();

    assert_eq!(
        fs::read_to_string(f.paths.library_file()).unwrap(),
        text.replace("[environments.gone]\nhidden = true\n\n", "")
            .replace("\n[environments.\"old demo\"]\nfavorite = \"yes\"\n", "")
    );
    assert!(!f.codes().contains(&Code::LibraryEntryStray));
}

#[test]
fn removing_stray_entries_keeps_one_created_since_the_check() {
    let f = Fixture::new();
    write_library(
        &f,
        "schema_version = 1\n[environments.later]\nfavorite = true\n",
    );
    assert_eq!(
        f.only(Code::LibraryEntryStray).stray.as_deref(),
        Some("later")
    );
    f.wine("later", HEALTHY);
    let before = fs::read_to_string(f.paths.library_file()).unwrap();
    apply(&f.paths, &Fix::RemoveStrayLibraryEntries, no_download).unwrap();
    assert_eq!(fs::read_to_string(f.paths.library_file()).unwrap(), before);
}

#[test]
fn removing_stray_entries_never_writes_an_unreadable_file() {
    let f = Fixture::new();
    let broken = "[environments.gone]\nfavorite true\n";
    write_library(&f, broken);
    assert!(apply(&f.paths, &Fix::RemoveStrayLibraryEntries, no_download).is_err());
    assert_eq!(fs::read_to_string(f.paths.library_file()).unwrap(), broken);
}

fn write_theme(f: &Fixture, id: &str, text: &str) {
    fs::create_dir_all(f.paths.themes_dir()).unwrap();
    fs::write(f.paths.themes_dir().join(format!("{id}.toml")), text).unwrap();
}

#[test]
fn a_good_appearance_reports_nothing() {
    let f = Fixture::new();
    write_theme(&f, "soft", "name = \"Soft\"\nkind = \"light\"\n");
    write_library(
        &f,
        "schema_version = 1\n[appearance]\nfollow_system = true\ndark = \"dracula\"\nlight = \"custom:soft\"\ntheme = \"catppuccin-latte\"\nimprove_readability = true\n",
    );
    assert_eq!(library_problems(&f.check()), []);
    assert!(!f.codes().contains(&Code::ThemeInvalid));
}

#[test]
fn an_unusable_theme_id_warns_with_no_fix() {
    let f = Fixture::new();
    write_theme(&f, "broken", "name = \n");
    write_theme(&f, "night", "kind = \"dark\"\n");
    write_library(
        &f,
        "schema_version = 1\n[appearance]\ndark = \"daylight\"\nlight = \"custom:night\"\ntheme = \"custom:gone\"\n",
    );
    let report = f.check();
    let problems: Vec<_> = report
        .problems
        .iter()
        .filter(|problem| problem.area == Area::Library)
        .collect();
    let codes: Vec<_> = problems.iter().map(|problem| problem.code).collect();
    assert_eq!(
        codes,
        [
            Code::LibraryFieldInvalid,
            Code::LibraryFieldInvalid,
            Code::LibraryFieldInvalid,
            Code::ThemeInvalid,
        ]
    );
    assert!(problems.iter().all(|problem| problem.fix.is_none()));
    assert!(
        problems[0]
            .message
            .to_string()
            .contains("appearance.dark: expected a dark theme")
    );
    assert!(
        problems[1]
            .message
            .to_string()
            .contains("appearance.light: expected a light theme")
    );
    assert!(
        problems[2]
            .message
            .to_string()
            .contains("gone.toml is missing")
    );

    write_library(&f, "schema_version = 1\n[appearance]\ntheme = \"nope\"\n");
    let problem = f.only(Code::LibraryFieldInvalid);
    assert!(
        problem
            .message
            .to_string()
            .contains("appearance.theme: expected a built-in theme")
    );
    assert_eq!(problem.fix, None);
}

#[test]
fn a_theme_file_that_does_not_parse_warns_without_a_fix() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    write_theme(&f, "good", "name = \"Good\"\n");
    write_theme(&f, "bad", "name = \n");
    write_theme(&f, "newer", "schema_version = 2\n");
    let problem = f.only(Code::ThemeInvalid);
    assert_eq!(problem.level, Level::Warning);
    assert_eq!(problem.area, Area::Library);
    assert_eq!(problem.fix, None);
    assert_eq!(problem.environment, None);
    assert!(
        problem
            .message
            .to_string()
            .contains("bad.toml can't be read as a theme (line 1"),
        "{}",
        problem.message
    );
    assert!(!problem.message.to_string().contains("good"));

    // A themes folder is global, so one environment's report leaves it out.
    let report = check_environment(&f.paths, "hades").unwrap();
    assert!(!codes(&report).contains(&Code::ThemeInvalid));
}

mod epic_games {
    use super::*;
    use crate::epic::game::{Record, RecordLock, Work};
    use crate::epic::legendary::{Found, Missing};

    const NEVER: &dyn Fn() -> bool = &|| false;
    const APP: &str = "AppOffline";

    fn no_legendary() -> std::result::Result<Found, crate::epic::Error> {
        Ok(Found::Missing(Missing {
            older_on_path: None,
        }))
    }

    fn not_asked() -> std::result::Result<Found, crate::epic::Error> {
        panic!("Legendary was looked for without an Epic game")
    }

    /// The game's folder, made, with a record of it installed at 1.0.
    fn game(f: &Fixture, app: &str, mark: Option<Work>) -> PathBuf {
        let folder = f.root.join("Games").join(app);
        fs::create_dir_all(&folder).unwrap();
        let mut record = Record {
            installed_version: Some("1.0".to_owned()),
            ..Record::new(app, folder.clone())
        };
        let lock = RecordLock::exclusive(&f.paths, app, NEVER).unwrap();
        lock.write(&f.paths, &record).unwrap();
        if let Some(work) = mark {
            lock.mark(&f.paths, &mut record, work, app).unwrap();
        }
        folder
    }

    /// Legendary's `installed.json`, as `(app, folder, version)`.
    fn legendary_has(f: &Fixture, games: &[Installed]) {
        let state = crate::epic::state_dir(&f.paths);
        fs::create_dir_all(&state).unwrap();
        let games: serde_json::Map<String, serde_json::Value> = games
            .iter()
            .map(|(app, folder, version)| {
                (
                    (*app).to_owned(),
                    serde_json::json!({
                        "app_name": app,
                        "install_path": folder,
                        "version": version,
                        "can_run_offline": true,
                    }),
                )
            })
            .collect();
        fs::write(
            state.join("installed.json"),
            serde_json::to_string(&games).unwrap(),
        )
        .unwrap();
    }

    /// An entry of Legendary's `installed.json`: app, folder, and version.
    type Installed<'a> = (&'a str, &'a Path, &'a str);

    fn epic(f: &Fixture, name: &str, app: &str) {
        f.wine(name, &format!("epic_id = '{app}'\n{HEALTHY}"));
    }

    fn report_with(
        f: &Fixture,
        selected: Option<&str>,
        legendary: &dyn Fn() -> std::result::Result<Found, crate::epic::Error>,
    ) -> Report {
        let names = environment::names(&f.paths).unwrap();
        let mut report = Report::default();
        check_epic(
            &f.paths,
            selected,
            &names,
            &BTreeSet::new(),
            legendary,
            &mut report,
        );
        report
    }

    /// Only the record checks: Legendary counts as found.
    fn records(f: &Fixture, selected: Option<&str>) -> Report {
        let mut report = report_with(f, selected, &no_legendary);
        report
            .problems
            .retain(|problem| problem.code != Code::EpicLegendaryMissing);
        report
    }

    fn messages(report: &Report) -> Vec<(Code, Option<&str>, &str)> {
        report
            .problems
            .iter()
            .map(|problem| {
                (
                    problem.code,
                    problem.environment.as_deref(),
                    problem.message.english(),
                )
            })
            .collect()
    }

    #[test]
    fn a_game_that_agrees_with_legendary_is_fine() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let folder = game(&f, APP, None);
        legendary_has(&f, &[(APP, &folder, "1.0")]);
        assert!(records(&f, None).problems.is_empty());
        assert!(records(&f, Some("fowl")).problems.is_empty());
    }

    #[test]
    fn an_epic_id_without_a_record_is_an_error() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let problem = f.only(Code::EpicRecordMissing);
        assert_eq!(problem.environment.as_deref(), Some("fowl"));
        assert_eq!(
            problem.message,
            "fowl's Epic record is missing. Repair it with wineo update fowl --repair."
        );
        assert_eq!((problem.level, problem.area), (Level::Error, Area::Epic));
        let one = check_environment(&f.paths, "fowl").unwrap();
        assert!(codes(&one).contains(&Code::EpicRecordMissing));
    }

    #[test]
    fn a_record_that_disagrees_with_legendary_says_how() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let folder = game(&f, APP, None);
        let elsewhere = f.root.join("Elsewhere");
        let cases: [(&[Installed], String); 3] = [
            (
                &[],
                "fowl's Epic game isn't in Legendary's record of installed games. Repair it with wineo update fowl --repair.".to_owned(),
            ),
            (
                &[(APP, &elsewhere, "1.0")],
                format!(
                    "fowl's Epic game is in {}, but Legendary has it in {}. Repair it with wineo update fowl --repair.",
                    folder.display(),
                    elsewhere.display()
                ),
            ),
            (
                &[(APP, &folder, "1.1")],
                "fowl's Epic game is version 1.0, but Legendary has 1.1. Repair it with wineo update fowl --repair.".to_owned(),
            ),
        ];
        for (installed, message) in cases {
            legendary_has(&f, installed);
            assert_eq!(
                messages(&records(&f, None)),
                [(Code::EpicRecordMismatch, Some("fowl"), message.as_str())]
            );
        }
        // No installed.json at all is nothing installed.
        fs::remove_file(crate::epic::state_dir(&f.paths).join("installed.json")).unwrap();
        assert_eq!(codes(&records(&f, None)), [Code::EpicRecordMismatch]);
    }

    #[test]
    fn a_game_no_environment_owns_points_at_forget() {
        let f = Fixture::new();
        game(&f, APP, None);
        assert_eq!(
            messages(&records(&f, None)),
            [(
                Code::EpicRecordMismatch,
                None,
                "Epic game AppOffline isn't in Legendary's record of installed games. Forget it with wineo import epic --forget AppOffline."
            )]
        );
    }

    #[test]
    fn an_unreadable_installed_json_is_reported_once() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        game(&f, APP, None);
        game(&f, "Other", None);
        let state = crate::epic::state_dir(&f.paths);
        fs::create_dir_all(&state).unwrap();
        fs::write(state.join("installed.json"), "{").unwrap();
        let report = records(&f, None);
        assert_eq!(codes(&report), [Code::EpicRecordMismatch]);
        assert!(
            report.problems[0]
                .message
                .to_string()
                .starts_with("Legendary's record of installed games can't be read: "),
            "{}",
            report.problems[0].message
        );
    }

    #[test]
    fn a_mark_is_reported_with_the_command_that_finishes_it() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let folder = game(&f, APP, Some(Work::Update));
        // Work in between is never compared with Legendary or the folder.
        fs::remove_dir(&folder).unwrap();
        assert_eq!(
            messages(&records(&f, None)),
            [(
                Code::EpicUnfinished,
                Some("fowl"),
                "fowl's game folder is mid-update. Finish it with wineo update fowl."
            )]
        );
        let other = game(&f, "Other", Some(Work::Install));
        let report = records(&f, None);
        assert_eq!(
            report.problems[1].message,
            format!(
                "Epic game Other's install in {} didn't finish. Finish it with wineo import epic --game Other.",
                other.display()
            )
        );
        // One environment's report leaves other games out.
        assert_eq!(codes(&records(&f, Some("fowl"))), [Code::EpicUnfinished]);
    }

    #[test]
    fn a_missing_folder_is_a_warning() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let folder = game(&f, APP, None);
        fs::remove_dir(&folder).unwrap();
        let report = records(&f, None);
        assert_eq!(
            messages(&report),
            [(
                Code::EpicFolderMissing,
                Some("fowl"),
                format!("Epic game folder {} is missing.", folder.display()).as_str()
            )]
        );
        assert_eq!(report.problems[0].level, Level::Warning);
        assert_eq!(report.problems[0].fix, None);
    }

    #[test]
    fn two_environments_with_one_game_are_an_error() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        epic(&f, "fowl-copy", APP);
        let folder = game(&f, APP, None);
        legendary_has(&f, &[(APP, &folder, "1.0")]);
        let taken = "fowl-copy and fowl both have epic_id AppOffline, and one environment owns a game. Remove the copy with wineo rm.";
        assert_eq!(
            messages(&records(&f, None)),
            [(Code::EpicIdTaken, Some("fowl-copy"), taken)]
        );
        assert_eq!(codes(&records(&f, Some("fowl"))), []);
        assert_eq!(codes(&records(&f, Some("fowl-copy"))), [Code::EpicIdTaken]);
        // An environment in the trash owns nothing.
        let names = environment::names(&f.paths).unwrap();
        let mut report = Report::default();
        let pending = BTreeSet::from(["fowl-copy".to_owned()]);
        check_epic(&f.paths, None, &names, &pending, &no_legendary, &mut report);
        assert_eq!(codes(&report), [Code::EpicLegendaryMissing]);
    }

    #[test]
    fn an_unreadable_record_is_shown_where_it_could_matter() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        f.wine("notepad", HEALTHY);
        let path = crate::epic::game::record_path(&f.paths, APP);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "app_name = 'AppOffline'\n").unwrap();
        let report = records(&f, None);
        assert_eq!(codes(&report), [Code::EpicRecordInvalid]);
        assert!(
            report.problems[0]
                .message
                .to_string()
                .ends_with("isn't a valid Epic game record (missing field `folder`)"),
            "{}",
            report.problems[0].message
        );
        // It could be fowl's, but notepad names no game.
        assert_eq!(codes(&records(&f, Some("fowl"))), [Code::EpicRecordInvalid]);
        assert_eq!(codes(&report_with(&f, Some("notepad"), &not_asked)), []);
    }

    #[test]
    fn legendary_is_looked_for_only_once_an_epic_game_exists() {
        let f = Fixture::new();
        f.wine("notepad", HEALTHY);
        assert!(report_with(&f, None, &not_asked).problems.is_empty());
        game(&f, APP, Some(Work::Install));
        let report = report_with(&f, None, &no_legendary);
        let problem = report
            .problems
            .iter()
            .find(|problem| problem.code == Code::EpicLegendaryMissing)
            .unwrap();
        assert_eq!(
            problem.message,
            "Epic games need Legendary, and none was found. wineo offers to download it the next time Epic needs it, or set [epic] legendary."
        );
        assert_eq!(
            (problem.level, problem.environment.as_deref()),
            (Level::Warning, None)
        );
        assert!(
            !codes(&report_with(&f, Some("notepad"), &not_asked))
                .contains(&Code::EpicLegendaryMissing)
        );
    }

    #[test]
    fn a_config_that_cant_be_read_may_still_own_a_game() {
        let f = Fixture::new();
        // Raw TOML with the key, refused as a config: native can't have it.
        f.write_config("fowl", "kind = 'native'\nepic_id = 'AppOffline'\n");
        // Not TOML at all.
        f.write_config("broken", "epic_id = \n");
        f.wine("notepad", HEALTHY);
        let warning = |report: &Report| codes(report).contains(&Code::EpicLegendaryMissing);
        assert!(warning(&report_with(&f, None, &no_legendary)));
        assert!(warning(&report_with(&f, Some("fowl"), &no_legendary)));
        // A config that isn't TOML may own a game but doesn't show one.
        assert!(!warning(&report_with(&f, Some("broken"), &not_asked)));
        assert!(!warning(&report_with(&f, Some("notepad"), &not_asked)));

        let path = crate::epic::game::record_path(&f.paths, APP);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "app_name = 'AppOffline'\n").unwrap();
        for name in ["fowl", "broken"] {
            assert_eq!(
                codes(&report_with(&f, Some(name), &no_legendary)),
                [Code::EpicRecordInvalid, Code::EpicLegendaryMissing],
                "{name}"
            );
        }
        assert_eq!(codes(&report_with(&f, Some("notepad"), &not_asked)), []);
    }

    #[test]
    fn a_version_only_one_side_has_is_a_disagreement() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let folder = f.root.join("Games").join(APP);
        fs::create_dir_all(&folder).unwrap();
        RecordLock::exclusive(&f.paths, APP, NEVER)
            .unwrap()
            .write(&f.paths, &Record::new(APP, folder.clone()))
            .unwrap();
        legendary_has(&f, &[(APP, &folder, "1.1")]);
        assert_eq!(
            messages(&records(&f, None)),
            [(
                Code::EpicRecordMismatch,
                Some("fowl"),
                "fowl's Epic game has no version recorded, but Legendary has 1.1. Repair it with wineo update fowl --repair."
            )]
        );

        game(&f, APP, None);
        let state = crate::epic::state_dir(&f.paths);
        fs::write(
            state.join("installed.json"),
            serde_json::json!({APP: {"install_path": folder}}).to_string(),
        )
        .unwrap();
        assert_eq!(
            messages(&records(&f, None)),
            [(
                Code::EpicRecordMismatch,
                Some("fowl"),
                "fowl's Epic game is version 1.0, but Legendary has no version for it. Repair it with wineo update fowl --repair."
            )]
        );
    }

    #[test]
    // The fake Legendary only works on Linux.
    #[cfg(target_os = "linux")]
    fn legendary_that_is_too_old_or_unusable_is_named() {
        let f = Fixture::new();
        epic(&f, "fowl", APP);
        let older = || {
            Ok(Found::Missing(Missing {
                older_on_path: Some((
                    PathBuf::from("/usr/bin/legendary"),
                    crate::epic::Version::new(0, 20, 34),
                )),
            }))
        };
        let warning = |report: Report| {
            report
                .problems
                .into_iter()
                .find(|problem| problem.code == Code::EpicLegendaryMissing)
                .map(|problem| problem.message)
        };
        assert_eq!(
            warning(report_with(&f, Some("fowl"), &older)).unwrap(),
            "Epic games need Legendary 0.21.1 or newer, and /usr/bin/legendary is 0.20.34. wineo offers to download it the next time Epic needs it, or set [epic] legendary."
        );
        let python = || Err(crate::epic::Error::Python);
        assert_eq!(
            warning(report_with(&f, None, &python)).unwrap(),
            "Epic needs Python 3.10 or newer to run Legendary."
        );
        // A usable one, found as wineo would, is no problem.
        let setup = crate::epic::fake::Setup::new();
        setup.on_path(&crate::epic::fake::Fake::default());
        let found = || {
            crate::epic::legendary::find_with(
                &setup.paths,
                None,
                setup.env(),
                &crate::cancel::Token::new(),
            )
        };
        assert_eq!(warning(report_with(&f, None, &found)), None);
        assert!(setup.sweep().is_empty());
    }

    #[test]
    fn a_portable_root_skips_host_epic_checks() {
        let f = Fixture::new();
        game(&f, APP, Some(Work::Update));
        let portable = Fixture::xdg(&f.root, Some(&f.root.join("usb")));
        let report = check_all(&portable).unwrap();
        assert!(
            !report
                .problems
                .iter()
                .any(|problem| problem.area == Area::Epic),
            "{:#?}",
            report.problems
        );
    }
}

#[test]
fn known_progress_values_and_notes_raise_nothing() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    for progress in crate::library::Progress::ALL {
        write_library(
            &f,
            &format!(
                "schema_version = 1\n[environments.hades]\nprogress = \"{}\"\nnotes = \"a\\nb\"\n",
                progress.as_str()
            ),
        );
        assert_eq!(library_problems(&f.check()), [], "{progress:?}");
    }
}

#[test]
fn an_unknown_progress_and_notes_that_arent_text_are_invalid_with_a_short_found_value() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    let long = "x".repeat(100);
    write_library(
        &f,
        &format!("[environments.hades]\nprogress = \"{long}\"\nnotes = 7\n"),
    );
    let hades = Some("hades".to_owned());
    assert_eq!(
        library_problems(&f.check()),
        [
            (
                Code::LibraryFieldInvalid,
                hades.clone(),
                None,
                format!(
                    "library.toml: environments.hades.progress: expected one of playing, on-hold, plan-to-play, beaten, completed, abandoned, found \"{}...",
                    "x".repeat(59)
                )
            ),
            (
                Code::LibraryFieldInvalid,
                hades,
                None,
                "library.toml: environments.hades.notes: expected text, found 7".to_owned()
            ),
        ]
    );
}

#[test]
fn fixing_stray_entries_keeps_the_one_with_notes_and_its_finding() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    write_library(
        &f,
        "schema_version = 1\n[environments.hades]\n[environments.gone]\nfavorite = true\nprogress = \"beaten\"\n[environments.noted]\nnotes = \"keep me\"\n[environments.blank]\nnotes = \" \\n\"\n",
    );
    let noted = (
        Code::LibraryEntryStray,
        None,
        Some("noted".to_owned()),
        "library.toml has an entry for noted, which doesn't exist, and it holds notes, so it's kept. Read them with `wineo notes show noted` and remove them with `wineo notes clear noted`.".to_owned(),
    );
    let report = f.check();
    let strays: Vec<_> = report
        .problems
        .iter()
        .filter(|problem| problem.code == Code::LibraryEntryStray)
        .map(|problem| (problem.stray.clone().unwrap(), problem.fix.clone()))
        .collect();
    assert_eq!(
        strays,
        [
            ("gone".to_owned(), Some(Fix::RemoveStrayLibraryEntries)),
            ("noted".to_owned(), None),
            ("blank".to_owned(), Some(Fix::RemoveStrayLibraryEntries)),
        ]
    );
    assert!(library_problems(&report).contains(&noted));

    apply(&f.paths, &Fix::RemoveStrayLibraryEntries, no_download).unwrap();
    assert_eq!(
        fs::read_to_string(f.paths.library_file()).unwrap(),
        "schema_version = 1\n[environments.hades]\n[environments.noted]\nnotes = \"keep me\"\n"
    );
    assert_eq!(library_problems(&f.check()), [noted]);
}

#[test]
fn fixing_stray_entries_keeps_the_one_with_a_steam_number_and_its_finding() {
    let f = Fixture::new();
    f.wine("hades", HEALTHY);
    let kept =
        "schema_version = 1\n[environments.hades]\n[environments.given]\napp_id = \"1145360\"\n";
    let damaged = "[environments.damaged]\napp_id = \"0007\"\n";
    write_library(&f, &format!("{kept}{damaged}"));
    let strays = |report: &Report| -> Vec<_> {
        let problems = report.problems.iter();
        problems
            .filter(|problem| problem.code == Code::LibraryEntryStray)
            .map(|problem| (problem.message.to_string(), problem.fix.clone()))
            .collect()
    };
    let given = (
        "library.toml has an entry for given, which doesn't exist, and it holds a Steam number someone gave it, so it's kept. Delete the entry from the file if you don't need it.".to_owned(),
        None,
    );
    let gone = (
        "library.toml has an entry for damaged, which doesn't exist".to_owned(),
        Some(Fix::RemoveStrayLibraryEntries),
    );
    assert_eq!(strays(&f.check()), [given.clone(), gone]);

    apply(&f.paths, &Fix::RemoveStrayLibraryEntries, no_download).unwrap();
    assert_eq!(fs::read_to_string(f.paths.library_file()).unwrap(), kept);
    assert_eq!(strays(&f.check()), [given]);
}

mod cant_know;
mod english_text;
mod leftovers;
mod text_tests;
