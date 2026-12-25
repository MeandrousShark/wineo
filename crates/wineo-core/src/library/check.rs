//! What `validate` reports about `library.toml`, and its stray-entry fix.

use std::collections::BTreeSet;
#[cfg(test)]
use std::fs;

use toml_edit::{DocumentMut, Item, Key};

use super::columns::{LIST_COLUMN_MAX, LIST_COLUMN_MIN, ListColumn, read_width};
use super::input::{PadAction, PadButton, read_input};
use super::preset::{preset_name_rule, progress_filter, readable_name};
use super::record::{Recorded, valid_app_id};
use super::{
    CloseWindow, GroupBy, INTERFACE_SIZE_MAX, INTERFACE_SIZE_MIN, Motion, OnStart, OnStop,
    Progress, RandomPool, ReadFailure, SCHEMA_VERSION, SortKey, ViewLayout, ZOOM_MAX, ZOOM_MIN,
    edit, notes, read_document, read_zoom, sort_name,
};
use crate::paths::Paths;
use crate::source::{Platform, Store};
use crate::text::Text;
use crate::themes::{self, CUSTOM_PREFIX, ThemeKind, Themes};

/// The file as a whole can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unreadable {
    pub(crate) message: Text,
    /// A newer wineo wrote it, so repairing would throw its data away.
    pub(crate) newer: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FindingKind {
    FieldInvalid,
    KeyUnknown,
}

/// One field or key worth a warning. `environment` is None for the top
/// level and `[view]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) kind: FindingKind,
    pub(crate) environment: Option<String>,
    pub(crate) message: Text,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Inspection {
    pub(crate) unreadable: Option<Unreadable>,
    /// Every name under `environments`, whatever its value.
    pub(crate) entries: Vec<String>,
    /// The names in `entries` whose notes aren't empty, which the stray
    /// entry fix leaves alone.
    pub(crate) with_notes: BTreeSet<String>,
    pub(crate) findings: Vec<Finding>,
}

const BOOL: &str = "expected true or false";
const DATETIME: &str = "expected a date and time with an offset, like 2026-10-17T18:00:00Z";
const TABLE: &str = "expected a table";
const ID: &str = "expected 32 lowercase hex characters, which wineo writes itself";
const NOTES: &str = "expected text";
/// How much of a found `progress` or `notes` a finding prints, since notes
/// can be long.
const FOUND_MAX_CHARS: usize = 60;

pub(crate) fn inspect(paths: &Paths) -> Inspection {
    let path = paths.library_file();
    let document = match read_document(&path) {
        Ok(Some(document)) => document,
        Ok(None) => return Inspection::default(),
        Err(failure) => {
            return Inspection {
                unreadable: Some(unreadable(failure)),
                ..Inspection::default()
            };
        }
    };
    let mut inspection = Inspection::default();
    // Read lazily: most files never name a theme worth looking up.
    let mut themes = None;
    for (key, item) in document.iter() {
        match key {
            "schema_version" => {}
            "view" => inspect_view(item, &mut inspection),
            "presets" => inspect_presets(item, &mut inspection),
            "appearance" => inspect_appearance(paths, &mut themes, item, &mut inspection),
            "desktop" => inspect_desktop(item, &mut inspection),
            "input" => inspect_input(item, &mut inspection),
            "environments" => inspect_environments(item, &mut inspection),
            "steam" => inspect_steam(item, &mut inspection),
            other => inspection
                .findings
                .push(unknown(None, &display_path(&[other]))),
        }
    }
    inspection.findings.extend(conflict_findings(&document));
    inspection
}

/// Two actions on one button, which a hand edit or a newer wineo can cause.
/// The reader has already settled it, so this says how.
fn conflict_findings(document: &DocumentMut) -> impl Iterator<Item = Finding> {
    read_input(document)
        .conflicts()
        .into_iter()
        .map(|conflict| {
            let outcome = match conflict.button {
                Some(button) => format!(
                    "{} uses {} instead",
                    conflict.action.as_str(),
                    button.as_str()
                ),
                None => format!("{} has no button", conflict.action.as_str()),
            };
            Finding {
                kind: FindingKind::FieldInvalid,
                environment: None,
                message: Text::plain(format!(
                    "library.toml: input.buttons: {} can't use {}, which {} uses; {outcome}",
                    conflict.action.as_str(),
                    conflict.wanted.as_str(),
                    conflict.taken_by.as_str(),
                )),
            }
        })
}

