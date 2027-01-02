//! The global page's Appearance tab: which theme shows, whether it follows
//! the system, Improve readability, custom themes, and Accessibility. Its
//! edits preview at once.

use crate::ui::text_input;
use std::collections::{BTreeMap, HashSet};

use iced::theme::Mode;
use iced::widget::{Column, Space, button, column, container, row, scrollable, stack, text};
use iced::{Center, Element, Fill, Font, border};
use wineo_core::library::{INTERFACE_SIZE_MAX, INTERFACE_SIZE_MIN, Motion};
use wineo_core::themes::{ROLES, normalize_color};

use super::Event;
use super::choice::{Menu, choice};
use crate::Message;
use crate::chips::input_style;
use crate::dropdown::dropdown;
use crate::language::tr;
use crate::library_menu::{CHECK, check_box, icon};
use crate::motion::Choice as MotionChoice;
use crate::theme::{self, Appearance, Custom, PRESETS, Palette, Preset, PresetKind, Shown};
use crate::ui::{
    ListRow, PICK_LIST_PADDING, ScrollStyle, accent_ink, dropdown_arrow, dropdown_popup_style,
    dropdown_style, list_group, list_row, list_row_style, list_row_text, section_heading,
};

pub(crate) const FOLLOW_ID: &str = "appearance-follow-system";
pub(crate) const READABILITY_ID: &str = "appearance-readability";

/// One change to the appearance draft, or to how the Colors section shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    FollowSystem(bool),
    /// The id of the theme for the slot.
    Theme(Slot, String),
    ImproveReadability(bool),
    Motion(Motion),
    /// In percent.
    InterfaceSize(u16),
    /// A family name, or None for the built-in font.
    Font(Option<String>),
    FontOpen,
    FontClose,
    /// Closes it from the keyboard, which keeps focus on the control.
    FontEscape,
    FontQuery(String),
    /// Moves the highlight up a row when true, down otherwise, wrapping
    /// around at the ends like the Library's menus.
    FontMove(bool),
    /// Picks the highlighted row.
    FontSubmit,
    /// A language tag, or None to follow the system.
    Language(Option<String>),
    /// Copies the theme the slot shows to a new custom theme, which the slot
    /// then shows.
    Copy(Slot),
    /// A custom theme's id, a role's index in `ROLES`, and the typed hex.
    Color(String, usize, String),
    /// Opens the name field for a custom theme's id.
    RenameOpen(String),
    RenameText(String),
    RenameApply,
    RenameCancel,
    /// Asks before deleting a custom theme's id.
    AskDelete(String),
    KeepTheme,
    Delete(String),
}

/// Which theme setting a list picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    Dark,
    Light,
    /// The one theme used when not following the system.
    Theme,
}

impl Slot {
    pub(crate) fn list(self) -> &'static str {
        match self {
            Self::Dark => "appearance-dark",
            Self::Light => "appearance-light",
            Self::Theme => "appearance-theme",
        }
    }
    fn heading(self) -> String {
        match self {
            Self::Dark => tr!("settings-theme-dark"),
            Self::Light => tr!("settings-theme-light"),
            Self::Theme => tr!("settings-theme"),
        }
    }
    pub(crate) fn kind(self) -> Option<PresetKind> {
        match self {
            Self::Dark => Some(PresetKind::Dark),
            Self::Light => Some(PresetKind::Light),
            Self::Theme => None,
        }
    }
    pub(crate) fn id(self, appearance: &Appearance) -> &str {
        match self {
            Self::Dark => &appearance.dark,
            Self::Light => &appearance.light,
            Self::Theme => &appearance.theme,
        }
    }
    fn id_mut(self, appearance: &mut Appearance) -> &mut String {
        match self {
            Self::Dark => &mut appearance.dark,
            Self::Light => &mut appearance.light,
            Self::Theme => &mut appearance.theme,
        }
    }
    /// The focus id of the row for theme `id` in this slot's list.
    pub(crate) fn row_id(self, id: &str) -> String {
        format!("{}-{id}", self.list())
    }
}

/// The saved appearance and custom themes, and the drafts the page previews.
/// Theme edits are the difference between the two lists, so a save that
/// lands partway leaves exactly what didn't land as edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) loaded: Appearance,
    pub(crate) draft: Appearance,
    pub(crate) loaded_themes: Vec<Custom>,
    pub(crate) themes: Vec<Custom>,
    /// Hex text that isn't a color, by theme id and role, so the field keeps
    /// what was typed while the theme keeps its last good color.
    inputs: BTreeMap<(String, usize), String>,
    pub(crate) renaming: Option<Rename>,
    pub(crate) deleting: Option<String>,
    /// Numbers the temporary ids of copies not saved yet.
    copies: u32,
    pub(crate) font_picker: Option<FontPicker>,
    /// The family the draft's font resolves to, which the app sets. A
    /// family that isn't installed shows as the built-in font, while the
    /// draft keeps its name.
    pub(crate) font_in_use: &'static str,
    /// Whether `font_in_use` can draw its own name, which the app decides
    /// when the family changes. The closed dropdown shows the built-in
    /// font otherwise.
    pub(crate) font_in_use_draws_name: bool,
    /// `WINEO_LANGUAGE` picks the language, which the app decides, so the
    /// Language row can't change what shows.
    pub(crate) language_overridden: bool,
    /// Nobody fluent has checked the language showing, which the app decides
    /// too: it can come from the system or from `WINEO_LANGUAGE`.
    pub(crate) language_unchecked: bool,
}

/// The open Font dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FontPicker {
    pub(crate) query: String,
    /// Read when it opened, so a font installed since shows next time.
    pub(crate) families: Vec<&'static str>,
    /// Those of `families` whose rows draw in the built-in font, since
    /// their own can't draw their names. Decided with the list.
    pub(crate) fallback: HashSet<&'static str>,
    /// The index in `rows` of the row Enter picks.
    pub(crate) highlight: usize,
}

