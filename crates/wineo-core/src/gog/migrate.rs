//! Moving the GOG games Heroic installed into wineo.
//!
//! `plan` reads Heroic's records and the game folder and works out what
//! migrating one game does, without writing anything or taking locks:
//! attach it to the environment that already runs it, or create one from
//! Heroic's settings through the Heroic import plans, and adopt or reclaim
//! the folder's state. A frontend may edit a new environment's plan, then
//! `apply` does it.
//!
//! Lock order: the adoption lock, the environment's operation lock, the
//! folder's in-use lock, its state lock, then the config lock.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

use super::folder::{
    self, AdoptionLock, Committed, FolderLock, FolderState, Platform, Product, ProductStatus, Track,
};
use super::names;
use crate::cancel::Token;
use crate::config::{Arch, GlobalConfig};
use crate::environment::{self, Environment, GogIdRecord};
use crate::files;
use crate::heroic::{HeroicGogEntry, HeroicGogGame, HeroicImport, HeroicSource, InputFingerprint};
use crate::heroic_import::{self, GamePlan, NativePlan, Options, Registered, default_name};
use crate::import::ImportProgress;
use crate::launch;
use crate::operation::{Guard, Locks, Operation};
use crate::paths::{self, Paths};
use crate::runtime::Runtime;
use crate::text::{Message, Say, Text, fail, list, text};

/// Refusals a frontend may want to tell apart. Folder refusals (owned by
/// another environment, overlapping another game, something running from
/// the folder) are `FolderError`s.
#[derive(Debug)]
pub enum MigrateError {
    Portable,
    Running {
        name: String,
    },
    MissingFolder(PathBuf),
    MissingInfo {
        folder: PathBuf,
        file: String,
    },
    IdMismatch {
        folder: PathBuf,
        expected: String,
        /// Empty when the folder names no game.
        found: String,
    },
    NoPlayTask {
        info: PathBuf,
    },
    BadPlayTask {
        info: PathBuf,
        detail: Text,
    },
    Ambiguous {
        gog_id: String,
        names: Vec<String>,
    },
    OtherGame {
        name: String,
        gog_id: String,
        other: String,
    },
    /// A config recording the game that wineo can't load.
    Unloadable {
        name: String,
        gog_id: String,
        detail: Message,
    },
    StateOtherGame {
        folder: PathBuf,
        gog_id: String,
        /// Empty when the state records no game.
        other: String,
    },
    /// A new Windows environment has no runner chosen yet.
    NeedsRunner,
    /// A new Windows environment's plan copies the prefix.
    PrefixCopied,
    Changed(Changed),
}

impl MigrateError {
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::Portable => text!("core-gog-host-only"),
            Self::Running { name } => text!("core-gog-migrate-running", name),
            Self::MissingFolder(folder) => text!("core-gog-migrate-no-folder", folder),
            Self::MissingInfo { folder, file } => text!("core-gog-migrate-no-info", folder, file),
            Self::IdMismatch {
                folder,
                expected,
                found,
            } if found.is_empty() => text!("core-gog-migrate-id-none", folder, expected),
            Self::IdMismatch {
                folder,
                expected,
                found,
            } => text!("core-gog-migrate-id-mismatch", folder, found, expected),
            Self::NoPlayTask { info } => text!("core-gog-migrate-no-task", info),
            Self::BadPlayTask { info, detail } => text!("core-gog-migrate-bad-task", info, detail),
            Self::Ambiguous { gog_id, names } => text!(
                "core-gog-migrate-ambiguous",
                gog_id,
                names = list(names, text!("core-list-comma"))
            ),
            Self::OtherGame {
                name,
                gog_id,
                other,
            } => text!("core-gog-migrate-other-game", name, other, gog_id),
            Self::Unloadable {
                name,
                gog_id,
                detail,
            } => text!("core-gog-migrate-unreadable", name, gog_id, error = detail),
            Self::StateOtherGame {
                folder,
                gog_id,
                other,
            } if other.is_empty() => text!("core-gog-migrate-state-none", folder, gog_id),
            Self::StateOtherGame {
                folder,
                gog_id,
                other,
            } => text!("core-gog-migrate-state-other", folder, other, gog_id),
            Self::NeedsRunner => text!("core-gog-migrate-needs-runner"),
            Self::PrefixCopied => text!("core-gog-migrate-prefix-copied"),
            Self::Changed(Changed::Heroic) => text!("core-gog-migrate-changed", what = "heroic"),
            Self::Changed(Changed::Folder) => text!("core-gog-migrate-changed", what = "folder"),
            Self::Changed(Changed::Environment(None)) => {
                text!("core-gog-migrate-changed", what = "environment")
            }
            Self::Changed(Changed::Environment(Some(name))) => {
                text!("core-gog-migrate-changed-named", name)
            }
        }
    }
}

impl std::fmt::Display for MigrateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for MigrateError {}

