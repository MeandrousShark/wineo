//! References and removal shared by runners and downloaded components.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, RenameFlags, renameat_with};

use crate::build_lock::{Kind, Lock};
use crate::components::{Builds, Component};
use crate::config::GlobalConfig;
use crate::download::InstallLock;
use crate::environment::{self, Environment};
use crate::error::{Error, IoContext, Result};
use crate::files;
use crate::paths::Paths;
use crate::runners::Runners;
use crate::runtime::{Runtime, State};
use crate::templates::Templates;
use crate::text::{Message, Text, text};

/// Listing skips and reports unreadable configs, like an environment overview.
/// Removal refuses on them instead, see `refuse_unreadable`.
#[derive(Debug, Default)]
pub struct Uses {
    /// In the order of their English labels.
    pub users: Vec<User>,
    pub errors: Vec<Unreadable>,
}

#[cfg(test)]
impl Uses {
    fn labels(&self) -> Vec<String> {
        self.users.iter().map(User::to_string).collect()
    }
}

/// Who uses a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub who: Who,
    /// What its config asks for, like `latest`, when that isn't the build's
    /// own name.
    pub asked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Environment(String),
    Template(String),
    GlobalDefault,
    /// A run going on, or lost, of this environment.
    Run(String),
    /// An installer that never confirmed it was done with this environment.
    Installer(String),
}

impl User {
    pub fn text(&self) -> Text {
        let user = match &self.who {
            Who::Environment(name) => Text::plain(name),
            Who::Template(name) => text!("core-build-user-template", name),
            Who::GlobalDefault => text!("core-build-user-default"),
            Who::Run(name) => text!("core-build-user-run", name),
            Who::Installer(name) => text!("core-build-user-installer", name),
        };
        match &self.asked {
            Some(asked) => text!("core-build-user-asked", user, asked),
            None => user,
        }
    }
}

impl From<Who> for User {
    fn from(who: Who) -> Self {
        Self { who, asked: None }
    }
}

