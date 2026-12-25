use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Value, value};

use crate::build_lock;
use crate::cancel::Token;
use crate::config::{self, Arch, EnvironmentConfig, GlobalConfig, WineConfig};
use crate::edit;
use crate::error::{Error, IoContext, Result, Work};
use crate::files;
use crate::installer::Output;
use crate::library::Id;
use crate::name;
use crate::operation::{LaunchReservation, Locks, Operation};
use crate::paths::Paths;
use crate::prefix::{self, BuildPlan, PrefixEvent};
use crate::runner::Runner;
use crate::runners::Runners;
use crate::runtime::{Runtime, State};
use crate::templates::Template;
use crate::text::{Message, Text};

#[derive(Debug)]
pub struct Environment {
    pub name: String,
    pub path: PathBuf,
    pub config: EnvironmentConfig,
}

/// Which environment an operation began with, so it can tell the same
/// environment from one removed and made again under its name.
///
/// It is the environment's id from its library entry when it has one, and
/// otherwise the config file's fingerprint, which every config save
/// changes. The two are never compared with each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnvironmentIdentity(Held);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Held {
    Id(Id),
    File(Fingerprint),
}

/// The config file's device, inode, and birth time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Fingerprint {
    device: u64,
    inode: u64,
    /// Tells a config from a later one that reused its inode. None when the
    /// filesystem reports no birth time, which leaves device and inode.
    birth: Option<(i64, u32)>,
}

impl Fingerprint {
    fn read(paths: &Paths, name: &str) -> Option<Self> {
        let stamp = files::stamp_following(&paths.environment_config(name))
            .ok()
            .flatten()?;
        Some(Self {
            device: stamp.device,
            inode: stamp.inode,
            birth: stamp.birth,
        })
    }
}

/// Whether an identity still names the environment there now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Currency {
    Current,
    /// Removed, replaced, or for a fingerprint, saved since.
    Changed,
    /// An id can't be confirmed because `library.toml` can't be read.
    LibraryUnreadable,
}

impl Currency {
    pub fn is_current(self) -> bool {
        self == Self::Current
    }

    /// Not the same as `!is_current()`: a library that can't be read hasn't
    /// shown the environment to be another one.
    pub fn is_changed(self) -> bool {
        self == Self::Changed
    }
}

/// What `EnvironmentIdentity::observe` saw, for comparing later with
/// `matches` without reading again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    entry: SeenEntry,
    /// None when the config is missing, which nothing matches.
    fingerprint: Option<Fingerprint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeenEntry {
    Id(Option<Id>),
    Unreadable,
}

impl Observed {
    /// The id if the entry has one, else the fingerprint. None when the
    /// config is missing.
    pub fn preferred(&self) -> Option<EnvironmentIdentity> {
        self.fingerprint?;
        match self.entry {
            SeenEntry::Id(Some(id)) => Some(EnvironmentIdentity(Held::Id(id))),
            _ => self
                .fingerprint
                .map(|fingerprint| EnvironmentIdentity(Held::File(fingerprint))),
        }
    }
}

impl EnvironmentIdentity {
    /// For the start of an art write with no identity yet: the entry's id,
    /// minting one when it has none. The fingerprint when `library.toml`
    /// can't be written. None for an environment that doesn't exist. Checks
    /// the name, pending trash, and snapshot recovery first, as a write
    /// would, so none of them ever writes `library.toml`.
    pub fn acquire(paths: &Paths, name: &str) -> Result<Option<Self>> {
        match Environment::ensure_exists(paths, name) {
            Ok(()) => {}
            Err(Error::UnknownEnvironment(_)) => return Ok(None),
            Err(error) => return Err(error),
        }
        match crate::library::read_id(paths, name) {
            Ok(Some(id)) => return Ok(Some(Self(Held::Id(id)))),
            Ok(None) => {}
            Err(_) => return Ok(Self::fingerprint(paths, name)),
        }
        // Checked again under the library lock, so a mint can't bring back
        // an entry `rm` or `validate` removed meanwhile.
        let config = paths.environment_config(name);
        match crate::library::adopt_or_mint_id(paths, name, || config.is_file()) {
            Ok(id) => Ok(id.map(|id| Self(Held::Id(id)))),
            Err(_) => Ok(Self::fingerprint(paths, name)),
        }
    }

    /// `acquire` for a write that needs the environment, where one that
    /// doesn't exist is `UnknownEnvironment`. That comes after the checks
    /// `acquire` makes first, so an invalid name, a pending trash entry, or
    /// a snapshot recovery marker keeps its own error.
    pub fn acquire_existing(paths: &Paths, name: &str) -> Result<Self> {
        Self::acquire(paths, name)?.ok_or_else(|| Error::UnknownEnvironment(name.to_owned()))
    }

    /// For showing something: what the entry holds and the config's
    /// fingerprint. Never writes or locks.
    pub fn observe(paths: &Paths, name: &str) -> Observed {
        if !name::is_valid(name) {
            return Observed {
                entry: SeenEntry::Id(None),
                fingerprint: None,
            };
        }
        Observed {
            entry: match crate::library::read_id(paths, name) {
                Ok(id) => SeenEntry::Id(id),
                Err(_) => SeenEntry::Unreadable,
            },
            fingerprint: Fingerprint::read(paths, name),
        }
    }

    /// `observe`'s preferred identity.
    pub fn peek(paths: &Paths, name: &str) -> Option<Self> {
        Self::observe(paths, name).preferred()
    }