/// What changed between planning a migration and applying it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// Heroic's records or the game's own files.
    Heroic,
    /// Where Heroic's install path leads.
    Folder,
    /// The environment the game attaches to or creates. None when the
    /// migration hadn't settled on one.
    Environment(Option<String>),
}

fn changed(what: Changed) -> anyhow::Error {
    MigrateError::Changed(what).into()
}

/// What migrating one game would do.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum Plan {
    /// Heroic hasn't installed it, so there's nothing to migrate. Installing
    /// it is `wineo import gog --game`.
    NotInstalled {
        gog_id: String,
    },
    /// `environment` already owns the game's folder.
    AlreadyMigrated {
        environment: String,
        folder: PathBuf,
    },
    Migrate(Migration),
}

/// A game to migrate and everything decided about it.
#[derive(Debug, Clone)]
pub struct Migration {
    game: HeroicGogGame,
    gog_id: u64,
    folder: PathBuf,
    launch: Launch,
    /// What Heroic's prefix for a Windows game may be, read without its
    /// runner. Empty when its settings name none.
    prefixes: Vec<PathBuf>,
    committed: Committed,
    /// The folder's `goggame-*.info` names, read while planning so a review
    /// can label DLC without touching the disk again.
    names: HashMap<u64, String>,
    state: StateChange,
    fingerprint: InputFingerprint,
    target: Target,
}

/// What happens to the folder's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateChange {
    /// The folder has no state yet, so one is written from Heroic's record.
    Adopt,
    /// The folder has an ownerless state, which is claimed as it is,
    /// including any journal, so an interrupted update stays blocked until
    /// it's finished.
    Reclaim { journal: bool },
    /// The state already names the environment.
    Keep,
}

/// The environment the game ends up in.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Target {
    /// An environment that already runs the game. It keeps every setting;
    /// only `gog_id` is added when it has none.
    Existing { name: String, records_gog_id: bool },
    /// A new Windows environment. `plan` is None until a runner is chosen
    /// with `Migration::plan_runner`.
    Windows {
        imported: HeroicImport,
        plan: Option<GamePlan>,
    },
    /// A new native environment.
    Native(NativePlan),
}

/// How the game folder says the game starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Launch {
    /// The file that said it, `goggame-<id>.info` or `gameinfo`.
    pub(super) info: PathBuf,
    pub(super) exe: PathBuf,
    pub(super) cwd: Option<PathBuf>,
    pub(super) args: Vec<String>,
}

/// What `apply` did.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum Outcome {
    /// Nothing was written.
    AlreadyMigrated {
        environment: String,
        folder: PathBuf,
    },
    Migrated(Migrated),
}

#[derive(Debug)]
pub struct Migrated {
    pub environment: String,
    pub folder: PathBuf,
    pub state: StateChange,
    /// Whether `gog_id` was written into an existing environment's config.
    pub recorded_gog_id: bool,
    /// A new environment, with its desktop entries still to write through
    /// `Registered::finish`.
    pub registered: Option<Registered>,
}

impl Migration {
    pub fn game(&self) -> &HeroicGogGame {
        &self.game
    }

    /// The game folder, canonical.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// What a first adoption records.
    pub fn committed(&self) -> &Committed {
        &self.committed
    }

    /// The DLC the folder records, each as `NAME (ID)`, in the order
    /// they were added.
    pub fn dlc_labels(&self) -> Vec<Text> {
        self.committed
            .products
            .iter()
            .filter(|product| product.id != self.committed.gog_id)
            .map(|product| {
                names::dlc_label(
                    &self.game.title,
                    product.id,
                    self.names.get(&product.id).map(String::as_str),
                )
            })
            .collect()
    }