fn unreadable(failure: ReadFailure) -> Unreadable {
    let problem = failure.problem();
    Unreadable {
        message: problem.message(),
        newer: problem.newer_version,
    }
}

/// Whether `schema_version` is an integer above the one this wineo writes.
pub(super) fn is_newer(document: &DocumentMut) -> bool {
    document
        .get("schema_version")
        .and_then(Item::as_integer)
        .is_some_and(|version| version > SCHEMA_VERSION)
}

fn inspect_view(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["view"]), TABLE, item));
        return;
    };
    for (key, value) in table.iter() {
        let path = display_path(&["view", key]);
        let expected = match key {
            "sort" => match value.as_str() {
                Some(name) if SortKey::from_str(name).is_some() => continue,
                _ => sort_expected(),
            },
            "descending"
            | "favorites_first"
            | "poster_only"
            | "coverflow_fullscreen"
            | "advanced_settings"
                if value.as_bool().is_some() =>
            {
                continue;
            }
            "descending"
            | "favorites_first"
            | "poster_only"
            | "coverflow_fullscreen"
            | "advanced_settings" => BOOL.to_owned(),
            "random" => match value.as_str() {
                Some(name) if RandomPool::parse(name).is_some() => continue,
                _ => random_expected(),
            },
            "layout" => match value.as_str() {
                Some(name) if ViewLayout::parse(name).is_some() => continue,
                _ => layout_expected(),
            },
            "group" => match value.as_str() {
                Some(name) if GroupBy::parse(name).is_some() => continue,
                _ => group_expected(),
            },
            "zoom" if read_zoom(value).is_some() => continue,
            "zoom" => format!("expected a whole number from {ZOOM_MIN} to {ZOOM_MAX}"),
            "list_columns" => {
                inspect_list_columns(value, inspection);
                continue;
            }
            _ => {
                inspection.findings.push(unknown(None, &path));
                continue;
            }
        };
        inspection
            .findings
            .push(invalid(None, &path, &expected, value));
    }
}

fn inspect_list_columns(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection.findings.push(invalid(
            None,
            &display_path(&["view", "list_columns"]),
            TABLE,
            item,
        ));
        return;
    };
    for (column, width) in table.iter() {
        let path = display_path(&["view", "list_columns", column]);
        if ListColumn::parse(column).is_none() {
            inspection.findings.push(unknown(None, &path));
        } else if read_width(width).is_none() {
            let expected =
                format!("expected a whole number from {LIST_COLUMN_MIN} to {LIST_COLUMN_MAX}");
            inspection
                .findings
                .push(invalid(None, &path, &expected, width));
        }
    }
}

