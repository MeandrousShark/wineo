use std::ffi::OsStr;

use super::*;

#[test]
fn each_platform_runs_its_own_opener() {
    assert_eq!(program(false), "xdg-open");
    assert_eq!(program(true), "open");
}

#[test]
fn the_target_is_the_only_argument() {
    let command = command_with("open", OsStr::new("https://example.test/login"));
    assert_eq!(command.get_program(), "open");
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["https://example.test/login"]
    );
}

#[test]
fn the_helper_picks_this_platforms_opener() {
    let command = command("/some/folder");
    assert_eq!(
        command.get_program(),
        if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        }
    );
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["/some/folder"]);
}

#[test]
fn a_file_name_starting_with_a_dash_isnt_an_option() {
    for program in ["open", "xdg-open"] {
        for (target, argument) in [
            ("-report.toml", "./-report.toml"),
            ("-f", "./-f"),
            ("report.toml", "report.toml"),
            ("/some/-folder", "/some/-folder"),
        ] {
            let command = command_with(program, OsStr::new(target));
            assert_eq!(command.get_args().collect::<Vec<_>>(), [argument]);
        }
    }
}