    /// What happens to the folder's state, as planned. `apply` decides
    /// again under the folder's lock.
    pub fn state(&self) -> StateChange {
        self.state
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    /// The environment's name, None for a Windows game with no runner chosen.
    pub fn environment(&self) -> Option<&str> {
        match &self.target {
            Target::Existing { name, .. } => Some(name),
            Target::Windows { plan, .. } => plan.as_ref().map(GamePlan::name),
            Target::Native(plan) => Some(plan.name()),
        }
    }

    /// Whether a new environment's name is already taken, which `apply`
    /// refuses like a Heroic import does.
    pub fn name_taken(&self, paths: &Paths) -> bool {
        match &self.target {
            Target::Existing { .. } => false,
            _ => self
                .environment()
                .is_some_and(|name| paths.environment_config(name).exists()),
        }
    }

    /// Plans a new Windows environment with `runner`, adopting Heroic's
    /// prefix where it is. `name` defaults to one suggested from the title.
    pub fn plan_runner(
        &mut self,
        paths: &Paths,
        global: &GlobalConfig,
        runner: &str,
        name: Option<String>,
        arch: Option<Arch>,
    ) -> Result<()> {
        let id = self.game.id.clone();
        let Target::Windows { imported, plan } = &mut self.target else {
            fail!("core-gog-migrate-runner-new-only");
        };
        let mut planned = GamePlan::new(
            paths,
            global,
            imported.clone(),
            Vec::new(),
            runner,
            Options {
                name,
                adopt: true,
                destination: None,
                arch,
            },
        )?;
        planned.set_gog_id(&id);
        *plan = Some(planned);
        Ok(())
    }

    /// The new Windows environment's plan, to edit before applying.
    pub fn game_plan_mut(&mut self) -> Option<&mut GamePlan> {
        match &mut self.target {
            Target::Windows { plan, .. } => plan.as_mut(),
            _ => None,
        }
    }

    /// The new native environment's plan, to edit before applying.
    pub fn native_plan_mut(&mut self) -> Option<&mut NativePlan> {
        match &mut self.target {
            Target::Native(plan) => Some(plan),
            _ => None,
        }
    }

    /// What a review of the migration shows, row by row. `heroic` is
    /// `heroic_note`'s text, and `show_path` writes a path the way the
    /// frontend writes paths.
    pub fn review_rows(
        &self,
        heroic: Option<Text>,
        show_path: impl Fn(&Path) -> String,
    ) -> Vec<(ReviewLabel, Text)> {
        let committed = &self.committed;
        let kind = match &self.target {
            Target::Existing { .. } => "existing",
            Target::Windows { .. } => "windows",
            Target::Native(_) => "native",
        };
        let environment = self.environment().unwrap_or("?");
        let version = committed
            .products
            .iter()
            .find(|product| product.id == committed.gog_id)
            .and_then(|product| match committed.track {
                Track::Installer => product.version.clone().map(Text::plain),
                Track::Galaxy => product
                    .build
                    .clone()
                    .map(|build| text!("core-gog-version-build", build)),
            })
            .unwrap_or_else(|| text!("core-gog-version-unknown"));
        let mut rows = vec![
            (
                ReviewLabel::Environment,
                text!("core-gog-review-environment", environment, kind),
            ),
            (ReviewLabel::Folder, Text::plain(show_path(&self.folder))),
        ];
        if let Some(heroic) = heroic {
            rows.push((ReviewLabel::Heroic, heroic));
        }
        rows.extend([
            (
                ReviewLabel::Track,
                text!("core-gog-track", track = committed.track.as_str()),
            ),
            (ReviewLabel::Version, version),
            (
                ReviewLabel::Language,
                Text::plain(committed.language.clone()),
            ),
        ]);
        let mut dlc = self.dlc_labels().into_iter();
        if let Some(first) = dlc.next() {
            rows.push((ReviewLabel::Dlc, first));
            rows.extend(dlc.map(|label| (ReviewLabel::MoreDlc, label)));
        }
        if let Target::Windows {
            plan: Some(plan), ..
        } = &self.target
        {
            rows.push((ReviewLabel::Runner, Text::plain(plan.runner().name())));
            rows.push((
                ReviewLabel::Prefix,
                text!(
                    "core-gog-review-prefix",
                    path = show_path(plan.destination())
                ),
            ));
        }
        if let StateChange::Reclaim { journal } = self.state {
            rows.push((
                ReviewLabel::FolderState,
                if journal {
                    text!("core-gog-review-state-interrupted")
                } else {
                    text!("core-gog-review-state")
                },
            ));
        }
        rows
    }
}

/// What a row of `Migration::review_rows` is about. Each frontend words the
/// labels its own way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewLabel {
    Environment,
    Folder,
    /// Which Heroic the game is read from, when more than one lists it.
    Heroic,
    Track,
    Version,
    Language,
    /// The first DLC.
    Dlc,
    /// Each DLC after the first, which sits under the first one's label.
    MoreDlc,
    /// A new Windows environment's runner.
    Runner,
    Prefix,
    FolderState,
}

/// Which Heroic a migration reads from, when another config lists the same
/// game and was set aside. None when only one does.
pub fn heroic_note(entry: &HeroicGogEntry, show_path: impl Fn(&Path) -> String) -> Option<Text> {
    if entry.also_listed_by.is_empty() {
        return None;
    }
    let used = entry.source.origin();
    let others: Vec<Text> = entry
        .also_listed_by
        .iter()
        .map(|other| {
            let origin = other.origin();
            // Two configs of one kind need the folder to tell them apart.
            if origin == used {
                text!(
                    "core-gog-heroic-other-at",
                    origin = origin.key(),
                    folder = show_path(other.config_dir())
                )
            } else {
                text!("core-gog-heroic-other", origin = origin.key())
            }
        })
        .collect();
    Some(text!(
        "core-gog-heroic-note",
        origin = used.key(),
        folder = show_path(entry.source.config_dir()),
        others = list(&others, text!("core-list-and"))
    ))
}

