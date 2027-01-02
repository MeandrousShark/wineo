//! Removing an environment into a new trash entry.

use std::fs;
use std::io;
use std::path::Path;

use anyhow::Result;
use sha2::{Digest, Sha256};

use crate::cancel::Token;
use crate::config::{self, GlobalConfig};
use crate::desktop;
use crate::environment::{self, Environment};
use crate::error::{Error, Work};
use crate::gog::folder::{self, FolderError};
use crate::operation::{Guard, Locks, Operation};
use crate::paths::{self, Paths};
use crate::prefix;
use crate::runtime::Runtime;
use crate::text::{Message, Say, fail, list, text};

use super::identity::{create_storage, delete_owned, identity, parent, require_seen, sync};
use super::manifest::write_manifest;
use super::markers::{finish_marker, retire_marker, start_marker};
use super::payload::{make_payload, move_out};
use super::{
    Entry, Identity, Intent, Kind, Manifest, Payload, Phase, VERSION, entry_dir, failpoint, info,
    stored,
};

/// Moves owned data into a unique entry. A failure after publication leaves a
/// `removing` record for explicit rollback; it never falls back to deletion.
pub fn remove(paths: &Paths, name: &str, include_prefix: bool) -> Result<Entry> {
    remove_with(paths, name, include_prefix, &Token::new(), |_| {})
}

/// What a removal is doing, for a frontend's status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveEvent {
    /// Wine is still up after a moment. The token can still cancel.
    Waiting,
    /// Everything is read before it moves, which can take minutes. The token
    /// can still cancel. Only for a prefix that had no environment.
    Reading,
    /// Data is moved, after it's read unless `Reading` came first. The token
    /// is no longer checked.
    Moving,
}

pub fn remove_with(
    paths: &Paths,
    name: &str,
    include_prefix: bool,
    token: &Token,
    events: impl FnMut(RemoveEvent),
) -> Result<Entry> {
    remove_with_force(paths, name, include_prefix, false, token, events)
}

/// `remove_with`, but with `force` an environment whose GOG game is
/// mid-update is removed too, leaving the folder's journal in place.
pub fn remove_with_force(
    paths: &Paths,
    name: &str,
    include_prefix: bool,
    force: bool,
    token: &Token,
    events: impl FnMut(RemoveEvent),
) -> Result<Entry> {
    remove_from(paths, name, include_prefix, force, None, token, events)
}

/// What a caller that already holds an environment's locks knows about it.
pub(crate) struct Held<'a> {
    /// Exclusive, for the environment's name and its prefix.
    pub(crate) guard: Guard,
    /// The only folder that may be moved as its prefix.
    pub(crate) prefix: Identity,
    /// Asked at each of these, whether it can go on.
    pub(crate) check: &'a mut dyn FnMut(Before) -> Result<()>,
}

/// Where a removal asks its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Before {
    /// Before waiting for Wine to end.
    Waiting,
    /// Before reading everything that goes along, which can take minutes.
    Reading,
    /// Once everything was read. Nothing has moved yet, and all of it does
    /// after this.
    Moving,
}

pub(crate) fn not_canceled(token: &Token) -> Result<()> {
    if token.is_canceled() {
        return Err(Error::Canceled(Work::Removing).into());
    }
    Ok(())
}

/// `remove_with` for an environment whose locks are `held` since before it
/// had a config, so nothing gets to its prefix in between. The prefix goes
/// along, and only if it's still that one.
pub(crate) fn remove_held(
    paths: &Paths,
    name: &str,
    held: Held<'_>,
    token: &Token,
    events: impl FnMut(RemoveEvent),
) -> Result<Entry> {
    remove_from(paths, name, true, false, Some(held), token, events)
}

