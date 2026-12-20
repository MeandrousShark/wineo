//! Launches through the lock file and socket, which macOS uses. Each launch
//! runs in a child copy of this test binary with a home and temp dir of the
//! test's own, and claims the way `run()` does on macOS without opening a
//! window. Nothing here needs a session bus, so these run on Linux too.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc as std_mpsc;
use std::time::{Duration, Instant};

use super::super::socket::places;
use super::super::{Claim, RELEASE_WAIT, SHOW_WAIT};
use super::paths;
use crate::test_script::KillOnDrop;

/// How long a test waits for a child to answer.
const PATIENCE: Duration = Duration::from_secs(15);
const CHILD: &str = "WINEO_SOCKET_TEST_CHILD";
const CHILD_TEST: &str = "instance::tests::socket::child_launches";
const LINE: &str = "instance: ";

/// The claim a launch makes: the real one on macOS, and on Linux the same
/// socket claim with the temp dir macOS would use.
fn claim(paths: &wineo_core::paths::Paths) -> Claim {
    #[cfg(target_os = "macos")]
    {
        super::super::claim(paths)
    }
    #[cfg(not(target_os = "macos"))]
    {
        super::super::socket::claim(paths, &std::env::temp_dir())
    }
}

/// Not a test of its own: the launch the others start. It claims its
/// environment's root and prints what it got. An owner then prints each
/// `Show` and takes "refuse", "leave", and "count" (how many `Show` calls it
/// has taken) on stdin.
#[test]
fn child_launches() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let paths = wineo_core::paths::Paths::from_env(None).unwrap();
    let instance = match claim(&paths) {
        Claim::Owner(instance) => instance,
        Claim::Shown => {
            println!("{LINE}shown");
            return;
        }
        Claim::Alone => {
            println!("{LINE}alone");
            return;
        }
    };
    println!("{LINE}owner");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let commands = instance.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() {
            match line.as_deref() {
                Ok("refuse") => {
                    commands.refuse_shows();
                    println!("{LINE}refused");
                }
                Ok("leave") => {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap()
                        .block_on(commands.leave());
                    println!("{LINE}left");
                }
                Ok("count") => {
                    println!("{LINE}count {}", *commands.shows.borrow());
                }
                _ => {}
            }
        }
        std::process::exit(0);
    });
    runtime.block_on(async move {
        use iced::futures::StreamExt;
        let shows = instance.shows();
        let mut stream = std::pin::pin!(super::super::shows(&shows));
        while stream.next().await.is_some() {
            println!("{LINE}show");
        }
    });
}

/// The roots a launch can have: the default one under its home, a
/// portable folder, or a custom data dir.
#[derive(Clone, Copy)]
enum Root<'a> {
    Default,
    Portable(&'a Path),
    Data(&'a Path),
}

/// Where a test's launches live: one home and one temp dir for all of them,
/// as for one user.
struct Host {
    home: tempfile::TempDir,
    temp: PathBuf,
    _temp: tempfile::TempDir,
}

impl Host {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        Self {
            home: tempfile::tempdir().unwrap(),
            temp: temp.path().to_owned(),
            _temp: temp,
        }
    }

    /// With `temp` as the temp dir instead.
    fn with_temp(temp: PathBuf) -> Self {
        Self {
            temp,
            ..Self::new()
        }
    }

    fn launch(&self, root: Root) -> Launch {
        Launch::start(self, root)
    }

    /// The socket a launch for `root` listens on.
    fn socket(&self, root: Root) -> PathBuf {
        places(&self.paths(root), &self.temp).unwrap().1
    }

    /// The paths a launch for `root` resolves, worked out here the same way.
    fn paths(&self, root: Root) -> wineo_core::paths::Paths {
        let home = self.home.path().to_str().unwrap();
        match root {
            Root::Default => paths(&[("HOME", home)]),
            Root::Portable(folder) => paths(&[
                ("HOME", home),
                (wineo_core::paths::PORTABLE_VAR, folder.to_str().unwrap()),
            ]),
            Root::Data(dir) => paths(&[("HOME", home), ("XDG_DATA_HOME", dir.to_str().unwrap())]),
        }
    }
}

/// One launch, with its printed lines.
struct Launch {
    process: KillOnDrop,
    stdin: std::process::ChildStdin,
    lines: std_mpsc::Receiver<String>,
}