    /// Whether this still names the environment called `name`, reading
    /// `library.toml` itself. An id is current while the config exists and
    /// the entry holds it; a fingerprint while the config's still matches,
    /// whether or not an id has appeared since. Never writes.
    pub fn is_current(&self, paths: &Paths, name: &str) -> Currency {
        match self.0 {
            Held::File(fingerprint) => file_currency(fingerprint, Fingerprint::read(paths, name)),
            Held::Id(id) => {
                if Fingerprint::read(paths, name).is_none() {
                    return Currency::Changed;
                }
                id_currency(id, crate::library::read_id(paths, name).map_err(|_| ()))
            }
        }
    }

    /// `is_current` against what `observe` saw.
    pub fn matches(&self, observed: &Observed) -> Currency {
        match self.0 {
            Held::File(fingerprint) => file_currency(fingerprint, observed.fingerprint),
            Held::Id(id) => {
                if observed.fingerprint.is_none() {
                    return Currency::Changed;
                }
                id_currency(
                    id,
                    match observed.entry {
                        SeenEntry::Id(entry) => Ok(entry),
                        SeenEntry::Unreadable => Err(()),
                    },
                )
            }
        }
    }

    /// `is_current` reading the library through `cache`, for early checks
    /// made often. A stale cache only delays noticing a change, so the
    /// check that decides uses `is_current`.
    pub fn is_current_with(
        &self,
        paths: &Paths,
        name: &str,
        cache: &mut crate::library::Cache,
    ) -> Currency {
        match self.0 {
            Held::File(fingerprint) => file_currency(fingerprint, Fingerprint::read(paths, name)),
            Held::Id(id) => {
                if Fingerprint::read(paths, name).is_none() {
                    return Currency::Changed;
                }
                id_currency(id, crate::library::cached_id(paths, name, cache))
            }
        }
    }

    /// For a fingerprint holder about to write: the id the environment
    /// has, minting one if needed, as long as the config's fingerprint
    /// still matches. Both are decided under the library lock, so a
    /// removal and a new environment between them can't hand back the new
    /// one's id. An id returns itself, and a library that can't be written
    /// keeps the fingerprint while it still matches.
    pub fn upgrade(self, paths: &Paths, name: &str) -> Result<Self> {
        let Held::File(held) = self.0 else {
            return Ok(self);
        };
        let changed = || Error::ArtEnvironmentChanged(name.to_owned());
        match Environment::ensure_exists(paths, name) {
            Ok(()) => {}
            Err(Error::UnknownEnvironment(_)) => return Err(changed()),
            Err(error) => return Err(error),
        }
        match crate::library::adopt_or_mint_id(paths, name, || {
            Fingerprint::read(paths, name) == Some(held)
        }) {
            Ok(Some(id)) => Ok(Self(Held::Id(id))),
            Ok(None) => Err(changed()),
            // The library refused before the check under its lock could
            // run, so the fingerprint is checked here instead.
            Err(_) if Fingerprint::read(paths, name) == Some(held) => Ok(self),
            Err(_) => Err(changed()),
        }
    }

    /// The identity a creation path hands back: the id its stamp wrote, or
    /// when the stamp failed, the fingerprint, which the caller takes after
    /// its last config write.
    pub(crate) fn created(paths: &Paths, name: &str, stamped: Option<Id>) -> Option<Self> {
        match stamped {
            Some(id) => Some(Self(Held::Id(id))),
            None => Self::fingerprint(paths, name),
        }
    }

    /// For a holder that just saved the config itself, like a flow adding
    /// a target between creation and its art: an id is unchanged by that,
    /// and a fingerprint is taken again. None when the config is gone.
    pub fn after_own_write(self, paths: &Paths, name: &str) -> Option<Self> {
        match self.0 {
            Held::Id(_) => Some(self),
            Held::File(_) => Self::fingerprint(paths, name),
        }
    }

    pub(crate) fn fingerprint(paths: &Paths, name: &str) -> Option<Self> {
        Fingerprint::read(paths, name).map(|fingerprint| Self(Held::File(fingerprint)))
    }

    /// The id this holds, None for a fingerprint.
    pub fn id(&self) -> Option<Id> {
        match self.0 {
            Held::Id(id) => Some(id),
            Held::File(_) => None,
        }
    }
}

fn file_currency(held: Fingerprint, now: Option<Fingerprint>) -> Currency {
    if now == Some(held) {
        Currency::Current
    } else {
        Currency::Changed
    }
}

fn id_currency(held: Id, entry: std::result::Result<Option<Id>, ()>) -> Currency {
    match entry {
        Ok(Some(id)) if id == held => Currency::Current,
        Ok(_) => Currency::Changed,
        Err(()) => Currency::LibraryUnreadable,
    }
}

#[derive(Debug, Clone)]
pub struct HeroicIdSnapshot {
    text: String,
    device: u64,
    inode: u64,
    /// See `Fingerprint`.
    birth: Option<(i64, u32)>,
}

/// What `Environment::record_gog_id` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GogIdRecord {
    Written,
    /// The config already had it, so nothing was written.
    AlreadySet,
    /// The config isn't the one the game was matched to any more, so nothing
    /// was written.
    Changed,
}

/// Options for creating an environment. Anything unset falls back to the global defaults.
#[derive(Debug, Default)]
pub struct NewEnvironment {
    pub name: String,
    pub dir: Option<String>,
    pub arch: Option<Arch>,
    /// What `--template` named, already merged with the explicit flags.
    pub template: Option<Template>,
    /// The GOG game it runs, recorded in the same write as the rest.
    pub gog_id: Option<String>,
    /// The Epic game it runs, recorded in the same write as the rest.
    pub epic_id: Option<String>,
    /// The person's own title for the card, written as the `title` key. None
    /// writes no key.
    pub title: Option<String>,
}

