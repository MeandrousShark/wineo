//! GOG native packages: a `.sh` holding a shell header, MojoSetup, and a zip
//! whose `data/noarch/` entries are the game files.
//!
//! `open` reads and validates the zip's directory without writing anything;
//! `stage` unpacks one product into a staging folder inside the game folder,
//! where publishing can later rename the files into place.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::Result;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::gog::folder::EntryType;
use crate::paths::Paths;
use crate::text::{Say, Text, text};
use crate::units;

mod stage;

pub use stage::{StageProgress, remove_staging, stage, staging_name};
pub(crate) use stage::{open_dir_at, open_folder, open_parent, remove_at};

/// How a known setup script treats split files, which the stand-in follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptFlavor {
    /// Reads only `support/split_files`. A listed file with no pieces, or
    /// listed twice, is an invalid package.
    Single,
    /// Reads every `support/split_files*` list, base game and one per DLC. A
    /// listed file with no pieces is skipped, and one already joined by an
    /// earlier mention is left alone.
    Lists,
}

/// A GOG `support/postinst.sh` wineo knows how to stand in for, by SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownScript {
    pub hash: [u8; 32],
    pub flavor: ScriptFlavor,
}

/// Every known script only assembles split files.
pub const KNOWN_POSTINST: &[KnownScript] = &[
    // RimWorld, before 1.7 rev1065
    KnownScript {
        hash: [
            0x6f, 0x91, 0xf1, 0xbb, 0x9b, 0xdc, 0xc3, 0x3d, 0xa5, 0xec, 0x5a, 0x62, 0x79, 0xb5,
            0xe7, 0x27, 0x14, 0x6e, 0xbf, 0x2e, 0xb8, 0x3e, 0xf9, 0xd1, 0xb2, 0x06, 0x36, 0x4a,
            0x69, 0x82, 0x97, 0x56,
        ],
        flavor: ScriptFlavor::Single,
    },
    // RimWorld 1.7 rev1065 and its DLC packages
    KnownScript {
        hash: [
            0x0f, 0x8d, 0x04, 0x2b, 0x09, 0xfe, 0x3c, 0xd1, 0x4a, 0xf2, 0xd7, 0xac, 0x23, 0x0f,
            0xc2, 0x22, 0x74, 0x14, 0x4f, 0x12, 0x93, 0xea, 0x5f, 0xe0, 0x77, 0x2a, 0x7d, 0x10,
            0x49, 0xe3, 0xf8, 0x48,
        ],
        flavor: ScriptFlavor::Lists,
    },
];

const GAME_PREFIX: &[u8] = b"data/noarch/";
const POSTINST: &str = "support/postinst.sh";
const SPLIT_FILES: &str = "support/split_files";
/// Small files read whole while opening: the setup script, the split lists,
/// and symlink targets.
const SMALL_LIMIT: u64 = 1024 * 1024;
/// Like Linux's limit on symlinks followed in one lookup.
const MAX_LINK_HOPS: usize = 40;

const S_IFMT: u32 = 0o170_000;
const S_IFREG: u32 = 0o100_000;
const S_IFDIR: u32 = 0o040_000;
const S_IFLNK: u32 = 0o120_000;

/// Refusals a frontend may want to tell apart.
#[derive(Debug)]
pub enum PackageError {
    UnsupportedScript,
    Invalid(Text),
    NoSpace {
        needed: u64,
        free: u64,
        /// The game folder's parent, with `~` for the home directory.
        place: String,
    },
    Canceled,
}

impl PackageError {
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::UnsupportedScript => text!("core-gog-package-script"),
            Self::Invalid(reason) => text!("core-gog-package-invalid", reason),
            Self::NoSpace {
                needed,
                free,
                place,
            } => text!(
                "core-gog-package-no-space",
                needed = units::size(*needed),
                free = units::size(*free),
                place
            ),
            Self::Canceled => text!("core-gog-canceled"),
        }
    }
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for PackageError {}

