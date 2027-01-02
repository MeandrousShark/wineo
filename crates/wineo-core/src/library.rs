//! Lenient state kept beside the environments: how the library shows each
//! one, and the id that tells an environment from a later one of the same
//! name.
//!
//! Every write sets one field under the file lock, so a window never writes
//! back state it merely read. `Ok(false)` means the file wasn't touched.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

use crate::error::{Error, IoContext, Result};
use crate::operation::Locks;
use crate::paths::Paths;
use crate::text::{Message, Text, ToArg, text};

mod anticheat;
mod app_id;
mod cache;
mod check;
mod columns;
mod id;
mod input;
mod notes;
mod preset;
mod progress;
mod record;
mod repair;
mod sort;

pub(crate) use anticheat::set_anticheat_accepted_for;
pub use app_id::{AppId, NoAppId, set_app_id_for, set_app_id_of};
pub use cache::Cache;
pub(crate) use check::{FindingKind, inspect, remove_strays};
pub use columns::{LIST_COLUMN_MAX, LIST_COLUMN_MIN, ListColumn, set_list_column};
pub use id::Id;
pub use input::{Bindings, Conflict, Input, PadAction, PadButton, PadType, set_input};
pub use notes::{
    NOTES_MAX_CHARS, NotesSaved, clean as clean_notes, clear_stray_notes, replace_notes_for,
    set_notes_for, write_edit_file as write_notes_edit_file,
};
pub use preset::{
    PRESET_NAME_MAX_CHARS, Preset, create_preset, normalize_preset_name, preset_name_problem,
    preset_name_taken, remove_preset, rename_preset, set_preset,
};
pub use progress::{Progress, names_with_progress, set_progress_for};
pub use record::{
    Claim, RecordChanges, Recorded, SteamRecord, apply_changes, claim_game, dismiss_game,
    dismiss_games, finish_import, mark_baselined, record_games, release_claim, set_auto_import,
};
pub use repair::{RepairReport, ViewRecovery, repair};
pub use sort::{SortFields, compare};

const SCHEMA_VERSION: i64 = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SortKey {
    #[default]
    Name,
    LastPlayed,
    Playtime,
    Added,
    Source,
    Tags,
}

impl SortKey {
    pub const ALL: [Self; 6] = [
        Self::Name,
        Self::LastPlayed,
        Self::Playtime,
        Self::Added,
        Self::Source,
        Self::Tags,
    ];

    /// Whether the key starts descending when picked: the text keys run A
    /// to Z, and the rest lead with the most recent, most played, or newest.
    pub fn starts_descending(self) -> bool {
        !matches!(self, Self::Name | Self::Source | Self::Tags)
    }

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::LastPlayed => "last-played",
            Self::Playtime => "playtime",
            Self::Added => "added",
            Self::Source => "source",
            Self::Tags => "tags",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "name" => Some(Self::Name),
            "last-played" => Some(Self::LastPlayed),
            "playtime" => Some(Self::Playtime),
            "added" => Some(Self::Added),
            "source" => Some(Self::Source),
            "tags" => Some(Self::Tags),
            _ => None,
        }
    }
}

/// What the desktop app's random picker draws from, saved as `random`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RandomPool {
    /// Shown games that can launch now, unless none can.
    #[default]
    Launchable,
    /// Every shown game.
    Any,
}

impl RandomPool {
    pub const ALL: [Self; 2] = [Self::Launchable, Self::Any];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Launchable => "launchable",
            Self::Any => "any",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "launchable" => Some(Self::Launchable),
            "any" => Some(Self::Any),
            _ => None,
        }
    }
}

/// How the desktop app lays out the library, saved as `layout`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ViewLayout {
    /// Posters in rows.
    #[default]
    Grid,
    /// One row per game, with columns.
    List,
    /// One strip of covers, the selected game big in the middle.
    Coverflow,
}

impl ViewLayout {
    pub const ALL: [Self; 3] = [Self::Grid, Self::List, Self::Coverflow];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::List => "list",
            Self::Coverflow => "coverflow",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "grid" => Some(Self::Grid),
            "list" => Some(Self::List),
            "coverflow" => Some(Self::Coverflow),
            _ => None,
        }
    }
}

/// What the desktop app groups the library into sections by, saved as
/// `group`. Recently played and Hidden sit around any grouping but `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GroupBy {
    /// One flat library, with no sections.
    #[default]
    None,
    /// Nothing but the pinned sections and an All with the whole library
    /// in the shown order.
    Recent,
    /// A section per tag, so a game with several shows in each.
    Tag,
    /// A section per store, else platform.
    Source,
    /// Running, not installed, and everything else.
    State,
    /// A section per progress value in `Progress::ALL`'s order, then the
    /// games with none.
    Progress,
}

impl GroupBy {
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Recent,
        Self::Tag,
        Self::Source,
        Self::State,
        Self::Progress,
    ];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Recent => "recent",
            Self::Tag => "tag",
            Self::Source => "source",
            Self::State => "state",
            Self::Progress => "progress",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "recent" => Some(Self::Recent),
            "tag" => Some(Self::Tag),
            "source" => Some(Self::Source),
            "state" => Some(Self::State),
            "progress" => Some(Self::Progress),
            _ => None,
        }
    }
}

/// The grid's zoom in whole percent: any integer in range is valid, so the
/// slider can rest anywhere.
pub const ZOOM_MIN: u16 = 60;
pub const ZOOM_MAX: u16 = 200;
pub const ZOOM_DEFAULT: u16 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub sort: SortKey,
    pub descending: bool,
    pub favorites_first: bool,
    pub zoom: u16,
    pub poster_only: bool,
    pub random: RandomPool,
    pub layout: ViewLayout,
    pub group: GroupBy,
    /// Whether entering coverflow also fills the screen.
    pub coverflow_fullscreen: bool,
    /// Whether Settings shows the advanced sections. Absent means off.
    pub advanced_settings: bool,
    /// The list view's column widths the user changed, in logical pixels. A
    /// column that isn't here has its default width.
    pub list_columns: BTreeMap<ListColumn, u16>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            sort: SortKey::default(),
            descending: false,
            favorites_first: false,
            zoom: ZOOM_DEFAULT,
            poster_only: false,
            random: RandomPool::default(),
            layout: ViewLayout::default(),
            group: GroupBy::default(),
            coverflow_fullscreen: false,
            advanced_settings: false,
            list_columns: BTreeMap::new(),
        }
    }
}

