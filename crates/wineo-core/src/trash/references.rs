//! What the trash still needs outside it: the prefixes and GOG games its
//! entries name, for the checks that look for things nothing uses.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::config::EnvironmentConfig;
use crate::files;
use crate::gog::folder::{self, FolderState};
use crate::paths::Paths;

use super::markers::{marker_dir, marker_matches, marker_paths, markers};
use super::{Kind, Manifest, Phase, entry_dir, raw_entries, read_manifest, resolved};

/// What one trash entry names. Every path in it is compared, so none has to
/// be told apart by what it's for.
pub(crate) struct Reference {
    pub(crate) id: String,
    pub(crate) name: String,
    /// The whole record, for comparing every path in it.
    pub(crate) record: serde_json::Value,
    /// Where its prefix was, and where it's kept now.
    pub(crate) prefixes: Vec<PathBuf>,
    /// Its saved config, which alone says a native or Steam game from one
    /// whose config is broken. None for work begun in another root.
    pub(crate) config: Option<(PathBuf, String)>,
    /// Its prefix is in the trash too, so it has to be there.
    pub(crate) moved: bool,
    /// Its prefix was there when it was removed, or it has play history.
    pub(crate) built: bool,
    gog_folders: Vec<PathBuf>,
}

/// The entry or file that keeps the trash from being read whole.
#[derive(Debug)]
pub(crate) enum Unknown {
    Unreadable(PathBuf),
    /// A removal, restore, or prune that's going on or never finished.
    Unfinished(PathBuf),
}

/// Where the trash or its unfinished work would be, when that can't be told.
/// Reading it would find no entries.
pub(crate) fn out_of_reach(paths: &Paths) -> Option<PathBuf> {
    [marker_dir(paths), paths.trash_dir()]
        .into_iter()
        .find(|dir| files::cant_tell(dir))
}

/// What every entry names, or the first one that can't say.
pub(crate) fn references(paths: &Paths) -> Result<Vec<Reference>, Unknown> {
    let mut found = Vec::new();
    let unreadable = |path: &Path| Unknown::Unreadable(path.to_owned());
    if let Some(dir) = out_of_reach(paths) {
        return Err(unreadable(&dir));
    }
    for (path, marker) in markers(paths).map_err(|_| unreadable(&marker_dir(paths)))? {
        if marker_matches(paths, &marker).map_err(|_| unreadable(&path))? {
            return Err(Unknown::Unfinished(path));
        }
        let mut prefixes = marker_paths(paths, &marker).map_err(|_| unreadable(&path))?;
        if let Some(original) = &marker.manifest.prefix_reference {
            prefixes.push(marker.root.join(original));
        }
        found.push(reference(&marker.manifest, prefixes, None).ok_or_else(|| unreadable(&path))?);
    }
    let root = paths.trash_dir();
    for id in raw_entries(paths).map_err(|_| unreadable(&root))? {
        let dir = entry_dir(paths, &id).map_err(|_| unreadable(&root))?;
        let manifest = read_manifest(paths, &id).map_err(|_| unreadable(&dir))?;
        if manifest.phase != Phase::Trashed {
            return Err(Unknown::Unfinished(dir));
        }
        let kept = |kind: Kind| {
            manifest
                .payloads
                .iter()
                .find(|payload| payload.kind == kind)
                .map(|payload| resolved(paths, &payload.retained))
                .transpose()
                .map_err(|_| unreadable(&dir))
        };
        let config = kept(Kind::Config)?.ok_or_else(|| unreadable(&dir))?;
        let text = fs::read_to_string(&config).map_err(|_| unreadable(&config))?;
        let mut prefixes: Vec<PathBuf> = kept(Kind::Prefix)?.into_iter().collect();
        if let Some(original) = &manifest.prefix_reference {
            prefixes.push(resolved(paths, original).map_err(|_| unreadable(&dir))?);
        }
        found.push(
            reference(&manifest, prefixes, Some((config, text))).ok_or_else(|| unreadable(&dir))?,
        );
    }
    Ok(found)
}

fn reference(
    manifest: &Manifest,
    prefixes: Vec<PathBuf>,
    config: Option<(PathBuf, String)>,
) -> Option<Reference> {
    let has = |kind: Kind| manifest.payloads.iter().any(|payload| payload.kind == kind);
    Some(Reference {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        record: serde_json::to_value(manifest).ok()?,
        prefixes,
        config,
        moved: has(Kind::Prefix),
        built: has(Kind::Stats) || manifest.prefix_present == Some(true),
        gog_folders: manifest.gog_folders.clone(),
    })
}

/// The GOG records a restore would claim again, so nothing clears them while
/// their entry is in the trash.
pub(crate) struct GogClaims {
    entries: Vec<(String, Vec<PathBuf>, Option<String>)>,
}

impl GogClaims {
    /// Fails when any entry can't be read, since it could be the one that
    /// claims a record.
    pub(crate) fn read(paths: &Paths) -> Result<Self, Unknown> {
        let entries = references(paths)?
            .into_iter()
            .map(|entry| {
                let gog_id = match &entry.config {
                    Some((path, text)) => {
                        EnvironmentConfig::parse(path, text)
                            .map_err(|_| Unknown::Unreadable(path.clone()))?
                            .gog_id
                    }
                    None => None,
                };
                Ok((entry.name, entry.gog_folders, gog_id))
            })
            .collect::<Result<_, Unknown>>()?;
        Ok(Self { entries })
    }

    /// Whether an entry was the folder's owner, released the folder, or is
    /// the same game.
    pub(crate) fn claims(&self, state: &FolderState) -> bool {
        self.entries.iter().any(|(name, folders, gog_id)| {
            state.owner.as_ref() == Some(name)
                || folders.contains(&state.folder)
                || gog_id.as_deref().is_some_and(|id| state.is_game(id))
        })
    }

    /// `claims` for side files, which only have the folder's key.
    pub(crate) fn claims_key(&self, key: &str) -> bool {
        self.entries
            .iter()
            .any(|(_, folders, _)| folders.iter().any(|folder| folder::key(folder) == key))
    }
}