/// Works out what migrating the GOG game `gog_id` from `source` does. Reads
/// only, and takes no locks.
pub fn plan(paths: &Paths, source: &HeroicSource, gog_id: &str) -> Result<Plan> {
    host_only(paths)?;
    let Some(listed) = source.gog_game(gog_id)? else {
        return Ok(Plan::NotInstalled {
            gog_id: gog_id.to_owned(),
        });
    };
    let folder = game_folder(&listed)?;
    // Taken before anything the plan uses is read, and checked again once
    // it all has been, so the plan and its fingerprint describe the same
    // bytes. Heroic's entry is read again for the same reason.
    let fingerprint = source.gog_fingerprint(&listed, &info_path(&folder, &listed))?;
    let Some(game) = source.gog_game(gog_id)?.filter(|game| *game == listed) else {
        return Err(changed(Changed::Heroic));
    };
    let id: u64 = game
        .id
        .parse()
        .say(|| text!("core-gog-migrate-id-invalid", id = game.id))?;
    let launch = read_launch(&folder, &game)?;
    let committed = committed(&game, id);

    let (windows, native) = match game.platform {
        Platform::Windows => (
            Some(
                source
                    .inspect_gog(&game, &launch.exe, &launch.info)
                    .map(|mut imported| {
                        with_task(&mut imported, &launch);
                        imported
                    }),
            ),
            None,
        ),
        Platform::Linux => (
            None,
            Some(source.inspect_gog_native(&game, &launch.exe, &launch.info)),
        ),
    };
    // Matching needs only the prefix, so a runner Heroic can't resolve
    // still lets an existing environment be found.
    let prefixes = match game.platform {
        Platform::Windows => source.gog_prefixes(&game)?,
        Platform::Linux => Vec::new(),
    };
    #[cfg(test)]
    tests::after_reading();
    if !source.unchanged(&game.id, &fingerprint)? {
        return Err(changed(Changed::Heroic));
    }

    let found = match_environment(paths, &game, &launch.exe, &prefixes)?;
    let target = match found {
        Found::Existing { name, gog_id: has } => {
            if has.is_some()
                && let Some(state) = already(paths, &name, &game)?
            {
                return Ok(Plan::AlreadyMigrated {
                    environment: name,
                    folder: state.folder,
                });
            }
            if Runtime::new(paths, &name).is_running()? {
                return Err(MigrateError::Running { name }.into());
            }
            Target::Existing {
                name,
                records_gog_id: has.is_none(),
            }
        }
        Found::New => match (windows, native) {
            (Some(imported), _) => Target::Windows {
                imported: imported?,
                plan: None,
            },
            (_, Some(imported)) => {
                let imported = imported?;
                let name = default_name(&imported.title, Some(&imported.exe));
                let mut plan = NativePlan::new(imported, name);
                plan.set_gog_id(&game.id);
                Target::Native(plan)
            }
            (None, None) => unreachable!("every game is Windows or native"),
        },
    };

    // A Windows game with no runner yet has no name, and only an owner of
    // that name could make a difference here.
    let owner = match &target {
        Target::Existing { name, .. } => name.clone(),
        Target::Windows { imported, .. } => default_name(&imported.title, Some(&imported.exe)),
        Target::Native(plan) => plan.name().to_owned(),
    };
    let state = decide(folder::peek(paths, &folder)?.as_ref(), &folder, &owner, id)?;
    if state == StateChange::Adopt {
        folder::check_overlap(paths, &folder)?;
    }
    let names = names::product_names(&folder);
    Ok(Plan::Migrate(Migration {
        game,
        gog_id: id,
        folder,
        launch,
        prefixes,
        committed,
        names,
        state,
        fingerprint,
        target,
    }))
}

/// Migrates the planned game: records `gog_id` on the environment, or
/// creates it with `gog_id`, then writes or reclaims the folder's state.
/// Everything is checked again under the locks first.
pub fn apply(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    migration: &Migration,
    token: &Token,
    progress: impl FnMut(ImportProgress),
) -> Result<Outcome> {
    host_only(paths)?;
    let cancel = || token.is_canceled();
    let _adoption = AdoptionLock::acquire(paths, &cancel)?;
    if !source.unchanged(&migration.game.id, &migration.fingerprint)? {
        return Err(changed(Changed::Heroic));
    }
    // The same install path can lead somewhere else by now, through a
    // symlink retargeted since planning.
    let folder = match source.gog_game(&migration.game.id)? {
        Some(game) => game_folder(&game).ok(),
        None => None,
    };
    if folder.as_deref() != Some(migration.folder.as_path()) {
        return Err(changed(Changed::Folder));
    }
    let found = migration.rematch(paths)?;
    match (&migration.target, found) {
        (Target::Existing { name, .. }, Found::Existing { name: found, .. }) if *name == found => {
            attach(paths, migration, name, &cancel)
        }
        (Target::Windows { .. } | Target::Native(_), Found::New) => {
            create(paths, global, source, migration, token, progress, &cancel)
        }
        _ => Err(changed(Changed::Environment(
            migration.environment().map(str::to_owned),
        ))),
    }
}