pub(crate) fn built_in_label() -> String {
    tr!("settings-font-built-in")
}
pub(super) const SIZE_ID: &str = "appearance-size";
pub(crate) const FONT_ID: &str = "appearance-font";
pub(super) const LANGUAGE_ID: &str = "appearance-language";
pub(super) const LANGUAGE_REPORT_ID: &str = "appearance-language-report";
pub(crate) const MOTION_ID: &str = "appearance-motion";
pub(crate) const FONT_SEARCH_ID: &str = "appearance-font-search";
pub(crate) const FONT_LIST_ID: &str = "appearance-font-list";

impl FontPicker {
    /// The rows the search shows: the built-in font first, then the
    /// families, each with what picking it sets.
    pub(crate) fn rows(&self) -> Vec<(String, Option<&'static str>)> {
        let query = self.query.trim().to_lowercase();
        std::iter::once((built_in_label(), None))
            .chain(
                self.families
                    .iter()
                    .map(|family| ((*family).to_owned(), Some(*family))),
            )
            .filter(|(label, _)| label.to_lowercase().contains(&query))
            .collect()
    }
    /// The id of the highlighted row's container, for scrolling it into view.
    pub(crate) fn highlighted_id(&self) -> Option<iced::widget::Id> {
        self.rows()
            .get(self.highlight)
            .map(|(label, _)| font_row_id(label))
    }
}

pub(crate) fn font_row_id(label: &str) -> iced::widget::Id {
    iced::widget::Id::from(format!("appearance-font-row:{label}"))
}

/// The open name field of a custom theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rename {
    pub(crate) id: String,
    pub(crate) text: String,
    /// The last Rename was refused for a name another theme has.
    pub(crate) taken: bool,
}

/// What Save writes for the Appearance tab, in the order it writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToSave {
    /// New themes, each still under its temporary id.
    pub(crate) creates: Vec<Custom>,
    /// Themes whose colors changed.
    pub(crate) updates: Vec<Custom>,
    /// File ids and new names.
    pub(crate) renames: Vec<(String, String)>,
    /// `[appearance]`, when it changed. It may name a new theme by its
    /// temporary id, which the save maps to the real one first.
    pub(crate) appearance: Option<Appearance>,
    /// File ids.
    pub(crate) deletes: Vec<String>,
}

/// A copy's id until Save creates its file. Core refuses a `/` in an id, so
/// one that was never mapped can't name a file.
const NEW_PREFIX: &str = "custom:new/";

pub(crate) fn is_new(id: &str) -> bool {
    id.starts_with(NEW_PREFIX)
}

pub(crate) fn name_taken_note() -> String {
    tr!("settings-theme-name-taken")
}

