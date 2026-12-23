//! Runs on CrossOver: what a launcher leaves in the bottle keeps the run
//! going, and stopping, cancelling, or losing it ends it through the
//! bottle's wineserver.

use crate::common;

use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use rustix::process::{Pid, Signal, kill_process};

const CROSSOVER_SWITCH: &str = "WINEO_TEST_CROSSOVER";

/// A fixture with a fake CrossOver app and an environment `game` on it,
/// whose default target is `game.exe`.
struct Bottle {
    f: Fixture,
    app: PathBuf,
}

impl Drop for Bottle {
    /// A launcher's child isn't on record, so the fixture's own cleanup
    /// can't find it, but the bottle's `-k` ends it with its group.
    fn drop(&mut self) {
        let _ = std::process::Command::new(
            self.app
                .join("Contents/SharedSupport/CrossOver/bin/wineserver-arm64"),
        )
        .arg("-k")
        .env("WINEPREFIX", self.bottle())
        .stdin(Stdio::null())
        .status();
    }
}

impl Bottle {
    fn new() -> Self {
        let f = Fixture::new();
        let app = f.crossover_app();
        // The fake's programs ignore end-session unless a test says, so a
        // stop mostly waits this long before its kill.
        f.global_config("stop_timeout = 1\n");
        let b = Self { f, app };
        b.configure("");
        b
    }

    /// Rewrites `game`'s config with `settings` before its target.
    fn configure(&self, settings: &str) {
        let exe = self.file("bin/game.exe");
        self.f.environment_with_runner(
            "game",
            "crossover",
            &format!(
                "{settings}\n[targets.game]\nexe = \"{}\"\ndefault = true\n",
                exe.display()
            ),
        );
    }

    fn wineo(&self) -> std::process::Command {
        let mut command = self.f.wineo();
        command.env(CROSSOVER_SWITCH, &self.app);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.wineo().args(args).output().unwrap()
    }

    /// Starts wineo with its output in files, since what an exec leaves
    /// running in the bottle keeps a pipe open after wineo exits.
    fn spawn(&self, args: &[&str]) -> KillOnDrop {
        self.spawn_as("wineo", args)
    }

    /// `spawn`, with its output in `NAME.out` and `NAME.err`.
    fn spawn_as(&self, name: &str, args: &[&str]) -> KillOnDrop {
        self.spawn_from(self.wineo(), name, args)
    }

    /// `spawn_as` for an exec canceled together with others. Its claim on the
    /// bottle waits seconds for theirs instead of a tenth of one, so they
    /// meet however late a loaded machine gets each of them there.
    fn spawn_patient(&self, name: &str, args: &[&str]) -> KillOnDrop {
        let mut wineo = self.wineo();
        wineo.env("WINEO_TEST_CLAIM_ATTEMPTS", "1000");
        self.spawn_from(wineo, name, args)
    }

    fn spawn_from(
        &self,
        mut wineo: std::process::Command,
        name: &str,
        args: &[&str],
    ) -> KillOnDrop {
        KillOnDrop::new(
            wineo
                .args(args)
                .stdin(Stdio::null())
                .stdout(fs::File::create(self.file(&format!("{name}.out"))).unwrap())
                .stderr(fs::File::create(self.file(&format!("{name}.err"))).unwrap())
                .spawn()
                .unwrap(),
        )
    }

    /// Writes `bin/tool.exe`, which records its pid in `tool.exe.child` and
    /// runs for 30 seconds at most, so the wrapper waits for it.
    fn tool(&self) -> PathBuf {
        self.tool_as("tool.exe")
    }

    /// `tool`, as `bin/NAME` with its pid in `NAME.child`.
    fn tool_as(&self, name: &str) -> PathBuf {
        let tool = self.file("bin").join(name);
        write_script(
            &tool,
            format!(
                "#!/bin/sh\necho $$ >'{}'\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
                self.file(&format!("{name}.child")).display()
            ),
        );
        tool
    }