impl Migration {
    fn rematch(&self, paths: &Paths) -> Result<Found> {
        match_environment(paths, &self.game, &self.launch.exe, &self.prefixes)
    }

    /// The state a first adoption writes.
    fn adopted(&self, owner: &str) -> Result<FolderState> {
        let mut state = FolderState::new(self.folder.clone(), Some(owner.to_owned()));
        state
            .stamp_filesystem(&self.folder)
            .say(|| text!("core-files-inspect", path = self.folder))?;
        state.committed = Some(self.committed.clone());
        Ok(state)
    }
}

/// Attaches the game to an existing environment.
fn attach(
    paths: &Paths,
    migration: &Migration,
    name: &str,
    cancel: &dyn Fn() -> bool,
) -> Result<Outcome> {
    let game = &migration.game;
    let _operation = lock_operation(paths, name)?;
    // Again under the operation lock, so the config can't change and no
    // launch can start from here on.
    let has_gog_id = match migration.rematch(paths)? {
        Found::Existing {
            name: found,
            gog_id,
        } if found == name => gog_id.is_some(),
        _ => return Err(changed(Changed::Environment(Some(name.to_owned())))),
    };
    if has_gog_id && let Some(state) = already(paths, name, game)? {
        return Ok(Outcome::AlreadyMigrated {
            environment: name.to_owned(),
            folder: state.folder,
        });
    }
    if Runtime::new(paths, name).is_running()? {
        return Err(MigrateError::Running {
            name: name.to_owned(),
        }
        .into());
    }
    let _in_use = folder::lock_for_migration(paths, &migration.folder, name)?;
    let lock = FolderLock::exclusive(paths, &migration.folder, cancel)?;
    let state = decide(
        lock.read()?.as_ref(),
        &migration.folder,
        name,
        migration.gog_id,
    )?;
    if state == StateChange::Adopt {
        folder::check_overlap(paths, &migration.folder)?;
    }
    // The config first: a crash before the state is written leaves an
    // environment whose state is lost, which refuses to launch until it's
    // migrated again, never a state naming an owner that doesn't know it.
    #[cfg(test)]
    tests::before_record();
    // What the match rested on, checked again under the config lock, since
    // a target edit doesn't take the operation lock.
    let still_matches = |environment: &Environment| {
        if has_gog_id {
            environment.config.gog_id.as_deref() == Some(game.id.as_str())
        } else {
            runs(
                paths,
                environment,
                game.platform,
                &paths::resolve(&migration.launch.exe),
                &resolved(&migration.prefixes),
            )
        }
    };
    let recorded_gog_id = match Environment::record_gog_id(paths, name, &game.id, &still_matches)? {
        GogIdRecord::Written => true,
        GogIdRecord::AlreadySet => false,
        GogIdRecord::Changed => {
            return Err(changed(Changed::Environment(Some(name.to_owned()))));
        }
    };
    write_state(&lock, migration, state, name)?;
    Ok(Outcome::Migrated(Migrated {
        environment: name.to_owned(),
        folder: migration.folder.clone(),
        state,
        recorded_gog_id,
        registered: None,
    }))
}

/// Creates a new environment for the game, with `gog_id`, then writes its
/// folder's state.
fn create(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    migration: &Migration,
    token: &Token,
    mut progress: impl FnMut(ImportProgress),
    cancel: &dyn Fn() -> bool,
) -> Result<Outcome> {
    let name = migration
        .environment()
        .ok_or(MigrateError::NeedsRunner)?
        .to_owned();
    if let Target::Windows {
        plan: Some(plan), ..
    } = &migration.target
        && !plan.is_adopt()
    {
        return Err(MigrateError::PrefixCopied.into());
    }

    // Checked before the environment exists, so a refusal leaves nothing
    // behind. Creating takes the new environment's operation lock, which
    // comes before the folder's, so the folder locks are let go meanwhile;
    // the adoption lock keeps other migrations out until the state is
    // written.
    {
        let _in_use = folder::lock_for_migration(paths, &migration.folder, &name)?;
        let state = folder::peek(paths, &migration.folder)?;
        if decide(state.as_ref(), &migration.folder, &name, migration.gog_id)? == StateChange::Adopt
        {
            folder::check_overlap(paths, &migration.folder)?;
        }
    }

    // Warnings join the native ones in `Registered::warnings`, so a caller
    // that ignores progress still reports them.
    let mut warnings = Vec::new();
    let mut registered = match &migration.target {
        Target::Windows {
            plan: Some(plan), ..
        } => heroic_import::apply(paths, global, source, plan, token, |event| match event {
            ImportProgress::Warning(warning) => warnings.push(warning),
            event => progress(event),
        })?,
        Target::Native(plan) => heroic_import::apply_native(paths, source, plan)?,
        _ => return Err(MigrateError::NeedsRunner.into()),
    };

    registered.warnings.extend(warnings);

    #[cfg(test)]
    tests::after_create();

    let _operation = lock_operation(paths, &name)?;
    // Creating let go of the operation lock, so the environment may have
    // been removed, recreated, or stopped tracking the game since. A state
    // must only name an owner whose config knows it.
    match Environment::load(paths, &name) {
        Ok(environment) if environment.config.gog_id.as_deref() == Some(&migration.game.id) => {}
        Ok(_) | Err(crate::Error::UnknownEnvironment(_)) => {
            return Err(changed(Changed::Environment(Some(name.clone()))));
        }
        Err(error) => return Err(error.into()),
    }
    let _in_use = folder::lock_for_migration(paths, &migration.folder, &name)?;
    let lock = FolderLock::exclusive(paths, &migration.folder, cancel)?;
    let state = decide(
        lock.read()?.as_ref(),
        &migration.folder,
        &name,
        migration.gog_id,
    )?;
    if state == StateChange::Adopt {
        folder::check_overlap(paths, &migration.folder)?;
    }
    write_state(&lock, migration, state, &name)?;
    Ok(Outcome::Migrated(Migrated {
        environment: name,
        folder: migration.folder.clone(),
        state,
        recorded_gog_id: false,
        registered: Some(registered),
    }))
}

