//! A secret prompt whose output has gone away still puts the terminal back.

mod common;

use std::fs::OpenOptions;
use std::process::Stdio;

use common::{Fixture, KillOnDrop, closed_pipe, wait_for};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, tcgetattr};

#[test]
fn a_closed_stdout_leaves_echo_as_it_was() {
    let f = Fixture::new();
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap();
    let slave = OpenOptions::new()
        .read(true)
        .write(true)
        .open(name.to_str().unwrap())
        .unwrap();
    assert!(
        tcgetattr(&slave)
            .unwrap()
            .local_modes
            .contains(LocalModes::ECHO)
    );

    // Standard output is a pipe nobody reads, so the prompt can't be shown.
    let mut child = KillOnDrop::new(
        f.wineo()
            .args(["art", "key"])
            .stdin(slave.try_clone().unwrap())
            .stdout(closed_pipe())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    // A prompt that got through would wait for an answer nobody types.
    let mut status = None;
    wait_for("wineo to give up on its prompt", || {
        status = child.try_wait().unwrap();
        status.is_some()
    });

    // The usual exit for a closed pipe, after the terminal was put back.
    assert_eq!(status.unwrap().code(), Some(141));
    assert!(
        tcgetattr(&slave)
            .unwrap()
            .local_modes
            .contains(LocalModes::ECHO),
        "echo was left off"
    );
}