impl std::fmt::Display for User {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

/// A config that can't be read, so whether it uses a build isn't known.
#[derive(Debug, Clone)]
pub struct Unreadable {
    pub config: Config,
    pub error: Message,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Config {
    Environment(String),
    Template(String),
}

impl Config {
    pub fn path(&self, paths: &Paths) -> PathBuf {
        match self {
            Self::Environment(name) => paths.environment_config(name),
            Self::Template(name) => paths.templates_dir().join(format!("{name}.toml")),
        }
    }
}

#[derive(Debug)]
pub struct Removed {
    pub bytes: u64,
}

pub fn uses(paths: &Paths, build: &Lock) -> Result<Uses> {
    let global = GlobalConfig::load(paths)?;
    let mut index = UsesIndex::read(paths, &global, &[build.kind()])?;
    Ok(index.take(build.kind(), build.name()))
}

/// References for every installed build, with each config read and selection resolved once.
pub fn uses_all(paths: &Paths) -> Result<HashMap<(Kind, String), Uses>> {
    let global = GlobalConfig::load(paths)?;
    let runners = Runners::new(paths, &global)?;
    let mut installed: Vec<_> = runners
        .list()?
        .runners
        .into_iter()
        .map(|runner| (Kind::Runner, runner.name().to_owned()))
        .collect();
    for component in Component::ALL {
        installed.extend(
            Builds::new(paths, &global, component)?
                .list()?
                .builds
                .into_iter()
                .map(|build| (component.into(), build.name().to_owned())),
        );
    }
    let kinds: Vec<_> = [Kind::Runner, Kind::Dxvk, Kind::Vkd3d]
        .into_iter()
        .filter(|kind| installed.iter().any(|(installed, _)| installed == kind))
        .collect();
    if kinds.is_empty() {
        return Ok(HashMap::new());
    }
    let mut index = UsesIndex::read(paths, &global, &kinds)?;
    Ok(installed
        .into_iter()
        .map(|(kind, name)| {
            let uses = index.take(kind, &name);
            ((kind, name), uses)
        })
        .collect())
}

#[derive(Default)]
struct UsesIndex {
    users: HashMap<(Kind, String), Vec<User>>,
    errors: Vec<Unreadable>,
}

impl UsesIndex {
    fn read(paths: &Paths, global: &GlobalConfig, kinds: &[Kind]) -> Result<Self> {
        let runners = Runners::new(paths, global)?;
        let mut components: HashMap<Kind, Builds> = HashMap::new();
        for component in Component::ALL {
            if kinds.contains(&component.into()) {
                components.insert(component.into(), Builds::new(paths, global, component)?);
            }
        }
        let mut resolved = HashMap::new();
        let mut result = Self::default();
        let mut reference = |kind: Kind, who: Who, asked: &str, selected: &str| {
            let concrete =
                resolved
                    .entry((kind, selected.to_owned()))
                    .or_insert_with(|| match kind {
                        Kind::Runner => runners.resolve(selected).ok().map(|r| r.name().to_owned()),
                        _ => components[&kind]
                            .resolve(selected)
                            .ok()
                            .map(|b| b.name().to_owned()),
                    });
            // An explicit reference counts even when its build is currently unusable.
            result
                .users
                .entry((kind, selected.to_owned()))
                .or_default()
                .push(user(who.clone(), asked, selected));
            if let Some(concrete) = concrete.as_deref().filter(|name| *name != selected) {
                result
                    .users
                    .entry((kind, concrete.to_owned()))
                    .or_default()
                    .push(user(who, asked, concrete));
            }
        };
        for name in environment::names(paths)? {
            match Environment::load(paths, &name) {
                Ok(environment) => {
                    if let Some(wine) = environment.config.wine() {
                        for kind in kinds {
                            let asked = match kind {
                                Kind::Runner => Some(wine.runner.as_str()),
                                Kind::Dxvk => wine.dxvk.as_deref(),
                                Kind::Vkd3d => wine.vkd3d.as_deref(),
                            };
                            if let Some(asked) = asked {
                                reference(*kind, Who::Environment(name.clone()), asked, asked);
                            }
                        }
                    }
                }
                Err(err) => result.errors.push(Unreadable {
                    config: Config::Environment(name),
                    error: Message::of_error(&err),
                }),
            }
        }
        let templates = Templates::new(paths);
        let mut proton_selection = None;
        for row in templates.list()? {
            let template = match templates.resolve(&row.name) {
                Ok(template) => template,
                Err(err) => {
                    result.errors.push(Unreadable {
                        config: Config::Template(row.name),
                        error: Message::of_error(&err),
                    });
                    continue;
                }
            };
            for kind in kinds {
                let asked = match kind {
                    Kind::Runner => template.runner.as_deref(),
                    Kind::Dxvk => template.dxvk.as_deref(),
                    Kind::Vkd3d => template.vkd3d.as_deref(),
                };
                if let Some(asked) = asked {
                    let selected =
                        if *kind == Kind::Runner && asked == crate::templates::NEWEST_PROTON {
                            if proton_selection.is_none() {
                                proton_selection =
                                    template.runner_name(&runners, &global.defaults.runner)?;
                            }
                            proton_selection
                                .as_deref()
                                .expect("proton selects a runner")
                        } else {
                            asked
                        };
                    reference(*kind, Who::Template(row.name.clone()), asked, selected);
                }
            }
        }
        if kinds.contains(&Kind::Runner) {
            reference(
                Kind::Runner,
                Who::GlobalDefault,
                &global.defaults.runner,
                &global.defaults.runner,
            );
            // Runtime records can outlive the environment's config.
            for name in runtime_names(paths)? {
                let status = Runtime::new(paths, &name).status()?;
                if (status.state == State::Running || status.lost)
                    && let Some(runner) = status.run.as_ref().and_then(|r| r.runner.as_ref())
                {
                    result
                        .users
                        .entry((Kind::Runner, runner.name().to_owned()))
                        .or_default()
                        .push(Who::Run(name).into());
                }
            }
            for (name, kind, recorded) in crate::installer::unresolved_builds(paths)? {
                if kind == Kind::Runner {
                    result
                        .users
                        .entry((kind, recorded))
                        .or_default()
                        .push(Who::Installer(name).into());
                }
            }
        }
        for users in result.users.values_mut() {
            users.sort_by_cached_key(User::to_string);
            users.dedup();
        }
        Ok(result)
    }

