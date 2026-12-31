//! GOG game folders: one state file per folder, holding who owns it, what was
//! last installed there, and a write-ahead journal while work is in flight.
//!
//! State files live in the host data dir, keyed by the SHA-256 of the
//! folder's canonical path. Each folder has two host-wide locks: the state
//! lock (`FolderLock`), held briefly, and every change to the state file is
//! made holding it exclusively; and the in-use lock (`InUseLock`), held
//! shared by a launch for its whole run and taken exclusively, without
//! waiting, by update and migration.
//!
//! Lock order: the adoption lock (migrations and fresh installs), an
//! environment's operation lock, then in-use locks in key order, then state
//! locks in key order, then config locks.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::Result;
use rustix::fs::{FlockOperation, flock};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::environment;
use crate::files;
use crate::name;
use crate::paths::Paths;
use crate::text::{Message, Say, Text, all_of, count, fail, text};
use crate::trash::{GogClaims, Unknown};

mod holders;
mod in_use;
mod protect;

pub use in_use::{InUseGuard, InUseLock, lock_for_migration, lock_for_update};
pub use protect::{folder_holding, game_folder, precheck, protect};

/// The state file format. A file with any other version is refused.
pub const VERSION: u32 = 1;

const LOCK_RETRY: Duration = Duration::from_millis(50);

/// Everything wineo knows about one GOG game folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderState {
    pub version: u32,
    /// The environment that owns the game. None after `rm`, or before a
    /// trash restore or launch claims it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Canonical, and what the file name is derived from.
    pub folder: PathBuf,
    /// The filesystem the folder was on at the last commit. None means
    /// unknown, which keeps `validate --fix` from ever removing the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<u64>,
    /// The folder's statfs filesystem ID at the last commit, which unlike
    /// `device` survives a reboot that renumbers a btrfs subvolume.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::files::fsid_bits"
    )]
    pub fsid: Option<u64>,
    /// Absent until a first install finishes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed: Option<Committed>,
    /// Present only while work is in flight. Any journal blocks launches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal: Option<Journal>,
}

/// The last finished install or update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Committed {
    pub gog_id: u64,
    pub platform: Platform,
    pub language: String,
    pub track: Track,
    /// The base game first, then each DLC in the order it was added. A file
    /// shipped by several products comes from the latest one.
    #[serde(default)]
    pub products: Vec<Product>,
    /// Native games only, and empty for a migrated game until its first
    /// update.
    #[serde(default)]
    pub files: Vec<WinningEntry>,
    /// How the game got here: `install` when wineo installed it. None means
    /// it was migrated, as every state from before this field was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
}

/// Who put a game in its folder, when it wasn't a migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Install,
}

/// What an operation will commit, enough to finish it without asking GOG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub gog_id: u64,
    pub platform: Platform,
    pub language: String,
    pub track: Track,
    /// In order, with each product's intended version and status.
    #[serde(default)]
    pub products: Vec<Product>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Linux,
    Windows,
}

/// How updates are compared: by offline installer version or Galaxy build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Installer,
    Galaxy,
}

impl Track {
    /// The word for it, as stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Installer => "installer",
            Self::Galaxy => "galaxy",
        }
    }
}

/// A base game or DLC in a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    pub id: u64,
    /// The installer version, on the installer track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The build id, on the Galaxy track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// GOG's code for the language this product was installed in, when it
    /// isn't the folder's, like a DLC that fell back to English. None means
    /// the folder's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// GOG's code for the language a Windows product's `goggame-<id>.info`
    /// reported after installing, only when it isn't the one asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_language: Option<String>,
    pub status: ProductStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProductStatus {
    Installed,
    Failed,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryType {
    File,
    Symlink,
    Directory,
}

/// A file a product shipped that won, recorded after split files are
/// assembled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WinningEntry {
    /// Relative to the folder.
    pub path: String,
    #[serde(rename = "type")]
    pub kind: EntryType,
    /// Files only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md5: Option<String>,
    /// Symlinks only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub mode: u32,
    pub product: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JournalKind {
    Install,
    Update,
    Reinstall,
    Repair,
}

/// Work in flight, written durably before the folder is touched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// Names the operation's temporary files, `.wineo-<operation>-<n>`.
    pub operation: String,
    pub kind: JournalKind,
    pub target: Target,
    #[serde(default)]
    pub packages: Vec<Package>,
    /// Every entry any attempt of this operation is about to write, kept
    /// across failed attempts.
    #[serde(default)]
    pub attempted: Vec<Attempted>,
}

impl Journal {
    /// The game's id when this is a Galaxy first install. `wineo update` has
    /// no way to carry one on, so it is finished by installing the game
    /// again.
    pub fn galaxy_install(&self) -> Option<u64> {
        (self.kind == JournalKind::Install && self.target.track == Track::Galaxy)
            .then_some(self.target.gog_id)
    }
}

/// An exact GOG file an operation uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub product: u64,
    pub download_id: String,
    pub file_id: String,
    pub size: u64,
    /// None when GOG publishes no checksum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md5: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempted {
    pub path: String,
    #[serde(rename = "type")]
    pub kind: EntryType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md5: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

impl FolderState {
    /// Records the filesystem `folder` is on now.
    pub(crate) fn stamp_filesystem(&mut self, folder: &Path) -> io::Result<()> {
        let seen = crate::files::observe(folder)?
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        self.device = Some(seen.device);
        self.fsid = seen.fsid;
        Ok(())
    }

    /// A state for a folder with nothing committed yet.
    pub fn new(folder: PathBuf, owner: Option<String>) -> Self {
        Self {
            version: VERSION,
            owner,
            folder,
            device: None,
            fsid: None,
            committed: None,
            journal: None,
        }
    }

    /// The game's GOG id: the committed one, or the journal's while a first
    /// install is in flight.
    pub fn gog_id(&self) -> Option<u64> {
        self.committed
            .as_ref()
            .map(|committed| committed.gog_id)
            .or_else(|| self.journal.as_ref().map(|journal| journal.target.gog_id))
    }

    /// Whether the committed state says wineo installed the game, rather
    /// than adopting a folder another tool installed.
    pub fn installed_by_wineo(&self) -> bool {
        self.committed
            .as_ref()
            .is_some_and(|committed| committed.source == Some(Source::Install))
    }

