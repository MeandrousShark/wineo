//! Epic Games through Legendary, run as an outside program. This module is
//! the only code that starts Legendary or reads what it prints. Legendary
//! exits 0 after many failures, so nothing here trusts its exit code alone:
//! a code that isn't 0 is always a failure, and every call is checked
//! afterwards from what it printed or left behind.

pub mod account;
pub mod art;
pub mod covers;
pub mod game;
pub mod install;
pub mod launch;
pub mod legendary;
pub mod own_copy;
pub mod owned;
mod run;
// Finds Legendary's leftover segments through /proc and /dev/shm.
#[cfg(target_os = "linux")]
mod shm;
pub mod update;

/// macOS keeps POSIX shared memory out of the filesystem, so there's nothing
/// to find or remove.
#[cfg(not(target_os = "linux"))]
mod shm {
    use std::collections::BTreeSet;
    use std::ffi::OsString;

    pub(crate) fn held_by_group(_group: u32) -> BTreeSet<OsString> {
        BTreeSet::new()
    }

    pub(crate) fn remove(_names: &BTreeSet<OsString>) {}
}

// The fake Legendary reads /proc and kills by pidfd, so it only runs on Linux.
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod fake;

/// A recorded Legendary output, for tests on every system.
#[cfg(test)]
pub(crate) fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/epic-fixtures/legendary-0.21.1")
        .join(name)
}

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::{FlockOperation, flock};

use crate::error::IoContext;
use crate::paths::Paths;
use crate::text::{Message, Text, count, text};

/// The oldest Legendary wineo runs: the version whose source and output
/// this module was written against.
pub const FLOOR: Version = Version::new(0, 21, 1);

/// Legendary's own floor for the Python its release file runs on.
pub const PYTHON_FLOOR: (u32, u32) = (3, 10);

#[derive(Debug)]
pub enum Error {
    Setting {
        shown: String,
        reason: Message,
    },
    SettingTooOld {
        shown: String,
        found: Version,
    },
    Python,
    Unsupported,
    Mismatch {
        version: String,
    },
    Gone {
        version: String,
    },
    Short {
        version: String,
        received: u64,
        size: u64,
    },
    Download {
        version: String,
        reason: Message,
    },
    /// Exited with a code that isn't 0, or couldn't be run at all.
    Failed {
        command: String,
        detail: Text,
    },
    TimedOut {
        command: String,
        seconds: u64,
    },
    /// Exited 0, but printed something wineo can't read.
    Output {
        command: String,
        problem: Text,
    },
    /// `detail` is Legendary's own words.
    LoginRejected {
        detail: Option<String>,
    },
    StillLoggedIn {
        account: String,
    },
    NotACode,
    LoggedOut,
    /// Logging out from a portable root, which would remove the host's
    /// login: only logging in and listing work there.
    HostOnly,
    Owned(Box<Error>),
    Core(crate::Error),
}

impl Error {
    /// What it says. One that only holds an error of core's, which
    /// `text::layers` reads whole, is its plain English here.
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::Setting { shown, reason } => {
                text!("core-epic-setting-unusable", path = shown, reason)
            }
            Self::SettingTooOld { shown, found } => text!(
                "core-epic-setting-too-old",
                path = shown,
                version = found.to_string(),
                floor = FLOOR.to_string()
            ),
            Self::Python => text!("core-epic-python"),
            Self::Unsupported => text!("core-epic-legendary-unsupported"),
            Self::Mismatch { version } => text!("core-epic-legendary-mismatch", version),
            Self::Gone { version } => text!("core-epic-legendary-gone", version),
            Self::Short {
                version,
                received,
                size,
            } => text!(
                "core-epic-legendary-short",
                version,
                received,
                count = count(*size),
                size
            ),
            Self::Download { version, reason } => {
                text!("core-epic-legendary-failed", version, reason)
            }
            Self::Failed { command, detail } => {
                text!("core-epic-command-failed", command, detail)
            }
            Self::TimedOut { command, seconds } => text!(
                "core-epic-command-timed-out",
                command,
                count = count(*seconds),
                seconds
            ),
            Self::Output { command, problem } => {
                text!("core-epic-command-output", command, problem)
            }
            Self::LoginRejected { detail: None } => text!("core-epic-login-rejected"),
            Self::LoginRejected {
                detail: Some(detail),
            } => text!("core-epic-login-rejected-why", detail),
            Self::StillLoggedIn { account } => text!("core-epic-logout-failed", account),
            Self::NotACode => text!("core-epic-login-not-a-code"),
            Self::LoggedOut => text!("core-epic-logged-out"),
            Self::HostOnly => text!("core-epic-host-only"),
            Self::Owned(error) => {
                text!(
                    "core-epic-owned-failed",
                    error = Message::top_error(&**error)
                )
            }
            Self::Core(error) => Text::plain(error.to_string()),
        }
    }

    /// Whether this is a canceled call rather than a failed one.
    pub fn is_canceled(&self) -> bool {
        matches!(self, Self::Core(crate::Error::Canceled(_)))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(error) => error.source(),
            _ => None,
        }
    }
}

