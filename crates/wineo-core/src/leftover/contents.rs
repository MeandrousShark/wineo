//! What's in a prefix, for someone deciding whether to give it up.
//!
//! What Windows and Wine put there themselves is known by name, and anything
//! else is shown. Links aren't followed, so other drives aren't measured.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use jiff::Timestamp;

use crate::cancel::Token;
use crate::error::{Error, Work};
use crate::prefix;
use crate::text::{Say, fail, text};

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

/// Measures the prefix in `dir`. Fails when another one is inside it, or part
/// of it can't be read.
pub(super) fn measure(dir: &Path, token: &Token) -> Result<Contents> {
    let proton = prefix::is_prefix(&dir.join("pfx"));
    let mut size = 0;
    let mut items: BTreeMap<PathBuf, u64> = BTreeMap::new();
    let mut left = vec![PathBuf::new()];
    while let Some(folder) = left.pop() {
        let at = dir.join(&folder);
        for entry in fs::read_dir(&at).say(|| text!("core-files-read", path = at))? {
            if token.is_canceled() {
                return Err(Error::Canceled(Work::Removing).into());
            }
            let entry = entry.say(|| text!("core-files-read", path = at))?;
            let path = folder.join(entry.file_name());
            let whole = entry.path();
            let meta =
                fs::symlink_metadata(&whole).say(|| text!("core-files-inspect", path = whole))?;
            if meta.is_dir() {
                left.push(path);
                continue;
            }
            size += meta.len();
            if entry.file_name() == "system.reg"
                && ![Path::new(""), Path::new("pfx")].contains(&&*folder)
            {
                fail!("core-leftover-holds-another", path = dir, inside = at);
            }
            if meta.is_file()
                && let Some(item) = item(&path, proton)
            {
                *items.entry(item).or_default() += meta.len();
            }
        }
    }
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
        // Proton's stand-in for Steam, unless games were put there.
        ["drive_c", _, "steam", "steamapps", _, ..] if proton => 4,
        [
            "drive_c",
            "program files" | "program files (x86)",
            "steam",
            _,
            ..,
        ] if proton => {
            return None;
        }
        ["drive_c", "programdata", "microsoft", _, ..] => return None,
        ["drive_c", "users", _, "temp", _, ..] => return None,
        [
            "drive_c",
            "users",
            _,
            "appdata",
            "local" | "locallow" | "roaming",
            "microsoft" | "temp",
            _,
            ..,
        ] => {
            return None;
        }
        [
            "drive_c",
            "users",
            _,
            "application data",
            "microsoft",
            _,
            ..,
        ] => return None,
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
            _,
            ..,
        ] => {
            return None;
        }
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
    // A name can hold what would move a terminal's cursor.
    text.chars()
        .map(|char| if char.is_control() { '?' } else { char })
        .collect()
}
