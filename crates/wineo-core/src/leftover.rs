//! Prefixes in wineo's own folder that nothing uses any more.
//!
//! A wrong yes here can cost someone their saves, so everything that names a
//! prefix counts, however it's written, and anything that can't be read makes
//! the answer "can't tell" rather than "nothing". Only the default prefix
//! folder is looked at. This only reads.

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::slice;

use crate::config::{EnvironmentConfig, GlobalConfig};
use crate::crossover::bottle;
use crate::desktop::{self, Entry};
use crate::epic;
use crate::files::{cant_tell, is_gone, is_nowhere};
use crate::gog::folder;
use crate::import;
use crate::library;
use crate::name;
use crate::paths::{self, Paths, SNAPSHOTS};
use crate::prefix;
use crate::runtime::{RunStatus, Runtime};
use crate::templates;
use crate::trash::{self, Identity, Unknown};

mod contents;
mod mention;
mod naming;
mod removal;
mod running;

pub use contents::Item;
use mention::{Names, pieces, whole_path};
pub use removal::{Left, Review, Stopped, move_or_stop, move_to_trash, review};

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

    /// Whether moving it to the trash is offered. With its config lost it was
    /// never given up, and moving it would take a prefix inside along.
    pub fn can_move(&self) -> bool {
        !self.config_missing && !import::holds_other_prefixes(&self.path)
    }
}

/// Why nothing can be called a leftover: what's at `path` could name one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: PathBuf,
    pub why: Why,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// It can't be read, or isn't what it should be.
    Unreadable,
    /// Trash or snapshot work there is going on, or never finished.
    Unfinished,
    /// The prefix folder is a link to somewhere else.
    Linked,
    /// The folder the configs are in is gone.
    Missing,
    /// The prefix this environment uses isn't there, and may be on a disk
    /// that isn't mounted.
    Unplugged { environment: String },
    /// The same for a trash entry's.
    UnpluggedTrash { environment: String, id: String },
}

/// The prefixes in the default prefix folder that nothing uses, sorted, or
/// why that can't be told. With `only`, just the folder of that name, looked
/// at in full, so it can be asked again while holding that prefix's locks.
pub fn find(paths: &Paths, only: Option<&str>) -> Result<Vec<Leftover>, Skipped> {
    scan(paths, only, None).found
}

/// `find` for just the folder `only`, as if the environment `own`, which the
/// caller made for it, had no config.
fn find_beside(paths: &Paths, only: &str, own: &str) -> Result<Vec<Leftover>, Skipped> {
    let own = paths.environment_config(own);
    scan_beside(paths, Some(only), None, Some(own)).found
}

/// `text` for a terminal, whose cursor a name with control characters in it
/// could move.
pub fn shown(text: impl AsRef<OsStr>) -> String {
    text.as_ref()
        .to_string_lossy()
        .chars()
        .map(|char| if char.is_control() { '?' } else { char })
        .collect()
}

/// `find`, with the names whose left behind state has to stay.
pub(crate) struct Scan {
    pub(crate) found: Result<Vec<Leftover>, Skipped>,
    kept: Kept,
}

enum Kept {
    Names(BTreeSet<String>),
    /// The prefix folder or the saved state can't be listed, so any name could
    /// have a prefix.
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
    place: Place,
    /// It's an environment's own prefix.
    owned: bool,
    /// An environment, template, the global config, or the trash names it.
    named: bool,
    /// Work or a store's record names it.
    busy: bool,
    config_missing: bool,
}

/// Where a path leads. The same folder can have more than one path, by a bind
/// mount or on a filesystem that ignores case, so what's there counts as well.
struct Place {
    real: PathBuf,
    /// The device and inode of `real` and of every folder it's in, as far as
    /// they exist.
    ids: Vec<(u64, u64)>,
    exists: bool,
}

