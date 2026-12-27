use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::bail;
use toml_edit::DocumentMut;

use crate::art::TargetCleanup;
use crate::build_lock;
use crate::capabilities::{Capabilities, Feature};
use crate::config::{
    self, EnvironmentConfig, GlobalConfig, Kind, Launcher, WINE_ONLY_KEYS, native_key_message,
    proxied_key_message, wine_emulation_message,
};
use crate::deprecated::{self, FileKind};
use crate::desktop;
use crate::edit::{self, Scope};
use crate::environment::Environment;
use crate::error::{Error, IoContext, Result};
use crate::files;
#[cfg(test)]
use crate::files::write_atomic;
use crate::gog;
use crate::install::{self, Change, Wanted};
use crate::launch;
use crate::name;
use crate::operation::{Locks, Operation};
use crate::paths::Paths;
use crate::prefix;
use crate::runner::Runner;
use crate::runners::Runners;
use crate::runtime::Runtime;
use crate::text::{Message, Text, fail, text};

mod tags;
pub use tags::{TagChange, Tagged, change_tags, check_tag};
pub(crate) use tags::{add_tag, push_tag, remove_tag};

/// Which config file `update` edits.
#[derive(Debug, Clone, Copy)]
pub enum ConfigFile<'a> {
    Global,
    Environment(&'a str),
}

/// Validation failure that the caller may render with its own recovery hint.
#[derive(Debug)]
pub enum CheckError {
    RunnerKindMismatch {
        current: String,
        changed: String,
        kind: String,
    },
}

impl CheckError {
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::RunnerKindMismatch { .. } => text!("core-config-runner-layouts"),
        }
    }
}

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for CheckError {}

/// What `apply` did, in the order it happened.
#[derive(Debug, Default)]
pub struct Applied {
    /// Components installed or removed before the config was written.
    pub components: Vec<Change>,
    /// Keys asked to be removed that weren't set.
    pub not_set: Vec<String>,
    pub desktop: Vec<desktop::Change>,
    /// Things to tell the user that aren't changes, such as the global config
    /// having been passed over for defaults.
    pub warnings: Vec<Message>,
    /// The runner this set switched to. The prefix is not migrated, and one
    /// set up by a newer wine may not work with it.
    pub changed_runner: Option<String>,
    /// The environment is running, so the changes apply the next time it starts.
    pub running: bool,
    /// What stopped `apply` once its checks had passed, so what happened up
    /// to then can still be reported. The other fields hold whatever
    /// completed before the failure: components may be empty, and the config
    /// may already be written when a later step, such as desktop entries,
    /// failed.
    pub failed: Option<anyhow::Error>,
    /// Whether the config was written, which a later failure doesn't undo.
    pub written: bool,
}

/// What `apply_expecting` returns when the environment's runner was no longer
/// the one expected once its lock was held, so nothing was written.
#[derive(Debug)]
pub struct RunnerChanged;

impl RunnerChanged {
    pub(crate) fn text(&self) -> Text {
        text!("core-config-runner-changed")
    }
}

impl std::fmt::Display for RunnerChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for RunnerChanged {}

/// Locks, checks, writes, and reconciles desktop entries for one settings
/// change, the whole of what `wineo set` does once its arguments are parsed.
/// An error means nothing was changed.
pub fn apply(
    paths: &Paths,
    file: ConfigFile,
    pairs: &[(&str, &str)],
    unset: &[&str],
) -> anyhow::Result<Applied> {
    apply_expecting(paths, file, pairs, unset, None)
}