/// How the desktop app is themed. Core only stores the ids; the app owns the
/// palettes, and an id it can't use falls back there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appearance {
    pub follow_system: bool,
    /// Used while following the system and it's dark.
    pub dark: String,
    /// Used while following the system and it's light.
    pub light: String,
    /// Used when `follow_system` is off.
    pub theme: String,
    pub improve_readability: bool,
    pub motion: Motion,
    /// How much bigger than normal the desktop app draws, in percent from
    /// `INTERFACE_SIZE_MIN` to `INTERFACE_SIZE_MAX`.
    pub interface_size: u16,
    /// The font family the desktop app's text uses. None is the app's
    /// built-in font.
    pub font: Option<String>,
    /// The tag of the language the front ends speak, as written. None
    /// follows the system. Each front end matches it against the catalogs it
    /// ships, so a tag this wineo doesn't know stays and falls through.
    pub language: Option<String>,
}

pub const INTERFACE_SIZE_MIN: u16 = 100;
pub const INTERFACE_SIZE_MAX: u16 = 200;

/// Whether the desktop app animates movement. `System` follows the
/// desktop's own animation setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    System,
    Full,
    Reduced,
}

impl Motion {
    pub const ALL: [Self; 3] = [Self::System, Self::Full, Self::Reduced];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Full => "full",
            Self::Reduced => "reduced",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "full" => Some(Self::Full),
            "reduced" => Some(Self::Reduced),
            _ => None,
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            follow_system: true,
            dark: "midnight".to_owned(),
            light: "daylight".to_owned(),
            theme: "midnight".to_owned(),
            improve_readability: false,
            motion: Motion::default(),
            interface_size: INTERFACE_SIZE_MIN,
            font: None,
            language: None,
        }
    }
}

/// How the desktop app lives on the desktop: its tray icon, what closing
/// the window does, and what a start and the last stop do to the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Desktop {
    pub tray: bool,
    pub close: CloseWindow,
    pub on_start: OnStart,
    pub on_stop: OnStop,
}

impl Default for Desktop {
    fn default() -> Self {
        Self {
            tray: true,
            close: CloseWindow::default(),
            on_start: OnStart::default(),
            on_stop: OnStop::default(),
        }
    }
}

/// What the desktop app's close button does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CloseWindow {
    #[default]
    Quit,
    /// Closes the window and keeps the app in the tray.
    Tray,
}

impl CloseWindow {
    pub const ALL: [Self; 2] = [Self::Quit, Self::Tray];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quit => "quit",
            Self::Tray => "tray",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "quit" => Some(Self::Quit),
            "tray" => Some(Self::Tray),
            _ => None,
        }
    }
}

/// What the desktop app's window does when something it runs starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OnStart {
    #[default]
    Keep,
    /// Closes the window to the tray until what started has stopped.
    Hide,
}

impl OnStart {
    pub const ALL: [Self; 2] = [Self::Keep, Self::Hide];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Hide => "hide",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "keep" => Some(Self::Keep),
            "hide" => Some(Self::Hide),
            _ => None,
        }
    }
}

/// What the desktop app's window does once everything it started has stopped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OnStop {
    /// Brings back a window a start hid, and leaves one the user closed.
    #[default]
    Restore,
    /// Opens the window, even if the user had closed it.
    Show,
}

impl OnStop {
    pub const ALL: [Self; 2] = [Self::Restore, Self::Show];

    /// The value `library.toml` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Restore => "restore",
            Self::Show => "show",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "restore" => Some(Self::Restore),
            "show" => Some(Self::Show),
            _ => None,
        }
    }
}

/// Looking up game details online, saved as `[details]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Details {
    /// The answer to whether wineo may. None until there is one, and for a
    /// damaged one, so nothing is looked up without a clear yes.
    pub lookup: Option<bool>,
    /// Whether the first lookup's progress strip was hidden or has finished.
    pub strip_done: bool,
}

/// How `wineo list` orders games unless it's told, saved as `[list]`. The
/// desktop app's own order is in `View`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListDefaults {
    pub sort: SortKey,
    pub favorites_first: bool,
}

/// A saved zoom, or None for a value that isn't an integer in range.
fn read_zoom(item: &Item) -> Option<u16> {
    item.as_integer()
        .and_then(|value| u16::try_from(value).ok())
        .filter(|value| (ZOOM_MIN..=ZOOM_MAX).contains(value))
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub favorite: bool,
    pub hidden: bool,
    pub added: Option<Timestamp>,
    #[serde(
        deserialize_with = "id::lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<Id>,
    #[serde(
        deserialize_with = "progress::lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub progress: Option<Progress>,
    /// Shared, so the app's cache and its cards hold one copy.
    #[serde(
        deserialize_with = "notes::lenient",
        serialize_with = "notes::serialize",
        skip_serializing_if = "Option::is_none"
    )]
    pub notes: Option<Arc<str>>,
    #[serde(
        deserialize_with = "app_id::lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub app_id: Option<AppId>,
    /// The entries of the anti-cheat list the game was started under anyway.
    #[serde(
        deserialize_with = "anticheat::lenient",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub anticheat_accepted: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub reason: Text,
    pub line: Option<usize>,
    pub newer_version: bool,
}

impl Problem {
    /// What `validate` and Checkup say about the file.
    pub fn message(&self) -> Text {
        if self.newer_version {
            self.reason.clone()
        } else {
            unreadable_message(self.line, trimmed(&self.reason))
        }
    }
}

/// `reason` with no space around it, which only a parser's own words have.
fn trimmed(reason: &Text) -> Text {
    let english = reason.to_string();
    match english.trim() {
        trimmed if trimmed == english => reason.clone(),
        trimmed => Text::plain(trimmed),
    }
}