    pub fn install_state(&self) -> InstallState {
        let installing = self
            .journal
            .as_ref()
            .is_some_and(|journal| journal.kind == JournalKind::Install);
        if installing {
            InstallState::Unfinished
        } else if self.installed_by_wineo() {
            InstallState::Installed
        } else {
            InstallState::Imported
        }
    }

    /// Whether this is the game `gog_id`, a config's value.
    pub fn is_game(&self, gog_id: &str) -> bool {
        gog_id
            .parse::<u64>()
            .ok()
            .is_some_and(|id| self.gog_id() == Some(id))
    }

    /// How messages name the game: its owner, or its GOG id.
    pub fn label(&self) -> Text {
        match (&self.owner, self.gog_id()) {
            (Some(owner), _) => Text::plain(owner.clone()),
            (None, Some(id)) => text!("core-gog-game", gog_id = id),
            (None, None) => text!("core-gog-game-in", folder = self.folder),
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let state: Self =
            toml::from_str(text).map_err(|error| Text::plain(error.message().trim_end()))?;
        state.check()?;
        Ok(state)
    }

    pub fn to_toml(&self) -> Result<String> {
        self.check()?;
        Ok(toml::to_string_pretty(self)?)
    }

    fn check(&self) -> Result<()> {
        if self.version != VERSION {
            fail!("core-gog-folder-state-version", version = self.version);
        }
        check_folder(&self.folder)?;
        if let Some(owner) = &self.owner
            && !name::is_valid(owner)
        {
            fail!("core-gog-folder-state-owner", owner);
        }
        if let Some(committed) = &self.committed {
            for entry in &committed.files {
                check_entry(
                    &entry.path,
                    entry.kind,
                    entry.md5.is_some() && entry.size.is_some(),
                    entry.target.is_some(),
                    entry.size.is_some() || entry.md5.is_some(),
                )?;
            }
        }
        if let Some(journal) = &self.journal {
            if journal.operation.is_empty()
                || !journal
                    .operation
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            {
                fail!(
                    "core-gog-folder-state-operation",
                    operation = journal.operation
                );
            }
            for entry in &journal.attempted {
                // A Windows install names only the folder itself, since its
                // installers don't say which files they write.
                if entry.path == "."
                    && entry.kind == EntryType::Directory
                    && entry.md5.is_none()
                    && entry.target.is_none()
                {
                    continue;
                }
                check_entry(
                    &entry.path,
                    entry.kind,
                    entry.md5.is_some(),
                    entry.target.is_some(),
                    entry.md5.is_some(),
                )?;
            }
        }
        Ok(())
    }
}

/// Files carry content details, symlinks a target, and directories neither.
fn check_entry(
    path: &str,
    kind: EntryType,
    has_content: bool,
    has_target: bool,
    has_any_content: bool,
) -> Result<()> {
    let relative = Path::new(path);
    if path.is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        fail!("core-gog-folder-state-file", path);
    }
    let fits = match kind {
        EntryType::File => has_content && !has_target,
        EntryType::Symlink => has_target && !has_any_content,
        EntryType::Directory => !has_target && !has_any_content,
    };
    if !fits {
        fail!("core-gog-folder-state-file-fields", path);
    }
    Ok(())
}

/// Refuses a folder path that isn't in normal form: relative, or with `.`,
/// `..`, repeated, or trailing separators, any of which would give the same
/// folder a second key.
pub fn check_folder(folder: &Path) -> Result<()> {
    let normal: PathBuf = folder.components().collect();
    if !folder.is_absolute()
        || normal.as_os_str() != folder.as_os_str()
        || folder
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        fail!("core-gog-folder-not-canonical", folder);
    }
    Ok(())
}

/// The state file name for a canonical folder.
pub fn key(folder: &Path) -> String {
    format!(
        "{:x}",
        Sha256::digest(folder.as_os_str().as_encoded_bytes())
    )
}

pub fn state_path(paths: &Paths, folder: &Path) -> PathBuf {
    paths
        .gog_folders_dir()
        .join(format!("{}.toml", key(folder)))
}

/// The folder as state files name it. The folder has to exist.
pub fn canonical(folder: &Path) -> Result<PathBuf> {
    fs::canonicalize(folder).say(|| text!("core-files-resolve", path = folder))
}

/// Refusals a frontend may want to tell apart.
#[derive(Debug)]
pub enum FolderError {
    RemoveMidUpdate {
        name: String,
    },
    UnsetMidUpdate {
        name: String,
    },
    /// `RemoveMidUpdate` for a Galaxy first install, which `wineo update`
    /// can't finish.
    RemoveMidInstall {
        name: String,
        gog_id: u64,
    },
    /// `UnsetMidUpdate` for a Galaxy first install.
    UnsetMidInstall {
        name: String,
        gog_id: u64,
    },
    OwnedByOther {
        folder: PathBuf,
        owner: String,
    },
    Overlap {
        folder: PathBuf,
        other: Text,
        other_folder: PathBuf,
    },
    /// A fresh install into a folder that already has files and isn't this
    /// environment's own unfinished install.
    NotEmpty {
        folder: PathBuf,
    },
    /// A title with nothing left once it is made safe for a folder name.
    UnusableTitle {
        title: String,
    },
    NoState(PathBuf),
    Unreadable {
        name: String,
        detail: Message,
    },
    Canceled,
    StateMissing {
        name: String,
        gog_id: String,
    },
    /// A launch found the folder's in-use lock held by an update or
    /// migration.
    Updating {
        name: Text,
    },
    MidUpdate {
        name: String,
    },
    /// `MidUpdate` for a Galaxy first install, which only installing again
    /// finishes.
    MidInstall {
        name: String,
        gog_id: u64,
    },
    OwnerlessMidUpdate {
        gog_id: u64,
    },
    /// An install whose state was written but whose environment's config
    /// wasn't yet.
    UnfinishedInstall {
        name: String,
        gog_id: u64,
    },
    /// An unfinished install whose environment was removed. Installing again
    /// only finishes an environment's own install.
    OwnerlessInstall {
        gog_id: u64,
        folder: PathBuf,
    },
    /// A folder with no files but a GOG state of its own.
    Tracked {
        folder: PathBuf,
    },
    /// An update or migration found something running from the folder.
    /// `holders` names the environments running from it, sorted, and is
    /// empty when none could be named.
    InUse {
        name: String,
        holders: Vec<String>,
        action: InUseAction,
    },
    /// More than one ownerless folder of an environment's game is among the
    /// paths it names, so which one is its own can't be told.
    SeveralFolders {
        name: String,
        folders: Vec<PathBuf>,
    },
    /// A state file that would cover a launched path can't be read.
    UnreadableFolder {
        folder: PathBuf,
        detail: Message,
    },
}

