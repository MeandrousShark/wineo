//! One emulated game's own settings, as the page edits them. Which of them
//! apply is core's to say, so nothing here knows an emulator's rules.

use std::collections::BTreeMap;
use std::fmt;

use wineo_core::config::Emulation;
use wineo_core::emulator::{Emulator, Key, Reason, Setting, Settings, one_line};

use super::{Edits, EnvRow};
use crate::language::{self, tr};

/// `[emulation]` as the page holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EmulatorValues {
    /// Its `options` are always empty: `options` has them as rows.
    table: Emulation,
    /// In the order the rows show, which renames keep.
    pub(crate) options: Vec<EnvRow>,
}

/// A key's value in a dropdown, where `None` leaves it to the emulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyValue {
    emulator: Emulator,
    key: Key,
    /// As it's typed in the config.
    pub(crate) typed: Option<String>,
}

impl fmt::Display for KeyValue {
    /// A value the emulator doesn't take shows as it's written.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(typed) = &self.typed else {
            return f.write_str(&tr!("settings-choice-default"));
        };
        let known = self
            .emulator
            .setting_values(self.key)
            .is_some_and(|values| values.contains(&typed.as_str()));
        if !known {
            return f.write_str(&one_line(typed));
        }
        f.write_str(&match (self.key, typed.as_str()) {
            (Key::Resolution, "1") => tr!("settings-emulator-native"),
            (Key::Resolution, times) => tr!("settings-emulator-times", times = times),
            (Key::Renderer, "vulkan") => tr!("settings-emulator-vulkan"),
            (Key::Renderer, "opengl") => tr!("settings-emulator-opengl"),
            (Key::AspectRatio, "auto") => tr!("settings-emulator-automatic"),
            (Key::AspectRatio, "stretch") => tr!("settings-emulator-stretch"),
            (Key::Vsync, "true") => tr!("settings-emulator-on"),
            (Key::Vsync, "false") => tr!("settings-emulator-off"),
            // A ratio like 4:3 reads the same in every language.
            _ => typed.clone(),
        })
    }
}

pub(crate) fn key_label(key: Key) -> String {
    match key {
        Key::Resolution => tr!("settings-emulator-resolution"),
        Key::Renderer => tr!("settings-emulator-renderer"),
        Key::AspectRatio => tr!("settings-emulator-aspect-ratio"),
        Key::Vsync => tr!("settings-emulator-vsync"),
    }
}

/// What's wrong with a setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub(crate) text: String,
    /// It came with an edit, so Save waits for it. One that's in the file
    /// already never holds up another change.
    pub(crate) blocks: bool,
}

impl Problem {
    fn ignored(name: &str, reason: &Reason, blocks: bool) -> Self {
        let reason = || language::text(&reason.text());
        let text = if blocks {
            tr!(
                "settings-emulator-would-ignore",
                name = one_line(name),
                reason = reason()
            )
        } else {
            tr!("settings-emulator-ignored", reason = reason())
        };
        Self { text, blocks }
    }
}

