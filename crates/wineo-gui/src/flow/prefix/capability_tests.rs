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
        write_script(bin.join(program), "#!/bin/sh\nexit 0\n");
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

#[test]
fn a_crossover_runner_is_labeled_as_one() {
    let test = "flow::prefix::capability_tests::a_crossover_runner_is_labeled_as_one";
    let root = tempfile::tempdir().unwrap();
    if !crate::test_child::is(test) {
        let app = root.path().join("CrossOver.app");
        crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
        crate::test_child::run(test, "macos", &app);
        return;
    }
    let home = root.path().to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap();
    let labels: Vec<_> = runner_choices(&paths, Capabilities::current())
        .unwrap()
        .choices
        .iter()
        .map(RunnerChoice::label)
        .collect();
    assert_eq!(
        labels,
        [
            "crossover -> crossover (CrossOver)",
            "crossover-preview -> crossover-preview (CrossOver)"
        ]
    );
}

#[test]
fn a_folder_without_an_arch_offers_win32_only_where_linux_runners_are() {
    let root = tempfile::tempdir().unwrap();
    let picks = |capabilities| {
        let home = root.path().to_owned();
        let paths = Paths::from_lookup(move |key| {
            (key == "HOME").then(|| OsString::from(home.as_os_str()))
        })
        .unwrap();
        Page::new_on(paths, capabilities).0.arch_picks()
    };
    assert_eq!(picks(Capabilities::MACOS), [Arch::Win64]);
    assert_eq!(picks(Capabilities::LINUX), [Arch::Win64, Arch::Win32]);
}