/// `library.toml can't be read (line N: reason)`.
pub(crate) fn unreadable_message(line: Option<usize>, reason: impl ToArg) -> Text {
    match line {
        Some(line) => text!("core-library-unreadable-line", line, reason),
        None => text!("core-library-unreadable", reason),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    pub view: View,
    pub appearance: Appearance,
    pub desktop: Desktop,
    pub details: Details,
    pub list: ListDefaults,
    pub input: Input,
    pub environments: BTreeMap<String, Entry>,
    /// Saved views by name, A to Z ignoring case.
    pub presets: Vec<(String, Preset)>,
    /// The keys under `[presets]` that aren't presets, whose names are
    /// taken all the same.
    pub other_presets: Vec<String>,
    pub steam: SteamRecord,
    pub problem: Option<Problem>,
}

impl Library {
    /// The preset saved under exactly `name`.
    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.presets
            .iter()
            .find(|(saved, _)| saved == name)
            .map(|(_, preset)| preset)
    }
}

/// Why the file can't be used. `newer` says a newer wineo wrote it: its
/// `schema_version` is above this one's, even when the rest doesn't parse,
/// so there's nothing to repair, only wineo to update.
enum ReadFailure {
    Io(io::Error),
    NotUtf8 {
        newer: bool,
    },
    Parse {
        error: toml_edit::TomlError,
        line: Option<usize>,
        newer: bool,
    },
    Schema {
        found: String,
        newer: bool,
    },
}

/// The standard library's words for it, from when it read the file as text.
const NOT_UTF8: &str = "stream did not contain valid UTF-8";

impl ReadFailure {
    fn newer(&self) -> bool {
        match self {
            Self::Io(_) => false,
            Self::NotUtf8 { newer } | Self::Parse { newer, .. } | Self::Schema { newer, .. } => {
                *newer
            }
        }
    }

    /// The one classification every reader shares, so the banner, a
    /// refused write, and `validate` always agree on whether to repair.
    fn problem(&self) -> Problem {
        let (reason, line) = match self {
            _ if self.newer() => {
                return Problem {
                    reason: text!("core-error-library-newer"),
                    line: None,
                    newer_version: true,
                };
            }
            Self::Io(error) => (Text::plain(error.to_string()), None),
            Self::NotUtf8 { .. } => (Text::plain(NOT_UTF8), None),
            Self::Parse { error, line, .. } => (Text::plain(error.message().trim()), *line),
            Self::Schema { found, .. } => (
                text!("core-library-schema-version", version = found.trim()),
                None,
            ),
        };
        Problem {
            reason,
            line,
            newer_version: false,
        }
    }
}

/// Reads display state, falling back to defaults when the file can't be used.
pub fn load(paths: &Paths) -> Library {
    library_from(read_document(&paths.library_file()))
}

fn library_from(read: std::result::Result<Option<DocumentMut>, ReadFailure>) -> Library {
    match read {
        Ok(Some(document)) => read_library(&document),
        Ok(None) => Library::default(),
        Err(failure) => Library {
            problem: Some(failure.problem()),
            ..Library::default()
        },
    }
}

pub fn set_favorite(paths: &Paths, name: &str, favorite: bool) -> Result<bool> {
    edit(paths, |document| {
        set_environment_bool(document, name, "favorite", favorite)
    })
}

pub fn set_hidden(paths: &Paths, name: &str, hidden: bool) -> Result<bool> {
    edit(paths, |document| {
        set_environment_bool(document, name, "hidden", hidden)
    })
}

/// What a write for one particular environment did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guarded {
    /// The field was set, and whether that changed the file.
    Set(bool),
    /// The environment is gone, or it was removed and made again since its
    /// entry was read, so nothing was written.
    Gone,
}

/// `set_favorite` for the environment whose entry had `added`, which only
/// creating an environment stamps, so it tells a recreated one apart. Both
/// checks happen under the lock, so a write that lands after `rm` cleaned
/// up can't bring the entry back.
pub fn set_favorite_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    favorite: bool,
) -> Result<Guarded> {
    set_bool_for(paths, name, added, "favorite", favorite)
}

/// `set_favorite_for` for `hidden`.
pub fn set_hidden_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    hidden: bool,
) -> Result<Guarded> {
    set_bool_for(paths, name, added, "hidden", hidden)
}

fn set_bool_for(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    field: &str,
    value: bool,
) -> Result<Guarded> {
    let mut gone = false;
    let changed = edit(paths, |document| {
        if !guard_matches(paths, document, name, added) {
            gone = true;
            return false;
        }
        set_environment_bool(document, name, field, value)
    })?;
    Ok(if gone {
        Guarded::Gone
    } else {
        Guarded::Set(changed)
    })
}

/// Whether `name`'s entry still has `added` and its config is still there,
/// the check every guarded write makes under the lock.
fn guard_matches(
    paths: &Paths,
    document: &DocumentMut,
    name: &str,
    added: Option<Timestamp>,
) -> bool {
    entry_in(document, name).added == added && paths.environment_config(name).exists()
}

/// `guard_matches` by the entry's id.
fn entry_matches_id(paths: &Paths, document: &DocumentMut, name: &str, id: Option<Id>) -> bool {
    entry_in(document, name).id == id && paths.environment_config(name).exists()
}

fn entry_in(document: &DocumentMut, name: &str) -> Entry {
    document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .map(read_entry)
        .unwrap_or_default()
}

pub fn set_sort(paths: &Paths, sort: SortKey) -> Result<bool> {
    edit(paths, |document| {
        set_view_choice(document, "sort", sort, sort.as_str(), SortKey::parse)
    })
}

/// `set_sort` and `set_descending` in one write, for picking a key that
/// starts in its own direction.
pub fn set_order(paths: &Paths, sort: SortKey, descending: bool) -> Result<bool> {
    edit(paths, |document| {
        let sorted = set_view_choice(document, "sort", sort, sort.as_str(), SortKey::parse);
        let directed = set_view_bool(document, "descending", descending);
        sorted || directed
    })
}

pub fn set_descending(paths: &Paths, descending: bool) -> Result<bool> {
    edit(paths, |document| {
        set_view_bool(document, "descending", descending)
    })
}

pub fn set_favorites_first(paths: &Paths, favorites_first: bool) -> Result<bool> {
    edit(paths, |document| {
        set_view_bool(document, "favorites_first", favorites_first)
    })
}