impl Place {
    fn of(path: &Path) -> Self {
        let real = follow(path);
        let mut found = real.ancestors().map(fs::metadata);
        // One look says both, since it can be made or removed in between.
        let own = found.next().and_then(Result::ok);
        let exists = own.is_some();
        let ids = own
            .into_iter()
            .chain(found.flatten())
            .map(|meta| (meta.dev(), meta.ino()))
            .collect();
        Self { exists, real, ids }
    }

    /// Whether this is `other` or somewhere inside it.
    fn is_in(&self, other: &Self) -> bool {
        self.real.starts_with(&other.real) || other.exists && self.ids.contains(&other.ids[0])
    }

    fn is(&self, other: &Self) -> bool {
        self.is_in(other) && other.is_in(self)
    }
}

/// `paths::resolve`, also through links to something missing.
fn follow(path: &Path) -> PathBuf {
    let mut path = paths::resolve(path);
    // As many as Linux follows.
    for _ in 0..40 {
        let Some((link, target)) = path
            .ancestors()
            .find_map(|link| Some((link, fs::read_link(link).ok()?)))
        else {
            break;
        };
        let rest = path.strip_prefix(link).unwrap_or(Path::new(""));
        let to = link.parent().unwrap_or(link).join(target).join(rest);
        path = paths::resolve(&to);
    }
    path
}

/// Whether the `pfx` of a trashed prefix can be passed over: it's a link to
/// the full path the prefix was at, so what it led to is the prefix itself, and
/// nothing else goes through it. It leads nowhere after the move, and what goes
/// through it can't be followed anymore. `text` is the prefix's config.
fn is_loop(kept: &Path, was: &Path, text: &str) -> bool {
    let pfx = kept.join("pfx");
    let resolved = paths::resolve(was);
    // A relative link could have led to anything else, even if it would lead to
    // `was` from here.
    let is_own =
        fs::read_link(&pfx).is_ok_and(|to| to.is_absolute() && (to == was || to == resolved));
    let Ok(config) = toml::from_str::<serde_json::Value>(text) else {
        return false;
    };
    if !is_own || !is_gone(was) || texts(&config).iter().any(|(_, text)| names_pfx(text)) {
        return false;
    }
    let mut dirs = vec![kept.to_owned()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir).and_then(Iterator::collect::<io::Result<Vec<_>>>)
        else {
            return false;
        };
        for entry in entries {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => dirs.push(path),
                Ok(kind) if kind.is_symlink() && path != pfx => {
                    let Ok(to) = fs::read_link(&path) else {
                        return false;
                    };
                    if names_pfx(&to.to_string_lossy()) || follow(&path).starts_with(&resolved) {
                        return false;
                    }
                }
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    }
    true
}

fn names_pfx(text: &str) -> bool {
    text.to_ascii_lowercase().contains("pfx")
}

#[derive(Clone, Copy)]
enum By {
    Name,
    Work,
}

struct Search<'a> {
    paths: &'a Paths,
    /// A config that's left out.
    own: Option<PathBuf>,
    names: Names,
    /// Files and folders beside the configs, still to be searched.
    aside: VecDeque<PathBuf>,
    /// The folders already looked in for them, by device and inode.
    folders: HashSet<(u64, u64)>,
    /// The prefix folder.
    root: Place,
    candidates: Vec<Candidate>,
    /// The first thing that couldn't be read.
    skipped: Option<Skipped>,
    /// Where the prefix of the config being read was, and is now, when it's in
    /// the trash too.
    moved: Option<(PathBuf, PathBuf)>,
    /// Names besides a prefix's own whose saved state points to it.
    pointing: Vec<(usize, String)>,
    /// Names whose saved state can't be read, so it could point to any, and
    /// whether there can be more of them.
    unknown: BTreeSet<String>,
    all_unknown: bool,
}

/// `entries` are the desktop entries, for a caller that has read them.
pub(crate) fn scan(paths: &Paths, only: Option<&str>, entries: Option<&[Entry]>) -> Scan {
    scan_beside(paths, only, entries, None)
}