impl FolderError {
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::RemoveMidUpdate { name } => text!("core-gog-folder-remove-mid-update", name),
            Self::UnsetMidUpdate { name } => text!("core-gog-folder-unset-mid-update", name),
            Self::RemoveMidInstall { name, gog_id } => {
                text!("core-gog-folder-remove-mid-install", name, gog_id)
            }
            Self::UnsetMidInstall { name, gog_id } | Self::MidInstall { name, gog_id } => {
                text!("core-gog-folder-mid-install", name, gog_id)
            }
            Self::OwnedByOther { folder, owner } => text!("core-gog-folder-owned", folder, owner),
            Self::Overlap {
                folder,
                other,
                other_folder,
            } => text!("core-gog-folder-overlap", folder, other, other_folder),
            Self::NotEmpty { folder } => text!("core-gog-folder-not-empty", folder),
            Self::UnusableTitle { title } => text!(
                "core-gog-folder-title-unusable",
                title = format!("{title:?}")
            ),
            Self::NoState(folder) => text!("core-gog-folder-no-state", folder),
            Self::Unreadable { name, detail } => {
                text!("core-gog-folder-unreadable", name, error = detail)
            }
            Self::Canceled => text!("core-gog-canceled"),
            Self::StateMissing { name, gog_id } => {
                text!("core-gog-folder-state-missing", name, gog_id)
            }
            Self::Updating { name } => text!("core-gog-folder-updating", name),
            Self::MidUpdate { name } => text!("core-gog-folder-mid-update", name),
            Self::OwnerlessMidUpdate { gog_id } => {
                text!("core-gog-folder-ownerless-mid-update", gog_id)
            }
            Self::UnfinishedInstall { name, gog_id } => {
                text!("core-gog-folder-unfinished-install", name, gog_id)
            }
            Self::OwnerlessInstall { gog_id, folder } => {
                text!("core-gog-folder-ownerless-install", gog_id, folder)
            }
            Self::Tracked { folder } => text!("core-gog-folder-tracked", folder),
            Self::InUse {
                name,
                holders,
                action,
            } => in_use_message(name, holders, *action),
            Self::SeveralFolders { name, folders } => text!(
                "core-gog-folder-several",
                name,
                folders = crate::text::list(folders, text!("core-list-comma"))
            ),
            Self::UnreadableFolder { folder, detail } => {
                text!("core-gog-folder-unreadable-at", folder, error = detail)
            }
        }
    }
}

impl std::fmt::Display for FolderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for FolderError {}

/// What a refused in-use lock was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InUseAction {
    Update,
    Migrate,
    Forget,
    Install,
    Repair,
}

impl InUseAction {
    /// What `core-gog-folder-in-use` picks its words by.
    fn key(self) -> &'static str {
        match self {
            Self::Update => "update",
            Self::Migrate => "migrate",
            Self::Forget => "forget",
            Self::Install => "install",
            Self::Repair => "repair",
        }
    }
}

/// The refusal for an update or migration of `name`'s game folder while
/// something runs from it.
pub(crate) fn in_use_message(name: &str, holders: &[String], action: InUseAction) -> Text {
    if holders.is_empty() {
        return text!("core-gog-folder-in-use-unknown", name);
    }
    text!(
        "core-gog-folder-in-use",
        name,
        count = count(holders.len()),
        holders = all_of(holders),
        action = action.key()
    )
}

/// Holds a folder's state lock until dropped.
pub struct FolderLock {
    file: File,
    folder: PathBuf,
    state: PathBuf,
    dir: PathBuf,
    /// The Galaxy support files kept for the folder.
    support: PathBuf,
    exclusive: bool,
}

impl FolderLock {
    /// Waits for the folder's lock shared, polling so `cancel` still works.
    pub fn shared(paths: &Paths, folder: &Path, cancel: &dyn Fn() -> bool) -> Result<Self> {
        Self::take(paths, folder, false, cancel)
    }

    /// Waits for the folder's lock exclusively, polling so `cancel` still
    /// works. Every state change needs this.
    pub fn exclusive(paths: &Paths, folder: &Path, cancel: &dyn Fn() -> bool) -> Result<Self> {
        Self::take(paths, folder, true, cancel)
    }

