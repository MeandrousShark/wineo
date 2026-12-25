//! Review and copy a registered environment without running its prefix.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use toml_edit::{DocumentMut, TableLike, Value};

use crate::art::StagedArt;
use crate::build_lock;
use crate::cancel::Token;
use crate::config::{EnvironmentConfig, GlobalConfig, Kind};
use crate::edit;
use crate::environment::Environment;
use crate::import::{self, ExternalDependency, ImportLayout, ImportProgress};
use crate::name;
use crate::operation::{Locks, Operation};
use crate::paths::{self, Paths};
use crate::runners::Runners;
use crate::runtime::Runtime;
use crate::settings;
use crate::source::{GAME_TAG, Source};
use crate::stage::PrefixCopy;
use crate::text::{Message, Say, Text, fail, list, text};

pub use crate::import::Cancelled as Canceled;

#[derive(Debug, Clone)]
pub struct CloneInspection {
    pub source_name: String,
    pub new_name: String,
    pub source_root: PathBuf,
    pub destination: PathBuf,
    pub runner: String,
    pub layout: ImportLayout,
    pub targets: Vec<String>,
    pub external_dependencies: Vec<ExternalDependency>,
    pub external_target_paths: Vec<String>,
    pub changed_settings: Vec<Text>,
    pub literal_source_paths: Vec<String>,
    /// Whether the source has art, which is copied along.
    pub art: bool,
    source_config: String,
    prefix: import::Inspection,
    config_text: String,
}

pub fn inspect(
    paths: &Paths,
    global: &GlobalConfig,
    source_name: &str,
    new_name: &str,
    destination: Option<&Path>,
) -> Result<CloneInspection> {
    if !name::is_valid(new_name) {
        fail!("core-clone-name-invalid", name = new_name);
    }
    Environment::ensure_exists(paths, source_name)?;
    let source_path = paths.environment_config(source_name);
    let source_config =
        fs::read_to_string(&source_path).say(|| text!("core-files-read", path = source_path))?;
    let config = EnvironmentConfig::parse(&source_path, &source_config)?;
    let wine = config.require_wine(source_name)?;
    let configured_root = paths.config_path(&wine.prefix)?;
    // A bottle is checked against its runner, which has to be CrossOver,
    // and so is an environment that names CrossOver.
    let (runner, _runner_guard) = if import::root_layout_ambiguous(&configured_root)
        || crate::crossover::bottle::claims(&wine.runner, &configured_root)
    {
        let (runner, guard) = Runners::new(paths, global)?.resolve_locked(paths, &wine.runner)?;
        (Some(runner), guard)
    } else {
        (None, None)
    };
    let prefix = import::inspect_root(&configured_root, runner.as_ref(), wine.arch)?;
    if paths::resolve(&configured_root) != prefix.source_root {
        fail!("core-clone-root-mismatch");
    }
    let source_root = prefix.source_root.clone();
    let destination = match destination {
        Some(path) => paths::resolve(&absolute(path)?),
        None => paths::resolve(&global.prefix_root(paths)?.join(new_name)),
    };
    paths.check_prefix(&destination)?;
    import::reject_overlapping_paths(&source_root, &destination)?;
    if destination.exists() {
        fail!("core-clone-destination-exists", path = destination);
    }
    if paths.environment_config(new_name).exists() {
        fail!("core-error-environment-exists", name = new_name);
    }
    let art = paths.art_dir(new_name);
    if fs::symlink_metadata(&art).is_ok() {
        fail!("core-clone-art-exists", path = art);
    }
    check_shared_configs(paths, new_name, [&source_root, &destination])?;
    crate::environment::check_destination(paths, new_name, &destination)?;

    let mut review = review_config(paths, &config, &source_root);
    if config.heroic_id.is_some() {
        review
            .changed_settings
            .insert(1, text!("core-clone-heroic-id-removed"));
    }
    let ConfigReview {
        changed_settings,
        external_target_paths,
        literal_source_paths,
    } = review;
    let (config_text, game_tag) = transform_config(
        paths,
        paths,
        &source_config,
        &config,
        &source_root,
        &destination,
        false,
    )?;
    let mut changed_settings = changed_settings;
    if game_tag {
        changed_settings.push(game_tag_added());
    }
    Ok(CloneInspection {
        source_name: source_name.to_owned(),
        new_name: new_name.to_owned(),
        source_root,
        destination,
        runner: wine.runner.clone(),
        layout: prefix.layout,
        targets: config.targets.keys().cloned().collect(),
        external_dependencies: prefix.external_dependencies.clone(),
        external_target_paths,
        changed_settings,
        literal_source_paths,
        art: fs::symlink_metadata(paths.art_dir(source_name)).is_ok(),
        source_config,
        prefix,
        config_text,
    })
}

