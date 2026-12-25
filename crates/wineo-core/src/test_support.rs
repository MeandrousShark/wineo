//! Helpers the crates' tests share.

use std::fs;
use std::io;

use crate::environment::EnvironmentIdentity;
use crate::key_store::{Keyring, KeyringError};
use crate::paths::Paths;
use crate::text::Text;

/// Replaces `name` the way `rm` and then making it again would, as far as
/// its identity goes: a new config file with the same text, and a new
/// library entry with a new id from the same calls `rm` and creation make.
/// No identity held for the old one is current, whichever kind it is.
///
/// It takes no wineo lock, so a test can replace an environment at a hook
/// where the code under test holds one that `rm` would wait for. Art and
/// other state stay where they are.
///
/// An environment that had an id must end with a different one, or this
/// fails: otherwise a test holding the old id would be refused only for
/// the config swap, and would no longer be testing the id at all. One with
/// no id, or a library that can't be read, is replaced as `rm` and creation
/// would, warnings and all.
pub fn replace_environment(paths: &Paths, name: &str) -> io::Result<()> {
    let before = crate::library::read_id(paths, name).ok().flatten();
    let config = paths.environment_config(name);
    // Staged beside it, so the new file can't reuse the old one's inode.
    let staged = config.with_extension("replacing");
    fs::copy(&config, &staged)?;
    let _ = crate::library::remove(paths, name);
    fs::rename(&staged, &config)?;
    let _ = crate::library::fresh(paths, name);
    if let Some(before) = before {
        let after = crate::library::read_id(paths, name).ok().flatten();
        if after.is_none_or(|after| after == before) {
            return Err(io::Error::other(format!(
                "replacing {name} left its library entry without a new id ({after:?})"
            )));
        }
    }
    Ok(())
}

/// The identity `name` has now, for a test that only needs art written to
/// it. Never writes `library.toml`.
pub fn identity(paths: &Paths, name: &str) -> EnvironmentIdentity {
    EnvironmentIdentity::peek(paths, name).expect("the environment exists")
}

/// Runs `hook` once, on this thread, when the code under test reaches
/// `at`. Only the points in `library.rs`'s id mint are reachable outside
/// this crate's own tests.
pub fn on_hook(at: &'static str, hook: impl FnOnce() + 'static) {
    crate::art::on_test_hook(at, hook);
}

/// Runs `hook` once, the first time this thread finds the lock that
/// `Locks::config` takes for `file` held by someone else. It keeps trying for
/// the lock after that. Waiting on any other lock doesn't run it.
pub fn on_lock_wait(paths: &Paths, file: &std::path::Path, hook: impl FnOnce() + 'static) {
    let locks = crate::operation::Locks::new(paths);
    crate::operation::lock_wait_hooks::on_config_wait(&locks, file, hook);
}

/// Where this build looks for the CrossOver apps, so a test can show it
/// never reaches the real `/Applications`.
pub fn crossover_search_roots() -> Vec<std::path::PathBuf> {
    crate::crossover::search_roots(Some(std::path::Path::new("/Users/someone")))
}

/// Whether this build stays off the system keyring even when nothing set
/// `WINEO_TEST_NO_KEYRING`, as every test build must.
pub fn stays_off_the_keyring() -> bool {
    crate::key_store::choice_without_the_switch() != crate::key_store::Choice::System
}

/// Set for a `wineo` a test runs, it makes any use of the system keyring fail
/// unless `WINEO_TEST_NO_KEYRING` is set too. Only test builds know it.
pub const KEYRING_TRIPWIRE: &str = "WINEO_TEST_KEYRING_TRIPWIRE";

pub(crate) struct TrippedKeyring;

fn tripped<T>() -> Result<T, KeyringError> {
    Err(KeyringError::Failed(Text::plain(
        "a shipped wineo would have used the real one here",
    )))
}

impl Keyring for TrippedKeyring {
    fn get(&self) -> Result<Option<String>, KeyringError> {
        tripped()
    }

    fn set(&self, _key: &str) -> Result<(), KeyringError> {
        tripped()
    }

    fn delete(&self) -> Result<bool, KeyringError> {
        tripped()
    }
}