    fn take(
        paths: &Paths,
        folder: &Path,
        exclusive: bool,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        check_folder(folder)?;
        let file = lock_file(&paths.gog_folder_lock(&key(folder)), exclusive, cancel)?;
        Ok(Self {
            file,
            folder: folder.to_owned(),
            state: state_path(paths, folder),
            dir: paths.gog_folders_dir(),
            support: paths.gog_support_dir(&key(folder)),
            exclusive,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Where a Galaxy game's support files go, `<productId>/<path>`.
    pub fn support_dir(&self) -> &Path {
        &self.support
    }

    /// The Galaxy record beside the state file, `<key>.galaxy.json`.
    pub fn sidecar_path(&self) -> PathBuf {
        sidecar_path(&self.dir, &self.folder)
    }

    /// The Galaxy record's bytes, if there is one.
    pub fn read_sidecar(&self) -> Result<Option<Vec<u8>>> {
        let path = self.sidecar_path();
        files::read_optional(&path).say(|| text!("core-files-read", path))
    }

    /// Replaces the Galaxy record in one durable write, like the state.
    pub fn write_sidecar(&self, text: &str) -> Result<()> {
        self.require_exclusive()?;
        failpoint("sidecar.before")?;
        write_durable(
            &self.dir,
            &self.sidecar_path(),
            &sidecar_temp_prefix(&key(&self.folder)),
            text,
        )?;
        failpoint("sidecar.after")
    }

    /// Removes the Galaxy record, if there is one.
    pub fn remove_sidecar(&self) -> Result<()> {
        self.require_exclusive()?;
        remove_sidecar_of(&self.dir, &key(&self.folder))
    }

    /// The folder's state, if it has one.
    pub fn read(&self) -> Result<Option<FolderState>> {
        let Some(state) = read_file(&self.state)? else {
            return Ok(None);
        };
        if state.folder != self.folder {
            fail!(
                "core-gog-folder-state-names-other",
                path = self.state,
                folder = state.folder,
                expected = self.folder
            );
        }
        Ok(Some(state))
    }

    /// Replaces the state in one durable write.
    pub fn write(&self, state: &FolderState) -> Result<()> {
        self.require_exclusive()?;
        if state.folder != self.folder {
            fail!("core-gog-folder-wrong-lock", folder = state.folder);
        }
        failpoint("write.before")?;
        write_durable(
            &self.dir,
            &self.state,
            &temp_prefix(&key(&self.folder)),
            &state.to_toml()?,
        )?;
        failpoint("write.after")
    }

    /// Finishes an operation: replaces `[committed]`, drops `[journal]`,
    /// and records the folder's filesystem, in one write.
    pub fn commit(&self, committed: Committed) -> Result<FolderState> {
        let mut state = self
            .read()?
            .ok_or_else(|| FolderError::NoState(self.folder.clone()))?;
        // Finishing an install records it; anything later keeps what was
        // recorded, so an update of an installed game still says so.
        let source = match &state.journal {
            Some(journal) if journal.kind == JournalKind::Install => Some(Source::Install),
            _ => state.committed.as_ref().and_then(|old| old.source),
        };
        state.committed = Some(Committed {
            source: committed.source.or(source),
            ..committed
        });
        state.journal = None;
        state.stamp_filesystem(&self.folder)?;
        self.write(&state)?;
        Ok(state)
    }

    /// Sets the owner to none, keeping everything else.
    pub fn release(&self) -> Result<()> {
        let Some(mut state) = self.read()? else {
            return Ok(());
        };
        if state.owner.is_some() {
            state.owner = None;
            self.write(&state)?;
        }
        Ok(())
    }

    /// Sets the owner to `name`, keeping `[committed]` and any journal, so
    /// a half-updated folder stays blocked until it's finished. Refused when
    /// another environment owns it.
    pub fn reclaim(&self, name: &str) -> Result<FolderState> {
        let mut state = self
            .read()?
            .ok_or_else(|| FolderError::NoState(self.folder.clone()))?;
        match &state.owner {
            Some(owner) if owner == name => {}
            Some(owner) => {
                return Err(FolderError::OwnedByOther {
                    folder: self.folder.clone(),
                    owner: owner.clone(),
                }
                .into());
            }
            None => {
                state.owner = Some(name.to_owned());
                self.write(&state)?;
            }
        }
        Ok(state)
    }

    /// Removes the Galaxy record and the support files, which only the
    /// Galaxy track has. The record goes first: without it a state still
    /// stands, and is treated as having no stored manifest.
    pub fn remove_galaxy_files(&self) -> Result<()> {
        self.require_exclusive()?;
        self.remove_sidecar()?;
        remove_support(&self.support)
    }

    /// Removes the state file, with the Galaxy record and support files that
    /// go with it. Those go first: without them a state still stands, and
    /// is treated as having no stored manifest.
    fn remove(&self) -> Result<()> {
        self.require_exclusive()?;
        self.remove_galaxy_files()?;
        // Temporaries first, so a cleanup failure never leaves the state
        // removed without the directory synced.
        remove_stale_temps(&self.dir, &temp_prefix(&key(&self.folder)))?;
        if files::remove_if_present(&self.state)? {
            sync_dir(&self.dir)?;
        }
        Ok(())
    }

    fn require_exclusive(&self) -> Result<()> {
        if !self.exclusive {
            fail!("core-gog-folder-shared-lock");
        }
        Ok(())
    }
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        // A forked child must not extend this holder's lifetime.
        let _ = flock(&self.file, FlockOperation::Unlock);
    }
}

/// Opens and flocks `path`, polling so `cancel` still works.
pub(crate) fn lock_file(path: &Path, exclusive: bool, cancel: &dyn Fn() -> bool) -> Result<File> {
    let dir = path.parent().expect("a lock has a parent");
    fs::create_dir_all(dir).say(|| text!("core-files-create", path = dir))?;
    let operation = if exclusive {
        FlockOperation::NonBlockingLockExclusive
    } else {
        FlockOperation::NonBlockingLockShared
    };
    loop {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .say(|| text!("core-files-open", path))?;
        loop {
            match flock(&file, operation) {
                Ok(()) => break,
                Err(Errno::WOULDBLOCK) => {
                    if cancel() {
                        return Err(FolderError::Canceled.into());
                    }
                    thread::sleep(LOCK_RETRY);
                }
                Err(Errno::INTR) => {}
                Err(error) => {
                    return Err(io::Error::from(error)).say(|| text!("core-files-lock", path));
                }
            }
        }
        // wineo never deletes lock files, but a hand cleanup might, which
        // would leave this lock on a file nobody else sees.
        let held = file.metadata()?;
        match fs::metadata(path) {
            Ok(now) if now.dev() == held.dev() && now.ino() == held.ino() => return Ok(file),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        drop(file);
    }
}

/// Held by a migration or a fresh install from before it checks for
/// overlapping folders until it has written the state of the folder it
/// adopts or creates, so two of them in nested folders can't both pass.
/// Only they take it, and before any other lock.
pub struct AdoptionLock {
    file: File,
}

impl AdoptionLock {
    /// Waits for the lock, polling so `cancel` still works.
    pub fn acquire(paths: &Paths, cancel: &dyn Fn() -> bool) -> Result<Self> {
        let file = lock_file(&paths.gog_adoption_lock(), true, cancel)?;
        Ok(Self { file })
    }
}

impl Drop for AdoptionLock {
    fn drop(&mut self) {
        // A forked child must not extend this holder's lifetime.
        let _ = flock(&self.file, FlockOperation::Unlock);
    }
}

fn read_file(path: &Path) -> Result<Option<FolderState>> {
    match fs::read_to_string(path) {
        Ok(text) => FolderState::parse(&text).map(Some).map_err(|error| {
            text!(
                "core-gog-folder-state-invalid",
                path,
                error = Message::of(&error)
            )
            .into()
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).say(|| text!("core-files-read", path)),
    }
}

/// Every state file, read without locks, so the answer can be stale.
/// Unreadable files are returned as errors rather than skipped.
pub fn list(paths: &Paths) -> Result<Vec<(PathBuf, Result<FolderState>)>> {
    let dir = paths.gog_folders_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).say(|| text!("core-files-read", path = dir));
        }
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.starts_with('.') || !name.ends_with(".toml") {
            continue;
        }
        let state = read_file(&path).and_then(|state| {
            let state = state.ok_or_else(|| text!("core-gog-folder-state-gone", path))?;
            if path.file_stem().and_then(|stem| stem.to_str()) != Some(&key(&state.folder)) {
                fail!(
                    "core-gog-folder-state-names-key",
                    path,
                    folder = state.folder
                );
            }
            Ok(state)
        });
        found.push((path, state));
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(found)
}

fn readable(paths: &Paths) -> Result<Vec<FolderState>> {
    list(paths)?.into_iter().map(|(_, state)| state).collect()
}

/// A folder's state read without its lock, so the answer can be stale. For
/// planning, which mustn't leave lock files behind.
pub fn peek(paths: &Paths, folder: &Path) -> Result<Option<FolderState>> {
    check_folder(folder)?;
    let Some(state) = read_file(&state_path(paths, folder))? else {
        return Ok(None);
    };
    if state.folder != folder {
        fail!(
            "core-gog-folder-state-names-other",
            path = state_path(paths, folder),
            folder = state.folder,
            expected = folder
        );
    }
    Ok(Some(state))
}

/// Every folder whose state names `name` as owner, whatever its game.
/// With `strict`, an unreadable state file fails, since it could be one of
/// them. Without, it's skipped, for an environment that tracks no game.
pub fn owned_by(paths: &Paths, name: &str, strict: bool) -> Result<Vec<FolderState>> {
    let mut owned = Vec::new();
    for (_, state) in list(paths)? {
        match state {
            Ok(state) if state.owner.as_deref() == Some(name) => owned.push(state),
            Ok(_) => {}
            Err(error) if strict => {
                return Err(FolderError::Unreadable {
                    name: name.to_owned(),
                    detail: Message::of(&error),
                }
                .into());
            }
            Err(_) => {}
        }
    }
    Ok(owned)
}

/// Whether `name`'s config could name a GOG game, so its folder states have
/// to be readable. Only a config that reads as TOML without `gog_id` can't.
pub fn may_track_game(paths: &Paths, name: &str) -> bool {
    match fs::read_to_string(paths.environment_config(name)) {
        Ok(text) => text
            .parse::<toml_edit::DocumentMut>()
            .map_or(true, |doc| doc.get("gog_id").is_some()),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}

/// An environment's game: the folder whose state names it as owner and is
/// the game `gog_id`.
pub fn find(paths: &Paths, name: &str, gog_id: &str) -> Result<Option<FolderState>> {
    let mut found = owned_by(paths, name, true)?
        .into_iter()
        .filter(|state| state.is_game(gog_id));
    let first = found.next();
    if let Some(other) = found.next() {
        fail!(
            "core-gog-folder-two-owned",
            name,
            gog_id,
            first = first.expect("checked").folder,
            second = other.folder
        );
    }
    Ok(first)
}

/// What wineo has of a game an environment records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallState {
    /// Its install stopped before it finished.
    Unfinished,
    /// Installed by wineo.
    Installed,
    /// Migrated from Heroic, or nothing readable says otherwise.
    Imported,
}

/// The install state of each environment's game, from one read of every
/// folder state, for a listing that would otherwise `find` per game. A
/// lookup answers like `find`, and keeps its scope: a state file that can't
/// be read could be any environment's, so it fails every lookup, while two
/// folders of one game fail only that environment's game.
pub struct InstallSources {
    /// None when the states couldn't all be read. Each game maps to what
    /// each of its folders says.
    games: Option<BTreeMap<String, BTreeMap<u64, Vec<InstallState>>>>,
    /// Installs that stopped before their environment's config was written,
    /// by game, with the environment's name.
    configless: BTreeMap<u64, String>,
}

impl InstallSources {
    /// `try_read`, where states that can't be listed say nothing of any game.
    pub fn read(paths: &Paths) -> Self {
        Self::try_read(paths).unwrap_or(Self {
            games: None,
            configless: BTreeMap::new(),
        })
    }

    /// Fails only when the states can't be listed. One that can't be read
    /// is still there to doubt every lookup.
    pub fn try_read(paths: &Paths) -> Result<Self> {
        // GOG games live in the host library, so a portable folder's
        // environments own none of them.
        let listing = if paths.portable_root().is_some() {
            Vec::new()
        } else {
            list(paths)?
        };
        let mut configless = BTreeMap::new();
        let mut games = Some(BTreeMap::<String, BTreeMap<u64, Vec<InstallState>>>::new());
        for (_, state) in listing {
            let Ok(state) = state else {
                games = None;
                continue;
            };
            let (Some(owner), Some(id)) = (state.owner.as_deref(), state.gog_id()) else {
                continue;
            };
            let install = state.install_state();
            if install == InstallState::Unfinished
                && state.committed.is_none()
                && !paths.environment_config(owner).exists()
            {
                configless.entry(id).or_insert_with(|| owner.to_owned());
            }
            if let Some(games) = &mut games {
                games
                    .entry(owner.to_owned())
                    .or_default()
                    .entry(id)
                    .or_default()
                    .push(install);
            }
        }
        Ok(Self { games, configless })
    }

    /// What the one folder `name` owns for game `gog_id` says. A state that
    /// can't be read or a second folder doesn't say, so it reads as
    /// imported.
    pub fn state(&self, name: &str, gog_id: u64) -> InstallState {
        let found = self
            .games
            .as_ref()
            .and_then(|games| games.get(name)?.get(&gog_id));
        match found.map(Vec::as_slice) {
            Some([state]) => *state,
            _ => InstallState::Imported,
        }
    }

    /// The environment an install of `gog_id` will get, when it stopped
    /// before the environment's config was written.
    pub fn unfinished_without_config(&self, gog_id: u64) -> Option<&str> {
        self.configless.get(&gog_id).map(String::as_str)
    }
}

/// Refuses a folder that is inside, or around, another state's folder.
pub fn check_overlap(paths: &Paths, folder: &Path) -> Result<()> {
    for state in readable(paths)? {
        if state.folder != folder
            && (state.folder.starts_with(folder) || folder.starts_with(&state.folder))
        {
            return Err(FolderError::Overlap {
                folder: folder.to_owned(),
                other: state.label(),
                other_folder: state.folder,
            }
            .into());
        }
    }
    Ok(())
}

/// The canonical form of a folder that may not exist yet: its deepest
/// existing ancestor resolved, with the missing names after it. That is what
/// `canonical` gives once the folder is created, so state files and the
/// overlap check agree with it.
pub(crate) fn canonical_new(folder: &Path) -> Result<PathBuf> {
    if !folder.is_absolute() {
        fail!("core-gog-folder-relative", path = folder);
    }
    let mut missing = Vec::new();
    let mut existing = folder;
    // A dangling symlink exists as far as this is concerned, and fails to
    // resolve, rather than being walked past.
    let mut base = loop {
        match fs::symlink_metadata(existing) {
            Ok(_) => break canonical(existing)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
                    fail!("core-gog-folder-unusable", path = folder);
                };
                missing.push(name);
                existing = parent;
            }
            Err(error) => {
                return Err(error).say(|| text!("core-files-inspect", path = existing));
            }
        }
    };
    base.extend(missing.iter().rev());
    Ok(base)
}

