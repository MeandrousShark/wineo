use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use super::*;
use crate::test_runners::write_fake_crossover;
use crate::test_script::{KillOnDrop, kill_fake_programs, processes_in, tempdir, write_script};

const VERSION: &str = "27.0.0.41303";

fn fake_app(root: &Path) -> PathBuf {
    let app = root.join("CrossOver Preview.app");
    write_fake_crossover(&app, VERSION);
    app
}

/// Kills whatever the fake left running under the root, even when a test
/// fails partway, since its programs leave the test's process group.
struct Sweep<'a>(&'a Path);

impl Drop for Sweep<'_> {
    fn drop(&mut self) {
        kill_fake_programs(self.0);
    }
}

/// Nothing a test started through the fake may outlive it.
fn assert_nothing_left(root: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let left = processes_in(root);
        if left.is_empty() {
            return;
        }
        assert!(Instant::now() < deadline, "still running: {left:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The wrapper's exit, failing the test after `limit`.
fn wait_for(child: &mut KillOnDrop, limit: Duration) -> std::process::ExitStatus {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline, "the wrapper never returned");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn bottle(root: &Path, app: &Path) -> PathBuf {
    let bottle = root.join("bottles").join("Ünïcode bottle");
    std::fs::create_dir_all(bottle.parent().unwrap()).unwrap();
    let status = std::process::Command::new(app.join(BIN).join("cxbottle"))
        .arg("--bottle")
        .arg(&bottle)
        .args(["--create", "--template", "win11_64", "--winearch", "arm64"])
        .status()
        .unwrap();
    assert!(status.success());
    bottle
}

#[test]
fn the_names_are_reserved_on_macos_or_with_the_test_switch() {
    assert!(reserved_by(true));
    assert_eq!(reserved_by(false), cfg!(target_os = "macos"));
    assert!(is_name(CROSSOVER) && is_name(CROSSOVER_PREVIEW));
    assert!(!is_name("wine") && !is_name("CrossOver"));
    assert_eq!(app_name(CROSSOVER), Some("CrossOver.app"));
    assert_eq!(app_name(CROSSOVER_PREVIEW), Some("CrossOver Preview.app"));
}

#[test]
fn a_new_environment_prefers_crossover_then_the_preview() {
    assert_eq!(pick_default(|_| true), Some(CROSSOVER));
    assert_eq!(
        pick_default(|name| name == CROSSOVER_PREVIEW),
        Some(CROSSOVER_PREVIEW)
    );
    assert_eq!(pick_default(|name| name == CROSSOVER), Some(CROSSOVER));
    assert_eq!(pick_default(|_| false), None);
}

#[test]
fn the_test_switch_replaces_the_search_even_when_it_names_nothing() {
    let root = tempdir();
    let (system, user) = (root.path().join("system"), root.path().join("user"));
    for dir in [&system, &user] {
        std::fs::create_dir_all(dir.join("CrossOver.app")).unwrap();
    }
    let roots = [system.clone(), user.clone()];
    assert_eq!(
        locate("CrossOver.app", None, &roots),
        Some(system.join("CrossOver.app"))
    );
    std::fs::remove_dir(system.join("CrossOver.app")).unwrap();
    assert_eq!(
        locate("CrossOver.app", None, &roots),
        Some(user.join("CrossOver.app"))
    );
    assert_eq!(
        locate("CrossOver.app", Some(root.path().join("nothing")), &roots),
        None
    );
    let fake = root.path().join("fake");
    std::fs::create_dir(&fake).unwrap();
    assert_eq!(
        locate("CrossOver.app", Some(fake.clone()), &roots),
        Some(fake)
    );
    assert_eq!(locate("CrossOver.app", None, &[]), None);
}

#[test]
fn an_app_counts_only_with_the_arm64_loader_and_its_tools() {
    let root = tempdir();
    let app = fake_app(root.path());
    let runner = check_app(CROSSOVER_PREVIEW, &app).unwrap();
    assert_eq!(runner.kind_name(), "crossover");
    assert_eq!(runner.name(), CROSSOVER_PREVIEW);
    assert_eq!(
        runner.app(),
        Some(std::fs::canonicalize(&app).unwrap().as_path())
    );
    assert_eq!(runner.version().as_deref(), Some(VERSION));
    assert!(runner.wine_path().is_none());
    assert!(
        runner
            .wineserver_path()
            .unwrap()
            .ends_with("bin/wineserver-arm64")
    );

    std::fs::remove_file(app.join(LOADER)).unwrap();
    assert_eq!(
        check_app(CROSSOVER_PREVIEW, &app).unwrap_err(),
        Skipped::NoArm64Loader
    );
    std::fs::write(app.join(LOADER), "").unwrap();
    std::fs::remove_file(app.join(BIN).join("wineserver-arm64")).unwrap();
    assert_eq!(
        check_app(CROSSOVER_PREVIEW, &app).unwrap_err(),
        Skipped::NoWineserver
    );
    std::fs::remove_file(app.join(BIN).join("wine")).unwrap();
    assert_eq!(
        check_app(CROSSOVER_PREVIEW, &app).unwrap_err(),
        Skipped::NoWine
    );
}

#[test]
fn the_version_is_the_bundle_version_not_the_short_one() {
    let plist = "<dict>\n<key>CFBundleShortVersionString</key>\n<string>20261111</string>\n<key>CFBundleVersion</key>\n<string>27.0.0.41303</string>\n</dict>";
    assert_eq!(
        plist_string(plist, "CFBundleVersion").as_deref(),
        Some("27.0.0.41303")
    );
    assert_eq!(plist_string(plist, "CFBundleName"), None);
    // A key without a string of its own doesn't take the next key's.
    let plist = "<key>CFBundleVersion</key>\n<true/>\n<key>Other</key>\n<string>1</string>";
    assert_eq!(plist_string(plist, "CFBundleVersion"), None);
}

/// Q21: an environment naming the app that isn't usable, while the other
/// is, hears which runner to move to and how.
#[test]
fn a_missing_app_names_the_other_when_that_one_qualifies() {
    let root = tempdir();
    let app = fake_app(root.path());
    let usable = || Found::Usable(check_app(CROSSOVER, &app).unwrap());
    let message = |result: Result<Runner>| result.unwrap_err().to_string();

    let missing_preview = |name: &str| {
        if name == CROSSOVER {
            usable()
        } else {
            Found::Missing
        }
    };
    assert_eq!(
        message(resolve_by(CROSSOVER_PREVIEW, missing_preview)),
        "runner `crossover-preview`: CrossOver Preview.app isn't installed, but `crossover` (CrossOver.app) is. Move environments to it with `wineo runners switch crossover-preview crossover`."
    );
    assert_eq!(
        resolve_by(CROSSOVER, missing_preview).unwrap().name(),
        CROSSOVER
    );

    let skipped_stable = |name: &str| {
        if name == CROSSOVER {
            Found::Skipped(app.clone(), Skipped::NoArm64Loader)
        } else {
            Found::Usable(check_app(CROSSOVER_PREVIEW, &app).unwrap())
        }
    };
    assert_eq!(
        message(resolve_by(CROSSOVER, skipped_stable)),
        "runner `crossover`: CrossOver.app isn't installed with its arm64 loader, but `crossover-preview` (CrossOver Preview.app) is. Move environments to it with `wineo runners switch crossover crossover-preview`."
    );

    // Only a working other app makes it the error the app offers a switch
    // for.
    let switch = |found: Result<Runner>| matches!(found, Err(Error::OtherCrossOver(_)));
    assert!(switch(resolve_by(CROSSOVER_PREVIEW, missing_preview)));
    assert!(switch(resolve_by(CROSSOVER, skipped_stable)));
    assert!(!switch(resolve_by(CROSSOVER, |_| Found::Missing)));

    // Any other reason is named as it is, not as a missing loader.
    for reason in [
        Skipped::NoWine,
        Skipped::NoWineserver,
        Skipped::NotExecutable,
    ] {
        let skipped_preview = |name: &str| {
            if name == CROSSOVER {
                usable()
            } else {
                Found::Skipped(app.clone(), reason)
            }
        };
        assert_eq!(
            message(resolve_by(CROSSOVER_PREVIEW, skipped_preview)),
            format!(
                "CrossOver Preview.app can't be used ({}), but `crossover` (CrossOver.app) is. Move environments to it with `wineo runners switch crossover-preview crossover`.",
                reason.text()
            )
        );
    }

    assert_eq!(
        message(resolve_by(CROSSOVER, |_| Found::Missing)),
        "runner `crossover` needs CrossOver.app, which isn't in /Applications or ~/Applications"
    );
    assert_eq!(
        message(resolve_by(CROSSOVER, |name| if name == CROSSOVER {
            Found::Skipped(app.clone(), Skipped::NoArm64Loader)
        } else {
            Found::Missing
        })),
        format!("`crossover` is not a wine build: {}", text::no_loader())
    );
}

#[test]
fn programs_become_paths_on_the_z_drive() {
    assert_eq!(
        windows_path("/Users/me/Games/My Game/game.exe"),
        r"Z:\Users\me\Games\My Game\game.exe"
    );
    assert_eq!(windows_path("wineboot"), "wineboot");
    assert_eq!(
        windows_path(r"C:\windows\notepad.exe"),
        r"C:\windows\notepad.exe"
    );
    assert_eq!(windows_path("relative/game.exe"), "relative/game.exe");
}

#[test]
fn the_wrapper_gets_the_bottle_and_its_flags_before_the_program() {
    let command = command(
        Path::new("/Apps/CrossOver.app/wine"),
        Path::new("/bottles/game"),
        "winemenubuilder.exe=d",
        Some("+seh"),
        Some(Path::new("/games/game dir")),
    );
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(
        args,
        [
            "--bottle",
            "/bottles/game",
            "--no-gui",
            "--no-convert",
            "--dll",
            "winemenubuilder.exe=d",
            "--debugmsg",
            "+seh",
            "--workdir",
            "/games/game dir",
            "--",
        ]
    );
    let removed: Vec<_> = command
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(key, _)| key.to_str().unwrap().to_owned())
        .collect();
    for key in MANAGED.iter().chain(&["WINEDLLOVERRIDES", "WINEDEBUG"]) {
        assert!(removed.iter().any(|removed| removed == key), "{key}");
    }
    let plain = super::command(Path::new("wine"), Path::new("/b"), "x=d", None, None);
    let args: Vec<_> = plain.get_args().collect();
    assert_eq!(
        args,
        [
            "--bottle",
            "/b",
            "--no-gui",
            "--no-convert",
            "--dll",
            "x=d",
            "--"
        ]
    );
}

/// The fake runs a program through the bottle the way CrossOver does:
/// arguments that look like paths reach it unchanged, it runs detached in a
/// new session, and its exit code comes back.
#[test]
fn the_fake_runs_a_program_detached_and_returns_its_code() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let work = root.path().join("work dir");
    std::fs::create_dir(&work).unwrap();
    let program = root.path().join("my game").join("game.exe");
    let seen = root.path().join("seen");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    write_script(
        &program,
        format!(
            "#!/bin/sh\n{{ printf '%s\\n' \"$@\"; echo \"cwd=$(pwd)\"; echo \"dll=$WINEDLLOVERRIDES\"; echo \"debug=$WINEDEBUG\"; echo \"group=$(ps -o pgid= -p $$ | tr -d ' ')\"; }} >'{}'\nexit 7\n",
            seen.display()
        ),
    );
    let runner = check_app(CROSSOVER_PREVIEW, &app).unwrap();
    let mut command = runner
        .crossover_command(
            &bottle,
            "a.dll=n;winemenubuilder.exe=d",
            Some("+seh"),
            Some(&work),
        )
        .unwrap();
    command
        .arg(windows_path(program.to_str().unwrap()))
        .args(["/private/tmp", ":switch:", "--", "--help"])
        .stdin(Stdio::null())
        .process_group(0);
    let mut child = KillOnDrop::group(command.spawn().unwrap());
    let status = wait_for(&mut child, Duration::from_secs(20));
    assert_eq!(status.code(), Some(7));

    let seen = std::fs::read_to_string(&seen).unwrap();
    let lines: Vec<&str> = seen.lines().collect();
    assert_eq!(&lines[..4], ["/private/tmp", ":switch:", "--", "--help"]);
    assert_eq!(
        lines[4],
        format!("cwd={}", std::fs::canonicalize(&work).unwrap().display())
    );
    assert_eq!(lines[5], "dll=a.dll=n;winemenubuilder.exe=d");
    assert_eq!(lines[6], "debug=+seh");
    let group: u32 = lines[7].strip_prefix("group=").unwrap().parse().unwrap();
    assert_ne!(group, child.id(), "the program left the wrapper's group");
    assert_ne!(group, crate::test_script::own_group());
    // The record goes with the program, so nothing later reads its number.
    assert!(!bottle.join("fake-pids").exists());

    drop(child);
    assert_nothing_left(root.path());
}