    fn take(&mut self, kind: Kind, name: &str) -> Uses {
        Uses {
            users: self
                .users
                .remove(&(kind, name.to_owned()))
                .unwrap_or_default(),
            errors: self.errors.clone(),
        }
    }
}

fn user(who: Who, asked: &str, build: &str) -> User {
    User {
        who,
        asked: (asked != build).then(|| asked.to_owned()),
    }
}

fn runtime_names(paths: &Paths) -> Result<Vec<String>> {
    let root = paths.runtime_dir("");
    let entries = match fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(err).context(|| Text::plain(format!("failed to read {}", root.display())));
        }
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.context(|| Text::plain(format!("failed to read {}", root.display())))?;
        if let Some(name) = entry.file_name().to_str()
            && crate::name::is_valid(name)
            && entry.path().is_dir()
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// A config this wineo can't read may select the build, so removal can't tell
/// the build is unused.
pub fn refuse_unreadable(name: &str, errors: &[Unreadable]) -> Result<()> {
    if errors.is_empty() {
        return Ok(());
    }
    Err(Error::UnreadableConfigs {
        name: name.to_owned(),
        errors: errors.iter().map(|error| error.error.clone()).collect(),
    })
}

fn in_use(name: &str, users: Vec<User>) -> Error {
    Error::BuildInUse {
        name: name.to_owned(),
        users,
    }
}

/// `Error::BuildInUse`. With no users, only another operation's lock is in
/// the way.
pub(crate) fn in_use_text(name: &str, users: &[User]) -> Text {
    match users {
        [] => text!("core-build-in-use-busy", name),
        [user] => text!("core-build-in-use", name, user = user.text()),
        [first, second] => text!(
            "core-build-in-use-two",
            name,
            first = first.text(),
            second = second.text()
        ),
        [users @ .., last] => text!(
            "core-build-in-use-many",
            name,
            users = users.iter().map(User::text).collect::<Vec<_>>(),
            last = last.text()
        ),
    }
}

pub(crate) fn managed(dir: &Path, name: &str) -> Result<()> {
    let metadata = fs::symlink_metadata(dir)
        .context(|| Text::plain(format!("failed to inspect {}", dir.display())))?;
    if !metadata.file_type().is_dir() {
        return Err(Error::UnmanagedBuild(name.to_owned()));
    }
    Ok(())
}

/// Logical file bytes, without following symlinks outside the build.
pub(crate) fn directory_size(dir: &Path) -> Result<u64> {
    let metadata = fs::symlink_metadata(dir)
        .context(|| Text::plain(format!("failed to inspect {}", dir.display())))?;
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    let mut bytes = 0u64;
    for entry in
        fs::read_dir(dir).context(|| Text::plain(format!("failed to read {}", dir.display())))?
    {
        let path = entry
            .context(|| Text::plain(format!("failed to read {}", dir.display())))?
            .path();
        bytes = bytes.saturating_add(directory_size(&path)?);
    }
    Ok(bytes)
}

pub(crate) fn remove(paths: &Paths, build: &Lock, directory: &Path) -> Result<Removed> {
    remove_after_check(paths, build, directory, || {}, || {})
}

fn remove_after_check(
    paths: &Paths,
    build: &Lock,
    directory: &Path,
    after_check: impl FnOnce(),
    after_size: impl FnOnce(),
) -> Result<Removed> {
    let root = directory.parent().expect("a build has a parent");
    let first = uses(paths, build)?;
    if !first.users.is_empty() {
        return Err(in_use(build.name(), first.users));
    }
    after_check();
    let Some(_guard) = build.try_exclusive()? else {
        return Err(in_use(build.name(), uses(paths, build)?.users));
    };
    let _install = InstallLock::acquire(directory).map_err(|err| {
        Error::Unsettled(
            text!(
                "core-build-install-lock",
                name = build.name(),
                error = Message::of(&err)
            )
            .into(),
        )
    })?;
    let current = uses(paths, build)?;
    if !current.users.is_empty() {
        return Err(in_use(build.name(), current.users));
    }
    // References, then held locks, then unreadable configs, so a build another
    // operation holds reports that, not an unrelated config.
    refuse_unreadable(build.name(), &current.errors)?;
    managed(directory, build.name())?;
    let bytes = directory_size(directory)?;
    after_size();
    // Sizing can take long enough for a config to change, so check once more
    // right before the move.
    let last = uses(paths, build)?;
    if !last.users.is_empty() {
        return Err(in_use(build.name(), last.users));
    }
    refuse_unreadable(build.name(), &last.errors)?;
    let staged = move_out(directory)?;
    fs::remove_dir_all(&staged)
        .context(|| Text::plain(format!("failed to delete {}", staged.display())))?;
    sync(root)?;
    Ok(Removed { bytes })
}

pub(crate) fn sweep_best_effort(paths: &Paths, kind: Kind, root: &Path) {
    let _ = sweep(paths, kind, root);
}

/// Deletes abandoned removal staging directories, skipping builds with held locks.
pub fn sweep(paths: &Paths, kind: Kind, root: &Path) -> Result<()> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(err).context(|| Text::plain(format!("failed to read {}", root.display())));
        }
    };
    let mut failure = None;
    for entry in entries {
        let result = (|| {
            let entry =
                entry.context(|| Text::plain(format!("failed to read {}", root.display())))?;
            let filename = entry.file_name();
            let Some((name, suffix)) = filename
                .to_str()
                .and_then(|name| name.strip_prefix(".wineo-remove-"))
                .and_then(|name| name.rsplit_once('-'))
            else {
                return Ok(());
            };
            if !crate::name::is_valid_runner(name)
                || suffix.len() != 6
                || !suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
            {
                return Ok(());
            }
            let staged = entry.path();
            let Some(_guard) = Lock::new(paths, kind, name).try_exclusive()? else {
                return Ok(());
            };
            let metadata = match fs::symlink_metadata(&staged) {
                Ok(metadata) => metadata,
                Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
                Err(err) => {
                    return Err(err).context(|| {
                        Text::plain(format!("failed to inspect {}", staged.display()))
                    });
                }
            };
            if metadata.file_type().is_dir() {
                fs::remove_dir_all(&staged)
                    .context(|| Text::plain(format!("failed to delete {}", staged.display())))?;
                sync(root)?;
            }
            Ok(())
        })();
        if let Err(err) = result {
            failure.get_or_insert(err);
        }
    }
    failure.map_or(Ok(()), Err)
}

fn sync(dir: &Path) -> Result<()> {
    files::sync_dir(dir).context(|| Text::plain(format!("failed to sync {}", dir.display())))
}

fn move_out(directory: &Path) -> Result<PathBuf> {
    let parent = directory.parent().expect("a build has a parent");
    let name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a managed build has a valid name");
    let staging = tempfile::Builder::new()
        .prefix(&format!(".wineo-remove-{name}-"))
        .tempdir_in(parent)
        .context(|| Text::plain(format!("failed to stage removal in {}", parent.display())))?;
    let destination = staging.path().join("build");
    renameat_with(CWD, directory, CWD, &destination, RenameFlags::NOREPLACE)
        .map_err(io::Error::from)
        .context(|| Text::plain(format!("failed to move {}", directory.display())))?;
    // Keep the hidden directory after rename, including if syncing or deletion fails.
    let staged = staging.keep();
    sync(parent)?;
    sync(&staged)?;
    Ok(staged)
}

#[cfg(test)]
mod english_text;
#[cfg(test)]
mod tests;