fn invalid(reason: Text) -> PackageError {
    PackageError::Invalid(reason)
}

/// What the zip reader says is wrong, which only it can word.
fn unreadable(error: &zip::result::ZipError) -> PackageError {
    invalid(Text::plain(error.to_string()))
}

/// A game entry in a package, relative to the game folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub kind: EntryType,
    /// The declared uncompressed size, for files. Zero otherwise.
    pub size: u64,
    /// Symlinks only.
    pub target: Option<String>,
    /// The mode staging writes: `0o755` or `0o644` for files, `0o755` for
    /// directories, `0o777` for symlinks.
    pub mode: u32,
    /// The zip entry, or None for a parent directory the zip only implies.
    index: Option<usize>,
}

/// A file GOG ships in pieces, joined in order by staging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    pub path: String,
    /// In byte-wise name order.
    pub pieces: Vec<String>,
    /// The assembled size.
    pub size: u64,
}

/// An opened, validated native package.
#[derive(Debug)]
pub struct Package {
    archive: ZipArchive<File>,
    /// Sorted by path, so parents come before their children.
    entries: Vec<Entry>,
    splits: Vec<Split>,
    unpacked: u64,
    assembled: u64,
}

impl Package {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn splits(&self) -> &[Split] {
        &self.splits
    }

    /// The sum of every game file's declared size, split pieces included.
    pub fn unpacked_size(&self) -> u64 {
        self.unpacked
    }

    /// The extra space assembled split files take while their pieces exist.
    pub fn assembled_size(&self) -> u64 {
        self.assembled
    }

    /// The declared size of a file entry.
    fn file_size(&self, path: &str) -> Option<u64> {
        self.entries
            .binary_search_by(|entry| entry.path.as_str().cmp(path))
            .ok()
            .map(|index| &self.entries[index])
            .filter(|entry| entry.kind == EntryType::File)
            .map(|entry| entry.size)
    }
}

/// Sums sizes, refusing a total that doesn't fit, since a lying ZIP64 size
/// could otherwise wrap around to something small.
fn checked_sum(sizes: impl IntoIterator<Item = u64>) -> Result<u64, PackageError> {
    sizes.into_iter().try_fold(0u64, |sum, size| {
        sum.checked_add(size)
            .ok_or_else(|| invalid(text!("core-gog-package-sizes")))
    })
}

/// Reads and validates a native package. Nothing is written.
pub fn open(path: &Path) -> Result<Package> {
    open_with(path, KNOWN_POSTINST)
}

