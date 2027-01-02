//! One read of what a library refresh needs, so a frontend that rebuilds its
//! library every few seconds reads each config once per refresh.
//!
//! Run state, locks, and processes stay out on purpose: they're read per
//! environment as an overview goes, because the overview's own lost-run
//! cleanup changes them.

use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::config::{EnvironmentConfig, GlobalConfig, Launcher};
use crate::environment::{self, Environment};
use crate::error::{Error, Result};
use crate::library::Library;
use crate::paths::Paths;
use crate::source::Platform;
use crate::steam;
use crate::text::{Message, Text, text};
use crate::trash::PendingScan;

/// One view of the disk for one refresh. Like `PendingScan`, keep it only for
/// a batch of reads, never across refreshes.
pub struct RefreshSnapshot<'a> {
    paths: &'a Paths,
    pending: PendingScan,
    environments: BTreeMap<String, LoadedEnvironment>,
    steam: SteamFiles<'a>,
}

struct LoadedEnvironment {
    loaded: Result<Environment>,
    /// False when a check refused the load before it opened the config.
    config_read: bool,
    /// The config of a refused load, read if someone asks for it.
    refused_config: OnceCell<Option<EnvironmentConfig>>,
}

impl<'a> RefreshSnapshot<'a> {
    pub fn read(paths: &'a Paths) -> Result<Self> {
        Self::read_with(paths, None)
    }

    /// `read`, with Steam's `appinfo.vdf` going through `appinfo` when given,
    /// so a caller that refreshes often parses it only when it changes.
    pub fn read_with(paths: &'a Paths, appinfo: Option<&'a steam::AppInfoCache>) -> Result<Self> {
        // Nothing a refresh does trashes or restores, so one scan serves it.
        let pending = PendingScan::new(paths);
        let environments = environment::names(paths)?
            .into_iter()
            .map(|name| {
                let (loaded, config_read) = Environment::load_noting_read(paths, &name, &pending);
                let environment = LoadedEnvironment {
                    loaded,
                    config_read,
                    refused_config: OnceCell::new(),
                };
                (name, environment)
            })
            .collect();
        Ok(Self {
            paths,
            pending,
            environments,
            steam: SteamFiles::new(paths).with_appinfo(appinfo),
        })
    }

    pub fn paths(&self) -> &'a Paths {
        self.paths
    }

    pub fn pending(&self) -> &PendingScan {
        &self.pending
    }

    /// `name`'s load, or None when it wasn't an environment at this read.
    pub fn environment(&self, name: &str) -> Option<Result<&Environment, &Error>> {
        self.environments
            .get(name)
            .map(|environment| environment.loaded.as_ref())
    }

    /// Every environment by name, in the order `environment::names` gives.
    pub(crate) fn environments(
        &self,
    ) -> impl Iterator<Item = (&str, Result<&Environment, &Error>)> {
        self.environments
            .iter()
            .map(|(name, environment)| (name.as_str(), environment.loaded.as_ref()))
    }

    /// What stats goes by: the config as far as it parses, even when the
    /// load was refused for a reason that has nothing to do with the file.
    pub(crate) fn lenient_config(&self, name: &str) -> Option<&EnvironmentConfig> {
        let environment = self.environments.get(name)?;
        match &environment.loaded {
            Ok(loaded) => Some(&loaded.config),
            // The load read the file and failed, and so would a second read.
            Err(_) if environment.config_read => None,
            Err(_) => environment
                .refused_config
                .get_or_init(|| crate::stats::lenient_config(self.paths, name))
                .as_ref(),
        }
    }

    pub(crate) fn steam(&self) -> &SteamFiles<'a> {
        &self.steam
    }

    /// What Steam's `appinfo.vdf` says, read on the first ask and then kept
    /// for this refresh. None when Steam isn't found, and an error when the
    /// file can't be read as a whole.
    pub fn appinfo(
        &self,
    ) -> Option<&std::result::Result<steam::appinfo::AppInfo, steam::appinfo::ReadError>> {
        self.steam.appinfo()
    }

    /// What's new in Steam compared with `saved`'s record. Nothing at all in a
    /// portable folder, which can't import, or while `library.toml` can't be
    /// read, since the record can't be known and writing would be refused.
    pub fn discovery(&self, saved: &Library) -> steam::Discovery {
        if self.paths.portable_root().is_some() || saved.problem.is_some() {
            return steam::Discovery::default();
        }
        let Some(scan) = self.steam.scan() else {
            return steam::Discovery::default();
        };
        let imported: HashSet<&str> = self
            .environments
            .keys()
            .filter_map(|name| self.lenient_config(name)?.proxied())
            .filter(|proxied| proxied.launcher == Launcher::Steam)
            .map(|proxied| proxied.app_id.as_str())
            .collect();
        steam::discover(scan, &imported, &saved.steam, || {
            self.appinfo().and_then(|read| read.as_ref().ok())
        })
    }
}