/// Checks a fresh install of environment `name` into `folder`, Windows or
/// native, and returns the folder in canonical form. It's refused when the
/// folder overlaps another game's, or exists and isn't empty, unless it is
/// the folder of `name`'s own unfinished install. Read without locks, so it
/// is for planning; the install rechecks under the folder's lock.
pub fn check_fresh_install(paths: &Paths, folder: &Path, name: &str) -> Result<PathBuf> {
    let folder = canonical_new(folder)?;
    check_overlap(paths, &folder)?;
    let empty = match fs::read_dir(&folder) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => true,
        // A file, or a folder wineo can't list, isn't one to install into.
        Err(_) => false,
    };
    if empty {
        return Ok(folder);
    }
    let own_install = peek(paths, &folder)?.is_some_and(|state| {
        state.owner.as_deref() == Some(name)
            && state
                .journal
                .is_some_and(|journal| journal.kind == JournalKind::Install)
    });
    if own_install {
        Ok(folder)
    } else {
        Err(FolderError::NotEmpty { folder }.into())
    }
}

/// Why a launch from a folder with a journal is refused: finish it with
/// `wineo update`, or, for an install whose environment has no config yet
/// or no owner, or a Galaxy first install, install again.
pub fn unfinished(paths: &Paths, state: &FolderState) -> FolderError {
    let gog_id = state.gog_id().unwrap_or_default();
    let install = state
        .journal
        .as_ref()
        .is_some_and(|journal| journal.kind == JournalKind::Install);
    match &state.owner {
        Some(owner) if install && !owner_exists(paths, owner).unwrap_or(true) => {
            FolderError::UnfinishedInstall {
                name: owner.clone(),
                gog_id,
            }
        }
        Some(owner) => match state.journal.as_ref().and_then(Journal::galaxy_install) {
            Some(gog_id) => FolderError::MidInstall {
                name: owner.clone(),
                gog_id,
            },
            None => FolderError::MidUpdate {
                name: owner.clone(),
            },
        },
        None if install => FolderError::OwnerlessInstall {
            gog_id,
            folder: state.folder.clone(),
        },
        None => FolderError::OwnerlessMidUpdate { gog_id },
    }
}