    /// Waits for a spawned wineo for up to 20 seconds, for its exit code
    /// and what it wrote to stderr.
    fn finish(&self, child: KillOnDrop) -> (Option<i32>, String) {
        self.finish_as("wineo", child)
    }

    /// `finish` for one started with `spawn_as`.
    fn finish_as(&self, name: &str, child: KillOnDrop) -> (Option<i32>, String) {
        let started = Instant::now();
        let mut child = child;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                let err = fs::read_to_string(self.file(&format!("{name}.err"))).unwrap();
                return (status.code(), err);
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "wineo didn't finish"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.f.root.path().join(name)
    }

    /// Writes `bin/NAME` as a launcher that leaves a child running for
    /// `tenths` tenths of a second, which records its pid in `NAME.child`,
    /// and exits.
    fn launcher(&self, name: &str, tenths: u32) -> PathBuf {
        self.launcher_with(name, tenths, "")
    }

    /// `launcher`, with `trap` set in the child first.
    fn launcher_with(&self, name: &str, tenths: u32, trap: &str) -> PathBuf {
        let exe = self.file("bin").join(name);
        let child = self.file(&format!("{name}.child"));
        write_script(
            &exe,
            format!(
                "#!/bin/sh\nsh -c '{trap}echo $$ >\"$1\"; i=0; while [ \"$i\" -lt {tenths} ]; do sleep 0.1; i=$((i + 1)); done' child '{}' &\n",
                child.display()
            ),
        );
        exe
    }

    /// The pid the launcher's child recorded.
    fn child(&self, name: &str) -> u32 {
        let path = self.file(&format!("{name}.child"));
        let mut pid = None;
        wait_for("the launcher's child", || {
            pid = fs::read_to_string(&path)
                .ok()
                .and_then(|text| text.trim().parse().ok());
            pid.is_some()
        });
        pid.unwrap()
    }

    fn server_log(&self) -> String {
        fs::read_to_string(
            self.app
                .join("Contents/SharedSupport/CrossOver/bin/fake-wineserver-arm64.log"),
        )
        .unwrap_or_default()
    }

    /// The `wineserver-arm64` calls so far with `flag`.
    fn server_calls(&self, flag: &str) -> usize {
        self.server_log()
            .lines()
            .filter(|line| line.split_whitespace().next() == Some(flag))
            .count()
    }

    fn wrapper_log(&self) -> String {
        fs::read_to_string(self.bottle().join("fake-crossover.log")).unwrap_or_default()
    }

    fn bottle(&self) -> PathBuf {
        self.f.root.path().join("prefixes/game")
    }

    /// Whether the bottle runs anything, as `wineserver -k0` says. A record
    /// can outlast its programs, when wineo kills a `-k` still out once the
    /// bottle settles.
    fn busy(&self) -> bool {
        let code = std::process::Command::new(
            self.app
                .join("Contents/SharedSupport/CrossOver/bin/wineserver-arm64"),
        )
        .arg("-k0")
        .env("WINEPREFIX", self.bottle())
        .stdin(Stdio::null())
        .status()
        .unwrap()
        .code();
        match code {
            Some(0) => true,
            Some(1) => false,
            other => panic!("wineserver -k0 couldn't tell: {other:?}"),
        }
    }

    /// Nothing the fixture started is left running.
    fn assert_empty(&self) {
        let root = self.f.root.path();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut left = processes_in_explained(root);
        while !left.is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
            left = processes_in_explained(root);
        }
        let found: Vec<String> = left
            .iter()
            .map(|(pid, how)| format!("{} ({how})", describe(*pid)))
            .collect();
        kill_fake_programs(root);
        assert!(left.is_empty(), "left running:\n{}", found.join("\n"));
    }

    fn lose_the_run(&self) {
        let supervisor = self.f.runtime("game").holder_pid().unwrap().unwrap();
        kill(supervisor);
        wait_for("the run lock to go", || {
            !self.f.runtime("game").is_running().unwrap()
        });
    }
}