pub fn execute_reviewed(
    paths: &Paths,
    global: &GlobalConfig,
    reviewed: &CloneInspection,
    cancel: &Token,
    mut progress: impl FnMut(ImportProgress),
) -> Result<Environment> {
    // The review is checked once, under the locks. A second full read before
    // locking would only repeat that check.
    let locks = Locks::new(paths);
    let mut operation = locks.acquire(
        Operation::Create,
        &reviewed.new_name,
        &[&reviewed.source_root, &reviewed.destination],
    )?;
    let _source_config_lock = locks.config(&paths.environment_config(&reviewed.source_name))?;
    let current = inspect(
        paths,
        global,
        &reviewed.source_name,
        &reviewed.new_name,
        Some(&reviewed.destination),
    )?;
    ensure_same(reviewed, &current)?;
    for shared in shared_names(
        paths,
        &reviewed.new_name,
        [&reviewed.source_root, &reviewed.destination],
    )? {
        Runtime::new(paths, &shared).check_quiet(&shared)?;
    }
    Runtime::new(paths, &reviewed.new_name).check_quiet(&reviewed.new_name)?;
    // Resolved before copying, since a copied bottle needs cxbottle after.
    let bottle = if crate::crossover::bottle::is_bottle(&reviewed.source_root) {
        Some(Runners::new(paths, global)?.resolve_locked(paths, &reviewed.runner)?)
    } else {
        None
    };
    import::check_cancelled(cancel)?;
    let _publish_lock = PrefixCopy {
        source: &reviewed.source_root,
        destination: &reviewed.destination,
        layout: reviewed.layout,
        links: &import::Links::for_paths(paths),
        staging_prefix: ".wineo-clone-",
        label: "clone",
    }
    .run(cancel, &mut progress, |progress| {
        if import::fingerprint_with(&reviewed.source_root, cancel, progress)?
            != reviewed.prefix.fingerprint
        {
            fail!("core-import-changed-in-copy", path = reviewed.source_root);
        }
        let text = fs::read_to_string(paths.environment_config(&reviewed.source_name))?;
        if text != reviewed.source_config {
            fail!("core-clone-source-config-changed");
        }
        Ok(())
    })?;
    if let Some((runner, _)) = &bottle {
        import::restore_copied_bottle(runner, &reviewed.destination)?;
    }
    progress(ImportProgress::Finished {
        entries: reviewed.prefix.fingerprint.entries,
    });

    let art = StagedArt::stage(
        &locks,
        &paths.art_dir(&reviewed.source_name),
        &paths.art_dir(&reviewed.new_name),
    )
    .and_then(StagedArt::publish)
    .map_err(|err| {
        text!(
            "core-clone-left-by-art",
            error = Message::top_error(&err),
            prefix = reviewed.destination
        )
    })?;

    let config_path = paths.environment_config(&reviewed.new_name);
    // What's left for the user to move aside when registering fails.
    let left = if art.is_some() { "both" } else { "prefix" };
    let art = paths.art_dir(&reviewed.new_name);
    let (prefix, config) = (&reviewed.destination, &config_path);
    let _config_lock = locks.config(&config_path).map_err(|err| {
        let error = Message::top_error(&err);
        text!("core-clone-left-lock", left, prefix, art, config, error)
    })?;
    if config_path.exists() {
        fail!("core-clone-left-config", left, prefix, art, config);
    }
    let parsed = EnvironmentConfig::parse(&config_path, &reviewed.config_text)?;
    let wine = parsed.require_wine(&reviewed.new_name)?;
    let _build_guards = build_lock::wine(paths, global, wine).map_err(|err| {
        let error = Message::of_error(&err);
        text!("core-clone-left-unregistered", left, prefix, art, error)
    })?;
    import::write_config_once(&config_path, &reviewed.config_text).map_err(|err| {
        let error = Message::top(&err);
        text!("core-clone-left-unregistered", left, prefix, art, error)
    })?;
    operation.relabel(Operation::Configure).map_err(|err| {
        let error = Message::top_error(&err);
        text!("core-clone-unfinished", prefix, config, error)
    })?;
    let environment = Environment::load(paths, &reviewed.new_name)?;
    crate::library_lifecycle::fresh_warning(paths, &reviewed.new_name, |warning| {
        progress(ImportProgress::Warning(warning));
    });
    Ok(environment)
}

