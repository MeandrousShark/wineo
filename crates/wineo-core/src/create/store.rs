//! A store install's new environment: the gaming template, fitted to what
//! this machine has. Epic and GOG installs both create through here.
//!
//! Unlike `new -t gaming`, nothing missing refuses the install. A `latest`
//! DXVK or vkd3d-proton with no build installed is downloaded before the
//! game, and gamemode is turned off when it isn't installed, since launching
//! would refuse it.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{CreateEvent, CreatePlan, CreateRequest};
use crate::cancel::Token;
use crate::components::Component;
use crate::config::{Arch, GlobalConfig};
use crate::download::{Client, Provider, Release, Transport};
use crate::error::{Error, Work};
use crate::paths::Paths;
use crate::runner::Runner;
use crate::templates::{self, Template, Templates};

/// What a store install's review shows and its apply needs.
#[derive(Debug, Clone)]
pub struct Fitted {
    /// The template as reviewed, so a file written since can't change it.
    pub template: Template,
    /// What has no build installed for the template's `latest`.
    pub missing: Vec<Component>,
    /// Builds to download before the game, the newest of each, once
    /// `select` has looked them up.
    pub downloads: Vec<Release>,
    /// Whether the template asked for gamemode and it isn't installed.
    pub gamemode_off: bool,
}

impl Fitted {
    /// The build names the review lists.
    pub fn download_names(&self) -> Vec<&str> {
        self.downloads
            .iter()
            .map(|release| release.installed_name.as_str())
            .collect()
    }

    /// The request that creates the environment once the downloads are in.
    pub fn request(&self, request: CreateRequest) -> CreateRequest {
        CreateRequest {
            template: Some(self.template.clone()),
            ..request
        }
    }
}

/// A store game's new environment, resolved while planning.
#[derive(Debug, Clone)]
pub struct Creation {
    runner: Runner,
    /// The arch asked for. None uses what the runner and global config say.
    arch: Option<Arch>,
    pub(crate) fitted: Fitted,
    resolved_arch: Arch,
    prefix: PathBuf,
    adopted: bool,
}

impl Creation {
    /// How `request`'s environment will be created, checked like `new`
    /// checks it.
    pub(crate) fn plan(paths: &Paths, request: CreateRequest) -> Result<Self> {
        let arch = request.arch;
        let (plan, fitted) = plan(paths, request)?;
        super::check_arch(plan.runner(), arch)?;
        Ok(Self {
            runner: plan.runner().clone(),
            arch,
            fitted,
            resolved_arch: plan.arch(),
            prefix: plan.prefix().to_owned(),
            adopted: plan.adopted(),
        })
    }

    pub fn runner(&self) -> &Runner {
        &self.runner
    }

    /// The arch the prefix gets, from the request or the defaults.
    pub fn resolved_arch(&self) -> Arch {
        self.resolved_arch
    }

    pub fn prefix(&self) -> &Path {
        &self.prefix
    }

    /// Whether a prefix is already there to adopt, as one an interrupted
    /// install built leaves.
    pub fn adopted(&self) -> bool {
        self.adopted
    }

    /// DXVK and vkd3d-proton builds downloaded before the game.
    pub fn downloads(&self) -> Vec<&str> {
        self.fitted.download_names()
    }

    /// Whether gamemode is left off because it isn't installed.
    pub fn gamemode_off(&self) -> bool {
        self.fitted.gamemode_off
    }

    /// Looks up the builds it downloads. Planning calls this last, so a game
    /// it refuses asks nothing of GitHub.
    pub(crate) fn with_downloads(mut self, token: &Token) -> Result<Self> {
        select(&mut self.fitted, token)?;
        Ok(self)
    }

    /// Downloads what the review listed, before anything of the game's is
    /// written, so a failure leaves nothing to finish and a rerun finds what
    /// did download.
    pub(crate) fn fetch(
        &self,
        paths: &Paths,
        token: &Token,
        events: impl FnMut(CreateEvent),
    ) -> Result<()> {
        fetch(paths, &self.fitted, token, events)
    }

    /// What creating the environment asks for, once it has been reviewed.
    /// The store adds its game's id.
    pub(crate) fn request(&self, name: &str) -> CreateRequest {
        self.fitted.request(CreateRequest {
            name: name.to_owned(),
            resolved_runner: Some(self.runner.clone()),
            arch: self.arch,
            expected_adopted: Some(self.adopted),
            ..CreateRequest::default()
        })
    }
}