fn kill(pid: u32) {
    if let Some(pid) = Pid::from_raw(pid as i32) {
        let _ = kill_process(pid, Signal::KILL);
    }
}

fn interrupt(child: &KillOnDrop) {
    kill_process(Pid::from_raw(child.id() as i32).unwrap(), Signal::INT).unwrap();
}

/// A launcher that exits at once still leaves its run going, since what it
/// started runs on in the bottle; `stop` asks the bottle to end its session,
/// then kills what ignored that through its wineserver.
#[test]
fn a_crossover_run_outlives_its_launcher_and_stop_ends_what_it_left() {
    let b = Bottle::new();
    b.launcher_with("game.exe", 300, "trap \"\" TERM; ");
    assert_success(&b.run(&["start", "game"]));
    let child = b.child("game.exe");
    // The wrapper returned when the launcher exited; the run goes on.
    thread::sleep(Duration::from_millis(300));
    assert!(b.f.runtime("game").is_running().unwrap());
    assert!(process_running(child));

    assert_success(&b.run(&["stop", "game"]));
    assert!(!process_running(child));
    assert!(
        b.wrapper_log()
            .contains("arg=wineboot\narg=--end-session\n")
    );
    assert!(b.server_calls("-k") >= 1, "{}", b.server_log());
    b.f.wait_for_run_end("game", "stopped");
    assert!(!b.busy());
    b.assert_empty();
}

/// What ends on its own when asked needs no kill. The fake's programs end
/// for `wineboot --end-session` only in a bottle marked as holding ones
/// that close when asked, as Windows programs with a window do.
#[test]
fn stopping_a_crossover_run_that_ends_when_asked_kills_nothing() {
    let b = Bottle::new();
    fs::write(b.bottle().join("fake-ends-when-asked"), "").unwrap();
    b.launcher("game.exe", 300);
    assert_success(&b.run(&["start", "game"]));
    let child = b.child("game.exe");
    assert_success(&b.run(&["stop", "game"]));
    assert!(!process_running(child));
    assert!(
        b.wrapper_log()
            .contains("arg=wineboot\narg=--end-session\n")
    );
    assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
    b.f.wait_for_run_end("game", "stopped");
    b.assert_empty();
}

/// A run in the foreground ends once the bottle is idle, not when its
/// launcher exits.
#[test]
fn a_crossover_run_ends_when_its_bottle_goes_idle() {
    let b = Bottle::new();
    b.launcher("game.exe", 15);
    let started = Instant::now();
    let output = b.run(&["run", "game"]);
    assert_success(&output);
    assert!(started.elapsed() >= Duration::from_millis(1500));
    assert!(!process_running(b.child("game.exe")));
    assert!(b.server_calls("-w") >= 1, "{}", b.server_log());
    assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
    assert!(!b.busy());
    b.assert_empty();
}

/// Ctrl+C on an exec with no run of the environment ends the program through
/// its bottle.
#[test]
fn cancelling_an_exec_on_crossover_ends_the_bottle() {
    let b = Bottle::new();
    let tool = b.tool();
    let exec = b.spawn(&["exec", "game", tool.to_str().unwrap()]);
    let pid = b.child("tool.exe");
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(!err.contains("may still be open"), "{err}");
    assert!(b.server_calls("-k") >= 1, "{}", b.server_log());
    wait_for("the tool to end", || !process_running(pid));
    b.assert_empty();
}

/// With a run of the environment going, Ctrl+C on an exec stops waiting for
/// it and leaves the bottle alone, since a kill there would end the game
/// too, and says so.
#[test]
fn cancelling_an_exec_beside_a_crossover_run_leaves_the_bottle_alone() {
    let b = Bottle::new();
    b.launcher("game.exe", 300);
    assert_success(&b.run(&["start", "game"]));
    let game = b.child("game.exe");
    let tool = b.tool();
    let exec = b.spawn(&["exec", "game", tool.to_str().unwrap()]);
    let pid = b.child("tool.exe");
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(
        err.contains("tool.exe may still be open, since game is running in the same bottle."),
        "{err}"
    );
    assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
    assert!(process_running(game));
    assert!(process_running(pid));

    assert_success(&b.run(&["stop", "game"]));
    assert!(!process_running(game));
    assert!(!process_running(pid));
    b.assert_empty();
}