/// `open` with the list of known setup scripts supplied, so tests can use
/// their own.
pub(crate) fn open_with(path: &Path, known: &[KnownScript]) -> Result<Package> {
    let file = File::open(path).say(|| text!("core-files-open", path))?;
    let walk = file.try_clone().say(|| text!("core-files-open", path))?;
    let mut archive = ZipArchive::new(file).map_err(|error| unreadable(&error))?;
    check_raw_names(walk, &archive)?;

    let mut entries = BTreeMap::new();
    for index in 0..archive.len() {
        let zipped = archive
            .by_index_raw(index)
            .map_err(|error| unreadable(&error))?;
        let Some(rest) = zipped.name_raw().strip_prefix(GAME_PREFIX) else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        let name =
            std::str::from_utf8(rest).map_err(|_| invalid(text!("core-gog-package-path-utf8")))?;
        if zipped.encrypted() {
            return Err(invalid(text!("core-gog-package-encrypted", path = name)).into());
        }
        let (name, marked_dir) = match name.strip_suffix('/') {
            Some(name) => (name, true),
            None => (name, false),
        };
        check_path(name)?;
        let unix = zipped.unix_mode();
        let kind = match (unix.map(|mode| mode & S_IFMT), marked_dir) {
            (None | Some(0) | Some(S_IFDIR), true) | (Some(S_IFDIR), false) => EntryType::Directory,
            (None | Some(0) | Some(S_IFREG), false) => EntryType::File,
            (Some(S_IFLNK), false) => EntryType::Symlink,
            _ => return Err(invalid(text!("core-gog-package-kind", path = name)).into()),
        };
        let mode = match kind {
            EntryType::Directory => 0o755,
            EntryType::Symlink => 0o777,
            EntryType::File if unix.unwrap_or(0) & 0o111 != 0 => 0o755,
            EntryType::File => 0o644,
        };
        let entry = Entry {
            path: name.to_owned(),
            kind,
            size: if kind == EntryType::File {
                zipped.size()
            } else {
                0
            },
            target: None,
            mode,
            index: Some(index),
        };
        if entries.insert(name.to_owned(), entry).is_some() {
            return Err(invalid(text!("core-gog-package-twice", path = name)).into());
        }
    }

    add_parents(&mut entries)?;

    let links: Vec<(String, usize)> = entries
        .values()
        .filter(|entry| entry.kind == EntryType::Symlink)
        .map(|entry| (entry.path.clone(), entry.index.expect("zip entry")))
        .collect();
    for (path, index) in links {
        let bytes = read_small(&mut archive, index, &path)?;
        let target = String::from_utf8(bytes)
            .map_err(|_| invalid(text!("core-gog-package-target-utf8", path)))?;
        if target.is_empty() || target.starts_with('/') || target.contains('\0') {
            return Err(invalid(text!("core-gog-package-outside", path)).into());
        }
        entries.get_mut(&path).expect("listed").target = Some(target);
    }
    check_links(&entries)?;

    let splits = match entries.get(POSTINST) {
        None => Vec::new(),
        Some(script) => {
            let index = match (script.kind, script.index) {
                (EntryType::File, Some(index)) => index,
                _ => return Err(PackageError::UnsupportedScript.into()),
            };
            if script.size > SMALL_LIMIT {
                return Err(PackageError::UnsupportedScript.into());
            }
            let bytes = read_small(&mut archive, index, POSTINST)?;
            let hash: [u8; 32] = Sha256::digest(&bytes).into();
            let Some(script) = known.iter().find(|script| script.hash == hash) else {
                return Err(PackageError::UnsupportedScript.into());
            };
            split_files(&mut archive, &entries, script.flavor)?
        }
    };

    let unpacked = checked_sum(
        entries
            .values()
            .filter(|entry| entry.kind == EntryType::File)
            .map(|entry| entry.size),
    )?;
    let assembled = checked_sum(splits.iter().map(|split| split.size))?;
    // Staging counts both in one progress total.
    checked_sum([unpacked, assembled])?;
    Ok(Package {
        archive,
        entries: entries.into_values().collect(),
        splits,
        unpacked,
        assembled,
    })
}

/// The zip crate keys entries by name, so an exact duplicate would silently
/// hide one entry. Walks the central directory to see every name.
fn check_raw_names(file: File, archive: &ZipArchive<File>) -> Result<()> {
    let mut reader = BufReader::new(file);
    reader.seek(SeekFrom::Start(archive.central_directory_start()))?;
    let mut seen = HashSet::new();
    let mut count = 0;
    loop {
        let mut header = [0u8; 46];
        match reader.read_exact(&mut header) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(error.into()),
        }
        if header[0..4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        let field = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]);
        let mut name = vec![0; usize::from(field(28))];
        reader.read_exact(&mut name)?;
        reader.seek_relative(i64::from(field(30)) + i64::from(field(32)))?;
        if name.starts_with(GAME_PREFIX) && !seen.insert(name.clone()) {
            let shown = String::from_utf8_lossy(&name[GAME_PREFIX.len()..]).into_owned();
            return Err(invalid(text!("core-gog-package-twice", path = shown)).into());
        }
        count += 1;
    }
    if count < archive.len() {
        return Err(invalid(text!("core-gog-package-damaged")).into());
    }
    Ok(())
}