/// A Unix path as the program fails with `--no-convert`, so wineo must hand
/// over the `Z:` path.
#[test]
fn the_fake_refuses_a_unix_program_path_and_a_folder_that_is_no_bottle() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let program = root.path().join("game.exe");
    write_script(&program, "#!/bin/sh\nexit 0\n");
    let runner = check_app(CROSSOVER, &app).unwrap();
    let run = |bottle: &Path, program: &str| {
        runner
            .crossover_command(bottle, "x=d", None, None)
            .unwrap()
            .arg(program)
            .stdin(Stdio::null())
            .output()
            .unwrap()
            .status
            .code()
    };
    assert_eq!(run(&bottle, program.to_str().unwrap()), Some(1));
    assert_eq!(
        run(&bottle, &windows_path(program.to_str().unwrap())),
        Some(0)
    );
    assert_eq!(run(&bottle, "exit-9"), Some(9));
    assert_eq!(run(root.path(), "exit-9"), Some(1));
    assert_nothing_left(root.path());
}

#[test]
fn the_fake_cxbottle_creates_once_and_restores_with_a_new_id() {
    let root = tempdir();
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    assert!(bottle.join("system.reg").is_file() && bottle.join("drive_c").is_dir());
    let conf = std::fs::read_to_string(bottle.join("cxbottle.conf")).unwrap();
    assert!(conf.contains("\"WineArch\" = \"arm64\""), "{conf}");
    let cxbottle = app.join(BIN).join("cxbottle");
    let create = |dir: &Path| {
        let mut command = std::process::Command::new(&cxbottle);
        command.arg("--bottle").arg(dir).args([
            "--create",
            "--template",
            "win11_64",
            "--winearch",
            "arm64",
        ]);
        command
    };
    let again = create(&bottle).output().unwrap();
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("already exists"));
    // Only wineo's template and arch make a bottle.
    let other = root.path().join("bottles/other");
    for (flag, value) in [("--template", "win10_64"), ("--winearch", "win64")] {
        let status = std::process::Command::new(&cxbottle)
            .arg("--bottle")
            .arg(&other)
            .args(["--create", "--template", "win11_64", "--winearch", "arm64"])
            .args([flag, value])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(64), "{flag}");
    }
    assert!(!other.exists());

    // Without `--new-uuid` the id stays.
    let kept = std::process::Command::new(&cxbottle)
        .arg("--bottle")
        .arg(&bottle)
        .arg("--restored")
        .status()
        .unwrap();
    assert!(kept.success());
    let id = |conf: &str| {
        conf.lines()
            .find(|line| line.starts_with("\"BottleID\""))
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        id(&conf),
        id(&std::fs::read_to_string(bottle.join("cxbottle.conf")).unwrap())
    );

    let restored = std::process::Command::new(&cxbottle)
        .arg("--bottle")
        .arg(&bottle)
        .args(["--restored", "--new-uuid"])
        .status()
        .unwrap();
    assert!(restored.success());
    let after = std::fs::read_to_string(bottle.join("cxbottle.conf")).unwrap();
    assert_ne!(id(&conf), id(&after));
    assert!(after.contains("\"MenuMode\" = \"ignore\""));

    // What the bottle was made as survives the restore.
    let described = root.path().join("bottles/described");
    let created = create(&described)
        .args(["--description", "Ünïcode game"])
        .env("FAKE_CXBOTTLE_ARCH", "win64")
        .status()
        .unwrap();
    assert!(created.success());
    // Values the fake never writes, so a restore that writes its own shows.
    let conf_path = described.join("cxbottle.conf");
    let made = std::fs::read_to_string(&conf_path).unwrap();
    std::fs::write(
        &conf_path,
        made.replace("\"Preview\" = \"1\"", "\"Preview\" = \"0\"")
            .replace("\"MenuMode\" = \"ignore\"", "\"MenuMode\" = \"install\"")
            .replace("\"AssocMode\" = \"ignore\"", "\"AssocMode\" = \"install\""),
    )
    .unwrap();
    let restored = std::process::Command::new(&cxbottle)
        .arg("--bottle")
        .arg(&described)
        .args(["--restored", "--new-uuid"])
        .status()
        .unwrap();
    assert!(restored.success());
    let after = std::fs::read_to_string(described.join("cxbottle.conf")).unwrap();
    // Each key once, with the value it should have now.
    for (key, line) in [
        ("\"Description\"", "\"Description\" = \"Ünïcode game\""),
        ("\"WineArch\"", "\"WineArch\" = \"win64\""),
        ("\"Preview\"", "\"Preview\" = \"0\""),
        ("\"MenuMode\"", "\"MenuMode\" = \"ignore\""),
        ("\"AssocMode\"", "\"AssocMode\" = \"ignore\""),
    ] {
        let found: Vec<_> = after.lines().filter(|l| l.starts_with(key)).collect();
        assert_eq!(found, [line], "{after}");
    }
}

