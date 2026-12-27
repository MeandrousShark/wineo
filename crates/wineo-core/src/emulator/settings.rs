//! One emulated game's own settings: which of `[emulation]`'s apply to its
//! emulator, and which are ignored and why. What the emulators take was
//! measured, in docs/sketches/emulated-games.md.

use super::Emulator;
use crate::config::Emulation;
use crate::text::{Text, all_of, any_of, text};

/// A setting wineo knows by its own name, in the order they're applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Resolution,
    Renderer,
    AspectRatio,
    Vsync,
}

impl Key {
    pub const ALL: [Self; 4] = [
        Self::Resolution,
        Self::Renderer,
        Self::AspectRatio,
        Self::Vsync,
    ];

    /// Its name in `[emulation]`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Resolution => "resolution",
            Self::Renderer => "renderer",
            Self::AspectRatio => "aspect_ratio",
            Self::Vsync => "vsync",
        }
    }

    /// What `emulation` has for it, as it's typed.
    pub fn value(self, emulation: &Emulation) -> Option<String> {
        match self {
            Self::Resolution => emulation.resolution.map(|times| times.to_string()),
            Self::Renderer => emulation.renderer.clone(),
            Self::AspectRatio => emulation.aspect_ratio.clone(),
            Self::Vsync => emulation.vsync.map(|on| on.to_string()),
        }
    }
}

/// The emulator's name for a setting, and each value with what the emulator
/// calls it.
struct Offer {
    name: &'static str,
    values: &'static [(&'static str, &'static str)],
}

fn offer(emulator: Emulator, key: Key) -> Option<Offer> {
    let (name, values): (_, &'static [_]) = match (emulator, key) {
        (Emulator::Dolphin, Key::Resolution) => (
            "Graphics.Settings.InternalResolution",
            &[
                ("1", "1"),
                ("2", "2"),
                ("3", "3"),
                ("4", "4"),
                ("5", "5"),
                ("6", "6"),
                ("7", "7"),
                ("8", "8"),
                ("9", "9"),
                ("10", "10"),
                ("11", "11"),
                ("12", "12"),
            ],
        ),
        (Emulator::Dolphin, Key::Renderer) => {
            (DOLPHIN_BACKEND, &[("vulkan", "Vulkan"), ("opengl", "OGL")])
        }
        (Emulator::Dolphin, Key::AspectRatio) => (
            "Graphics.Settings.AspectRatio",
            &[("auto", "0"), ("4:3", "2"), ("16:9", "1"), ("stretch", "3")],
        ),
        (Emulator::Dolphin, Key::Vsync) => (
            "Graphics.Hardware.VSync",
            &[("true", "True"), ("false", "False")],
        ),
        (Emulator::RetroArch, Key::Renderer) => {
            ("video_driver", &[("vulkan", "vulkan"), ("opengl", "gl")])
        }
        (Emulator::RetroArch, Key::AspectRatio) => (
            "aspect_ratio_index",
            &[
                ("auto", "22"),
                ("4:3", "0"),
                ("16:9", "1"),
                ("stretch", "24"),
            ],
        ),
        (Emulator::RetroArch, Key::Vsync) => {
            ("video_vsync", &[("true", "true"), ("false", "false")])
        }
        _ => return None,
    };
    Some(Offer { name, values })
}

pub(super) const DOLPHIN_BACKEND: &str = "Dolphin.Core.GFXBackend";

/// What wineo manages in RetroArch, so that a game's settings stay its own.
const RETROARCH_MANAGED: [&str; 2] = ["config_save_on_exit", "quit_on_close_content"];

/// Where RetroArch keeps core options, which every other game reads too.
const RETROARCH_SHARED: [&str; 2] = ["core_options_path", "global_core_options"];

impl Emulator {
    /// Whether one game can have settings of its own in this emulator, any
    /// of the keys below and `[emulation.options]`.
    pub fn takes_settings(self) -> bool {
        matches!(self, Self::Dolphin | Self::RetroArch)
    }

    /// The values `key` takes for a game in this emulator, as they're typed.
    /// None where it doesn't have the setting.
    pub fn setting_values(self, key: Key) -> Option<Vec<&'static str>> {
        offer(self, key).map(|offer| offer.values.iter().map(|(typed, _)| *typed).collect())
    }
}

/// One setting in `[emulation]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setting {
    Key(Key),
    /// One of `[emulation.options]`, by its name there.
    Option(String),
}

impl Setting {
    /// The key `wineo set` and `--unset` take for it.
    pub fn config_key(&self) -> String {
        match self {
            Self::Key(key) => format!("emulation.{}", key.name()),
            Self::Option(name) => format!("emulation.options.{name}"),
        }
    }

    /// `config_key` for a message.
    pub fn shown(&self) -> String {
        one_line(&self.config_key())
    }
}

/// `text` with its control characters escaped, since a hand-edited name or
/// value can hold any.
pub fn one_line(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            shown.extend(c.escape_default());
        } else {
            shown.push(c);
        }
    }
    shown
}

/// A setting that applies, in the emulator's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub setting: Setting,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ignored {
    pub setting: Setting,
    pub reason: Reason,
}

/// Why a setting is ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The emulator doesn't have it.
    Lacks(Emulator),
    /// The emulator doesn't take this value for the key.
    Value(Emulator, Key, String),
    /// Not the shape of the emulator's option names.
    OptionName(Emulator),
    OptionEmpty,
    /// The option's value has something that can't be passed.
    OptionValue(Emulator),
    /// wineo manages it.
    Managed,
    /// It would change other games' options too.
    Shared,
    /// This key is set, and is the same setting.
    Covered(Key),
}

