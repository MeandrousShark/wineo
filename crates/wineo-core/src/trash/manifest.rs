//! Durable manifest writes and the checks every manifest read passes.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::config::{self, EnvironmentConfig};
use crate::name;
use crate::paths::{self, Paths};
use crate::text::{Message, Say, Text, fail, text};

use super::digest::digest_matches;
use super::identity::{identity, parent, sync};
use super::markers::path_overlap;
use super::payload::retained_identity;
use super::{
    Kind, MANIFEST, Manifest, Phase, Step, VERSION, entry_dir, matches_identity, resolved,
};

pub(super) fn write_manifest(paths: &Paths, manifest: &Manifest) -> Result<()> {
    let dir = entry_dir(paths, &manifest.id)?;
    let text = toml::to_string_pretty(manifest)?;
    // Keep an interrupted temporary manifest outside the entry so its
    // presence cannot obstruct final entry cleanup after recovery.
    let mut temporary = tempfile::Builder::new()
        .prefix(".wineo-manifest-")
        .tempfile_in(paths.trash_dir())?;
    temporary.write_all(text.as_bytes())?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(dir.join(MANIFEST))
        .map_err(|err| err.error)?;
    sync(&dir)?;
    sync(&paths.trash_dir())
}

// Batch callers are tested by how many manifests one batch reads.
#[cfg(any(test, feature = "test-support"))]
thread_local! { static MANIFEST_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// Manifest reads on this thread since the last call.
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub fn take_manifest_reads() -> usize {
    MANIFEST_READS.with(|reads| reads.replace(0))
}

/// A trash entry whose manifest fails its checks. When the manifest parses
/// and names a valid environment, only that environment is blocked; otherwise
/// nothing says whose it is, so it blocks every environment.
#[derive(Debug)]
pub struct Unverifiable {
    pub id: String,
    pub dir: PathBuf,
    /// The environment it blocks, or None for every environment.
    pub blocks: Option<String>,
    pub reason: Message,
    pub(super) manifest: Option<Box<Manifest>>,
}

impl fmt::Display for Unverifiable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for Unverifiable {}

impl Unverifiable {
    pub(crate) fn text(&self) -> Text {
        let (path, reason) = (&self.dir, &self.reason);
        match &self.blocks {
            Some(name) => text!("core-trash-unreadable", path, reason, name),
            None => text!("core-trash-unreadable-all", path, reason),
        }
    }

    /// Who this entry blocks, as a message would say it.
    pub fn scope(&self) -> &str {
        self.blocks.as_deref().unwrap_or("every environment")
    }

    /// Whether this entry stops `name`, or work on `affected`, from going
    /// ahead. Its phase isn't trusted, so every path it records counts.
    pub(super) fn applies(&self, paths: &Paths, name: &str, affected: &[&Path]) -> bool {
        let (Some(blocked), Some(manifest)) = (&self.blocks, &self.manifest) else {
            return true;
        };
        blocked == name
            || manifest
                .payloads
                .iter()
                .flat_map(|payload| [&payload.original, &payload.retained])
                .filter_map(|value| resolved(paths, value).ok())
                .any(|location| {
                    affected
                        .iter()
                        .any(|candidate| path_overlap(candidate, &location))
                })
    }
}

pub(super) fn read_manifest(paths: &Paths, id: &str) -> Result<Manifest> {
    #[cfg(any(test, feature = "test-support"))]
    MANIFEST_READS.with(|reads| reads.set(reads.get() + 1));
    identity(&paths.trash_dir())?.say(|| text!("core-trash-storage-unavailable"))?;
    let dir = entry_dir(paths, id)?;
    // A missing entry is a wrong ID, not a damaged one.
    let meta = fs::symlink_metadata(&dir)?;
    let unverifiable = |blocks, reason, manifest| Unverifiable {
        id: id.to_owned(),
        dir: dir.clone(),
        blocks,
        reason,
        manifest,
    };
    let manifest = match parse_manifest(&meta, &dir) {
        Ok(manifest) => manifest,
        Err(reason) => return Err(unverifiable(None, reason, None).into()),
    };
    if !name::is_valid(&manifest.name) {
        let reason = text!("core-trash-name-invalid", name = manifest.name).into();
        return Err(unverifiable(None, reason, Some(Box::new(manifest))).into());
    }
    if !name_consistent(paths, &manifest) {
        let reason = text!("core-trash-name-mismatch", name = manifest.name).into();
        return Err(unverifiable(None, reason, Some(Box::new(manifest))).into());
    }
    match verify_manifest(paths, id, &dir, &manifest) {
        Ok(()) => Ok(manifest),
        Err(err) => Err(unverifiable(
            Some(manifest.name.clone()),
            Message::of(&err),
            Some(Box::new(manifest)),
        )
        .into()),
    }
}

fn parse_manifest(meta: &fs::Metadata, dir: &Path) -> Result<Manifest, Message> {
    let file = MANIFEST;
    if !meta.file_type().is_dir() {
        fail!("core-trash-not-folder");
    }
    let unreadable = |err: io::Error| {
        let error = Message::top_error(&err);
        text!("core-trash-manifest-unreadable", file, error)
    };
    let path = dir.join(MANIFEST);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_file() => {}
        Ok(_) => fail!("core-trash-manifest-not-file", file),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            fail!("core-trash-manifest-missing", file)
        }
        Err(err) => return Err(unreadable(err).into()),
    }
    let text = fs::read_to_string(&path).map_err(unreadable)?;
    toml::from_str(&text).map_err(|err| {
        let error = Text::plain(err.message());
        text!("core-trash-manifest-invalid", file, error).into()
    })
}