/// Out-of-range zooms clamp, so a caller never saves a value the reader
/// would ignore.
pub fn set_zoom(paths: &Paths, zoom: u16) -> Result<bool> {
    let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    edit(paths, |document| set_view_zoom(document, zoom))
}

pub fn set_poster_only(paths: &Paths, poster_only: bool) -> Result<bool> {
    edit(paths, |document| {
        set_view_bool(document, "poster_only", poster_only)
    })
}

pub fn set_random(paths: &Paths, random: RandomPool) -> Result<bool> {
    edit(paths, |document| {
        set_view_choice(
            document,
            "random",
            random,
            random.as_str(),
            RandomPool::parse,
        )
    })
}

pub fn set_layout(paths: &Paths, layout: ViewLayout) -> Result<bool> {
    edit(paths, |document| {
        set_view_choice(
            document,
            "layout",
            layout,
            layout.as_str(),
            ViewLayout::parse,
        )
    })
}

pub fn set_coverflow_fullscreen(paths: &Paths, on: bool) -> Result<bool> {
    edit(paths, |document| {
        set_view_bool(document, "coverflow_fullscreen", on)
    })
}

pub fn set_advanced_settings(paths: &Paths, on: bool) -> Result<bool> {
    edit(paths, |document| {
        set_view_bool(document, "advanced_settings", on)
    })
}

pub fn set_group(paths: &Paths, group: GroupBy) -> Result<bool> {
    edit(paths, |document| {
        set_view_choice(document, "group", group, group.as_str(), GroupBy::parse)
    })
}

/// Writes only the fields that differ from what the file reads as, so an
/// unchanged `Appearance` never rewrites it.
pub fn set_appearance(paths: &Paths, appearance: &Appearance) -> Result<bool> {
    edit(paths, |document| {
        let default = Appearance::default();
        let mut changed = false;
        changed |= set_appearance_bool(
            document,
            "follow_system",
            appearance.follow_system,
            default.follow_system,
        );
        changed |= set_appearance_text(document, "dark", &appearance.dark, &default.dark);
        changed |= set_appearance_text(document, "light", &appearance.light, &default.light);
        changed |= set_appearance_text(document, "theme", &appearance.theme, &default.theme);
        changed |= set_appearance_bool(
            document,
            "improve_readability",
            appearance.improve_readability,
            default.improve_readability,
        );
        changed |= set_appearance_motion(document, appearance.motion);
        changed |= set_interface_size(document, appearance.interface_size);
        changed |= set_appearance_name(document, "font", appearance.font.as_deref());
        changed |= set_appearance_name(document, "language", appearance.language.as_deref());
        changed
    })
}

/// Sets `[appearance] language` alone; None or a blank tag removes it, to
/// follow the system, since a blank one would read as unset and be written
/// again on every call. Checking the tag is the caller's business, since the
/// catalogs live in the front ends.
pub fn set_language(paths: &Paths, language: Option<&str>) -> Result<bool> {
    let language = language.filter(|tag| !tag.trim().is_empty());
    edit(paths, |document| {
        set_appearance_name(document, "language", language)
    })
}

/// Writes only the fields that differ from what the file reads as, like
/// `set_appearance`.
pub fn set_desktop(paths: &Paths, desktop: &Desktop) -> Result<bool> {
    edit(paths, |document| {
        let mut changed = false;
        if read_desktop(document).tray != desktop.tray {
            store_value(
                desktop_table_mut(document),
                "tray",
                Value::from(desktop.tray),
            );
            changed = true;
        }
        if read_desktop(document).close != desktop.close {
            store_value(
                desktop_table_mut(document),
                "close",
                Value::from(desktop.close.as_str()),
            );
            changed = true;
        }
        if read_desktop(document).on_start != desktop.on_start {
            store_value(
                desktop_table_mut(document),
                "on_start",
                Value::from(desktop.on_start.as_str()),
            );
            changed = true;
        }
        if read_desktop(document).on_stop != desktop.on_stop {
            store_value(
                desktop_table_mut(document),
                "on_stop",
                Value::from(desktop.on_stop.as_str()),
            );
            changed = true;
        }
        changed
    })
}

/// Saves the answer to whether wineo may look game details up.
pub fn set_details_lookup(paths: &Paths, lookup: bool) -> Result<bool> {
    edit(paths, |document| {
        if read_details(document).lookup == Some(lookup) {
            return false;
        }
        store_value(details_table_mut(document), "lookup", Value::from(lookup));
        true
    })
}

/// `set_details_lookup` for the switch in Settings. The first lookup's strip
/// is for a yes given in the Library, so one given here counts it as done.
pub fn set_details_lookup_quietly(paths: &Paths, lookup: bool) -> Result<bool> {
    edit(paths, |document| {
        let details = read_details(document);
        let hides = lookup && !details.strip_done;
        if details.lookup == Some(lookup) && !hides {
            return false;
        }
        let table = details_table_mut(document);
        store_value(table, "lookup", Value::from(lookup));
        if hides {
            store_value(table, "strip_done", Value::from(true));
        }
        true
    })
}

pub fn set_details_strip_done(paths: &Paths, done: bool) -> Result<bool> {
    edit(paths, |document| {
        if read_details(document).strip_done == done {
            return false;
        }
        store_value(details_table_mut(document), "strip_done", Value::from(done));
        true
    })
}

/// Sets `[list] sort`, the default too, so unsetting it finds something. None
/// removes it, whatever it holds.
pub fn set_list_sort(paths: &Paths, sort: Option<SortKey>) -> Result<bool> {
    edit(paths, |document| {
        let same = |item: &Item| item.as_str() == sort.map(SortKey::as_str);
        set_list_field(
            document,
            "sort",
            sort.map(|sort| sort.as_str().into()),
            same,
        )
    })
}

/// `set_list_sort` for `[list] favorites_first`.
pub fn set_list_favorites_first(paths: &Paths, on: Option<bool>) -> Result<bool> {
    edit(paths, |document| {
        let same = |item: &Item| item.as_bool() == on;
        set_list_field(document, "favorites_first", on.map(Value::from), same)
    })
}

