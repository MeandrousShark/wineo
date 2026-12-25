//! Galaxy builds: installing a Windows game from GOG's content system, file
//! by file, rather than running its offline installer.
//!
//! The folder's state file stays at version 1 and authoritative. What it
//! has no room for, the installed manifest and an operation's target, lives
//! in a record beside it (`record`). Support files go to a support folder
//! per game in the data directory, and redistributables to a store shared
//! by every game (`store`).
//!
//! `plan` picks the track an install takes, and `plan_update` sends a Galaxy
//! game's update to `update` and every other game's to the installers'.
//! `follow` picks the branch and build a game goes to.
//! `present` words reviews and progress for both front ends.

mod build;
mod fetch;
pub mod follow;
pub mod install;
pub mod listing;
pub mod present;
pub(super) mod private;
pub mod record;
mod setup;
mod store;
pub mod switch;
pub mod update;

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;

pub use build::LayoutError;
pub(super) use build::latest;
pub use follow::Choice;
pub use install::{GalaxyError, PlannedProduct, Progress, Retarget};
pub use switch::{FollowPlan, Pinned};

use super::UpdateError;
use super::apply::{self, Options};
use super::install as offline;
use crate::cancel::Token;
use crate::create::store::Creation;
use crate::environment::Environment;
use crate::gog::account::{AccountError, CallError, Session};
use crate::gog::folder::{FolderState, Platform, Track};
use crate::gog::migrate::host_only;
use crate::gog::product;
use crate::paths::Paths;
use crate::text::{Message, Text};

/// The branch a game follows and the build it's pinned to, as its record
/// says: the default branch, unpinned, when there's no record to read.
pub fn follow_of(paths: &Paths, folder: &Path) -> record::Follow {
    install::files_record(paths, folder)
        .map(|record| record.follow)
        .unwrap_or_default()
}

/// What a Galaxy game's folder says it has, read from disk alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    /// The base game's installed build.
    pub build: String,
    /// GOG's name for it, when the record kept one for that build and is
    /// still valid for the folder.
    pub version: Option<String>,
    pub follow: record::Follow,
}

/// What `state`'s Galaxy game has installed and follows, without asking
/// GOG, for showing before a check has run. None off the Galaxy track or
/// when the installed build isn't recorded.
pub fn local_of(paths: &Paths, state: &FolderState) -> Option<Local> {
    let committed = state.committed.as_ref()?;
    if committed.track != Track::Galaxy {
        return None;
    }
    let build = super::base_build(committed)?.to_owned();
    let record = install::files_record(paths, &state.folder);
    // The record is evidence, not authority: its name counts only while it
    // describes what the state committed and the info file still matches.
    // The follow is read as every other reader does, since a pin outlives
    // another tool changing the build.
    let version = record
        .as_ref()
        .and_then(|record| record::installed(state, record).ok().flatten())
        .filter(|installed| installed.manifest.build == build)
        .and_then(|installed| installed.manifest.setup.version_name.clone())
        .filter(|name| !name.is_empty());
    Some(Local {
        build,
        version,
        follow: record.map(|record| record.follow).unwrap_or_default(),
    })
}

/// An install planned on one track or the other, with what both can say.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Planned {
    Installer(offline::Plan),
    Galaxy(install::Plan),
}

impl Planned {
    pub fn track(&self) -> Track {
        match self {
            Self::Installer(_) => Track::Installer,
            Self::Galaxy(_) => Track::Galaxy,
        }
    }

    /// Galaxy builds are only for Windows games.
    pub fn platform(&self) -> Platform {
        match self {
            Self::Installer(plan) => plan.platform(),
            Self::Galaxy(_) => Platform::Windows,
        }
    }

    pub fn environment(&self) -> &str {
        match self {
            Self::Installer(plan) => plan.environment(),
            Self::Galaxy(plan) => plan.environment(),
        }
    }

