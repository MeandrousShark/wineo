//! Runs on CrossOver: what a launcher leaves in the bottle keeps the run
//! going, and stopping, cancelling, or losing it ends it through the
//! bottle's wineserver.

mod common;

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
        KillOnDrop::new(
            self.wineo()
                .args(args)
                .stdin(Stdio::null())
                .stdout(fs::File::create(self.file("wineo.out")).unwrap())
                .stderr(fs::File::create(self.file("wineo.err")).unwrap())
                .spawn()
                .unwrap(),
        )
    }

    /// Writes `bin/tool.exe`, which records its pid in `tool.exe.child` and
    /// runs for 30 seconds at most, so the wrapper waits for it.
    fn tool(&self) -> PathBuf {
        let tool = self.file("bin/tool.exe");
        write_script(
            &tool,
            format!(
                "#!/bin/sh\necho $$ >'{}'\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
                self.file("tool.exe.child").display()
            ),
        );
        tool
    }

    /// Waits for a spawned wineo for up to 20 seconds, for its exit code
    /// and what it wrote to stderr.
    fn finish(&self, child: KillOnDrop) -> (Option<i32>, String) {
        let started = Instant::now();
        let mut child = child;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                let err = fs::read_to_string(self.file("wineo.err")).unwrap();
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

    fn busy(&self) -> bool {
        self.bottle().join("fake-pids").exists()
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
        err.contains(
            "tool.exe may still be open, since game is running in the same bottle."
        ),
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

/// What CrossOver can't do yet is refused before any hook runs.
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
            stderr(&output).contains(&format!("{what} isn't supported with CrossOver yet.")),
            "{what}: {}",
            stderr(&output)
        );
        assert!(!mark.exists(), "{what}: the before hook ran");
        assert!(!b.wrapper_log().contains("game.exe"), "{what}");
    }
}