/// Relative, normalized, and free of characters wineo can't record.
fn check_path(path: &str) -> Result<(), PackageError> {
    let bad = path.is_empty()
        || path.contains('\0')
        || path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..");
    if bad {
        return Err(invalid(text!(
            "core-gog-package-unsafe",
            path = format!("{path:?}")
        )));
    }
    Ok(())
}

fn parent_of(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

/// Adds folders the zip only implies, and refuses entries beneath a file or
/// symlink.
fn add_parents(entries: &mut BTreeMap<String, Entry>) -> Result<(), PackageError> {
    let paths: Vec<String> = entries.keys().cloned().collect();
    for path in paths {
        let mut current = path.as_str();
        while let Some(parent) = parent_of(current) {
            match entries.get(parent).map(|entry| entry.kind) {
                Some(EntryType::Directory) => {}
                Some(EntryType::Symlink) => {
                    return Err(invalid(text!(
                        "core-gog-package-under-symlink",
                        path,
                        parent
                    )));
                }
                Some(EntryType::File) => {
                    return Err(invalid(text!("core-gog-package-under-file", path, parent)));
                }
                None => {
                    entries.insert(
                        parent.to_owned(),
                        Entry {
                            path: parent.to_owned(),
                            kind: EntryType::Directory,
                            size: 0,
                            target: None,
                            mode: 0o755,
                            index: None,
                        },
                    );
                }
            }
            current = parent;
        }
    }
    Ok(())
}

/// Every symlink must resolve inside the game, following the package's other
/// symlinks the way the kernel would.
fn check_links(entries: &BTreeMap<String, Entry>) -> Result<(), PackageError> {
    let links: BTreeMap<&str, &str> = entries
        .values()
        .filter_map(|entry| Some((entry.path.as_str(), entry.target.as_deref()?)))
        .collect();
    check_link_targets(&links).map_err(|bad| bad.error)
}

/// A refused link, by its path in the game, and why.
#[derive(Debug)]
pub(crate) struct BadLink<'a> {
    pub(crate) path: &'a str,
    pub(crate) error: PackageError,
}

/// Every link, by its path in the game, must resolve inside the game,
/// following the others the way the kernel would.
pub(crate) fn check_link_targets<'a>(
    links: &BTreeMap<&'a str, &'a str>,
) -> Result<(), BadLink<'a>> {
    for (&path, &target) in links {
        let mut resolver = Resolver {
            links,
            active: vec![path],
            hops: 0,
            link: path,
        };
        let base = parent_of(path)
            .map(|parent| parent.split('/').collect())
            .unwrap_or_default();
        resolver
            .walk(base, target)
            .map_err(|error| BadLink { path, error })?;
    }
    Ok(())
}

struct Resolver<'a> {
    links: &'a BTreeMap<&'a str, &'a str>,
    /// Links being expanded right now; meeting one again is a cycle.
    active: Vec<&'a str>,
    hops: usize,
    /// The link being checked, for messages.
    link: &'a str,
}

impl<'a> Resolver<'a> {
    fn walk(
        &mut self,
        mut at: Vec<&'a str>,
        target: &'a str,
    ) -> Result<Vec<&'a str>, PackageError> {
        for part in target.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    if at.pop().is_none() {
                        return Err(invalid(text!("core-gog-package-outside", path = self.link)));
                    }
                }
                name => {
                    at.push(name);
                    let joined = at.join("/");
                    let Some((&key, &next)) = self.links.get_key_value(joined.as_str()) else {
                        continue;
                    };
                    self.hops += 1;
                    if self.active.contains(&key) || self.hops > MAX_LINK_HOPS {
                        return Err(invalid(text!("core-gog-package-loop", path = self.link)));
                    }
                    at.pop();
                    self.active.push(key);
                    at = self.walk(at, next)?;
                    self.active.pop();
                }
            }
        }
        Ok(at)
    }
}