impl EmulatorValues {
    pub(super) fn from_config(emulation: &Emulation) -> Self {
        let mut table = emulation.clone();
        let options = std::mem::take(&mut table.options)
            .into_iter()
            .map(|(key, value)| EnvRow { key, value })
            .collect();
        Self { table, options }
    }
    pub(crate) fn emulator(&self) -> Emulator {
        Emulator::from_config(&self.table.emulator)
    }
    /// Whether the emulator can be given `key`.
    pub(crate) fn offers(&self, key: Key) -> bool {
        self.emulator().setting_values(key).is_some()
    }
    pub(crate) fn value(&self, key: Key) -> KeyValue {
        KeyValue {
            emulator: self.emulator(),
            key,
            typed: key.value(&self.table),
        }
    }
    /// Default, then each value the emulator takes.
    pub(crate) fn choices(&self, key: Key) -> Vec<KeyValue> {
        let emulator = self.emulator();
        let values = emulator.setting_values(key).unwrap_or_default();
        std::iter::once(None)
            .chain(values.into_iter().map(|value| Some(value.to_owned())))
            .map(|typed| KeyValue {
                emulator,
                key,
                typed,
            })
            .collect()
    }
    pub(crate) fn set(&mut self, key: Key, typed: Option<String>) {
        match key {
            Key::Resolution => self.table.resolution = typed.and_then(|times| times.parse().ok()),
            Key::Renderer => self.table.renderer = typed,
            Key::AspectRatio => self.table.aspect_ratio = typed,
            Key::Vsync => self.table.vsync = typed.and_then(|on| on.parse().ok()),
        }
    }
    /// Whether anything is set, by a key or an option.
    pub(crate) fn any(&self) -> bool {
        !self.options.is_empty() || Key::ALL.into_iter().any(|key| self.is_set(key))
    }
    pub(crate) fn is_set(&self, key: Key) -> bool {
        key.value(&self.table).is_some()
    }
    /// Why `setting` is ignored with `options` beside the keys, if it is.
    fn reason(&self, setting: &Setting, options: BTreeMap<String, String>) -> Option<Reason> {
        let table = Emulation {
            options,
            ..self.table.clone()
        };
        Settings::of(&table)
            .ignored
            .into_iter()
            .find(|ignored| ignored.setting == *setting)
            .map(|ignored| ignored.reason)
    }
    fn option_reason(&self, row: &EnvRow) -> Option<Reason> {
        // On its own, since two rows can have one name until it's fixed.
        let options = BTreeMap::from([(row.key.clone(), row.value.clone())]);
        self.reason(&Setting::Option(row.key.clone()), options)
    }
    pub(crate) fn key_problem(&self, loaded: Option<&Self>, key: Key) -> Option<Problem> {
        let reason = self.reason(&Setting::Key(key), BTreeMap::new())?;
        let changed = loaded.is_none_or(|loaded| loaded.value(key).typed != self.value(key).typed);
        Some(Problem::ignored(&key_label(key), &reason, changed))
    }
    /// Each option's problem, in row order. Only the later of two with one
    /// name is marked, and only an edit can make two.
    pub(crate) fn option_problems(&self, loaded: Option<&Self>) -> Vec<Option<Problem>> {
        self.options
            .iter()
            .enumerate()
            .map(|(index, row)| {
                if self.options[..index]
                    .iter()
                    .any(|above| above.key == row.key)
                {
                    return Some(Problem {
                        text: duplicate(&row.key),
                        blocks: true,
                    });
                }
                let reason = self.option_reason(row)?;
                let changed = loaded.is_none_or(|loaded| !loaded.options.contains(row));
                if changed && row.key.is_empty() {
                    return Some(Problem {
                        text: tr!("settings-env-name-empty"),
                        blocks: true,
                    });
                }
                Some(Problem::ignored(&row.key, &reason, changed))
            })
            .collect()
    }
    /// Whether a new option can be added as typed, and what to say if not.
    /// A part that's still empty needs no words.
    pub(crate) fn new_option(&self, row: &EnvRow) -> (bool, Option<String>) {
        if row.key.is_empty() {
            return (false, None);
        }
        if self.options.iter().any(|option| option.key == row.key) {
            return (false, Some(duplicate(&row.key)));
        }
        match self.option_reason(row) {
            None => (true, None),
            Some(Reason::OptionEmpty) => (false, None),
            Some(reason) => (false, Some(Problem::ignored(&row.key, &reason, true).text)),
        }
    }
    /// The first problem that holds up Save.
    pub(super) fn problem(&self, loaded: Option<&Self>) -> Option<String> {
        Key::ALL
            .into_iter()
            .map(|key| self.key_problem(loaded, key))
            .chain(self.option_problems(loaded))
            .flatten()
            .find(|problem| problem.blocks)
            .map(|problem| problem.text)
    }
    fn option_map(&self) -> BTreeMap<&str, &str> {
        self.options
            .iter()
            .map(|row| (row.key.as_str(), row.value.as_str()))
            .collect()
    }
    /// Every setting that differs from `before`, with what it is now.
    fn changed(&self, before: &Self) -> Vec<(Setting, Option<String>)> {
        let mut changed: Vec<_> = Key::ALL
            .into_iter()
            .filter(|key| key.value(&before.table) != key.value(&self.table))
            .map(|key| (Setting::Key(key), key.value(&self.table)))
            .collect();
        let (before, after) = (before.option_map(), self.option_map());
        let names: std::collections::BTreeSet<_> = before.keys().chain(after.keys()).collect();
        for name in names {
            let value = after.get(name);
            if before.get(name) != value {
                changed.push((
                    Setting::Option((*name).to_owned()),
                    value.map(|value| (*value).to_owned()),
                ));
            }
        }
        changed
    }
    pub(super) fn changes(&self, before: &Self) -> usize {
        self.changed(before).len()
    }
    pub(super) fn edits(&self, before: &Self, edits: &mut Edits) {
        for (setting, value) in self.changed(before) {
            edits.write(setting.config_key(), value);
        }
    }
    /// Takes what the page doesn't edit, the emulator most of all, from a
    /// fresh read, and keeps the settings.
    pub(super) fn follow(&mut self, loaded: &Self) {
        self.table.emulator.clone_from(&loaded.table.emulator);
        self.table.system.clone_from(&loaded.table.system);
        self.table.rom.clone_from(&loaded.table.rom);
    }
}

fn duplicate(name: &str) -> String {
    tr!(
        "settings-emulator-option-duplicate",
        name = format!("{name:?}")
    )
}
