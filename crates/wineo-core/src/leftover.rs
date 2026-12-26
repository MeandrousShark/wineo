//! Prefixes in wineo's own folder that nothing uses any more.
//!
//! A wrong yes here can cost someone their saves, so everything that names a
//! prefix counts, however it's written, and anything that can't be read makes
//! the answer "can't tell" rather than "nothing". Only the default prefix
//! folder is looked at. This only reads.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{EnvironmentConfig, GlobalConfig};
use crate::crossover::bottle;
use crate::desktop::{self, Entry};
use crate::epic;
use crate::gog::folder;
use crate::library;
use crate::name;
use crate::paths::{self, Paths, SNAPSHOTS};
use crate::prefix;
use crate::runtime::{RunStatus, Runtime};
use crate::templates;
use crate::trash::{self, Identity, Unknown};
use crate::winpath;

mod mention;

use mention::Mentions;

/// A prefix nothing names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    /// In the default prefix folder, not resolved.
    pub path: PathBuf,
    /// The folder that was looked at, for telling it from another one put in
    /// its place since.
    pub identity: Identity,
    /// Something `wineo rm` would have cleared is still there, so its config
    /// went some other way.
    pub config_missing: bool,
}

impl Leftover {
    /// The folder's name, which is always UTF-8.
    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
    }
}

/// Why nothing can be called a leftover: what's at `path` could name one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: PathBuf,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// It can't be read, or isn't what it should be.
    Unreadable,
    /// Trash or snapshot work there is going on, or never finished.
    Unfinished,
    /// The prefix folder is a link to somewhere else.
    Linked,
    /// The folder the configs are in is gone.
    Missing,
}

impl Why {
    /// Picks its sentence in a message.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Unfinished => "unfinished",
            Self::Linked => "linked",
            Self::Missing => "missing",
        }
    }
}

/// The prefixes in the default prefix folder that nothing uses, sorted, or
/// why that can't be told. With `only`, just the folder of that name, looked
/// at in full, so it can be asked again while holding that prefix's locks.
pub fn find(paths: &Paths, only: Option<&str>) -> Result<Vec<Leftover>, Skipped> {
    scan(paths, only, None).found
}

/// `find`, with the names whose left behind state has to stay.
pub(crate) struct Scan {
    pub(crate) found: Result<Vec<Leftover>, Skipped>,
    kept: Kept,
}

enum Kept {
    Names(BTreeSet<String>),
    /// The prefix folder can't be listed, so any name could have a prefix.
    All,
}

impl Scan {
    /// Whether what's left behind under `name` is a sign that a prefix still
    /// there lost its config. Clearing it would make the next check take the
    /// prefix for one that was removed on purpose.
    pub(crate) fn keeps(&self, name: &str) -> bool {
        match &self.kept {
            Kept::Names(names) => names.contains(name),
            Kept::All => true,
        }
    }
}

/// A prefix in the folder, and what was found out about it.
struct Candidate {
    name: String,
    path: PathBuf,
    real: PathBuf,
    /// An environment, template, the global config, or the trash names it.
    named: bool,
    /// Work or a store's record names it.
    busy: bool,
    config_missing: bool,
}

#[derive(Clone, Copy)]
enum By {
    Name,
    Work,
}

struct Search<'a> {
    paths: &'a Paths,
    mentions: Mentions,
    candidates: Vec<Candidate>,
    /// The first thing that couldn't be read.
    skipped: Option<Skipped>,
    /// Names besides a prefix's own whose saved state points to it.
    pointing: Vec<(usize, String)>,
}

/// `entries` are the desktop entries, for a caller that has read them.
pub(crate) fn scan(paths: &Paths, only: Option<&str>, entries: Option<&[Entry]>) -> Scan {
    let mut search = Search {
        paths,
        mentions: Mentions::new(paths),
        candidates: Vec::new(),
        skipped: None,
        pointing: Vec::new(),
    };
    if !search.list(only) {
        let skipped = search
            .skipped
            .expect("a folder that can't be listed says so");
        return Scan {
            found: Err(skipped),
            kept: Kept::All,
        };
    }
    if !search.candidates.is_empty() {
        search.trash();
        #[cfg(test)]
        run_before_configs();
        search.configs();
        search.unfinished_restores();
        search.stores();
        search.saved_state();
        search.signs(entries);
        // An environment on its way into the trash while this looked was in
        // neither place, unless the trash is read on both sides of the configs.
        if search.candidates.iter().any(Candidate::open) {
            search.trash();
        }
    }
    search.finish()
}