/// A new Wine or Proton environment's first config.
fn first_document(
    prefix: &str,
    runner: &Runner,
    arch: Arch,
    new: &NewEnvironment,
    title: Option<String>,
) -> DocumentMut {
    let mut doc = config::new_document();
    doc["prefix"] = value(prefix);
    doc["runner"] = value(runner.selection());
    doc["arch"] = value(arch.as_str());
    if let Some(template) = &new.template {
        template.apply(&mut doc);
    }
    if let Some(gog_id) = &new.gog_id {
        doc["gog_id"] = value(gog_id.as_str());
    }
    if let Some(epic_id) = &new.epic_id {
        doc["epic_id"] = value(epic_id.as_str());
        // Some protonfixes branch on the store; Wine reads nothing here.
        if runner.is_proton() {
            doc["store"] = value("egs");
        }
    }
    if let Some(title) = title {
        doc["title"] = value(title);
    }
    doc
}

impl NewEnvironment {
    /// Where the prefix will be. Needed before creation, so the prefix can be
    /// locked against another command claiming it at the same time.
    pub fn prefix_dir(&self, paths: &Paths, global: &GlobalConfig) -> Result<PathBuf> {
        match &self.dir {
            Some(dir) => paths.absolute(dir),
            None => Ok(global.prefix_root(paths)?.join(&self.name)),
        }
    }
}

#[derive(Debug)]
pub struct NativeCreatePlan {
    pub name: String,
    pub exe: Option<String>,
    pub resolved_exe: Option<PathBuf>,
}