/// `-k0` tells whether the bottle has anything running, and `-k` ends it.
#[test]
fn the_fake_wineserver_probes_and_kills_the_bottle() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let program = root.path().join("long.exe");
    // Bounded, so a broken kill can't leave it for long.
    write_script(
        &program,
        "#!/bin/sh\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    let runner = check_app(CROSSOVER, &app).unwrap();
    let server = |flag: &str| {
        std::process::Command::new(runner.wineserver_path().unwrap())
            .arg(flag)
            .env("WINEPREFIX", &bottle)
            .stdin(Stdio::null())
            .status()
            .unwrap()
            .code()
    };
    assert_eq!(server("-k0"), Some(1));
    let mut command = runner
        .crossover_command(&bottle, "x=d", None, Some(root.path()))
        .unwrap();
    command
        .arg(windows_path(program.to_str().unwrap()))
        .stdin(Stdio::null())
        .process_group(0);
    let mut child = KillOnDrop::group(command.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(10);
    while server("-k0") != Some(0) {
        assert!(Instant::now() < deadline, "the program never showed");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(server("-k"), Some(0));
    let status = wait_for(&mut child, Duration::from_secs(10));
    assert!(!status.success());
    assert_eq!(server("-k0"), Some(1));
    drop(child);
    assert_nothing_left(root.path());
}

/// `wineboot --end-session` through the wrapper ends the recorded program
/// in a bottle marked as holding programs that close when asked.
#[test]
fn the_fake_ends_the_recorded_program_for_end_session() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    std::fs::write(bottle.join("fake-ends-when-asked"), "").unwrap();
    let program = root.path().join("long.exe");
    write_script(
        &program,
        "#!/bin/sh\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    let runner = check_app(CROSSOVER, &app).unwrap();
    let mut command = runner
        .crossover_command(&bottle, "x=d", None, Some(root.path()))
        .unwrap();
    command
        .arg(windows_path(program.to_str().unwrap()))
        .stdin(Stdio::null())
        .process_group(0);
    let mut child = KillOnDrop::group(command.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !bottle.join("fake-pids").exists() {
        assert!(Instant::now() < deadline, "the program never showed");
        std::thread::sleep(Duration::from_millis(20));
    }
    let ended = runner
        .crossover_command(&bottle, "x=d", None, None)
        .unwrap()
        .args(["wineboot", "--end-session"])
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(ended.success());
    let status = wait_for(&mut child, Duration::from_secs(10));
    assert_eq!(status.code(), Some(128 + 15));
    drop(child);
    assert_nothing_left(root.path());
}

/// A recorded number that now names someone else, or a zombie, is nothing
/// the fake may signal or call busy.
#[test]
fn the_fake_leaves_a_reused_number_and_a_zombie_alone() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let pids = bottle.join("fake-pids");
    let record = |pid: u32, age: Duration| {
        std::fs::write(&pids, format!("{pid} {pid}\n")).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&pids)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - age)
            .unwrap();
    };
    let k0 = || {
        std::process::Command::new(runner.wineserver_path().unwrap())
            .arg("-k0")
            .env("WINEPREFIX", &bottle)
            .stdin(Stdio::null())
            .status()
            .unwrap()
            .code()
    };

    // Younger than the record, so it took the number after the program.
    let mut stranger = KillOnDrop::new(
        std::process::Command::new("sleep")
            .arg("30")
            .current_dir(root.path())
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    record(stranger.id(), Duration::from_secs(100));
    assert_eq!(k0(), Some(1));
    let ended = runner
        .crossover_command(&bottle, "x=d", None, None)
        .unwrap()
        .args(["wineboot", "--end-session"])
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(ended.success());
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        stranger.try_wait().unwrap().is_none(),
        "the stranger was signalled"
    );
    // The same process, recorded as it started, is busy.
    record(stranger.id(), Duration::ZERO);
    assert_eq!(k0(), Some(0));
    drop(stranger);

    // Exits at once and stays a zombie until reaped below.
    let mut zombie = std::process::Command::new("true")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    record(zombie.id(), Duration::ZERO);
    let deadline = Instant::now() + Duration::from_secs(5);
    while k0() != Some(1) {
        assert!(Instant::now() < deadline, "a zombie counted as busy");
        std::thread::sleep(Duration::from_millis(50));
    }
    zombie.wait().unwrap();
    assert_nothing_left(root.path());
}

