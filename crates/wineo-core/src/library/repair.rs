//! Explicit repair of a `library.toml` that can't be read: back it up, then
//! write a fresh file with what can still be read. The TOML parser reads as
//! much of the file as it accepts; only the broken rest is scanned by hand.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use jiff::Zoned;
use toml_edit::{Array, DocumentMut, Item, Key, Table, Value};

use super::check::{is_id, is_newer, is_offset_datetime};
use super::columns::{ListColumn, read_width};
use super::preset::readable_name;
use super::record::{Recorded, valid_app_id};
use super::{RandomPool, SCHEMA_VERSION, SortKey, anticheat, read_zoom};
use crate::error::{Error, IoContext, Result};
use crate::operation::Locks;
use crate::paths::Paths;
use crate::text::{Text, count, list, text};

/// How much of `[view]`, `[appearance]`, `[desktop]`, `[details]`,
/// `[list]`, or `[input]` came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewRecovery {
    /// The file had no such table the repair could find.
    Absent,
    Recovered,
    Partly,
    Lost,
}

impl ViewRecovery {
    /// Picks its sentence in a message. None when there's nothing to say.
    fn key(self) -> Option<&'static str> {
        match self {
            Self::Absent => None,
            Self::Recovered => Some("recovered"),
            Self::Partly => Some("partly"),
            Self::Lost => Some("lost"),
        }
    }
}

/// What a repair salvaged. Counts cover only what it could recognize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairReport {
    /// `[environments.<name>]` headers found, duplicates counted once.
    pub entries: usize,
    /// Entries whose every recognized field was kept, including empty ones.
    pub full: usize,
    /// Entries with some, but not all, recognized fields kept.
    pub partly: usize,
    pub view: ViewRecovery,
    pub appearance: ViewRecovery,
    pub desktop: ViewRecovery,
    pub details: ViewRecovery,
    pub list: ViewRecovery,
    pub input: ViewRecovery,
    /// How much of the saved presets came back, counting every field in
    /// every preset the repair could recognize.
    pub presets: ViewRecovery,
    /// How much of the Steam game record came back.
    pub steam: ViewRecovery,
    /// Steam record entries that were invalid or couldn't be read.
    pub steam_dropped: usize,
    /// Text that couldn't be attributed to a recognized entry or field was dropped.
    pub dropped_text: bool,
    pub backup: PathBuf,
}

impl RepairReport {
    /// Entries with none of their recognized fields kept.
    pub fn lost(&self) -> usize {
        self.entries - self.full - self.partly
    }

    /// Whether everything the repair recognized came back.
    pub fn complete(&self) -> bool {
        self.full == self.entries
            && !self.dropped_text
            && matches!(self.view, ViewRecovery::Absent | ViewRecovery::Recovered)
            && matches!(
                self.appearance,
                ViewRecovery::Absent | ViewRecovery::Recovered
            )
            && matches!(self.desktop, ViewRecovery::Absent | ViewRecovery::Recovered)
            && matches!(self.details, ViewRecovery::Absent | ViewRecovery::Recovered)
            && matches!(self.list, ViewRecovery::Absent | ViewRecovery::Recovered)
            && matches!(self.input, ViewRecovery::Absent | ViewRecovery::Recovered)
            && matches!(self.presets, ViewRecovery::Absent | ViewRecovery::Recovered)
            && matches!(self.steam, ViewRecovery::Absent | ViewRecovery::Recovered)
    }
}

impl fmt::Display for RepairReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text().fmt(f)
    }
}

impl RepairReport {
    /// What came back, a sentence for each part, then where the original is.
    pub fn text(&self) -> Text {
        let mut sentences = vec![self.entries_text()];
        if !self.complete() {
            sentences.push(text!("core-library-repair-incomplete"));
        }
        if let Some(recovery) = self.view.key() {
            sentences.push(text!("core-library-repair-sort", recovery));
        }
        if let Some(recovery) = self.appearance.key() {
            sentences.push(text!("core-library-repair-appearance", recovery));
        }
        if let Some(recovery) = self.desktop.key() {
            sentences.push(text!("core-library-repair-desktop", recovery));
        }
        if let Some(recovery) = self.details.key() {
            sentences.push(text!("core-library-repair-details", recovery));
        }
        if let Some(recovery) = self.list.key() {
            sentences.push(text!("core-library-repair-list", recovery));
        }
        if let Some(recovery) = self.input.key() {
            sentences.push(text!("core-library-repair-controller", recovery));
        }
        if let Some(recovery) = self.presets.key() {
            sentences.push(text!("core-library-repair-presets", recovery));
        }
        if self.steam == ViewRecovery::Partly {
            let dropped = self.steam_dropped;
            sentences.push(text!(
                "core-library-repair-steam-partly",
                count = count(dropped),
                dropped
            ));
        } else if let Some(recovery) = self.steam.key() {
            sentences.push(text!("core-library-repair-steam", recovery));
        }
        let backup = self.backup.file_name().map_or_else(
            || self.backup.to_string_lossy(),
            |name| name.to_string_lossy(),
        );
        text!(
            "core-library-repair",
            sentences = list(&sentences, text!("core-list-sentences")),
            backup = backup.as_ref()
        )
    }

    fn entries_text(&self) -> Text {
        let (entries, full, partly) = (self.entries, self.full, self.partly);
        if entries == 0 {
            text!("core-library-repair-none")
        } else if full == entries && entries == 1 {
            text!("core-library-repair-one")
        } else if full == entries {
            text!("core-library-repair-all", count = count(entries), entries)
        } else if partly > 0 {
            text!(
                "core-library-repair-some-partly",
                count = count(entries),
                entries,
                full_count = count(full),
                full,
                partly_count = count(partly),
                partly
            )
        } else {
            text!(
                "core-library-repair-some",
                count = count(entries),
                entries,
                full_count = count(full),
                full
            )
        }
    }
}

