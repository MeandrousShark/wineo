//! Runs a test again in a child process with environment variables the test
//! process can't set for itself while other tests share it, such as the
//! macOS list core reads for itself.

use std::ffi::OsStr;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Names the test a child runs, so the same test in the parent, or picked by
/// a filter, does nothing.
const CHILD: &str = "WINEO_GUI_TEST_CHILD";

/// Whether this process is the child `run` started for `test`.
pub(crate) fn is(test: &str) -> bool {
    std::env::var_os(CHILD).is_some_and(|name| name == test)
}

/// Runs `test`, by its full path, in a child on `platform`'s list, with both
/// CrossOver names at `app`. Panics with its output when it fails.
pub(crate) fn run(test: &str, platform: &str, app: &std::path::Path) {
    let mut child = command(test);
    child
        .env(wineo_core::crossover::TEST_SWITCH, OsStr::new(app))
        .env(wineo_core::capabilities::TEST_SWITCH, platform)
        .env_remove("WINEO_TEST_LINUX_RUNNERS");
    finish(child, Duration::from_secs(60));
}

/// A folder that a child and the server its parent runs leave files in, to
/// tell each other how far they are.
const GATE: &str = "WINEO_GUI_TEST_GATE";

pub(crate) fn gate() -> std::path::PathBuf {
    std::env::var_os(GATE).expect("only in a child").into()
}

/// Runs `test` in a child that asks the server at `base` for game details.
pub(crate) fn run_online(test: &str, base: &str, gate: &std::path::Path) {
    assert_offline(Some(base));
    let mut child = command(test);
    child
        .env(wineo_core::details::TEST_ADDRESS, base)
        .env(GATE, gate);
    finish(child, Duration::from_secs(300));
}

/// Stops a test whose requests would go to the real stores, which is where a
/// core built without debug assertions sends them whatever the address says.
pub(crate) fn assert_offline(address: Option<&str>) {
    assert!(
        wineo_core::details::is_test_address(address),
        "core would ask the real stores and not {address:?}"
    );
}

fn command(test: &str) -> Command {
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(CHILD, test);
    child
}

fn finish(mut child: Command, limit: Duration) {
    let child = child
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = crate::test_script::KillOnDrop::new(child);
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(started.elapsed() < limit, "the child never ended");
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
