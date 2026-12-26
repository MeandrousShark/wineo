//! The name a prefix gets on its way to the trash.
//!
//! Removing an environment takes everything along that's kept under its name,
//! so the name has to be one nothing else is under, or another game's state,
//! art, or snapshots would go too.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::desktop;
use crate::files::is_gone;
use crate::gog::folder;
use crate::library;
use crate::name;
use crate::paths::{Paths, SNAPSHOTS};
use crate::snapshot;
use crate::text::{Say, text};
use crate::trash;

use super::{Place, shown};

/// Longer ones leave too little of a file name for what's put around them.
const LONGEST: usize = 200;

/// The highest number that's put after a name. So many taken ones say that
/// something else is wrong.
const MOST: u32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Naming {
    pub(super) name: String,
    /// The folder of this prefix's snapshots, which goes along.
    pub(super) snapshots: Option<PathBuf>,
    /// The labels of those.
    pub(super) labels: Vec<String>,
    /// Folders with some of this prefix's snapshots, which stay.
    pub(super) staying: Vec<PathBuf>,
}

/// Picks the name for the prefix at `path`: that of its snapshots when nothing
/// else is under it, and otherwise a free one like its folder's.
pub(super) fn choose(paths: &Paths, path: &Path) -> Result<Naming> {
    let taken = Taken::read(paths)?;
    let folder = path.file_name().unwrap_or_default().to_string_lossy();
    let mut own = Vec::new();
    let mut staying = Vec::new();
    for (name, at) in snapshot_folders(path)? {
        match snapshots_in(paths, &at, &name, &Place::of(path)) {
            Found::Only(labels) => own.push((name, at, labels)),
            Found::Some => staying.push(at),
            Found::Unreadable if name == folder => staying.push(at),
            Found::Unreadable | Found::None => {}
        }
    }
    if let [(name, _, _)] = &own[..]
        && taken.is_free(name)
        && let Some((name, at, labels)) = own.pop()
    {
        return Ok(Naming {
            name,
            snapshots: Some(at),
            labels,
            staying,
        });
    }
    staying.extend(own.into_iter().map(|(_, at, _)| at));
    staying.sort();
    let base = if name::is_valid(&folder) && folder.len() <= LONGEST {
        folder.into_owned()
    } else {
        let name = name::from_title(&folder);
        if name.is_empty() {
            "prefix".to_owned()
        } else {
            name
        }
    };
    let numbered = |number| {
        let end = format!("-{number}");
        let start = base.floor_char_boundary(LONGEST - end.len());
        format!("{}{end}", &base[..start])
    };
    let name = std::iter::once(base.clone())
        .chain((2..=MOST).map(numbered))
        .find(|name| taken.is_free(name) && has_no_snapshots(&paths.snapshot_root(path, name)))
        .say(|| text!("core-leftover-no-name", path = shown(path)))?;
    Ok(Naming {
        name,
        snapshots: None,
        labels: Vec::new(),
        staying,
    })
}

/// The names something is kept under, besides what has a path of its own.
struct Taken<'a> {
    paths: &'a Paths,
    names: BTreeSet<String>,
}

impl<'a> Taken<'a> {
    fn read(paths: &'a Paths) -> Result<Self> {
        let mut names: BTreeSet<String> = library::inspect(paths).entries.into_iter().collect();
        names.extend(trash::list(paths)?.into_iter().map(|entry| entry.name));
        names.extend(
            trash::pending_entries(paths)?
                .into_iter()
                .map(|entry| entry.name),
        );
        names.extend(
            desktop::list(paths)?
                .into_iter()
                .map(|entry| entry.environment),
        );
        for (_, state) in folder::list(paths)? {
            names.extend(state?.owner);
        }
        Ok(Self { paths, names })
    }

    /// Whether nothing at all is under `name`. What can't be looked at may be
    /// something.
    fn is_free(&self, name: &str) -> bool {
        let paths = self.paths;
        name::is_valid(name)
            && name.len() <= LONGEST
            && !self.names.contains(name)
            && [
                paths.environment_config(name),
                paths.runtime_dir(name),
                paths.stats_log(name),
                paths.art_dir(name),
                paths.import_log(name),
                paths.restore_marker(name),
            ]
            .iter()
            .all(|path| is_gone(path))
    }
}

/// An empty one is only what the last snapshot deleted left behind.
fn has_no_snapshots(dir: &Path) -> bool {
    let real = fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir());
    is_gone(dir) || real && crate::prefix::is_empty_dir(dir)
}

/// The folders of snapshots beside the prefix at `path`, by environment.
fn snapshot_folders(path: &Path) -> Result<Vec<(String, PathBuf)>> {
    let dir = path.parent().unwrap_or(path).join(SNAPSHOTS);
    if is_gone(&dir) {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(&dir)
        .and_then(Iterator::collect::<io::Result<Vec<_>>>)
        .say(|| text!("core-files-read", path = shown(&dir)))?;
    let mut folders: Vec<_> = entries
        .into_iter()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .collect();
    folders.sort();
    Ok(folders)
}

enum Found {
    /// This prefix's, and nothing else.
    Only(Vec<String>),
    /// This prefix's, beside something else.
    Some,
    None,
    /// None are known to be this prefix's, but not everything could be read.
    Unreadable,
}

fn snapshots_in(paths: &Paths, dir: &Path, name: &str, prefix: &Place) -> Found {
    let entries = fs::read_dir(dir).and_then(Iterator::collect::<io::Result<Vec<_>>>);
    let Ok(entries) = entries else {
        return Found::Unreadable;
    };
    let mut labels = Vec::new();
    let (mut others, mut unreadable) = (false, false);
    for entry in entries {
        match snapshot::taken_of(paths, &entry.path(), name) {
            Ok(of) if Place::of(&of).is(prefix) => {
                labels.push(entry.file_name().to_string_lossy().into_owned());
            }
            Ok(_) => others = true,
            Err(_) => unreadable = true,
        }
    }
    labels.sort();
    match (labels.is_empty(), others || unreadable) {
        (false, false) => Found::Only(labels),
        (false, true) => Found::Some,
        (true, _) if unreadable => Found::Unreadable,
        (true, _) => Found::None,
    }
}