/// Repairs `library.toml` when it can't be read, holding its lock throughout.
/// Returns None, changing nothing, when the file is missing or reads fine.
/// Refuses a file a newer wineo wrote.
pub fn repair(paths: &Paths) -> Result<Option<RepairReport>> {
    let stamp = Zoned::now().strftime("%Y-%m-%dT%H-%M-%S").to_string();
    repair_at(paths, &stamp, crate::files::sync_dir)
}

/// `sync_dir` makes the backup's name durable before the original is replaced.
pub(super) fn repair_at(
    paths: &Paths,
    stamp: &str,
    sync_dir: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<Option<RepairReport>> {
    let path = paths.library_file();
    let guard = Locks::new(paths).config(&path)?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).context(|| text!("core-files-read", path));
        }
    };
    if let Ok(text) = std::str::from_utf8(&bytes)
        && let Ok(document) = text.parse::<DocumentMut>()
    {
        if let Some(version) = document.get("schema_version")
            && is_newer(&document)
        {
            return Err(Error::SchemaVersion {
                path,
                found: version.to_string().trim().to_owned(),
            });
        }
        if document
            .get("schema_version")
            .is_none_or(|version| version.as_integer() == Some(SCHEMA_VERSION))
        {
            return Ok(None);
        }
    }
    let salvaged = salvage(&bytes);
    if let Some(version) = salvaged.newer_version {
        return Err(Error::SchemaVersion {
            path,
            found: version.to_string(),
        });
    }

    let backup = back_up(&path, stamp, &bytes)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    sync_dir(dir).context(|| text!("core-files-sync", path = dir))?;
    let contents = salvaged.render();
    if let Err(error) = contents.parse::<DocumentMut>() {
        return Err(Error::ConfigParse {
            path,
            source: Box::new(error),
        });
    }
    crate::files::write_config_synced(&path, guard.config_target(), contents)?;
    Ok(Some(salvaged.report(backup)))
}

/// Whether a file that can't be parsed still says a newer wineo wrote it.
pub(super) fn declares_newer_version(bytes: &[u8]) -> bool {
    salvage(bytes).newer_version.is_some()
}

/// Copies the file beside itself, never replacing an existing file.
pub(super) fn back_up(path: &Path, stamp: &str, bytes: &[u8]) -> Result<PathBuf> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = format!("{name}.broken-{stamp}");
    let mut attempt = 1;
    loop {
        let candidate = if attempt == 1 {
            path.with_file_name(&base)
        } else {
            path.with_file_name(format!("{base}-{attempt}"))
        };
        let context = || text!("core-library-back-up", path, copy = candidate);
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                attempt += 1;
                continue;
            }
            Err(error) => return Err(error).context(context),
        };
        if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&candidate);
            return Err(error).context(context);
        }
        return Ok(candidate);
    }
}

/// The file split into lines, keeping where each starts so a run of whole
/// lines can be handed to the parser as written.
struct Lines<'a> {
    bytes: &'a [u8],
    /// Where each line starts, then the end of the file.
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        let bytes = bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(bytes);
        let mut starts = vec![0];
        starts.extend(
            bytes
                .iter()
                .enumerate()
                .filter(|(_, byte)| **byte == b'\n')
                .map(|(index, _)| index + 1),
        );
        if starts.last() != Some(&bytes.len()) {
            starts.push(bytes.len());
        }
        Self { bytes, starts }
    }

    fn len(&self) -> usize {
        self.starts.len() - 1
    }

    fn line(&self, index: usize) -> &'a [u8] {
        let line = &self.bytes[self.starts[index]..self.starts[index + 1]];
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        line.strip_suffix(b"\r").unwrap_or(line)
    }

    /// The text of lines `..end`, if it's all UTF-8.
    fn prefix(&self, end: usize) -> Option<&'a str> {
        std::str::from_utf8(&self.bytes[..self.starts[end]]).ok()
    }

    /// The line a byte offset is on.
    fn line_of(&self, offset: usize) -> usize {
        self.starts.partition_point(|start| *start <= offset) - 1
    }
}

/// A header line, or one `key = value` with every line its value spans.
enum Unit {
    /// None for a header that isn't `[view]`, `[view.list_columns]`, `[appearance]`,
    /// `[desktop]`, `[details]`, `[list]`, `[steam]`, `[steam.games]`, `[input]`, `[input.buttons]`,
    /// `[presets.<name>]`, or `[environments.<name>]`.
    Header {
        start: usize,
        header: Option<Header>,
    },
    Value {
        start: usize,
        /// None when any of its lines isn't valid UTF-8.
        text: Option<String>,
        key_shaped: bool,
    },
}

impl Unit {
    fn start(&self) -> usize {
        match self {
            Unit::Header { start, .. } | Unit::Value { start, .. } => *start,
        }
    }
}

enum Header {
    View,
    ViewListColumns,
    Appearance,
    Desktop,
    Details,
    List,
    Steam,
    SteamGames,
    Input,
    InputButtons,
    Preset(String),
    Entry(String),
}