/// Another exec in the bottle is left running by a canceled one, which says
/// something else is there rather than name a run that isn't. The last one's
/// cancel then ends the bottle, with what the first left in it.
#[test]
fn cancelling_an_exec_beside_another_leaves_the_bottle_alone() {
    for forced in [false, true] {
        let b = Bottle::new();
        let start = |name: &str| {
            let tool = b.tool_as(name);
            let exec = b.spawn_as(name, &["exec", "game", tool.to_str().unwrap()]);
            (exec, b.child(name))
        };
        let cancel = if forced { force } else { interrupt };
        let (first, first_pid) = start("first.exe");
        let (second, second_pid) = start("second.exe");
        cancel(&first);
        let (code, err) = b.finish_as("first.exe", first);
        assert_eq!(code, Some(130), "{err}");
        assert!(
            err.contains(
                "first.exe may still be open, since something else is using the same bottle."
            ),
            "{err}"
        );
        assert!(!err.contains("game is running"), "{err}");
        assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
        assert!(process_running(first_pid) && process_running(second_pid));

        cancel(&second);
        let (code, err) = b.finish_as("second.exe", second);
        assert_eq!(code, Some(130), "{err}");
        assert!(!err.contains("may still be open"), "{err}");
        assert_eq!(b.server_calls("-k"), 1, "{}", b.server_log());
        wait_for("both tools to end", || {
            !process_running(first_pid) && !process_running(second_pid)
        });
        b.assert_empty();
    }
}

/// Execs canceled at the same moment, as by one closing terminal, don't keep
/// the bottle going for each other.
#[test]
fn execs_canceled_together_end_the_bottle() {
    let b = Bottle::new();
    let names = ["first.exe", "second.exe", "third.exe"];
    let execs = names.map(|name| {
        let tool = b.tool_as(name);
        b.spawn_patient(name, &["exec", "game", tool.to_str().unwrap()])
    });
    let pids = names.map(|name| b.child(name));
    execs.iter().for_each(interrupt);
    for (name, exec) in names.into_iter().zip(execs) {
        let (code, err) = b.finish_as(name, exec);
        assert_eq!(code, Some(130), "{name}: {err}");
        assert!(!err.contains("may still be open"), "{name}: {err}");
    }
    wait_for("the tools to end", || {
        pids.iter().all(|pid| !process_running(*pid))
    });
    b.assert_empty();
}

/// An exec from a game folder waiting on its bottle leaves another exec's
/// program alone too when it's canceled.
#[test]
fn cancelling_a_folder_exec_beside_another_leaves_the_bottle_alone() {
    let b = Bottle::new();
    let folder = fs::canonicalize(b.f.root.path())
        .unwrap()
        .join("Games/Tool");
    fs::create_dir_all(&folder).unwrap();
    b.f.gog_folder(&folder, Some("game"), 1_207_658_924, false);
    let other = b.tool_as("other.exe");
    let other_exec = b.spawn_as("other", &["exec", "game", other.to_str().unwrap()]);
    let other_pid = b.child("other.exe");
    // Hands off and exits, so its exec waits on the bottle.
    let tool = b.launcher("tool.exe", 300);
    let exec = b.spawn(&[
        "exec",
        "game",
        tool.to_str().unwrap(),
        folder.to_str().unwrap(),
    ]);
    let pid = b.child("tool.exe");
    wait_for("the exec to wait on the bottle", || {
        b.server_calls("-w") >= 1
    });
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(
        err.contains("tool.exe may still be open, since something else is using the same bottle."),
        "{err}"
    );
    assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
    assert!(process_running(other_pid) && process_running(pid));
    interrupt(&other_exec);
    assert_eq!(b.finish_as("other", other_exec).0, Some(130));
    b.assert_empty();
}