fn ensure_same(expected: &CloneInspection, actual: &CloneInspection) -> Result<()> {
    import::ensure_same_review(&expected.prefix, &actual.prefix)?;
    if expected.source_config != actual.source_config
        || expected.config_text != actual.config_text
        || expected.source_root != actual.source_root
        || expected.destination != actual.destination
    {
        fail!("core-clone-review-changed");
    }
    Ok(())
}

/// The review's line for a desktop entry the copy doesn't get.
fn desktop_disabled(target: &str) -> Text {
    let setting = format!("targets.{target}.desktop");
    text!("core-clone-desktop-disabled", setting)
}

/// The review's line for a copy that was given the `game` tag.
pub(crate) fn game_tag_added() -> Text {
    text!("core-clone-game-tag-added")
}

/// What copying a config changes or leaves pointing elsewhere, for a review.
pub(crate) struct ConfigReview {
    pub changed_settings: Vec<Text>,
    pub external_target_paths: Vec<String>,
    pub literal_source_paths: Vec<String>,
}

/// Reviews `config` read through `from` for a copy of the prefix at `source_root`.
pub(crate) fn review_config(
    from: &Paths,
    config: &EnvironmentConfig,
    source_root: &Path,
) -> ConfigReview {
    let mut changed_settings = vec![text!("core-clone-setting", setting = "prefix")];
    // A copy shares the original game folder without owning it.
    if config.gog_id.is_some() {
        changed_settings.push(text!("core-clone-gog-id-removed"));
    }
    if config.epic_id.is_some() {
        // The copy runs the same game folder as a plain environment, which
        // Epic's login never reaches.
        changed_settings.push(text!("core-clone-epic-id-removed"));
    }
    let mut external_target_paths = Vec::new();
    let mut literal_source_paths = Vec::new();
    let source_path = source_root.to_string_lossy();
    for (key, value) in &config.env {
        if value.contains(source_path.as_ref()) {
            literal_source_paths.push(format!("env.{key}"));
        }
    }
    for (key, target) in &config.targets {
        for (field, raw) in [("exe", Some(&target.exe)), ("cwd", target.cwd.as_ref())] {
            let Some(raw) = raw else { continue };
            let Some(path) = stored_path(from, raw) else {
                continue;
            };
            if !paths::resolve(&path).starts_with(source_root) {
                external_target_paths.push(format!("targets.{key}.{field}: {raw}"));
            }
        }
        for (index, arg) in target.args.iter().enumerate() {
            if arg.contains(source_path.as_ref()) {
                literal_source_paths.push(format!("targets.{key}.args[{index}]"));
            }
        }
        if target.desktop {
            changed_settings.push(desktop_disabled(key));
        }
    }
    ConfigReview {
        changed_settings,
        external_target_paths,
        literal_source_paths,
    }
}

/// `source`, read through `from`, rewritten for a copy at `destination`
/// written through `to`. Internal target paths follow the copy and desktop
/// entries are turned off.
pub(crate) fn transform_config(
    from: &Paths,
    to: &Paths,
    source: &str,
    config: &EnvironmentConfig,
    source_root: &Path,
    destination: &Path,
    keep_heroic_id: bool,
) -> Result<(String, bool)> {
    let mut doc: DocumentMut = source.parse()?;
    let prefix = to.store_prefix(destination)?;
    edit::store_value(doc.as_table_mut(), "prefix", Value::from(prefix));
    if !keep_heroic_id {
        doc.as_table_mut().remove("heroic_id");
    }
    doc.as_table_mut().remove("gog_id");
    doc.as_table_mut().remove("epic_id");
    if let Some(targets) = doc
        .get_mut("targets")
        .and_then(|item| item.as_table_like_mut())
    {
        for (name, target) in &config.targets {
            let table = targets
                .get_mut(name)
                .and_then(|item| item.as_table_like_mut())
                .say(|| text!("core-clone-target-shape", name))?;
            for (field, old) in [("exe", Some(&target.exe)), ("cwd", target.cwd.as_ref())] {
                if let Some(old) = old
                    .map(|old| rebase(from, to, old, source_root, destination))
                    .transpose()?
                    .flatten()
                {
                    replace_existing(table, field, Value::from(old))?;
                }
            }
            if target.desktop {
                replace_existing(table, "desktop", Value::from(false))?;
            }
        }
    }
    crate::config::stamp_schema(&mut doc);
    let game_tag = keep_game(&mut doc, config)?;
    Ok((doc.to_string(), game_tag))
}