/// Each preset is checked field by field like `[view]`. A filter id this
/// wineo doesn't know is a finding of its own, since the reader skips it.
fn inspect_presets(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["presets"]), TABLE, item));
        return;
    };
    for (name, preset) in table.iter() {
        let path = display_path(&["presets", name]);
        if !readable_name(name) {
            let expected = "expected a preset name that isn't empty";
            inspection
                .findings
                .push(invalid(None, &path, expected, preset));
            continue;
        }
        // The reader still shows such a name and the rest of the preset is
        // checked below, so this is a finding and not a reason to skip it.
        if let Some(rule) = preset_name_rule(name) {
            let expected = format!("expected a preset name that {rule}");
            inspection
                .findings
                .push(invalid(None, &path, &expected, preset));
        }
        let Some(fields) = preset.as_table_like() else {
            inspection
                .findings
                .push(invalid(None, &path, TABLE, preset));
            continue;
        };
        for (key, value) in fields.iter() {
            let path = display_path(&["presets", name, key]);
            let expected = match key {
                "sort" => match value.as_str() {
                    Some(name) if SortKey::from_str(name).is_some() => continue,
                    _ => sort_expected(),
                },
                "descending" | "favorites_first" | "show_hidden" if value.as_bool().is_some() => {
                    continue;
                }
                "descending" | "favorites_first" | "show_hidden" => BOOL.to_owned(),
                "group" => match value.as_str() {
                    Some(name) if GroupBy::parse(name).is_some() => continue,
                    _ => group_expected(),
                },
                "layout" => match value.as_str() {
                    Some(name) if ViewLayout::parse(name).is_some() => continue,
                    _ => layout_expected(),
                },
                "stores" | "not_stores" => {
                    let ids = Store::ALL.map(Store::id).join(", ");
                    inspect_list(
                        &path,
                        value,
                        &format!("a list of store ids: {ids}"),
                        |id| Store::from_id(id).is_some(),
                        inspection,
                    );
                    continue;
                }
                "platforms" | "not_platforms" => {
                    let ids = Platform::ALL.map(Platform::id).join(", ");
                    inspect_list(
                        &path,
                        value,
                        &format!("a list of platform ids: {ids}"),
                        |id| Platform::from_id(id).is_some(),
                        inspection,
                    );
                    continue;
                }
                "tags" | "not_tags" => {
                    inspect_list(&path, value, "a list of tag names", |_| true, inspection);
                    continue;
                }
                "progress" | "not_progress" => {
                    let keys = std::iter::once("none")
                        .chain(Progress::ALL.map(Progress::as_str))
                        .collect::<Vec<_>>()
                        .join(", ");
                    inspect_list(
                        &path,
                        value,
                        &format!("a list of progress keys: {keys}"),
                        |key| progress_filter(key).is_some(),
                        inspection,
                    );
                    continue;
                }
                _ => {
                    inspection.findings.push(unknown(None, &path));
                    continue;
                }
            };
            inspection
                .findings
                .push(invalid(None, &path, &expected, value));
        }
    }
}

/// A finding for the field if it isn't a list, else one for each entry that
/// isn't text `known` accepts, so the message names the entry at fault.
fn inspect_list(
    path: &str,
    item: &Item,
    expected: &str,
    known: impl Fn(&str) -> bool,
    inspection: &mut Inspection,
) {
    let expected = format!("expected {expected}");
    let Some(array) = item.as_array() else {
        inspection
            .findings
            .push(invalid(None, path, &expected, item));
        return;
    };
    for value in array
        .iter()
        .filter(|value| !value.as_str().is_some_and(&known))
    {
        inspection
            .findings
            .push(invalid(None, path, &expected, &Item::Value(value.clone())));
    }
}

/// `dark` and `light` must name a theme of that kind. `theme` takes either,
/// since it serves both modes. The ids' meaning is checked here, not in
/// repair, which keeps any string.
fn inspect_appearance(
    paths: &Paths,
    themes: &mut Option<Themes>,
    item: &Item,
    inspection: &mut Inspection,
) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["appearance"]), TABLE, item));
        return;
    };
    for (key, value) in table.iter() {
        let path = display_path(&["appearance", key]);
        let expected = match key {
            "follow_system" | "improve_readability" if value.as_bool().is_some() => continue,
            "follow_system" | "improve_readability" => BOOL.to_owned(),
            "motion" => match value.as_str() {
                Some(name) if Motion::parse(name).is_some() => continue,
                _ => expected_one_of(Motion::ALL.map(Motion::as_str)),
            },
            "interface_size" => match value.as_integer() {
                Some(size)
                    if (i64::from(INTERFACE_SIZE_MIN)..=i64::from(INTERFACE_SIZE_MAX))
                        .contains(&size) =>
                {
                    continue;
                }
                _ => format!(
                    "expected a whole number from {INTERFACE_SIZE_MIN} to {INTERFACE_SIZE_MAX}"
                ),
            },
            // Whether it's installed is the app's business, at launch.
            "font" => match value.as_str() {
                Some(name) if !name.trim().is_empty() => continue,
                _ => "expected a font family name".to_owned(),
            },
            // Whether a catalog matches is each front end's business.
            "language" => match value.as_str() {
                Some(tag) if crate::gog::language::validate(tag).is_ok() => continue,
                _ => "expected a locale tag like en-US".to_owned(),
            },
            "dark" | "light" | "theme" => {
                let wanted = match key {
                    "dark" => Some(ThemeKind::Dark),
                    "light" => Some(ThemeKind::Light),
                    _ => None,
                };
                let Some(id) = value.as_str() else {
                    inspection
                        .findings
                        .push(invalid(None, &path, "expected a theme id", value));
                    continue;
                };
                let themes = themes.get_or_insert_with(|| themes::list(paths));
                match theme_problem(themes, id, wanted) {
                    Some(expected) => expected,
                    None => continue,
                }
            }
            _ => {
                inspection.findings.push(unknown(None, &path));
                continue;
            }
        };
        inspection
            .findings
            .push(invalid(None, &path, &expected, value));
    }
}