/// Whether `state` is an install that stopped before its environment's
/// config was written, which installing again finishes.
pub fn install_without_config(paths: &Paths, state: &FolderState) -> bool {
    state
        .journal
        .as_ref()
        .is_some_and(|journal| journal.kind == JournalKind::Install)
        && state
            .owner
            .as_deref()
            .is_some_and(|owner| !owner_exists(paths, owner).unwrap_or(true))
}

/// Sets `owner` to `name` on an existing state, under its lock.
pub fn reclaim(
    paths: &Paths,
    folder: &Path,
    name: &str,
    cancel: &dyn Fn() -> bool,
) -> Result<FolderState> {
    FolderLock::exclusive(paths, folder, cancel)?.reclaim(name)
}

/// Sets `owner` to none on an existing state, under its lock.
pub fn release(paths: &Paths, folder: &Path, cancel: &dyn Fn() -> bool) -> Result<()> {
    FolderLock::exclusive(paths, folder, cancel)?.release()
}

/// Removes a folder's state on purpose. Refused while an environment owns
/// it, except an install that stopped before its environment's config was
/// written, which nothing else can abandon; that one is refused while
/// anything runs from the folder. Returns whether there was one. The
/// folder's files stay either way.
pub fn forget(paths: &Paths, folder: &Path, cancel: &dyn Fn() -> bool) -> Result<bool> {
    // The in-use lock comes before the state lock, and a running install
    // holds both, so it is tried first without waiting.
    let in_use = match peek(paths, folder)? {
        Some(state) if configless_install(paths, &state) => {
            let owner = state.owner.unwrap_or_default();
            let lock = InUseLock::new(paths, folder)?;
            Some(lock.try_exclusive()?.ok_or_else(|| FolderError::InUse {
                name: owner,
                holders: lock.holders(),
                action: InUseAction::Forget,
            })?)
        }
        _ => None,
    };
    let lock = FolderLock::exclusive(paths, folder, cancel)?;
    let Some(state) = lock.read()? else {
        return Ok(false);
    };
    if (in_use.is_none() || !configless_install(paths, &state))
        && let Some(owner) = state.owner
    {
        return Err(FolderError::OwnedByOther {
            folder: folder.to_owned(),
            owner,
        }
        .into());
    }
    lock.remove()?;
    Ok(true)
}

/// Whether `state` is a first install that stopped before its owner's
/// config was written.
fn configless_install(paths: &Paths, state: &FolderState) -> bool {
    state.committed.is_none()
        && state
            .journal
            .as_ref()
            .is_some_and(|journal| journal.kind == JournalKind::Install)
        && state
            .owner
            .as_deref()
            .is_some_and(|owner| !owner_exists(paths, owner).unwrap_or(true))
}

/// Which filesystem a path is on: its device, and its statfs ID when the
/// filesystem reports one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filesystem {
    pub device: u64,
    pub fsid: Option<u64>,
}

