//! What a background start's failure reads as after its trip through the
//! pipe, pinned before plan 0084 (see `crate::english_text`).

use super::Report;
use crate::error::{self, Error};

#[test]
fn a_reported_failure_is_the_whole_chain_on_one_line() {
    let failed = Error::Io {
        context: "failed to run /w\nine".into(),
        source: std::io::Error::from_raw_os_error(2),
    };
    let line = Report::Failed(error::chain(&failed)).to_line();
    assert_eq!(
        line,
        "failed failed to run /w ine: No such file or directory (os error 2)\n"
    );
    let Some(Report::Failed(message)) = Report::parse(&line) else {
        panic!("a failure reads back as one");
    };
    assert_eq!(
        Error::StartFailed(message).to_string(),
        "failed to run /w ine: No such file or directory (os error 2)"
    );
}

/// Only the newline goes, so lines that were indented keep their spaces.
#[test]
fn a_reported_failure_keeps_other_spaces() {
    let line = Report::Failed("bad config:\n  |\n1 | x\n".into()).to_line();
    assert_eq!(line, "failed bad config:   | 1 | x \n");
}