/// Reads a small entry whole, checking its real size against the declared
/// one.
fn read_small(archive: &mut ZipArchive<File>, index: usize, path: &str) -> Result<Vec<u8>> {
    let zipped = archive
        .by_index(index)
        .map_err(|error| unreadable(&error))?;
    let declared = zipped.size();
    if declared > SMALL_LIMIT {
        return Err(invalid(text!("core-gog-package-too-large", path)).into());
    }
    let mut bytes = Vec::new();
    zipped
        .take(declared + 1)
        .read_to_end(&mut bytes)
        .say(|| text!("core-gog-package-read", path))?;
    if bytes.len() as u64 != declared {
        return Err(invalid(text!("core-gog-package-size", path)).into());
    }
    Ok(bytes)
}

/// The split lists the known script reads: just `support/split_files`, or
/// every entry directly in `support/` named `split_files*`, in byte-wise name
/// order like the shell glob.
fn list_paths(entries: &BTreeMap<String, Entry>, flavor: ScriptFlavor) -> Vec<&str> {
    match flavor {
        ScriptFlavor::Single => entries
            .get_key_value(SPLIT_FILES)
            .map(|(path, _)| path.as_str())
            .into_iter()
            .collect(),
        ScriptFlavor::Lists => entries
            .range(SPLIT_FILES.to_owned()..)
            .map(|(path, _)| path.as_str())
            .take_while(|path| path.starts_with(SPLIT_FILES))
            .filter(|path| !path[SPLIT_FILES.len()..].contains('/'))
            .collect(),
    }
}

/// Reads the split lists the way the known script does, plus a last line
/// with no trailing newline.
fn split_files(
    archive: &mut ZipArchive<File>,
    entries: &BTreeMap<String, Entry>,
    flavor: ScriptFlavor,
) -> Result<Vec<Split>> {
    let mut splits = Vec::new();
    let mut claimed = BTreeSet::new();
    // Files already joined, which a later mention leaves alone.
    let mut joined = BTreeSet::new();
    for list_path in list_paths(entries, flavor) {
        let list = &entries[list_path];
        let index = match (list.kind, list.index) {
            (EntryType::File, Some(index)) => index,
            _ => return Err(invalid(text!("core-gog-package-not-file", path = list_path)).into()),
        };
        let bytes = read_small(archive, index, list_path)?;
        let text = String::from_utf8(bytes)
            .map_err(|_| invalid(text!("core-gog-package-list-utf8", list = list_path)))?;
        // The Lists flavor only skips a line when bash would read the same
        // name. `read` strips just spaces and tabs and keeps `\r`, where
        // `trim` and `lines` drop more, so a list whose names could differ
        // is refused rather than skipped.
        if flavor == ScriptFlavor::Lists && text.contains('\r') {
            return Err(invalid(text!("core-gog-package-list-return", list = list_path)).into());
        }
        for line in text.lines() {
            let path = line.trim();
            if flavor == ScriptFlavor::Lists && path != line.trim_matches([' ', '\t']) {
                return Err(invalid(text!(
                    "core-gog-package-list-space",
                    list = list_path,
                    line = format!("{line:?}")
                ))
                .into());
            }
            if path.is_empty() {
                continue;
            }
            check_path(path)?;
            if let Some(entry) = entries.get(path)
                && entry.kind != EntryType::File
            {
                return Err(invalid(text!("core-gog-package-not-file", path)).into());
            }
            // Bash follows a symlinked folder to pieces wineo can't see
            // through, so skipping the file would publish raw pieces.
            if flavor == ScriptFlavor::Lists {
                let mut current = path;
                while let Some(parent) = parent_of(current) {
                    if entries.get(parent).map(|entry| entry.kind) == Some(EntryType::Symlink) {
                        return Err(
                            invalid(text!("core-gog-package-under-symlink", path, parent)).into(),
                        );
                    }
                    current = parent;
                }
            }
            if flavor == ScriptFlavor::Lists && joined.contains(path) {
                continue;
            }
            let (dir, name) = match path.rsplit_once('/') {
                Some((dir, name)) => (Some(dir), name),
                None => (None, path),
            };
            let prefix = format!("{name}.split");
            let mut pieces = Vec::new();
            let mut size = 0;
            for entry in entries.values() {
                let (entry_dir, entry_name) = match entry.path.rsplit_once('/') {
                    Some((dir, name)) => (Some(dir), name),
                    None => (None, entry.path.as_str()),
                };
                if entry_dir != dir || !entry_name.starts_with(&prefix) {
                    continue;
                }
                if entry.kind != EntryType::File {
                    return Err(
                        invalid(text!("core-gog-package-not-file", path = entry.path)).into(),
                    );
                }
                pieces.push(entry.path.clone());
                size = checked_sum([size, entry.size])?;
            }
            if pieces.is_empty() {
                // The script leaves a file with no pieces alone: an earlier
                // install already merged it.
                if flavor == ScriptFlavor::Lists {
                    continue;
                }
                return Err(invalid(text!("core-gog-package-no-pieces", path)).into());
            }
            // BTreeMap order is already byte-wise; sort anyway so it never
            // depends on that.
            pieces.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            if !claimed.insert(path.to_owned()) {
                return Err(invalid(text!("core-gog-package-listed-twice", path)).into());
            }
            for piece in &pieces {
                if !claimed.insert(piece.clone()) {
                    return Err(invalid(text!("core-gog-package-used-twice", path = piece)).into());
                }
            }
            joined.insert(path.to_owned());
            splits.push(Split {
                path: path.to_owned(),
                pieces,
                size,
            });
        }
    }
    Ok(splits)
}