impl From<crate::Error> for Error {
    fn from(error: crate::Error) -> Self {
        Self::Core(error)
    }
}

/// A Legendary or Python version, compared by its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// `X.Y` or `X.Y.Z`, with anything after the numbers, like `rc1` or
    /// `+local`, ignored.
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.trim().split('.').map(|part| {
            let digits = part.bytes().take_while(u8::is_ascii_digit).count();
            (digits > 0).then(|| part[..digits].parse().ok()).flatten()
        });
        let major = numbers.next()??;
        let minor = numbers.next()??;
        let patch = numbers.next().flatten().unwrap_or(0);
        Some(Self::new(major, minor, patch))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The environment Legendary's process is given, taken from wineo's own
/// once and never written back to it.
#[derive(Clone)]
pub struct Env(Vec<(OsString, OsString)>);

impl Env {
    /// wineo's own environment.
    pub fn current() -> Self {
        Self(std::env::vars_os().collect())
    }

    #[cfg(test)]
    pub(crate) fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        Self(
            pairs
                .iter()
                .map(|(key, value)| (OsString::from(key), OsString::from(value)))
                .collect(),
        )
    }

    fn get(&self, key: &str) -> Option<&OsStr> {
        self.0
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_os_str())
    }

    /// `name` on this environment's `PATH`, the way a shell would find it
    /// and by the path a shell would start it as. `python3` and a packaged
    /// `legendary` can be symlinks to a wrapper that reads its own name.
    fn find_program(&self, name: &str) -> Option<PathBuf> {
        crate::runner::find_in_path_as_found(self.get("PATH").unwrap_or_default(), name)
    }

    /// The variables for Legendary's process: Legendary's and Python's own
    /// cleared, since they change what Legendary does and prints, its state
    /// folder set, and its cache moved into wineo's Epic folder so the
    /// release file unpacks there. Locale, proxy, and certificate variables
    /// pass through.
    fn for_legendary(&self, paths: &Paths) -> Vec<(OsString, OsString)> {
        let cleared = |name: &OsStr| {
            let name = name.as_encoded_bytes();
            [
                b"LGDRY_".as_slice(),
                b"LEGENDARY_".as_slice(),
                b"PYTHON".as_slice(),
            ]
            .iter()
            .any(|prefix| name.starts_with(prefix))
                || name == b"XDG_CACHE_HOME"
        };
        let mut vars: Vec<_> = self
            .0
            .iter()
            .filter(|(name, _)| !cleared(name))
            .cloned()
            .collect();
        vars.push((
            "LEGENDARY_CONFIG_PATH".into(),
            state_dir(paths).into_os_string(),
        ));
        vars.push(("XDG_CACHE_HOME".into(), cache_dir(paths).into_os_string()));
        vars
    }
}

/// Only the variable names: values can hold anything.
impl fmt::Debug for Env {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(name, _)| name))
            .finish()
    }
}

/// Legendary's state folder: its login, its records, its `config.ini`.
pub fn state_dir(paths: &Paths) -> PathBuf {
    paths.epic_dir().join("legendary")
}

/// What Legendary's process gets as `XDG_CACHE_HOME`.
pub fn cache_dir(paths: &Paths) -> PathBuf {
    paths.epic_dir().join("cache")
}

/// Where wineo keeps its own copies of Legendary.
pub fn bin_dir(paths: &Paths) -> PathBuf {
    paths.epic_dir().join("bin")
}

/// What Legendary printed lacks `field`, or has it as something other than
/// `kind`: `list`, `object`, or `text`.
fn mistyped(field: &str, kind: &'static str) -> Text {
    text!("core-epic-output-field", field, kind)
}

/// Creates `dir` and any missing parents as `0700`. Folders that already
/// exist keep their mode.
fn private_dir(dir: &Path) -> crate::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .context(|| text!("core-files-create", path = dir))
}

/// Holds the host-wide Epic lock until dropped.
pub struct EpicLock {
    file: File,
}

impl EpicLock {
    /// Waits for whoever holds it now.
    pub fn acquire(paths: &Paths) -> crate::Result<Self> {
        let path = paths.epic_lock();
        let dir = path.parent().expect("the lock has a parent");
        fs::create_dir_all(dir).context(|| text!("core-files-create", path = dir))?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .context(|| text!("core-files-open", path))?;
        flock(&file, FlockOperation::LockExclusive)
            .map_err(std::io::Error::from)
            .context(|| text!("core-files-lock", path))?;
        Ok(Self { file })
    }
}

impl Drop for EpicLock {
    fn drop(&mut self) {
        // A forked child must not extend this holder's lifetime.
        let _ = flock(&self.file, FlockOperation::Unlock);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