/// Takes `name`'s operation lock. A run holds it shared for as long as the
/// game runs, so that refusal is the running one.
fn lock_operation(paths: &Paths, name: &str) -> Result<Guard> {
    match Locks::new(paths).acquire(Operation::Migrate, name, &[]) {
        Err(crate::Error::Busy {
            holder: Some(Operation::Launch),
            ..
        }) => Err(MigrateError::Running {
            name: name.to_owned(),
        }
        .into()),
        result => Ok(result?),
    }
}

fn write_state(
    lock: &FolderLock,
    migration: &Migration,
    state: StateChange,
    owner: &str,
) -> Result<()> {
    match state {
        StateChange::Adopt => lock.write(&migration.adopted(owner)?),
        StateChange::Reclaim { .. } => lock.reclaim(owner).map(drop),
        StateChange::Keep => Ok(()),
    }
}

pub(super) fn host_only(paths: &Paths) -> Result<()> {
    if paths.portable_root().is_some() {
        return Err(MigrateError::Portable.into());
    }
    Ok(())
}

/// What the folder's current state allows, for `owner`.
fn decide(
    state: Option<&FolderState>,
    folder: &Path,
    owner: &str,
    gog_id: u64,
) -> Result<StateChange> {
    let Some(state) = state else {
        return Ok(StateChange::Adopt);
    };
    if state.gog_id() != Some(gog_id) {
        return Err(MigrateError::StateOtherGame {
            folder: folder.to_owned(),
            gog_id: gog_id.to_string(),
            other: state.gog_id().map(|id| id.to_string()).unwrap_or_default(),
        }
        .into());
    }
    match &state.owner {
        Some(current) if current == owner => Ok(StateChange::Keep),
        Some(current) => Err(folder::FolderError::OwnedByOther {
            folder: folder.to_owned(),
            owner: current.clone(),
        }
        .into()),
        None => Ok(StateChange::Reclaim {
            journal: state.journal.is_some(),
        }),
    }
}

/// The folder `name` already owns for the game, which may not be
/// Heroic's.
fn already(paths: &Paths, name: &str, game: &HeroicGogGame) -> Result<Option<FolderState>> {
    folder::find(paths, name, &game.id)
}

/// Heroic's install folder, canonical. It has to exist.
fn game_folder(game: &HeroicGogGame) -> Result<PathBuf> {
    match fs::metadata(&game.folder) {
        Ok(meta) if meta.is_dir() && game.folder.is_absolute() => folder::canonical(&game.folder),
        Ok(_) => Err(MigrateError::MissingFolder(game.folder.clone()).into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(MigrateError::MissingFolder(game.folder.clone()).into())
        }
        Err(error) => Err(error).say(|| text!("core-files-inspect", path = game.folder)),
    }
}

/// What a first adoption records, from Heroic's record.
fn committed(game: &HeroicGogGame, gog_id: u64) -> Committed {
    let track = match (game.platform, &game.build_id) {
        (Platform::Windows, Some(_)) => Track::Galaxy,
        _ => Track::Installer,
    };
    let base = Product {
        reported_language: None,
        id: gog_id,
        version: (track == Track::Installer && !game.version.is_empty())
            .then(|| game.version.clone()),
        build: (track == Track::Galaxy)
            .then(|| game.build_id.clone())
            .flatten(),
        language: None,
        status: ProductStatus::Installed,
    };
    let dlc = game
        .dlc
        .iter()
        .filter(|id| **id != gog_id)
        .map(|id| Product {
            reported_language: None,
            id: *id,
            version: None,
            build: None,
            language: None,
            status: ProductStatus::Installed,
        });
    Committed {
        source: None,
        gog_id,
        platform: game.platform,
        language: game.language.clone(),
        track,
        products: std::iter::once(base).chain(dlc).collect(),
        files: Vec::new(),
    }
}