    pub fn gog_id(&self) -> u64 {
        match self {
            Self::Installer(plan) => plan.gog_id(),
            Self::Galaxy(plan) => plan.gog_id(),
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Installer(plan) => plan.title(),
            Self::Galaxy(plan) => plan.title(),
        }
    }

    /// The install folder, in canonical form.
    pub fn folder(&self) -> &Path {
        match self {
            Self::Installer(plan) => plan.folder(),
            Self::Galaxy(plan) => plan.folder(),
        }
    }

    /// The locale tag asked for.
    pub fn requested_language(&self) -> &str {
        match self {
            Self::Installer(plan) => plan.requested_language(),
            Self::Galaxy(plan) => plan.requested_language(),
        }
    }

    /// Whether this carries on an interrupted install.
    pub fn resumes(&self) -> bool {
        match self {
            Self::Installer(plan) => plan.resumes(),
            Self::Galaxy(plan) => plan.resumes(),
        }
    }

    /// Whether the environment's config is already written.
    pub fn has_config(&self) -> bool {
        match self {
            Self::Installer(plan) => plan.has_config(),
            Self::Galaxy(plan) => plan.has_config(),
        }
    }

    /// How a Windows game's environment is created, when it has no config.
    pub fn creation(&self) -> Option<&Creation> {
        match self {
            Self::Installer(plan) => plan.creation(),
            Self::Galaxy(plan) => plan.creation(),
        }
    }

    pub fn warnings(&self) -> &[Message] {
        match self {
            Self::Installer(plan) => plan.warnings(),
            Self::Galaxy(plan) => plan.warnings(),
        }
    }

    /// Whether the game's installer runs as its own setup window.
    pub fn wizard(&self) -> bool {
        matches!(self, Self::Installer(plan) if plan.wizard())
    }

    /// Why each product falls back to English or is unavailable.
    pub fn notes(&self) -> Vec<&Text> {
        match self {
            Self::Installer(plan) => notes(plan.products().iter().map(|product| &product.note)),
            Self::Galaxy(plan) => notes(plan.products().iter().map(|product| &product.note)),
        }
    }

    /// Every product's label, by id.
    pub fn product_labels(&self) -> HashMap<u64, String> {
        match self {
            Self::Installer(plan) => plan.product_labels(),
            Self::Galaxy(plan) => plan.product_labels(),
        }
    }
}

fn notes<'a>(notes: impl Iterator<Item = &'a Option<Text>>) -> Vec<&'a Text> {
    notes.filter_map(Option::as_ref).collect()
}