fn set_list_field(
    document: &mut DocumentMut,
    field: &str,
    value: Option<Value>,
    same: impl Fn(&Item) -> bool,
) -> bool {
    let Some(value) = value else {
        let Some(list) = document.get_mut("list") else {
            return false;
        };
        return match list.as_table_like_mut() {
            Some(table) => table.remove(field).is_some(),
            // Not a table, so it's damage that holds no setting.
            None => document.remove("list").is_some(),
        };
    };
    let current = document
        .get("list")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field));
    if current.is_some_and(same) {
        return false;
    }
    store_value(table_mut(document.as_table_mut(), "list"), field, value);
    true
}

/// Stamps a new environment's entry with the time and a new id, which it
/// returns. Notes in an entry it replaces are saved to a file, but only
/// `fresh_noting` says where, so this one is for tests: a caller that
/// creates environments has to show that warning.
pub fn fresh(paths: &Paths, name: &str) -> Result<Id> {
    fresh_noting(paths, name).map(|(id, _)| id)
}

/// `fresh`, with the warning to show when the entry it replaced held notes
/// (a stray entry, whose environment is gone): where they were saved.
pub(crate) fn fresh_noting(paths: &Paths, name: &str) -> Result<(Id, Option<Message>)> {
    let id = Id::mint().context(|| text!("core-library-id", name))?;
    let entry = Entry {
        added: Some(Timestamp::now()),
        id: Some(id),
        ..Entry::default()
    };
    let (_, warning) = put_saving_notes(paths, name, Some(&entry))?;
    Ok((id, warning))
}

/// The id `name`'s entry holds, read from the file itself.
pub(crate) fn read_id(paths: &Paths, name: &str) -> Result<Option<Id>> {
    let path = paths.library_file();
    match read_document(&path) {
        Ok(Some(document)) => Ok(entry_id(&document, name)),
        Ok(None) => Ok(None),
        Err(failure) => Err(unreadable_error(&path, failure)),
    }
}

/// `read_id` through `cache`. Err means the library can't be read.
pub(crate) fn cached_id(
    paths: &Paths,
    name: &str,
    cache: &mut Cache,
) -> std::result::Result<Option<Id>, ()> {
    let library = cache.read(paths);
    if library.problem.is_some() {
        return Err(());
    }
    Ok(library.environments.get(name).and_then(|entry| entry.id))
}

/// The id `name`'s entry holds, or a new one written there, adding only
/// `id` and making the entry if there is none. `still_valid` runs under the
/// library lock, after the file is read and before the entry is looked at,
/// so the caller can check again that the environment is the one it meant;
/// when it says no, nothing is written and the result is None.
pub(crate) fn adopt_or_mint_id(
    paths: &Paths,
    name: &str,
    still_valid: impl FnOnce() -> bool,
) -> Result<Option<Id>> {
    let minted = Id::mint().context(|| text!("core-library-id", name))?;
    #[cfg(any(test, feature = "test-support"))]
    crate::art::test_hook("library.mint");
    let mut result = None;
    edit(paths, |document| {
        #[cfg(any(test, feature = "test-support"))]
        crate::art::test_hook("library.mint.locked");
        if !still_valid() {
            return false;
        }
        if let Some(id) = entry_id(document, name) {
            result = Some(id);
            return false;
        }
        store_value(
            environment_table_mut(document, name),
            "id",
            Value::from(minted.to_string()),
        );
        result = Some(minted);
        true
    })?;
    Ok(result)
}

fn entry_id(document: &DocumentMut, name: &str) -> Option<Id> {
    document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .and_then(|item| read_entry(item).id)
}

pub fn remove(paths: &Paths, name: &str) -> Result<bool> {
    put(paths, name, None)
}

pub fn put(paths: &Paths, name: &str, entry: Option<&Entry>) -> Result<bool> {
    edit(paths, |document| replace_entry(document, name, entry))
}

fn replace_entry(document: &mut DocumentMut, name: &str, entry: Option<&Entry>) -> bool {
    match entry {
        Some(entry) => {
            if document
                .get("environments")
                .and_then(Item::as_table_like)
                .and_then(|table| table.get(name))
                .is_some_and(|item| entry_matches(item, entry))
            {
                return false;
            }
            environments_table_mut(document).insert(name, entry_item(entry));
            true
        }
        None => document
            .get_mut("environments")
            .and_then(Item::as_table_like_mut)
            .is_some_and(|table| table.remove(name).is_some()),
    }
}

/// `put` for an entry of a new environment, whose name may be one a stray
/// entry still holds. Notes the replaced entry has and the new one doesn't
/// are saved to a file before the swap, under the same lock, so notes
/// written a moment earlier can't slip through. Also answers with the
/// warning naming that file, or carrying the notes when it couldn't be
/// written, and nothing when no notes were lost. A swap that fails leaves
/// the old entry, so the file is taken back.
pub(crate) fn put_saving_notes(
    paths: &Paths,
    name: &str,
    entry: Option<&Entry>,
) -> Result<(bool, Option<Message>)> {
    let kept = entry
        .and_then(|entry| entry.notes.as_deref())
        .and_then(notes::read_form);
    let mut replaced = None;
    let result = edit(paths, |document| {
        let old = document
            .get("environments")
            .and_then(Item::as_table_like)
            .and_then(|table| table.get(name))
            .and_then(|item| read_entry(item).notes);
        if let Some(old) = old
            && Some(&old) != kept.as_ref()
        {
            let saved = crate::library_lifecycle::save_replaced_notes(paths, name, &old);
            replaced = Some((old, saved));
        }
        replace_entry(document, name, entry)
    });
    match (result, replaced) {
        (Ok(changed), None) => Ok((changed, None)),
        (Ok(changed), Some((notes, saved))) => Ok((
            changed,
            Some(crate::library_lifecycle::replaced_notes_warning(
                name, &notes, &saved,
            )),
        )),
        (Err(error), replaced) => {
            if let Some((_, Ok(path))) = replaced {
                let _ = fs::remove_file(path);
            }
            Err(error)
        }
    }
}

