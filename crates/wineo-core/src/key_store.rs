//! Where an API key is kept and how it is found: an environment variable,
//! then the keyring, then a private file. Each service describes itself with
//! a `KeySpec` and shares the rest.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::{fmt, fmt::Formatter};

use crate::error::{Error, IoContext, Result};
use crate::files::{self, write_unique_private};
use crate::paths::Paths;
use crate::text::Text;

/// Where one service's key lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySpec {
    /// Overrides every saved key, for scripts and CI. None for secrets that
    /// change as they are used, which a variable can't keep up with.
    pub env_var: Option<&'static str>,
    /// The `account` attribute of the keyring item.
    pub account: &'static str,
    /// The plain text fallback, under the host data dir.
    pub file_name: &'static str,
    /// The keyring item's human readable label.
    pub label: &'static str,
}

/// Why the keyring could not do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyringError {
    /// There is no keyring service to ask, so the key file stands in.
    Unavailable,
    /// The keyring is there but failed, which is reported rather than
    /// quietly falling back to plain text.
    Failed(Text),
}

/// Where the key is kept when a keyring service is running. Behind a trait so
/// tests never touch a real keyring.
pub trait Keyring {
    fn get(&self) -> Result<Option<String>, KeyringError>;

    /// Whether a key is saved. A keyring that can tell without reading the
    /// key should, since reading it may ask the user first.
    fn exists(&self) -> Result<bool, KeyringError> {
        Ok(self.get()?.and_then(clean).is_some())
    }

    fn set(&self, key: &str) -> Result<(), KeyringError>;
    /// Returns whether there was a key to delete.
    fn delete(&self) -> Result<bool, KeyringError>;

    /// The private-branch passwords GOG's login keeps beside it, one item
    /// per account, game, and branch. `user` is the GOG account that saved
    /// it, and only that account's are ever read. Only the GOG login's
    /// keyring has them; the others answer `Unavailable`, which sends them
    /// to the key file.
    fn get_branch(
        &self,
        _user: &str,
        _game: u64,
        _branch: &str,
    ) -> Result<Option<String>, KeyringError> {
        Err(KeyringError::Unavailable)
    }

    fn set_branch(
        &self,
        _user: &str,
        _game: u64,
        _branch: &str,
        _password: &str,
    ) -> Result<(), KeyringError> {
        Err(KeyringError::Unavailable)
    }

    /// Returns whether there was a password to delete.
    fn delete_branch(&self, _user: &str, _game: u64, _branch: &str) -> Result<bool, KeyringError> {
        Err(KeyringError::Unavailable)
    }

    /// Every branch of `game` that `user` has a password for, with it.
    fn list_branches(
        &self,
        _user: &str,
        _game: u64,
    ) -> Result<Vec<(String, String)>, KeyringError> {
        Err(KeyringError::Unavailable)
    }

    /// Deletes every branch password of every account and game. Returns
    /// whether there were any.
    fn delete_all_branches(&self) -> Result<bool, KeyringError> {
        Err(KeyringError::Unavailable)
    }

    /// Deletes every branch password `user` doesn't own, including any with
    /// no owner. Returns whether there were any.
    fn delete_branches_not_of(&self, _user: &str) -> Result<bool, KeyringError> {
        Err(KeyringError::Unavailable)
    }
}

/// A keyring that is never available, so the key file is always used.
pub struct NoKeyring;

impl Keyring for NoKeyring {
    fn get(&self) -> Result<Option<String>, KeyringError> {
        Err(KeyringError::Unavailable)
    }

    fn set(&self, _key: &str) -> Result<(), KeyringError> {
        Err(KeyringError::Unavailable)
    }

    fn delete(&self) -> Result<bool, KeyringError> {
        Err(KeyringError::Unavailable)
    }
}

/// Set to anything, it keeps wineo off the system keyring, so the key file is
/// used. The CLI's test fixture sets it for every `wineo` it runs.
pub const TEST_SWITCH: &str = "WINEO_TEST_NO_KEYRING";

