//! Puts one emulated game's own settings into its launch. The config and
//! the target in it are never changed.

use std::path::{Path, PathBuf};

use super::orchestration::refuse_running;
use super::{Host, Launch, LaunchEvent, Overrides, resolve_target};
use crate::config::{Emulation, GlobalConfig};
use crate::emulator::{
    Applied, Emulator, Place, Settings, dolphin_args, folder_share, retroarch_args, retroarch_file,
};
use crate::environment::Environment;
use crate::error::Result;
use crate::paths::Paths;
use crate::runtime::Runtime;
use crate::text::{Message, Text, text};

/// The game's settings for RetroArch, in a folder of their own inside its
/// run folder, since a Flatpak is given the whole folder.
const RETROARCH_FILE: &str = "retroarch/settings.cfg";

/// Adds the settings that apply to `launch`, and warns about the rest. With
/// none, `launch` and every file stay as they are. An error is only that the
/// game is already running, or that this can't be told.
pub(super) fn apply_settings(
    paths: &Paths,
    environment: &Environment,
    launch: &mut Launch,
    mut events: impl FnMut(LaunchEvent),
) -> Result<()> {
    let (Some(emulation), Host::Native { exe }) = (&environment.config.emulation, &launch.host)
    else {
        return Ok(());
    };
    let settings = Settings::of(emulation);
    if settings.applied.is_empty() && settings.ignored.is_empty() {
        return Ok(());
    }
    let mut warn = |text: Text| events(LaunchEvent::Warning(text.into()));
    let emulator = Emulator::from_config(&emulation.emulator);
    let exe = exe.to_string_lossy();
    let place = find_place(paths, emulation, &exe, &launch.args, Some(&launch.cwd));
    // Another target without a place, like a settings tool, isn't the game.
    let main = resolve_target(environment, None)
        .is_ok_and(|(name, _)| Some(name) == launch.target.as_deref());
    if place.is_none() && !main {
        return Ok(());
    }
    for ignored in &settings.ignored {
        warn(text!(
            "core-launch-setting-ignored",
            key = ignored.setting.shown(),
            reason = ignored.reason.text()
        ));
    }
    if settings.applied.is_empty() {
        return Ok(());
    }
    let name = environment.name.as_str();
    match place {
        None => warn(text!(
            "core-launch-setting-no-place",
            target = launch.target.as_deref().unwrap_or_default(),
            name,
            reason = Place::missing(emulator)
        )),
        Some(Place::Dolphin { at, renderer }) => {
            launch.args = dolphin_args(&launch.args, at, renderer, &settings.applied);
        }
        Some(Place::RetroArch {
            core,
            append,
            share,
        }) => {
            // The running game may still read its file.
            refuse_running(
                &Runtime::new(paths, name),
                name,
                launch.target.as_deref().unwrap_or_default(),
            )?;
            match for_retroarch(
                paths,
                name,
                &launch.args,
                (core, append, share),
                &settings.applied,
            ) {
                Ok(args) => launch.args = args,
                Err(warning) => warn(warning),
            }
        }
    }
    Ok(())
}

/// Writes the game's file and gives the arguments that append it, or says
/// why the game starts without it.
fn for_retroarch(
    paths: &Paths,
    name: &str,
    args: &[String],
    (core, append, share_at): (usize, Option<usize>, Option<usize>),
    applied: &[Applied],
) -> std::result::Result<Vec<String>, Text> {
    let path = paths.runtime_dir(name).join(RETROARCH_FILE);
    let dir = path.parent().expect("the file is in a folder");
    let unusable = |path: &Path| text!("core-launch-setting-path", name, path);
    // RetroArch splits the list of files on `|`.
    let file = path
        .to_str()
        .filter(|path| !path.contains('|'))
        .ok_or_else(|| unusable(&path))?;
    let mut shares = Vec::new();
    if share_at.is_some() {
        shares.push(folder_share(dir).ok_or_else(|| unusable(dir))?);
    }
    let failed = |error: &(dyn std::error::Error + 'static)| {
        text!(
            "core-launch-setting-file",
            name,
            error = Message::of_error(error)
        )
    };
    crate::files::write_atomic(&path, retroarch_file(applied)).map_err(|error| failed(&error))?;
    if share_at.is_some() {
        // The sandbox needs the folder a link leads to as well.
        let real = dir.canonicalize().map_err(|error| failed(&error))?;
        let real = folder_share(&real).ok_or_else(|| unusable(&real))?;
        if !shares.contains(&real) {
            shares.push(real);
        }
    }
    let mut args = retroarch_args(args, core, append, file);
    if let Some(at) = share_at {
        args.splice(
            at..at,
            shares
                .into_iter()
                .map(|share| format!("--filesystem={share}")),
        );
    }
    Ok(args)
}

/// Where `exe` with `args`, run in `cwd`, takes the game's settings. The ROM in them is
/// `[emulation] rom`, or leads to the same place.
fn find_place(
    paths: &Paths,
    emulation: &Emulation,
    exe: &str,
    args: &[String],
    cwd: Option<&Path>,
) -> Option<Place> {
    let rom = paths.config_path(&emulation.rom).ok()?;
    let real = rom.canonicalize().ok();
    let is_rom = |arg: &str| {
        if arg.is_empty() {
            return false;
        }
        let full = match cwd {
            Some(cwd) => cwd.join(arg),
            None if Path::new(arg).is_absolute() => PathBuf::from(arg),
            None => return false,
        };
        // A game that's gone is still the same path.
        if full == rom {
            return true;
        }
        real.is_some() && full.canonicalize().ok() == real
    };
    Place::find(
        Emulator::from_config(&emulation.emulator),
        exe,
        args,
        is_rom,
    )
}

/// The default target when it has no place for settings that would apply,
/// and why.
pub(crate) fn default_without_place<'a>(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &'a Environment,
) -> Option<(&'a str, Text)> {
    let emulation = environment.config.emulation.as_ref()?;
    if Settings::of(emulation).applied.is_empty() {
        return None;
    }
    let (name, target) = resolve_target(environment, None).ok()?;
    // One that can't start has a problem of its own, and still has the folder
    // it names.
    let cwd = match Launch::target(paths, global, environment, &Overrides::default()) {
        Ok(launch) => Some(launch.cwd),
        Err(_) => target
            .cwd
            .as_deref()
            .and_then(|cwd| paths.config_path(cwd).ok()),
    };
    find_place(paths, emulation, &target.exe, &target.args, cwd.as_deref())
        .is_none()
        .then(|| {
            let emulator = Emulator::from_config(&emulation.emulator);
            (name, Place::missing(emulator))
        })
}

#[cfg(test)]
mod tests;