impl Form {
    pub(crate) fn new(appearance: Appearance, themes: Vec<Custom>) -> Self {
        Self {
            loaded: appearance.clone(),
            draft: appearance,
            loaded_themes: themes.clone(),
            themes,
            inputs: BTreeMap::new(),
            renaming: None,
            deleting: None,
            copies: 0,
            font_picker: None,
            font_in_use: crate::fonts::BUILT_IN,
            font_in_use_draws_name: true,
            language_overridden: false,
            language_unchecked: false,
        }
    }
    /// The draft appearance and themes, which a load compares to tell edits
    /// made while it ran.
    pub(crate) fn drafts(&self) -> (Appearance, Vec<Custom>) {
        (self.draft.clone(), self.themes.clone())
    }
    /// `mode` is the system's, which decides the theme showing while
    /// following it.
    pub(crate) fn apply(&mut self, edit: Edit, mode: Mode) {
        match edit {
            Edit::FollowSystem(on) => {
                // Pending with the maintainer: the single list starts on the
                // theme showing, so turning following off changes nothing on
                // screen.
                if self.draft.follow_system && !on {
                    let showing = self.showing_slot(mode);
                    self.draft.theme = self.shown(showing).id().to_owned();
                }
                self.draft.follow_system = on;
            }
            Edit::Theme(slot, id) => *slot.id_mut(&mut self.draft) = id,
            Edit::ImproveReadability(on) => self.draft.improve_readability = on,
            Edit::Motion(motion) => self.draft.motion = motion,
            Edit::InterfaceSize(size) => {
                self.draft.interface_size = size.clamp(INTERFACE_SIZE_MIN, INTERFACE_SIZE_MAX);
            }
            Edit::Font(font) => {
                self.draft.font = font;
                self.font_picker = None;
            }
            Edit::FontOpen => {
                let crate::fonts::Families { names, fallback } = crate::fonts::families();
                let mut picker = FontPicker {
                    query: String::new(),
                    families: names,
                    fallback,
                    highlight: 0,
                };
                let in_use = self.font_in_use;
                picker.highlight = picker
                    .rows()
                    .iter()
                    .position(|(_, family)| family.unwrap_or(crate::fonts::BUILT_IN) == in_use)
                    .unwrap_or(0);
                self.font_picker = Some(picker);
            }
            Edit::FontClose | Edit::FontEscape => self.font_picker = None,
            Edit::Language(language) => self.draft.language = language,
            Edit::FontQuery(query) => {
                if let Some(picker) = &mut self.font_picker {
                    picker.query = query;
                    picker.highlight = 0;
                }
            }
            Edit::FontMove(up) => {
                if let Some(picker) = &mut self.font_picker {
                    let count = picker.rows().len();
                    if count > 0 {
                        picker.highlight = if up {
                            (picker.highlight + count - 1) % count
                        } else {
                            (picker.highlight + 1) % count
                        };
                    }
                }
            }
            Edit::FontSubmit => {
                let highlighted = self
                    .font_picker
                    .as_ref()
                    .and_then(|picker| picker.rows().get(picker.highlight).cloned());
                if let Some((_, font)) = highlighted {
                    self.apply(Edit::Font(font.map(str::to_owned)), mode);
                }
            }
            Edit::Copy(slot) => self.copy(slot),
            Edit::Color(id, role, text) => self.set_color(&id, role, text),
            Edit::RenameOpen(id) => {
                if let Some(theme) = self.editable(&id) {
                    self.renaming = Some(Rename {
                        text: theme.name.clone(),
                        id,
                        taken: false,
                    });
                }
            }
            Edit::RenameText(text) => {
                if let Some(rename) = &mut self.renaming {
                    rename.text = text;
                    rename.taken = false;
                }
            }
            Edit::RenameApply => self.rename(),
            Edit::RenameCancel => self.renaming = None,
            Edit::AskDelete(id) => {
                if self.editable(&id).is_some() {
                    self.deleting = Some(id);
                }
            }
            Edit::KeepTheme => self.deleting = None,
            Edit::Delete(id) => {
                if self.deleting.as_deref() == Some(id.as_str()) {
                    self.delete(&id);
                }
            }
        }
    }
    /// The slot whose theme the app shows under `mode`.
    pub(crate) fn showing_slot(&self, mode: Mode) -> Slot {
        if !self.draft.follow_system {
            Slot::Theme
        } else if mode == Mode::Light {
            Slot::Light
        } else {
            Slot::Dark
        }
    }
    pub(crate) fn shown(&self, slot: Slot) -> Shown<'_> {
        theme::shown(slot.id(&self.draft), slot.kind(), &self.themes)
    }
    /// The draft's custom theme `id`, unless it's read-only.
    fn editable(&self, id: &str) -> Option<&Custom> {
        self.themes
            .iter()
            .find(|theme| theme.id == id && !theme.read_only)
    }
    fn editable_mut(&mut self, id: &str) -> Option<&mut Custom> {
        self.themes
            .iter_mut()
            .find(|theme| theme.id == id && !theme.read_only)
    }
    /// Whether a custom theme other than `id` is called `name`, ignoring case
    /// the way core's rename does, so the inline check agrees with the save.
    pub(super) fn name_taken(&self, name: &str, id: Option<&str>) -> bool {
        let name = wineo_core::name::fold_case(name);
        self.themes.iter().any(|theme| {
            Some(theme.id.as_str()) != id && wineo_core::name::fold_case(&theme.name) == name
        })
    }
    fn copy(&mut self, slot: Slot) {
        let source = self.shown(slot);
        let based_on = match source {
            Shown::Preset(preset) => Some(preset.id.to_owned()),
            Shown::Custom(custom) => custom.based_on.clone(),
        };
        let name = self.free_name(copy_name(source.name()));
        let theme = Custom {
            id: String::new(),
            name,
            kind: source.kind(),
            based_on,
            colors: theme::colors_of(source.palette()),
            read_only: false,
        };
        let id = self.new_id();
        *slot.id_mut(&mut self.draft) = id.clone();
        self.themes.push(Custom { id, ..theme });
        self.renaming = None;
        self.deleting = None;
    }
    /// `base`, or `base 2`, `base 3` and so on, the first no theme has,
    /// ignoring case.
    fn free_name(&self, base: String) -> String {
        let mut name = base.clone();
        let mut attempt = 1;
        while self.name_taken(&name, None)
            || PRESETS
                .iter()
                .any(|preset| preset.name.to_lowercase() == name.to_lowercase())
        {
            attempt += 1;
            name = format!("{base} {attempt}");
        }
        name
    }
    fn new_id(&mut self) -> String {
        self.copies += 1;
        format!("{NEW_PREFIX}{}", self.copies)
    }
    fn set_color(&mut self, id: &str, role: usize, text: String) {
        if role >= ROLES.len() {
            return;
        }
        let key = (id.to_owned(), role);
        let Some(theme) = self.editable_mut(id) else {
            return;
        };
        match normalize_color(&text) {
            Some(color) => {
                *theme::color_mut(&mut theme.colors, role) = Some(color);
                self.inputs.remove(&key);
            }
            None => {
                self.inputs.insert(key, text);
            }
        }
    }
    fn rename(&mut self) {
        let Some(rename) = &self.renaming else {
            return;
        };
        let (id, name) = (rename.id.clone(), rename.text.trim().to_owned());
        if name.is_empty() {
            return;
        }
        if self.name_taken(&name, Some(&id)) {
            if let Some(rename) = &mut self.renaming {
                rename.taken = true;
            }
            return;
        }
        if let Some(theme) = self.editable_mut(&id) {
            theme.name = name;
        }
        self.renaming = None;
    }
    fn delete(&mut self, id: &str) {
        let Some(index) = self.themes.iter().position(|theme| theme.id == id) else {
            return;
        };
        let theme = self.themes.remove(index);
        for slot in [Slot::Dark, Slot::Light, Slot::Theme] {
            let kind = slot.kind().or(Some(theme.kind));
            let current = slot.id_mut(&mut self.draft);
            if *current == id {
                *current = theme::default_preset(kind).id.to_owned();
            }
        }
        self.inputs.retain(|(theme, _), _| theme != id);
        if self.renaming.as_ref().is_some_and(|rename| rename.id == id) {
            self.renaming = None;
        }
        self.deleting = None;
    }
    /// The text a role's field shows: what was typed when it isn't a color,
    /// otherwise the color the theme has, filled from its base.
    pub(crate) fn color_text(&self, theme: &Custom, role: usize) -> String {
        self.inputs
            .get(&(theme.id.clone(), role))
            .cloned()
            .unwrap_or_else(|| theme::hex(theme.palette().role(role)))
    }
    pub(crate) fn color_invalid(&self, id: &str, role: usize) -> bool {
        self.inputs.contains_key(&(id.to_owned(), role))
    }
    /// One per setting that differs from the saved one, the way
    /// `library::set_appearance` writes them, plus one per new or deleted
    /// theme, rename, and changed color.
    pub(crate) fn changes(&self) -> usize {
        let (before, after) = (&self.loaded, &self.draft);
        let settings = [
            before.follow_system != after.follow_system,
            before.dark != after.dark,
            before.light != after.light,
            before.theme != after.theme,
            before.improve_readability != after.improve_readability,
            before.motion != after.motion,
            before.interface_size != after.interface_size,
            before.font != after.font,
            before.language != after.language,
        ]
        .into_iter()
        .filter(|changed| *changed)
        .count();
        let mut themes = 0;
        for theme in &self.themes {
            match self.loaded_theme(&theme.id) {
                None => themes += 1,
                Some(saved) => {
                    themes += usize::from(saved.name != theme.name);
                    themes +=
                        usize::from(saved.kind != theme.kind || saved.based_on != theme.based_on);
                    themes += saved
                        .colors
                        .roles()
                        .iter()
                        .zip(theme.colors.roles())
                        .filter(|(saved, draft)| saved.1 != draft.1)
                        .count();
                }
            }
        }
        themes += self
            .loaded_themes
            .iter()
            .filter(|saved| !self.themes.iter().any(|theme| theme.id == saved.id))
            .count();
        settings + themes
    }
    fn loaded_theme(&self, id: &str) -> Option<&Custom> {
        self.loaded_themes.iter().find(|theme| theme.id == id)
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.changes() > 0
    }
    pub(crate) fn revert(&mut self) {
        self.draft = self.loaded.clone();
        self.themes = self.loaded_themes.clone();
        self.clear_inputs();
        self.font_picker = None;
    }
    fn clear_inputs(&mut self) {
        self.inputs.clear();
        self.renaming = None;
        self.deleting = None;
    }
    /// Edits stay against the new base; without any, the draft follows the
    /// files, so a hand edit shows.
    pub(crate) fn rebase(&mut self, appearance: Appearance, themes: Vec<Custom>) {
        if self.is_dirty() {
            self.merge_settings(&appearance);
            self.merge_themes(&themes);
        } else {
            self.draft = appearance.clone();
            self.themes = themes.clone();
            self.clear_inputs();
        }
        self.loaded = appearance;
        self.loaded_themes = themes;
    }
    /// Each `[appearance]` field the draft didn't change takes the new
    /// base's value, so an outside change to it isn't counted or overwritten.
    /// Runs before the theme merge, whose repointed slots then count as the
    /// draft's.
    fn merge_settings(&mut self, new: &Appearance) {
        fn pick<T: PartialEq + Clone>(old: &T, draft: &mut T, new: &T) {
            if draft == old {
                draft.clone_from(new);
            }
        }
        let (old, draft) = (&self.loaded, &mut self.draft);
        pick(
            &old.follow_system,
            &mut draft.follow_system,
            &new.follow_system,
        );
        pick(&old.dark, &mut draft.dark, &new.dark);
        pick(&old.light, &mut draft.light, &new.light);
        pick(&old.theme, &mut draft.theme, &new.theme);
        pick(
            &old.improve_readability,
            &mut draft.improve_readability,
            &new.improve_readability,
        );
        pick(&old.motion, &mut draft.motion, &new.motion);
        pick(
            &old.interface_size,
            &mut draft.interface_size,
            &new.interface_size,
        );
        pick(&old.font, &mut draft.font, &new.font);
        pick(&old.language, &mut draft.language, &new.language);
    }
    /// A three-way merge of each theme against the old base, the new one,
    /// and the draft, so a change on disk shows unless the draft changed the
    /// same thing, and no edit that didn't land is lost.
    fn merge_themes(&mut self, new_base: &[Custom]) {
        let old_base = std::mem::take(&mut self.loaded_themes);
        let find = |list: &[Custom], id: &str| list.iter().find(|theme| theme.id == id).cloned();
        let mut merged = Vec::new();
        let mut moved = Vec::new();
        for draft in std::mem::take(&mut self.themes) {
            if is_new(&draft.id) {
                merged.push(draft);
                continue;
            }
            // Not in the old base means a save just created it, from the
            // draft's values, so those are what the file started from.
            let old = find(&old_base, &draft.id).unwrap_or_else(|| draft.clone());
            let edited = !same_theme(&old, &draft);
            match find(new_base, &draft.id) {
                Some(new) => {
                    let theme = merge_theme(&old, &draft, &new);
                    if new.read_only && edited {
                        moved.push(theme);
                        merged.push(new);
                    } else {
                        merged.push(theme);
                    }
                }
                None if edited => moved.push(draft),
                // Gone with nothing pending; its slots fall back.
                None => {}
            }
        }
        for theme in new_base {
            // A theme the draft deleted stays out, so the delete stays
            // pending; one new on disk joins as it is.
            let deleted = old_base.iter().any(|old| old.id == theme.id);
            if !deleted && !merged.iter().any(|kept| kept.id == theme.id) {
                merged.push(theme.clone());
            }
        }
        self.themes = merged;
        // Edits to a theme that went away or became read-only become a new
        // theme, so Save creates it rather than losing them.
        for draft in moved {
            let id = self.new_id();
            let name = if self.name_taken(&draft.name, None) {
                self.free_name(copy_name(&draft.name))
            } else {
                draft.name.clone()
            };
            self.remap(&draft.id, &id);
            self.themes.push(Custom {
                id,
                name,
                read_only: false,
                ..draft
            });
        }
        // Typed text and open fields only belong to themes still editable.
        let editable: Vec<String> = self
            .themes
            .iter()
            .filter(|theme| !theme.read_only)
            .map(|theme| theme.id.clone())
            .collect();
        self.inputs.retain(|(id, _), _| editable.contains(id));
        if self
            .renaming
            .as_ref()
            .is_some_and(|rename| !editable.contains(&rename.id))
        {
            self.renaming = None;
        }
        if self
            .deleting
            .as_ref()
            .is_some_and(|id| !editable.contains(id))
        {
            self.deleting = None;
        }
    }
    /// Points the slots and the Colors section's state at `to` instead of
    /// `from`.
    fn remap(&mut self, from: &str, to: &str) {
        for slot in [Slot::Dark, Slot::Light, Slot::Theme] {
            let id = slot.id_mut(&mut self.draft);
            if id == from {
                *id = to.to_owned();
            }
        }
        self.inputs = std::mem::take(&mut self.inputs)
            .into_iter()
            .map(|((id, role), text)| {
                let id = if id == from { to.to_owned() } else { id };
                ((id, role), text)
            })
            .collect();
        if let Some(rename) = &mut self.renaming
            && rename.id == from
        {
            rename.id = to.to_owned();
        }
        if self.deleting.as_deref() == Some(from) {
            self.deleting = Some(to.to_owned());
        }
    }
    /// Gives each copy a save created its real id, wherever the draft uses
    /// the temporary one.
    pub(crate) fn map_created(&mut self, created: &[(String, String)]) {
        for (temporary, real) in created {
            for theme in &mut self.themes {
                if theme.id == *temporary {
                    theme.id.clone_from(real);
                }
            }
            self.remap(temporary, real);
        }
    }
    /// What Save writes, when there is anything to write.
    pub(crate) fn edits(&self) -> Option<ToSave> {
        if !self.is_dirty() {
            return None;
        }
        let mut save = ToSave {
            creates: Vec::new(),
            updates: Vec::new(),
            renames: Vec::new(),
            appearance: (self.draft != self.loaded).then(|| self.draft.clone()),
            deletes: Vec::new(),
        };
        for theme in &self.themes {
            match self.loaded_theme(&theme.id) {
                None if is_new(&theme.id) => save.creates.push(theme.clone()),
                // Its file went away under the draft, which a reload drops.
                None => {}
                Some(saved) => {
                    if saved.colors != theme.colors
                        || saved.kind != theme.kind
                        || saved.based_on != theme.based_on
                    {
                        save.updates.push(theme.clone());
                    }
                    if saved.name != theme.name {
                        save.renames
                            .push((theme.file_id().to_owned(), theme.name.clone()));
                    }
                }
            }
        }
        for saved in &self.loaded_themes {
            if !self.themes.iter().any(|theme| theme.id == saved.id) {
                save.deletes.push(saved.file_id().to_owned());
            }
        }
        Some(save)
    }
}