/// Splits lines `from..` into units, so nothing inside a multi-line string or
/// array is mistaken for a header or a field. Only trusted where the parser
/// gave up; see `salvage`.
fn units(lines: &Lines<'_>, from: usize) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut index = from;
    while index < lines.len() {
        let first = String::from_utf8_lossy(lines.line(index));
        let trimmed = first.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            index += 1;
            continue;
        }
        let start = index;
        if trimmed.starts_with('[') {
            let header = std::str::from_utf8(lines.line(index))
                .ok()
                .and_then(|line| header(line.trim()));
            units.push(Unit::Header { start, header });
            index += 1;
            continue;
        }
        let mut scan = Scan::default();
        scan.line(trimmed, true);
        let key_shaped = scan.equals.is_some_and(|equals| {
            Key::parse(trimmed[..equals].trim()).is_ok_and(|keys| !keys.is_empty())
        });
        index += 1;
        // A value left open swallows lines until it closes, or to the end.
        while key_shaped && scan.open() && index < lines.len() {
            scan.line(&String::from_utf8_lossy(lines.line(index)), false);
            index += 1;
        }
        let text = (start..index)
            .map(|line| std::str::from_utf8(lines.line(line)).ok())
            .collect::<Option<Vec<&str>>>()
            .map(|lines| lines.join("\n").trim().to_owned());
        units.push(Unit::Value {
            start,
            text,
            key_shaped,
        });
    }
    units
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Quote {
    #[default]
    None,
    Basic,
    Literal,
    MultiBasic,
    MultiLiteral,
}

/// Just enough of a TOML lexer to tell where a value ends.
#[derive(Debug, Default)]
struct Scan {
    quote: Quote,
    /// Open brackets and braces in the value.
    depth: usize,
    /// Where the first line's `=` is, outside any quotes.
    equals: Option<usize>,
}

impl Scan {
    fn open(&self) -> bool {
        matches!(self.quote, Quote::MultiBasic | Quote::MultiLiteral) || self.depth > 0
    }

    fn line(&mut self, line: &str, first: bool) {
        let bytes = line.as_bytes();
        let run = |at: usize, quote: u8| bytes[at..].iter().take_while(|b| **b == quote).count();
        let mut index = 0;
        while index < bytes.len() {
            let byte = bytes[index];
            match self.quote {
                Quote::None => match byte {
                    b'#' => break,
                    b'"' | b'\'' if bytes[index..].starts_with(&[byte; 3]) => {
                        self.quote = if byte == b'"' {
                            Quote::MultiBasic
                        } else {
                            Quote::MultiLiteral
                        };
                        index += 3;
                        continue;
                    }
                    b'"' => self.quote = Quote::Basic,
                    b'\'' => self.quote = Quote::Literal,
                    b'=' if first && self.equals.is_none() => self.equals = Some(index),
                    b'[' | b'{' if self.equals.is_some() => self.depth += 1,
                    b']' | b'}' if self.equals.is_some() => {
                        self.depth = self.depth.saturating_sub(1);
                    }
                    _ => {}
                },
                Quote::Basic => match byte {
                    b'\\' => index += 1,
                    b'"' => self.quote = Quote::None,
                    _ => {}
                },
                Quote::Literal => {
                    if byte == b'\'' {
                        self.quote = Quote::None;
                    }
                }
                // A run of three to five quotes closes the string, the ones
                // past three being content.
                Quote::MultiBasic | Quote::MultiLiteral => {
                    let quote = if self.quote == Quote::MultiBasic {
                        b'"'
                    } else {
                        b'\''
                    };
                    if byte == b'\\' && quote == b'"' {
                        index += 2;
                        continue;
                    }
                    if byte == quote {
                        let length = run(index, quote);
                        if length >= 3 {
                            self.quote = Quote::None;
                        }
                        index += length;
                        continue;
                    }
                }
            }
            index += 1;
        }
        // A single-line string ends with its line, closed or not.
        if matches!(self.quote, Quote::Basic | Quote::Literal) {
            self.quote = Quote::None;
        }
    }
}

#[derive(Debug, Default)]
struct Salvaged {
    view: Option<ViewSection>,
    appearance: Option<Section>,
    desktop: Option<Section>,
    details: Option<Section>,
    list: Option<Section>,
    steam: Option<SteamSection>,
    input: Option<InputSection>,
    presets: Vec<(String, Section)>,
    entries: Vec<(String, Section)>,
    dropped_text: bool,
    newer_version: Option<i64>,
}

/// One recognized table: how many fields the repair recognized in it, and
/// the ones it kept.
#[derive(Debug, Default)]
struct Section {
    fields: usize,
    kept: usize,
    table: Table,
}

impl Section {
    fn recovery(&self) -> ViewRecovery {
        if self.kept == self.fields {
            ViewRecovery::Recovered
        } else if self.kept == 0 {
            ViewRecovery::Lost
        } else {
            ViewRecovery::Partly
        }
    }

    /// Keeps a valid field the parser read, which can't clash with another.
    fn read(&mut self, key: &Key, item: &Item, valid: fn(&str, &Item) -> bool) {
        self.fields += 1;
        if valid(key.get(), item) {
            self.table.insert_formatted(key, item.clone());
            self.kept += 1;
        }
    }

    /// Keeps a field from the broken tail that parses alone, is valid, and
    /// doesn't clash with a field already kept, so the first value wins.
    fn offer(&mut self, text: Option<String>, valid: fn(&str, &Item) -> bool) {
        match lone_field(text) {
            Some((key, item)) => self.keep(&key, item, valid),
            None => self.fields += 1,
        }
    }

    fn keep(&mut self, key: &Key, item: Item, valid: fn(&str, &Item) -> bool) {
        self.fields += 1;
        if valid(key.get(), &item) && merge(&mut self.table, key, item) {
            self.kept += 1;
        }
    }
}

/// The one key and value in a unit from the broken tail, if it parses alone.
fn lone_field(text: Option<String>) -> Option<(Key, Item)> {
    let document = text?.parse::<DocumentMut>().ok()?;
    let mut keys = document.iter();
    let (Some((name, item)), None) = (keys.next(), keys.next()) else {
        return None;
    };
    let key = document
        .as_table()
        .key(name)
        .cloned()
        .unwrap_or_else(|| Key::new(name));
    Some((key, item.clone()))
}