/// Reads, changes, and replaces the file under one lock. `change` returns
/// whether it altered the document.
fn edit(paths: &Paths, change: impl FnOnce(&mut DocumentMut) -> bool) -> Result<bool> {
    let path = paths.library_file();
    let guard = Locks::new(paths).config(&path)?;
    let (mut document, missing) = match read_document(&path) {
        Ok(Some(document)) => (document, false),
        Ok(None) => (DocumentMut::new(), true),
        Err(ReadFailure::Io(error)) => {
            return Err(error).context(|| text!("core-files-read", path));
        }
        Err(ReadFailure::NotUtf8 { newer: false }) => {
            return Err(io::Error::new(io::ErrorKind::InvalidData, NOT_UTF8))
                .context(|| text!("core-files-read", path));
        }
        Err(failure) => return Err(unreadable_error(&path, failure)),
    };
    let add_schema_version = missing || document.get("schema_version").is_none();
    if !change(&mut document) {
        return Ok(false);
    }
    if add_schema_version {
        document["schema_version"] = Item::Value(Value::from(SCHEMA_VERSION));
    }
    crate::files::write_config(&path, guard.config_target(), document.to_string())?;
    Ok(true)
}

fn read_document(path: &Path) -> std::result::Result<Option<DocumentMut>, ReadFailure> {
    match fs::read(path) {
        Ok(bytes) => document_from_bytes(bytes).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ReadFailure::Io(error)),
    }
}

/// `read_document` for bytes already read.
fn document_from_bytes(bytes: Vec<u8>) -> std::result::Result<DocumentMut, ReadFailure> {
    let text = String::from_utf8(bytes).map_err(|error| ReadFailure::NotUtf8 {
        newer: repair::declares_newer_version(error.as_bytes()),
    })?;
    parse_document(&text)
}

fn parse_document(text: &str) -> std::result::Result<DocumentMut, ReadFailure> {
    let document = text.parse::<DocumentMut>().map_err(|error| {
        let line = error.span().map(|span| {
            1 + text.as_bytes()[..span.start]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count()
        });
        // A file that doesn't parse may still say a newer wineo wrote it,
        // and repairing it would throw that wineo's data away.
        let newer = repair::declares_newer_version(text.as_bytes());
        ReadFailure::Parse { error, line, newer }
    })?;
    if let Some(version) = document.get("schema_version")
        && version.as_integer() != Some(SCHEMA_VERSION)
    {
        return Err(ReadFailure::Schema {
            found: version.to_string(),
            newer: check::is_newer(&document),
        });
    }
    Ok(document)
}

fn unreadable_error(path: &Path, failure: ReadFailure) -> Error {
    let newer_version = failure.newer();
    let source = match failure {
        ReadFailure::Io(error) => {
            return Error::Io {
                context: text!("core-files-read", path),
                source: error,
            };
        }
        ReadFailure::NotUtf8 { .. } => Error::Io {
            context: text!("core-files-read", path),
            source: io::Error::new(io::ErrorKind::InvalidData, NOT_UTF8),
        },
        ReadFailure::Parse { error: source, .. } => Error::ConfigParse {
            path: path.to_owned(),
            source: Box::new(source),
        },
        ReadFailure::Schema { found, .. } => Error::SchemaVersion {
            path: path.to_owned(),
            found,
        },
    };
    Error::LibraryUnreadable {
        newer_version,
        source: Box::new(source),
    }
}

fn read_library(document: &DocumentMut) -> Library {
    let view = document
        .get("view")
        .and_then(Item::as_table_like)
        .map(|table| View {
            sort: table
                .get("sort")
                .and_then(Item::as_str)
                .and_then(SortKey::parse)
                .unwrap_or_default(),
            descending: table
                .get("descending")
                .and_then(Item::as_bool)
                .unwrap_or_default(),
            favorites_first: table
                .get("favorites_first")
                .and_then(Item::as_bool)
                .unwrap_or_default(),
            zoom: table
                .get("zoom")
                .and_then(read_zoom)
                .unwrap_or(ZOOM_DEFAULT),
            poster_only: table
                .get("poster_only")
                .and_then(Item::as_bool)
                .unwrap_or_default(),
            random: table
                .get("random")
                .and_then(Item::as_str)
                .and_then(RandomPool::parse)
                .unwrap_or_default(),
            layout: table
                .get("layout")
                .and_then(Item::as_str)
                .and_then(ViewLayout::parse)
                .unwrap_or_default(),
            group: table
                .get("group")
                .and_then(Item::as_str)
                .and_then(GroupBy::parse)
                .unwrap_or_default(),
            coverflow_fullscreen: table
                .get("coverflow_fullscreen")
                .and_then(Item::as_bool)
                .unwrap_or_default(),
            advanced_settings: table
                .get("advanced_settings")
                .and_then(Item::as_bool)
                .unwrap_or_default(),
            list_columns: columns::read_list_columns(table.get("list_columns")),
        })
        .unwrap_or_default();
    let environments = document
        .get("environments")
        .and_then(Item::as_table_like)
        .map(|table| {
            table
                .iter()
                .map(|(name, item)| (name.to_owned(), read_entry(item)))
                .collect()
        })
        .unwrap_or_default();
    Library {
        view,
        appearance: read_appearance(document),
        desktop: read_desktop(document),
        details: read_details(document),
        list: read_list(document),
        input: input::read_input(document),
        environments,
        presets: preset::read_presets(document),
        other_presets: preset::read_other_presets(document),
        steam: record::read_record(document),
        problem: None,
    }
}

fn read_appearance(document: &DocumentMut) -> Appearance {
    let default = Appearance::default();
    let Some(table) = document.get("appearance").and_then(Item::as_table_like) else {
        return default;
    };
    let text = |field: &str, default: String| {
        table
            .get(field)
            .and_then(Item::as_str)
            .map_or(default, str::to_owned)
    };
    let flag =
        |field: &str, default: bool| table.get(field).and_then(Item::as_bool).unwrap_or(default);
    Appearance {
        follow_system: flag("follow_system", default.follow_system),
        dark: text("dark", default.dark),
        light: text("light", default.light),
        theme: text("theme", default.theme),
        improve_readability: flag("improve_readability", default.improve_readability),
        motion: read_motion(table.get("motion")),
        interface_size: read_interface_size(table.get("interface_size")),
        font: read_name(table.get("font")),
        language: read_name(table.get("language")),
    }
}