/// Whether the draft left every field the user edits as `old` has it.
fn same_theme(old: &Custom, draft: &Custom) -> bool {
    old.name == draft.name
        && old.kind == draft.kind
        && old.based_on == draft.based_on
        && old.colors == draft.colors
}

/// Each field from the draft when it changed it, otherwise from the new
/// base. Whether it's read-only is always the file's.
fn merge_theme(old: &Custom, draft: &Custom, new: &Custom) -> Custom {
    fn pick<T: PartialEq + Clone>(old: &T, draft: &T, new: &T) -> T {
        if draft == old {
            new.clone()
        } else {
            draft.clone()
        }
    }
    let mut colors = new.colors.clone();
    let (mut old_colors, mut draft_colors) = (old.colors.clone(), draft.colors.clone());
    for role in 0..ROLES.len() {
        let old = theme::color_mut(&mut old_colors, role).clone();
        let draft = theme::color_mut(&mut draft_colors, role).clone();
        if draft != old {
            *theme::color_mut(&mut colors, role) = draft;
        }
    }
    Custom {
        id: new.id.clone(),
        name: pick(&old.name, &draft.name, &new.name),
        kind: pick(&old.kind, &draft.kind, &new.kind),
        based_on: pick(&old.based_on, &draft.based_on, &new.based_on),
        colors,
        read_only: new.read_only,
    }
}