fn inspect_desktop(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["desktop"]), TABLE, item));
        return;
    };
    for (key, value) in table.iter() {
        let path = display_path(&["desktop", key]);
        let expected = match key {
            "tray" if value.as_bool().is_some() => continue,
            "tray" => BOOL.to_owned(),
            "close" => match value.as_str() {
                Some(name) if CloseWindow::parse(name).is_some() => continue,
                _ => expected_one_of(CloseWindow::ALL.map(CloseWindow::as_str)),
            },
            "on_start" => match value.as_str() {
                Some(name) if OnStart::parse(name).is_some() => continue,
                _ => expected_one_of(OnStart::ALL.map(OnStart::as_str)),
            },
            "on_stop" => match value.as_str() {
                Some(name) if OnStop::parse(name).is_some() => continue,
                _ => expected_one_of(OnStop::ALL.map(OnStop::as_str)),
            },
            _ => {
                inspection.findings.push(unknown(None, &path));
                continue;
            }
        };
        inspection
            .findings
            .push(invalid(None, &path, &expected, value));
    }
}

fn inspect_input(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["input"]), TABLE, item));
        return;
    };
    for (key, value) in table.iter() {
        let path = display_path(&["input", key]);
        match key {
            "controller" if value.as_bool().is_some() => {}
            "controller" => inspection.findings.push(invalid(None, &path, BOOL, value)),
            "gamecube_adapter" if value.as_bool().is_some() => {}
            "gamecube_adapter" => inspection.findings.push(invalid(None, &path, BOOL, value)),
            "hint_bar" if value.as_bool().is_some() => {}
            "hint_bar" => inspection.findings.push(invalid(None, &path, BOOL, value)),
            "buttons" => inspect_buttons(value, inspection),
            _ => inspection.findings.push(unknown(None, &path)),
        }
    }
}

fn inspect_buttons(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection.findings.push(invalid(
            None,
            &display_path(&["input", "buttons"]),
            TABLE,
            item,
        ));
        return;
    };
    for (action, button) in table.iter() {
        let path = display_path(&["input", "buttons", action]);
        if PadAction::parse(action).is_none() {
            inspection.findings.push(unknown(None, &path));
        } else if button.as_str().and_then(PadButton::parse).is_none() {
            let expected = expected_one_of(PadButton::ALL.map(PadButton::as_str));
            inspection
                .findings
                .push(invalid(None, &path, &expected, button));
        }
    }
}

/// What's wrong with a theme id in a slot, as the "expected" half of a
/// finding. None when the app can use it.
fn theme_problem(themes: &Themes, id: &str, wanted: Option<ThemeKind>) -> Option<String> {
    let kind = match id.strip_prefix(CUSTOM_PREFIX) {
        Some(custom) => {
            if let Some(theme) = themes.themes.iter().find(|theme| theme.id == custom) {
                // A file with no usable kind reads as dark, as in the app.
                theme.kind.unwrap_or(ThemeKind::Dark)
            } else if themes.invalid.iter().any(|theme| theme.id == custom) {
                return Some(format!(
                    "expected a theme file that can be read ({custom}.toml in themes/ can't)"
                ));
            } else {
                return Some(format!(
                    "expected a theme file in themes/ ({custom}.toml is missing)"
                ));
            }
        }
        None => match themes::builtin_kind(id) {
            Some(kind) => kind,
            None => {
                return Some(format!(
                    "expected a built-in theme or {CUSTOM_PREFIX}<id> of a theme in themes/"
                ));
            }
        },
    };
    match wanted {
        Some(wanted) if wanted != kind => Some(format!("expected a {} theme", wanted.as_str())),
        _ => None,
    }
}