/// The file in the folder that says which game it holds.
fn info_path(folder: &Path, game: &HeroicGogGame) -> PathBuf {
    match game.platform {
        Platform::Linux => folder.join("gameinfo"),
        Platform::Windows => folder.join(format!("goggame-{}.info", game.id)),
    }
}

/// Checks the folder holds the game Heroic says, and reads how it starts.
fn read_launch(folder: &Path, game: &HeroicGogGame) -> Result<Launch> {
    match game.platform {
        Platform::Linux => {
            let info = info_path(folder, game);
            let Some(text) = files::read_to_string_optional(&info)
                .say(|| text!("core-files-read", path = info))?
            else {
                return Err(MigrateError::MissingInfo {
                    folder: folder.to_owned(),
                    file: "gameinfo".to_owned(),
                }
                .into());
            };
            // The fifth line is the product id.
            let found = text.lines().nth(4).unwrap_or_default().trim();
            if found != game.id {
                return Err(mismatch(folder, game, found));
            }
            Ok(Launch {
                info,
                exe: folder.join("start.sh"),
                cwd: None,
                args: Vec::new(),
            })
        }
        Platform::Windows => {
            let info = info_path(folder, game);
            let file = format!("goggame-{}.info", game.id);
            let Some(text) = files::read_to_string_optional(&info)
                .say(|| text!("core-files-read", path = info))?
            else {
                return Err(match other_info(folder) {
                    Some(found) => mismatch(folder, game, &found),
                    None => MigrateError::MissingInfo {
                        folder: folder.to_owned(),
                        file,
                    }
                    .into(),
                });
            };
            let root: Value =
                serde_json::from_str(&text).say(|| text!("core-gog-migrate-json", path = info))?;
            let found = root.get("gameId").map(id_text).unwrap_or_default();
            if found != game.id {
                return Err(mismatch(folder, game, &found));
            }
            windows_launch(folder, info, &root)
        }
    }
}

fn mismatch(folder: &Path, game: &HeroicGogGame, found: &str) -> anyhow::Error {
    MigrateError::IdMismatch {
        folder: folder.to_owned(),
        expected: game.id.clone(),
        found: found.to_owned(),
    }
    .into()
}

/// GOG writes ids as strings, but a number means the same.
pub(super) fn id_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// The game id in another `goggame-*.info` in the folder, so a folder of
/// the wrong game says so instead of looking empty.
fn other_info(folder: &Path) -> Option<String> {
    let mut infos: Vec<PathBuf> = fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("goggame-") && name.ends_with(".info"))
        })
        .collect();
    infos.sort();
    let text = fs::read_to_string(infos.first()?).ok()?;
    let root: Value = serde_json::from_str(&text).ok()?;
    Some(root.get("gameId").map(id_text).unwrap_or_default())
}

/// The primary play task, or else the first file task, like Heroic.
pub(super) fn windows_launch(folder: &Path, info: PathBuf, root: &Value) -> Result<Launch> {
    let tasks: Vec<&Value> = root
        .get("playTasks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|task| task.get("type").and_then(Value::as_str) == Some("FileTask"))
        .collect();
    let task = tasks
        .iter()
        .find(|task| task.get("isPrimary").and_then(Value::as_bool) == Some(true))
        .or_else(|| tasks.first())
        .ok_or_else(|| MigrateError::NoPlayTask { info: info.clone() })?;
    let bad = |detail: Text| MigrateError::BadPlayTask {
        info: info.clone(),
        detail,
    };
    let path = task
        .get("path")
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| bad(text!("core-gog-migrate-task-no-path")))?;
    // The folder itself is a working directory, but not a program.
    // A missing exe is left for the launch to report, as before, but one
    // that leads to a folder, like a link to the game folder, isn't one.
    let exe = inside(folder, path)
        .filter(|exe| exe != folder && !fs::metadata(exe).is_ok_and(|meta| meta.is_dir()))
        .ok_or_else(|| bad(text!("core-gog-migrate-task-program", path)))?;
    let cwd = match task
        .get("workingDir")
        .and_then(Value::as_str)
        .filter(|dir| !dir.is_empty())
    {
        Some(dir) => Some(
            inside(folder, dir)
                .ok_or_else(|| bad(text!("core-gog-migrate-task-outside", folder = dir)))?,
        ),
        None => None,
    };
    let args = match task
        .get("arguments")
        .and_then(Value::as_str)
        .filter(|args| !args.trim().is_empty())
    {
        Some(args) => crate::heroic_args::parse(args)
            .map_err(|error| bad(text!("core-gog-migrate-task-arguments", error)))?,
        None => Vec::new(),
    };
    Ok(Launch {
        info,
        exe,
        cwd,
        args,
    })
}