/// A theme the lists offer: the built-in presets, then the custom themes.
#[derive(Debug, Clone)]
pub(crate) struct Choice {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) kind: PresetKind,
    pub(crate) description: String,
    pub(crate) palette: Palette,
}

/// A built-in theme's description, in the language in effect. Its name is
/// a name, and stays as it is.
fn preset_description(preset: &Preset) -> String {
    match preset.id {
        "midnight" => tr!("settings-theme-midnight"),
        "daylight" => tr!("settings-theme-daylight"),
        "cellar" => tr!("settings-theme-cellar"),
        "cellar-light" => tr!("settings-theme-cellar-light"),
        "high-contrast" => tr!("settings-theme-high-contrast"),
        "dracula" => tr!("settings-theme-dracula"),
        "catppuccin-macchiato" => tr!("settings-theme-catppuccin-macchiato"),
        "catppuccin-latte" => tr!("settings-theme-catppuccin-latte"),
        _ => preset.description.to_owned(),
    }
}

pub(crate) fn choices(customs: &[Custom]) -> Vec<Choice> {
    let presets = PRESETS.iter().map(|preset| Choice {
        id: preset.id.to_owned(),
        name: preset.name.to_owned(),
        kind: preset.kind,
        description: preset_description(preset),
        palette: preset.palette,
    });
    // In `themes::list`'s order, which a rename or a copy changes before
    // the files are read again.
    let mut customs: Vec<&Custom> = customs.iter().collect();
    customs.sort_by_cached_key(|custom| (custom.name.to_lowercase(), custom.id.clone()));
    let customs = customs.into_iter().map(|custom| Choice {
        id: custom.id.clone(),
        name: custom.name.clone(),
        kind: custom.kind,
        description: tr!(
            "settings-theme-custom-description",
            base = custom.base().name
        ),
        palette: custom.palette(),
    });
    presets.chain(customs).collect()
}

/// Pending with the maintainer: swatches show the colors the app would
/// paint, so with Improve readability on they show the adjusted palette.
pub(crate) fn swatch_palette(palette: Palette, kind: PresetKind, improve: bool) -> Palette {
    if improve {
        theme::improve(palette, kind)
    } else {
        palette
    }
}

