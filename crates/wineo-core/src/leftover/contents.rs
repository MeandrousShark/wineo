//! What's in a prefix, for someone deciding whether to give it up.
//!
//! What Windows and Wine put there themselves is known by name, and anything
//! else is shown. Links aren't followed, so other drives aren't measured.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::Result;
use jiff::Timestamp;

use crate::cancel::Token;
use crate::prefix;
use crate::text::{Say, fail, text};
use crate::trash::{self, Part};

use super::shown as clean;

/// Something in a prefix that isn't Windows' own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// As Windows writes it, or inside the prefix's folder when it isn't on
    /// `C:`.
    pub path: String,
    pub size: u64,
}

pub(super) struct Contents {
    pub(super) size: u64,
    /// The largest first.
    pub(super) items: Vec<Item>,
}

/// Measures the prefix in `dir`. Fails when another one is inside it, or the
/// trash can't take part of it.
pub(super) fn measure(dir: &Path, token: &Token) -> Result<Contents> {
    let proton = prefix::is_prefix(&dir.join("pfx"));
    let mut size = 0;
    let mut items: BTreeMap<PathBuf, u64> = BTreeMap::new();
    walk(dir, token, |path, meta| {
        if meta.is_dir() {
            return Ok(());
        }
        size += meta.len();
        let folder = path.parent().unwrap_or(path);
        if path.file_name() == Some(OsStr::new("system.reg"))
            && ![Path::new(""), Path::new("pfx")].contains(&folder)
        {
            let inside = clean(dir.join(folder));
            fail!("core-leftover-holds-another", path = clean(dir), inside);
        }
        if meta.is_file()
            && let Some(item) = item(path, proton)
        {
            *items.entry(item).or_default() += meta.len();
        }
        Ok(())
    })?;
    let mut items: Vec<Item> = items
        .into_iter()
        .map(|(path, size)| Item {
            path: shown(&path),
            size,
        })
        .collect();
    items.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    Ok(Contents { size, items })
}

/// Fails when the trash can't take everything in `dir`.
pub(super) fn check(dir: &Path, token: &Token) -> Result<()> {
    walk(dir, token, |_, _| Ok(()))
}

/// Something that's different once anything in `dir` was changed, added, or
/// removed.
pub(super) fn stamp(dir: &Path, token: &Token) -> Result<u64> {
    let mut stamp = 0_u64;
    walk(dir, token, |path, meta| {
        let mut hash = DefaultHasher::new();
        (path, meta.dev(), meta.ino(), meta.len()).hash(&mut hash);
        (meta.mtime(), meta.mtime_nsec()).hash(&mut hash);
        (meta.ctime(), meta.ctime_nsec()).hash(&mut hash);
        stamp = stamp.wrapping_add(hash.finish());
        Ok(())
    })?;
    Ok(stamp)
}

/// Hands `dir` and everything in it to `seen`, by its path in there. Fails at
/// what the trash couldn't read later.
fn walk(
    dir: &Path,
    token: &Token,
    mut seen: impl FnMut(&Path, &fs::Metadata) -> Result<()>,
) -> Result<()> {
    let mut left = vec![dir.to_owned()];
    while let Some(path) = left.pop() {
        trash::not_canceled(token)?;
        let meta =
            fs::symlink_metadata(&path).say(|| text!("core-files-inspect", path = clean(&path)))?;
        let part =
            trash::part(&path, &meta).say(|| text!("core-files-read", path = clean(&path)))?;
        match part {
            Some(Part::Folder(inside)) => left.extend(inside),
            Some(Part::File(_) | Part::Link(_)) => {}
            None => fail!("core-leftover-unsupported", path = clean(&path)),
        }
        seen(path.strip_prefix(dir).unwrap_or(&path), &meta)?;
    }
    Ok(())
}

/// When Windows last changed something: it writes its registry out whenever a
/// program changed it, and at the latest as the last one ends.
pub(super) fn last_change(dir: &Path) -> Option<Timestamp> {
    [dir.to_owned(), dir.join("pfx")]
        .iter()
        .flat_map(|dir| ["system.reg", "user.reg", "userdef.reg"].map(|file| dir.join(file)))
        .filter_map(|file| fs::metadata(file).ok()?.modified().ok())
        .max()
        .and_then(|time| Timestamp::try_from(time).ok())
}