/// `apply`, refusing with `RunnerChanged` when `expected_runner` is given and
/// the environment, read under its lock, no longer names it.
pub(crate) fn apply_expecting(
    paths: &Paths,
    file: ConfigFile,
    pairs: &[(&str, &str)],
    unset: &[&str],
    expected_runner: Option<&str>,
) -> anyhow::Result<Applied> {
    // Every check below goes by the current name, whichever one was given.
    let given_unset = unset;
    let (pairs, unset) = current_names(file, pairs, unset);
    let pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(key, raw)| (key.as_str(), *raw))
        .collect();
    let pairs = pairs.as_slice();
    let unset: Vec<&str> = unset.iter().map(String::as_str).collect();
    let unset = unset.as_slice();
    if let ConfigFile::Environment(name) = file
        && (pairs.iter().any(|(key, _)| *key == "kind") || unset.contains(&"kind"))
    {
        fail!("core-config-kind-fixed", name);
    }
    if let ConfigFile::Environment(_) = file
        && pairs.iter().any(|(key, _)| *key == "gog_id")
    {
        return Err(edit::read_only_gog_id().into());
    }
    if let ConfigFile::Environment(_) = file
        && (pairs.iter().any(|(key, _)| *key == "epic_id") || unset.contains(&"epic_id"))
    {
        return Err(edit::read_only_epic_id().into());
    }
    if let ConfigFile::Environment(_) = file {
        refuse_unavailable(Capabilities::current(), pairs)?;
    }
    // Before anything is installed or locked. Checked again under the
    // config lock, against what the file holds then.
    if let ConfigFile::Environment(name) = file
        && let Ok(environment) = Environment::load(paths, name)
    {
        check_epic_program(paths, name, &environment.config, pairs, unset)?;
    }

    // Pointing an environment somewhere else has to exclude whatever is using
    // either prefix, so a removal can't delete one this is about to adopt. A
    // running environment holds the same lock, so this refuses that too.
    let guard = match file {
        // Unsetting gog_id lets go of a game folder, which takes the folder
        // locks, and those come after the operation lock.
        ConfigFile::Environment(name)
            if changes_the_launch(pairs, unset) || unset.contains(&"gog_id") =>
        {
            let mut prefixes = Vec::new();
            if let Ok(environment) = Environment::load(paths, name)
                && let Ok(prefix) = environment.prefix(paths)
            {
                prefixes.push(prefix);
            }
            prefixes.extend(pairs.iter().filter_map(|(key, raw)| {
                (*key == "prefix").then(|| new_prefix(paths, raw)).flatten()
            }));
            let borrowed: Vec<&std::path::Path> = prefixes.iter().map(PathBuf::as_path).collect();
            let guard = Locks::new(paths).acquire(Operation::Configure, name, &borrowed)?;
            // An installer that never confirmed it was done may still have
            // programs running in the prefix these settings reach into.
            Runtime::new(paths, name).check_resolved(name)?;
            // Read by name, since the runner may not resolve.
            let current = Environment::load(paths, name).ok().and_then(|environment| {
                let runner = environment.wine().ok()?.runner.clone();
                Some((runner, environment.prefix(paths).ok()))
            });
            if let Some(expected) = expected_runner
                && current.as_ref().map(|(runner, _)| runner.as_str()) != Some(expected)
            {
                return Err(RunnerChanged.into());
            }
            let runner = new_setting(pairs, "runner")
                .map(str::to_owned)
                .or_else(|| current.as_ref().map(|(runner, _)| runner.clone()));
            let crossover = runner
                .as_deref()
                .is_some_and(crate::crossover::names_crossover);
            let moved: Vec<PathBuf> = pairs
                .iter()
                .filter(|(key, _)| *key == "prefix")
                .filter_map(|(_, raw)| new_prefix(paths, raw))
                .collect();
            let was_crossover = current
                .as_ref()
                .is_some_and(|(runner, _)| crate::crossover::names_crossover(runner));
            for prefix in &moved {
                crate::environment::check_prefix_for(paths, name, prefix, crossover)?;
                // After the sharing check, which names the owner. A bottle
                // already on CrossOver may name its own folder again,
                // however it's spelled.
                let same = was_crossover
                    && current.as_ref().is_some_and(|(_, current)| {
                        current.as_ref().is_some_and(|current| {
                            crate::paths::same_place(
                                &crate::paths::resolve(prefix),
                                &crate::paths::resolve(current),
                            )
                        })
                    });
                if crossover && !same {
                    check_bottle_in_root(paths, prefix)?;
                }
                if let Some(runner) = &runner {
                    prefix::check_layout_named(runner, prefix)?;
                    if crossover {
                        crate::crossover::bottle::check_runs_if_made(runner, prefix)?;
                    }
                }
            }
            // Switching to CrossOver makes the folder a bottle, built or not.
            if moved.is_empty()
                && crossover
                && new_setting(pairs, "runner").is_some()
                && let Some((_, Some(prefix))) = &current
            {
                crate::environment::check_prefix_for(paths, name, prefix, true)?;
                // Only coming from another runner: a bottle already on
                // CrossOver may swap between its two names where it is.
                if !was_crossover {
                    check_bottle_in_root(paths, prefix)?;
                }
            }
            Some(guard)
        }
        _ => None,
    };

    // Unsetting gog_id lets go of the game folder. A folder mid-update is
    // refused before anything changes. GOG games live in the host library,
    // so a portable environment never owns one.
    let gog = match file {
        ConfigFile::Environment(name)
            if unset.contains(&"gog_id") && paths.portable_root().is_none() =>
        {
            let strict = gog::folder::may_track_game(paths, name);
            let held = gog::folder::lock_owned(paths, name, strict, &|| false)?;
            if let Some(journal) = held.iter().find_map(|(_, state)| state.journal.as_ref()) {
                let name = name.to_owned();
                return Err(match journal.galaxy_install() {
                    Some(gog_id) => gog::folder::FolderError::UnsetMidInstall { name, gog_id },
                    None => gog::folder::FolderError::UnsetMidUpdate { name },
                }
                .into());
            }
            held
        }
        _ => Vec::new(),
    };

    let mut applied = Applied::default();
    // Checked under the lock, so a typo never gets written and the runner
    // cannot be removed between the check and the write.
    let mut env_global = None;
    let _build_guards = if let ConfigFile::Environment(name) = file {
        let global = GlobalConfig::load_or_default(paths)?.note(&mut applied.warnings);
        let build_guards = build_lock::config(
            paths,
            &global,
            new_setting(pairs, "runner"),
            new_setting(pairs, "dxvk"),
            new_setting(pairs, "vkd3d"),
        )?;
        applied.components = check(paths, &global, name, pairs, unset)?;
        env_global = Some(global);
        build_guards
    } else {
        Vec::new()
    };
    // Released before the config edit, like `rm`, so a crash in between
    // leaves an environment whose folder has no owner, which claiming heals.
    for (lock, _) in &gog {
        lock.release()?;
    }
    if let Err(err) = write_and_follow(
        paths,
        file,
        pairs,
        unset,
        env_global.as_ref(),
        guard.is_some(),
        &mut applied,
    ) {
        applied.failed = Some(err);
    }
    // Held through the desktop step, so its icon extraction runs under it.
    drop(guard);
    for key in &mut applied.not_set {
        if let Some(at) = unset.iter().position(|current| current == key) {
            *key = given_unset[at].to_owned();
        }
    }
    Ok(applied)
}