pub(super) fn send(edit: Edit) -> Message {
    Message::Settings(Event::Appearance(edit))
}

pub(super) fn tab(
    form: &Form,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
    mode: Mode,
) -> Element<'static, Message> {
    let draft = &form.draft;
    let choices = choices(&form.themes);
    let content = column![check_row(
        FOLLOW_ID,
        tr!("settings-follow-system"),
        None,
        draft.follow_system,
        Edit::FollowSystem(!draft.follow_system),
        locked,
        palette,
    )]
    .spacing(24)
    .width(Fill);
    let slots: &[Slot] = if draft.follow_system {
        &[Slot::Dark, Slot::Light]
    } else {
        &[Slot::Theme]
    };
    // One child however many lists there are, so the dropdowns below keep
    // their place, and their focus, when a reload changes that.
    let mut lists = column![].spacing(24).width(Fill);
    for slot in slots {
        lists = lists.push(
            column![
                section_heading(slot.heading(), palette),
                theme_list(*slot, &choices, form, locked, palette),
            ]
            .spacing(8),
        );
    }
    content
        .push(lists)
        .push(super::theme_colors::section(form, mode, locked, palette))
        .push(check_row(
            READABILITY_ID,
            tr!("settings-readability"),
            Some(tr!("settings-readability-note")),
            draft.improve_readability,
            Edit::ImproveReadability(!draft.improve_readability),
            locked,
            palette,
        ))
        .push(super::view::section(
            tr!("settings-section-accessibility"),
            column![
                super::view::setting_row(
                    tr!("settings-interface-size"),
                    size_choice(draft.interface_size, menu, locked, palette),
                    None,
                    palette,
                ),
                super::view::setting_row(
                    tr!("settings-font"),
                    font_choice(form, locked, palette),
                    None,
                    palette,
                ),
                language_row(form, menu, locked, palette),
                super::view::setting_row(
                    tr!("settings-motion"),
                    motion_choice(draft.motion, menu, locked, palette),
                    None,
                    palette,
                ),
            ]
            .spacing(12)
            .into(),
            palette,
        ))
        .into()
}

/// The dropdown's sizes, in percent.
pub(crate) const SIZE_STEPS: [u16; 6] = [100, 110, 125, 150, 175, 200];

/// An interface size as the dropdown shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SizeChoice(pub(crate) u16);

impl std::fmt::Display for SizeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}%", self.0)
    }
}

/// The steps, with a hand-edited size between them in its place, so the
/// dropdown can show what's in use.
pub(crate) fn size_choices(current: u16) -> Vec<SizeChoice> {
    let mut sizes = SIZE_STEPS.to_vec();
    if !sizes.contains(&current) {
        sizes.push(current);
        sizes.sort_unstable();
    }
    sizes.into_iter().map(SizeChoice).collect()
}

pub(super) fn size_choice(
    size: u16,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    if locked {
        return super::view::locked_choice(&SizeChoice(size).to_string(), palette);
    }
    choice(
        menu,
        SIZE_ID,
        size_choices(size),
        Some(&SizeChoice(size)),
        |choice| Event::Appearance(Edit::InterfaceSize(choice.0)),
        palette,
    )
}

/// What the Font dropdown shows for a family: the built-in one by its label.
fn font_label(family: &'static str) -> String {
    if family == crate::fonts::BUILT_IN {
        built_in_label()
    } else {
        family.to_owned()
    }
}

/// A searchable dropdown, since a pick list draws every row in one font
/// and each family here shows in itself.
pub(super) fn font_choice(
    form: &Form,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let in_use = form.font_in_use;
    let label = font_label(in_use);
    if locked {
        return super::view::locked_choice(&label, palette);
    }
    let open = form.font_picker.is_some();
    let font = Font::with_name(if form.font_in_use_draws_name {
        in_use
    } else {
        crate::fonts::BUILT_IN
    });
    let control = button(
        row![
            // A long name ends in an ellipsis wherever the control ends up,
            // since it folds narrower than usual in a small window.
            container(crate::fit_text::fit_text(label.as_str(), font, 14.0)).width(Fill),
            // Room for the arrow laid over the button.
            Space::new().width(FONT_ARROW_ROOM),
        ]
        .spacing(FONT_GAP)
        .align_y(Center),
    )
    .padding(PICK_LIST_PADDING)
    .width(super::view::CONTROL_WIDTH)
    .on_press(send(Edit::FontOpen))
    .style(move |_, status| dropdown_style(palette, open, status));
    let control = stack![control, dropdown_arrow(palette, open)];
    let popup = form
        .font_picker
        .as_ref()
        .map(|picker| font_popup(picker, in_use, palette));
    let control = crate::focus_button::opener(control.into(), FONT_ID, send(Edit::FontOpen));
    let control = dropdown(control, popup, send(Edit::FontClose))
        .on_escape(send(Edit::FontEscape))
        .on_keys(
            send(Edit::FontMove(true)),
            send(Edit::FontMove(false)),
            send(Edit::FontSubmit),
        );
    // A stack sizes itself to its content, so the width is stated here for
    // the row to see that it can't shrink.
    let control = container(control).width(super::view::CONTROL_WIDTH);
    // Like the runner picker, the full name is on hover only when the label
    // is cut at the control's usual width. Folded narrower it can be cut
    // without one, which is rare enough to leave. While the popup is open
    // the list shows the name, so there is none.
    let hidden = open || crate::tile_title::fit(&label, FONT_LABEL_ROOM, 14.0, font) == label;
    crate::zoom_control::with_tooltip_at(
        control.into(),
        if hidden { String::new() } else { label },
        palette,
        iced::widget::tooltip::Position::Top,
    )
}

