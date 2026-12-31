//! The CLI's integration tests, one binary for all of them. Each file beside
//! this one is a module, and needs its line below.

mod common;

mod alias_review;
mod art;
mod bottles;
mod build;
mod cli;
mod clone;
mod config_contract;
mod core_messages;
mod crossover;
mod crossover_runs;
mod declarative_winetricks;
mod desktop_wine;
mod details;
mod downloads;
mod dynamic_completion;
mod emulator_settings;
mod english_text;
mod epic_games;
mod epic_install;
mod epic_launch;
mod epic_update;
mod exit_codes;
mod external_runners;
mod gog_account;
mod gog_extras;
mod gog_folders;
mod gog_galaxy;
mod gog_install;
mod gog_launch;
mod gog_list_folders;
mod gog_migrate;
mod gog_update;
mod gog_update_apply;
mod guided;
mod import_dry_run;
mod import_epic;
mod import_roms;
mod import_steam;
mod imports;
mod language;
mod launch_hooks;
mod leftover;
mod library_lifecycle;
mod lifecycle;
mod list;
mod macos_refusals;
mod native;
mod nested_prefixes;
mod new_dry_run;
mod new_flags;
mod notes_edit;
mod portable;
mod portable_copy;
mod portable_links;
mod progress_notes;
mod proxied;
mod pseudo;
mod pty_harness;
mod remove_builds;
mod renames;
mod runners_switch;
mod runners_update;
mod secret_prompt;
mod snapshot;
mod started_hook;
mod stats;
mod steam_install;
mod steam_install_state;
mod steam_launch;
mod steam_owned;
mod supervisor_report;
mod tag;
mod trash;
mod upgrade;
mod validate;
mod winetricks_core;

/// A file without its `mod` line is never compiled, and nothing else says so.
/// This asks the binary what it holds, so a line in a comment or behind a
/// `cfg` doesn't count. macOS leaves some files out on purpose.
#[cfg(target_os = "linux")]
#[test]
fn every_file_has_a_test_in_this_binary() {
    use std::path::Path;

    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--list")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let listed = String::from_utf8(output.stdout).unwrap();

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut modules = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let file = path.strip_prefix(&root).unwrap();
            if file == Path::new("main.rs") || file == Path::new("common") {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                assert!(
                    !file.ends_with("mod.rs") && !file.ends_with("main.rs"),
                    "tests/{} belongs beside its folder, as `foo.rs` for `foo/`",
                    file.display()
                );
                let module = file.with_extension("");
                modules.push(module.to_str().unwrap().replace('/', "::"));
            }
        }
    }

    // Each test counts for the deepest file its name fits, so the ones in
    // `foo/bar.rs` don't stand in for `foo.rs`.
    let owners: Vec<&String> = listed
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .filter_map(|test| {
            modules
                .iter()
                .filter(|module| {
                    test.strip_prefix(module.as_str())
                        .is_some_and(|rest| rest.starts_with("::"))
                })
                .max_by_key(|module| module.len())
        })
        .collect();
    let missing: Vec<&String> = modules
        .iter()
        .filter(|module| !owners.contains(module))
        .collect();
    assert!(
        missing.is_empty(),
        "no test in this binary comes from {missing:?}; is a `mod` line missing?"
    );
}