/// The Steam game record: `games` and `baselined` are kept entry by entry, so
/// one bad item costs that item alone. Keys a newer release wrote stay in
/// `other`.
#[derive(Debug, Default)]
struct SteamSection {
    other: Section,
    games: Section,
    baselined: Vec<String>,
    baselined_fields: usize,
}

impl SteamSection {
    /// Takes one field of `[steam]`, whether the parser read it or the tail
    /// gave it up.
    fn read(&mut self, key: &Key, item: &Item) {
        match key.get() {
            "games" => match item.as_table_like() {
                Some(games) => {
                    for (id, reason) in games.iter() {
                        let key = games.key(id).cloned().unwrap_or_else(|| Key::new(id));
                        self.games.keep(&key, reason.clone(), valid_game);
                    }
                }
                None => self.games.fields += 1,
            },
            "baselined" => match item.as_array() {
                Some(paths) => {
                    for path in paths {
                        self.baselined_fields += 1;
                        if let Some(path) = path.as_str() {
                            self.baselined.push(path.to_owned());
                        }
                    }
                }
                None => self.baselined_fields += 1,
            },
            "auto_import" => {
                self.other
                    .keep(key, item.clone(), |_, item| item.as_bool().is_some());
            }
            _ => self.other.keep(key, item.clone(), |_, _| true),
        }
    }

    fn fields(&self) -> usize {
        self.other.fields + self.games.fields + self.baselined_fields
    }

    fn kept(&self) -> usize {
        self.other.kept + self.games.kept + self.baselined.len()
    }

    fn recovery(&self) -> ViewRecovery {
        if self.kept() == self.fields() {
            ViewRecovery::Recovered
        } else if self.kept() == 0 {
            ViewRecovery::Lost
        } else {
            ViewRecovery::Partly
        }
    }

    fn table(&self) -> Table {
        let mut table = fresh_table(&self.other.table);
        if !self.baselined.is_empty() {
            let paths: Array = self.baselined.iter().map(String::as_str).collect();
            table.insert("baselined", Item::Value(Value::Array(paths)));
        }
        if self.games.kept > 0 {
            table.insert("games", Item::Table(fresh_table(&self.games.table)));
        }
        table.set_implicit(true);
        table
    }
}

/// `[view]` with its `list_columns` table kept key by key, so one bad width
/// costs only itself.
#[derive(Debug, Default)]
struct ViewSection {
    other: Section,
    list_columns: Section,
}

impl ViewSection {
    /// Takes one field of `[view]`, whether the parser read it or the tail
    /// gave it up.
    fn read(&mut self, key: &Key, item: &Item) {
        if key.get() != "list_columns" {
            self.other.keep(key, item.clone(), valid_view_field);
            return;
        }
        match item.as_table_like() {
            Some(columns) => {
                for (column, width) in columns.iter() {
                    let key = columns
                        .key(column)
                        .cloned()
                        .unwrap_or_else(|| Key::new(column));
                    self.list_columns
                        .keep(&key, width.clone(), valid_list_column_field);
                }
            }
            None => self.list_columns.fields += 1,
        }
    }

    fn fields(&self) -> usize {
        self.other.fields + self.list_columns.fields
    }

    fn kept(&self) -> usize {
        self.other.kept + self.list_columns.kept
    }

    fn recovery(&self) -> ViewRecovery {
        if self.kept() == self.fields() {
            ViewRecovery::Recovered
        } else if self.kept() == 0 {
            ViewRecovery::Lost
        } else {
            ViewRecovery::Partly
        }
    }

    fn table(&self) -> Table {
        let mut table = fresh_table(&self.other.table);
        if self.list_columns.kept > 0 {
            table.insert(
                "list_columns",
                Item::Table(fresh_table(&self.list_columns.table)),
            );
        }
        table.set_implicit(true);
        table
    }
}

/// `[input]` with its `buttons` table kept key by key, so one bad remap
/// costs only itself.
#[derive(Debug, Default)]
struct InputSection {
    other: Section,
    buttons: Section,
}

impl InputSection {
    /// Takes one field of `[input]`, whether the parser read it or the tail
    /// gave it up.
    fn read(&mut self, key: &Key, item: &Item) {
        if key.get() != "buttons" {
            self.other.keep(key, item.clone(), valid_input_field);
            return;
        }
        match item.as_table_like() {
            Some(buttons) => {
                for (action, button) in buttons.iter() {
                    let key = buttons
                        .key(action)
                        .cloned()
                        .unwrap_or_else(|| Key::new(action));
                    self.buttons.keep(&key, button.clone(), valid_button_field);
                }
            }
            None => self.buttons.fields += 1,
        }
    }

    fn fields(&self) -> usize {
        self.other.fields + self.buttons.fields
    }

    fn kept(&self) -> usize {
        self.other.kept + self.buttons.kept
    }

    fn recovery(&self) -> ViewRecovery {
        if self.kept() == self.fields() {
            ViewRecovery::Recovered
        } else if self.kept() == 0 {
            ViewRecovery::Lost
        } else {
            ViewRecovery::Partly
        }
    }

    fn table(&self) -> Table {
        let mut table = fresh_table(&self.other.table);
        if self.buttons.kept > 0 {
            table.insert("buttons", Item::Table(fresh_table(&self.buttons.table)));
        }
        table.set_implicit(true);
        table
    }
}

/// Only the type: a newer wineo's keys and controller types stay, and
/// `validate` is where an unknown one is reported.
fn valid_input_field(key: &str, item: &Item) -> bool {
    match key {
        "controller" | "gamecube_adapter" | "hint_bar" | "nintendo_swap_ab" => {
            item.as_bool().is_some()
        }
        "type" => item.as_str().is_some(),
        _ => true,
    }
}

/// Only that it's text, so an action or button a newer wineo added stays.
fn valid_button_field(_: &str, item: &Item) -> bool {
    item.as_str().is_some()
}