/// The gap between the label and the arrow's room in the Font button.
const FONT_GAP: f32 = 8.0;
/// Room for the arrow, which lies over the button's right end.
const FONT_ARROW_ROOM: f32 = 14.0;
/// What the label has in the button at its usual width: the button less its
/// padding on both sides, the gap, and the arrow's room.
pub(crate) const FONT_LABEL_ROOM: f32 =
    super::view::CONTROL_WIDTH - 2.0 * PICK_LIST_PADDING[1] as f32 - FONT_GAP - FONT_ARROW_ROOM;

const FONT_POPUP_HEIGHT: f32 = 320.0;

pub(crate) fn font_popup(
    picker: &FontPicker,
    in_use: &'static str,
    palette: Palette,
) -> Element<'static, Message> {
    let search = text_input(&tr!("settings-font-search"), &picker.query)
        .id(iced::widget::Id::new(FONT_SEARCH_ID))
        .on_input(|query| send(Edit::FontQuery(query)))
        .padding([6, 10])
        .size(14)
        .style(move |_, status| input_style(palette, status));
    let rows = picker.rows();
    let list: Element<'static, Message> =
        if rows.is_empty() {
            container(
                text(tr!("settings-font-none"))
                    .size(14)
                    .color(palette.muted),
            )
            .padding([6, 10])
            .into()
        } else {
            scrollable(
                Column::with_children(rows.into_iter().enumerate().map(
                    |(index, (label, family))| {
                        let chosen = family.unwrap_or(crate::fonts::BUILT_IN) == in_use;
                        let font = Font::with_name(match family {
                            Some(family) if !picker.fallback.contains(family) => family,
                            _ => crate::fonts::BUILT_IN,
                        });
                        let highlighted = index == picker.highlight;
                        font_row(label, family, font, chosen, highlighted, palette)
                    },
                ))
                .spacing(2)
                .padding(iced::Padding {
                    right: crate::ui::SCROLLBAR_WIDTH + 4.0,
                    ..iced::Padding::ZERO
                }),
            )
            .id(iced::widget::Id::new(FONT_LIST_ID))
            .wineo_style(palette)
            .into()
        };
    container(column![search, list].spacing(6))
        .padding(6)
        .max_height(FONT_POPUP_HEIGHT)
        .style(move |_| dropdown_popup_style(palette))
        .into()
}

/// `highlighted` is the keyboard's row, drawn with the focus outline.
fn font_row(
    label: String,
    family: Option<&'static str>,
    font: Font,
    chosen: bool,
    highlighted: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let id = font_row_id(&label);
    let row = button(
        text(label)
            .font(font)
            .size(14)
            .wrapping(text::Wrapping::None),
    )
    .width(Fill)
    .padding([6, 10])
    .on_press(send(Edit::Font(family.map(str::to_owned))))
    .style(move |_, status| {
        if chosen {
            button::Style {
                background: Some(palette.primary.into()),
                text_color: accent_ink(palette.primary),
                border: border::rounded(crate::ui::CONTROL_RADIUS),
                ..button::Style::default()
            }
        } else {
            list_row_style(palette, status)
        }
    });
    crate::dropdown::tagged(row, id, highlighted)
}

/// A Language choice: following the system, or a tag as the setting
/// names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LanguageChoice {
    System,
    Tag(String),
}

impl LanguageChoice {
    /// What the draft's setting shows as. A shipped language is named by its
    /// own tag, so a setting in other letter case still shows as chosen.
    pub(crate) fn of(setting: Option<&str>) -> Self {
        match setting {
            None => Self::System,
            Some(tag) => Self::Tag(
                wineo_l10n::find(tag)
                    .map_or_else(|| tag.to_owned(), |language| language.tag.to_owned()),
            ),
        }
    }

    fn setting(self) -> Option<String> {
        match self {
            Self::System => None,
            Self::Tag(tag) => Some(tag),
        }
    }
}

impl std::fmt::Display for LanguageChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::System => f.write_str(&tr!("appearance-language-system")),
            Self::Tag(tag) => match wineo_l10n::find(tag) {
                // Each named in itself, so a person can find their own.
                Some(language) if language.listed => f.write_str(language.name),
                // Chosen only by tag, so it shows as one.
                Some(language) => f.write_str(language.tag),
                None => match wineo_l10n::matching(tag) {
                    // Shows which language it gets, since that isn't its own.
                    Some(language) => f.write_str(&tr!(
                        "appearance-language-matched",
                        tag = tag.as_str(),
                        language = language.name
                    )),
                    None if wineo_core::gog::language::validate(tag).is_ok() => {
                        f.write_str(&tr!("appearance-language-unshipped", tag = tag.as_str()))
                    }
                    None => f.write_str(&tr!("appearance-language-malformed", tag = tag.as_str())),
                },
            },
        }
    }
}

/// Following the system, then every listed language, then the draft's
/// setting when it isn't one of them.
pub(crate) fn language_choices(current: &LanguageChoice) -> Vec<LanguageChoice> {
    let mut choices: Vec<LanguageChoice> = std::iter::once(LanguageChoice::System)
        .chain(wineo_l10n::listed().map(|language| LanguageChoice::Tag(language.tag.to_owned())))
        .collect();
    if !choices.contains(current) {
        choices.push(current.clone());
    }
    choices
}

/// Where a mistake in a translation is reported, as the README has it.
pub(super) const ISSUES: &str = "https://github.com/MeandrousShark/wineo/issues/new/choose";

/// The Language row, with a note under it while nobody fluent has checked the
/// language showing.
pub(crate) fn language_row(
    form: &Form,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let note = form.language_unchecked.then(|| {
        column![
            text(tr!("appearance-language-unchecked"))
                .size(13)
                .color(palette.muted)
                .wrapping(text::Wrapping::WordOrGlyph),
            super::press::secondary(
                LANGUAGE_REPORT_ID,
                tr!("appearance-language-report"),
                true,
                Message::Settings(Event::OpenLink(ISSUES)),
                palette,
            ),
        ]
        .spacing(8)
        .into()
    });
    super::view::with_slot(language_choice(form, menu, locked, palette), note, 8.0)
}