/// Whether this build is a test's: core's unit tests by `cfg(test)`, and every
/// other test target, in-process or a `wineo` it runs, by `test-support`,
/// which only dev-dependencies turn on.
const TEST_BUILD: bool = cfg!(any(test, feature = "test-support"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// `TEST_SWITCH` is set.
    SwitchedOff,
    /// A test build without the switch, which stays off the real keyring too:
    /// tests that run in-process can't safely set a variable.
    TestBuild,
    System,
}

fn choose(switch: Option<OsString>, test_build: bool) -> Choice {
    if switch.is_some() {
        Choice::SwitchedOff
    } else if test_build {
        Choice::TestBuild
    } else {
        Choice::System
    }
}

/// What this build picks when `TEST_SWITCH` isn't set.
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn choice_without_the_switch() -> Choice {
    choose(None, TEST_BUILD)
}

/// What a test build gets without the switch. With `KEYRING_TRIPWIRE` set it
/// fails on use, so a test can tell the switch was missing.
fn test_build_keyring() -> Box<dyn Keyring + Send + Sync> {
    #[cfg(any(test, feature = "test-support"))]
    if std::env::var_os(crate::test_support::KEYRING_TRIPWIRE).is_some() {
        return Box::new(crate::test_support::TrippedKeyring);
    }
    Box::new(NoKeyring)
}

/// The system keyring for one key: the Secret Service on Linux, Keychain on
/// macOS.
pub struct SystemKeyring(Box<dyn Keyring + Send + Sync>);

impl SystemKeyring {
    /// The item holding the SteamGridDB key.
    pub fn steamgriddb() -> Self {
        Self::for_spec(&crate::steamgriddb::KEY_SPEC)
    }

    /// The item holding the GOG login.
    pub fn gog() -> Self {
        Self::for_spec(&crate::gog::account::KEY_SPEC)
    }

    /// The item holding the Steam key.
    pub fn steam() -> Self {
        Self::for_spec(&crate::steam::key::KEY_SPEC)
    }

    /// The item holding the key a spec describes.
    pub fn for_spec(spec: &KeySpec) -> Self {
        Self(match choose(std::env::var_os(TEST_SWITCH), TEST_BUILD) {
            Choice::SwitchedOff => Box::new(NoKeyring),
            Choice::TestBuild => test_build_keyring(),
            Choice::System => platform_keyring(spec),
        })
    }
}

#[cfg(target_os = "linux")]
fn platform_keyring(spec: &KeySpec) -> Box<dyn Keyring + Send + Sync> {
    Box::new(crate::secret_service::SecretServiceKeyring::for_spec(spec))
}

#[cfg(target_os = "macos")]
fn platform_keyring(spec: &KeySpec) -> Box<dyn Keyring + Send + Sync> {
    Box::new(crate::keychain::KeychainKeyring::for_spec(spec))
}

impl Keyring for SystemKeyring {
    fn get(&self) -> Result<Option<String>, KeyringError> {
        self.0.get()
    }

    fn exists(&self) -> Result<bool, KeyringError> {
        self.0.exists()
    }

    fn set(&self, key: &str) -> Result<(), KeyringError> {
        self.0.set(key)
    }

    fn delete(&self) -> Result<bool, KeyringError> {
        self.0.delete()
    }

    fn get_branch(
        &self,
        user: &str,
        game: u64,
        branch: &str,
    ) -> Result<Option<String>, KeyringError> {
        self.0.get_branch(user, game, branch)
    }

    fn set_branch(
        &self,
        user: &str,
        game: u64,
        branch: &str,
        password: &str,
    ) -> Result<(), KeyringError> {
        self.0.set_branch(user, game, branch, password)
    }

    fn delete_branch(&self, user: &str, game: u64, branch: &str) -> Result<bool, KeyringError> {
        self.0.delete_branch(user, game, branch)
    }

    fn list_branches(&self, user: &str, game: u64) -> Result<Vec<(String, String)>, KeyringError> {
        self.0.list_branches(user, game)
    }

    fn delete_all_branches(&self) -> Result<bool, KeyringError> {
        self.0.delete_all_branches()
    }

    fn delete_branches_not_of(&self, user: &str) -> Result<bool, KeyringError> {
        self.0.delete_branches_not_of(user)
    }
}

/// Where a found key came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Variable,
    Keyring,
    File,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    pub value: String,
    pub source: KeySource,
}

impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Key")
            .field("value", &"<redacted>")
            .field("source", &self.source)
            .finish()
    }
}