/// What the packages need free on the game folder's filesystem, in terms
/// kept separate so updates can adjust them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpaceNeeded {
    /// Every package's files unpacked into staging.
    pub unpacked: u64,
    /// Assembled split files, written while their pieces still exist.
    pub assembled: u64,
}

impl SpaceNeeded {
    pub fn total(&self) -> u64 {
        self.unpacked.saturating_add(self.assembled)
    }
}

pub fn space_needed(packages: &[&Package]) -> Result<SpaceNeeded, PackageError> {
    let needed = SpaceNeeded {
        unpacked: checked_sum(packages.iter().map(|package| package.unpacked_size()))?,
        assembled: checked_sum(packages.iter().map(|package| package.assembled_size()))?,
    };
    checked_sum([needed.unpacked, needed.assembled])?;
    Ok(needed)
}

/// Refuses when the game folder's filesystem can't hold the packages. A
/// folder a fresh install hasn't created yet is judged by its nearest
/// existing parent.
pub fn check_space(paths: &Paths, folder: &Path, packages: &[&Package]) -> Result<()> {
    check_space_with(paths, folder, space_needed(packages)?, free_space(folder)?)?;
    Ok(())
}

/// The space free to unprivileged users on the filesystem `path` is on, or
/// would be on once created.
pub fn free_space(path: &Path) -> Result<u64> {
    let probe = existing(path);
    let stat =
        rustix::fs::statvfs(probe).say(|| text!("core-gog-package-space-check", path = probe))?;
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
}

/// `path`, or its nearest parent that exists.
pub fn existing(path: &Path) -> &Path {
    let mut current = path;
    while fs::symlink_metadata(current).is_err() {
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    current
}

pub(crate) fn check_space_with(
    paths: &Paths,
    folder: &Path,
    needed: SpaceNeeded,
    free: u64,
) -> Result<(), PackageError> {
    if needed.total() <= free {
        return Ok(());
    }
    let shown = folder.parent().unwrap_or(folder);
    Err(PackageError::NoSpace {
        needed: needed.total(),
        free,
        place: paths
            .contract(shown)
            .unwrap_or_else(|_| shown.display().to_string()),
    })
}

#[cfg(test)]
mod tests;