/// A lost run whose bottle still runs says so, in text and JSON, until
/// `stop` ends the bottle; one whose bottle can't be asked says nothing
/// either way.
#[test]
fn status_says_when_a_lost_crossover_runs_bottle_still_runs() {
    let b = Bottle::new();
    b.launcher("game.exe", 300);
    assert_success(&b.run(&["start", "game"]));
    let child = b.child("game.exe");
    b.lose_the_run();
    assert!(process_running(child));

    let status = b.run(&["status", "game"]);
    assert_success(&status);
    assert!(
        stdout(&status).contains("wineo lost track of the run"),
        "{}",
        stdout(&status)
    );
    assert!(
        stdout(&status).contains("\n  Its bottle is still running.\n"),
        "{}",
        stdout(&status)
    );
    let json = b.run(&["status", "game", "--json"]);
    assert_success(&json);
    assert!(
        stdout(&json).contains("\"bottle_busy\":true"),
        "{}",
        stdout(&json)
    );

    // `-k0` can't tell: neither busy nor idle is claimed.
    fs::write(b.bottle().join("fake-k0-unclear"), "").unwrap();
    let status = b.run(&["status", "game"]);
    assert!(!stdout(&status).contains("bottle"), "{}", stdout(&status));
    let json = b.run(&["status", "game", "--json"]);
    assert!(!stdout(&json).contains("bottle_busy"), "{}", stdout(&json));
    fs::remove_file(b.bottle().join("fake-k0-unclear")).unwrap();

    assert_success(&b.run(&["stop", "game"]));
    assert!(!process_running(child));
    let status = b.run(&["status", "game"]);
    assert!(!stdout(&status).contains("bottle"), "{}", stdout(&status));
    assert_eq!(
        fs::read_to_string(b.f.stats_log("game"))
            .unwrap_or_default()
            .matches("\"end\":\"lost\"")
            .count(),
        1
    );
    b.assert_empty();
}

/// Started and after hooks run on CrossOver as on Wine: the started hook
/// beside the game and ended with it, and the after hook once the bottle is
/// idle.
#[test]
fn hooks_run_around_a_crossover_run() {
    let b = Bottle::new();
    let marks = b.file("marks");
    let m = marks.display();
    b.configure(&format!(
        "[hooks]\nstarted = 'echo started >>\"{m}\"; i=0; while [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done'\nafter = '[ -e \"$WINEO_PREFIX/fake-pids\" ] && echo busy >>\"{m}\"; echo after >>\"{m}\"'\n"
    ));
    b.launcher("game.exe", 10);
    assert_success(&b.run(&["run", "game"]));
    assert_eq!(
        fs::read_to_string(&marks).unwrap(),
        "started\nafter\n",
        "{}",
        b.f.log("game")
    );
    b.assert_empty();
}

/// What CrossOver can't do is refused before any hook runs.
#[test]
fn what_crossover_cant_do_yet_is_refused_before_the_before_hook() {
    for (setting, what) in [
        ("mangohud = true\n", "MangoHud"),
        ("gamemode = true\n", "gamemode"),
        ("winetricks = [\"corefonts\"]\n", "Winetricks"),
    ] {
        let b = Bottle::new();
        let mark = b.file("before-ran");
        b.launcher("game.exe", 1);
        b.configure(&format!(
            "{setting}\n[hooks]\nbefore = 'touch \"{}\"'\n",
            mark.display()
        ));
        let output = b.run(&["run", "game"]);
        assert!(!output.status.success(), "{what}");
        assert!(
            stderr(&output).contains("Not available on macOS."),
            "{what}: {}",
            stderr(&output)
        );
        assert!(!mark.exists(), "{what}: the before hook ran");
        assert!(!b.wrapper_log().contains("game.exe"), "{what}");
    }
}

fn force(child: &KillOnDrop) {
    kill_process(Pid::from_raw(child.id() as i32).unwrap(), Signal::USR1).unwrap();
}

