//! wineo's own folders under a test's root, spelled out rather than taken
//! from the code under test. On Linux the root holds the XDG folders the
//! fixture points wineo at (`ROOT/config` and the rest). macOS ignores
//! `XDG_*`, so there the root is HOME and the folders are Apple's under it.
//! Shared by every test target through `#[path]`, so there is one copy.

#![allow(dead_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// wineo's config folder: environments, templates, `config.toml`, and
/// `library.toml`.
#[cfg(target_os = "linux")]
pub fn config_dir(root: &Path) -> PathBuf {
    root.join("config/wineo")
}

#[cfg(target_os = "macos")]
pub fn config_dir(root: &Path) -> PathBuf {
    root.join("Library/Application Support/wineo/config")
}

/// wineo's data folder: prefixes, runners, art, trash, and the rest.
#[cfg(target_os = "linux")]
pub fn data_dir(root: &Path) -> PathBuf {
    root.join("data/wineo")
}

#[cfg(target_os = "macos")]
pub fn data_dir(root: &Path) -> PathBuf {
    root.join("Library/Application Support/wineo/data")
}

/// wineo's state folder: runs, locks, and logs.
#[cfg(target_os = "linux")]
pub fn state_dir(root: &Path) -> PathBuf {
    root.join("state/wineo")
}

#[cfg(target_os = "macos")]
pub fn state_dir(root: &Path) -> PathBuf {
    root.join("Library/Application Support/wineo/state")
}

/// wineo's cache folder.
#[cfg(target_os = "linux")]
pub fn cache_dir(root: &Path) -> PathBuf {
    root.join("cache/wineo")
}

#[cfg(target_os = "macos")]
pub fn cache_dir(root: &Path) -> PathBuf {
    root.join("Library/Caches/wineo")
}

/// wineo's default config folder under `home`, for a test that sets only
/// HOME. On macOS that's `config_dir`, since HOME is the root there anyway.
#[cfg(target_os = "linux")]
pub fn home_config_dir(home: &Path) -> PathBuf {
    home.join(".config/wineo")
}

#[cfg(target_os = "macos")]
pub fn home_config_dir(home: &Path) -> PathBuf {
    config_dir(home)
}

/// wineo's default data folder under `home`, like `home_config_dir`.
#[cfg(target_os = "linux")]
pub fn home_data_dir(home: &Path) -> PathBuf {
    home.join(".local/share/wineo")
}

#[cfg(target_os = "macos")]
pub fn home_data_dir(home: &Path) -> PathBuf {
    data_dir(home)
}

/// wineo's default state folder under `home`, like `home_config_dir`.
#[cfg(target_os = "linux")]
pub fn home_state_dir(home: &Path) -> PathBuf {
    home.join(".local/state/wineo")
}

#[cfg(target_os = "macos")]
pub fn home_state_dir(home: &Path) -> PathBuf {
    state_dir(home)
}

/// wineo's default cache folder under `home`, like `home_config_dir`.
#[cfg(target_os = "linux")]
pub fn home_cache_dir(home: &Path) -> PathBuf {
    home.join(".cache/wineo")
}

#[cfg(target_os = "macos")]
pub fn home_cache_dir(home: &Path) -> PathBuf {
    cache_dir(home)
}

/// The variables that put wineo's folders under `root`. The XDG ones are
/// set on macOS too, where wineo ignores them, so a wineo that read them
/// would miss the folders above.
pub fn vars(root: &Path) -> Vec<(&'static str, PathBuf)> {
    let mut vars = vec![
        ("XDG_CONFIG_HOME", root.join("config")),
        ("XDG_DATA_HOME", root.join("data")),
        ("XDG_STATE_HOME", root.join("state")),
        ("XDG_CACHE_HOME", root.join("cache")),
    ];
    vars.extend(macos_home(root));
    vars
}

/// HOME as `root` on macOS, where wineo's folders hang off it, for a command
/// that sets only some of the XDG variables itself. Nothing on Linux.
pub fn macos_home(root: &Path) -> Option<(&'static str, PathBuf)> {
    cfg!(target_os = "macos").then(|| ("HOME", root.to_owned()))
}

/// `WINEO_TEST_CROSSOVER` naming a folder under `root` that isn't there, for
/// every `wineo` a test starts, so none can reach a real CrossOver in
/// `/Applications` whatever the machine or the harness exported. A test
/// that wants the fake CrossOver sets the variable again after this.
pub fn no_crossover(root: &Path) -> (&'static str, PathBuf) {
    ("WINEO_TEST_CROSSOVER", root.join("no-crossover"))
}

/// `WINEO_TEST_NO_KEYRING`, for every `wineo` a test starts, so none can
/// reach the Secret Service or the login keychain of whoever runs the tests.
pub fn no_keyring() -> (&'static str, &'static str) {
    ("WINEO_TEST_NO_KEYRING", "1")
}

/// Points `command`'s wineo folders under `root`, with `vars`.
pub fn isolate<'a>(command: &'a mut Command, root: &Path) -> &'a mut Command {
    command.envs(vars(root))
}

/// `vars` as a lookup for `Paths::from_lookup`, with `home` as HOME
/// wherever the folders don't need it.
pub fn lookup(root: &Path, home: &Path) -> impl Fn(&str) -> Option<OsString> + 'static {
    let mut vars = vars(root);
    if !vars.iter().any(|(key, _)| *key == "HOME") {
        vars.push(("HOME", home.to_owned()));
    }
    move |key| {
        vars.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.clone().into_os_string())
    }
}