/// The filesystem of `path`, None when it doesn't exist, or an error when
/// that can't be told, like a permission problem.
pub type DeviceOf<'a> = &'a dyn Fn(&Path) -> io::Result<Option<Filesystem>>;

/// The real filesystem lookup.
pub fn device_of(path: &Path) -> io::Result<Option<Filesystem>> {
    Ok(crate::files::observe(path)?.map(|seen| Filesystem {
        device: seen.device,
        fsid: seen.fsid,
    }))
}

/// Whether a missing folder was really deleted: its nearest existing parent
/// is on the filesystem the state recorded. An unmounted drive leaves the
/// parent on another one, so its state stays, as does anything that can't
/// be looked at, or that a link to something missing leads to.
pub fn surely_deleted(state: &FolderState, device_of: DeviceOf<'_>) -> bool {
    let Some(recorded) = state.device else {
        return false;
    };
    if !matches!(device_of(&state.folder), Ok(None)) || !files::is_gone(&state.folder) {
        return false;
    }
    let mut current = state.folder.parent();
    while let Some(dir) = current {
        match device_of(dir) {
            Ok(Some(found)) => {
                return match (state.fsid, found.fsid) {
                    (Some(saved), Some(now)) => saved == now,
                    _ => found.device == recorded,
                };
            }
            Ok(None) => current = dir.parent(),
            Err(_) => return false,
        }
    }
    false
}

/// Whether a state is safe to drop: no journal, no environment that owns it,
/// and its folder surely deleted.
pub(crate) fn forgettable(
    paths: &Paths,
    state: &FolderState,
    device_of: DeviceOf<'_>,
) -> Result<bool> {
    if state.journal.is_some() || !surely_deleted(state, device_of) {
        return Ok(false);
    }
    match &state.owner {
        Some(owner) => Ok(!owner_exists(paths, owner)?),
        None => Ok(true),
    }
}

/// Whether an entry in the trash would claim this state again. Fails when the
/// trash can't be read.
fn in_trash(paths: &Paths, claimed: impl FnOnce(&GogClaims) -> bool) -> Result<bool> {
    match GogClaims::read(paths) {
        Ok(claims) => Ok(claimed(&claims)),
        Err(Unknown::Unreadable(path) | Unknown::Unfinished(path)) => {
            fail!("core-gog-folder-trash-unknown", path)
        }
    }
}

/// Removes a state that is safe to drop: no journal, no owner, its folder
/// surely deleted, and no trash entry claims it. Checked again under the
/// lock. Returns whether it was removed.
pub fn remove_if_deleted(
    paths: &Paths,
    folder: &Path,
    device_of: DeviceOf<'_>,
    cancel: &dyn Fn() -> bool,
) -> Result<bool> {
    remove_deleted(paths, folder, device_of, cancel, |state| {
        Ok(state.owner.is_none())
    })
}

/// `remove_if_deleted`, also for a state whose owner is an environment that
/// doesn't exist. Host root only.
pub fn forget_deleted(
    paths: &Paths,
    folder: &Path,
    device_of: DeviceOf<'_>,
    cancel: &dyn Fn() -> bool,
) -> Result<bool> {
    if paths.portable_root().is_some() {
        fail!("core-gog-host-only");
    }
    remove_deleted(paths, folder, device_of, cancel, |state| {
        forgettable(paths, state, device_of)
    })
}

fn remove_deleted(
    paths: &Paths,
    folder: &Path,
    device_of: DeviceOf<'_>,
    cancel: &dyn Fn() -> bool,
    unowned: impl FnOnce(&FolderState) -> Result<bool>,
) -> Result<bool> {
    let lock = FolderLock::exclusive(paths, folder, cancel)?;
    let Some(state) = lock.read()? else {
        return Ok(false);
    };
    if state.journal.is_some() || !surely_deleted(&state, device_of) || !unowned(&state)? {
        return Ok(false);
    }
    if in_trash(paths, |trash| trash.claims(&state))? {
        return Ok(false);
    }
    lock.remove()?;
    Ok(true)
}

/// Galaxy files kept for a folder that has no state any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideFiles {
    pub key: String,
    /// One of them, for naming them in a message.
    pub path: PathBuf,
}

/// Every folder key with a Galaxy record or support files but no state file,
/// sorted. A state file that's there but can't be read still counts as one.
pub fn side_files(paths: &Paths) -> Result<Vec<SideFiles>> {
    let mut found = BTreeMap::new();
    let support = paths.gog_support_dir("x");
    let support = support.parent().expect("a key's folder has a parent");
    for (dir, suffix) in [
        (support, ""),
        (paths.gog_folders_dir().as_path(), SIDECAR_SUFFIX),
    ] {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error).say(|| text!("core-files-read", path = dir)),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(key) = name.to_str().and_then(|name| name.strip_suffix(suffix)) else {
                continue;
            };
            if is_key(key) && !state_exists(paths, key)? {
                found.insert(key.to_owned(), entry.path());
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|(key, path)| SideFiles { key, path })
        .collect())
}

