//! Opening a file, folder, or address with whatever the desktop uses for it.

use std::ffi::{OsStr, OsString};
use std::process::Command;

/// `xdg-open` on Linux, `open` on macOS.
fn program(macos: bool) -> &'static str {
    if macos { "open" } else { "xdg-open" }
}

fn command_with(program: &str, target: &OsStr) -> Command {
    let mut command = Command::new(program);
    // A file name starting with a dash would read as an option, and only one
    // of the two openers takes `--`.
    if target.as_encoded_bytes().starts_with(b"-") {
        let mut path = OsString::from("./");
        path.push(target);
        command.arg(path);
    } else {
        command.arg(target);
    }
    command
}

/// The command that opens `target`, left to the caller to run and wait on,
/// since each site handles its own errors and either waits or reaps it.
pub(crate) fn command(target: impl AsRef<OsStr>) -> Command {
    command_with(program(cfg!(target_os = "macos")), target.as_ref())
}

#[cfg(test)]
mod tests;