fn valid_game(id: &str, item: &Item) -> bool {
    valid_app_id(id) && item.as_str().and_then(Recorded::from_str).is_some()
}

/// Adds `item` unless it redefines something, merging dotted keys like
/// `future.a` and `future.b`. All or nothing.
fn merge(table: &mut Table, key: &Key, item: Item) -> bool {
    let Some(existing) = table.get_mut(key.get()) else {
        table.insert_formatted(key, item);
        return true;
    };
    let (Some(existing), Item::Table(new)) = (existing.as_table_mut(), &item) else {
        return false;
    };
    if !existing.is_dotted() || !new.is_dotted() {
        return false;
    }
    let mut merged = existing.clone();
    for (name, child) in new.iter() {
        let key = new.key(name).cloned().unwrap_or_else(|| Key::new(name));
        if !merge(&mut merged, &key, child.clone()) {
            return false;
        }
    }
    *existing = merged;
    true
}

#[derive(Clone, Copy)]
enum Current {
    Top,
    View,
    ViewListColumns,
    Appearance,
    Desktop,
    Details,
    List,
    Steam,
    SteamGames,
    Input,
    InputButtons,
    Preset(usize),
    Entry(usize),
    Unattributed,
}

/// Reads as much of the file as the TOML parser accepts, then scans the
/// broken rest unit by unit.
fn salvage(bytes: &[u8]) -> Salvaged {
    let lines = Lines::new(bytes);
    let (end, document) = parsed_prefix(&lines);
    let mut salvaged = Salvaged::default();
    let mut current = salvaged.read_prefix(&document);
    let mut top = true;
    for unit in units(&lines, end) {
        let (text, key_shaped) = match unit {
            Unit::Header { header, .. } => {
                top = false;
                current = match header {
                    Some(Header::View) => {
                        salvaged.view.get_or_insert_default();
                        Current::View
                    }
                    Some(Header::ViewListColumns) => {
                        salvaged.view.get_or_insert_default();
                        Current::ViewListColumns
                    }
                    Some(Header::Appearance) => {
                        salvaged.appearance.get_or_insert_with(Section::default);
                        Current::Appearance
                    }
                    Some(Header::Desktop) => {
                        salvaged.desktop.get_or_insert_with(Section::default);
                        Current::Desktop
                    }
                    Some(Header::Details) => {
                        salvaged.details.get_or_insert_with(Section::default);
                        Current::Details
                    }
                    Some(Header::List) => {
                        salvaged.list.get_or_insert_with(Section::default);
                        Current::List
                    }
                    Some(Header::Steam) => {
                        salvaged.steam.get_or_insert_default();
                        Current::Steam
                    }
                    Some(Header::SteamGames) => {
                        salvaged.steam.get_or_insert_default();
                        Current::SteamGames
                    }
                    Some(Header::Input) => {
                        salvaged.input.get_or_insert_default();
                        Current::Input
                    }
                    Some(Header::InputButtons) => {
                        salvaged.input.get_or_insert_default();
                        Current::InputButtons
                    }
                    // A name the reader would skip can't be shown or picked.
                    Some(Header::Preset(name)) if readable_name(&name) => {
                        Current::Preset(section_index(&mut salvaged.presets, name))
                    }
                    Some(Header::Preset(_)) => {
                        salvaged.dropped_text = true;
                        Current::Unattributed
                    }
                    Some(Header::Entry(name)) => {
                        Current::Entry(section_index(&mut salvaged.entries, name))
                    }
                    None => {
                        salvaged.dropped_text = true;
                        Current::Unattributed
                    }
                };
                continue;
            }
            Unit::Value {
                text, key_shaped, ..
            } => (text, key_shaped),
        };
        match current {
            Current::Top => {
                let version = text
                    .and_then(|text| text.parse::<DocumentMut>().ok())
                    .and_then(|document| {
                        document.get("schema_version").map(|item| item.as_integer())
                    });
                match version {
                    // Written fresh, so an old one isn't a loss.
                    Some(version) => {
                        if top
                            && salvaged.newer_version.is_none()
                            && document.get("schema_version").is_none()
                        {
                            salvaged.newer_version = version.filter(|v| *v > SCHEMA_VERSION);
                        }
                    }
                    None => salvaged.dropped_text = true,
                }
            }
            Current::Unattributed => salvaged.dropped_text = true,
            _ if !key_shaped => salvaged.dropped_text = true,
            Current::View => {
                let view = salvaged.view.as_mut().expect("view section was recorded");
                match lone_field(text) {
                    Some((key, item)) => view.read(&key, &item),
                    None => view.other.fields += 1,
                }
            }
            Current::ViewListColumns => salvaged
                .view
                .as_mut()
                .expect("view section was recorded")
                .list_columns
                .offer(text, valid_list_column_field),
            Current::Appearance => salvaged
                .appearance
                .as_mut()
                .expect("appearance section was recorded")
                .offer(text, valid_appearance_field),
            Current::Desktop => salvaged
                .desktop
                .as_mut()
                .expect("desktop section was recorded")
                .offer(text, valid_desktop_field),
            Current::Details => salvaged
                .details
                .as_mut()
                .expect("details section was recorded")
                .offer(text, valid_details_field),
            Current::List => salvaged
                .list
                .as_mut()
                .expect("list section was recorded")
                .offer(text, valid_list_field),
            Current::Steam => {
                let steam = salvaged.steam.as_mut().expect("steam section was recorded");
                match lone_field(text) {
                    Some((key, item)) => steam.read(&key, &item),
                    None => steam.other.fields += 1,
                }
            }
            Current::SteamGames => salvaged
                .steam
                .as_mut()
                .expect("steam section was recorded")
                .games
                .offer(text, valid_game),
            Current::Input => {
                let input = salvaged.input.as_mut().expect("input section was recorded");
                match lone_field(text) {
                    Some((key, item)) => input.read(&key, &item),
                    None => input.other.fields += 1,
                }
            }
            Current::InputButtons => salvaged
                .input
                .as_mut()
                .expect("input section was recorded")
                .buttons
                .offer(text, valid_button_field),
            Current::Preset(index) => salvaged.presets[index].1.offer(text, valid_preset_field),
            Current::Entry(index) => salvaged.entries[index].1.offer(text, valid_entry_field),
        }
    }
    salvaged
}