/// A cancel forced from the start, which begins at the kill, still sees to
/// the bottle: with no run it's ended, and with one it's left and said so.
#[test]
fn a_forced_exec_cancel_on_crossover_still_sees_to_the_bottle() {
    let b = Bottle::new();
    let tool = b.tool();
    let exec = b.spawn(&["exec", "game", tool.to_str().unwrap()]);
    let pid = b.child("tool.exe");
    force(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(b.server_calls("-k") >= 1, "{}", b.server_log());
    wait_for("the tool to end", || !process_running(pid));

    b.launcher("game.exe", 300);
    assert_success(&b.run(&["start", "game"]));
    let game = b.child("game.exe");
    fs::remove_file(b.file("tool.exe.child")).unwrap();
    let kills = b.server_calls("-k");
    let exec = b.spawn(&["exec", "game", tool.to_str().unwrap()]);
    let pid = b.child("tool.exe");
    force(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(
        err.contains("tool.exe may still be open, since game is running in the same bottle."),
        "{err}"
    );
    assert_eq!(b.server_calls("-k"), kills, "{}", b.server_log());
    assert!(process_running(game) && process_running(pid));
    assert_success(&b.run(&["stop", "game"]));
    b.assert_empty();
}

/// A run lost while an exec runs beside it still holds the bottle: the
/// cancel leaves the bottle alone and says so, whatever owns the game now.
#[test]
fn cancelling_an_exec_beside_a_lost_crossover_run_leaves_the_bottle_alone() {
    let b = Bottle::new();
    b.launcher("game.exe", 300);
    assert_success(&b.run(&["start", "game"]));
    let game = b.child("game.exe");
    let tool = b.tool();
    let exec = b.spawn(&["exec", "game", tool.to_str().unwrap()]);
    let pid = b.child("tool.exe");
    b.lose_the_run();
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(
        err.contains("tool.exe may still be open, since game is running in the same bottle."),
        "{err}"
    );
    assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
    assert!(process_running(game) && process_running(pid));
    assert_success(&b.run(&["stop", "game"]));
    b.assert_empty();
}

/// A cancel whose kill leaves the bottle running says it couldn't confirm
/// the stop and fails, rather than claim it.
#[test]
fn an_exec_cancel_whose_kill_fails_says_so() {
    let b = Bottle::new();
    let tool = b.tool();
    let exec = KillOnDrop::new(
        b.wineo()
            .args(["exec", "game", tool.to_str().unwrap()])
            .env("FAKE_KILL_FAILS", "1")
            .stdin(Stdio::null())
            .stdout(fs::File::create(b.file("wineo.out")).unwrap())
            .stderr(fs::File::create(b.file("wineo.err")).unwrap())
            .spawn()
            .unwrap(),
    );
    let pid = b.child("tool.exe");
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    assert_ne!(code, Some(0), "{err}");
    assert_ne!(code, Some(130), "{err}");
    assert!(
        err.contains("CrossOver's wrapper could not be confirmed stopped"),
        "{err}"
    );
    assert!(process_running(pid));
    let killed = std::process::Command::new(
        b.app
            .join("Contents/SharedSupport/CrossOver/bin/wineserver-arm64"),
    )
    .arg("-k")
    .env("WINEPREFIX", b.bottle())
    .status()
    .unwrap();
    assert!(killed.success());
    b.assert_empty();
}

/// A `-k` that can't even start, with `wineserver-arm64` no longer
/// executable, proves nothing ended, so the cancel fails as one whose kill
/// failed does.
#[test]
fn an_exec_cancel_whose_kill_cant_run_says_so() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bottle::new();
    let tool = b.tool();
    let exec = b.spawn(&["exec", "game", tool.to_str().unwrap()]);
    let pid = b.child("tool.exe");
    let server = b
        .app
        .join("Contents/SharedSupport/CrossOver/bin/wineserver-arm64");
    let mode = fs::metadata(&server).unwrap().permissions().mode();
    fs::set_permissions(&server, fs::Permissions::from_mode(mode & !0o111)).unwrap();
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    fs::set_permissions(&server, fs::Permissions::from_mode(mode)).unwrap();
    assert_ne!(code, Some(0), "{err}");
    assert_ne!(code, Some(130), "{err}");
    assert!(
        err.contains("CrossOver's wrapper could not be confirmed stopped"),
        "{err}"
    );
    assert!(process_running(pid));
    let killed = std::process::Command::new(&server)
        .arg("-k")
        .env("WINEPREFIX", b.bottle())
        .status()
        .unwrap();
    assert!(killed.success());
    b.assert_empty();
}

/// A Ctrl+C between a folder exec's wrapper exiting and its wait on the
/// bottle still counts: the bottle is ended, and the exit is 130. The gate
/// that reaches that moment is read only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn an_exec_cancel_between_the_wrapper_and_the_bottle_wait_ends_the_bottle() {
    let b = Bottle::new();
    let folder = fs::canonicalize(b.f.root.path())
        .unwrap()
        .join("Games/Tool");
    fs::create_dir_all(&folder).unwrap();
    b.f.gog_folder(&folder, Some("game"), 1_207_658_924, false);
    // Hands off and exits, so the exec goes on to wait on the bottle.
    let tool = b.launcher("tool.exe", 300);
    let gate = b.file("gate");
    let exec = KillOnDrop::new(
        b.wineo()
            .args([
                "exec",
                "game",
                tool.to_str().unwrap(),
                folder.to_str().unwrap(),
            ])
            .env("WINEO_TEST_EXEC_BOTTLE_GATE", &gate)
            .stdin(Stdio::null())
            .stdout(fs::File::create(b.file("wineo.out")).unwrap())
            .stderr(fs::File::create(b.file("wineo.err")).unwrap())
            .spawn()
            .unwrap(),
    );
    let pid = b.child("tool.exe");
    wait_for("the exec to reach the gate", || gate.exists());
    interrupt(&exec);
    // Time for the signal to land while the exec is held there.
    std::thread::sleep(Duration::from_millis(300));
    fs::remove_file(&gate).unwrap();
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(b.server_calls("-k") >= 1, "{}", b.server_log());
    wait_for("the tool to end", || !process_running(pid));
    b.assert_empty();
}