fn remove_from(
    paths: &Paths,
    name: &str,
    include_prefix: bool,
    force: bool,
    held: Option<Held<'_>>,
    token: &Token,
    mut events: impl FnMut(RemoveEvent),
) -> Result<Entry> {
    Environment::ensure_exists(paths, name)?;
    let initial = Environment::load(paths, name).ok();
    let initial_prefix = initial
        .as_ref()
        .and_then(|env| env.prefix(paths).ok())
        .filter(|prefix| paths.check_prefix(prefix).is_ok());
    let initial_resolved = initial_prefix.as_deref().map(paths::resolve);
    let locks = Locks::new(paths);
    let (_operation, expected, mut check) = match held {
        Some(Held {
            mut guard,
            prefix,
            check,
        }) => {
            guard.relabel(Operation::Remove)?;
            (guard, Some(prefix), Some(check))
        }
        None => {
            let prefixes: Vec<&Path> = initial_prefix.as_deref().into_iter().collect();
            let guard = locks.acquire(Operation::Remove, name, &prefixes)?;
            (guard, None, None)
        }
    };
    let mut ask = |before| check.as_mut().map_or(Ok(()), |check| check(before));
    // Only a held one can still be stopped once it's being read.
    let never = Token::new();
    let reading = if expected.is_some() { token } else { &never };
    // GOG games live in the host library, so a portable environment of the
    // same name never owns one.
    let gog = if paths.portable_root().is_none() {
        let strict = folder::may_track_game(paths, name);
        folder::lock_owned(paths, name, strict, &|| token.is_canceled())?
    } else {
        Vec::new()
    };
    let _config = locks.config(&paths.environment_config(name))?;
    let _art_config = locks.config(&paths.art_dir(name).join("art.toml"))?;
    Environment::ensure_exists(paths, name)?;
    let current = Environment::load(paths, name).ok();
    let prefix_path = current
        .as_ref()
        .and_then(|env| env.prefix(paths).ok())
        .filter(|prefix| paths.check_prefix(prefix).is_ok());
    if prefix_path.as_deref().map(paths::resolve) != initial_resolved {
        fail!("core-trash-remove-prefix-changed");
    }
    let mut warnings = Vec::new();
    let runtime = Runtime::new(paths, name);
    if runtime.is_running()? {
        fail!("core-trash-remove-running", name);
    }
    match runtime.status() {
        Ok(status) if status.lost => {
            fail!("core-trash-remove-lost", name)
        }
        Err(err) if include_prefix => {
            fail!(
                "core-trash-remove-state-unreadable",
                name,
                error = Message::top_error(&err)
            )
        }
        _ => {}
    }
    runtime.check_resolved(name)?;
    if !force && let Some(journal) = gog.iter().find_map(|(_, state)| state.journal.as_ref()) {
        let name = name.to_owned();
        return Err(match journal.galaxy_install() {
            Some(gog_id) => FolderError::RemoveMidInstall { name, gog_id },
            None => FolderError::RemoveMidUpdate { name },
        }
        .into());
    }
    // Held until the config is gone, so no Epic install, update, or repair
    // can mark the game meanwhile.
    let _epic = if paths.portable_root().is_none() {
        crate::epic::game::lock_for_remove(paths, name, force, &|| token.is_canceled())?
    } else {
        None
    };
    if include_prefix && let Some(env) = &current {
        match &env.config.kind {
            config::Kind::Wine(_) => {}
            config::Kind::Native => fail!("core-trash-remove-no-prefix", name),
            config::Kind::Proxied(_) => return Err(env.config.no_prefix(name).into()),
        }
    }
    if include_prefix && prefix_path.is_none() {
        fail!("core-trash-remove-prefix-unknown", name);
    }
    if include_prefix
        && let Some(raw) = &prefix_path
        && fs::symlink_metadata(raw).is_ok_and(|meta| meta.file_type().is_symlink())
    {
        fail!("core-trash-remove-symlink", path = raw, name);
    }
    let prefix_path = prefix_path.map(|path| paths::resolve(&path));
    if include_prefix && let Some(prefix) = &prefix_path {
        for other in [
            paths.trash_dir(),
            paths.environment_config(name),
            paths.art_dir(name),
            paths.stats_log(name),
        ] {
            if prefix.starts_with(&other) || other.starts_with(prefix) {
                fail!("core-trash-remove-overlaps", path = prefix);
            }
        }
    }
    let prefix_present = prefix_path.as_deref().map(identity).transpose()?.flatten();
    if let Some(expected) = expected {
        let prefix = prefix_path.as_deref();
        require_seen(
            prefix.say(|| text!("core-trash-remove-prefix-unknown", name))?,
            expected,
        )?;
    }
    if include_prefix && let (Some(prefix_path), Some(_)) = (&prefix_path, prefix_present) {
        if !prefix::holds_prefix(prefix_path) {
            fail!("core-trash-remove-not-prefix", path = prefix_path, name);
        }
        let sharing = environment::sharing_prefix(paths, name, prefix_path)?;
        // Registrations in other roots are not globally indexed. Host-wide
        // path locks coordinate active work there, not idle registrations.
        if !sharing.names.is_empty() {
            fail!(
                "core-trash-remove-shared",
                path = prefix_path,
                names = list(&sharing.names, text!("core-list-comma"))
            );
        }
        if !sharing.unreadable.is_empty() {
            fail!(
                "core-trash-remove-sharing-unknown",
                names = list(&sharing.unreadable, text!("core-list-comma")),
                path = prefix_path
            );
        }
        environment::check_nesting(paths, name, prefix_path)?;
        let global =
            GlobalConfig::load_or_default(paths)?.note_with(|warning| warnings.push(warning));
        ask(Before::Waiting)?;
        current
            .as_ref()
            .unwrap()
            .wait_idle_for_remove(paths, &global, token, || events(RemoveEvent::Waiting))?;
    }
    ask(Before::Reading)?;
    not_canceled(token)?;
    let held = expected.is_some();
    events(if held {
        RemoveEvent::Reading
    } else {
        RemoveEvent::Moving
    });
    // Released before the config goes, so a crash in between leaves an
    // environment whose folder has no owner, which claiming heals.
    for (lock, _) in &gog {
        lock.release()?;
    }
    failpoint("gog.after_release")?;
    create_storage(&paths.trash_dir())?;
    let stamp = jiff::Timestamp::now()
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string();
    let (id, dir) = loop {
        let random = tempfile::Builder::new()
            .prefix(".id-")
            .tempfile_in(paths.locks_dir())?;
        let token = Sha256::digest(random.path().as_os_str().as_encoded_bytes());
        let suffix = format!("{:08x}", u32::from_le_bytes(token[..4].try_into()?));
        let id = format!("{stamp}-{suffix}");
        let dir = entry_dir(paths, &id)?;
        match fs::create_dir(&dir) {
            Ok(()) => break (id, dir),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.into()),
        }
    };
    sync(&paths.trash_dir())?;
    let mut payloads = Vec::new();
    let config = paths.environment_config(name);
    let add = |payloads: &mut Vec<Payload>, kind, source: &Path, target: &Path| -> Result<()> {
        if let Some(payload) = make_payload(paths, kind, source, target, reading)? {
            payloads.push(payload);
        }
        Ok(())
    };
    add(
        &mut payloads,
        Kind::Config,
        &config,
        &dir.join("config.toml"),
    )?;
    add(
        &mut payloads,
        Kind::Art,
        &paths.art_dir(name),
        &dir.join("art"),
    )?;
    add(
        &mut payloads,
        Kind::Stats,
        &paths.stats_log(name),
        &dir.join("stats.jsonl"),
    )?;
    let snapshots = prefix_path.as_ref().map(|p| paths.snapshot_root(p, name));
    if include_prefix && let Some(prefix_path) = &prefix_path {
        let container = parent(prefix_path)?.join(".wineo-trash").join(&id);
        add(
            &mut payloads,
            Kind::Prefix,
            prefix_path,
            &container.join("prefix"),
        )?;
        // The move takes only what's noted here, so this is the last look.
        if let Some(expected) = expected
            && !payloads
                .iter()
                .any(|payload| payload.kind == Kind::Prefix && expected.matches(payload.identity))
        {
            fail!("core-trash-identity-changed", path = prefix_path);
        }
        if let Some(snapshots) = &snapshots
            && let Some(snapshot_meta) = identity(snapshots)?
        {
            let snapshot_parent = parent(snapshots)?;
            let prefix_parent = parent(prefix_path)?;
            let prefix_storage =
                identity(prefix_parent)?.say(|| text!("core-trash-remove-mount-unavailable"))?;
            let base =
                if snapshot_meta.mount.is_some() && snapshot_meta.mount == prefix_storage.mount {
                    prefix_parent
                } else {
                    snapshot_parent
                };
            let target = base.join(".wineo-trash").join(&id).join("snapshots");
            add(&mut payloads, Kind::Snapshots, snapshots, &target)?;
        }
    }
    if !payloads.iter().any(|p| p.kind == Kind::Config) {
        fail!("core-trash-remove-config-gone");
    }
    let mut manifest = Manifest {
        version: VERSION,
        id,
        entry_identity: identity(&dir)?.say(|| text!("core-trash-remove-entry-gone"))?,
        name: name.to_owned(),
        removed_at: jiff::Timestamp::now().to_string(),
        include_prefix,
        prefix_present: prefix_path.as_ref().map(|_| prefix_present.is_some()),
        prefix_reference: prefix_path
            .as_deref()
            .map(|p| stored(paths, p))
            .transpose()?,
        prefix_identity: prefix_present,
        phase: Phase::Removing,
        payloads,
        library: crate::library::load(paths).environments.remove(name),
        gog_folders: gog
            .iter()
            .filter(|(_, state)| {
                current
                    .as_ref()
                    .and_then(|env| env.config.gog_id.as_deref())
                    .is_some_and(|gog_id| state.is_game(gog_id))
            })
            .map(|(_, state)| state.folder.clone())
            .collect(),
    };
    ask(Before::Moving)?;
    if held {
        events(RemoveEvent::Moving);
    }
    start_marker(paths, &manifest, Intent::Remove)?;
    write_manifest(paths, &manifest)?;
    failpoint("remove.after_manifest")?;
    for index in 0..manifest.payloads.len() {
        move_out(paths, &mut manifest, index)?;
    }
    let desktop_removed = desktop::remove_all(paths, name)?.len();
    if runtime.dir().exists() {
        delete_owned(runtime.dir())?;
    }
    let import_log = paths.import_log(name);
    if fs::symlink_metadata(&import_log).is_ok() {
        fs::remove_file(&import_log)?;
        sync(parent(&import_log)?)?;
    }
    manifest.phase = Phase::Trashed;
    write_manifest(paths, &manifest)?;
    finish_marker(paths, &manifest)?;
    retire_marker(paths, &manifest)?;
    let mut entry = info(paths, &manifest)?;
    entry.desktop_removed = desktop_removed;
    if let Err(err) = crate::library::remove(paths, name) {
        let error = crate::library_lifecycle::cause(&err);
        warnings.push(text!("core-trash-remove-library", name, error).into());
    }
    entry.warnings = warnings;
    Ok(entry)
}