impl Launch {
    fn start(host: &Host, root: Root) -> Self {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([CHILD_TEST, "--exact", "--nocapture", "--test-threads=1"])
            .env_clear()
            .env(CHILD, "1")
            .env("HOME", host.home.path())
            .env("TMPDIR", &host.temp)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        match root {
            Root::Default => {}
            Root::Portable(folder) => {
                command.env(wineo_core::paths::PORTABLE_VAR, folder);
            }
            Root::Data(dir) => {
                command.env("XDG_DATA_HOME", dir);
            }
        }
        let mut child = command.spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (send, lines) = std_mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                // The first one shares its line with the harness's own.
                if let Some((_, said)) = line.split_once(LINE)
                    && send.send(said.to_owned()).is_err()
                {
                    return;
                }
            }
        });
        Self {
            process: KillOnDrop::new(child),
            stdin,
            lines,
        }
    }

    /// The next line the launch prints, within `PATIENCE`.
    fn next(&mut self) -> String {
        self.lines
            .recv_timeout(PATIENCE)
            .unwrap_or_else(|_| panic!("the launch said nothing"))
    }

    fn expect(&mut self, wanted: &str) {
        assert_eq!(self.next(), wanted);
    }

    /// Nothing more within a short while.
    fn quiet(&mut self) {
        if let Ok(line) = self.lines.recv_timeout(Duration::from_millis(300)) {
            panic!("unexpected {line:?}");
        }
    }

    /// The owner's answer to "count", skipping its "show" lines.
    fn next_count(&mut self) -> u64 {
        loop {
            let line = self.next();
            if let Some(count) = line.strip_prefix("count ") {
                return count.parse().unwrap();
            }
            assert_eq!(line, "show");
        }
    }

    fn send(&mut self, command: &str) {
        writeln!(self.stdin, "{command}").unwrap();
    }

    fn pid(&self) -> rustix::process::Pid {
        rustix::process::Pid::from_raw(self.process.id().try_into().unwrap()).unwrap()
    }

    /// Waits for the launch to end on its own.
    fn exit_status(&mut self) -> ExitStatus {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "the launch didn't exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A second launch for the same root shows this one and exits zero.
    fn is_shown_by(&mut self, host: &Host, root: Root) {
        let mut again = host.launch(root);
        again.expect("shown");
        assert!(again.exit_status().success());
        self.expect("show");
    }
}

#[test]
fn the_lock_and_socket_are_named_by_the_root() {
    let temp = Path::new("/tmp/t");
    let (lock, socket) = places(&paths(&[("HOME", "/home/me")]), temp).unwrap();
    assert!(lock.ends_with(".locks/gui-default.lock"), "{lock:?}");
    assert_eq!(socket, temp.join("wineo-gui-default.sock"));
    // The same hash the bus name ends in on Linux, pinned there too.
    let portable = paths(&[
        ("HOME", "/home/me"),
        (wineo_core::paths::PORTABLE_VAR, "/games/wineo"),
    ]);
    let (lock, socket) = places(&portable, temp).unwrap();
    assert!(lock.ends_with(".locks/gui-8174faa4c3c3.lock"), "{lock:?}");
    assert_eq!(socket, temp.join("wineo-gui-8174faa4c3c3.sock"));
    let custom = paths(&[("HOME", "/home/me"), ("XDG_CONFIG_HOME", "/conf")]);
    let (_, socket) = places(&custom, temp).unwrap();
    assert_eq!(socket, temp.join("wineo-gui-8d5bfa9def24.sock"));
    // Host-wide, beside the other cross-root locks, whatever the root.
    assert_eq!(
        lock.parent(),
        places(&paths(&[("HOME", "/home/me")]), temp)
            .unwrap()
            .0
            .parent()
    );
}

#[test]
fn a_second_launch_shows_the_first_and_exits_zero() {
    let host = Host::new();
    let mut first = host.launch(Root::Default);
    first.expect("owner");
    assert!(host.socket(Root::Default).exists());
    first.is_shown_by(&host, Root::Default);
    // And again, for a launcher clicked twice.
    first.is_shown_by(&host, Root::Default);
}

#[test]
fn two_roots_are_two_apps() {
    let host = Host::new();
    let folder = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let portable_root = Root::Portable(folder.path());
    let data_root = Root::Data(data.path());
    let mut default = host.launch(Root::Default);
    default.expect("owner");
    let mut portable = host.launch(portable_root);
    portable.expect("owner");
    let mut custom = host.launch(data_root);
    custom.expect("owner");
    let sockets = [
        host.socket(Root::Default),
        host.socket(portable_root),
        host.socket(data_root),
    ];
    for socket in &sockets {
        assert!(socket.exists(), "{socket:?}");
    }
    assert_ne!(sockets[0], sockets[1]);
    assert_ne!(sockets[1], sockets[2]);

    // A relaunch reaches only the app for its own root.
    portable.is_shown_by(&host, portable_root);
    default.quiet();
    custom.quiet();
    custom.is_shown_by(&host, data_root);
    default.quiet();
    portable.quiet();
}