/// From a tracked game folder, an exec on CrossOver keeps the folder until
/// the bottle is idle, and a Ctrl+C there sees to the bottle as any exec
/// cancel does: a run's game is never asked to end or killed.
#[test]
fn cancelling_an_exec_from_a_game_folder_beside_a_crossover_run_leaves_the_bottle_alone() {
    let b = Bottle::new();
    let folder = fs::canonicalize(b.f.root.path())
        .unwrap()
        .join("Games/Tool");
    fs::create_dir_all(&folder).unwrap();
    b.f.gog_folder(&folder, Some("game"), 1_207_658_924, false);
    b.launcher("game.exe", 300);
    assert_success(&b.run(&["start", "game"]));
    let game = b.child("game.exe");
    // Hands off and exits, so the exec waits on the bottle.
    let tool = b.launcher("tool.exe", 300);
    let exec = b.spawn(&[
        "exec",
        "game",
        tool.to_str().unwrap(),
        folder.to_str().unwrap(),
    ]);
    let pid = b.child("tool.exe");
    wait_for("the wrapper to return", || {
        b.wrapper_log().matches("tool.exe").count() == 1 && b.server_calls("-w") >= 2
    });
    interrupt(&exec);
    let (code, err) = b.finish(exec);
    assert_eq!(code, Some(130), "{err}");
    assert!(
        err.contains("tool.exe may still be open, since game is running in the same bottle."),
        "{err}"
    );
    assert!(
        !b.wrapper_log().contains("--end-session"),
        "{}",
        b.wrapper_log()
    );
    assert_eq!(b.server_calls("-k"), 0, "{}", b.server_log());
    assert!(process_running(game) && process_running(pid));
    assert_success(&b.run(&["stop", "game"]));
    b.assert_empty();
}

