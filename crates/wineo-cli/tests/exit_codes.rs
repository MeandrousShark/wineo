use std::io::{self, BufRead, BufReader, PipeWriter};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::common;
use common::{KillOnDrop, closed_pipe, wait_for_no_reader};

fn closed_stdout(command: &mut Command) -> Output {
    command
        .stdout(closed_pipe())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn assert_quiet_closed_pipe(output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(141), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
}

#[test]
fn templates_closed_stdout_does_not_panic() {
    let fixture = common::Fixture::new();
    let output = closed_stdout(fixture.wineo().arg("templates"));
    assert_quiet_closed_pipe(&output);
}

#[test]
fn generated_completions_closed_stdout_does_not_panic() {
    let fixture = common::Fixture::new();
    let output = closed_stdout(fixture.wineo().args(["completions", "elvish"]));
    assert_quiet_closed_pipe(&output);
}

#[test]
fn dynamic_completions_closed_stdout_does_not_print_error() {
    let fixture = common::Fixture::new();
    let control = fixture.wineo().env("COMPLETE", "fish").output().unwrap();
    assert!(control.status.success());
    assert!(!control.stdout.is_empty());

    let output = closed_stdout(fixture.wineo().env("COMPLETE", "fish"));
    assert_quiet_closed_pipe(&output);
}

#[test]
fn config_print_closed_stdout_exits_141() {
    let fixture = common::Fixture::new();
    fixture.environment("app", "");
    let config = fixture.config_dir().join("environments/app.toml");
    let content = std::fs::read_to_string(&config).unwrap();
    std::fs::write(config, content.trim_end()).unwrap();
    let output = closed_stdout(fixture.wineo().args(["config", "app"]));
    assert_quiet_closed_pipe(&output);
}

#[test]
fn list_json_closed_stdout_exits_141() {
    let fixture = common::Fixture::new();
    let output = closed_stdout(fixture.wineo().args(["list", "--json"]));
    assert_quiet_closed_pipe(&output);
}

#[test]
fn templates_warning_closed_stderr_exits_141() {
    let fixture = common::Fixture::new();
    std::fs::create_dir_all(fixture.config_dir().join("templates")).unwrap();
    std::fs::write(
        fixture.config_dir().join("templates/broken.toml"),
        "[broken",
    )
    .unwrap();
    let output = fixture
        .wineo()
        .arg("templates")
        .stdout(Stdio::null())
        .stderr(closed_pipe())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(141));
}

#[test]
fn error_message_closed_stderr_exits_141() {
    let fixture = common::Fixture::new();
    let output = fixture
        .wineo()
        .args(["config", "missing"])
        .stderr(closed_pipe())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(141));
    assert!(output.stdout.is_empty());
}

#[test]
fn help_closed_stdout_exits_141() {
    let fixture = common::Fixture::new();
    let output = closed_stdout(fixture.wineo().arg("--help"));
    assert_quiet_closed_pipe(&output);
}

#[test]
fn usage_error_closed_stderr_exits_141() {
    let fixture = common::Fixture::new();
    let output = fixture
        .wineo()
        .arg("--invalid")
        .stderr(closed_pipe())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(141));
    assert!(output.stdout.is_empty());
}

#[test]
fn logs_closed_stdout_exits_141() {
    let fixture = common::Fixture::new();
    fixture.environment("app", "");
    let log = fixture.state_dir().join("app/output.log");
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(log, "Wine output\n").unwrap();
    let output = closed_stdout(fixture.wineo().args(["logs", "app"]));
    assert_quiet_closed_pipe(&output);
}

/// A pipe whose reader a child holds, once the child has said so.
fn pipe_with_a_reader() -> (PipeWriter, KillOnDrop) {
    let (reader, writer) = io::pipe().unwrap();
    let mut child = Command::new("sh")
        .args(["-c", "echo held; exec sleep 60"])
        .stdin(reader)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let said = child.stdout.take().unwrap();
    let child = KillOnDrop::new(child);
    let mut line = String::new();
    BufReader::new(said).read_line(&mut line).unwrap();
    assert_eq!(line, "held\n");
    (writer, child)
}

#[test]
fn a_closed_pipe_waits_for_the_last_reader_to_let_go() {
    let (writer, mut child) = pipe_with_a_reader();
    let released = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(300));
            released.store(true, Ordering::SeqCst);
            child.kill().unwrap();
        });
        wait_for_no_reader(&writer, Duration::from_secs(10));
        assert!(
            released.load(Ordering::SeqCst),
            "it returned while the child still held the reader"
        );
    });
}

#[test]
#[should_panic(expected = "something still reads the pipe")]
fn a_closed_pipe_gives_up_on_a_reader_that_stays() {
    let (writer, _child) = pipe_with_a_reader();
    wait_for_no_reader(&writer, Duration::from_millis(200));
}