impl Environment {
    pub fn load_for_heroic_match(paths: &Paths, name: &str) -> Result<(Self, HeroicIdSnapshot)> {
        check_name(name)?;
        crate::trash::check_pending(paths, name, &[])
            .map_err(|err| Error::Unsettled(Message::top(&err)))?;
        crate::snapshot::check_recovery_marker(paths, name)?;
        let path = paths.environment_config(name);
        let mut file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Err(Error::UnknownEnvironment(name.to_owned()));
            }
            Err(err) => {
                return Err(err)
                    .context(|| Text::plain(format!("failed to read {}", path.display())));
            }
        };
        let mut text = String::new();
        file.read_to_string(&mut text)
            .context(|| Text::plain(format!("failed to read {}", path.display())))?;
        let stamp = files::stamp(&file)
            .context(|| Text::plain(format!("failed to inspect {}", path.display())))?;
        let config = EnvironmentConfig::parse(&path, &text)?;
        let snapshot = HeroicIdSnapshot {
            text,
            device: stamp.device,
            inode: stamp.inode,
            birth: stamp.birth,
        };
        Ok((
            Self {
                name: name.to_owned(),
                path,
                config,
            },
            snapshot,
        ))
    }

    pub fn load(paths: &Paths, name: &str) -> Result<Self> {
        check_name(name)?;
        crate::trash::check_pending(paths, name, &[])
            .map_err(|err| Error::Unsettled(Message::top(&err)))?;
        Self::read(paths, name)
    }

    /// `load` against a trash scan shared by a batch of loads.
    pub fn load_with_pending(
        paths: &Paths,
        name: &str,
        pending: &crate::trash::PendingScan,
    ) -> Result<Self> {
        Self::load_noting_read(paths, name, pending).0
    }

    /// `load_with_pending`, and whether it got as far as reading the config,
    /// since a config it never opened can still be perfectly readable.
    pub(crate) fn load_noting_read(
        paths: &Paths,
        name: &str,
        pending: &crate::trash::PendingScan,
    ) -> (Result<Self>, bool) {
        let checked = check_name(name)
            .and_then(|()| {
                pending
                    .check(paths, name, &[])
                    .map_err(|err| Error::Unsettled(Message::top(&err)))
            })
            .and_then(|()| crate::snapshot::check_recovery_marker(paths, name));
        match checked {
            Ok(()) => (Self::read_config(paths, name), true),
            Err(error) => (Err(error), false),
        }
    }

    fn read(paths: &Paths, name: &str) -> Result<Self> {
        crate::snapshot::check_recovery_marker(paths, name)?;
        Self::read_config(paths, name)
    }

    fn read_config(paths: &Paths, name: &str) -> Result<Self> {
        let path = paths.environment_config(name);
        #[cfg(any(test, feature = "test-support"))]
        crate::read_log::note(&path);
        let Some(text) = files::read_to_string_optional(&path)
            .context(|| Text::plain(format!("failed to read {}", path.display())))?
        else {
            return Err(Error::UnknownEnvironment(name.to_owned()));
        };
        let config = EnvironmentConfig::parse(&path, &text)?;
        Ok(Self {
            name: name.to_owned(),
            path,
            config,
        })
    }

    /// Checks that an environment exists without parsing its config, for
    /// commands that shouldn't be blocked by a broken one.
    pub fn ensure_exists(paths: &Paths, name: &str) -> Result<()> {
        if Self::check_config(paths, name)? {
            Ok(())
        } else {
            Err(Error::UnknownEnvironment(name.to_owned()))
        }
    }

    /// The checks `ensure_exists` makes, answering whether the config is
    /// there instead of refusing a name without one, for a command that also
    /// works on a library entry whose config is gone.
    pub fn check_config(paths: &Paths, name: &str) -> Result<bool> {
        check_name(name)?;
        crate::trash::check_pending(paths, name, &[])
            .map_err(|err| Error::Unsettled(Message::top(&err)))?;
        if paths.environment_config(name).is_file() {
            crate::snapshot::check_recovery_marker(paths, name)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Creates an environment while reporting prefix creation progress.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        paths: &Paths,
        global: &GlobalConfig,
        runner: &Runner,
        new: &NewEnvironment,
        token: &Token,
        output: Output<'_>,
        mut events: impl FnMut(PrefixEvent),
    ) -> Result<Self> {
        check_new_name(paths, &new.name)?;
        // Before the prefix is built, so a bad title doesn't cost a build.
        let title = new.title.as_deref().map(normalize_env_title).transpose()?;
        let path = paths.environment_config(&new.name);
        let _runner_guard = build_lock::runner(paths, runner)?;
        let dir = new.prefix_dir(paths, global)?;
        let prefix_value = paths.store_prefix(&dir)?;
        check_prefix_for(paths, &new.name, &dir, runner.is_crossover())?;
        // So the adopting below never sees a bottle, or another layout.
        prefix::check_new(runner, &dir)?;

        // Proton keeps its prefix in `pfx/` under the directory it is given.
        let wine_prefix = runner.wine_prefix(&dir);
        let arch = if prefix::is_prefix(&wine_prefix) {
            let arch = adopted_arch(
                &wine_prefix,
                new.arch.unwrap_or(global.defaults.arch),
                new.arch,
            )?;
            // Wine outside wineo could still build menu entries in an adopted
            // prefix otherwise. It might be in use, so this doesn't wait_idle.
            let runtime = paths.runtime_dir(&new.name);
            fs::create_dir_all(&runtime)
                .context(|| Text::plain(format!("failed to create {}", runtime.display())))?;
            prefix::disable_menu_builder(runner, &dir, &runtime.join("create.log"), token, output)?;
            arch
        } else {
            // An arm64 bottle runs both kinds of program.
            let arch = if runner.is_crossover() {
                Arch::Win64
            } else {
                new.arch.unwrap_or(global.defaults.arch)
            };
            build_new_prefix(
                paths,
                &new.name,
                runner,
                &dir,
                arch,
                token,
                output,
                &mut events,
            )?;
            arch
        };

        // A finished prefix is kept even if this write fails, so a retry adopts it.
        let doc = first_document(&prefix_value, runner, arch, new, title);
        let _guard = Locks::new(paths).config(&path)?;
        let _build_guards = build_lock::config(
            paths,
            global,
            Some(runner.selection()),
            new.template
                .as_ref()
                .and_then(|template| template.dxvk.as_deref()),
            new.template
                .as_ref()
                .and_then(|template| template.vkd3d.as_deref()),
        )?;
        write_new(&path, &doc.to_string())?;
        Self::load(paths, &new.name)
    }

    /// The Wine settings, or the no-prefix error for a native or proxied
    /// environment.
    pub fn wine(&self) -> Result<&WineConfig> {
        self.config.require_wine(&self.name)
    }

    /// Checks native creation choices without taking locks or writing config.
    pub fn plan_native(
        paths: &Paths,
        global: &GlobalConfig,
        name: &str,
        exe: Option<&str>,
    ) -> Result<NativeCreatePlan> {
        check_new_name(paths, name)?;
        let resolved_exe = exe
            .map(|exe| {
                crate::launch::check_native_exe(paths, global, name, &Default::default(), exe)
            })
            .transpose()?;
        Ok(NativeCreatePlan {
            name: name.to_owned(),
            exe: exe.map(str::to_owned),
            resolved_exe,
        })
    }

    /// Writes a native environment's config. With an `exe`, which is checked
    /// the way a launch resolves it, it gets one default target named after
    /// the environment, with a desktop entry when `desktop` is set. Returns
    /// the environment and the identity its art step carries.
    pub fn create_native(
        paths: &Paths,
        global: &GlobalConfig,
        name: &str,
        exe: Option<&str>,
        desktop: bool,
        warnings: impl FnMut(Message),
    ) -> Result<(Self, Option<EnvironmentIdentity>)> {
        Self::create_native_titled(paths, global, name, exe, None, desktop, warnings)
    }

    /// Like `create_native`, with `title` written as the environment's own
    /// `title` for its card and naming the default target's desktop entry
    /// instead of the environment. One value for both, so they can't differ.
    pub fn create_native_titled(
        paths: &Paths,
        global: &GlobalConfig,
        name: &str,
        exe: Option<&str>,
        title: Option<&str>,
        desktop: bool,
        warnings: impl FnMut(Message),
    ) -> Result<(Self, Option<EnvironmentIdentity>)> {
        Self::plan_native(paths, global, name, exe)?;
        let title = title.map(normalize_env_title).transpose()?;
        let path = paths.environment_config(name);
        let mut doc = config::new_document();
        doc["kind"] = value("native");
        if let Some(title) = &title {
            doc["title"] = value(title.as_str());
        }
        if let Some(exe) = exe {
            let mut table = toml_edit::Table::new();
            table["exe"] = value(paths.store_value(exe)?);
            table["default"] = value(true);
            if let Some(title) = &title {
                table["name"] = value(title.as_str());
            }
            if desktop {
                table["desktop"] = value(true);
            }
            let mut targets = toml_edit::Table::new();
            targets.set_implicit(true);
            targets.insert(name, toml_edit::Item::Table(table));
            doc["targets"] = toml_edit::Item::Table(targets);
        }
        let _guard = Locks::new(paths).config(&path)?;
        write_new(&path, &doc.to_string())?;
        let stamped = crate::library_lifecycle::fresh_warning(paths, name, warnings);
        let environment = Self::load(paths, name)?;
        Ok((
            environment,
            EnvironmentIdentity::created(paths, name, stamped),
        ))
    }

    pub fn prefix(&self, paths: &Paths) -> Result<PathBuf> {
        let prefix = &self.wine()?.prefix;
        // Outside a portable folder a relative prefix would land in whatever
        // directory wineo happened to run from.
        if paths.portable_root().is_none() && !paths.expand(prefix).is_absolute() {
            return Err(Error::RelativePrefix(prefix.clone()));
        }
        paths.config_path(prefix)
    }

    /// Waits for wine to exit in the prefix before something copies, replaces,
    /// or deletes it. wineserver lingers a few seconds after the last program
    /// exits and keeps writing the registry until it does. A supervised run,
    /// or a runner or prefix that can't be resolved, is left to the caller's
    /// own checks to report. `on_wait` runs if wine is still up after a moment.
    pub fn wait_idle(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        on_wait: impl FnOnce(),
    ) -> Result<()> {
        self.wait_idle_with(paths, global, |runner, prefix| {
            runner.wait_idle_noting(prefix, on_wait)
        })
    }

    pub(crate) fn wait_idle_for_remove(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        token: &Token,
        on_wait: impl FnOnce(),
    ) -> Result<()> {
        self.wait_idle_with(paths, global, |runner, prefix| {
            match runner.wait_idle_for_copy_noting(prefix, token, on_wait) {
                Err(Error::Canceled(_)) => Err(Error::Canceled(Work::Removing)),
                // wait_idle_noting never failed removal on wineserver's exit status.
                Err(Error::Unsettled(_)) => Ok(()),
                other => other,
            }
        })
    }

    fn wait_idle_with(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        wait: impl FnOnce(&Runner, &Path) -> Result<()>,
    ) -> Result<()> {
        let Some(wine) = self.config.wine() else {
            return Ok(());
        };
        let quiet = Runtime::new(paths, &self.name)
            .status()
            .is_ok_and(|status| status.state != State::Running && !status.lost);
        if !quiet {
            return Ok(());
        }
        let Ok((runner, _runner_guard)) = Runners::new(paths, global)
            .and_then(|runners| runners.resolve_locked(paths, &wine.runner))
        else {
            return Ok(());
        };
        let Ok(prefix) = self.prefix(paths) else {
            return Ok(());
        };
        wait(&runner, &prefix)
    }

    /// Builds a missing prefix with cancellation and progress events.
    #[allow(clippy::too_many_arguments)]
    pub fn build_prefix(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        runner: &Runner,
        empty_confirmed: bool,
        token: &Token,
        output: Output<'_>,
        events: impl FnMut(PrefixEvent),
    ) -> Result<bool> {
        self.build_prefix_reserved(
            paths,
            global,
            runner,
            empty_confirmed,
            token,
            output,
            None,
            events,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_prefix_reserved(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        runner: &Runner,
        empty_confirmed: bool,
        token: &Token,
        output: Output<'_>,
        reservation: Option<&LaunchReservation>,
        mut events: impl FnMut(PrefixEvent),
    ) -> Result<bool> {
        let dir = self.prefix(paths)?;
        let root = global.prefix_root(paths)?;
        let _runner_guard = build_lock::runner(paths, runner)?;
        let plan = || prefix::build_plan(paths, &root, runner, &dir, empty_confirmed);
        if plan()? == BuildPlan::Ready {
            return Ok(false);
        }
        let _guard = match reservation {
            Some(reservation) => reservation.acquire(Operation::Create, &[&dir])?,
            None => Locks::new(paths).acquire(Operation::Create, &self.name, &[&dir])?,
        };
        // Another command could have removed the environment or built the
        // prefix before the lock was taken.
        Self::ensure_exists(paths, &self.name)?;
        if plan()? == BuildPlan::Ready {
            return Ok(false);
        }
        // A config written by hand or before bottles could name a folder
        // another environment does; the bottle cxbottle makes would be both's.
        if runner.is_crossover() {
            check_prefix_for(paths, &self.name, &dir, true)?;
        }
        build_new_prefix(
            paths,
            &self.name,
            runner,
            &dir,
            self.wine()?.arch,
            token,
            output,
            &mut events,
        )?;
        Ok(true)
    }

    /// Writes `heroic_id` onto an environment's config, keeping the rest of
    /// the file unchanged. For backfilling environments matched to a Heroic
    /// game that predate the id being recorded.
    pub fn record_heroic_id(
        paths: &Paths,
        name: &str,
        heroic_id: &str,
        expected: &HeroicIdSnapshot,
    ) -> Result<()> {
        check_name(name)?;
        crate::snapshot::check_recovery_marker(paths, name)?;
        let path = paths.environment_config(name);
        let guard = Locks::new(paths).config(&path)?;
        let mut file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Err(Error::UnknownEnvironment(name.to_owned()));
            }
            Err(err) => {
                return Err(err)
                    .context(|| Text::plain(format!("failed to read {}", path.display())));
            }
        };
        let mut text = String::new();
        file.read_to_string(&mut text)
            .context(|| Text::plain(format!("failed to read {}", path.display())))?;
        let stamp = files::stamp(&file)
            .context(|| Text::plain(format!("failed to inspect {}", path.display())))?;
        let config = EnvironmentConfig::parse(&path, &text)?;
        if config.heroic_id.as_deref() == Some(heroic_id) {
            return Ok(());
        }
        if config.heroic_id.is_some() {
            return Err(Error::ConfigInvalid {
                path,
                message: Text::plain("Heroic ID changed; retry the import").into(),
            });
        }
        if text != expected.text
            || stamp.device != expected.device
            || stamp.inode != expected.inode
            || stamp.birth != expected.birth
        {
            return Err(Error::ConfigInvalid {
                path,
                message: Text::plain(
                    "environment changed during Heroic matching; retry the import",
                )
                .into(),
            });
        }
        let mut doc: DocumentMut = text.parse().map_err(|source| Error::ConfigParse {
            path: path.clone(),
            source: Box::new(source),
        })?;
        edit::store_value(
            doc.as_table_mut(),
            "heroic_id",
            Value::from(heroic_id.to_owned()),
        );
        config::stamp_schema(&mut doc);
        let updated = doc.to_string();
        EnvironmentConfig::parse(&path, &updated)?;
        if updated != text {
            files::write_config(&path, guard.config_target(), &updated)?;
        }
        Ok(())
    }

    /// Writes `gog_id` onto an environment's config, keeping the rest of the
    /// file unchanged, and syncs it so it's on disk before the game folder's
    /// state names the environment. Only migration calls this, holding the
    /// environment's operation lock. Not every edit takes that lock, so
    /// `still_matches` is asked again under the config lock whether the
    /// config is still the one the game was matched to, and nothing is
    /// written when it isn't.
    pub fn record_gog_id(
        paths: &Paths,
        name: &str,
        gog_id: &str,
        still_matches: &dyn Fn(&Environment) -> bool,
    ) -> Result<GogIdRecord> {
        check_name(name)?;
        crate::snapshot::check_recovery_marker(paths, name)?;
        let path = paths.environment_config(name);
        let guard = Locks::new(paths).config(&path)?;
        let Some(text) = files::read_to_string_optional(&path)
            .context(|| Text::plain(format!("failed to read {}", path.display())))?
        else {
            return Err(Error::UnknownEnvironment(name.to_owned()));
        };
        let environment = Self {
            name: name.to_owned(),
            path: path.clone(),
            config: EnvironmentConfig::parse(&path, &text)?,
        };
        if !still_matches(&environment) {
            return Ok(GogIdRecord::Changed);
        }
        match environment.config.gog_id.as_deref() {
            Some(current) if current == gog_id => return Ok(GogIdRecord::AlreadySet),
            Some(_) => {
                return Err(Error::ConfigInvalid {
                    path,
                    message: Text::plain("gog_id changed during the migration; retry it").into(),
                });
            }
            None => {}
        }
        let mut doc: DocumentMut = text.parse().map_err(|source| Error::ConfigParse {
            path: path.clone(),
            source: Box::new(source),
        })?;
        edit::store_value(doc.as_table_mut(), "gog_id", Value::from(gog_id.to_owned()));
        config::stamp_schema(&mut doc);
        let updated = doc.to_string();
        EnvironmentConfig::parse(&path, &updated)?;
        files::write_config_synced(&path, guard.config_target(), &updated)?;
        Ok(GogIdRecord::Written)
    }
}