/// Adds the `game` tag to a copy's `doc` when the source counted as a game
/// and the copy, with its ids removed, wouldn't without it. Returns whether
/// it did. The tag keeps the copy a game for the app, which reads Play and
/// the Progress row from the ids a copy drops. A copy that counts already,
/// or already has the tag, is left alone: a repeated tag fails validation.
fn keep_game(doc: &mut DocumentMut, source: &EnvironmentConfig) -> Result<bool> {
    let source_counts = Source::of(source, None).counts_as_game(&source.tags);
    let copy = EnvironmentConfig::parse(Path::new("<clone>"), &doc.to_string())?;
    let add = source_counts && !Source::of(&copy, None).counts_as_game(&copy.tags);
    if add {
        settings::add_tag(doc, GAME_TAG);
        EnvironmentConfig::parse(Path::new("<clone>"), &doc.to_string())?;
    }
    Ok(add)
}

/// What copying a native environment's config changes, and its config for
/// the copy. It has no prefix, so only desktop entries are turned off and,
/// unless kept, the Heroic id dropped.
pub(crate) fn native_config(
    source: &str,
    config: &EnvironmentConfig,
    keep_heroic_id: bool,
) -> Result<(Vec<Text>, String)> {
    let mut changed = Vec::new();
    let mut doc: DocumentMut = source.parse()?;
    if !keep_heroic_id && doc.as_table_mut().remove("heroic_id").is_some() {
        changed.push(text!("core-clone-heroic-id-removed"));
    }
    // A copy shares the original game folder without owning it.
    if doc.as_table_mut().remove("gog_id").is_some() {
        changed.push(text!("core-clone-gog-id-removed"));
    }
    if let Some(targets) = doc
        .get_mut("targets")
        .and_then(|item| item.as_table_like_mut())
    {
        for (name, target) in &config.targets {
            if !target.desktop {
                continue;
            }
            let table = targets
                .get_mut(name)
                .and_then(|item| item.as_table_like_mut())
                .say(|| text!("core-clone-target-shape", name))?;
            replace_existing(table, "desktop", Value::from(false))?;
            changed.push(desktop_disabled(name));
        }
    }
    crate::config::stamp_schema(&mut doc);
    if keep_game(&mut doc, config)? {
        changed.push(game_tag_added());
    }
    Ok((changed, doc.to_string()))
}

/// A reviewed copy of a native environment under a new name.
#[derive(Debug, Clone)]
pub struct NativeCloneInspection {
    pub source_name: String,
    pub new_name: String,
    pub targets: Vec<String>,
    pub changed_settings: Vec<Text>,
    /// Whether the source has art, which is copied along.
    pub art: bool,
    source_config: String,
    config_text: String,
}

/// Reviews cloning a native environment, which is its config and art.
pub fn inspect_native(
    paths: &Paths,
    source_name: &str,
    new_name: &str,
) -> Result<NativeCloneInspection> {
    if !name::is_valid(new_name) {
        fail!("core-clone-name-invalid", name = new_name);
    }
    Environment::ensure_exists(paths, source_name)?;
    let source_path = paths.environment_config(source_name);
    let source_config =
        fs::read_to_string(&source_path).say(|| text!("core-files-read", path = source_path))?;
    let config = EnvironmentConfig::parse(&source_path, &source_config)?;
    match &config.kind {
        Kind::Native => {}
        Kind::Wine(_) => fail!("core-clone-not-native", name = source_name),
        Kind::Proxied(_) => return Err(config.no_prefix(source_name).into()),
    }
    if paths.environment_config(new_name).exists() {
        fail!("core-error-environment-exists", name = new_name);
    }
    let art = paths.art_dir(new_name);
    if fs::symlink_metadata(&art).is_ok() {
        fail!("core-clone-art-exists", path = art);
    }
    let (changed_settings, config_text) = native_config(&source_config, &config, false)?;
    Ok(NativeCloneInspection {
        source_name: source_name.to_owned(),
        new_name: new_name.to_owned(),
        targets: config.targets.keys().cloned().collect(),
        changed_settings,
        art: fs::symlink_metadata(paths.art_dir(source_name)).is_ok(),
        source_config,
        config_text,
    })
}

