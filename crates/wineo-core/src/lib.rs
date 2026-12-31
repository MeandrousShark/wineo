pub mod art;
pub mod art_fetch;
pub mod art_icon;
pub mod build_lock;
pub mod build_removal;
pub mod build_update;
pub mod cancel;
pub mod capabilities;
pub mod clone;
pub mod components;
pub mod config;
pub mod create;
pub mod crossover;
pub mod deprecated;
pub mod desktop;
pub mod details;
pub mod download;
pub mod edit;
pub mod emulator;
#[cfg(test)]
mod english_text;
pub mod environment;
pub mod epic;
pub mod error;
pub mod external_runners;
mod files;
pub mod gamescope;
pub mod gog;
pub mod heroic;
pub(crate) mod heroic_args;
pub mod heroic_import;
pub mod hooks;
pub mod import;
pub mod install;
pub mod installer;
pub mod key_store;
#[cfg(any(target_os = "macos", test))]
mod keychain;
pub mod launch;
pub mod leftover;
pub mod library;
pub(crate) mod library_lifecycle;
pub mod log;
pub mod name;
pub mod operation;
mod os;
pub mod paths;
pub mod portable;
pub mod prefix;
pub mod process;
pub mod programs;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod read_log;
pub mod refresh;
pub mod report;
pub mod rom_import;
pub mod runner;
pub mod runner_alias;
pub mod runners;
pub mod runtime;
pub mod search;
#[cfg(target_os = "linux")]
pub mod secret_service;
pub mod settings;
#[cfg(test)]
mod shared_words_tests;
pub mod shortcut;
pub mod snapshot;
pub mod source;
mod stage;
pub mod stats;
pub mod steam;
pub mod steam_import;
pub mod steam_install;
pub mod steamgriddb;
pub mod supervisor;
pub mod target_path;
pub mod targets;
pub mod templates;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support;
pub mod text;
pub mod themes;
// Shared with the other crates and the integration tests, which include the
// same file.
#[cfg(test)]
#[path = "../tests/common/wineo_dirs.rs"]
pub(crate) mod test_dirs;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../tests/common/runners.rs"]
pub(crate) mod test_runners;
#[cfg(test)]
#[path = "../tests/common/test_script.rs"]
pub(crate) mod test_script;
#[cfg(test)]
pub(crate) mod test_snapshot;
pub mod time;
pub mod trash;
pub mod units;
pub mod validate;
pub mod version;
pub mod view;
pub mod winetricks;
pub mod winpath;

pub use error::{Error, Result};

#[cfg(test)]
mod source_tests {
    use std::fs;
    use std::path::Path;

    #[test]
    fn core_output_is_confined_to_supervisor() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let print = ["print", "ln!("].concat();
        let eprint = ["eprint", "ln!("].concat();
        for entry in fs::read_dir(source).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "rs")
                || path.file_name().is_some_and(|name| name == "supervisor.rs")
            {
                continue;
            }
            let contents = fs::read_to_string(&path).unwrap();
            assert!(
                !contents.contains(&print),
                "{} prints to stdout",
                path.display()
            );
            assert!(
                !contents.contains(&eprint),
                "{} prints to stderr",
                path.display()
            );
        }
    }
}