/// Names of all environments, sorted. Configs aren't parsed, so a broken one is still listed.
pub fn names(paths: &Paths) -> Result<Vec<String>> {
    let dir = paths.environments_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(err).context(|| Text::plain(format!("failed to read {}", dir.display())));
        }
    };
    let mut names = Vec::new();
    for entry in entries {
        let path = entry
            .context(|| Text::plain(format!("failed to read {}", dir.display())))?
            .path();
        if path.extension() != Some(OsStr::new("toml")) || !path.is_file() {
            continue;
        }
        if let Some(name) = path.file_stem().and_then(OsStr::to_str)
            && name::is_valid(name)
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// Distinct tags from readable environments, sorted for completion.
pub fn tags(paths: &Paths) -> Result<Vec<String>> {
    let mut tags = BTreeSet::new();
    let pending = crate::trash::PendingScan::new(paths);
    for name in names(paths)? {
        if let Ok(environment) = Environment::load_with_pending(paths, &name, &pending) {
            tags.extend(environment.config.tags);
        }
    }
    Ok(tags.into_iter().collect())
}

/// What else refers to a prefix. An environment whose config can't be read
/// could refer to it too, so those are reported instead of assumed harmless.
#[derive(Debug, Default, PartialEq)]
pub struct Sharing {
    pub names: Vec<String>,
    pub unreadable: Vec<String>,
}

impl Sharing {
    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.unreadable.is_empty()
    }
}