/// CrossOver's own refusals come before the `before` hook too: a variable
/// wineo manages there, from any `[env]` or `-e`, and a folder where the
/// bottle should be that isn't one, or that is one the app can't run.
#[test]
fn crossover_refusals_come_before_the_before_hook() {
    for case in ["env", "global", "override", "empty folder", "rosetta"] {
        let b = Bottle::new();
        let mark = b.file("before-ran");
        b.launcher("game.exe", 1);
        let before = format!("[hooks]\nbefore = 'touch \"{}\"'\n", mark.display());
        let mut args = vec!["run", "game"];
        match case {
            "env" => b.configure(&format!("{before}\n[env]\nCX_ROOT = '/tmp'\n")),
            "global" => {
                b.f.global_config("stop_timeout = 1\n\n[env]\nCX_BOTTLE = 'other'\n");
                b.configure(&before);
            }
            "override" => {
                b.configure(&before);
                args.extend(["-e", "WINEPREFIX=/tmp/other"]);
            }
            "rosetta" => {
                b.configure(&before);
                fs::write(
                    b.bottle().join("cxbottle.conf"),
                    "[Bottle]\n\"WineArch\" = \"win64\"\n",
                )
                .unwrap();
            }
            _ => {
                b.configure(&before);
                fs::remove_dir_all(b.bottle()).unwrap();
                fs::create_dir_all(b.bottle()).unwrap();
            }
        }
        let output = b.run(&args);
        assert!(!output.status.success(), "{case}");
        let expected = match case {
            "empty folder" => "already exists, and CrossOver makes each bottle in a new folder.",
            "rosetta" => "arm64",
            _ => "is managed by wineo and can't be overridden",
        };
        assert!(
            stderr(&output).contains(expected),
            "{case}: {}",
            stderr(&output)
        );
        assert!(!mark.exists(), "{case}: the before hook ran");
    }
}

/// CrossOver's wrapper lowers x87 precision unless the variable is already
/// set, which corrupts paths in Inno Setup installers, so an installer gets
/// full precision, a person's own value wins, and nothing else is touched.
#[test]
fn only_installers_get_full_x87_precision_on_crossover() {
    const FEX: &str = "FEX_X87REDUCEDPRECISION";
    let b = Bottle::new();
    let seen = b.file("seen");
    let program = |name: &str| {
        let exe = b.file("bin").join(name);
        write_script(
            &exe,
            format!(
                "#!/bin/sh\nprintf '%s' \"${{{FEX}-unset}}\" >'{}'\n",
                seen.display()
            ),
        );
        exe.to_str().unwrap().to_owned()
    };
    let setup = program("setup.exe");
    program("game.exe");
    // The variable is inherited only where a case says so.
    let sees = |args: &[&str], inherited: Option<&str>| {
        let _ = fs::remove_file(&seen);
        let mut wineo = b.wineo();
        wineo.env_remove(FEX);
        if let Some(value) = inherited {
            wineo.env(FEX, value);
        }
        assert_success(&wineo.args(args).output().unwrap());
        wait_for("the program to run", || {
            fs::read_to_string(&seen).is_ok_and(|text| !text.is_empty())
        });
        fs::read_to_string(&seen).unwrap()
    };
    let new = |name: &'static str| {
        [
            "new",
            "--name",
            name,
            "--runner",
            "crossover",
            "--install-exe",
            &setup,
        ]
    };

    assert_eq!(sees(&new("plain"), None), "0");
    assert_eq!(sees(&new("inherited"), Some("1")), "1");
    b.f.global_config(&format!("stop_timeout = 1\n\n[env]\n{FEX} = \"1\"\n"));
    assert_eq!(sees(&new("global"), None), "1");
    b.f.global_config("stop_timeout = 1\n");

    assert_eq!(sees(&["exec", "game", &setup], None), "unset");
    assert_eq!(sees(&["run", "game"], None), "unset");
    assert_eq!(sees(&["start", "game"], None), "unset");
    b.f.wait_for_run_end("game", "exited");
    b.assert_empty();
}