/// The track an install of `request.gog_id` takes: the one an interrupted
/// install began on, else `track`, else Galaxy when it's a Windows install
/// and GOG has a generation 2 build on the default branch, else the
/// offline installers. Asks GOG for its builds only for that last choice,
/// so a frontend can choose first and plan with the answer.
pub fn track_for(
    paths: &Paths,
    session: &mut Session,
    request: &offline::Request,
    track: Option<Track>,
) -> Result<Track> {
    host_only(paths)?;
    if let Some(pending) = offline::own_pending(paths, request)? {
        return Ok(
            match pending.journal.as_ref().map(|journal| journal.target.track) {
                Some(Track::Galaxy) => Track::Galaxy,
                _ => Track::Installer,
            },
        );
    }
    let galaxy = match (track, request.platform) {
        (Some(track), _) => track == Track::Galaxy,
        // A branch or build is Galaxy's; a Linux install refuses it later.
        (None, _) if !request.builds.is_keep() => true,
        (None, Some(Platform::Linux)) => false,
        (None, platform) => {
            let details = product::load_with(
                paths,
                session.client(),
                request.gog_id,
                request.refresh,
                !request.read_only,
            )?;
            let native = details
                .product
                .installers
                .iter()
                .any(|installer| installer.os == "linux");
            // Natively when GOG has a Linux installer and no platform was
            // asked for, as offline installs choose.
            if platform.is_none() && native {
                false
            } else {
                let id = request.gog_id;
                // A game GOG has no content system for answers 404, which
                // is the installers' to install, not a failure.
                match session.call(|client, access| client.windows_builds(id, Some(access), None)) {
                    Ok(builds) => build::latest(&builds, None).is_some(),
                    Err(CallError::Request(error))
                        if error.kind() == wineo_gog::ErrorKind::Status(404) =>
                    {
                        false
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
    };
    Ok(if galaxy {
        Track::Galaxy
    } else {
        Track::Installer
    })
}

/// Plans installing `request.gog_id` on `track`, or, with none, on the
/// track `track_for` chooses. An interrupted install carries on on the
/// track it began on. An explicit installer track is `install::plan`
/// unchanged.
pub fn plan(
    paths: &Paths,
    session: &mut Session,
    request: &offline::Request,
    track: Option<Track>,
    token: &Token,
) -> Result<Planned> {
    Ok(match track_for(paths, session, request, track)? {
        Track::Galaxy => Planned::Galaxy(install::plan(paths, session, request, token)?),
        Track::Installer => Planned::Installer(offline::plan(paths, session, request, token)?),
    })
}

/// An update planned on the game's track.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum PlannedUpdate {
    Installer(apply::Plan),
    Galaxy(update::Planned),
}

/// Plans updating `name`'s GOG game on the track it follows: a Galaxy
/// Windows game, or its interrupted Galaxy operation, through
/// `update::plan`, which needs a session; anything else through
/// `apply::plan`, unchanged.
///
/// A reinstall asking for a track moves the game onto it: onto Galaxy
/// through `update::plan`, off it through `apply::plan`'s reinstall. An
/// interrupted operation is finished on the track its journal targets,
/// whatever the options say.
pub fn plan_update(
    paths: &Paths,
    session: Option<&mut Session>,
    name: &str,
    options: Options,
    token: &Token,
) -> Result<PlannedUpdate> {
    host_only(paths)?;
    options.check()?;
    Environment::ensure_exists(paths, name)?;
    let state = super::game_of(paths, name)?;
    let (platform, track, journaled) = match (&state.journal, &state.committed) {
        (Some(journal), _) => (journal.target.platform, journal.target.track, true),
        (None, Some(committed)) => (committed.platform, committed.track, false),
        (None, None) => {
            return Ok(PlannedUpdate::Installer(apply::plan(
                paths, session, name, options, token,
            )?));
        }
    };
    let galaxy = if journaled {
        platform == Platform::Windows && track == Track::Galaxy
    } else {
        let to_galaxy = options.reinstall && options.track == Some(Track::Galaxy);
        match (platform, track) {
            (Platform::Windows, Track::Galaxy) => {
                !(options.reinstall && options.track == Some(Track::Installer))
            }
            (Platform::Windows, Track::Installer) if to_galaxy => true,
            (Platform::Windows, Track::Installer) if options.repair => {
                return Err(UpdateError::NotGalaxy {
                    name: name.to_owned(),
                    windows: true,
                }
                .into());
            }
            (Platform::Linux, _) if options.repair || to_galaxy => {
                return Err(GalaxyError::NotWindows.into());
            }
            _ => false,
        }
    };
    // Branches are Galaxy's, on an unfinished installer operation too.
    if !galaxy && !options.choice.is_keep() {
        return Err(UpdateError::NotGalaxy {
            name: name.to_owned(),
            windows: platform == Platform::Windows,
        }
        .into());
    }
    if galaxy {
        let session = session.ok_or(AccountError::LoggedOut)?;
        return Ok(PlannedUpdate::Galaxy(update::plan(
            paths, session, name, options, token,
        )?));
    }
    Ok(PlannedUpdate::Installer(apply::plan(
        paths, session, name, options, token,
    )?))
}

#[cfg(test)]
mod tests;