/// Whether `text` is a `key`, so a name made up by someone else is never
/// joined to a folder.
fn is_key(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn state_exists(paths: &Paths, key: &str) -> Result<bool> {
    let path = paths.gog_folders_dir().join(format!("{key}.toml"));
    if files::is_gone(&path) {
        return Ok(false);
    }
    match fs::symlink_metadata(&path) {
        Ok(_) => Ok(true),
        Err(error) => Err(error).say(|| text!("core-files-inspect", path)),
    }
}

/// Removes the Galaxy files of a folder with no state, looking for the state
/// again under the folder's lock. Returns whether they were removed.
pub fn remove_side_files(paths: &Paths, key: &str, cancel: &dyn Fn() -> bool) -> Result<bool> {
    if !is_key(key) {
        return Ok(false);
    }
    // `FolderLock` needs the folder, which only the state named.
    let _lock = lock_file(&paths.gog_folder_lock(key), true, cancel)?;
    if state_exists(paths, key)? || in_trash(paths, |trash| trash.claims_key(key))? {
        return Ok(false);
    }
    remove_sidecar_of(&paths.gog_folders_dir(), key)?;
    remove_support(&paths.gog_support_dir(key))?;
    Ok(true)
}

/// Sets the owner to none when it names an environment with no config,
/// keeping any journal. Host root only. Returns whether it changed.
pub fn release_missing_owner(
    paths: &Paths,
    folder: &Path,
    cancel: &dyn Fn() -> bool,
) -> Result<bool> {
    if paths.portable_root().is_some() {
        fail!("core-gog-host-only");
    }
    let lock = FolderLock::exclusive(paths, folder, cancel)?;
    let Some(state) = lock.read()? else {
        return Ok(false);
    };
    // Released, an unfinished install could no longer be finished by
    // installing again under its name.
    if install_without_config(paths, &state) {
        return Ok(false);
    }
    match &state.owner {
        Some(owner) if !owner_exists(paths, owner)? => {
            if in_trash(paths, |trash| trash.claims(&state))? {
                return Ok(false);
            }
            lock.release()?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Fails when it can't be told.
fn owner_exists(paths: &Paths, owner: &str) -> Result<bool> {
    Ok(!environment::is_absent(paths, owner)?)
}

/// Locks every folder `name` owns, exclusively and in key order, and
/// returns the locks with each one's state. Refuses when the owned set
/// changes while locking.
pub fn lock_owned(
    paths: &Paths,
    name: &str,
    strict: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<Vec<(FolderLock, FolderState)>> {
    let mut folders: Vec<PathBuf> = owned_by(paths, name, strict)?
        .into_iter()
        .map(|state| state.folder)
        .collect();
    folders.sort_by_key(|folder| key(folder));
    let mut held = Vec::new();
    for folder in &folders {
        let lock = FolderLock::exclusive(paths, folder, cancel)?;
        match lock.read()? {
            Some(state) if state.owner.as_deref() == Some(name) => held.push((lock, state)),
            _ => fail!("core-gog-folder-changed", name),
        }
    }
    if owned_by(paths, name, strict)?.len() != held.len() {
        fail!("core-gog-folder-changed", name);
    }
    Ok(held)
}

/// Writes `text` to `path` through a synced temporary file named with
/// `prefix`, then syncs the directory, so a crash leaves either the old file
/// or the new one.
fn write_durable(dir: &Path, path: &Path, prefix: &str, text: &str) -> Result<()> {
    create_dir_durable(dir)?;
    remove_stale_temps(dir, prefix)?;
    let mut temp = tempfile::Builder::new()
        .prefix(prefix)
        .tempfile_in(dir)
        .say(|| text!("core-gog-folder-write-in", path = dir))?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;
    failpoint("write.before_rename")?;
    temp.persist(path).map_err(|error| error.error)?;
    sync_dir(dir)
}

fn remove_sidecar_of(dir: &Path, key: &str) -> Result<()> {
    remove_stale_temps(dir, &sidecar_temp_prefix(key))?;
    if files::remove_if_present(&dir.join(format!("{key}{SIDECAR_SUFFIX}")))? {
        sync_dir(dir)?;
    }
    Ok(())
}

fn remove_support(support: &Path) -> Result<()> {
    match fs::remove_dir_all(support) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).say(|| text!("core-files-remove", path = support)),
    }
}

fn temp_prefix(key: &str) -> String {
    format!(".state-{key}-")
}

fn sidecar_temp_prefix(key: &str) -> String {
    format!(".galaxy-{key}-")
}

/// Where a folder's Galaxy record is, beside its state file in `dir`.
fn sidecar_path(dir: &Path, folder: &Path) -> PathBuf {
    dir.join(format!("{}{SIDECAR_SUFFIX}", key(folder)))
}

/// Where a folder's Galaxy record is, for reading without its lock.
pub fn sidecar_file(paths: &Paths, folder: &Path) -> PathBuf {
    sidecar_path(&paths.gog_folders_dir(), folder)
}

/// What a Galaxy record's file name ends with, after the folder's key.
pub const SIDECAR_SUFFIX: &str = ".galaxy.json";

/// Removes temporary files an interrupted write named with `prefix` left.
/// Only called under the folder's exclusive lock, so none is in use.
fn remove_stale_temps(dir: &Path, prefix: &str) -> Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error).say(|| text!("core-files-read", path = dir));
        }
    };
    for entry in entries {
        let entry = entry?;
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(prefix))
        {
            fs::remove_file(entry.path())
                .say(|| text!("core-files-remove", path = entry.path()))?;
        }
    }
    Ok(())
}

/// Creates `dir` and any missing parents, syncing each new entry's parent.
pub(crate) fn create_dir_durable(dir: &Path) -> Result<()> {
    let mut missing = Vec::new();
    let mut current = dir;
    while !current.exists() {
        missing.push(current.to_owned());
        current = current
            .parent()
            .ok_or_else(|| text!("core-gog-folder-no-parent", path = dir))?;
    }
    for path in missing.into_iter().rev() {
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(error).say(|| text!("core-files-create", path));
            }
        }
        sync_dir(path.parent().expect("created under a parent"))?;
    }
    Ok(())
}

fn sync_dir(dir: &Path) -> Result<()> {
    files::sync_dir(dir).say(|| text!("core-files-sync", path = dir))
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    /// The armed point, and how many times it passes before it fails.
    static FAILPOINT: std::cell::Cell<Option<(&'static str, usize)>> =
        const { std::cell::Cell::new(None) };
}

/// Makes the next write on this thread fail at `at`, once.
#[cfg(any(test, feature = "test-support"))]
pub fn set_failpoint(at: Option<&'static str>) {
    FAILPOINT.with(|point| point.set(at.map(|at| (at, 0))));
}

/// Makes the write on this thread fail at `at` after passing it `skip`
/// times, once, so a test can stop between any two writes of a loop.
#[cfg(any(test, feature = "test-support"))]
pub fn set_failpoint_nth(at: &'static str, skip: usize) {
    FAILPOINT.with(|point| point.set(Some((at, skip))));
}

/// Whether a failpoint is still waiting to fire on this thread.
#[cfg(any(test, feature = "test-support"))]
pub fn failpoint_armed() -> bool {
    FAILPOINT.with(|point| point.get().is_some())
}

pub(crate) fn failpoint(_at: &str) -> Result<()> {
    #[cfg(any(test, feature = "test-support"))]
    FAILPOINT.with(|point| {
        match point.get() {
            Some((at, 0)) if at == _at => {
                point.set(None);
                anyhow::bail!("injected GOG folder interruption at {_at}");
            }
            Some((at, skip)) if at == _at => point.set(Some((at, skip - 1))),
            _ => {}
        }
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests;