/// The plain text key file, always on this machine, never in a portable folder.
pub fn key_file(spec: &KeySpec, paths: &Paths) -> PathBuf {
    paths.host_data().join(spec.file_name)
}

/// Looks for the key in the spec's variable, if it has one, then the keyring,
/// then the key file. An empty value counts as unset.
pub fn find_key(
    spec: &KeySpec,
    paths: &Paths,
    lookup: impl Fn(&str) -> Option<OsString>,
    keyring: &dyn Keyring,
) -> Result<Option<Key>> {
    if let Some(value) = variable_key(spec, lookup) {
        return Ok(Some(Key {
            value,
            source: KeySource::Variable,
        }));
    }
    match keyring.get() {
        Ok(Some(value)) => {
            if let Some(value) = clean(value) {
                return Ok(Some(Key {
                    value,
                    source: KeySource::Keyring,
                }));
            }
        }
        Ok(None) | Err(KeyringError::Unavailable) => {}
        Err(KeyringError::Failed(reason)) => return Err(Error::Keyring(reason)),
    }
    Ok(saved_file_key(spec, paths)?.map(|value| Key {
        value,
        source: KeySource::File,
    }))
}

/// Where `find_key` would find the key, without reading it from the keyring.
pub fn find_source(
    spec: &KeySpec,
    paths: &Paths,
    lookup: impl Fn(&str) -> Option<OsString>,
    keyring: &dyn Keyring,
) -> Result<Option<KeySource>> {
    if overridden(spec, lookup) {
        return Ok(Some(KeySource::Variable));
    }
    match keyring.exists() {
        Ok(true) => return Ok(Some(KeySource::Keyring)),
        Ok(false) | Err(KeyringError::Unavailable) => {}
        Err(KeyringError::Failed(reason)) => return Err(Error::Keyring(reason)),
    }
    Ok(saved_file_key(spec, paths)?.map(|_| KeySource::File))
}

/// Whether the spec's variable holds a key, which any saved one gives way to.
pub fn overridden(spec: &KeySpec, lookup: impl Fn(&str) -> Option<OsString>) -> bool {
    variable_key(spec, lookup).is_some()
}

fn variable_key(spec: &KeySpec, lookup: impl Fn(&str) -> Option<OsString>) -> Option<String> {
    spec.env_var
        .and_then(lookup)
        .and_then(|value| value.into_string().ok())
        .and_then(clean)
}

fn saved_file_key(spec: &KeySpec, paths: &Paths) -> Result<Option<String>> {
    let path = key_file(spec, paths);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(clean(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).context(|| Text::plain(format!("failed to read {}", path.display()))),
    }
}

fn clean(value: String) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// Where `save_key` put the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Keyring,
    /// No keyring was available, so it is in this plain text file.
    File(PathBuf),
}

/// Saves the key to the keyring, or to the `0600` key file when there is no
/// keyring. A key file left from before is removed once the keyring has the
/// key, so no stale copy stays in plain text.
pub fn save_key(spec: &KeySpec, paths: &Paths, keyring: &dyn Keyring, key: &str) -> Result<Saved> {
    let path = key_file(spec, paths);
    match keyring.set(key) {
        Ok(()) => {
            remove_key_file(&path)?;
            Ok(Saved::Keyring)
        }
        Err(KeyringError::Unavailable) => {
            write_private(&path, key)?;
            Ok(Saved::File(path))
        }
        Err(KeyringError::Failed(reason)) => Err(Error::Keyring(reason)),
    }
}

/// What `remove_key` deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removed {
    pub keyring: bool,
    pub file: bool,
}

/// Deletes the key from the keyring and the key file.
pub fn remove_key(spec: &KeySpec, paths: &Paths, keyring: &dyn Keyring) -> Result<Removed> {
    let from_keyring = match keyring.delete() {
        Ok(deleted) => deleted,
        Err(KeyringError::Unavailable) => false,
        Err(KeyringError::Failed(reason)) => return Err(Error::Keyring(reason)),
    };
    Ok(Removed {
        keyring: from_keyring,
        file: remove_key_file(&key_file(spec, paths))?,
    })
}

fn remove_file(path: &Path) -> Result<bool> {
    files::remove_if_present(path)
        .context(|| Text::plain(format!("failed to remove {}", path.display())))
}

