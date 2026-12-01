//! A store install's new environment: the gaming template, fitted to what
//! this machine has. Epic and GOG installs both create through here.
//!
//! Unlike `new -t gaming`, nothing missing refuses the install. A `latest`
//! DXVK or vkd3d-proton with no build installed is downloaded before the
//! game, and gamemode is left off when it isn't installed, since launching
//! would refuse it.

use anyhow::Result;

use super::{CreateEvent, CreatePlan, CreateRequest};
use crate::cancel::Token;
use crate::components::Component;
use crate::config::GlobalConfig;
use crate::download::{Client, Provider, Release, Transport};
use crate::paths::Paths;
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

/// Plans `request` from the store template, without the network.
pub fn plan(paths: &Paths, request: CreateRequest) -> Result<(CreatePlan, Fitted)> {
    plan_with(paths, request, gamemode_installed())
}

pub(crate) fn plan_with(
    paths: &Paths,
    request: CreateRequest,
    gamemode: bool,
) -> Result<(CreatePlan, Fitted)> {
    let mut template = Templates::new(paths).resolve(templates::STORE_INSTALL)?;
    let gamemode_off = template.gamemode == Some(true) && !gamemode;
    if gamemode_off {
        template.gamemode = None;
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
pub fn select(fitted: &mut Fitted) -> Result<()> {
    if fitted.missing.is_empty() {
        return Ok(());
    }
    let client = Client::new()?;
    select_with(fitted, |provider| client.select(provider, None))
}

pub(crate) fn select_with(
    fitted: &mut Fitted,
    select: impl Fn(Provider) -> Result<Release>,
) -> Result<()> {
    fitted.downloads = fitted
        .missing
        .iter()
        .map(|component| select(provider(*component)))
        .collect::<Result<_>>()?;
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
        events(CreateEvent::Fetching {
            build: release.installed_name.clone(),
        });
        client.install(paths, &global, release, token, |_| {})?;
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

/// Makes store installs planned on this thread see gamemode installed, or
/// not, whatever `PATH` says. None goes back to asking `PATH`.
#[cfg(any(test, feature = "test-support"))]
pub fn set_gamemode_installed(installed: Option<bool>) {
    GAMEMODE.with(|cell| cell.set(installed));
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