/// A mistyped or unknown value reads as the default, so a newer wineo's
/// value stays in the file until the user picks another.
fn read_desktop(document: &DocumentMut) -> Desktop {
    let default = Desktop::default();
    let Some(table) = document.get("desktop").and_then(Item::as_table_like) else {
        return default;
    };
    Desktop {
        tray: table
            .get("tray")
            .and_then(Item::as_bool)
            .unwrap_or(default.tray),
        close: table
            .get("close")
            .and_then(Item::as_str)
            .and_then(CloseWindow::parse)
            .unwrap_or(default.close),
        on_start: table
            .get("on_start")
            .and_then(Item::as_str)
            .and_then(OnStart::parse)
            .unwrap_or(default.on_start),
        on_stop: table
            .get("on_stop")
            .and_then(Item::as_str)
            .and_then(OnStop::parse)
            .unwrap_or(default.on_stop),
    }
}

fn read_details(document: &DocumentMut) -> Details {
    let flag = |field: &str| {
        document
            .get("details")
            .and_then(Item::as_table_like)
            .and_then(|table| table.get(field))
            .and_then(Item::as_bool)
    };
    Details {
        lookup: flag("lookup"),
        strip_done: flag("strip_done").unwrap_or_default(),
    }
}

/// An unknown or mistyped value reads as the default.
fn read_list(document: &DocumentMut) -> ListDefaults {
    let field = |field: &str| {
        document
            .get("list")
            .and_then(Item::as_table_like)
            .and_then(|table| table.get(field))
    };
    ListDefaults {
        sort: field("sort")
            .and_then(Item::as_str)
            .and_then(SortKey::parse)
            .unwrap_or_default(),
        favorites_first: field("favorites_first")
            .and_then(Item::as_bool)
            .unwrap_or_default(),
    }
}

/// Out of range clamps; anything but a whole number reads as the default.
fn read_interface_size(item: Option<&Item>) -> u16 {
    item.and_then(Item::as_integer)
        .map_or(INTERFACE_SIZE_MIN, |value| {
            value.clamp(INTERFACE_SIZE_MIN.into(), INTERFACE_SIZE_MAX.into()) as u16
        })
}

/// A font family or a language tag. Anything but text that isn't blank reads
/// as unset: the built-in font, or following the system.
fn read_name(item: Option<&Item>) -> Option<String> {
    item.and_then(Item::as_str)
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
}

/// An unknown or mistyped value reads as the default.
fn read_motion(item: Option<&Item>) -> Motion {
    item.and_then(Item::as_str)
        .and_then(Motion::parse)
        .unwrap_or_default()
}

fn read_entry(item: &Item) -> Entry {
    let Some(table) = item.as_table_like() else {
        return Entry::default();
    };
    Entry {
        favorite: table
            .get("favorite")
            .and_then(Item::as_bool)
            .unwrap_or_default(),
        hidden: table
            .get("hidden")
            .and_then(Item::as_bool)
            .unwrap_or_default(),
        added: table
            .get("added")
            .and_then(Item::as_datetime)
            .and_then(|value| value.to_string().parse().ok()),
        id: table.get("id").and_then(Item::as_str).and_then(Id::parse),
        progress: progress::read(table.get("progress")),
        notes: notes::read(table.get("notes")),
        app_id: app_id::read(table.get("app_id")),
        anticheat_accepted: anticheat::read(table.get(anticheat::KEY)),
    }
}

fn set_environment_bool(document: &mut DocumentMut, name: &str, field: &str, value: bool) -> bool {
    let current = document
        .get("environments")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(name))
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field));
    let matches = match current {
        None => !value,
        Some(item) => item.as_bool() == Some(value),
    };
    if matches {
        return false;
    }
    store_value(
        environment_table_mut(document, name),
        field,
        Value::from(value),
    );
    true
}

/// Sets a `[view]` field that holds one of an enum's names. A missing field
/// reads as the default, and one that already reads as `value` is left as
/// written, so a no-op edit never rewrites the file.
fn set_view_choice<T: Copy + PartialEq + Default>(
    document: &mut DocumentMut,
    field: &str,
    value: T,
    name: &str,
    parse: fn(&str) -> Option<T>,
) -> bool {
    let current = document
        .get("view")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field));
    if preset::choice_matches(current, value, parse) {
        return false;
    }
    store_value(view_table_mut(document), field, Value::from(name));
    true
}

fn set_view_bool(document: &mut DocumentMut, field: &str, value: bool) -> bool {
    let current = document
        .get("view")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field));
    let matches = match current {
        None => !value,
        Some(item) => item.as_bool() == Some(value),
    };
    if matches {
        return false;
    }
    store_value(view_table_mut(document), field, Value::from(value));
    true
}

fn set_view_zoom(document: &mut DocumentMut, zoom: u16) -> bool {
    let current = document
        .get("view")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get("zoom"));
    let matches = match current {
        None => zoom == ZOOM_DEFAULT,
        Some(item) => read_zoom(item) == Some(zoom),
    };
    if matches {
        return false;
    }
    store_value(
        view_table_mut(document),
        "zoom",
        Value::from(i64::from(zoom)),
    );
    true
}

fn set_appearance_bool(
    document: &mut DocumentMut,
    field: &str,
    value: bool,
    default: bool,
) -> bool {
    let current = document
        .get("appearance")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field));
    let matches = match current {
        None => value == default,
        Some(item) => item.as_bool() == Some(value),
    };
    if matches {
        return false;
    }
    store_value(appearance_table_mut(document), field, Value::from(value));
    true
}

fn set_appearance_text(
    document: &mut DocumentMut,
    field: &str,
    value: &str,
    default: &str,
) -> bool {
    let current = document
        .get("appearance")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field));
    let matches = match current {
        None => value == default,
        Some(item) => item.as_str() == Some(value),
    };
    if matches {
        return false;
    }
    store_value(appearance_table_mut(document), field, Value::from(value));
    true
}