/// What `wineserver-arm64` says about `bottle`, by its exit code.
fn server(runner: &Runner, bottle: &Path, flag: &str) -> Option<i32> {
    std::process::Command::new(runner.wineserver_path().unwrap())
        .arg(flag)
        .env("WINEPREFIX", bottle)
        .stdin(Stdio::null())
        .status()
        .unwrap()
        .code()
}

/// Starts `program` in `bottle` through the wrapper, leading its own group.
fn start_in(runner: &Runner, bottle: &Path, program: &Path) -> KillOnDrop {
    let mut command = runner
        .crossover_command(bottle, "x=d", None, Some(program.parent().unwrap()))
        .unwrap();
    command
        .arg(windows_path(program.to_str().unwrap()))
        .stdin(Stdio::null())
        .process_group(0);
    KillOnDrop::group(command.spawn().unwrap())
}

/// The process group `pid` is in, as `ps` says.
fn group_of(pid: u32) -> Option<u32> {
    let output = std::process::Command::new("ps")
        .args(["-o", "pgid=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// A launcher that starts a child and exits makes the wrapper return at once
/// with the launcher's code, as CrossOver's does, while the child keeps the
/// bottle busy: `-k0` says so and `-w` waits for it.
#[test]
fn the_fake_returns_when_a_launcher_hands_off_and_tracks_what_it_left() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let launcher = root.path().join("launcher.exe");
    let group = root.path().join("child-group");
    // The child stays about a second and a half, bounded either way.
    write_script(
        &launcher,
        format!(
            "#!/bin/sh\nsh -c 'ps -o pgid= -p $$ | tr -d \" \" >\"$1\"; i=0; while [ \"$i\" -lt 15 ]; do sleep 0.1; i=$((i + 1)); done' child '{}' &\nexit 5\n",
            group.display()
        ),
    );
    let runner = check_app(CROSSOVER, &app).unwrap();
    let mut wrapper = start_in(&runner, &bottle, &launcher);
    // The pid wineo started is the one that waits, in the caller's group.
    assert_eq!(group_of(wrapper.id()), Some(wrapper.id()));
    let status = wait_for(&mut wrapper, Duration::from_secs(10));
    assert_eq!(status.code(), Some(5));
    assert_eq!(server(&runner, &bottle, "-k0"), Some(0), "the child's gone");
    let deadline = Instant::now() + Duration::from_secs(5);
    let child_group: u32 = loop {
        if let Some(group) = std::fs::read_to_string(&group)
            .ok()
            .and_then(|text| text.trim().parse().ok())
        {
            break group;
        }
        assert!(Instant::now() < deadline, "the child never said its group");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_ne!(child_group, wrapper.id());
    assert_ne!(child_group, crate::test_script::own_group());

    let started = Instant::now();
    assert_eq!(server(&runner, &bottle, "-w"), Some(0));
    assert!(
        started.elapsed() >= Duration::from_millis(500),
        "-w returned while the child ran: {:?}",
        started.elapsed()
    );
    assert_eq!(server(&runner, &bottle, "-k0"), Some(1));
    assert!(!bottle.join("fake-pids").exists());
    drop(wrapper);
    assert_nothing_left(root.path());
}

/// Two programs in one bottle: `-w` waits for both, and `-k` ends both,
/// children included, the way a bottle's wineserver does.
#[test]
fn the_fake_waits_for_and_kills_every_program_in_the_bottle() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let short = root.path().join("short.exe");
    write_script(&short, "#!/bin/sh\nsleep 0.3\n");
    let long = root.path().join("long.exe");
    // Leaves a child that ignores requests to close, bounded at 30 seconds.
    write_script(
        &long,
        "#!/bin/sh\n(trap '' TERM; i=0; while [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done) &\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    let runner = check_app(CROSSOVER, &app).unwrap();
    let mut first = start_in(&runner, &bottle, &long);
    let mut second = start_in(&runner, &bottle, &short);
    let deadline = Instant::now() + Duration::from_secs(10);
    while std::fs::read_to_string(bottle.join("fake-pids")).map_or(0, |text| text.lines().count())
        < 2
    {
        assert!(Instant::now() < deadline, "both programs never showed");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut idle = KillOnDrop::new(
        std::process::Command::new(runner.wineserver_path().unwrap())
            .arg("-w")
            .env("WINEPREFIX", &bottle)
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    assert_eq!(
        wait_for(&mut second, Duration::from_secs(10)).code(),
        Some(0)
    );
    // The other program still runs, so the bottle isn't idle.
    std::thread::sleep(Duration::from_millis(300));
    assert!(idle.try_wait().unwrap().is_none(), "-w ended with one left");
    assert_eq!(server(&runner, &bottle, "-k0"), Some(0));

    assert_eq!(server(&runner, &bottle, "-k"), Some(0));
    assert!(!wait_for(&mut first, Duration::from_secs(10)).success());
    assert_eq!(wait_for(&mut idle, Duration::from_secs(10)).code(), Some(0));
    assert_eq!(server(&runner, &bottle, "-k0"), Some(1));
    drop((first, second, idle));
    assert_nothing_left(root.path());
}

/// `wineserver` for `bottle` with `flag` and `env` set.
fn server_with(runner: &Runner, bottle: &Path, flag: &str, env: &[(&str, &str)]) -> Option<i32> {
    std::process::Command::new(runner.wineserver_path().unwrap())
        .arg(flag)
        .env("WINEPREFIX", bottle)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .status()
        .unwrap()
        .code()
}

/// A bounded program that records its pid in `NAME.pid` first thing.
fn recording_program(root: &Path, name: &str) -> PathBuf {
    let program = root.join(name);
    write_script(
        &program,
        "#!/bin/sh\necho $$ >\"$0.pid\"\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    program
}

/// Waits for the whole line, since the file is there before the number is.
fn wait_for_pid(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !std::fs::read_to_string(path).is_ok_and(|text| text.ends_with('\n')) {
        assert!(Instant::now() < deadline, "{} never showed", path.display());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Measured on CrossOver: `wineboot --end-session` doesn't hurry a console
/// program, so in a bottle not marked otherwise the fake leaves it running.
#[test]
fn the_fake_leaves_programs_alone_for_end_session_by_default() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let program = recording_program(root.path(), "long.exe");
    let mut child = start_in(&runner, &bottle, &program);
    wait_for_pid(&root.path().join("long.exe.pid"));
    let ended = runner
        .crossover_command(&bottle, "x=d", None, None)
        .unwrap()
        .args(["wineboot", "--end-session"])
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(ended.success());
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.try_wait().unwrap().is_none());
    assert_eq!(server(&runner, &bottle, "-k0"), Some(0));
    assert_eq!(server(&runner, &bottle, "-k"), Some(0));
    wait_for(&mut child, Duration::from_secs(10));
    drop(child);
    assert_nothing_left(root.path());
}

/// A group that outlives its kills stays recorded: `-k` fails, `-k0` still
/// says busy, and `-w` doesn't report the bottle idle.
#[test]
fn the_fake_keeps_a_group_that_outlived_its_kills() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let program = recording_program(root.path(), "long.exe");
    let mut child = start_in(&runner, &bottle, &program);
    wait_for_pid(&root.path().join("long.exe.pid"));
    let fails = [("FAKE_KILL_FAILS", "1")];
    assert_eq!(server_with(&runner, &bottle, "-k", &fails), Some(1));
    assert_eq!(server(&runner, &bottle, "-k0"), Some(0));
    // Gives up at once, by a signal, rather than say idle.
    let cap = [("FAKE_WINESERVER_CAP", "1")];
    assert_eq!(server_with(&runner, &bottle, "-w", &cap), None);
    assert_eq!(server(&runner, &bottle, "-k"), Some(0));
    assert_eq!(server(&runner, &bottle, "-k0"), Some(1));
    wait_for(&mut child, Duration::from_secs(10));
    drop(child);
    assert_nothing_left(root.path());
}

/// A program is recorded before it starts, so once it has done anything at
/// all, the bottle reads busy, however long recording takes.
#[test]
fn the_fake_records_a_program_before_it_runs() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let program = recording_program(root.path(), "quick.exe");
    let pid = root.path().join("quick.exe.pid");
    for round in 0..3 {
        let _ = std::fs::remove_file(&pid);
        let mut command = runner
            .crossover_command(&bottle, "x=d", None, Some(root.path()))
            .unwrap();
        command
            .arg(windows_path(program.to_str().unwrap()))
            .env("FAKE_RECORD_DELAY", "0.3")
            .stdin(Stdio::null())
            .process_group(0);
        let mut child = KillOnDrop::group(command.spawn().unwrap());
        wait_for_pid(&pid);
        assert_eq!(server(&runner, &bottle, "-k0"), Some(0), "round {round}");
        assert_eq!(server(&runner, &bottle, "-k"), Some(0), "round {round}");
        wait_for(&mut child, Duration::from_secs(10));
    }
    assert_nothing_left(root.path());
}

/// A record that goes away while the server reads it is an idle bottle, not
/// one it can't tell about. The record comes and goes as fast as it can
/// while `-k0` asks.
#[test]
fn the_fake_reads_a_record_that_vanishes_as_idle() {
    let root = tempdir();
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let pids = bottle.join("fake-pids");
    // A number that ran and is gone, which `ps` answers for everywhere.
    let mut gone = std::process::Command::new("true").spawn().unwrap();
    let gone_pid = gone.id();
    gone.wait().unwrap();
    let mut alive = KillOnDrop::new(
        std::process::Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let hook = root.path().join("hook");
    let next = pids.with_extension("next");
    // Removed just before the read, and, when `back`, made again before
    // the check, renamed into place whole as the anchors write it.
    let case = |back: Option<String>| {
        let again = back.map_or(String::new(), |line| {
            format!(
                "check-0) printf '%s\\n' '{line}' >'{}' && mv '{}' '{}' ;;\n",
                next.display(),
                next.display(),
                pids.display()
            )
        });
        write_script(
            &hook,
            format!(
                "#!/bin/sh\ncase $1-$2 in\nread-0) rm -f '{}' ;;\n{again}esac\n",
                pids.display()
            ),
        );
        std::fs::write(&pids, format!("{gone_pid} - t=0\n")).unwrap();
        let hooked = [("FAKE_SCAN_HOOK", hook.to_str().unwrap())];
        server_with(&runner, &bottle, "-k0", &hooked)
    };
    // Gone between the check and the read: empty, so idle.
    assert_eq!(case(None), Some(1));
    // Made again by the check: read again, and what it names runs.
    assert_eq!(case(Some(format!("{} - t={now}", alive.id()))), Some(0));
    alive.kill().unwrap();
}

/// The anchor ignores a stop before it starts the program, so one sent
/// while it is still recording reaches the program alone, as for one
/// already running, and never loses it its record.
#[test]
fn the_fake_anchor_ignores_a_stop_before_the_program_starts() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let program = recording_program(root.path(), "long.exe");
    let gate = root.path().join("gate");
    std::fs::write(&gate, "").unwrap();
    let mut command = runner
        .crossover_command(&bottle, "x=d", None, Some(root.path()))
        .unwrap();
    command
        .arg(windows_path(program.to_str().unwrap()))
        .env("FAKE_RECORD_GATE", &gate)
        .stdin(Stdio::null())
        .process_group(0);
    let mut child = KillOnDrop::group(command.spawn().unwrap());
    // The anchor says its number once it ignores stops, and records only
    // when the gate goes.
    let ready = gate.with_extension("ready");
    wait_for_pid(&ready);
    let anchor: i32 = std::fs::read_to_string(&ready)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(anchor).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    std::fs::remove_file(&gate).unwrap();
    wait_for_pid(&root.path().join("long.exe.pid"));
    assert_eq!(server(&runner, &bottle, "-k0"), Some(0));
    assert_eq!(server(&runner, &bottle, "-k"), Some(0));
    wait_for(&mut child, Duration::from_secs(10));
    drop(child);
    assert_nothing_left(root.path());
}

/// What a `-k` killed before it could forget, since wineo kills one still
/// out once the bottle settles, `-w` finds ended and drops at idle.
#[test]
fn the_fake_drops_what_ended_when_it_waits_the_bottle_idle() {
    let root = tempdir();
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let mut gone = std::process::Command::new("true").spawn().unwrap();
    let gone_pid = gone.id();
    gone.wait().unwrap();
    std::fs::write(bottle.join("fake-pids"), format!("{gone_pid} - t=0\n")).unwrap();
    assert_eq!(server(&runner, &bottle, "-k0"), Some(1));
    assert_eq!(server(&runner, &bottle, "-w"), Some(0));
    assert!(!bottle.join("fake-pids").exists());
}

/// An anchor gone while a member of its group runs on is no proof of
/// anything: the bottle stays busy and on record, `-w` doesn't call it
/// idle, and `-k` still reaches the member through the group.
#[test]
fn the_fake_keeps_a_group_whose_anchor_died_while_a_member_runs() {
    let root = tempdir();
    let _sweep = Sweep(root.path());
    let app = fake_app(root.path());
    let bottle = bottle(root.path(), &app);
    let runner = check_app(CROSSOVER, &app).unwrap();
    let program = recording_program(root.path(), "long.exe");
    let mut child = start_in(&runner, &bottle, &program);
    wait_for_pid(&root.path().join("long.exe.pid"));
    let member: u32 = std::fs::read_to_string(root.path().join("long.exe.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // Once the record names the program, the anchor has nothing left to
    // write.
    let record = bottle.join("fake-pids");
    let deadline = Instant::now() + Duration::from_secs(10);
    let anchor: i32 = loop {
        let text = std::fs::read_to_string(&record).unwrap_or_default();
        let fields: Vec<&str> = text.split_whitespace().collect();
        if fields.get(1) == Some(&member.to_string().as_str()) {
            break fields[0].parse().unwrap();
        }
        assert!(
            Instant::now() < deadline,
            "the record never named the program"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(anchor).unwrap(),
        rustix::process::Signal::KILL,
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while crate::test_script::process_running(anchor as u32) {
        assert!(Instant::now() < deadline, "the anchor never died");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(crate::test_script::process_running(member));

    assert_eq!(server(&runner, &bottle, "-k0"), Some(0));
    let cap = [("FAKE_WINESERVER_CAP", "1")];
    assert_eq!(server_with(&runner, &bottle, "-w", &cap), None);
    assert!(record.exists());
    assert_eq!(server(&runner, &bottle, "-k"), Some(0));
    assert!(!crate::test_script::process_running(member));
    assert_eq!(server(&runner, &bottle, "-k0"), Some(1));
    assert!(!record.exists());
    wait_for(&mut child, Duration::from_secs(10));
    drop(child);
    assert_nothing_left(root.path());
}