/// Whether every payload starts out where its kind lives for the manifest's
/// name. Only then is the name trusted to say whom a damaged entry blocks.
fn name_consistent(paths: &Paths, manifest: &Manifest) -> bool {
    let name = &manifest.name;
    let prefix = manifest
        .prefix_reference
        .as_deref()
        .and_then(|reference| resolved(paths, reference).ok());
    manifest
        .payloads
        .iter()
        .any(|payload| payload.kind == Kind::Config)
        && manifest.payloads.iter().all(|payload| {
            let expected = match payload.kind {
                Kind::Config => Some(paths.environment_config(name)),
                Kind::Art => Some(paths.art_dir(name)),
                Kind::Stats => Some(paths.stats_log(name)),
                Kind::Prefix => prefix.clone(),
                Kind::Snapshots => prefix
                    .as_ref()
                    .map(|prefix| paths.snapshot_root(prefix, name)),
            };
            expected.is_some_and(|expected| {
                resolved(paths, &payload.original).is_ok_and(|original| original == expected)
            })
        })
}

/// Everything a parsed manifest must satisfy. Errors are short reasons; the
/// caller says which entry they belong to.
fn verify_manifest(paths: &Paths, id: &str, dir: &Path, manifest: &Manifest) -> Result<()> {
    if manifest.version != VERSION {
        fail!("core-trash-version-unsupported", version = manifest.version);
    }
    if manifest.id != id {
        fail!("core-trash-id-mismatch", id = manifest.id);
    }
    if !matches_identity(identity(dir)?, manifest.entry_identity) {
        fail!("core-trash-folder-changed");
    }
    if manifest.removed_at.parse::<jiff::Timestamp>().is_err() {
        fail!("core-trash-time-unreadable", time = manifest.removed_at);
    }
    let mut seen = std::collections::HashSet::new();
    for payload in &manifest.payloads {
        let original = resolved(paths, &payload.original)?;
        let retained = resolved(paths, &payload.retained)?;
        if !seen.insert(payload.kind as u8) || original == retained {
            fail!("core-trash-payload-invalid", kind = payload.kind.key());
        }
        if payload.copied_identity.is_some()
            && (matches!(payload.kind, Kind::Prefix | Kind::Snapshots)
                || payload.source_parent.mount == payload.destination_parent.mount)
        {
            fail!("core-trash-payload-copied", kind = payload.kind.key());
        }
        let expected = match payload.kind {
            Kind::Config => paths.environment_config(&manifest.name),
            Kind::Art => paths.art_dir(&manifest.name),
            Kind::Stats => paths.stats_log(&manifest.name),
            Kind::Prefix => {
                let reference = manifest
                    .prefix_reference
                    .as_deref()
                    .say(|| text!("core-trash-prefix-reference-missing"))?;
                resolved(paths, reference)?
            }
            Kind::Snapshots => {
                let reference = manifest
                    .prefix_reference
                    .as_deref()
                    .say(|| text!("core-trash-prefix-reference-missing"))?;
                paths.snapshot_root(&resolved(paths, reference)?, &manifest.name)
            }
        };
        if original != expected
            || !retained.starts_with(paths.trash_dir())
                && !matches!(payload.kind, Kind::Prefix | Kind::Snapshots)
        {
            fail!("core-trash-payload-unrelated", path = original);
        }
        for (stage, destination) in [
            (&payload.out_stage, &retained),
            (&payload.return_stage, &original),
        ] {
            if let Some(stage) = stage {
                let location = resolved(paths, &stage.location)?;
                let staging_parent = if destination.parent() == Some(dir) {
                    parent(dir)?
                } else {
                    parent(destination)?
                };
                if location.parent() != Some(staging_parent)
                    || !location
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(".wineo-stage-"))
                {
                    fail!("core-trash-stage-unsafe", path = location);
                }
            }
        }
        if matches!(payload.kind, Kind::Prefix | Kind::Snapshots) {
            let valid = if payload.kind == Kind::Prefix {
                retained
                    == parent(&expected)?
                        .join(".wineo-trash")
                        .join(id)
                        .join("prefix")
            } else {
                let snapshots_parent = parent(&expected)?;
                let prefix = resolved(paths, manifest.prefix_reference.as_deref().unwrap())?;
                let prefix_parent = parent(&prefix)?;
                [prefix_parent, snapshots_parent]
                    .into_iter()
                    .any(|base| retained == base.join(".wineo-trash").join(id).join("snapshots"))
            };
            if !valid {
                fail!("core-trash-retained-unrelated", path = retained);
            }
        } else if retained
            != entry_dir(paths, id)?.join(match payload.kind {
                Kind::Config => "config.toml",
                Kind::Art => "art",
                Kind::Stats => "stats.jsonl",
                _ => unreachable!(),
            })
        {
            fail!("core-trash-retained-unrelated", path = retained);
        }
    }
    if !seen.contains(&(Kind::Config as u8)) {
        fail!("core-trash-config-missing");
    }
    if seen.contains(&(Kind::Prefix as u8)) && !manifest.include_prefix
        || seen.contains(&(Kind::Snapshots as u8)) && !manifest.include_prefix
        || seen.contains(&(Kind::Prefix as u8)) && manifest.prefix_present != Some(true)
    {
        fail!("core-trash-prefix-inconsistent");
    }
    if let Some(reference) = &manifest.prefix_reference {
        let config = manifest
            .payloads
            .iter()
            .find(|payload| payload.kind == Kind::Config)
            .unwrap();
        let source = resolved(paths, &config.original)?;
        let retained = resolved(paths, &config.retained)?;
        let current = identity(&source)?;
        let saved = identity(&retained)?;
        let bytes = if matches_identity(current, config.identity) {
            Some(fs::read(&source)?)
        } else if matches_identity(saved, retained_identity(config))
            && digest_matches(&retained, &config.digest)?
        {
            Some(fs::read(&retained)?)
        } else if config
            .returned_identity
            .is_some_and(|returned| matches_identity(current, returned))
            || saved.is_none() && matches_identity(current, retained_identity(config))
        {
            // A returned copy may still be partial. Recovery validates it
            // before changing either side; the config is only parsed once it
            // is complete.
            if digest_matches(&source, &config.digest)? {
                Some(fs::read(&source)?)
            } else {
                None
            }
        } else if matches!(manifest.phase, Phase::Pruning | Phase::Removing)
            && matches!(config.step, Step::Deleting | Step::Deleted)
        {
            None
        } else {
            fail!("core-trash-config-unavailable");
        };
        if let Some(bytes) = bytes {
            let text = String::from_utf8(bytes)?;
            let parsed = EnvironmentConfig::parse(&source, &text)?;
            let actual = match &parsed.kind {
                config::Kind::Wine(wine) => wine,
                config::Kind::Native => fail!("core-trash-prefix-native"),
                config::Kind::Proxied(_) => fail!("core-trash-prefix-proxied"),
            };
            if paths::resolve(&paths.config_path(&actual.prefix)?) != resolved(paths, reference)? {
                fail!("core-trash-prefix-differs");
            }
        }
    }
    Ok(())
}