impl Reason {
    /// Part of a sentence, with no full stop.
    pub fn text(&self) -> Text {
        match self {
            Self::Lacks(emulator) if emulator.takes_settings() => {
                let keys: Vec<&str> = Key::ALL
                    .into_iter()
                    .filter(|key| offer(*emulator, *key).is_some())
                    .map(Key::name)
                    .chain(["options"])
                    .collect();
                text!(
                    "core-runners-emulator-setting-lacks",
                    emulator = emulator.name(),
                    keys = all_of(&keys)
                )
            }
            Self::Lacks(_) => {
                let emulators: Vec<&str> = Emulator::BUILT_IN
                    .into_iter()
                    .filter(|emulator| emulator.takes_settings())
                    .map(Emulator::name)
                    .collect();
                text!(
                    "core-runners-emulator-setting-none",
                    emulators = all_of(&emulators)
                )
            }
            Self::Value(emulator, key, value) => {
                let values = emulator.setting_values(*key).unwrap_or_default();
                let value = one_line(value);
                match (key, values.as_slice()) {
                    (Key::Resolution, [first, .., last]) => text!(
                        "core-runners-emulator-setting-range",
                        emulator = emulator.name(),
                        first,
                        last,
                        value
                    ),
                    _ => text!(
                        "core-runners-emulator-setting-value",
                        emulator = emulator.name(),
                        values = any_of(&values),
                        value
                    ),
                }
            }
            Self::OptionName(Emulator::RetroArch) => {
                text!("core-runners-emulator-option-name-retroarch")
            }
            Self::OptionName(_) => text!("core-runners-emulator-option-name-dolphin"),
            Self::OptionEmpty => text!("core-runners-emulator-option-empty"),
            Self::OptionValue(Emulator::RetroArch) => {
                text!("core-runners-emulator-option-value-retroarch")
            }
            Self::OptionValue(_) => text!("core-runners-emulator-option-value-dolphin"),
            Self::Managed => text!("core-runners-emulator-option-managed"),
            Self::Shared => text!("core-runners-emulator-option-shared"),
            Self::Covered(key) => {
                text!("core-runners-emulator-option-covered", key = key.name())
            }
        }
    }
}

/// What a game's `[emulation]` comes to. Both lists have the keys in
/// `Key::ALL`'s order, then the options by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub applied: Vec<Applied>,
    pub ignored: Vec<Ignored>,
}

impl Settings {
    pub fn of(emulation: &Emulation) -> Self {
        let emulator = Emulator::from_config(&emulation.emulator);
        let mut settings = Self::default();
        for key in Key::ALL {
            let Some(value) = key.value(emulation) else {
                continue;
            };
            let checked = check_key(emulator, key, value);
            settings.push(Setting::Key(key), checked);
        }
        for (name, value) in &emulation.options {
            let checked = check_option(emulation, emulator, name, value)
                .map(|()| (name.clone(), value.clone()));
            settings.push(Setting::Option(name.clone()), checked);
        }
        settings
    }

    fn push(&mut self, setting: Setting, checked: Result<(String, String), Reason>) {
        match checked {
            Ok((name, value)) => self.applied.push(Applied {
                setting,
                name,
                value,
            }),
            Err(reason) => self.ignored.push(Ignored { setting, reason }),
        }
    }
}

fn check_key(emulator: Emulator, key: Key, value: String) -> Result<(String, String), Reason> {
    let offer = offer(emulator, key).ok_or(Reason::Lacks(emulator))?;
    match offer.values.iter().find(|(typed, _)| *typed == value) {
        Some((_, theirs)) => Ok((offer.name.to_owned(), (*theirs).to_owned())),
        None => Err(Reason::Value(emulator, key, value)),
    }
}

fn check_option(
    emulation: &Emulation,
    emulator: Emulator,
    name: &str,
    value: &str,
) -> Result<(), Reason> {
    let (named, refused) = match emulator {
        Emulator::Dolphin => (is_dolphin_name(name), '='),
        Emulator::RetroArch => (is_retroarch_name(name), '"'),
        _ => return Err(Reason::Lacks(emulator)),
    };
    if !named {
        return Err(Reason::OptionName(emulator));
    }
    if emulator == Emulator::RetroArch {
        if RETROARCH_MANAGED.contains(&name) {
            return Err(Reason::Managed);
        }
        if RETROARCH_SHARED.contains(&name) {
            return Err(Reason::Shared);
        }
    }
    // Dolphin finds a section and a key in any case.
    let covered = Key::ALL.into_iter().find(|key| {
        key.value(emulation).is_some()
            && offer(emulator, *key).is_some_and(|offer| offer.name.eq_ignore_ascii_case(name))
    });
    if let Some(key) = covered {
        return Err(Reason::Covered(key));
    }
    if value.is_empty() {
        return Err(Reason::OptionEmpty);
    }
    if value.chars().any(|c| c == refused || c.is_control()) {
        return Err(Reason::OptionValue(emulator));
    }
    Ok(())
}

fn is_dolphin_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    let word = |part: &str| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    matches!(parts.as_slice(), ["Dolphin" | "Graphics", section, key] if word(section) && word(key))
}

fn is_retroarch_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

#[cfg(test)]
mod tests;
