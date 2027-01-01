//! The global settings controls and their changes to the config file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use wineo_core::config::{Arch, ArtFetch, GlobalConfig};
use wineo_core::edit;
use wineo_core::library::{PadAction, PadButton};
use wineo_core::paths::Paths;

use super::appearance;
use super::form::{Edits, EnvRow, Switch, env_problem};
use super::load::{LibraryEdits, RunnerChoice};
use super::tabs::Tab;
use crate::language::{self, tr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    PrefixRoot,
    RunnerRoot,
    DxvkRoot,
    Vkd3dRoot,
    StopTimeout,
    LogLimitMb,
    GamesRoot,
    GogLanguage,
}

impl Field {
    pub(crate) const ROOTS: [Self; 4] = [
        Self::PrefixRoot,
        Self::RunnerRoot,
        Self::DxvkRoot,
        Self::Vkd3dRoot,
    ];
    pub(crate) const NUMBERS: [Self; 2] = [Self::StopTimeout, Self::LogLimitMb];
    /// What GOG installs use, shown in the GOG section.
    pub(crate) const GOG: [Self; 2] = [Self::GamesRoot, Self::GogLanguage];

    /// What a platform needs to show the field, if anything.
    pub(crate) fn feature(self) -> Option<wineo_core::capabilities::Feature> {
        use wineo_core::capabilities::Feature;
        match self {
            Self::RunnerRoot => Some(Feature::LinuxRunners),
            Self::DxvkRoot | Self::Vkd3dRoot => Some(Feature::Components),
            _ => None,
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::PrefixRoot => "defaults.prefix_root",
            Self::RunnerRoot => "defaults.runner_root",
            Self::DxvkRoot => "defaults.dxvk_root",
            Self::Vkd3dRoot => "defaults.vkd3d_root",
            Self::StopTimeout => "stop_timeout",
            Self::LogLimitMb => "log_limit_mb",
            Self::GamesRoot => "defaults.games_root",
            Self::GogLanguage => "gog.language",
        }
    }
    pub(crate) fn label(self) -> String {
        match self {
            Self::PrefixRoot => tr!("settings-field-prefix-root"),
            Self::RunnerRoot => tr!("settings-field-runner-root"),
            Self::DxvkRoot => tr!("settings-field-dxvk-root"),
            Self::Vkd3dRoot => tr!("settings-field-vkd3d-root"),
            Self::StopTimeout => tr!("settings-field-stop-timeout"),
            Self::LogLimitMb => tr!("settings-field-log-limit"),
            Self::GamesRoot => tr!("settings-field-games-root"),
            Self::GogLanguage => tr!("settings-field-gog-language"),
        }
    }
    pub(crate) fn default_root(self, paths: &Paths) -> std::path::PathBuf {
        match self {
            Self::PrefixRoot => paths.default_prefix_root(),
            Self::RunnerRoot => paths.default_runner_root(),
            Self::DxvkRoot => paths.default_dxvk_root(),
            Self::Vkd3dRoot => paths.default_vkd3d_root(),
            Self::GamesRoot => paths.default_games_root(),
            _ => unreachable!("root fields"),
        }
    }
    pub(crate) fn number(self) -> bool {
        matches!(self, Self::StopTimeout | Self::LogLimitMb)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Values {
    pub(crate) gamemode: Option<bool>,
    pub(crate) mangohud: Option<bool>,
    pub(crate) wayland: Option<bool>,
    pub(crate) runner: String,
    pub(crate) arch: Arch,
    pub(crate) prefix_root: String,
    pub(crate) runner_root: String,
    pub(crate) dxvk_root: String,
    pub(crate) vkd3d_root: String,
    pub(crate) stop_timeout: String,
    pub(crate) log_limit_mb: String,
    pub(crate) games_root: String,
    pub(crate) gog_language: String,
    pub(crate) art_fetch: ArtFetch,
    pub(crate) env: Vec<EnvRow>,
    /// Unset until the offer is answered, which reads as off.
    pub(crate) external_runners: Option<bool>,
    /// `[retroarch] quit_with_game`, which reads as on while unset.
    pub(crate) retroarch_quit: Option<bool>,
    /// `[steam] auto_import` in `library.toml`, which isn't this form's file,
    /// so it's saved on its own rather than through `edits`.
    pub(crate) auto_import: bool,
    /// `[desktop]` in `library.toml`, saved on its own the same way.
    pub(crate) desktop: wineo_core::library::Desktop,
    /// `[view] coverflow_fullscreen`, and `[input]` with its buttons: also
    /// `library.toml`'s, read here so the toolbar's `[view]` writes and
    /// another window's don't look like an outside change to this form.
    pub(crate) coverflow_fullscreen: bool,
    /// `[details] lookup`, which reads as off until it's answered.
    pub(crate) details_lookup: Option<bool>,
    pub(crate) input: wineo_core::library::Input,
}

impl Values {
    pub(crate) fn from_config(config: &GlobalConfig, text: Option<&str>) -> Self {
        let shown = |key: &str, value: u32| {
            text.filter(|text| edit::global_has_key(text, key))
                .map(|_| value.to_string())
                .unwrap_or_default()
        };
        Self {
            gamemode: config.gamemode,
            mangohud: config.mangohud,
            wayland: config.wayland,
            // The file's own, though this platform ignores it: picking another
            // replaces it, and any other save leaves it.
            runner: config
                .defaults
                .ignored_runner
                .as_ref()
                .unwrap_or(&config.defaults.runner)
                .clone(),
            arch: config.defaults.arch,
            prefix_root: config.defaults.prefix_root.clone().unwrap_or_default(),
            runner_root: config.defaults.runner_root.clone().unwrap_or_default(),
            dxvk_root: config.defaults.dxvk_root.clone().unwrap_or_default(),
            vkd3d_root: config.defaults.vkd3d_root.clone().unwrap_or_default(),
            stop_timeout: shown("stop_timeout", config.stop_timeout),
            log_limit_mb: shown("log_limit_mb", config.log_limit_mb),
            games_root: config.defaults.games_root.clone().unwrap_or_default(),
            gog_language: config.gog.language.clone().unwrap_or_default(),
            art_fetch: config.art.fetch,
            external_runners: config.external_runners,
            retroarch_quit: config.retroarch.quit_with_game,
            auto_import: false,
            desktop: wineo_core::library::Desktop::default(),
            coverflow_fullscreen: false,
            details_lookup: None,
            input: wineo_core::library::Input::default(),
            env: config
                .env
                .iter()
                .map(|(key, value)| EnvRow {
                    key: key.clone(),
                    value: value.clone(),
                })
                .collect(),
        }
    }
    pub(crate) fn switch(&self, key: Switch) -> Option<bool> {
        match key {
            Switch::Gamemode => self.gamemode,
            Switch::Mangohud => self.mangohud,
            Switch::Wayland => self.wayland,
        }
    }
    fn switch_mut(&mut self, key: Switch) -> &mut Option<bool> {
        match key {
            Switch::Gamemode => &mut self.gamemode,
            Switch::Mangohud => &mut self.mangohud,
            Switch::Wayland => &mut self.wayland,
        }
    }
    pub(crate) fn field(&self, field: Field) -> &str {
        match field {
            Field::PrefixRoot => &self.prefix_root,
            Field::RunnerRoot => &self.runner_root,
            Field::DxvkRoot => &self.dxvk_root,
            Field::Vkd3dRoot => &self.vkd3d_root,
            Field::StopTimeout => &self.stop_timeout,
            Field::LogLimitMb => &self.log_limit_mb,
            Field::GamesRoot => &self.games_root,
            Field::GogLanguage => &self.gog_language,
        }
    }
    fn field_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::PrefixRoot => &mut self.prefix_root,
            Field::RunnerRoot => &mut self.runner_root,
            Field::DxvkRoot => &mut self.dxvk_root,
            Field::Vkd3dRoot => &mut self.vkd3d_root,
            Field::StopTimeout => &mut self.stop_timeout,
            Field::LogLimitMb => &mut self.log_limit_mb,
            Field::GamesRoot => &mut self.games_root,
            Field::GogLanguage => &mut self.gog_language,
        }
    }
    pub(crate) fn set_field(&mut self, field: Field, value: String) -> bool {
        if field.number()
            && (!value.chars().all(|character| character.is_ascii_digit())
                || (!value.is_empty() && value.parse::<u32>().is_err()))
        {
            return false;
        }
        *self.field_mut(field) = value;
        true
    }
    pub(crate) fn env_problems(&self) -> Vec<Option<String>> {
        self.env
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let above: Vec<&str> = self.env[..index]
                    .iter()
                    .map(|row| row.key.as_str())
                    .collect();
                env_problem(&row.key, &row.value, true, &above)
            })
            .collect()
    }
    pub(crate) fn new_env_problem(&self, key: &str, value: &str) -> Option<String> {
        let keys: Vec<&str> = self.env.iter().map(|row| row.key.as_str()).collect();
        env_problem(key, value, true, &keys)
    }
    fn env_map(&self) -> BTreeMap<&str, &str> {
        self.env
            .iter()
            .map(|row| (row.key.as_str(), row.value.as_str()))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) loaded: Values,
    pub(crate) draft: Values,
}