fn inspect_environments(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["environments"]), TABLE, item));
        return;
    };
    for (name, entry) in table.iter() {
        inspection.entries.push(name.to_owned());
        if has_notes(entry) {
            inspection.with_notes.insert(name.to_owned());
        }
        inspect_entry(name, entry, inspection);
    }
}

fn inspect_steam(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection
            .findings
            .push(invalid(None, &display_path(&["steam"]), TABLE, item));
        return;
    };
    for (key, value) in table.iter() {
        match key {
            "games" => inspect_steam_games(value, inspection),
            "baselined" => inspect_baselined(value, inspection),
            "auto_import" if value.as_bool().is_some() => {}
            "auto_import" => {
                inspection
                    .findings
                    .push(invalid(None, &display_path(&["steam", key]), BOOL, value))
            }
            _ => inspection
                .findings
                .push(unknown(None, &display_path(&["steam", key]))),
        }
    }
}

fn inspect_steam_games(item: &Item, inspection: &mut Inspection) {
    let Some(table) = item.as_table_like() else {
        inspection.findings.push(invalid(
            None,
            &display_path(&["steam", "games"]),
            TABLE,
            item,
        ));
        return;
    };
    for (id, reason) in table.iter() {
        let path = display_path(&["steam", "games", id]);
        if !valid_app_id(id) {
            let expected = "expected a Steam app id as the key";
            inspection
                .findings
                .push(invalid(None, &path, expected, reason));
        } else if reason.as_str().and_then(Recorded::from_str).is_none() {
            let expected = format!("expected one of {}", Recorded::NAMES);
            inspection
                .findings
                .push(invalid(None, &path, &expected, reason));
        }
    }
}

fn inspect_baselined(item: &Item, inspection: &mut Inspection) {
    let path = display_path(&["steam", "baselined"]);
    let expected = "expected a list of folder paths";
    let Some(array) = item.as_array() else {
        inspection
            .findings
            .push(invalid(None, &path, expected, item));
        return;
    };
    for value in array.iter().filter(|value| value.as_str().is_none()) {
        inspection
            .findings
            .push(invalid(None, &path, expected, &Item::Value(value.clone())));
    }
}

fn inspect_entry(name: &str, item: &Item, inspection: &mut Inspection) {
    let environment = Some(name.to_owned());
    let Some(table) = item.as_table_like() else {
        inspection.findings.push(invalid(
            environment,
            &display_path(&["environments", name]),
            TABLE,
            item,
        ));
        return;
    };
    for (key, value) in table.iter() {
        let path = display_path(&["environments", name, key]);
        let expected = match key {
            "favorite" | "hidden" if value.as_bool().is_some() => continue,
            "favorite" | "hidden" => BOOL,
            "added" if is_offset_datetime(value) => continue,
            "added" => DATETIME,
            "id" if is_id(value) => continue,
            "id" => ID,
            "progress" if value.as_str().and_then(Progress::parse).is_some() => continue,
            "progress" => {
                let expected = expected_one_of(Progress::ALL.map(Progress::as_str));
                inspection
                    .findings
                    .push(invalid_cut(environment.clone(), &path, &expected, value));
                continue;
            }
            "notes" if value.as_str().is_some() => continue,
            "notes" => {
                inspection
                    .findings
                    .push(invalid_cut(environment.clone(), &path, NOTES, value));
                continue;
            }
            _ => {
                inspection
                    .findings
                    .push(unknown(environment.clone(), &path));
                continue;
            }
        };
        inspection
            .findings
            .push(invalid(environment.clone(), &path, expected, value));
    }
}