/// A play task path, which is relative to the folder and may use
/// backslashes, as a path in it, the folder itself included. None for one
/// that leads out.
fn inside(folder: &Path, raw: &str) -> Option<PathBuf> {
    let normal = raw.replace('\\', "/");
    let relative = Path::new(&normal);
    let mut path = folder.to_owned();
    for part in relative.components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(path)
}

/// Adds the play task to what Heroic's settings give: its working
/// directory, and its arguments before Heroic's launch arguments. A custom
/// executable in Heroic only replaces the exe.
fn with_task(imported: &mut HeroicImport, launch: &Launch) {
    if launch.cwd.is_some() {
        imported.cwd = launch.cwd.clone();
    }
    imported.args = launch
        .args
        .iter()
        .cloned()
        .chain(std::mem::take(&mut imported.args))
        .collect();
}

/// The environment a game already runs in, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Found {
    Existing {
        name: String,
        gog_id: Option<String>,
    },
    New,
}

/// Finds the environment for the game: first one with its `gog_id`, then
/// one whose default target runs the game's exe, which for a Windows game
/// also has to use Heroic's prefix for it. More than one, or one for
/// another GOG game, is refused.
fn match_environment(
    paths: &Paths,
    game: &HeroicGogGame,
    exe: &Path,
    prefixes: &[PathBuf],
) -> Result<Found> {
    let exe = paths::resolve(exe);
    let prefixes = resolved(prefixes);
    let mut by_id = Vec::new();
    let mut by_paths = Vec::new();
    let mut unloadable = Vec::new();
    for name in environment::names(paths)? {
        let environment = match Environment::load(paths, &name) {
            Ok(environment) => environment,
            Err(error) => {
                // One that still reads as TOML naming this game is this
                // game's, so it can't be skipped; it can't be attached
                // either. A file that isn't TOML at all can't say, so it
                // is skipped, which is a known limit.
                if super::update::recorded_gog_id(paths, &name)
                    .ok()
                    .flatten()
                    .as_deref()
                    == Some(game.id.as_str())
                {
                    by_id.push(name.clone());
                    unloadable.push((name, Message::top_error(&error)));
                }
                continue;
            }
        };
        if environment.config.gog_id.as_deref() == Some(game.id.as_str()) {
            by_id.push(name);
        } else if runs(paths, &environment, game.platform, &exe, &prefixes) {
            by_paths.push((name, environment.config.gog_id.clone()));
        }
    }
    let ambiguous = |names: Vec<String>| MigrateError::Ambiguous {
        gog_id: game.id.clone(),
        names,
    };
    match by_id.len() {
        0 => {}
        1 => {
            if let Some((name, detail)) = unloadable.pop() {
                return Err(MigrateError::Unloadable {
                    name,
                    gog_id: game.id.clone(),
                    detail,
                }
                .into());
            }
            return Ok(Found::Existing {
                name: by_id.remove(0),
                gog_id: Some(game.id.clone()),
            });
        }
        _ => return Err(ambiguous(by_id).into()),
    }
    match by_paths.len() {
        0 => Ok(Found::New),
        1 => {
            let (name, gog_id) = by_paths.remove(0);
            match gog_id {
                Some(other) => Err(MigrateError::OtherGame {
                    name,
                    gog_id: game.id.clone(),
                    other,
                }
                .into()),
                None => Ok(Found::Existing { name, gog_id: None }),
            }
        }
        _ => Err(ambiguous(by_paths.into_iter().map(|(name, _)| name).collect()).into()),
    }
}

fn resolved(prefixes: &[PathBuf]) -> Vec<PathBuf> {
    prefixes
        .iter()
        .map(|prefix| paths::resolve(prefix))
        .collect()
}

/// Whether `environment`'s default target runs `exe`, and for a Windows
/// game, in one of `prefixes`.
fn runs(
    paths: &Paths,
    environment: &Environment,
    platform: Platform,
    exe: &Path,
    prefixes: &[PathBuf],
) -> bool {
    let Ok((_, target)) = launch::resolve_target(environment, None) else {
        return false;
    };
    let runs_exe = paths
        .resolve_stored(&target.exe)
        .ok()
        .flatten()
        .is_some_and(|stored| paths::resolve(&stored) == exe);
    if !runs_exe {
        return false;
    }
    match platform {
        Platform::Linux => environment.config.is_native(),
        // Without Heroic's prefix nothing can be matched this way.
        Platform::Windows => {
            !environment.config.is_native()
                && environment
                    .prefix(paths)
                    .is_ok_and(|own| prefixes.contains(&paths::resolve(&own)))
        }
    }
}

#[cfg(test)]
mod tests;