impl Form {
    pub(crate) fn new(values: Values) -> Self {
        Self {
            loaded: values.clone(),
            draft: values,
        }
    }
    pub(crate) fn revert(&mut self) {
        self.draft = self.loaded.clone();
    }
    /// The new base can differ in `auto_import`, `[desktop]`,
    /// `coverflow_fullscreen`, `[details]`, or `[input]` alone, from another window, and
    /// an untouched control follows it.
    pub(crate) fn rebase(&mut self, values: Values) {
        if self.draft.auto_import == self.loaded.auto_import {
            self.draft.auto_import = values.auto_import;
        }
        if self.draft.desktop.tray == self.loaded.desktop.tray {
            self.draft.desktop.tray = values.desktop.tray;
        }
        if self.draft.desktop.close == self.loaded.desktop.close {
            self.draft.desktop.close = values.desktop.close;
        }
        if self.draft.desktop.on_start == self.loaded.desktop.on_start {
            self.draft.desktop.on_start = values.desktop.on_start;
        }
        if self.draft.desktop.on_stop == self.loaded.desktop.on_stop {
            self.draft.desktop.on_stop = values.desktop.on_stop;
        }
        if self.draft.coverflow_fullscreen == self.loaded.coverflow_fullscreen {
            self.draft.coverflow_fullscreen = values.coverflow_fullscreen;
        }
        if self.details_lookup_edit().is_none() {
            self.draft.details_lookup = values.details_lookup;
        }
        if self.draft.input.controller == self.loaded.input.controller {
            self.draft.input.controller = values.input.controller;
        }
        if self.draft.input.hint_bar == self.loaded.input.hint_bar {
            self.draft.input.hint_bar = values.input.hint_bar;
        }
        if self.draft.input.gamecube_adapter == self.loaded.input.gamecube_adapter {
            self.draft.input.gamecube_adapter = values.input.gamecube_adapter;
        }
        if self.draft.input.pad_type == self.loaded.input.pad_type {
            self.draft.input.pad_type = values.input.pad_type;
        }
        if self.draft.input.nintendo_swap_ab == self.loaded.input.nintendo_swap_ab {
            self.draft.input.nintendo_swap_ab = values.input.nintendo_swap_ab;
        }
        if self.draft.input.buttons == self.loaded.input.buttons {
            self.draft.input.buttons = values.input.buttons.clone();
        }
        self.loaded = values;
    }
    pub(crate) fn set_switch(&mut self, key: Switch, on: bool) {
        *self.draft.switch_mut(key) = if on {
            Some(true)
        } else if self.loaded.switch(key) == Some(false) {
            Some(false)
        } else {
            None
        };
    }
    /// Turning it off writes `false` once it was set, since that answers
    /// the offer. Off while still unset stays unset, so it can still ask.
    pub(crate) fn set_external_runners(&mut self, on: bool) {
        self.draft.external_runners = if on {
            Some(true)
        } else if self.loaded.external_runners.is_some() {
            Some(false)
        } else {
            None
        };
    }
    /// Turning it back on unsets the key again when it was unset, since
    /// unset is on.
    pub(crate) fn set_retroarch_quit(&mut self, on: bool) {
        self.draft.retroarch_quit = if !on {
            Some(false)
        } else if self.loaded.retroarch_quit.is_some() {
            Some(true)
        } else {
            None
        };
    }
    /// Puts `button` on `action`. The action that had it takes the
    /// button `action` had, so a pick never leaves two actions on one
    /// button. When `action` had none, after a hand edit left it unbound,
    /// the holder takes its own default if free, or the first free button. Only buttons off their default are
    /// kept, so saving writes just the changes.
    pub(crate) fn assign(&mut self, action: PadAction, button: PadButton) {
        let bindings = self.draft.input.bindings();
        let holder = bindings.action(button);
        if holder == Some(action) {
            return;
        }
        let mut resolved: BTreeMap<PadAction, PadButton> = PadAction::ALL
            .into_iter()
            .filter_map(|each| Some((each, bindings.button(each)?)))
            .collect();
        let old = resolved.remove(&action);
        resolved.insert(action, button);
        if let Some(holder) = holder {
            let used: BTreeSet<PadButton> = resolved
                .iter()
                .filter(|(each, _)| **each != holder)
                .map(|(_, button)| *button)
                .collect();
            let given = old.or_else(|| {
                std::iter::once(holder.default_button())
                    .chain(PadButton::ALL)
                    .find(|button| !used.contains(button))
            });
            match given {
                Some(given) => resolved.insert(holder, given),
                None => resolved.remove(&holder),
            };
        }
        self.draft.input.buttons = resolved
            .into_iter()
            .filter(|(each, button)| *button != each.default_button())
            .collect();
    }
    /// Every action back on its default button.
    pub(crate) fn reset_buttons(&mut self) {
        self.draft.input.buttons.clear();
    }
    pub(crate) fn changes(&self) -> usize {
        let edits = self.edits();
        edits.pairs.len()
            + edits.unset.len()
            + usize::from(self.auto_import_edit().is_some())
            + usize::from(self.coverflow_fullscreen_edit().is_some())
            + usize::from(self.details_lookup_edit().is_some())
            + usize::from(self.draft.desktop.tray != self.loaded.desktop.tray)
            + usize::from(self.draft.desktop.close != self.loaded.desktop.close)
            + usize::from(self.draft.desktop.on_start != self.loaded.desktop.on_start)
            + usize::from(self.draft.desktop.on_stop != self.loaded.desktop.on_stop)
            + usize::from(!same_input(&self.draft.input, &self.loaded.input))
    }
    /// The edits to keys on the Advanced tab, which Show advanced settings
    /// can't hide.
    pub(crate) fn advanced_changes(&self) -> usize {
        let edits = self.edits();
        edits
            .pairs
            .iter()
            .map(|(key, _)| key.as_str())
            .chain(edits.unset.iter().map(String::as_str))
            .chain(library_keys(&self.library_edits()))
            .filter(|key| tab_of(key) == Some(Tab::Advanced))
            .count()
    }
    /// What to save to `library.toml`, if anything changed there.
    pub(crate) fn library_edits(&self) -> LibraryEdits {
        LibraryEdits {
            auto_import: self.auto_import_edit(),
            desktop: (self.draft.desktop != self.loaded.desktop).then_some(self.draft.desktop),
            coverflow_fullscreen: self.coverflow_fullscreen_edit(),
            details_lookup: self.details_lookup_edit(),
            input: (!same_input(&self.draft.input, &self.loaded.input))
                .then(|| self.draft.input.clone()),
        }
    }
    /// What to save for `coverflow_fullscreen`, if it changed.
    pub(crate) fn coverflow_fullscreen_edit(&self) -> Option<bool> {
        (self.draft.coverflow_fullscreen != self.loaded.coverflow_fullscreen)
            .then_some(self.draft.coverflow_fullscreen)
    }
    /// What to save for `[details] lookup`, if it changed. Turned on and off
    /// again, the question still has no answer.
    pub(crate) fn details_lookup_edit(&self) -> Option<bool> {
        let on = self.draft.details_lookup.unwrap_or_default();
        (on != self.loaded.details_lookup.unwrap_or_default()).then_some(on)
    }
    /// What to save for `auto_import`, if it changed.
    pub(crate) fn auto_import_edit(&self) -> Option<bool> {
        (self.draft.auto_import != self.loaded.auto_import).then_some(self.draft.auto_import)
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.changes() != 0
    }
    pub(crate) fn problem(&self) -> Option<String> {
        if let Some(problem) = self.draft.env_problems().into_iter().flatten().next() {
            return Some(problem);
        }
        for field in Field::ROOTS {
            let value = self.draft.field(field);
            if value != self.loaded.field(field)
                && !value.is_empty()
                && !Path::new(value).is_absolute()
                && !value.starts_with("~/")
            {
                return Some(tr!("settings-prefix-relative"));
            }
        }
        self.gog_problem()
    }
    /// What's wrong with an edited Games folder or GOG language.
    pub(crate) fn gog_problem(&self) -> Option<String> {
        let edited = |field| {
            let value = self.draft.field(field);
            (value != self.loaded.field(field) && !value.is_empty()).then_some(value)
        };
        if let Some(value) = edited(Field::GamesRoot)
            && !Path::new(value).is_absolute()
            && !value.starts_with("~/")
        {
            return Some(tr!("settings-path-relative"));
        }
        edited(Field::GogLanguage)
            .and_then(|value| wineo_core::gog::language::validate(value).err())
            .map(|text| language::text(&text))
    }
    pub(crate) fn edits(&self) -> Edits {
        let (before, after) = (&self.loaded, &self.draft);
        let mut edits = Edits::default();
        for key in Switch::ALL {
            if before.switch(key) != after.switch(key) {
                if after.switch(key) == Some(true) {
                    edits.pairs.push((key.key().to_owned(), "true".to_owned()));
                } else {
                    edits.unset.push(key.key().to_owned());
                }
            }
        }
        if before.runner != after.runner {
            edits
                .pairs
                .push(("defaults.runner".to_owned(), after.runner.clone()));
        }
        if before.arch != after.arch {
            edits
                .pairs
                .push(("defaults.arch".to_owned(), after.arch.as_str().to_owned()));
        }
        for field in Field::ROOTS
            .into_iter()
            .chain(Field::NUMBERS)
            .chain(Field::GOG)
        {
            let (old, new) = (before.field(field), after.field(field));
            let changed = if field.number() {
                old.parse::<u32>().ok() != new.parse::<u32>().ok()
            } else {
                old != new
            };
            if changed {
                if new.is_empty() {
                    edits.unset.push(field.key().to_owned());
                } else {
                    let value = if field.number() {
                        new.parse::<u32>().expect("validated number").to_string()
                    } else {
                        new.to_owned()
                    };
                    edits.pairs.push((field.key().to_owned(), value));
                }
            }
        }
        if before.external_runners != after.external_runners {
            match after.external_runners {
                Some(on) => edits
                    .pairs
                    .push(("external_runners".to_owned(), on.to_string())),
                None => edits.unset.push("external_runners".to_owned()),
            }
        }
        if before.retroarch_quit != after.retroarch_quit {
            match after.retroarch_quit {
                Some(on) => edits
                    .pairs
                    .push(("retroarch.quit_with_game".to_owned(), on.to_string())),
                None => edits.unset.push("retroarch.quit_with_game".to_owned()),
            }
        }
        if before.art_fetch != after.art_fetch {
            edits
                .pairs
                .push(("art.fetch".to_owned(), after.art_fetch.to_string()));
        }
        let (old, new) = (before.env_map(), after.env_map());
        let keys: BTreeSet<&&str> = old.keys().chain(new.keys()).collect();
        for key in keys {
            match (old.get(key), new.get(key)) {
                (Some(_), None) => edits.unset.push(format!("env.{key}")),
                (old, Some(value)) if old != Some(value) => {
                    edits
                        .pairs
                        .push((format!("env.{key}"), (*value).to_owned()));
                }
                _ => {}
            }
        }
        edits
    }
}

