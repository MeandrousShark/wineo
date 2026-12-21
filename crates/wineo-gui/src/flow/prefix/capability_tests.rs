use std::ffi::OsString;
use std::fs;

use super::*;
use crate::test_script::write_script;

#[test]
fn the_macos_list_offers_no_wine_runner_for_an_existing_prefix() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap();
    let bin = paths.default_runner_root().join("fake-wine").join("bin");
    fs::create_dir_all(&bin).unwrap();
    for program in ["wine", "wineserver"] {
        write_script(&bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    let names = |capabilities| {
        runner_choices(&paths, capabilities)
            .unwrap()
            .choices
            .into_iter()
            .map(|choice| choice.selection)
            .collect::<Vec<_>>()
    };
    assert!(names(Capabilities::MACOS).is_empty());
    assert!(names(Capabilities::LINUX).contains(&"fake-wine".to_owned()));
}