/// Steam's files for one batch of reads. Each is read at most once, on the
/// first thing that asks. The refresh always asks for the install and its scan
/// to notice new games, so only a machine with no Steam skips them; appinfo
/// and the rest wait until something needs them.
pub(crate) struct SteamFiles<'a> {
    paths: &'a Paths,
    /// Read into `read_global` when no caller gave it.
    given_global: Option<&'a GlobalConfig>,
    read_global: OnceCell<Result<GlobalConfig>>,
    install: OnceCell<Option<steam::Install>>,
    /// The reason nothing can be read, or the parsed playtime file.
    playtimes: OnceCell<std::result::Result<steam::Playtimes, Text>>,
    /// Where `appinfo` is read through, when the caller keeps one.
    appinfo_cache: Option<&'a steam::AppInfoCache>,
    appinfo: OnceCell<Option<AppInfoRead>>,
    scan: OnceCell<Option<steam::Scan>>,
    tools: OnceCell<HashMap<String, String>>,
}

type AppInfoRead = Arc<std::result::Result<steam::appinfo::AppInfo, steam::appinfo::ReadError>>;

impl<'a> SteamFiles<'a> {
    pub(crate) fn new(paths: &'a Paths) -> Self {
        Self::with(paths, None)
    }

    /// For a caller that already has the global config.
    pub(crate) fn with_global(paths: &'a Paths, global: &'a GlobalConfig) -> Self {
        Self::with(paths, Some(global))
    }

    fn with(paths: &'a Paths, given_global: Option<&'a GlobalConfig>) -> Self {
        Self {
            paths,
            given_global,
            read_global: OnceCell::new(),
            install: OnceCell::new(),
            playtimes: OnceCell::new(),
            appinfo_cache: None,
            appinfo: OnceCell::new(),
            scan: OnceCell::new(),
            tools: OnceCell::new(),
        }
    }

    pub(crate) fn with_appinfo(mut self, cache: Option<&'a steam::AppInfoCache>) -> Self {
        self.appinfo_cache = cache;
        self
    }

    /// Overviews give a bad global config two meanings, so its error is kept
    /// for each to read its own: no install, or an unknown playtime with why.
    pub(crate) fn global(&self) -> Result<&GlobalConfig, &Error> {
        match self.given_global {
            Some(global) => Ok(global),
            None => self
                .read_global
                .get_or_init(|| GlobalConfig::load(self.paths))
                .as_ref(),
        }
    }

    /// None when the global config can't be read or Steam isn't installed.
    pub(crate) fn install(&self) -> Option<&steam::Install> {
        self.install
            .get_or_init(|| {
                self.global()
                    .ok()
                    .and_then(|global| steam::active_for(self.paths, global))
            })
            .as_ref()
    }

    /// Every library and manifest of the install, or None when Steam isn't
    /// installed.
    pub(crate) fn scan(&self) -> Option<&steam::Scan> {
        self.scan
            .get_or_init(|| self.install().map(steam::scan))
            .as_ref()
    }

    /// None when Steam isn't installed.
    pub(crate) fn appinfo(
        &self,
    ) -> Option<&std::result::Result<steam::appinfo::AppInfo, steam::appinfo::ReadError>> {
        self.appinfo
            .get_or_init(|| {
                let install = self.install()?;
                Some(match self.appinfo_cache {
                    Some(cache) => cache.read(install),
                    None => Arc::new(steam::appinfo::read(install)),
                })
            })
            .as_deref()
    }

    /// What Steam calls the game `app_id`. None when its manifest doesn't show.
    pub(crate) fn name(&self, app_id: &str) -> Option<&str> {
        let mut manifests = self.scan()?.manifests.iter();
        let entry = manifests.find(|entry| entry.app_id == app_id)?;
        let name = entry.manifest.as_ref().ok()?.name.as_str();
        (!name.is_empty()).then_some(name)
    }

    /// What the game `app_id` runs on. None when Steam doesn't show it.
    pub(crate) fn platform(&self, app_id: &str) -> Option<Platform> {
        let scan = self.scan()?;
        let entry = scan.manifests.iter().find(|entry| entry.app_id == app_id);
        let tools = self
            .tools
            .get_or_init(|| self.install().map(steam::compat_tools).unwrap_or_default());
        let appinfo = || self.appinfo().and_then(|read| read.as_ref().ok());
        steam::place(entry, tools, app_id, appinfo).platform
    }

    pub(crate) fn playtime(&self, app_id: &str) -> steam::Playtime {
        let playtimes = self.playtimes.get_or_init(|| match self.global() {
            Ok(_) => self
                .install()
                .map(steam::Playtimes::load)
                .ok_or_else(|| text!("core-steam-playtime-no-steam")),
            Err(error) => Err(text!(
                "core-steam-playtime-config",
                error = Message::top_error(error)
            )),
        });
        match playtimes {
            Ok(playtimes) => playtimes.get(app_id),
            Err(reason) => steam::Playtime::Unknown(reason.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