/// Plans `request` from the store template, without the network.
pub fn plan(paths: &Paths, request: CreateRequest) -> Result<(CreatePlan, Fitted)> {
    plan_with(paths, request, gamemode_installed())
}

/// What a new config gets for `gamemode` when the template asks for it and
/// it isn't installed. Written out, so a global `gamemode = true` can't turn
/// it back on and make a launch refuse what the review called off.
const GAMEMODE_WHEN_MISSING: Option<bool> = Some(false);

pub(crate) fn plan_with(
    paths: &Paths,
    request: CreateRequest,
    gamemode: bool,
) -> Result<(CreatePlan, Fitted)> {
    let mut template = Templates::new(paths).resolve(templates::STORE_INSTALL)?;
    let gamemode_off = template.gamemode == Some(true) && !gamemode;
    if gamemode_off {
        template.gamemode = GAMEMODE_WHEN_MISSING;
    }
    let plan = super::plan(
        paths,
        CreateRequest {
            template: Some(template.clone()),
            template_name: None,
            fetch_missing: true,
            ..request
        },
    )?;
    let missing = plan.missing().to_vec();
    // Fitted already, so creating it says nothing about leaving DXVK out for
    // Proton: nobody asked for the template.
    let (template, _) = template.for_runner(plan.runner());
    Ok((
        plan,
        Fitted {
            template,
            missing,
            downloads: Vec::new(),
            gamemode_off,
        },
    ))
}

/// Looks up the newest release of each missing build, which needs the
/// network only when something is missing. A store's plan calls this last,
/// so a game it refuses asks nothing of GitHub.
pub fn select(fitted: &mut Fitted, token: &Token) -> Result<()> {
    if fitted.missing.is_empty() {
        return Ok(());
    }
    let client = Client::new()?;
    select_with(fitted, token, |provider| client.select(provider, None))
}

pub(crate) fn select_with(
    fitted: &mut Fitted,
    token: &Token,
    select: impl Fn(Provider) -> Result<Release>,
) -> Result<()> {
    let mut downloads = Vec::new();
    for component in &fitted.missing {
        check_cancel(token)?;
        downloads.push(select(provider(*component))?);
    }
    fitted.downloads = downloads;
    Ok(())
}

/// Downloads what the review listed. One already there, from an earlier
/// attempt or another download, is left as it is.
pub fn fetch(
    paths: &Paths,
    fitted: &Fitted,
    token: &Token,
    events: impl FnMut(CreateEvent),
) -> Result<()> {
    if fitted.downloads.is_empty() {
        return Ok(());
    }
    fetch_with(paths, &Client::new()?, fitted, token, events)
}

pub(crate) fn fetch_with<T: Transport>(
    paths: &Paths,
    client: &Client<T>,
    fitted: &Fitted,
    token: &Token,
    mut events: impl FnMut(CreateEvent),
) -> Result<()> {
    let global = GlobalConfig::load(paths)?;
    for release in &fitted.downloads {
        check_cancel(token)?;
        events(CreateEvent::Fetching {
            build: release.installed_name.clone(),
        });
        client.install(paths, &global, release, token, |_| {})?;
    }
    Ok(())
}

fn check_cancel(token: &Token) -> Result<()> {
    if token.is_canceled() {
        return Err(Error::Canceled(Work::Download).into());
    }
    Ok(())
}

fn provider(component: Component) -> Provider {
    match component {
        Component::Dxvk => Provider::Dxvk,
        Component::Vkd3d => Provider::Vkd3d,
    }
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static GAMEMODE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Store installs planned on this thread see gamemode installed, or not,
/// whatever `PATH` says, until this is dropped.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub struct GamemodeOverride(());

#[cfg(any(test, feature = "test-support"))]
pub fn override_gamemode(installed: bool) -> GamemodeOverride {
    GAMEMODE.with(|cell| cell.set(Some(installed)));
    GamemodeOverride(())
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for GamemodeOverride {
    fn drop(&mut self) {
        GAMEMODE.with(|cell| cell.set(None));
    }
}

/// The same lookup a launch makes, so the review and a launch agree.
fn gamemode_installed() -> bool {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(installed) = GAMEMODE.with(std::cell::Cell::get) {
        return installed;
    }
    crate::runner::find_on_path(crate::launch::GAMEMODE).is_some()
}

#[cfg(test)]
mod tests;