/// The tab whose controls edit `key`, a key `Form::edits` writes to the
/// config file or one `library_keys` names. None for a key no tab claims,
/// which the partition test refuses.
pub(crate) fn tab_of(key: &str) -> Option<Tab> {
    match key {
        "gamemode"
        | "mangohud"
        | "wayland"
        | "art.fetch"
        | "retroarch.quit_with_game"
        | "desktop"
        | "view.coverflow_fullscreen"
        | "details.lookup" => Some(Tab::General),
        "input" => Some(Tab::Controller),
        "defaults.games_root" | "gog.language" | "steam.auto_import" => Some(Tab::Stores),
        "defaults.runner"
        | "defaults.arch"
        | "defaults.prefix_root"
        | "defaults.runner_root"
        | "defaults.dxvk_root"
        | "defaults.vkd3d_root"
        | "external_runners"
        | "stop_timeout"
        | "log_limit_mb" => Some(Tab::Advanced),
        _ if key.starts_with("env.") => Some(Tab::Advanced),
        _ => None,
    }
}

/// The `library.toml` parts `edits` changes, named for `tab_of`.
pub(crate) fn library_keys(edits: &LibraryEdits) -> Vec<&'static str> {
    // Named in full, so a new part can't be left out.
    let LibraryEdits {
        auto_import,
        desktop,
        coverflow_fullscreen,
        details_lookup,
        input,
    } = edits;
    [
        auto_import.map(|_| "steam.auto_import"),
        desktop.map(|_| "desktop"),
        coverflow_fullscreen.map(|_| "view.coverflow_fullscreen"),
        details_lookup.map(|_| "details.lookup"),
        input.as_ref().map(|_| "input"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Whether two `[input]`s save the same. A remap onto an action's own
/// button, which a hand edit can write, is the same as none.
fn same_input(a: &wineo_core::library::Input, b: &wineo_core::library::Input) -> bool {
    let changed = |input: &wineo_core::library::Input| -> BTreeMap<PadAction, PadButton> {
        input
            .buttons
            .iter()
            .filter(|(action, button)| **button != action.default_button())
            .map(|(action, button)| (*action, *button))
            .collect()
    };
    a.controller == b.controller
        && a.hint_bar == b.hint_bar
        && a.gamecube_adapter == b.gamecube_adapter
        && a.pad_type == b.pad_type
        && a.nintendo_swap_ab == b.nintendo_swap_ab
        && changed(a) == changed(b)
}

pub(crate) struct Editor {
    pub(crate) form: Form,
    /// The Appearance tab, which saves to `library.toml` instead.
    pub(crate) appearance: appearance::Form,
    pub(crate) runners: Vec<RunnerChoice>,
    pub(crate) new_env: EnvRow,
    /// A Steam install was there when the page loaded.
    pub(crate) steam_found: bool,
}

impl Editor {
    pub(crate) fn new(
        values: Values,
        appearance: crate::theme::Appearance,
        themes: Vec<crate::theme::Custom>,
        runners: Vec<RunnerChoice>,
        steam_found: bool,
    ) -> Self {
        Self {
            form: Form::new(values),
            appearance: appearance::Form::new(appearance, themes),
            runners,
            new_env: EnvRow::default(),
            steam_found,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed_form(text: &str) -> Form {
        let config = GlobalConfig::parse(Path::new("global.toml"), text).unwrap();
        Form::new(Values::from_config(&config, Some(text)))
    }

    #[test]
    fn launch_switches_write_true_and_off_unsets_only_a_true_key() {
        let mut form = parsed_form("gamemode = true\nmangohud = false\n");
        form.set_switch(Switch::Gamemode, false);
        form.set_switch(Switch::Mangohud, false);
        form.set_switch(Switch::Wayland, true);
        let edits = form.edits();
        assert_eq!(edits.unset, ["gamemode"]);
        assert_eq!(edits.pairs, [("wayland".to_owned(), "true".to_owned())]);
        form.set_switch(Switch::Wayland, false);
        assert_eq!(form.edits().unset, ["gamemode"]);
        let untouched = parsed_form("mangohud = false\n");
        assert_eq!(untouched.changes(), 0);
    }

    #[test]
    fn runner_arch_and_art_write_their_core_values() {
        let mut form = parsed_form("");
        form.draft.runner = "GE-Proton-Latest".to_owned();
        form.draft.arch = Arch::Win32;
        form.draft.art_fetch = ArtFetch::Icon;
        assert_eq!(
            form.edits().pairs,
            [
                ("defaults.runner".to_owned(), "GE-Proton-Latest".to_owned()),
                ("defaults.arch".to_owned(), "win32".to_owned()),
                ("art.fetch".to_owned(), "icon".to_owned()),
            ]
        );
        form.revert();
        assert!(!form.is_dirty());
    }

    #[test]
    fn external_runners_reads_unset_as_off_and_writes_the_answer() {
        let mut form = parsed_form("");
        assert_eq!(form.draft.external_runners, None);
        form.set_external_runners(false);
        assert_eq!(form.changes(), 0);
        form.set_external_runners(true);
        assert_eq!(
            form.edits().pairs,
            [("external_runners".to_owned(), "true".to_owned())]
        );
        form.set_external_runners(false);
        assert_eq!(form.changes(), 0);

        let mut form = parsed_form("external_runners = true\n");
        assert_eq!(form.draft.external_runners, Some(true));
        form.set_external_runners(false);
        assert_eq!(
            form.edits().pairs,
            [("external_runners".to_owned(), "false".to_owned())]
        );
    }

    #[test]
    fn retroarch_quit_reads_unset_as_on_and_writes_the_change() {
        let mut form = parsed_form("");
        assert_eq!(form.draft.retroarch_quit, None);
        form.set_retroarch_quit(true);
        assert_eq!(form.changes(), 0);
        form.set_retroarch_quit(false);
        assert_eq!(
            form.edits().pairs,
            [("retroarch.quit_with_game".to_owned(), "false".to_owned())]
        );
        form.set_retroarch_quit(true);
        assert_eq!(form.changes(), 0);

        let mut form = parsed_form("[retroarch]\nquit_with_game = false\n");
        assert_eq!(form.draft.retroarch_quit, Some(false));
        form.set_retroarch_quit(true);
        assert_eq!(
            form.edits().pairs,
            [("retroarch.quit_with_game".to_owned(), "true".to_owned())]
        );
    }

    #[test]
    fn every_root_writes_and_clears() {
        for field in Field::ROOTS {
            let mut form = parsed_form("");
            assert!(form.draft.set_field(field, "~/custom".to_owned()));
            assert_eq!(
                form.edits().pairs,
                [(field.key().to_owned(), "~/custom".to_owned())]
            );
            assert!(form.problem().is_none());
            form.rebase(form.draft.clone());
            assert!(form.draft.set_field(field, String::new()));
            assert_eq!(form.edits().unset, [field.key()]);
        }
    }

    #[test]
    fn roots_require_absolute_or_home_paths_when_edited() {
        for field in Field::ROOTS {
            let mut form = parsed_form("");
            form.draft.set_field(field, "relative/path".to_owned());
            assert_eq!(
                form.problem().as_deref(),
                Some("The prefix must be absolute or start with ~/.")
            );
            form.draft.set_field(field, "/absolute/path".to_owned());
            assert!(form.problem().is_none());
        }
        let form = parsed_form("[defaults]\nrunner_root = \"relative/path\"\n");
        assert!(form.problem().is_none());
    }

    #[test]
    fn numbers_accept_digits_compare_parsed_values_and_unset() {
        let mut form = parsed_form("stop_timeout = 5\nlog_limit_mb = 50\n");
        assert!(form.draft.set_field(Field::StopTimeout, "005".to_owned()));
        assert_eq!(form.changes(), 0);
        assert!(!form.draft.set_field(Field::StopTimeout, "+5".to_owned()));
        assert!(
            !form
                .draft
                .set_field(Field::StopTimeout, "4294967296".to_owned())
        );
        assert!(form.draft.set_field(Field::StopTimeout, "6".to_owned()));
        assert!(form.draft.set_field(Field::LogLimitMb, String::new()));
        assert_eq!(
            form.edits().pairs,
            [("stop_timeout".to_owned(), "6".to_owned())]
        );
        assert_eq!(form.edits().unset, ["log_limit_mb"]);
        let absent = parsed_form("");
        assert!(absent.draft.stop_timeout.is_empty());
        assert!(absent.draft.log_limit_mb.is_empty());
    }

    #[test]
    fn env_rows_change_rename_and_refuse_wineprefix() {
        let mut form = parsed_form("[env]\nOLD = \"one\"\n");
        form.draft.env[0].key = "NEW".to_owned();
        form.draft.env[0].value = "two".to_owned();
        assert_eq!(form.edits().unset, ["env.OLD"]);
        assert_eq!(
            form.edits().pairs,
            [("env.NEW".to_owned(), "two".to_owned())]
        );
        assert!(
            form.draft
                .new_env_problem("WINEPREFIX", "/tmp/pfx")
                .is_some()
        );
        form.draft.env[0].key = "WINEPREFIX".to_owned();
        assert!(form.problem().is_some());
    }
}
