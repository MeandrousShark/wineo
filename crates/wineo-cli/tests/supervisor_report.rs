//! What a supervisor sends back when it can't begin, before anything has
//! chosen a language.

use std::io::Write;
use std::process::Stdio;

use crate::common::Fixture;
use crate::common::pseudo::pseudo;

/// The details of a run can hold an Epic game's secrets, so a spec that
/// can't be read is never quoted, on either stream.
#[test]
fn a_spec_it_cant_read_is_reported_in_english_and_never_quoted() {
    let f = Fixture::new();
    let mut child = pseudo(&f)
        .arg("__supervise")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"stop_timeout = \"SECRET\"\n").unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    let report = String::from_utf8(output.stdout).unwrap();
    let message = report
        .strip_suffix('\n')
        .and_then(|line| line.strip_prefix("failed-message "))
        .unwrap_or_else(|| panic!("{report}"));
    let message: serde_json::Value = serde_json::from_str(message).unwrap();
    assert_eq!(message["english"], "invalid run spec");
    let shown = String::from_utf8(output.stderr).unwrap();
    assert_eq!(shown, "error: invalid run spec\n");
    assert!(!report.contains("SECRET"), "{report}");
}