impl Candidate {
    fn open(&self) -> bool {
        !self.named && !self.busy
    }
}

impl Search<'_> {
    fn skip(&mut self, path: &Path, why: Why) {
        self.skipped.get_or_insert_with(|| Skipped {
            path: path.to_owned(),
            why,
        });
    }

    fn unreadable(&mut self, path: &Path) {
        self.skip(path, Why::Unreadable);
    }

    /// Lists the prefixes. False when the folder can't be read.
    fn list(&mut self, only: Option<&str>) -> bool {
        let root = self.paths.default_prefix_root();
        match fs::symlink_metadata(&root) {
            Ok(meta) if meta.file_type().is_symlink() => self.skip(&root, Why::Linked),
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => return true,
            Err(_) => {
                self.unreadable(&root);
                return false;
            }
        }
        let entries = match fs::read_dir(&root).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
            Ok(entries) => entries,
            Err(_) => {
                self.skip(&root, Why::Unreadable);
                return false;
            }
        };
        for entry in entries {
            // No config could name one that isn't UTF-8, so nothing could be
            // said for sure about it.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || only.is_some_and(|only| only != name) {
                continue;
            }
            let path = entry.path();
            let is_prefix = entry
                .file_type()
                .and_then(|kind| Ok(kind.is_dir() && is_prefix(&path)?));
            match is_prefix {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) => self.unreadable(&path),
            }
            self.candidates.push(Candidate {
                real: paths::resolve(&path),
                name,
                path,
                named: false,
                busy: false,
                config_missing: false,
            });
        }
        self.candidates.sort_by(|a, b| a.name.cmp(&b.name));
        true
    }

    fn mark(&mut self, by: By, hits: Vec<usize>) {
        for index in hits {
            let candidate = &mut self.candidates[index];
            match by {
                By::Name => candidate.named = true,
                By::Work => candidate.busy = true,
            }
        }
    }

    /// The candidates `text` names. `prefix` is what its Windows paths are
    /// in, when that's known.
    fn text_hits(&self, text: &str, prefix: Option<&Path>) -> Vec<usize> {
        let mut places = Vec::new();
        if let Some(prefix) = prefix
            && let Some(path) = winpath::to_unix_lenient(prefix, text)
        {
            places.push(paths::resolve(&path));
        }
        let mention = self.mentions.read(text);
        places.extend(mention.places());
        self.hits(|candidate| {
            places
                .iter()
                .any(|place| place.starts_with(&candidate.real))
                || mention.names(&candidate.name, &candidate.real)
        })
    }

    /// The candidates `path` is, is inside of, or is around.
    fn place_hits(&self, path: &Path) -> Vec<usize> {
        let place = paths::resolve(path);
        self.hits(|candidate| {
            place.starts_with(&candidate.real) || candidate.real.starts_with(&place)
        })
    }

    fn hits(&self, hit: impl Fn(&Candidate) -> bool) -> Vec<usize> {
        (0..self.candidates.len())
            .filter(|index| hit(&self.candidates[*index]))
            .collect()
    }

    fn values(&mut self, by: By, value: &serde_json::Value, prefix: Option<&Path>) {
        let mut texts = Vec::new();
        collect_text(value, &mut texts);
        for text in texts {
            let hits = self.text_hits(text, prefix);
            self.mark(by, hits);
        }
    }

    /// A prefix something uses, with what its drives and user folders link to.
    fn used_prefix(&mut self, dir: &Path) {
        let hits = self.place_hits(dir);
        self.mark(By::Name, hits);
        for root in [dir.to_owned(), dir.join("pfx")] {
            self.links(&root, 0);
            self.links(&root.join("dosdevices"), 0);
            self.links(&root.join("drive_c"), 0);
            // As deep as `users/me/AppData/Local/Game`.
            self.links(&root.join("drive_c/users"), 3);
        }
    }

    fn links(&mut self, dir: &Path, depth: usize) {
        let entries = match fs::read_dir(dir).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
            Ok(entries) => entries,
            Err(err) if is_absent(&err) => return,
            Err(_) => return self.unreadable(dir),
        };
        for entry in entries {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                self.unreadable(&path);
                continue;
            };
            if kind.is_symlink() {
                let mut places = vec![paths::resolve(&path)];
                // `resolve` doesn't follow a link to something missing.
                if let Ok(target) = fs::read_link(&path) {
                    places.push(paths::resolve(&dir.join(target)));
                }
                let hits = self.hits(|candidate| {
                    places
                        .iter()
                        .any(|place| place.starts_with(&candidate.real))
                });
                self.mark(By::Name, hits);
            } else if kind.is_dir() && depth > 0 {
                self.links(&path, depth - 1);
            }
        }
    }

    fn configs(&mut self) {
        let global = self.paths.global_config();
        match fs::read_to_string(&global) {
            Ok(text) => {
                self.config_text(&text, None);
                if GlobalConfig::parse(&global, &text).is_err() {
                    self.unreadable(&global);
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound && !is_link(&global) => {}
            Err(_) => self.unreadable(&global),
        }
        let dir = self.paths.templates_dir();
        self.config_dir(&dir, true, |search, path, text| {
            search.config_text(text, None);
            templates::parse(path, text).is_ok()
        });
        let dir = self.paths.environments_dir();
        if !dir.exists() {
            self.skip(&dir, Why::Missing);
        }
        self.config_dir(&dir, true, |search, path, text| {
            search.environment_config(path, text)
        });
    }

    /// Hands every config in `dir` to `read`, which says whether it reads as
    /// one. Whatever else is beside them only counts for what it names.
    fn config_dir(&mut self, dir: &Path, configs: bool, read: fn(&mut Self, &Path, &str) -> bool) {
        let entries = match fs::read_dir(dir).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return,
            Err(_) => return self.unreadable(dir),
        };
        for entry in entries {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                self.unreadable(&path);
                continue;
            };
            if kind.is_dir() {
                // Configs someone set aside. A dotted folder is a tool's own,
                // like `.git`.
                if !entry.file_name().to_string_lossy().starts_with('.') {
                    self.config_dir(&path, false, read);
                }
                continue;
            }
            // A pipe or a socket holds nothing, and reading one can wait
            // forever.
            match fs::metadata(&path) {
                Ok(meta) if meta.is_file() => {}
                Ok(_) => continue,
                Err(_) => {
                    self.unreadable(&path);
                    continue;
                }
            }
            let Ok(bytes) = fs::read(&path) else {
                self.unreadable(&path);
                continue;
            };
            let is_config = configs
                && path.extension() == Some(OsStr::new("toml"))
                && path
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .is_some_and(name::is_valid);
            let text = String::from_utf8_lossy(&bytes);
            if !is_config {
                self.set_aside(&text);
            } else if std::str::from_utf8(&bytes).is_err() || !read(self, &path, &text) {
                self.unreadable(&path);
            }
        }
    }

    /// Searches a config's text as TOML gives it back, or as it's written
    /// when it isn't TOML.
    fn config_text(&mut self, text: &str, prefix: Option<&Path>) -> Option<serde_json::Value> {
        match toml::from_str::<serde_json::Value>(text) {
            Ok(value) => {
                self.values(By::Name, &value, prefix);
                Some(value)
            }
            Err(_) => {
                let hits = self.text_hits(text, None);
                self.mark(By::Name, hits);
                None
            }
        }
    }

    fn set_aside(&mut self, text: &str) {
        let value = self.config_text(text, None);
        if let Some(prefix) = value
            .as_ref()
            .and_then(|value| value.get("prefix")?.as_str())
            && let Ok(prefix) = self.paths.config_path(prefix)
        {
            self.used_prefix(&prefix);
        }
    }

    /// False for a config that can't say which prefix it uses.
    fn environment_config(&mut self, path: &Path, text: &str) -> bool {
        let Ok(config) = EnvironmentConfig::parse(path, text) else {
            self.config_text(text, None);
            return false;
        };
        let Some(wine) = config.wine() else {
            self.config_text(text, None);
            return true;
        };
        // Relative to wherever wineo is run from, which could be anywhere.
        let known =
            self.paths.portable_root().is_some() || self.paths.expand(&wine.prefix).is_absolute();
        let Some(dir) = self.paths.config_path(&wine.prefix).ok().filter(|_| known) else {
            self.config_text(text, None);
            return false;
        };
        self.used_prefix(&dir);
        let inner = prefix::wine_prefix_in(&dir).unwrap_or(dir);
        self.config_text(text, Some(&inner));
        true
    }

    fn trash(&mut self) {
        let entries = match trash::references(self.paths) {
            Ok(entries) => entries,
            Err(Unknown::Unreadable(path)) => return self.unreadable(&path),
            Err(Unknown::Unfinished(path)) => return self.skip(&path, Why::Unfinished),
        };
        for entry in entries {
            self.values(By::Name, &entry.record, None);
            for prefix in &entry.prefixes {
                self.used_prefix(prefix);
            }
            if let Some((path, text)) = &entry.config
                && !self.environment_config(path, text)
            {
                self.unreadable(path);
            }
        }
    }

    /// Snapshot restores that never finished. Each names its prefix and holds
    /// the config from before it.
    fn unfinished_restores(&mut self) {
        let portable = self.paths.portable_root().is_some();
        let dir = if portable {
            self.paths.default_prefix_root().join(SNAPSHOTS)
        } else {
            self.paths.locks_dir()
        };
        let entries = match fs::read_dir(&dir).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
            Ok(entries) => entries,
            Err(err) if is_absent(&err) => return,
            Err(_) => return self.unreadable(&dir),
        };
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let name = if portable {
                name
            } else {
                let Some(name) = name
                    .strip_prefix("snapshot-restore-")
                    .and_then(|name| name.strip_suffix("-restore.json"))
                else {
                    continue;
                };
                name.to_owned()
            };
            let marker = self.paths.restore_marker(&name);
            let text = match fs::read_to_string(&marker) {
                Ok(text) => text,
                Err(err) if is_absent(&err) => continue,
                Err(_) => {
                    self.unreadable(&marker);
                    continue;
                }
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                self.unreadable(&marker);
                continue;
            };
            self.values(By::Work, &value, None);
            let hits = self.hits(|candidate| candidate.name == name);
            self.mark(By::Work, hits);
        }
    }

    /// GOG and Epic games, which live in the host library whatever the root.
    fn stores(&mut self) {
        match folder::list(self.paths) {
            Ok(states) => {
                for (path, state) in states {
                    let Ok(state) = state else {
                        self.unreadable(&path);
                        continue;
                    };
                    let hits = self.place_hits(&state.folder);
                    self.mark(By::Work, hits);
                    let Some(owner) = &state.owner else { continue };
                    if self.paths.portable_root().is_some() || self.has_config(owner) {
                        continue;
                    }
                    let hits = self.hits(|candidate| candidate.name == *owner);
                    // Work begun for a config that isn't written yet is
                    // finished by installing again. Otherwise `wineo rm`
                    // would have released the folder.
                    if state.journal.is_some() {
                        self.mark(By::Work, hits);
                    } else {
                        for index in hits {
                            self.candidates[index].config_missing = true;
                        }
                    }
                }
            }
            Err(_) => self.unreadable(&self.paths.gog_folders_dir()),
        }
        match epic::game::list(self.paths) {
            Ok(records) => {
                for (path, record) in records {
                    match record {
                        Ok(record) => {
                            let hits = self.place_hits(&record.folder);
                            self.mark(By::Work, hits);
                        }
                        Err(_) => self.unreadable(&path),
                    }
                }
            }
            Err(_) => self.unreadable(&self.paths.epic_games_dir()),
        }
    }

    fn has_config(&self, name: &str) -> bool {
        is_there(&self.paths.environment_config(name))
    }

    /// Runs and installers, by the prefix they recorded. One that's going, or
    /// that never said it ended, still uses it. A finished run doesn't,
    /// unless its environment has no config, which `wineo rm` never leaves.
    fn saved_state(&mut self) {
        let dir = self.paths.runtime_dir("x");
        let dir = dir.parent().expect("a state dir has a parent").to_owned();
        let entries = match fs::read_dir(&dir).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
            Ok(entries) => entries,
            Err(err) if is_absent(&err) => return,
            Err(_) => return self.unreadable(&dir),
        };
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !entry.path().is_dir() {
                continue;
            }
            let lost = !self.has_config(&name);
            let own = self.hits(|candidate| lost && candidate.name == name);
            let runtime = Runtime::at(entry.path());
            let (Ok(run), Ok(operation)) = (runtime.read_state(), runtime.read_operation()) else {
                self.unreadable(&entry.path());
                continue;
            };
            if let Some(operation) = operation {
                let hits = self.place_hits(&operation.prefix);
                self.point(lost, &hits, &name);
                self.mark(By::Work, hits);
                self.mark(By::Work, own.clone());
            }
            let Some(run) = run else { continue };
            let hits = run
                .prefix
                .as_deref()
                .map(|prefix| self.place_hits(prefix))
                .unwrap_or_default();
            self.point(lost, &hits, &name);
            if run.status == RunStatus::Running {
                self.mark(By::Work, hits);
                self.mark(By::Work, own);
                // Its overrides can name one too.
                match serde_json::to_value(&run) {
                    Ok(value) => self.values(By::Work, &value, None),
                    Err(_) => self.unreadable(&entry.path()),
                }
            } else if lost {
                for index in hits {
                    self.candidates[index].config_missing = true;
                }
            }
        }
    }

    fn point(&mut self, lost: bool, hits: &[usize], name: &str) {
        if lost {
            self.pointing
                .extend(hits.iter().map(|index| (*index, name.to_owned())));
        }
    }

    /// What `wineo rm` clears, still there under a prefix's own name.
    fn signs(&mut self, entries: Option<&[Entry]>) {
        let library = library::inspect(self.paths);
        if library.unreadable.is_some() {
            self.unreadable(&self.paths.library_file());
        }
        let read = match entries {
            None if desktop::supported(self.paths).is_ok() => desktop::list(self.paths),
            _ => Ok(Vec::new()),
        };
        if read.is_err() {
            self.unreadable(&self.paths.applications_dir());
        }
        let read = read.unwrap_or_default();
        let entries = entries.unwrap_or(&read);
        for index in 0..self.candidates.len() {
            let name = &self.candidates[index].name;
            // They're that environment's own, wherever its prefix is.
            if self.has_config(name) {
                continue;
            }
            let left = is_there(&self.paths.runtime_dir(name))
                || is_there(&self.paths.stats_log(name))
                || is_there(&self.paths.art_dir(name))
                || library.entries.contains(name)
                || entries.iter().any(|entry| entry.environment == *name);
            self.candidates[index].config_missing |= left;
        }
    }

    fn finish(mut self) -> Scan {
        let mut kept = BTreeSet::new();
        for candidate in self.candidates.iter().filter(|candidate| !candidate.named) {
            kept.insert(candidate.name.clone());
        }
        for (index, name) in std::mem::take(&mut self.pointing) {
            if !self.candidates[index].named {
                kept.insert(name);
            }
        }
        let mut found = Vec::new();
        let mut unclear = false;
        let open: Vec<Candidate> = std::mem::take(&mut self.candidates)
            .into_iter()
            .filter(Candidate::open)
            .collect();
        for candidate in open {
            match Identity::of(&candidate.path) {
                Ok(Some(identity)) => found.push(Leftover {
                    path: candidate.path,
                    identity,
                    config_missing: candidate.config_missing,
                }),
                // Moved away since it was listed.
                Ok(None) => {}
                Err(_) => {
                    self.unreadable(&candidate.path);
                    unclear = true;
                }
            }
        }
        // Something unreadable is no matter when every prefix is spoken for.
        let found = match self.skipped {
            Some(skipped) if unclear || !found.is_empty() => Err(skipped),
            _ => Ok(found),
        };
        Scan {
            found,
            kept: Kept::Names(kept),
        }
    }
}