fn language_choice(
    form: &Form,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let current = LanguageChoice::of(form.draft.language.as_deref());
    let label = tr!("appearance-language");
    if locked || form.language_overridden {
        let note = form.language_overridden.then(|| {
            text(tr!(
                "appearance-language-overridden",
                variable = crate::language::VARIABLE
            ))
            .size(13)
            .color(palette.muted)
            .into()
        });
        return super::view::setting_row(
            label,
            super::view::locked_choice(&current.to_string(), palette),
            note,
            palette,
        );
    }
    let control = choice(
        menu,
        LANGUAGE_ID,
        language_choices(&current),
        Some(&current),
        |choice| Event::Appearance(Edit::Language(choice.setting())),
        palette,
    );
    super::view::setting_row(label, control, None, palette)
}

pub(super) fn motion_choice(
    motion: Motion,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    if locked {
        return super::view::locked_choice(&MotionChoice(motion).to_string(), palette);
    }
    choice(
        menu,
        MOTION_ID,
        MotionChoice::ALL,
        Some(&MotionChoice(motion)),
        |choice| Event::Appearance(Edit::Motion(choice.0)),
        palette,
    )
}

/// A check row in a grouped surface of its own, so it takes focus and Enter
/// or Space like the choice rows.
fn check_row(
    id: &'static str,
    label: String,
    line: Option<String>,
    on: bool,
    edit: Edit,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    let mut content = column![
        row![check_box(on, palette), list_row_text(label)]
            .spacing(8)
            .align_y(Center)
    ]
    .spacing(2);
    if let Some(line) = line {
        // Lined up with the label, past the box and its gap.
        content = content.push(container(text(line).size(12).color(palette.muted)).padding(
            iced::Padding {
                left: 24.0,
                ..iced::Padding::ZERO
            },
        ));
    }
    list_group(
        id,
        [ListRow::new(id, list_row(content, palette), send(edit)).enabled(!locked)],
        palette,
    )
}

fn theme_list(
    slot: Slot,
    choices: &[Choice],
    form: &Form,
    locked: bool,
    palette: Palette,
) -> Element<'static, Message> {
    // The row that shows as chosen is the theme the app falls back to for an
    // unknown id, so the list never disagrees with what's painted.
    let chosen = form.shown(slot).id().to_owned();
    let improve = form.draft.improve_readability;
    let rows: Vec<_> = choices
        .iter()
        .filter(|choice| slot.kind().is_none_or(|kind| choice.kind == kind))
        .map(|choice| {
            theme_row(
                slot,
                choice,
                choice.id == chosen,
                slot == Slot::Theme,
                improve,
                locked,
                palette,
            )
        })
        .collect();
    list_group(slot.list(), rows, palette)
}

fn theme_row(
    slot: Slot,
    choice: &Choice,
    chosen: bool,
    show_kind: bool,
    improve: bool,
    locked: bool,
    palette: Palette,
) -> ListRow<'static, Message> {
    let colors = RowColors::new(chosen, !locked, palette);
    let mut head = row![list_row_text(choice.name.clone()).color(colors.name)]
        .spacing(8)
        .align_y(Center);
    if show_kind {
        let kind = match choice.kind {
            PresetKind::Dark => tr!("settings-kind-dark"),
            PresetKind::Light => tr!("settings-kind-light"),
        };
        head = head.push(text(kind).size(12).color(colors.detail));
    }
    let words = column![
        head,
        text(choice.description.clone())
            .size(12)
            .color(colors.detail)
    ]
    .spacing(2)
    .width(Fill);
    // A check as well as the color, so the choice doesn't rest on color alone.
    let mark: Element<'static, Message> = if chosen {
        icon(CHECK, colors.name, 16.0).into()
    } else {
        Space::new().width(16).height(16).into()
    };
    let content = row![
        swatch(swatch_palette(choice.palette, choice.kind, improve)),
        words,
        mark
    ]
    .spacing(12)
    .align_y(Center);
    ListRow::new(
        slot.row_id(&choice.id),
        list_row(content, palette),
        send(Edit::Theme(slot, choice.id.clone())),
    )
    .enabled(!locked)
}

/// A theme row's text colors. The labels are colored here, so they'd skip
/// `list_row_style`'s disabled text; a locked row takes it the same way, and
/// its supporting text fades below that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RowColors {
    /// The name and the chosen row's check.
    pub(crate) name: iced::Color,
    /// The description and the Dark or Light label.
    pub(crate) detail: iced::Color,
}

impl RowColors {
    pub(crate) fn new(chosen: bool, enabled: bool, palette: Palette) -> Self {
        if !enabled {
            return Self {
                name: palette.muted,
                detail: palette.muted.scale_alpha(0.6),
            };
        }
        Self {
            name: if chosen {
                palette.primary
            } else {
                palette.foreground
            },
            detail: palette.muted,
        }
    }
}

/// A small sample of a theme: its ground, a panel in its surface color with
/// an accent chip, and text in its foreground.
fn swatch(colors: Palette) -> Element<'static, Message> {
    let chip = container(Space::new())
        .width(10)
        .height(10)
        .style(move |_| {
            container::Style::default()
                .background(colors.primary)
                .border(border::rounded(3))
        });
    let panel = container(chip).padding(4).style(move |_| {
        container::Style::default()
            .background(colors.surface)
            .border(border::rounded(4).width(1).color(colors.border))
    });
    container(
        row![panel, text("Aa").size(12).color(colors.foreground)]
            .spacing(6)
            .align_y(Center),
    )
    .padding([4, 6])
    .style(move |_| {
        container::Style::default()
            .background(colors.background)
            .border(border::rounded(6).width(1).color(colors.border))
    })
    .into()
}

/// A copied theme's name. It's saved in the theme file, so it stays English
/// whatever language the app shows.
fn copy_name(name: &str) -> String {
    format!("{name} copy")
}