/// The longest run of whole lines from the start that parses, and its
/// document. Stops before any line that isn't UTF-8.
fn parsed_prefix(lines: &Lines<'_>) -> (usize, DocumentMut) {
    let limit = (0..lines.len())
        .find(|index| std::str::from_utf8(lines.line(*index)).is_err())
        .unwrap_or(lines.len());
    // Where a unit starts is only a hint for where to try next; whatever
    // prefix is used, the parser decides what it means.
    let mut boundaries: Vec<usize> = units(lines, 0)
        .iter()
        .map(Unit::start)
        .filter(|start| *start < limit)
        .collect();
    boundaries.insert(0, 0);
    let mut end = limit;
    loop {
        let text = lines.prefix(end).unwrap_or_default();
        match text.parse::<DocumentMut>() {
            Ok(document) => return (end, document),
            Err(error) => {
                let at = error.span().map_or(text.len(), |span| span.start);
                let bound = lines.line_of(at).min(end.saturating_sub(1));
                end = boundaries
                    .iter()
                    .rev()
                    .copied()
                    .find(|start| *start <= bound)
                    .unwrap_or(0);
            }
        }
    }
}

fn section_index(sections: &mut Vec<(String, Section)>, name: String) -> usize {
    match sections.iter().position(|(seen, _)| *seen == name) {
        Some(index) => index,
        None => {
            sections.push((name, Section::default()));
            sections.len() - 1
        }
    }
}

impl Salvaged {
    /// Takes what the parser read, and says which table the broken tail
    /// continues.
    fn read_prefix(&mut self, document: &DocumentMut) -> Current {
        if let Some(version) = document.get("schema_version").and_then(Item::as_integer)
            && version > SCHEMA_VERSION
        {
            self.newer_version = Some(version);
        }
        for (key, item) in document.iter() {
            match (key, item.as_table_like()) {
                ("schema_version", _) => {}
                ("view", Some(table)) => {
                    let view = self.view.get_or_insert_default();
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        view.read(&key, field);
                    }
                }
                ("appearance", Some(table)) => {
                    let appearance = self.appearance.get_or_insert_with(Section::default);
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        appearance.read(&key, field, valid_appearance_field);
                    }
                }
                ("desktop", Some(table)) => {
                    let desktop = self.desktop.get_or_insert_with(Section::default);
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        desktop.read(&key, field, valid_desktop_field);
                    }
                }
                ("details", Some(table)) => {
                    let details = self.details.get_or_insert_with(Section::default);
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        details.read(&key, field, valid_details_field);
                    }
                }
                ("list", Some(table)) => {
                    let list = self.list.get_or_insert_with(Section::default);
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        list.read(&key, field, valid_list_field);
                    }
                }
                ("steam", Some(table)) => {
                    let steam = self.steam.get_or_insert_default();
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        steam.read(&key, field);
                    }
                }
                ("input", Some(table)) => {
                    let input = self.input.get_or_insert_default();
                    for (name, field) in table.iter() {
                        let key = table.key(name).cloned().unwrap_or_else(|| Key::new(name));
                        input.read(&key, field);
                    }
                }
                ("presets", Some(presets)) => {
                    for (name, preset) in presets.iter() {
                        let preset = preset.as_table_like().filter(|_| readable_name(name));
                        let Some(preset) = preset else {
                            self.dropped_text = true;
                            continue;
                        };
                        let index = section_index(&mut self.presets, name.to_owned());
                        let section = &mut self.presets[index].1;
                        for (field, value) in preset.iter() {
                            let key = preset
                                .key(field)
                                .cloned()
                                .unwrap_or_else(|| Key::new(field));
                            section.read(&key, value, valid_preset_field);
                        }
                    }
                }
                ("environments", Some(environments)) => {
                    for (name, entry) in environments.iter() {
                        let Some(entry) = entry.as_table_like() else {
                            self.dropped_text = true;
                            continue;
                        };
                        let index = section_index(&mut self.entries, name.to_owned());
                        let section = &mut self.entries[index].1;
                        for (field, value) in entry.iter() {
                            let key = entry.key(field).cloned().unwrap_or_else(|| Key::new(field));
                            section.read(&key, value, valid_entry_field);
                        }
                    }
                }
                _ => self.dropped_text = true,
            }
        }
        match last_header(document.as_table(), &mut Vec::new(), &mut None) {
            None => Current::Top,
            Some(path) => match path.as_slice() {
                [view] if view == "view" && self.view.is_some() => Current::View,
                [view, columns]
                    if view == "view" && columns == "list_columns" && self.view.is_some() =>
                {
                    Current::ViewListColumns
                }
                [appearance] if appearance == "appearance" && self.appearance.is_some() => {
                    Current::Appearance
                }
                [desktop] if desktop == "desktop" && self.desktop.is_some() => Current::Desktop,
                [details] if details == "details" && self.details.is_some() => Current::Details,
                [list] if list == "list" && self.list.is_some() => Current::List,
                [steam] if steam == "steam" && self.steam.is_some() => Current::Steam,
                [steam, games] if steam == "steam" && games == "games" && self.steam.is_some() => {
                    Current::SteamGames
                }
                [input] if input == "input" && self.input.is_some() => Current::Input,
                [input, buttons]
                    if input == "input" && buttons == "buttons" && self.input.is_some() =>
                {
                    Current::InputButtons
                }
                [presets, name] if presets == "presets" => {
                    match self.presets.iter().position(|(seen, _)| seen == name) {
                        Some(index) => Current::Preset(index),
                        None => Current::Unattributed,
                    }
                }
                [environments, name] if environments == "environments" => {
                    match self.entries.iter().position(|(seen, _)| seen == name) {
                        Some(index) => Current::Entry(index),
                        None => Current::Unattributed,
                    }
                }
                _ => Current::Unattributed,
            },
        }
    }
}