/// Environments other than `name` that use `prefix`. Paths are compared
/// resolved, so two spellings of one directory are recognized as the same.
pub fn sharing_prefix(paths: &Paths, name: &str, prefix: &Path) -> Result<Sharing> {
    let wanted = crate::paths::resolve(prefix);
    let mut sharing = Sharing::default();
    for other in names(paths)? {
        if other == name {
            continue;
        }
        let loaded = Environment::load(paths, &other);
        if loaded.as_ref().is_ok_and(|env| env.config.wine().is_none()) {
            continue;
        }
        match loaded.and_then(|env| env.prefix(paths)) {
            Ok(other_prefix) if crate::paths::resolve(&other_prefix) == wanted => {
                sharing.names.push(other);
            }
            Ok(_) => {}
            Err(_) => sharing.unreadable.push(other),
        }
    }
    Ok(sharing)
}

/// Refuses a copy when another environment's config cannot be inspected.
pub fn checked_sharing(paths: &Paths, name: &str, prefix: &Path) -> Result<Sharing> {
    let sharing = sharing_prefix(paths, name, prefix)?;
    if !sharing.unreadable.is_empty() {
        return Err(Error::UnreadableEnvironments(sharing.unreadable));
    }
    Ok(sharing)
}

/// `check_nesting`, plus the no-sharing rule for bottles (Q15): no other
/// environment may name `prefix` when this one is CrossOver (`bottle`) or
/// the folder is a bottle, nor when the other one counts as CrossOver
/// (`crossover::bottle::claims`), so `wineserver -k` for one can't end
/// another's game, even before the bottle is made.
pub fn check_prefix_for(paths: &Paths, name: &str, prefix: &Path, bottle: bool) -> Result<()> {
    check_bottle_unshared(
        paths,
        name,
        prefix,
        bottle || crate::crossover::bottle::marks(prefix),
    )?;
    check_nesting(paths, name, prefix)
}