/// Refuses turning on, for an environment or a target, what this platform
/// can't do. Turning it off or unsetting it is fine, so a Linux environment
/// can be tidied on a Mac, and other keys leave these as they are.
fn refuse_unavailable(capabilities: Capabilities, pairs: &[(&str, &str)]) -> Result<()> {
    for (key, raw) in pairs {
        let field = key
            .strip_prefix("targets.")
            .and_then(|rest| rest.split_once('.'))
            .map_or(*key, |(_, field)| field);
        let feature = match field {
            "gamemode" if *raw == "true" => Feature::Gamemode,
            "mangohud" if *raw == "true" => Feature::Mangohud,
            "wayland" if *raw == "true" => Feature::Wayland,
            "gamescope" if *raw != "false" => Feature::Gamescope,
            field if field.starts_with("gamescope.") => Feature::Gamescope,
            "winetricks" if !matches!(raw.trim(), "" | "[]") => Feature::Winetricks,
            "dxvk" | "vkd3d" => Feature::Components,
            field if field == "emulation" || field.starts_with("emulation.") => Feature::Emulators,
            _ => continue,
        };
        capabilities.check(feature)?;
    }
    Ok(())
}

fn file_kind(file: ConfigFile) -> FileKind {
    match file {
        ConfigFile::Global => FileKind::Global,
        ConfigFile::Environment(_) => FileKind::Environment,
    }
}