/// Deletes the key file and any temp file a crashed save left beside it,
/// since those hold the key too. Returns whether the key file itself existed.
/// A leftover that can't be deleted is an error, because the point is to get
/// the secret off disk. Only names that exactly match a temp name are touched.
pub(crate) fn remove_key_file(path: &Path) -> Result<bool> {
    let existed = remove_file(path)?;
    sweep_leftovers(path)?;
    Ok(existed)
}

/// Deletes the temp files a crashed save left beside the key file, and
/// nothing else. The key file itself stays. Only for a caller that holds
/// whatever keeps saves from running at the same time, since a save in
/// flight has a temp file of its own.
pub(crate) fn sweep_leftovers(path: &Path) -> Result<()> {
    let (Some(dir), Some(name)) = (
        path.parent(),
        path.file_name().and_then(|name| name.to_str()),
    ) else {
        return Ok(());
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(err).context(|| Text::plain(format!("failed to read {}", dir.display())));
        }
    };
    for entry in entries {
        let entry = entry.context(|| Text::plain(format!("failed to read {}", dir.display())))?;
        let is_leftover = entry
            .file_name()
            .to_str()
            .is_some_and(|candidate| is_temp_name(name, candidate));
        if is_leftover && !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            remove_file(&entry.path())?;
        }
    }
    Ok(())
}

/// `<name>.<pid>-<n>.tmp` from `write_unique_private`, or the fixed
/// `.<name>.tmp` older versions used.
fn is_temp_name(name: &str, candidate: &str) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if candidate
        .strip_prefix('.')
        .and_then(|rest| rest.strip_suffix(".tmp"))
        == Some(name)
    {
        return true;
    }
    candidate
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| rest.strip_suffix(".tmp"))
        .and_then(|ids| ids.split_once('-'))
        .is_some_and(|(pid, counter)| digits(pid) && digits(counter))
}