/// What Wine, winetricks, and Proton keep beside `drive_c`.
const BESIDE: [&str; 11] = [
    "system.reg",
    "user.reg",
    "userdef.reg",
    ".update-timestamp",
    ".windows-serial",
    "winetricks.log",
    "pfx.lock",
    "version",
    "config_info",
    "tracked_files",
    "creation_sync_guard",
];

/// What Windows and Wine themselves keep in a `Microsoft` folder. Microsoft's
/// games have theirs beside them.
const MICROSOFT: [&str; 27] = [
    "assistance",
    "clr_v2.0",
    "clr_v2.0_32",
    "clr_v4.0",
    "clr_v4.0_32",
    "credentials",
    "crypto",
    "cryptneturlcache",
    "device stage",
    "drm",
    "feeds",
    "feeds cache",
    "input method",
    "inputmethod",
    "internet explorer",
    "media player",
    "netframework",
    "network",
    "protect",
    "search",
    "systemcertificates",
    "user account pictures",
    "vault",
    "windows",
    "windows media",
    "windows nt",
    "windows sidebar",
];

/// What the file at `path` in the prefix is part of, or None for Windows' own.
fn item(path: &Path, proton: bool) -> Option<PathBuf> {
    let parts: Vec<&OsStr> = path.iter().collect();
    let names: Vec<String> = parts
        .iter()
        .map(|part| part.to_string_lossy().to_lowercase())
        .collect();
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    let start = usize::from(proton && names[0] == "pfx");
    names.drain(..start);
    let microsoft = |name, depth| (!MICROSOFT.contains(&name)).then_some(depth);
    // How much of the path names the whole thing.
    let depth = match names[..] {
        ["drive_c", "windows", ..] => return None,
        ["drive_c", "openxr" | "vrclient", _, ..] if proton => return None,
        [
            "drive_c",
            "program files" | "program files (x86)",
            "common files" | "internet explorer" | "windows media player" | "windows nt",
            _,
            ..,
        ] => return None,
        // Proton's stand-in for Steam, unless games or saves were put there.
        ["drive_c", _, "steam", "steamapps" | "userdata", _, ..] if proton => 4,
        [
            "drive_c",
            "program files" | "program files (x86)",
            "steam",
            _,
            ..,
        ] if proton => {
            return None;
        }
        ["drive_c", "programdata", "microsoft", name, ..] => microsoft(name, 4)?,
        ["drive_c", "users", _, "temp", _, ..] => return None,
        [
            "drive_c",
            "users",
            _,
            "appdata",
            "local" | "locallow" | "roaming",
            "microsoft",
            name,
            ..,
        ] => microsoft(name, 7)?,
        [
            "drive_c",
            "users",
            _,
            "appdata",
            "local" | "locallow" | "roaming",
            "temp",
            _,
            ..,
        ] => return None,
        [
            "drive_c",
            "users",
            _,
            "application data",
            "microsoft",
            name,
            ..,
        ] => microsoft(name, 6)?,
        [
            "drive_c",
            "users",
            _,
            "local settings",
            "temp" | "history" | "temporary internet files",
            _,
            ..,
        ] => {
            return None;
        }
        [
            "drive_c",
            "users",
            _,
            "local settings",
            "application data",
            "microsoft",
            name,
            ..,
        ] => microsoft(name, 7)?,
        ["drive_c", "users", _, "appdata" | "local settings", ..] => 6,
        ["drive_c", "users", _, "application data", ..] => 5,
        ["drive_c", "users", ..] => 4,
        [
            "drive_c",
            "program files" | "program files (x86)" | "programdata",
            ..,
        ] => 3,
        ["drive_c", ..] => 2,
        [name] if BESIDE.contains(&name) => return None,
        _ => 1,
    };
    Some(parts.iter().take(start + depth).collect())
}

fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    let on_c = text.strip_prefix("pfx/").unwrap_or(&text);
    let text = match on_c.get(.."drive_c/".len()) {
        Some(start) if start.eq_ignore_ascii_case("drive_c/") => {
            format!("C:\\{}", on_c[start.len()..].replace('/', "\\"))
        }
        _ => text.into_owned(),
    };
    clean(text)
}