/// Clones a reviewed native environment. The art is published before the
/// config, which registers the copy.
pub fn execute_native(
    paths: &Paths,
    reviewed: &NativeCloneInspection,
    mut warnings: impl FnMut(Message),
) -> Result<Environment> {
    let locks = Locks::new(paths);
    let _operation = locks.acquire(Operation::Create, &reviewed.new_name, &[])?;
    let _source_config_lock = locks.config(&paths.environment_config(&reviewed.source_name))?;
    let current = inspect_native(paths, &reviewed.source_name, &reviewed.new_name)?;
    if current.source_config != reviewed.source_config
        || current.config_text != reviewed.config_text
    {
        fail!("core-clone-review-changed");
    }
    let art = StagedArt::stage(
        &locks,
        &paths.art_dir(&reviewed.source_name),
        &paths.art_dir(&reviewed.new_name),
    )
    .and_then(StagedArt::publish)?;
    let config_path = paths.environment_config(&reviewed.new_name);
    let _config_lock = locks.config(&config_path).map_err(|err| -> anyhow::Error {
        match &art {
            Some(art) => text!("core-clone-left-art", error = Message::of_error(&err), art).into(),
            None => err.into(),
        }
    })?;
    import::write_config_once(&config_path, &reviewed.config_text).map_err(|err| match &art {
        Some(art) => text!("core-clone-left-art", error = Message::top(&err), art).into(),
        None => err,
    })?;
    let environment = Environment::load(paths, &reviewed.new_name)?;
    crate::library_lifecycle::fresh_warning(paths, &reviewed.new_name, |warning| {
        warnings(warning);
    });
    Ok(environment)
}

fn replace_existing(table: &mut dyn TableLike, field: &str, mut new: Value) -> Result<()> {
    let old = table
        .get_mut(field)
        .and_then(|item| item.as_value_mut())
        .say(|| text!("core-clone-target-field", field))?;
    *new.decor_mut() = old.decor().clone();
    *old = new;
    Ok(())
}

/// Where a target path points, for the paths that can point into a prefix.
/// Outside portable mode only absolute paths and `~/...` qualify, as before.
fn stored_path(paths: &Paths, value: &str) -> Option<PathBuf> {
    if paths.portable_root().is_some() {
        return paths.resolve_stored(value).ok().flatten();
    }
    let path = paths.expand(value);
    path.is_absolute().then_some(path)
}

fn rebase(
    from: &Paths,
    to: &Paths,
    value: &str,
    source_root: &Path,
    destination: &Path,
) -> Result<Option<String>> {
    if from.portable_root().is_none() && !Path::new(value).is_absolute() {
        return Ok(None);
    }
    let Some(path) = stored_path(from, value) else {
        return Ok(None);
    };
    let Ok(relative) = paths::resolve(&path)
        .strip_prefix(source_root)
        .map(Path::to_owned)
    else {
        return Ok(None);
    };
    let rebased = destination.join(relative);
    if to.portable_root().is_some() {
        return Ok(Some(to.store(&rebased)?));
    }
    Ok(Some(rebased.to_string_lossy().into_owned()))
}

fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).say(|| text!("core-files-resolve", path))
}

fn check_shared_configs(paths: &Paths, name: &str, prefixes: [&Path; 2]) -> Result<()> {
    shared_names(paths, name, prefixes).map(|_| ())
}

fn shared_names(paths: &Paths, name: &str, prefixes: [&Path; 2]) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for prefix in prefixes {
        let sharing = crate::environment::checked_sharing(paths, name, prefix).map_err(|err| {
            if let crate::error::Error::UnreadableEnvironments(names) = err {
                let names = list(&names, text!("core-list-comma"));
                text!("core-clone-environments-unreadable", names).into()
            } else {
                anyhow::Error::from(err)
            }
        })?;
        for shared in sharing.names {
            if !names.contains(&shared) {
                names.push(shared);
            }
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests;