fn has_notes(entry: &Item) -> bool {
    notes::read(entry.as_table_like().and_then(|table| table.get("notes"))).is_some()
}

pub(super) fn is_id(item: &Item) -> bool {
    item.as_str().and_then(super::Id::parse).is_some()
}

pub(super) fn is_offset_datetime(item: &Item) -> bool {
    item.as_datetime()
        .is_some_and(|value| value.date.is_some() && value.time.is_some() && value.offset.is_some())
}

pub(super) fn sort_expected() -> String {
    expected_one_of(SortKey::ALL.map(sort_name))
}

fn random_expected() -> String {
    expected_one_of(RandomPool::ALL.map(RandomPool::as_str))
}

fn layout_expected() -> String {
    expected_one_of(ViewLayout::ALL.map(ViewLayout::as_str))
}

fn group_expected() -> String {
    expected_one_of(GroupBy::ALL.map(GroupBy::as_str))
}

fn expected_one_of<const N: usize>(names: [&str; N]) -> String {
    format!("expected one of {}", names.join(", "))
}

fn invalid(environment: Option<String>, path: &str, expected: &str, found: &Item) -> Finding {
    invalid_found(environment, path, expected, found_text(found))
}

/// `invalid` with the found value cut to `FOUND_MAX_CHARS`.
fn invalid_cut(environment: Option<String>, path: &str, expected: &str, found: &Item) -> Finding {
    let found = found_text(found);
    let found = if found.chars().count() > FOUND_MAX_CHARS {
        let cut: String = found.chars().take(FOUND_MAX_CHARS).collect();
        format!("{cut}...")
    } else {
        found
    };
    invalid_found(environment, path, expected, found)
}

fn found_text(found: &Item) -> String {
    match found {
        Item::Value(value) => value.to_string().trim().to_owned(),
        Item::Table(_) => "a table".to_owned(),
        Item::ArrayOfTables(_) => "an array of tables".to_owned(),
        Item::None => "nothing".to_owned(),
    }
}

fn invalid_found(
    environment: Option<String>,
    path: &str,
    expected: &str,
    found: String,
) -> Finding {
    Finding {
        kind: FindingKind::FieldInvalid,
        environment,
        message: Text::plain(format!("library.toml: {path}: {expected}, found {found}")),
    }
}

fn unknown(environment: Option<String>, path: &str) -> Finding {
    Finding {
        kind: FindingKind::KeyUnknown,
        environment,
        message: Text::plain(format!("library.toml: {path}: unknown key, ignored")),
    }
}

fn display_path(keys: &[&str]) -> String {
    keys.iter()
        .map(|key| Key::new(*key).display_repr().into_owned())
        .collect::<Vec<_>>()
        .join(".")
}

/// Removes every entry whose environment isn't in what `known` returns,
/// which is read under the file's lock so a name created meanwhile stays.
/// An entry with notes stays too, since they'd be lost with it, and
/// `validate` points at it instead. Never writes a file that can't be read.
/// Returns the names removed.
pub(crate) fn remove_strays(
    paths: &Paths,
    known: impl FnOnce() -> anyhow::Result<BTreeSet<String>>,
) -> anyhow::Result<Vec<String>> {
    let mut failure = None;
    let mut removed = Vec::new();
    edit(paths, |document| {
        let known = match known() {
            Ok(known) => known,
            Err(error) => {
                failure = Some(error);
                return false;
            }
        };
        let Some(table) = document
            .get_mut("environments")
            .and_then(Item::as_table_like_mut)
        else {
            return false;
        };
        let strays: Vec<String> = table
            .iter()
            .filter(|(name, entry)| !known.contains(*name) && !has_notes(entry))
            .map(|(name, _)| name.to_owned())
            .collect();
        for name in &strays {
            table.remove(name);
        }
        removed = strays;
        !removed.is_empty()
    })?;
    match failure {
        Some(error) => Err(error),
        None => Ok(removed),
    }
}

#[cfg(test)]
mod tests;