fn check_bottle_unshared(paths: &Paths, name: &str, prefix: &Path, bottle: bool) -> Result<()> {
    let wanted = crate::paths::resolve(prefix);
    let mut unreadable = Vec::new();
    for other in names(paths)? {
        if other == name {
            continue;
        }
        let loaded = Environment::load(paths, &other);
        if loaded.as_ref().is_ok_and(|env| env.config.wine().is_none()) {
            continue;
        }
        let named = loaded.and_then(|env| Ok((env.wine()?.runner.clone(), env.prefix(paths)?)));
        match named {
            Ok((runner, other_prefix)) => {
                let other_prefix = crate::paths::resolve(&other_prefix);
                if crate::paths::same_place(&wanted, &other_prefix)
                    && (bottle || crate::crossover::bottle::claims(&runner, &other_prefix))
                {
                    return Err(Error::CrossOver(crate::crossover::text::bottle_taken(
                        &wanted, &other,
                    )));
                }
            }
            Err(_) if bottle => unreadable.push(other),
            Err(_) => {}
        }
    }
    if !unreadable.is_empty() {
        return Err(Error::UnreadableEnvironments(unreadable));
    }
    Ok(())
}

/// Refuses `prefix` for `name` when another environment's prefix contains it
/// or sits inside it, since moving or replacing the outer one would take the
/// inner one along. Equal prefixes are sharing, which `sharing_prefix`
/// reports. A config that can't be read could be either, so it refuses too.
pub fn check_nesting(paths: &Paths, name: &str, prefix: &Path) -> Result<()> {
    check_overlap(paths, name, prefix, true)
}

/// `check_nesting` for a directory a copy is about to fill, which no other
/// environment may name as its prefix either, even one missing on disk.
pub fn check_destination(paths: &Paths, name: &str, prefix: &Path) -> Result<()> {
    check_overlap(paths, name, prefix, false)
}

/// How one resolved prefix sits against another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Equal,
    /// The first is inside the second.
    Inside,
    /// The first contains the second.
    Contains,
    Apart,
}

/// How `first` sits against `second`, with the parts that don't exist yet
/// compared the way `paths::same_place` does.
fn place(first: &Path, second: &Path) -> Relation {
    place_folding(first, second, cfg!(target_os = "macos"))
}

fn place_folding(first: &Path, second: &Path, fold: bool) -> Relation {
    relation(crate::paths::nesting_folding(first, second, fold))
}

fn relation(ordering: Option<std::cmp::Ordering>) -> Relation {
    match ordering {
        Some(std::cmp::Ordering::Equal) => Relation::Equal,
        Some(std::cmp::Ordering::Greater) => Relation::Inside,
        Some(std::cmp::Ordering::Less) => Relation::Contains,
        None => Relation::Apart,
    }
}

/// Every pair of resolved prefixes where one is inside the other, as
/// `(inner, outer)` names in the order of `prefixes`. Unlike `check_overlap`
/// it doesn't stop at the first hit. Equal prefixes are sharing, not nesting.
/// Compared as `check_overlap` does, folding case past what exists on macOS.
pub fn nested_prefixes(prefixes: &[(String, PathBuf)]) -> Vec<(String, String)> {
    nested_prefixes_folding(prefixes, cfg!(target_os = "macos"))
}

pub(crate) fn nested_prefixes_folding(
    prefixes: &[(String, PathBuf)],
    fold: bool,
) -> Vec<(String, String)> {
    // Split once each, since splitting probes the disk when folding.
    let parts: Vec<_> = prefixes
        .iter()
        .map(|(_, prefix)| crate::paths::parts(prefix, fold))
        .collect();
    let mut nested = Vec::new();
    for (index, (first, _)) in prefixes.iter().enumerate() {
        for (offset, (second, _)) in prefixes[index + 1..].iter().enumerate() {
            let ordering = crate::paths::nesting_of(&parts[index], &parts[index + 1 + offset]);
            match relation(ordering) {
                Relation::Inside => nested.push((first.clone(), second.clone())),
                Relation::Contains => nested.push((second.clone(), first.clone())),
                Relation::Equal | Relation::Apart => {}
            }
        }
    }
    nested
}