/// The path of the header that comes last in the file, which is the table
/// lines after it would belong to.
fn last_header(
    table: &Table,
    path: &mut Vec<String>,
    last: &mut Option<(isize, Vec<String>)>,
) -> Option<Vec<String>> {
    for (key, item) in table.iter() {
        path.push(key.to_owned());
        let mut visit = |child: &Table, path: &mut Vec<String>| {
            if !child.is_implicit()
                && !child.is_dotted()
                && let Some(position) = child.position()
                && last.as_ref().is_none_or(|(seen, _)| position > *seen)
            {
                *last = Some((position, path.clone()));
            }
            last_header(child, path, last);
        };
        match item {
            Item::Table(child) => visit(child, path),
            Item::ArrayOfTables(array) => {
                for child in array.iter() {
                    // A line after an array of tables header belongs to
                    // no recognized table.
                    path.push(String::new());
                    visit(child, path);
                    path.pop();
                }
            }
            _ => {}
        }
        path.pop();
    }
    last.as_ref().map(|(_, path)| path.clone())
}

/// A header line on its own: exactly `[view]`, `[view.list_columns]`, `[appearance]`,
/// `[desktop]`, `[details]`, `[list]`, `[steam]`, `[steam.games]`, `[input]`, `[input.buttons]`,
/// `[presets.<name>]`, or `[environments.<name>]`.
fn header(line: &str) -> Option<Header> {
    let document = line.parse::<DocumentMut>().ok()?;
    let mut keys = document.iter();
    let (key, item) = keys.next()?;
    if keys.next().is_some() {
        return None;
    }
    let table = item.as_table()?;
    match key {
        "view" => {
            let mut children = table.iter();
            match (children.next(), children.next()) {
                (None, _) => Some(Header::View),
                (Some(("list_columns", child)), None) => child
                    .as_table()
                    .is_some_and(|child| child.is_empty())
                    .then_some(Header::ViewListColumns),
                _ => None,
            }
        }
        "appearance" => table.is_empty().then_some(Header::Appearance),
        "desktop" => table.is_empty().then_some(Header::Desktop),
        "details" => table.is_empty().then_some(Header::Details),
        "list" => table.is_empty().then_some(Header::List),
        "steam" => {
            let mut children = table.iter();
            match (children.next(), children.next()) {
                (None, _) => Some(Header::Steam),
                (Some(("games", child)), None) => child
                    .as_table()
                    .is_some_and(|child| child.is_empty())
                    .then_some(Header::SteamGames),
                _ => None,
            }
        }
        "input" => {
            let mut children = table.iter();
            match (children.next(), children.next()) {
                (None, _) => Some(Header::Input),
                (Some(("buttons", child)), None) => child
                    .as_table()
                    .is_some_and(|child| child.is_empty())
                    .then_some(Header::InputButtons),
                _ => None,
            }
        }
        "presets" | "environments" => {
            let mut children = table.iter();
            let (name, child) = children.next()?;
            if children.next().is_some() {
                return None;
            }
            child
                .as_table()
                .is_some_and(|child| child.is_empty())
                .then(|| {
                    if key == "presets" {
                        Header::Preset(name.to_owned())
                    } else {
                        Header::Entry(name.to_owned())
                    }
                })
        }
        _ => None,
    }
}

fn valid_entry_field(key: &str, item: &Item) -> bool {
    match key {
        "favorite" | "hidden" => item.as_bool().is_some(),
        "added" => is_offset_datetime(item),
        "id" => is_id(item),
        // Any text, so a progress value newer than this release survives.
        "progress" | "notes" | "app_id" => item.as_str().is_some(),
        anticheat::KEY => anticheat::is_valid(item),
        // A newer release may have written it.
        _ => true,
    }
}

/// Only the types, so an id a newer wineo added to a filter list is no
/// reason to drop the list; `validate` is where an unknown id is reported.
fn valid_preset_field(key: &str, item: &Item) -> bool {
    match key {
        "sort" => item.as_str().and_then(SortKey::parse).is_some(),
        "descending" | "favorites_first" | "show_hidden" => item.as_bool().is_some(),
        // Any text, so a layout or grouping newer than this release survives
        // its repair.
        "group" | "layout" => item.as_str().is_some(),
        "stores" | "platforms" | "tags" | "not_stores" | "not_platforms" | "not_tags"
        | "progress" | "not_progress" | "genres" | "not_genres" => item
            .as_array()
            .is_some_and(|list| list.iter().all(|value| value.is_str())),
        _ => true,
    }
}

/// A known column needs a width in range, and one a newer wineo added stays.
fn valid_list_column_field(key: &str, item: &Item) -> bool {
    ListColumn::parse(key).is_none_or(|_| read_width(item).is_some())
}

fn valid_view_field(key: &str, item: &Item) -> bool {
    match key {
        "sort" => item.as_str().and_then(SortKey::parse).is_some(),
        "descending" | "favorites_first" | "poster_only" => item.as_bool().is_some(),
        "zoom" => read_zoom(item).is_some(),
        "random" => item.as_str().and_then(RandomPool::parse).is_some(),
        // Any text, so a layout or grouping newer than this release survives
        // its repair.
        "layout" | "group" => item.as_str().is_some(),
        "coverflow_fullscreen" | "advanced_settings" => item.as_bool().is_some(),
        _ => true,
    }
}