/// The keys of a set as the current release names them.
fn current_names<'a>(
    file: ConfigFile,
    pairs: &[(&str, &'a str)],
    unset: &[&str],
) -> (Vec<(String, &'a str)>, Vec<String>) {
    let kind = file_kind(file);
    (
        pairs
            .iter()
            .map(|(key, raw)| (deprecated::current_name(kind, key), *raw))
            .collect(),
        unset
            .iter()
            .map(|key| deprecated::current_name(kind, key))
            .collect(),
    )
}

/// The part of `apply` that runs once components may have changed.
fn write_and_follow(
    paths: &Paths,
    file: ConfigFile,
    pairs: &[(&str, &str)],
    unset: &[&str],
    global: Option<&GlobalConfig>,
    held: bool,
    applied: &mut Applied,
) -> anyhow::Result<()> {
    // Compared by content, since a no-op edit leaves the file alone.
    let path = config_path(paths, file).ok().map(|(_, path)| path);
    let read = || path.as_ref().and_then(|path| std::fs::read(path).ok());
    let before = read();
    applied.not_set = update(paths, file, pairs, unset)?;
    applied.written = read() != before;
    if let (ConfigFile::Environment(name), Some(global)) = (file, global) {
        applied.desktop = desktop::apply_with(paths, name, held, global)?;
    }
    // Wine writes its version into a prefix, so an older build can choke on a
    // prefix a newer one set up. Wineo does not try to detect that.
    applied.changed_runner = changed_runner(pairs).map(str::to_owned);
    if let ConfigFile::Environment(name) = file {
        applied.running = Runtime::new(paths, name).is_running()?;
    }
    Ok(())
}

/// Validates environment settings and reconciles installed components before
/// the config is written. Callers hold the environment lock while checking
/// and updating, so the prefix and config cannot diverge during a launch.
pub fn check(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    pairs: &[(&str, &str)],
    unset: &[&str],
) -> anyhow::Result<Vec<Change>> {
    check_native(paths, global, name, pairs, unset)?;
    let runner = check_runner(paths, global, name, pairs)?;
    check_desktop(paths, name, pairs, unset)?;
    apply_components(
        paths,
        global,
        name,
        runner.as_ref().map(|(runner, _guard)| runner),
        pairs,
        unset,
    )
}

/// Settings that decide what the next launch runs, and against what. They all
/// have to exclude whatever is using the environment, so nothing launches
/// halfway between the old setting and the new one, and `dxvk` and `vkd3d`
/// additionally write into the prefix while they are applied.
pub fn changes_the_launch(pairs: &[(&str, &str)], unset: &[&str]) -> bool {
    ["prefix", "runner", "dxvk", "vkd3d"]
        .iter()
        .any(|key| pairs.iter().any(|(set, _)| set == key) || unset.contains(key))
}

/// Refuses a set that changes an Epic game's main program.
fn check_epic_program(
    paths: &Paths,
    name: &str,
    before: &EnvironmentConfig,
    pairs: &[(&str, &str)],
    unset: &[&str],
) -> Result<()> {
    let key = format!("targets.{}.exe", crate::epic::install::TARGET);
    if !pairs.iter().any(|(set, _)| *set == key) && !unset.contains(&key.as_str()) {
        return Ok(());
    }
    let current = before
        .targets
        .get(crate::epic::install::TARGET)
        .map(|target| target.exe.as_str());
    let after = value_after(current, pairs, unset, &key);
    crate::targets::check_epic_program(paths, name, before, after.as_deref())?;
    Ok(())
}

/// The value a key will hold once this set is written, so a check can look at
/// the result rather than at the change.
fn value_after(
    current: Option<&str>,
    pairs: &[(&str, &str)],
    unset: &[&str],
    key: &str,
) -> Option<String> {
    if unset.contains(&key) {
        return None;
    }
    pairs
        .iter()
        .rev()
        .find(|(set, _)| *set == key)
        .map(|(_, raw)| unquote(raw).to_owned())
        .or_else(|| current.map(str::to_owned))
}

/// `value_after` for a build name, kept as the writer stores it: quotes typed
/// into it are part of the name, so the install check refuses it before
/// anything is installed under the unquoted one.
fn build_after(
    current: Option<&str>,
    pairs: &[(&str, &str)],
    unset: &[&str],
    key: &str,
) -> Option<String> {
    if unset.contains(&key) {
        return None;
    }
    pairs
        .iter()
        .rev()
        .find(|(set, _)| *set == key)
        .map(|(_, raw)| (*raw).to_owned())
        .or_else(|| current.map(str::to_owned))
}

/// Applies `dxvk` and `vkd3d` before the config is written, so a failed
/// install leaves the config saying what the prefix actually has.
fn apply_components(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    runner: Option<&Runner>,
    pairs: &[(&str, &str)],
    unset: &[&str],
) -> anyhow::Result<Vec<Change>> {
    let environment = Environment::load(paths, name).ok();
    let config = environment.as_ref().map(|env| &env.config);
    let wanted = Wanted {
        dxvk: build_after(
            config.and_then(|config| config.wine()?.dxvk.as_deref()),
            pairs,
            unset,
            "dxvk",
        ),
        vkd3d: build_after(
            config.and_then(|config| config.wine()?.vkd3d.as_deref()),
            pairs,
            unset,
            "vkd3d",
        ),
    };
    // Nothing resolvable to check against, so leave it to the next launch.
    let Some(runner) = runner else {
        return Ok(Vec::new());
    };
    // A bottle never gets builds installed, so one this command doesn't
    // turn on or move to CrossOver is left for the launch to refuse, and
    // clearing one while another stays set still works.
    let touched = pairs
        .iter()
        .any(|(key, _)| matches!(*key, "dxvk" | "vkd3d" | "runner"));
    if runner.is_crossover() && !touched {
        return Ok(Vec::new());
    }
    // Refused whether or not there is a prefix to install into yet.
    install::check(name, runner, &wanted)?;
    let Some(prefix) = environment.as_ref().and_then(|env| env.prefix(paths).ok()) else {
        return Ok(Vec::new());
    };
    // A prefix that does not exist yet is left to the next launch, which
    // reconciles anyway.
    if !prefix::is_prefix(&runner.wine_prefix(&prefix)) {
        return Ok(Vec::new());
    }
    Ok(install::reconcile(
        paths, global, name, runner, &prefix, &wanted,
    )?)
}

/// The targets a set turns a desktop entry on for.
fn enabled_desktops(pairs: &[(&str, &str)]) -> Vec<String> {
    pairs
        .iter()
        .filter_map(|(key, raw)| {
            let (target, field) = key.strip_prefix("targets.")?.split_once('.')?;
            (field == "desktop" && unquote(raw) == "true").then(|| target.to_owned())
        })
        .collect()
}

/// Refuses a `desktop = true` whose target points at something that is not
/// there, before anything is written, so a typo never leaves a config asking
/// for an entry that could not be made. A target with no `exe` at all is left
/// to the schema, which requires one.
fn check_desktop(
    paths: &Paths,
    name: &str,
    pairs: &[(&str, &str)],
    unset: &[&str],
) -> anyhow::Result<()> {
    let enabled = enabled_desktops(pairs);
    let proxied_enabled = pairs.iter().any(|(key, raw)| {
        *key == "desktop"
            && unquote(raw) == "true"
            && Environment::load(paths, name)
                .is_ok_and(|environment| matches!(environment.config.kind, Kind::Proxied(_)))
    });
    if enabled.is_empty() && !proxied_enabled {
        return Ok(());
    }
    desktop::supported(paths)?;
    if proxied_enabled {
        return Ok(());
    }
    let environment = Environment::load(paths, name).ok();
    // The folder the targets will run in: a `prefix=` in the same command
    // moves them.
    let moved = pairs
        .iter()
        .rev()
        .find(|(key, _)| *key == "prefix")
        .map(|(_, raw)| new_prefix(paths, raw));
    let prefix = match moved {
        Some(moved) => moved,
        None => environment.as_ref().and_then(|env| env.prefix(paths).ok()),
    };
    let Some(prefix) = prefix else {
        return Ok(());
    };
    // No prefix yet means nothing to resolve against, so the next launch,
    // which reconciles anyway, is where this gets checked.
    if !prefix::holds_prefix(&prefix) {
        return Ok(());
    }
    for target in enabled {
        let current = environment
            .as_ref()
            .and_then(|env| env.config.targets.get(&target))
            .map(|target| target.exe.as_str());
        if let Some(exe) = value_after(current, pairs, unset, &format!("targets.{target}.exe")) {
            desktop::check(paths, &prefix, &exe)?;
        }
    }
    Ok(())
}

/// Refuses the keys a native environment can't have, with the same line its
/// config would be refused with, and checks the exes it is given the way a
/// launch resolves them. A Wine environment only has `emulation` refused.
fn check_native(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    pairs: &[(&str, &str)],
    unset: &[&str],
) -> anyhow::Result<()> {
    let Ok(environment) = Environment::load(paths, name) else {
        return Ok(());
    };
    match &environment.config.kind {
        Kind::Wine(_) => {
            if pairs
                .iter()
                .any(|(key, _)| key.split('.').next() == Some("emulation"))
            {
                bail!(wine_emulation_message(name));
            }
            return Ok(());
        }
        Kind::Proxied(proxied) => return check_proxied(name, proxied.launcher, pairs),
        Kind::Native => {}
    }
    if let Some((key, _)) = pairs.iter().find(|(key, _)| WINE_ONLY_KEYS.contains(key)) {
        bail!(native_key_message(name, key));
    }
    let mut targets: Vec<String> = pairs
        .iter()
        .filter_map(|(key, _)| {
            let (target, field) = key.strip_prefix("targets.")?.split_once('.')?;
            (field == "exe").then(|| target.to_owned())
        })
        .collect();
    targets.extend(enabled_desktops(pairs));
    for target in targets {
        let current = environment
            .config
            .targets
            .get(&target)
            .map(|target| target.exe.as_str());
        if let Some(exe) = value_after(current, pairs, unset, &format!("targets.{target}.exe")) {
            launch::check_native_exe(paths, global, name, &environment.config.env, &exe)?;
        }
    }
    Ok(())
}

/// Refuses every key a proxied environment can't have, with the same line
/// its config would be refused with.
fn check_proxied(name: &str, launcher: Launcher, pairs: &[(&str, &str)]) -> anyhow::Result<()> {
    for (key, _) in pairs {
        let top = key.split('.').next().unwrap_or(key);
        if !PROXIED_SETTABLE.contains(&top) {
            bail!(proxied_key_message(name, launcher, top));
        }
    }
    Ok(())
}

/// What `set` can change on a proxied environment.
const PROXIED_SETTABLE: [&str; 4] = ["tags", "title", "hooks", "desktop"];

pub fn changed_runner<'a>(pairs: &[(&'a str, &'a str)]) -> Option<&'a str> {
    pairs
        .iter()
        .rev()
        .find(|(key, _)| *key == "runner")
        .map(|(_, raw)| *raw)
}

/// Quoting is optional on the command line, so both spellings mean the same.
fn unquote(raw: &str) -> &str {
    raw.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            raw.strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(raw)
}

/// The value a string setting gets, as the writer stores it: quotes typed
/// into it are part of the name, which the checks then refuse.
fn new_setting<'a>(set: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    set.iter()
        .rev()
        .find(|(candidate, _)| *candidate == key)
        .map(|(_, raw)| *raw)
}

/// Settings only a Proton environment has anything to do with.
const PROTON_ONLY: [&str; 2] = ["gameid", "store"];

/// Resolves a new runner and refuses the settings that would not survive it:
/// a change across kinds, a bottle the new CrossOver can't run, or protonfixes
/// on something that is not Proton.
fn check_runner(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    pairs: &[(&str, &str)],
) -> anyhow::Result<Option<(Runner, Option<build_lock::Guard>)>> {
    let changed = changed_runner(pairs);
    let runners = Runners::new(paths, global)?;
    let environment = Environment::load(paths, name).ok();
    let current = environment.as_ref().and_then(|environment| {
        runners
            .resolve_locked(paths, &environment.wine().ok()?.runner)
            .ok()
    });

    let runner = match changed {
        Some(changed) => {
            let new = runners.resolve_locked(paths, changed)?;
            let mismatch = || CheckError::RunnerKindMismatch {
                current: match &current {
                    Some(current) => current.0.name().to_owned(),
                    None => environment
                        .as_ref()
                        .and_then(|environment| Some(environment.wine().ok()?.runner.clone()))
                        .unwrap_or_default(),
                },
                changed: changed.to_owned(),
                kind: new.0.kind_name().to_owned(),
            };
            // A wine prefix has no `pfx/`, and a Proton one keeps nothing
            // where a plain wine looks for it, so crossing kinds is worse
            // than not migrating.
            if let Some(current) = &current
                && !current.0.is_crossover()
                && !new.0.is_crossover()
                && current.0.is_proton() != new.0.is_proton()
            {
                bail!(mismatch());
            }
            // A bottle is neither, and is told by its folder, so this holds
            // when the current runner doesn't resolve. A folder that isn't
            // there yet is built by the next start, in the new layout.
            let prefix = pairs
                .iter()
                .rev()
                .find(|(key, _)| *key == "prefix")
                .and_then(|(_, raw)| new_prefix(paths, raw))
                .or_else(|| environment.as_ref()?.prefix(paths).ok());
            if let Some(prefix) = prefix {
                let bottle = crate::crossover::bottle::marks(&prefix);
                if (new.0.is_crossover() || bottle)
                    && prefix::check_layout(&new.0, &prefix).is_err()
                {
                    bail!(mismatch());
                }
                // As import checks one: a bottle this app can't run would
                // only fail at the next start, on Preview without a word.
                if new.0.is_crossover() {
                    crate::crossover::bottle::check_runs_if_made(new.0.name(), &prefix)?;
                }
            }
            new
        }
        // Nothing resolvable to check against, and the write is still valid
        // TOML, so this is not the place to complain.
        None => match current {
            Some(current) => current,
            None => return Ok(None),
        },
    };
    let proton_only = pairs.iter().any(|(key, _)| PROTON_ONLY.contains(key));

    if proton_only && !runner.0.is_proton() {
        let key = pairs
            .iter()
            .find_map(|(key, _)| PROTON_ONLY.contains(key).then_some(*key))
            .expect("checked above");
        fail!(
            "core-config-key-proton",
            key,
            name,
            runner = runner.0.name()
        );
    }
    Ok(Some(runner))
}

/// Where a `prefix=` setting would point.
/// Refuses a CrossOver environment's folder that is a bottle outside the
/// prefix root, as `import --adopt` does: one elsewhere, like a portable
/// folder's or the CrossOver app's own, is brought in as a copy.
fn check_bottle_in_root(paths: &Paths, prefix: &std::path::Path) -> anyhow::Result<()> {
    // Resolved first, as the sharing check does, so a `..` past a folder
    // not made yet, or a symlink, is judged by where it lands.
    let prefix = crate::paths::resolve(prefix);
    if crate::crossover::bottle::is_bottle(&prefix)
        && !crate::import::inside_prefix_root(
            paths,
            &GlobalConfig::load_or_default(paths)?.config,
            &prefix,
        )?
    {
        return Err(Error::CrossOver(crate::crossover::text::use_import(&prefix)).into());
    }
    Ok(())
}

pub fn new_prefix(paths: &Paths, raw: &str) -> Option<PathBuf> {
    // As the writer stores it: quotes in the value are part of the path.
    paths.absolute(raw).ok()
}

/// Applies `key=value` settings and removals to a config file, keeping its
/// formatting. Nothing is written unless the result passes validation.
/// Returns the keys asked to be removed that weren't set.
pub fn update(
    paths: &Paths,
    file: ConfigFile,
    set: &[(&str, &str)],
    unset: &[&str],
) -> Result<Vec<String>> {
    update_with_target(paths, file, set, unset, |path, target, contents| {
        files::write_config(path, target, contents)
    })
}

/// Records the answer to the offer to use runners from Steam, Heroic, and
/// Lutris, keeping the global config's formatting like any other edit.
pub fn set_external_runners(paths: &Paths, on: bool) -> Result<()> {
    let value = if on { "true" } else { "false" };
    update(
        paths,
        ConfigFile::Global,
        &[("external_runners", value)],
        &[],
    )
    .map(|_| ())
}

#[cfg(test)]
fn update_with_writer(
    paths: &Paths,
    file: ConfigFile,
    set: &[(&str, &str)],
    unset: &[&str],
    write: impl FnOnce(&std::path::Path, &str) -> Result<()>,
) -> Result<Vec<String>> {
    update_with_target(paths, file, set, unset, |path, _, contents| {
        write(path, contents)
    })
}

/// `write` gets the config's path, the target its lock was keyed on, and the
/// new contents.
fn update_with_target(
    paths: &Paths,
    file: ConfigFile,
    set: &[(&str, &str)],
    unset: &[&str],
    write: impl FnOnce(&std::path::Path, &std::path::Path, &str) -> Result<()>,
) -> Result<Vec<String>> {
    let (scope, path) = config_path(paths, file)?;
    // Read under the lock, so a change or a removal that lands in the meantime
    // is built on or refused rather than overwritten.
    let guard = Locks::new(paths).config(&path)?;
    let text = files::read_to_string_optional(&path).context(|| text!("core-files-read", path))?;
    if text.is_none()
        && let ConfigFile::Environment(env) = file
    {
        return Err(Error::UnknownEnvironment(env.to_owned()));
    }
    let mut doc = match &text {
        Some(text) => {
            config::check_schema(&path, text)?;
            text.parse().map_err(|source| Error::ConfigParse {
                path: path.clone(),
                source: Box::new(source),
            })?
        }
        None => config::new_document(),
    };
    let before = doc.to_string();
    let targets_before = target_names(&doc);
    // Edits use the current names, whichever one was given. The file keeps
    // the spelling it has, since an older release only knows the old one.
    let renamed = deprecated::rename_document(file_kind(file), &path, &mut doc)?;
    let given_unset = unset;
    let (set, unset) = current_names(file, set, unset);
    let set: Vec<(&str, &str)> = set
        .iter()
        .map(|(key, value)| (key.as_str(), *value))
        .collect();
    let set = set.as_slice();

    if scope == Scope::Environment {
        edit::check_new_emulation(&doc, set)?;
    }
    for (key, value) in set {
        let value = match (scope, *key) {
            // Stored the same way `wineo new` writes them.
            (Scope::Environment, "prefix") => paths.store_prefix(&paths.absolute(value)?)?,
            (Scope::Environment, "emulation.rom") if !value.is_empty() => {
                paths.store(&paths.absolute(value)?)?
            }
            (Scope::Global, "defaults.prefix_root") => {
                let dir = paths.absolute(value)?;
                paths.check_prefix_root(&dir)?;
                paths.store(&dir)?
            }
            // GOG games live in the host library, so this is never
            // relative to a portable folder.
            (Scope::Global, "defaults.games_root") => paths.contract(&paths.absolute(value)?)?,
            (Scope::Global, "epic.legendary") if value.is_empty() => {
                return Err(crate::edit::EditError::InvalidValue {
                    key: "epic.legendary".to_owned(),
                    reason: text!("core-config-value-legendary"),
                }
                .into());
            }
            // Resolved now, so it names the same file wherever wineo runs.
            (Scope::Global, "epic.legendary") => paths.contract(&paths.absolute(value)?)?,
            (Scope::Environment, key)
                if key.starts_with("targets.")
                    && (key.ends_with(".exe") || key.ends_with(".cwd")) =>
            {
                paths.store_value(value)?
            }
            _ => (*value).to_owned(),
        };
        edit::set(&mut doc, scope, key, &value)?;
    }
    if paths.portable_root().is_some() && scope == Scope::Environment {
        for (key, _) in set {
            let Some((target, "desktop")) = key
                .strip_prefix("targets.")
                .and_then(|rest| rest.rsplit_once('.'))
            else {
                continue;
            };
            let enabled = doc
                .get("targets")
                .and_then(|targets| targets.get(target))
                .and_then(|table| table.get("desktop"))
                .and_then(|value| value.as_bool());
            if enabled == Some(true) {
                return Err(Error::PortableDesktop);
            }
        }
    }
    let mut missing = Vec::new();
    for (key, given) in unset.iter().zip(given_unset) {
        if !edit::unset(&mut doc, scope, key)? {
            missing.push((*given).to_owned());
        }
    }
    deprecated::restore_document(&mut doc, &renamed);

    let mut updated = doc.to_string();
    let changed = updated != before;
    if changed {
        config::stamp_schema(&mut doc);
        updated = doc.to_string();
    }
    let (global, environment) = match scope {
        Scope::Global => (Some(GlobalConfig::parse(&path, &updated)?), None),
        Scope::Environment => {
            let environment = EnvironmentConfig::parse(&path, &updated)?;
            if let (ConfigFile::Environment(name), Some(text)) = (file, &text) {
                let before = EnvironmentConfig::parse(&path, text)?;
                if let Some(emulation) = &environment.emulation {
                    edit::check_emulation(before.emulation.as_ref(), emulation, set)?;
                }
                let after = environment
                    .targets
                    .get(crate::epic::install::TARGET)
                    .map(|target| target.exe.as_str());
                if after.is_some() {
                    crate::targets::check_epic_program(paths, name, &before, after)?;
                }
            }
            (None, Some(environment))
        }
    };
    let cleanup = match file {
        ConfigFile::Environment(env) => {
            let targets_after = target_names(&doc);
            let removed: Vec<String> = targets_before.difference(&targets_after).cloned().collect();
            if removed.is_empty() {
                None
            } else {
                Some(TargetCleanup::prepare(paths, env, removed)?)
            }
        }
        ConfigFile::Global => None,
    };
    if changed {
        let wine = environment.as_ref().and_then(EnvironmentConfig::wine);
        let runner = match scope {
            Scope::Global if set.iter().any(|(key, _)| *key == "defaults.runner") => global
                .as_ref()
                .map(|global| global.defaults.runner.as_str()),
            Scope::Environment if set.iter().any(|(key, _)| *key == "runner") => {
                wine.map(|wine| wine.runner.as_str())
            }
            _ => None,
        };
        let dxvk = set
            .iter()
            .any(|(key, _)| *key == "dxvk")
            .then(|| wine.and_then(|wine| wine.dxvk.as_deref()))
            .flatten();
        let vkd3d = set
            .iter()
            .any(|(key, _)| *key == "vkd3d")
            .then(|| wine.and_then(|wine| wine.vkd3d.as_deref()))
            .flatten();
        if runner.is_some() || dxvk.is_some() || vkd3d.is_some() {
            let loaded_global;
            let global = match &global {
                Some(global) => global,
                // `apply` has reported a fallback already, and nothing else
                // gets here with an environment's settings and no global.
                None => {
                    loaded_global = GlobalConfig::load_or_default(paths)?.config;
                    &loaded_global
                }
            };
            write_with_build_locks(paths, global, runner, dxvk, vkd3d, || {
                write(&path, guard.config_target(), &updated)
            })?;
        } else {
            write(&path, guard.config_target(), &updated)?;
        }
    }
    if let Some(cleanup) = cleanup {
        cleanup.finish()?;
    }
    Ok(missing)
}

fn write_with_build_locks(
    paths: &Paths,
    global: &GlobalConfig,
    runner: Option<&str>,
    dxvk: Option<&str>,
    vkd3d: Option<&str>,
    write: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let _guards = build_lock::config(paths, global, runner, dxvk, vkd3d)?;
    write()
}

fn target_names(doc: &DocumentMut) -> BTreeSet<String> {
    doc.get("targets")
        .and_then(|targets| targets.as_table_like())
        .map(|targets| targets.iter().map(|(name, _)| name.to_owned()).collect())
        .unwrap_or_default()
}

fn config_path(paths: &Paths, file: ConfigFile) -> Result<(Scope, PathBuf)> {
    match file {
        ConfigFile::Global => Ok((Scope::Global, paths.global_config())),
        ConfigFile::Environment(env) => {
            if !name::is_valid(env) {
                return Err(Error::InvalidName(env.to_owned()));
            }
            Ok((Scope::Environment, paths.environment_config(env)))
        }
    }
}

#[cfg(test)]
mod tests;
