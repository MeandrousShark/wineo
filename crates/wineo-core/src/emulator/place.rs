//! Where a target's arguments take the game's own settings, and how each
//! emulator is given them.

use super::settings::DOLPHIN_BACKEND;
use super::{Applied, Emulator, flatpak_app_index};
use crate::text::{Text, text};

/// The option at `args[at]`, when it's `short` or `long`: its value, and how
/// many arguments it takes up. `-C=x` isn't one, since the emulators don't
/// read it as `x`.
fn option_at<'a>(
    args: &'a [String],
    at: usize,
    short: Option<&str>,
    long: &str,
) -> Option<(&'a str, usize)> {
    let arg = args[at].as_str();
    if arg == long || Some(arg) == short {
        return Some((args.get(at + 1)?, 2));
    }
    if let Some(value) = arg
        .strip_prefix(long)
        .and_then(|rest| rest.strip_prefix('='))
    {
        return Some((value, 1));
    }
    let value = arg.strip_prefix(short?)?;
    (!value.is_empty() && !value.starts_with('=')).then_some((value, 1))
}

/// Where a target's arguments take the settings: the shape wineo's import
/// writes, wherever it starts, so a Flatpak or a script in front is fine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Dolphin {
        /// Where the options go.
        at: usize,
        /// The target picks a renderer itself, which any `-C` would beat.
        renderer: bool,
    },
    RetroArch {
        core: usize,
        /// The last `--appendconfig`, the only one RetroArch reads.
        append: Option<usize>,
    },
}

impl Place {
    /// None when `args` don't run the game in `emulator` in that shape.
    /// `is_rom` says whether an argument is the game's rom.
    pub fn find(
        emulator: Emulator,
        args: &[String],
        is_rom: impl Fn(&str) -> bool,
    ) -> Option<Self> {
        match emulator {
            Emulator::Dolphin => Self::dolphin(args, is_rom),
            Emulator::RetroArch => Self::retroarch(args, is_rom),
            _ => None,
        }
    }

    fn dolphin(args: &[String], is_rom: impl Fn(&str) -> bool) -> Option<Self> {
        let (mut exec, mut config, mut renderer) = (None, None, false);
        let mut at = 0;
        while at < args.len() {
            // One before `-e` belongs to a script in front.
            if args[at] == "--" && exec.is_some() {
                break;
            }
            let mut used = 1;
            if let Some((value, length)) = option_at(args, at, Some("-C"), "--config") {
                // Not `env -C DIR` in front of the emulator.
                if value
                    .split_once('=')
                    .is_some_and(|(name, _)| !name.is_empty() && !name.contains('/'))
                {
                    config = config.or(Some(at));
                    used = length;
                }
            } else if let Some((value, length)) = option_at(args, at, Some("-e"), "--exec") {
                if is_rom(value) {
                    exec = exec.or(Some(at));
                    used = length;
                }
            } else if let Some((value, length)) = option_at(args, at, Some("-v"), "--video_backend")
                && !value.starts_with('-')
            {
                renderer = true;
                used = length;
            }
            at += used;
        }
        let exec = exec?;
        Some(Self::Dolphin {
            at: config.map_or(exec, |config| exec.min(config)),
            renderer,
        })
    }

    fn retroarch(args: &[String], is_rom: impl Fn(&str) -> bool) -> Option<Self> {
        let (mut core, mut append, mut rom) = (None, None, false);
        let mut options = true;
        let mut at = 0;
        while at < args.len() {
            let mut used = 1;
            if options && let Some((_, length)) = option_at(args, at, Some("-L"), "--libretro") {
                core = Some(at);
                used = length;
            } else if options && let Some((_, length)) = option_at(args, at, None, "--appendconfig")
            {
                append = Some(at);
                used = length;
            } else if args[at] == "--" && core.is_some() {
                options = false;
            } else if is_rom(&args[at]) {
                rom = true;
            }
            at += used;
        }
        let core = core?;
        rom.then_some(Self::RetroArch { core, append })
    }

    /// Why a target has no place, as part of a sentence with no full stop.
    pub fn missing(emulator: Emulator) -> Text {
        match emulator {
            Emulator::RetroArch => text!("core-runners-emulator-no-place-retroarch"),
            _ => text!("core-runners-emulator-no-place-dolphin"),
        }
    }
}

/// `args` with a `-C` for each of `applied`, at `at`. The target's own
/// options come later and win, and `renderer` leaves out wineo's.
pub(crate) fn dolphin_args(
    args: &[String],
    at: usize,
    renderer: bool,
    applied: &[Applied],
) -> Vec<String> {
    let options = applied
        .iter()
        .filter(|setting| !(renderer && setting.name.eq_ignore_ascii_case(DOLPHIN_BACKEND)))
        .flat_map(|setting| {
            [
                "-C".to_owned(),
                format!("{}={}", setting.name, setting.value),
            ]
        });
    let (before, after) = args.split_at(at);
    before
        .iter()
        .cloned()
        .chain(options)
        .chain(after.iter().cloned())
        .collect()
}

/// `args` with `file` the last one RetroArch appends to its config.
pub(crate) fn retroarch_args(
    args: &[String],
    core: usize,
    append: Option<usize>,
    file: &str,
) -> Vec<String> {
    let mut args = args.to_vec();
    match append {
        Some(at) => {
            // FILES on its own after it, or `--appendconfig=FILES`.
            let apart = args[at] == "--appendconfig";
            let files = &mut args[if apart { at + 1 } else { at }];
            if !files.is_empty() && files != "--appendconfig=" {
                files.push('|');
            }
            files.push_str(file);
        }
        None => {
            args.splice(core..core, ["--appendconfig".to_owned(), file.to_owned()]);
        }
    }
    args
}

/// Where `--filesystem` goes when `exe` and `args` are, or lead to, a
/// `flatpak run` before `end`: right before the app's id.
pub(crate) fn flatpak_share_at(exe: &str, args: &[String], end: usize) -> Option<usize> {
    std::iter::once(exe)
        .chain(args[..end].iter().map(String::as_str))
        .enumerate()
        .find_map(|(at, word)| Some(at + flatpak_app_index(word, &args[at..])?))
        .filter(|at| *at < end)
}

/// The file RetroArch appends to its config for the game. A line needs the
/// space before its `=`. Saving on exit is off whatever `quit_with_game` is,
/// or the game's settings would become everyone's.
pub(crate) fn retroarch_file(applied: &[Applied]) -> String {
    applied
        .iter()
        .map(|setting| (setting.name.as_str(), setting.value.as_str()))
        .chain([("config_save_on_exit", "false")])
        .map(|(name, value)| format!("{name} = \"{value}\"\n"))
        .collect()
}

#[cfg(test)]
mod tests;