/// Writes through a temp file created `0600`, so the key is never readable by
/// anyone else, not even for a moment. Each save has its own temp file, so
/// concurrent saves can't publish or delete each other's.
pub(crate) fn write_private(path: &Path, key: &str) -> Result<()> {
    let dir = path.parent().expect("the key file has a parent");
    fs::create_dir_all(dir)
        .context(|| Text::plain(format!("failed to create {}", dir.display())))?;
    // Older versions wrote to this one fixed name and could leave it behind
    // after a crash. Unique temp names are never reused, so nothing else
    // would ever clear it.
    let name = path.file_name().expect("the key file has a name");
    let mut legacy = OsString::from(".");
    legacy.push(name);
    legacy.push(".tmp");
    remove_file(&dir.join(legacy))?;
    write_unique_private(path, format!("{key}\n").as_bytes())
        .context(|| Text::plain(format!("failed to write {}", path.display())))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn concurrent_saves_leave_one_complete_private_file_and_no_temp_files() {
        const THREADS: usize = 8;
        const ROUNDS: usize = 50;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("dir/key");
        let keys: Vec<String> = (0..THREADS)
            .map(|n| format!("key-{n}-").repeat(5_000))
            .collect();
        let barrier = std::sync::Barrier::new(THREADS);
        std::thread::scope(|scope| {
            for key in &keys {
                let (path, barrier) = (&path, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    for _ in 0..ROUNDS {
                        write_private(path, key).unwrap();
                    }
                });
            }
        });
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            keys.iter().any(|key| text == format!("{key}\n")),
            "the file is not any one save"
        );
        // A umask may narrow the mode further, but never open it to others.
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
        assert_eq!(mode & 0o600, 0o600, "{mode:o}");
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    #[test]
    fn a_save_clears_the_legacy_fixed_temp_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("key");
        fs::write(root.path().join(".key.tmp"), "stale").unwrap();
        write_private(&path, "secret").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "secret\n");
        assert!(!root.path().join(".key.tmp").exists());
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn removing_the_key_file_sweeps_crash_leftovers_and_the_legacy_temp() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("key");
        for name in ["key", "key.123-0.tmp", "key.4-56.tmp", ".key.tmp"] {
            fs::write(root.path().join(name), "secret").unwrap();
        }
        assert!(remove_key_file(&path).unwrap());
        assert!(names(root.path()).is_empty());
    }

    #[test]
    fn removing_the_key_file_keeps_names_that_are_not_temp_files() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("key");
        let kept = [
            "key.tmp",
            "key.1-2.tmp.bak",
            "key.1-2.TMP",
            "key.-2.tmp",
            "key.1-.tmp",
            "key.1-2-3.tmp",
            "key.a-2.tmp",
            "key.+1-2.tmp",
            "key2.1-2.tmp",
            "other.1-2.tmp",
            "..key.tmp",
            ".other.tmp",
            "x.key.1-2.tmp",
        ];
        for name in kept {
            fs::write(root.path().join(name), "x").unwrap();
        }
        fs::create_dir(root.path().join("key.9-9.tmp")).unwrap();
        // No key file, so nothing was removed.
        assert!(!remove_key_file(&path).unwrap());
        let mut expected: Vec<_> = kept.iter().map(|name| (*name).to_owned()).collect();
        expected.push("key.9-9.tmp".to_owned());
        expected.sort();
        assert_eq!(names(root.path()), expected);
    }

    #[test]
    fn remove_key_sweeps_leftovers_beside_the_key_file() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths = Paths::select(
            move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
            None,
        )
        .unwrap();
        let spec = KeySpec {
            env_var: Some("WINEO_TEST_NO_SUCH_VAR"),
            account: "test",
            file_name: "test-key",
            label: "Test",
        };
        let path = key_file(&spec, &paths);
        write_private(&path, "secret").unwrap();
        let dir = path.parent().unwrap();
        fs::write(dir.join("test-key.77-1.tmp"), "secret").unwrap();
        let removed = remove_key(&spec, &paths, &NoKeyring).unwrap();
        assert!(removed.file);
        assert!(!names(dir).iter().any(|name| name.starts_with("test-key")));
    }

    fn test_paths(root: &Path) -> Paths {
        let home = root.to_owned();
        Paths::select(
            move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
            None,
        )
        .unwrap()
    }

    const SPEC: KeySpec = KeySpec {
        env_var: Some("WINEO_TEST_NO_SUCH_VAR"),
        account: "test",
        file_name: "test-key",
        label: "Test",
    };

    #[test]
    fn a_symlink_named_like_a_leftover_is_unlinked_and_its_target_kept() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("key");
        let target = root.path().join("elsewhere");
        fs::write(&target, "precious").unwrap();
        std::os::unix::fs::symlink(&target, root.path().join("key.5-6.tmp")).unwrap();
        assert!(!remove_key_file(&path).unwrap());
        assert_eq!(names(root.path()), ["elsewhere"]);
        assert_eq!(fs::read_to_string(&target).unwrap(), "precious");
    }

    #[test]
    fn leftovers_are_swept_when_the_key_file_is_already_gone() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        let path = key_file(&SPEC, &paths);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path.with_file_name("test-key.8-3.tmp"), "secret").unwrap();
        fs::write(path.with_file_name(".test-key.tmp"), "secret").unwrap();
        let removed = remove_key(&SPEC, &paths, &NoKeyring).unwrap();
        assert!(!removed.file);
        assert!(
            !names(path.parent().unwrap())
                .iter()
                .any(|n| n.contains("test-key"))
        );
    }

    struct AcceptingKeyring;

    impl Keyring for AcceptingKeyring {
        fn get(&self) -> Result<Option<String>, KeyringError> {
            Ok(None)
        }
        fn set(&self, _key: &str) -> Result<(), KeyringError> {
            Ok(())
        }
        fn delete(&self) -> Result<bool, KeyringError> {
            Ok(false)
        }
    }

    #[test]
    fn migrating_to_the_keyring_sweeps_the_key_file_and_its_leftovers() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        let path = key_file(&SPEC, &paths);
        write_private(&path, "old").unwrap();
        fs::write(path.with_file_name("test-key.8-3.tmp"), "old").unwrap();
        fs::write(path.with_file_name(".test-key.tmp"), "old").unwrap();
        let saved = save_key(&SPEC, &paths, &AcceptingKeyring, "new").unwrap();
        assert_eq!(saved, Saved::Keyring);
        assert!(
            !names(path.parent().unwrap())
                .iter()
                .any(|n| n.contains("test-key"))
        );
    }

    #[test]
    fn a_leftover_that_cannot_be_deleted_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("keys");
        fs::create_dir(&dir).unwrap();
        let leftover = dir.join("key.5-6.tmp");
        fs::write(&leftover, "secret").unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
        // Root ignores directory permissions, so there is nothing to test.
        let can_delete_anyway = fs::write(dir.join("probe"), "").is_ok();
        let result = remove_key_file(&dir.join("key"));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        if can_delete_anyway {
            return;
        }
        let error = result.unwrap_err().to_string();
        assert!(
            error.starts_with(&format!("failed to remove {}", leftover.display())),
            "{error}"
        );
        assert!(leftover.exists());
    }

    /// Says whether it has a key, and fails the test if asked for it.
    struct Unread(Result<bool, KeyringError>);

    impl Keyring for Unread {
        fn get(&self) -> Result<Option<String>, KeyringError> {
            panic!("the key's value was read");
        }

        fn exists(&self) -> Result<bool, KeyringError> {
            self.0.clone()
        }

        fn set(&self, _key: &str) -> Result<(), KeyringError> {
            unreachable!()
        }

        fn delete(&self) -> Result<bool, KeyringError> {
            unreachable!()
        }
    }

    #[test]
    fn finding_the_source_never_reads_the_key_from_the_keyring() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        let source = |variable: Option<&'static str>, keyring: Unread| {
            find_source(&SPEC, &paths, |_| variable.map(OsString::from), &keyring)
        };
        let locked = || Unread(Err(KeyringError::Failed(Text::plain("locked"))));

        assert_eq!(source(None, Unread(Ok(false))).unwrap(), None);
        write_private(&key_file(&SPEC, &paths), "in-file").unwrap();
        for keyring in [Unread(Ok(false)), Unread(Err(KeyringError::Unavailable))] {
            assert_eq!(source(None, keyring).unwrap(), Some(KeySource::File));
        }
        assert_eq!(
            source(Some(" "), Unread(Ok(true))).unwrap(),
            Some(KeySource::Keyring)
        );
        let err = source(None, locked()).unwrap_err();
        assert!(matches!(&err, Error::Keyring(reason) if reason.to_string() == "locked"));
        // The variable wins without the keyring being asked anything.
        assert_eq!(
            source(Some("k"), locked()).unwrap(),
            Some(KeySource::Variable)
        );
    }

    /// A keyring with only `get`, as the Secret Service one is.
    struct Reads(Result<Option<String>, KeyringError>);

    impl Keyring for Reads {
        fn get(&self) -> Result<Option<String>, KeyringError> {
            self.0.clone()
        }

        fn set(&self, _key: &str) -> Result<(), KeyringError> {
            unreachable!()
        }

        fn delete(&self) -> Result<bool, KeyringError> {
            unreachable!()
        }
    }

    #[test]
    fn a_keyring_that_can_only_read_gives_the_source_the_read_does() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        write_private(&key_file(&SPEC, &paths), "in-file").unwrap();
        for read in [
            Ok(Some("saved".to_owned())),
            Ok(Some(" \n".to_owned())),
            Ok(None),
            Err(KeyringError::Unavailable),
            Err(KeyringError::Failed(Text::plain("locked"))),
        ] {
            let keyring = Reads(read.clone());
            let found = find_key(&SPEC, &paths, |_| None, &keyring);
            let source = find_source(&SPEC, &paths, |_| None, &keyring);
            assert_eq!(
                source.map_err(|err| err.to_string()),
                found
                    .map(|key| key.map(|key| key.source))
                    .map_err(|err| err.to_string()),
                "{read:?}"
            );
        }
    }

    /// Answers each call with something only that call gives.
    struct Marked;

    impl Keyring for Marked {
        fn get(&self) -> Result<Option<String>, KeyringError> {
            Ok(Some("get".to_owned()))
        }

        fn exists(&self) -> Result<bool, KeyringError> {
            Err(KeyringError::Failed(Text::plain("exists")))
        }

        fn set(&self, key: &str) -> Result<(), KeyringError> {
            Err(KeyringError::Failed(Text::plain(format!("set {key}"))))
        }

        fn delete(&self) -> Result<bool, KeyringError> {
            Err(KeyringError::Failed(Text::plain("delete")))
        }

        fn get_branch(
            &self,
            user: &str,
            game: u64,
            branch: &str,
        ) -> Result<Option<String>, KeyringError> {
            Ok(Some(format!("get_branch {user} {game} {branch}")))
        }

        fn set_branch(
            &self,
            user: &str,
            game: u64,
            branch: &str,
            password: &str,
        ) -> Result<(), KeyringError> {
            Err(KeyringError::Failed(Text::plain(format!(
                "set_branch {user} {game} {branch} {password}"
            ))))
        }

        fn delete_branch(&self, user: &str, game: u64, branch: &str) -> Result<bool, KeyringError> {
            Err(KeyringError::Failed(Text::plain(format!(
                "delete_branch {user} {game} {branch}"
            ))))
        }

        fn list_branches(
            &self,
            user: &str,
            game: u64,
        ) -> Result<Vec<(String, String)>, KeyringError> {
            Ok(vec![(user.to_owned(), game.to_string())])
        }

        fn delete_all_branches(&self) -> Result<bool, KeyringError> {
            Err(KeyringError::Failed(Text::plain("delete_all_branches")))
        }

        fn delete_branches_not_of(&self, user: &str) -> Result<bool, KeyringError> {
            Err(KeyringError::Failed(Text::plain(format!(
                "delete_branches_not_of {user}"
            ))))
        }
    }

    // GOG's branch passwords go through the trait's defaults otherwise,
    // which answer `Unavailable` and send them to plain text.
    #[test]
    fn the_system_keyring_passes_every_call_through() {
        let keyring = SystemKeyring(Box::new(Marked));
        let failed = |text: &str| KeyringError::Failed(Text::plain(text));
        assert_eq!(keyring.get(), Ok(Some("get".to_owned())));
        assert_eq!(keyring.exists(), Err(failed("exists")));
        assert_eq!(keyring.set("k"), Err(failed("set k")));
        assert_eq!(keyring.delete(), Err(failed("delete")));
        assert_eq!(
            keyring.get_branch("u", 7, "b"),
            Ok(Some("get_branch u 7 b".to_owned()))
        );
        assert_eq!(
            keyring.set_branch("u", 7, "b", "p"),
            Err(failed("set_branch u 7 b p"))
        );
        assert_eq!(
            keyring.delete_branch("u", 7, "b"),
            Err(failed("delete_branch u 7 b"))
        );
        assert_eq!(
            keyring.list_branches("u", 7),
            Ok(vec![("u".to_owned(), "7".to_owned())])
        );
        assert_eq!(
            keyring.delete_all_branches(),
            Err(failed("delete_all_branches"))
        );
        assert_eq!(
            keyring.delete_branches_not_of("u"),
            Err(failed("delete_branches_not_of u"))
        );
    }

    #[test]
    fn only_a_shipped_build_without_the_switch_picks_the_real_keyring() {
        let set = |value: &str| Some(OsString::from(value));
        assert_eq!(choose(None, false), Choice::System);
        assert_eq!(choose(None, true), Choice::TestBuild);
        for value in ["1", "0", ""] {
            assert_eq!(choose(set(value), false), Choice::SwitchedOff, "{value:?}");
            assert_eq!(choose(set(value), true), Choice::SwitchedOff, "{value:?}");
        }
        assert_eq!(choice_without_the_switch(), Choice::TestBuild);
    }

    // The app's in-process tests build theirs the same way.
    #[test]
    fn a_test_builds_system_keyring_leaves_the_key_file_in_charge() {
        let home = tempfile::tempdir().unwrap();
        let paths = test_paths(home.path());
        let spec = &crate::steamgriddb::KEY_SPEC;
        let keyring = SystemKeyring::steamgriddb();
        assert_eq!(keyring.get(), Err(KeyringError::Unavailable));
        let saved = save_key(spec, &paths, &keyring, "secret").unwrap();
        assert_eq!(saved, Saved::File(key_file(spec, &paths)));
        let found = find_key(spec, &paths, |_| None, &keyring).unwrap().unwrap();
        assert_eq!(found.source, KeySource::File);
        assert_eq!(found.value, "secret");
    }
}