/// Only the types: whether an id names a theme is `validate`'s business, and
/// a newer wineo's theme id, motion, or size range is no reason to drop the
/// line.
fn valid_appearance_field(key: &str, item: &Item) -> bool {
    match key {
        "follow_system" | "improve_readability" => item.as_bool().is_some(),
        "dark" | "light" | "theme" | "motion" | "font" | "language" => item.as_str().is_some(),
        "interface_size" => item.as_integer().is_some(),
        _ => true,
    }
}

/// Only the types, so a newer wineo's `close`, `on_start`, or `on_stop` value stays.
fn valid_desktop_field(key: &str, item: &Item) -> bool {
    match key {
        "tray" => item.as_bool().is_some(),
        "close" | "on_start" | "on_stop" => item.as_str().is_some(),
        _ => true,
    }
}

fn valid_details_field(key: &str, item: &Item) -> bool {
    match key {
        "lookup" | "strip_done" => item.as_bool().is_some(),
        _ => true,
    }
}

/// Any text for the sort, so a key a newer wineo knows survives its repair.
fn valid_list_field(key: &str, item: &Item) -> bool {
    match key {
        "sort" => item.as_str().is_some(),
        "favorites_first" => item.as_bool().is_some(),
        _ => true,
    }
}

impl Salvaged {
    fn render(&self) -> String {
        let mut document = DocumentMut::new();
        document.insert("schema_version", Item::Value(SCHEMA_VERSION.into()));
        if let Some(view) = self.view.as_ref().filter(|view| view.kept() > 0) {
            document.insert("view", Item::Table(view.table()));
        }
        if let Some(appearance) = self.appearance.as_ref().filter(|table| table.kept > 0) {
            document.insert("appearance", Item::Table(fresh_table(&appearance.table)));
        }
        if let Some(desktop) = self.desktop.as_ref().filter(|table| table.kept > 0) {
            document.insert("desktop", Item::Table(fresh_table(&desktop.table)));
        }
        if let Some(details) = self.details.as_ref().filter(|table| table.kept > 0) {
            document.insert("details", Item::Table(fresh_table(&details.table)));
        }
        if let Some(list) = self.list.as_ref().filter(|table| table.kept > 0) {
            document.insert("list", Item::Table(fresh_table(&list.table)));
        }
        if !self.presets.is_empty() {
            let mut presets = Table::new();
            presets.set_implicit(true);
            for (name, preset) in &self.presets {
                presets.insert(name, Item::Table(fresh_table(&preset.table)));
            }
            document.insert("presets", Item::Table(presets));
        }
        if !self.entries.is_empty() {
            let mut environments = Table::new();
            environments.set_implicit(true);
            for (name, entry) in &self.entries {
                environments.insert(name, Item::Table(fresh_table(&entry.table)));
            }
            document.insert("environments", Item::Table(environments));
        }
        if let Some(steam) = self.steam.as_ref().filter(|steam| steam.kept() > 0) {
            document.insert("steam", Item::Table(steam.table()));
        }
        if let Some(input) = self.input.as_ref().filter(|input| input.kept() > 0) {
            document.insert("input", Item::Table(input.table()));
        }
        let mut text = document.to_string();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text
    }

    /// The presets taken together: a preset with every field kept doesn't
    /// hide another that lost some.
    fn presets_recovery(&self) -> ViewRecovery {
        let fields: usize = self.presets.iter().map(|(_, preset)| preset.fields).sum();
        let kept: usize = self.presets.iter().map(|(_, preset)| preset.kept).sum();
        if self.presets.is_empty() {
            ViewRecovery::Absent
        } else if kept == fields {
            ViewRecovery::Recovered
        } else if kept == 0 {
            ViewRecovery::Lost
        } else {
            ViewRecovery::Partly
        }
    }

    fn report(&self, backup: PathBuf) -> RepairReport {
        let mut full = 0;
        let mut partly = 0;
        for (_, entry) in &self.entries {
            match entry.recovery() {
                ViewRecovery::Recovered => full += 1,
                ViewRecovery::Partly => partly += 1,
                ViewRecovery::Lost | ViewRecovery::Absent => {}
            }
        }
        RepairReport {
            entries: self.entries.len(),
            full,
            partly,
            view: self
                .view
                .as_ref()
                .map_or(ViewRecovery::Absent, ViewSection::recovery),
            appearance: self
                .appearance
                .as_ref()
                .map_or(ViewRecovery::Absent, Section::recovery),
            desktop: self
                .desktop
                .as_ref()
                .map_or(ViewRecovery::Absent, Section::recovery),
            details: self
                .details
                .as_ref()
                .map_or(ViewRecovery::Absent, Section::recovery),
            list: self
                .list
                .as_ref()
                .map_or(ViewRecovery::Absent, Section::recovery),
            input: self
                .input
                .as_ref()
                .map_or(ViewRecovery::Absent, InputSection::recovery),
            presets: self.presets_recovery(),
            steam: self
                .steam
                .as_ref()
                .map_or(ViewRecovery::Absent, SteamSection::recovery),
            steam_dropped: self
                .steam
                .as_ref()
                .map_or(0, |steam| steam.fields() - steam.kept()),
            dropped_text: self.dropped_text,
            backup,
        }
    }
}

/// A header table with the kept fields, laid out in the order they're
/// written rather than where they were in the broken file.
fn fresh_table(fields: &Table) -> Table {
    let mut table = fields.clone();
    table.set_implicit(false);
    table.set_dotted(false);
    *table.decor_mut() = Default::default();
    clear_positions(&mut table);
    table
}

fn clear_positions(table: &mut Table) {
    table.set_position(None);
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(child) => clear_positions(child),
            Item::ArrayOfTables(array) => array.iter_mut().for_each(clear_positions),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