#[test]
fn a_long_portable_root_still_finds_its_app() {
    let host = Host::new();
    let folder = tempfile::tempdir().unwrap();
    let mut long = folder.path().to_owned();
    for letter in ['a', 'b', 'c'] {
        long.push(letter.to_string().repeat(60));
    }
    std::fs::create_dir_all(&long).unwrap();
    // Too long for a socket of its own, which is why it's in the temp dir.
    assert!(long.as_os_str().len() > 104);
    let root = Root::Portable(&long);
    assert!(host.socket(root).starts_with(&host.temp));
    let mut first = host.launch(root);
    first.expect("owner");
    first.is_shown_by(&host, root);
}

#[test]
fn a_socket_path_too_long_carries_on_alone() {
    let temp = tempfile::tempdir().unwrap();
    let long = temp.path().join("t".repeat(120));
    std::fs::create_dir_all(&long).unwrap();
    let host = Host::with_temp(long);
    assert!(places(&host.paths(Root::Default), &host.temp).is_none());
    for _ in 0..2 {
        let mut launch = host.launch(Root::Default);
        launch.expect("alone");
        assert!(launch.exit_status().success());
    }
}

#[test]
fn a_stale_socket_after_a_kill_is_taken_over() {
    let host = Host::new();
    let mut first = host.launch(Root::Default);
    first.expect("owner");
    rustix::process::kill_process(first.pid(), rustix::process::Signal::KILL).unwrap();
    assert!(!first.exit_status().success());
    // The killed owner never got to remove its socket.
    let socket = host.socket(Root::Default);
    assert!(socket.exists());

    let started = Instant::now();
    let mut second = host.launch(Root::Default);
    second.expect("owner");
    // It took the free lock at once rather than waiting out the dead socket.
    assert!(started.elapsed() < SHOW_WAIT);
    second.is_shown_by(&host, Root::Default);
}

#[test]
fn a_launch_after_the_first_left_starts_fresh() {
    let host = Host::new();
    let mut first = host.launch(Root::Default);
    first.expect("owner");
    first.send("leave");
    first.expect("left");
    assert!(!host.socket(Root::Default).exists());

    let mut second = host.launch(Root::Default);
    second.expect("owner");
    first.quiet();
}

#[test]
fn a_launch_during_a_slow_exit_waits_for_the_lock() {
    let host = Host::new();
    let mut first = host.launch(Root::Default);
    first.expect("owner");
    // The exit has begun but the lock hasn't gone yet.
    first.send("refuse");
    first.expect("refused");

    let mut second = host.launch(Root::Default);
    std::thread::sleep(Duration::from_millis(300));
    first.send("leave");
    first.expect("left");
    second.expect("owner");
    first.quiet();
    second.is_shown_by(&host, Root::Default);
}

#[test]
fn a_launch_finding_a_stuck_owner_starts_anyway() {
    let host = Host::new();
    let mut first = host.launch(Root::Default);
    first.expect("owner");
    // Stopped, it holds the lock and never answers.
    let pid = first.pid();
    rustix::process::kill_process(pid, rustix::process::Signal::STOP).unwrap();

    let started = Instant::now();
    let mut second = host.launch(Root::Default);
    second.expect("alone");
    // Only a hang guard: one Show's wait, then the release wait, and a
    // margin for starting the child.
    assert!(started.elapsed() < SHOW_WAIT + RELEASE_WAIT + Duration::from_secs(3));
    assert!(second.exit_status().success());

    // The asking connection waited in the socket's queue, so once the owner
    // runs again its count says how often the launch asked: once, since
    // the socket never changed.
    rustix::process::kill_process(pid, rustix::process::Signal::CONT).unwrap();
    let deadline = Instant::now() + PATIENCE;
    loop {
        first.send("count");
        if first.next_count() >= 1 {
            break;
        }
        assert!(Instant::now() < deadline, "the Show never arrived");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Any later asks queued behind the first have landed by now too.
    std::thread::sleep(Duration::from_millis(500));
    first.send("count");
    assert_eq!(first.next_count(), 1);
}

#[test]
fn two_launches_at_once_make_one_app() {
    let host = Host::new();
    for _ in 0..5 {
        let mut a = host.launch(Root::Default);
        let mut b = host.launch(Root::Default);
        let (said_a, said_b) = (a.next(), b.next());
        let (owner, other) = match (said_a.as_str(), said_b.as_str()) {
            ("owner", "shown") => (&mut a, &mut b),
            ("shown", "owner") => (&mut b, &mut a),
            pair => panic!("{pair:?}"),
        };
        assert!(other.exit_status().success());
        owner.expect("show");
        // Killed, so each round after the first also starts from the last
        // owner's stale socket.
        drop(a);
        drop(b);
    }
}