/// Whether `dir` is a Wine or Proton prefix. Anything CrossOver made is left
/// out, also the kinds of bottle Linux's Wine can use.
fn is_prefix(dir: &Path) -> io::Result<bool> {
    let has = |file: PathBuf| match fs::metadata(&file) {
        Ok(meta) => Ok(meta.is_file()),
        Err(err) if is_absent(&err) => Ok(false),
        Err(err) => Err(err),
    };
    let pfx = dir.join("pfx");
    if has(dir.join(bottle::CONF))? || has(pfx.join(bottle::CONF))? {
        return Ok(false);
    }
    Ok(has(dir.join("system.reg"))? || has(pfx.join("system.reg"))?)
}

fn is_absent(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// Whether anything is at `path`. What can't be looked at counts.
fn is_there(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(err) if is_absent(&err))
}

fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_symlink())
}

/// Every string in `value`, its keys included.
fn collect_text<'a>(value: &'a serde_json::Value, found: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::String(text) => found.push(text),
        serde_json::Value::Array(items) => {
            for item in items {
                collect_text(item, found);
            }
        }
        serde_json::Value::Object(items) => {
            for (key, item) in items {
                found.push(key);
                collect_text(item, found);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
thread_local! {
    static BEFORE_CONFIGS: std::cell::Cell<Option<fn()>> = const { std::cell::Cell::new(None) };
}

/// Runs `hook` once, between the next scan's reads of the trash and of the
/// configs.
#[cfg(test)]
fn before_configs(hook: fn()) {
    BEFORE_CONFIGS.set(Some(hook));
}

#[cfg(test)]
fn run_before_configs() {
    if let Some(hook) = BEFORE_CONFIGS.take() {
        hook();
    }
}

#[cfg(test)]
mod tests;