fn check_overlap(paths: &Paths, name: &str, prefix: &Path, allow_equal: bool) -> Result<()> {
    let wanted = crate::paths::resolve(prefix);
    let mut unreadable = Vec::new();
    for other in names(paths)? {
        if other == name {
            continue;
        }
        let loaded = Environment::load(paths, &other);
        if loaded.as_ref().is_ok_and(|env| env.config.wine().is_none()) {
            continue;
        }
        match loaded.and_then(|env| env.prefix(paths)) {
            // Folding case past what exists, as APFS will once it's made.
            Ok(other_prefix) => match place(&wanted, &crate::paths::resolve(&other_prefix)) {
                Relation::Equal if allow_equal => {}
                Relation::Equal => {
                    return Err(Error::PrefixTaken {
                        path: wanted,
                        owner: other,
                    });
                }
                Relation::Inside => {
                    return Err(Error::NestedPrefix {
                        inner: name.to_owned(),
                        outer: other,
                    });
                }
                Relation::Contains => {
                    return Err(Error::NestedPrefix {
                        inner: other,
                        outer: name.to_owned(),
                    });
                }
                Relation::Apart => {}
            },
            Err(_) => unreadable.push(other),
        }
    }
    if !unreadable.is_empty() {
        return Err(Error::UnreadableEnvironments(unreadable));
    }
    Ok(())
}

/// A title for the card as a person typed it, refused with the config rules'
/// own message.
pub(crate) fn normalize_env_title(raw: &str) -> Result<String> {
    config::normalize_title(raw).map_err(|message| edit::EditError::Refused(message).into())
}

pub(crate) fn check_new_name(paths: &Paths, name: &str) -> Result<()> {
    check_name(name)?;
    if paths.environment_config(name).exists() {
        return Err(Error::EnvironmentExists(name.to_owned()));
    }
    Ok(())
}

fn check_name(name: &str) -> Result<()> {
    if name::is_valid(name) {
        Ok(())
    } else {
        Err(Error::InvalidName(name.to_owned()))
    }
}

/// An adopted prefix keeps the arch it was created with, so an explicit
/// `--arch` that disagrees is an error rather than silently ignored.
pub(crate) fn adopted_arch(dir: &Path, fallback: Arch, requested: Option<Arch>) -> Result<Arch> {
    match (prefix::detect_arch(dir)?, requested) {
        (Some(actual), Some(requested)) if actual != requested => Err(Error::ArchMismatch {
            path: dir.to_owned(),
            actual,
            requested,
        }),
        (Some(actual), _) => Ok(actual),
        (None, _) => Ok(fallback),
    }
}

/// Initializes a prefix in `dir`, logging to the environment's create.log. A
/// failed build removes `dir` only if this made it. A canceled build also
/// empties a directory that already existed empty, but leaves the directory.
#[allow(clippy::too_many_arguments)]
fn build_new_prefix(
    paths: &Paths,
    name: &str,
    runner: &Runner,
    dir: &Path,
    arch: Arch,
    token: &Token,
    output: Output<'_>,
    events: &mut impl FnMut(PrefixEvent),
) -> Result<()> {
    // cxbottle makes the folder itself and refuses one that exists, so only
    // its parent is made here. The bottle goes where the parent really is,
    // which this checks is still empty right before cxbottle runs, so a
    // failure only ever removes a folder cxbottle made.
    let (dir, created) = if runner.is_crossover() {
        prefix::check_new(runner, dir)?;
        let bottle = bottle_path(dir)?;
        prefix::check_new(runner, &bottle)?;
        (bottle, true)
    } else {
        (dir.to_owned(), prefix::prepare_dir(dir)?)
    };
    let dir = dir.as_path();
    let runtime = paths.runtime_dir(name);
    let result = fs::create_dir_all(&runtime)
        .context(|| Text::plain(format!("failed to create {}", runtime.display())))
        .and_then(|()| {
            prefix::create(
                runner,
                dir,
                name,
                arch,
                &runtime.join("create.log"),
                token,
                output,
                events,
            )
        });
    if let Err(err) = result {
        // Best effort, the error that got us here matters more.
        // A folder cxbottle never got to make is left alone.
        if created && dir.symlink_metadata().is_ok() {
            let _ = fs::remove_dir_all(dir);
        } else if matches!(err, Error::Canceled(_)) {
            // The user supplied the directory, so keep it but drop what wineboot wrote.
            let _ = empty_dir(dir);
        }
        return Err(err);
    }
    Ok(())
}

/// Where a new bottle at `dir` really lands: its parent, made and resolved,
/// plus the last name, so `missing/../keep` or a symlinked parent can't
/// make cleanup reach a folder that was already there.
fn bottle_path(dir: &Path) -> Result<PathBuf> {
    let (Some(parent), Some(leaf)) = (dir.parent(), dir.file_name()) else {
        return Err(Error::NotAPrefix(dir.to_owned()));
    };
    if leaf == "." || leaf == ".." || leaf.as_encoded_bytes().contains(&b'/') {
        return Err(Error::NotAPrefix(dir.to_owned()));
    }
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(parent)
        .context(|| Text::plain(format!("failed to create {}", parent.display())))?;
    let parent = fs::canonicalize(parent)
        .context(|| Text::plain(format!("failed to resolve {}", parent.display())))?;
    Ok(parent.join(leaf))
}

/// Removes everything inside `dir`. Symlinks are unlinked, never followed.
/// Keeps going after a failed entry and returns the first error.
fn empty_dir(dir: &Path) -> io::Result<()> {
    let mut first = None;
    for entry in fs::read_dir(dir)? {
        let removed = entry.and_then(|entry| {
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())
            } else {
                fs::remove_file(entry.path())
            }
        });
        if let Err(err) = removed {
            first.get_or_insert(err);
        }
    }
    first.map_or(Ok(()), Err)
}

fn write_new(path: &Path, contents: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .context(|| Text::plain(format!("failed to create {}", dir.display())))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(contents.as_bytes()))
        .context(|| Text::plain(format!("failed to write {}", path.display())))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod identity_tests;
