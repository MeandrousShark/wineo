//! Where a target's arguments take the game's own settings, and how each
//! emulator is given them.

use std::path::Path;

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
/// writes, with a Flatpak or a wrapper in front or not. Each index is into
/// the arguments.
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
        /// Where a Flatpak takes the folder it has to read.
        share: Option<usize>,
    },
}

/// Whether `word` runs `emulator`, going by its name.
fn is_program(emulator: Emulator, word: &str) -> bool {
    word.ends_with(".AppImage")
        || Path::new(word)
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| emulator.path_names().contains(&name))
}

impl Place {
    /// None when `exe` with `args` doesn't run the game in `emulator` in that
    /// shape. `is_rom` says whether an argument is the game's rom.
    ///
    /// What's in front of the emulator can have a `-v`, `-C`, or `-L` of its
    /// own, so the emulator's arguments start, in this order: after a
    /// Flatpak's app, after the emulator's program, after a wrapper's `--`,
    /// or at the beginning. A script with options by the same names, no
    /// `--`, and a program wineo can't tell by name is a known limit: its
    /// options are taken for the emulator's.
    pub fn find(
        emulator: Emulator,
        exe: &str,
        args: &[String],
        is_rom: impl Fn(&str) -> bool,
    ) -> Option<Self> {
        let from = |start: usize| match emulator {
            Emulator::Dolphin => Self::dolphin(args, start, &is_rom),
            Emulator::RetroArch => Self::retroarch(args, start, &is_rom),
            _ => None,
        };
        // `words[at]` is right before `args[at]`.
        let words: Vec<&str> = std::iter::once(exe)
            .chain(args.iter().map(String::as_str))
            .collect();
        let app = words
            .iter()
            .enumerate()
            .find_map(|(at, word)| Some(at + flatpak_app_index(word, &args[at..])?));
        if let Some(app) = app {
            // With a `--` before it, this starts at the id, which is no option.
            let mut place = from(app + 1)?;
            if let Self::RetroArch { share, .. } = &mut place {
                *share = Some(app);
            }
            return Some(place);
        }
        let last = |starts: &dyn Fn(&str) -> bool| {
            (0..words.len())
                .rev()
                .filter(|at| starts(words[*at]))
                .find_map(from)
        };
        // Nothing is in front of the target's own program, and a folder named
        // like it can be one of its options' values.
        let own = is_program(emulator, exe).then(|| from(0)).flatten();
        own.or_else(|| last(&|word| is_program(emulator, word)))
            .or_else(|| last(&|word| word == "--"))
            .or_else(|| from(0))
    }

    fn dolphin(args: &[String], start: usize, is_rom: &dyn Fn(&str) -> bool) -> Option<Self> {
        let (mut exec, mut config, mut renderer) = (None, None, false);
        let mut at = start;
        while at < args.len() && args[at] != "--" {
            let mut used = 1;
            if let Some((value, length)) = option_at(args, at, Some("-C"), "--config") {
                // Dolphin ignores any other, so it can be a script's.
                if value.contains('=') {
                    config = config.or(Some(at));
                }
                used = length;
            } else if let Some((value, length)) = option_at(args, at, Some("-e"), "--exec") {
                if is_rom(value) {
                    exec = exec.or(Some(at));
                }
                used = length;
            } else if let Some((_, length)) = option_at(args, at, Some("-v"), "--video_backend") {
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

    fn retroarch(args: &[String], start: usize, is_rom: &dyn Fn(&str) -> bool) -> Option<Self> {
        let (mut core, mut append, mut rom) = (None, None, false);
        let mut options = true;
        let mut at = start;
        while at < args.len() {
            let mut used = 1;
            if options && let Some((_, length)) = option_at(args, at, Some("-L"), "--libretro") {
                core = Some(at);
                used = length;
            } else if options && let Some((_, length)) = option_at(args, at, None, "--appendconfig")
            {
                append = Some(at);
                used = length;
            } else if args[at] == "--" {
                options = false;
            } else if is_rom(&args[at]) {
                rom = true;
            }
            at += used;
        }
        let core = core?;
        rom.then_some(Self::RetroArch {
            core,
            append,
            share: None,
        })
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