/// Compares with what the file reads as, so a value this wineo doesn't know,
/// maybe a newer one's, stays until the user picks another.
fn set_appearance_motion(document: &mut DocumentMut, motion: Motion) -> bool {
    let current = document
        .get("appearance")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get("motion"));
    if read_motion(current) == motion {
        return false;
    }
    store_value(
        appearance_table_mut(document),
        "motion",
        Value::from(motion.as_str()),
    );
    true
}

fn appearance_item<'a>(document: &'a DocumentMut, field: &str) -> Option<&'a Item> {
    document
        .get("appearance")
        .and_then(Item::as_table_like)
        .and_then(|table| table.get(field))
}

/// Compares with what the file reads as, so a hand-edited size outside the
/// range stays until the user picks another.
fn set_interface_size(document: &mut DocumentMut, size: u16) -> bool {
    let size = size.clamp(INTERFACE_SIZE_MIN, INTERFACE_SIZE_MAX);
    if read_interface_size(appearance_item(document, "interface_size")) == size {
        return false;
    }
    store_value(
        appearance_table_mut(document),
        "interface_size",
        Value::from(i64::from(size)),
    );
    true
}

/// The built-in font and following the system are the key's absence, so
/// picking them removes a font's or language's name. A value that isn't a
/// name reads as unset and stays.
fn set_appearance_name(document: &mut DocumentMut, field: &str, name: Option<&str>) -> bool {
    if read_name(appearance_item(document, field)).as_deref() == name {
        return false;
    }
    let table = appearance_table_mut(document);
    match name {
        Some(name) => store_value(table, field, Value::from(name)),
        None => {
            table.remove(field);
        }
    }
    true
}

fn entry_matches(item: &Item, expected: &Entry) -> bool {
    let Some(table) = item.as_table_like() else {
        return false;
    };
    let favorite = table.get("favorite");
    let hidden = table.get("hidden");
    let added = table.get("added");
    let bool_matches = |field: Option<&Item>, expected: bool| match field {
        None => !expected,
        Some(value) => value.as_bool() == Some(expected),
    };
    let added_value = match added {
        None => None,
        Some(value) => match value.as_datetime() {
            Some(value) => value.to_string().parse::<Timestamp>().ok(),
            None => return false,
        },
    };
    // A malformed id never matches, so `put` replaces it.
    let id_matches = match table.get("id") {
        None => expected.id.is_none(),
        Some(value) => value
            .as_str()
            .and_then(Id::parse)
            .is_some_and(|id| expected.id == Some(id)),
    };
    bool_matches(favorite, expected.favorite)
        && bool_matches(hidden, expected.hidden)
        && added_value == expected.added
        && id_matches
        && progress::matches(table.get("progress"), expected.progress)
        && notes::matches(table.get("notes"), expected.notes.as_deref())
        && app_id::matches(table.get("app_id"), expected.app_id)
        && anticheat::matches(table.get(anticheat::KEY), &expected.anticheat_accepted)
}

fn entry_item(entry: &Entry) -> Item {
    let mut table = Table::new();
    if entry.favorite {
        table.insert("favorite", Item::Value(Value::from(true)));
    }
    if entry.hidden {
        table.insert("hidden", Item::Value(Value::from(true)));
    }
    if let Some(added) = entry.added {
        let datetime = added
            .to_string()
            .parse::<toml_edit::Datetime>()
            .expect("jiff timestamps are TOML offset datetimes");
        table.insert("added", Item::Value(Value::from(datetime)));
    }
    if let Some(id) = entry.id {
        table.insert("id", Item::Value(Value::from(id.to_string())));
    }
    if let Some(progress) = entry.progress {
        table.insert("progress", Item::Value(Value::from(progress.as_str())));
    }
    // The form `entry_matches` compares, so writing it again is a no-op.
    if let Some(notes) = entry.notes.as_deref().and_then(notes::read_form) {
        table.insert("notes", Item::Value(notes::value(&notes)));
    }
    if let Some(app_id) = entry.app_id {
        table.insert("app_id", Item::Value(app_id::value(app_id)));
    }
    if !entry.anticheat_accepted.is_empty() {
        let accepted = anticheat::value(&entry.anticheat_accepted);
        table.insert(anticheat::KEY, Item::Value(accepted));
    }
    Item::Table(table)
}

fn view_table_mut(document: &mut DocumentMut) -> &mut dyn TableLike {
    table_mut(document.as_table_mut(), "view")
}

fn appearance_table_mut(document: &mut DocumentMut) -> &mut dyn TableLike {
    table_mut(document.as_table_mut(), "appearance")
}

fn desktop_table_mut(document: &mut DocumentMut) -> &mut dyn TableLike {
    table_mut(document.as_table_mut(), "desktop")
}

fn details_table_mut(document: &mut DocumentMut) -> &mut dyn TableLike {
    table_mut(document.as_table_mut(), "details")
}

fn environments_table_mut(document: &mut DocumentMut) -> &mut dyn TableLike {
    table_mut(document.as_table_mut(), "environments")
}

fn environment_table_mut<'a>(document: &'a mut DocumentMut, name: &str) -> &'a mut dyn TableLike {
    let environments = table_mut(document.as_table_mut(), "environments");
    if environments
        .get(name)
        .is_none_or(|item| !item.is_table_like())
    {
        environments.insert(name, Item::Table(Table::new()));
    }
    environments
        .get_mut(name)
        .and_then(Item::as_table_like_mut)
        .expect("environment entry was just made a table")
}

pub(crate) fn table_mut<'a>(parent: &'a mut Table, name: &str) -> &'a mut dyn TableLike {
    // Implicit, so a parent that only holds sub-tables writes no header of its own.
    let implicit = || {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    };
    let item = parent.entry(name).or_insert_with(implicit);
    if !item.is_table_like() {
        *item = implicit();
    }
    item.as_table_like_mut()
        .expect("table item was just made a table")
}

pub(crate) fn store_value(table: &mut dyn TableLike, field: &str, mut value: Value) {
    // Replacing in place keeps the key, and with it a comment line above it.
    if let Some(old) = table.get_mut(field).and_then(Item::as_value_mut) {
        *value.decor_mut() = old.decor().clone();
        *old = value;
        return;
    }
    table.insert(field, Item::Value(value));
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
#[cfg(test)]
mod tracking_tests;