fn scan_beside(
    paths: &Paths,
    only: Option<&str>,
    entries: Option<&[Entry]>,
    own: Option<PathBuf>,
) -> Scan {
    let mut search = Search {
        paths,
        own,
        names: Names::default(),
        aside: VecDeque::new(),
        folders: HashSet::new(),
        root: Place::of(&paths.default_prefix_root()),
        candidates: Vec::new(),
        skipped: None,
        moved: None,
        pointing: Vec::new(),
        unknown: BTreeSet::new(),
        all_unknown: false,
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
        run(&BEFORE_CONFIGS);
        search.configs();
        search.unfinished_restores();
        search.stores();
        search.saved_state();
        search.signs(entries);
        #[cfg(test)]
        run(&AFTER_CONFIGS);
        // An environment on its way into the trash while this looked was in
        // neither place, unless the trash is read on both sides of the configs.
        if search.candidates.iter().any(Candidate::open) {
            search.trash();
        }
    }
    search.finish()
}

/// How much is read beside the configs. A link there can lead to all of
/// someone's files, and past any of these it can't be told what they name.
const MOST_FOLDERS: usize = 1000;
const MOST_IN_FILE: u64 = 256 << 10;
const MOST_IN_ALL: u64 = 16 << 20;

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
            Err(_) if is_gone(&root) => return true,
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
                place: Place::of(&path),
                name,
                path,
                owned: false,
                named: false,
                busy: false,
                config_missing: false,
            });
        }
        self.candidates.sort_by(|a, b| a.name.cmp(&b.name));
        self.names = Names::new(self.candidates.iter().map(|candidate| &*candidate.name));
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

    /// `Place::of`, for a path that has to be looked at to know.
    fn place(&mut self, path: &Path) -> Place {
        if let Err(err) = path.metadata()
            && !is_nowhere(&err)
        {
            self.unreadable(path);
        }
        Place::of(path)
    }

    /// Everything in `dir`, and nothing when it isn't there.
    fn entries(&mut self, dir: &Path) -> Vec<fs::DirEntry> {
        self.read_entries(dir).unwrap_or_default()
    }

    /// `entries`, or None when it can't be read.
    fn read_entries(&mut self, dir: &Path) -> Option<Vec<fs::DirEntry>> {
        match fs::read_dir(dir).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
            Ok(entries) => Some(entries),
            Err(err) if is_nowhere(&err) && is_gone(dir) => Some(Vec::new()),
            Err(_) => {
                self.unreadable(dir);
                None
            }
        }
    }

    /// Whether anything is at `path`. A link to something missing, or what
    /// can't be looked at, can't be told.
    fn is_there(&mut self, path: &Path) -> bool {
        if cant_tell(path) {
            self.unreadable(path);
        }
        path.exists()
    }

    /// The candidates `text` names, as the value of `key`. `prefix` is what
    /// its Windows paths are in, when that's known.
    fn text_hits(&mut self, key: &str, text: &str, prefix: Option<&Path>) -> Vec<usize> {
        let mut hits = Vec::new();
        if let Some(path) = whole_path(self.paths, key, text, prefix) {
            hits = self.inside_hits(&path);
            let moved = self.moved.as_ref();
            let now = moved.and_then(|(was, now)| Some(now.join(path.strip_prefix(was).ok()?)));
            if let Some(now) = &now {
                hits.extend(self.inside_hits(now));
            }
            // One that isn't there may as well be a whole command.
            if now.unwrap_or(path).exists() {
                return hits;
            }
        }
        for piece in pieces(text) {
            if let Some(path) = whole_path(self.paths, key, &piece, prefix) {
                hits.extend(self.inside_hits(&path));
            }
        }
        hits.extend(self.names.find(text));
        hits
    }

    /// The candidates `path` is, or is inside of.
    fn inside_hits(&mut self, path: &Path) -> Vec<usize> {
        let place = self.place(path);
        self.hits(|candidate| place.is_in(&candidate.place))
    }

    /// The candidates `path` is, is inside of, or is around.
    fn place_hits(&mut self, path: &Path) -> Vec<usize> {
        let place = self.place(path);
        self.hits(|candidate| place.is_in(&candidate.place) || candidate.place.is_in(&place))
    }

    fn hits(&self, hit: impl Fn(&Candidate) -> bool) -> Vec<usize> {
        (0..self.candidates.len())
            .filter(|index| hit(&self.candidates[*index]))
            .collect()
    }

    fn values(&mut self, by: By, value: &serde_json::Value, prefix: Option<&Path>) {
        for (key, text) in texts(value) {
            let hits = self.text_hits(key, text, prefix);
            self.mark(by, hits);
        }
    }

    /// A prefix something uses, with what its drives and user folders link to.
    fn used_prefix(&mut self, dir: &Path) {
        self.used_prefix_in(&[dir.to_owned(), dir.join("pfx")]);
    }

    /// `used_prefix`, for the prefix at the first of `roots`, looking in each.
    fn used_prefix_in(&mut self, roots: &[PathBuf]) {
        let hits = self.place_hits(&roots[0]);
        self.mark(By::Name, hits);
        for root in roots {
            self.links(root, 0);
            self.links(&root.join("dosdevices"), 0);
            self.links(&root.join("drive_c"), 0);
            // As deep as `users/me/AppData/Local/Maker/Game`.
            self.links(&root.join("drive_c/users"), 4);
        }
    }

    /// A used prefix that isn't there can be on a disk that isn't mounted,
    /// with links into another. When the folder it goes in holds other things
    /// and nothing says it was ever `built`, it just wasn't. An empty one, or an
    /// empty prefix, can be where a disk goes, as for `prefix::build_plan`.
    fn missing_prefix(&mut self, dir: &Path, built: bool, why: Why) {
        if is_built(dir) {
            return;
        }
        let parent = dir.parent().unwrap_or(dir);
        // The prefix folder is there and was just listed, so what isn't in it
        // was deleted. A mount point would still be.
        let around = Place::of(parent);
        if is_gone(dir) && around.is(&self.root) {
            return;
        }
        let unplugged = fs::read_dir(parent).is_err()
            || prefix::is_empty_dir(parent) && !around.is_in(&self.root)
            || prefix::is_empty_dir(dir) && !Place::of(dir).is_in(&self.root);
        if built || unplugged {
            self.skip(dir, why);
        }
    }

    fn links(&mut self, dir: &Path, depth: usize) {
        for entry in self.entries(dir) {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                self.unreadable(&path);
                continue;
            };
            if kind.is_symlink() {
                let hits = self.inside_hits(&path);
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
            Err(_) if is_gone(&global) => {}
            Err(_) => self.unreadable(&global),
        }
        let dir = self.paths.templates_dir();
        self.config_dir(&dir, |search, path, text| {
            search.config_text(text, None);
            templates::parse(path, text).is_ok()
        });
        let dir = self.paths.environments_dir();
        if !dir.exists() {
            self.skip(&dir, Why::Missing);
        }
        self.config_dir(&dir, |search, path, text| {
            let Some(prefix) = search.environment_config(path, text, None) else {
                return false;
            };
            if let Some(dir) = prefix {
                search.own_prefix(path, &dir);
            }
            true
        });
        self.set_aside();
    }

    /// Hands every config in `dir` to `read`, which says whether it reads as
    /// one. Whatever else is there is kept for `set_aside`.
    fn config_dir(&mut self, dir: &Path, read: fn(&mut Self, &Path, &str) -> bool) {
        if let Ok(meta) = dir.metadata() {
            self.folders.insert((meta.dev(), meta.ino()));
        }
        for entry in self.entries(dir) {
            let path = entry.path();
            if self.own.as_ref() == Some(&path) {
                continue;
            }
            let is_config = path.extension() == Some(OsStr::new("toml"))
                && path
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .is_some_and(name::is_valid)
                && path.is_file();
            if !is_config {
                self.aside.push_back(path);
            } else if !fs::read_to_string(&path).is_ok_and(|text| read(self, &path, &text)) {
                self.unreadable(&path);
            }
        }
    }

    /// Searches everything beside the configs, which only counts for what it
    /// names. Stops where it gets too much.
    fn set_aside(&mut self) {
        let mut folders = 0;
        let mut left = MOST_IN_ALL;
        while let Some(path) = self.aside.pop_front() {
            let Ok(meta) = fs::metadata(&path) else {
                self.unreadable(&path);
                continue;
            };
            if meta.is_dir() {
                // A dotted folder is a tool's own, like `.git`.
                let name = path.file_name().unwrap_or_default();
                if name.to_string_lossy().starts_with('.')
                    || !self.folders.insert((meta.dev(), meta.ino()))
                {
                    continue;
                }
                folders += 1;
                if folders > MOST_FOLDERS {
                    return self.unreadable(&path);
                }
                let entries = self.entries(&path);
                self.aside.extend(entries.iter().map(fs::DirEntry::path));
                continue;
            }
            // A pipe or a socket holds nothing, and reading one can wait
            // forever.
            if !meta.is_file() {
                continue;
            }
            let most = left.min(MOST_IN_FILE);
            let mut bytes = Vec::new();
            let read =
                fs::File::open(&path).and_then(|file| file.take(most + 1).read_to_end(&mut bytes));
            if read.is_err() {
                self.unreadable(&path);
                continue;
            }
            let length = bytes.len() as u64;
            if length > most {
                return self.unreadable(&path);
            }
            left -= length;
            self.set_aside_text(&String::from_utf8_lossy(&bytes));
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
                let hits = self.names.find(text);
                self.mark(By::Name, hits);
                None
            }
        }
    }

    fn set_aside_text(&mut self, text: &str) {
        let hits = self.names.find(text);
        self.mark(By::Name, hits);
        let value = self.config_text(text, None);
        if let Some(prefix) = value
            .as_ref()
            .and_then(|value| value.get("prefix")?.as_str())
            && let Ok(prefix) = self.paths.config_path(prefix)
        {
            self.used_prefix(&prefix);
        }
    }

    /// The environment at `config`'s own prefix, which alone keeps its folder
    /// from having lost its config. Anything else only names it.
    fn own_prefix(&mut self, config: &Path, dir: &Path) {
        let place = Place::of(dir);
        for index in self.hits(|candidate| place.is(&candidate.place)) {
            self.candidates[index].owned = true;
        }
        let name = config
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or_default();
        let built = self.paths.runtime_dir(name).exists() || self.paths.stats_log(name).exists();
        let environment = name.to_owned();
        self.missing_prefix(dir, built, Why::Unplugged { environment });
    }

    /// The prefix a config uses, if it's for Wine. None for a config that
    /// can't say. `now` is where that prefix is, for one that can be in the
    /// trash.
    fn environment_config(
        &mut self,
        path: &Path,
        text: &str,
        now: Option<&Path>,
    ) -> Option<Option<PathBuf>> {
        let Ok(config) = EnvironmentConfig::parse(path, text) else {
            self.config_text(text, None);
            return None;
        };
        let Some(wine) = config.wine() else {
            self.config_text(text, None);
            return Some(None);
        };
        // Relative to wherever wineo is run from, which could be anywhere.
        let known =
            self.paths.portable_root().is_some() || self.paths.expand(&wine.prefix).is_absolute();
        let Some(dir) = self.paths.config_path(&wine.prefix).ok().filter(|_| known) else {
            self.config_text(text, None);
            return None;
        };
        self.used_prefix(&dir);
        let there = now.unwrap_or(&dir);
        let inner = prefix::wine_prefix_in(there).unwrap_or(there.to_owned());
        self.moved = now.map(|now| (dir.clone(), now.to_owned()));
        self.config_text(text, Some(&inner));
        self.moved = None;
        Some(Some(dir))
    }

    fn trash(&mut self) {
        let entries = match trash::references(self.paths) {
            Ok(entries) => entries,
            Err(Unknown::Unreadable(path)) => return self.unreadable(&path),
            Err(Unknown::Unfinished(path)) => return self.skip(&path, Why::Unfinished),
        };
        for entry in entries {
            // Only its paths: its own name isn't a use of the prefix's.
            let root = self.paths.portable_root().map(Path::to_owned);
            for (_, text) in texts(&entry.record) {
                let path = match &root {
                    Some(root) => root.join(text),
                    None => PathBuf::from(text),
                };
                if path.is_absolute() {
                    let hits = self.inside_hits(&path);
                    self.mark(By::Name, hits);
                }
            }
            // Where it's kept, then where it was. Work begun in another root has
            // no config here, and can have them in any order.
            let is_loop = matches!(
                (&entry.prefixes[..], &entry.config),
                ([kept, was], Some((_, text))) if entry.moved && is_loop(kept, was, text)
            );
            for (index, prefix) in entry.prefixes.iter().enumerate() {
                if is_loop && index == 0 {
                    self.used_prefix_in(slice::from_ref(prefix));
                } else {
                    self.used_prefix(prefix);
                }
            }
            // The first is where it's kept now, but work begun in another root
            // can have left it in either place.
            let there = entry.config.is_none() && entry.prefixes.iter().any(|dir| is_built(dir));
            if let Some(prefix) = entry.prefixes.first()
                && !there
            {
                let why = match entry.config {
                    Some(_) => Why::UnpluggedTrash {
                        environment: entry.name.clone(),
                        id: entry.id.clone(),
                    },
                    // It isn't in this root's trash.
                    None => Why::Unfinished,
                };
                self.missing_prefix(prefix, entry.moved || entry.built, why);
            }
            let now = entry.prefixes.first();
            if let Some((path, text)) = &entry.config
                && self
                    .environment_config(path, text, now.map(PathBuf::as_path))
                    .is_none()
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
        for entry in self.entries(&dir) {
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
                Err(_) if is_gone(&marker) => continue,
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
        // A link to something missing would list nothing.
        self.is_there(&self.paths.gog_folders_dir());
        self.is_there(&self.paths.epic_games_dir());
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
        !is_gone(&self.paths.environment_config(name))
    }

    /// Runs and installers, by the prefix they recorded. One that's going, or
    /// that never said it ended, still uses it. A finished run doesn't,
    /// unless its environment has no config, which `wineo rm` never leaves.
    fn saved_state(&mut self) {
        let dir = self.paths.runtime_dir("x");
        let dir = dir.parent().expect("a state dir has a parent").to_owned();
        let entries = self.read_entries(&dir);
        self.all_unknown = entries.is_none();
        for entry in entries.unwrap_or_default() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let files = ["", "state.toml", "operation.toml"].map(|file| entry.path().join(file));
            for file in files {
                if cant_tell(&file) {
                    self.unreadable(&file);
                    self.unknown.insert(name.clone());
                }
            }
            if !entry.path().is_dir() {
                continue;
            }
            let lost = !self.has_config(&name);
            let own = self.hits(|candidate| lost && candidate.name == name);
            let runtime = Runtime::at(entry.path());
            let (Ok(run), Ok(operation)) = (runtime.read_state(), runtime.read_operation()) else {
                self.unreadable(&entry.path());
                self.unknown.insert(name);
                continue;
            };
            let prefixes = [
                operation.as_ref().map(|operation| &operation.prefix),
                run.as_ref().and_then(|run| run.prefix.as_ref()),
            ];
            for dir in prefixes.into_iter().flatten().filter(|dir| cant_tell(dir)) {
                self.unreadable(dir);
                self.unknown.insert(name.clone());
            }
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
        self.is_there(&self.paths.library_file());
        let library = library::inspect(self.paths);
        if library.unreadable.is_some() {
            self.unreadable(&self.paths.library_file());
        }
        let mut read = Vec::new();
        if desktop::supported(self.paths).is_ok() {
            // Listing them leaves out what can't be read.
            let dir = desktop::applications_dir(self.paths);
            for file in dir.map(|dir| self.entries(&dir)).unwrap_or_default() {
                if desktop::is_ours(&file.file_name()) && fs::File::open(file.path()).is_err() {
                    self.unreadable(&file.path());
                }
            }
            if entries.is_none() {
                read = desktop::list(self.paths).unwrap_or_default();
            }
        }
        let entries = entries.unwrap_or(&read);
        for index in 0..self.candidates.len() {
            let name = &self.candidates[index].name.clone();
            // They're that environment's own, wherever its prefix is.
            if self.has_config(name) {
                continue;
            }
            let kept = [
                self.paths.runtime_dir(name),
                self.paths.stats_log(name),
                self.paths.art_dir(name),
            ]
            .map(|path| self.is_there(&path));
            let left = kept.contains(&true)
                || library.entries.contains(name)
                || entries.iter().any(|entry| entry.environment == *name);
            self.candidates[index].config_missing |= left;
        }
    }

    fn finish(mut self) -> Scan {
        let mut kept = std::mem::take(&mut self.unknown);
        for candidate in self.candidates.iter().filter(|candidate| !candidate.owned) {
            kept.insert(candidate.name.clone());
        }
        for (index, name) in std::mem::take(&mut self.pointing) {
            if !self.candidates[index].owned {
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
            kept: if self.all_unknown {
                Kept::All
            } else {
                Kept::Names(kept)
            },
        }
    }
}

fn is_built(prefix: &Path) -> bool {
    prefix.join("system.reg").exists() || prefix.join("pfx/system.reg").exists()
}

/// Whether `dir` is a Wine or Proton prefix. Anything CrossOver made is left
/// out, also the kinds of bottle Linux's Wine can use.
fn is_prefix(dir: &Path) -> io::Result<bool> {
    let has = |file: PathBuf| match fs::metadata(&file) {
        Ok(meta) => Ok(meta.is_file()),
        Err(_) if is_gone(&file) => Ok(false),
        Err(err) => Err(err),
    };
    let pfx = dir.join("pfx");
    if has(dir.join(bottle::CONF))? || has(pfx.join(bottle::CONF))? {
        return Ok(false);
    }
    Ok(has(dir.join("system.reg"))? || has(pfx.join("system.reg"))?)
}

/// Every string in `value`, with the key it's the value of.
fn texts(value: &serde_json::Value) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut left = vec![("", value)];
    while let Some((key, value)) = left.pop() {
        match value {
            serde_json::Value::String(text) => found.push((key, text.as_str())),
            serde_json::Value::Array(items) => left.extend(items.iter().map(|item| ("", item))),
            serde_json::Value::Object(items) => {
                left.extend(items.iter().map(|(key, item)| (key.as_str(), item)));
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
type Hook = std::cell::Cell<Option<fn()>>;

// Each runs once: between the next scan's first read of the trash and its
// read of the configs, and between that and its second read of the trash.
#[cfg(test)]
thread_local! {
    static BEFORE_CONFIGS: Hook = const { std::cell::Cell::new(None) };
    static AFTER_CONFIGS: Hook = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn run(hook: &'static std::thread::LocalKey<Hook>) {
    if let Some(hook) = hook.take() {
        hook();
    }
}

#[cfg(test)]
mod tests;
