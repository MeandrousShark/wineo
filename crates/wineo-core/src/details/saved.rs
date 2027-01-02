//! What's kept of a game's details: one small file for each store id, and for
//! Steam each language, in the host's cache folder.
//!
//! Tags and genres are kept as the source has them. What wineo makes of them
//! is worked out when a file is read, so a better list needs no new request.

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::Date;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wineo_gog::gamesdb::{self, Named};

use super::{Outcome, SIZE_LIMIT, again, clean};
use crate::config::{EnvironmentConfig, Kind, Launcher};
use crate::files;
use crate::paths::Paths;
use crate::text::{Message, Text};

/// A file holds less than the answer it came from, so none wineo wrote is
/// this large.
const FILE_LIMIT: usize = 2 * SIZE_LIMIT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Steam,
    Gog,
    Epic,
}

impl Store {
    fn as_str(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Gog => "gog",
            Self::Epic => "epic",
        }
    }
}

/// The Steam number `text` is, written the one way Steam writes it: as digits
/// that don't start with 0. Steam's own files are looked up by the same text,
/// so another spelling would be another game there.
pub(crate) fn steam_number(text: &str) -> Option<u32> {
    let number: u32 = text.parse().ok()?;
    (number != 0 && number.to_string() == text).then_some(number)
}

/// A game's id in its store, checked to be one that can be asked for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StoreId {
    store: Store,
    id: String,
}

impl StoreId {
    pub fn steam(number: u32) -> Self {
        Self {
            store: Store::Steam,
            id: number.to_string(),
        }
    }

    /// None for an id that can't be asked for: a Steam one that isn't a
    /// `steam_number`, and an empty one, `.`, or `..` from the other stores.
    pub fn new(store: Store, id: &str) -> Option<Self> {
        if store == Store::Steam {
            return steam_number(id).map(Self::steam);
        }
        let id = Self {
            store,
            id: id.to_owned(),
        };
        id.gamesdb_url().is_some().then_some(id)
    }

    /// The id a game's details are looked up by. Only its store's own counts,
    /// so a clone and a Heroic game may have none.
    pub fn of(config: &EnvironmentConfig) -> Option<Self> {
        if let Kind::Proxied(proxied) = &config.kind {
            return match proxied.launcher {
                Launcher::Steam => Self::new(Store::Steam, &proxied.app_id),
            };
        }
        let id = |store, id: &Option<String>| Self::new(store, id.as_deref()?);
        id(Store::Gog, &config.gog_id).or_else(|| id(Store::Epic, &config.epic_id))
    }

    pub fn store(&self) -> Store {
        self.store
    }

    pub fn as_str(&self) -> &str {
        &self.id
    }

    /// The store and the id for a file's name. The id only as a hash, since
    /// an Epic one can hold anything.
    pub(super) fn file_name(&self) -> String {
        let hash = Sha256::digest(self.id.as_bytes());
        format!("{}-{hash:x}", self.store.as_str())
    }

    /// A Steam game's own number.
    pub(super) fn steam_number(&self) -> Option<u32> {
        (self.store == Store::Steam)
            .then(|| self.id.parse().ok())
            .flatten()
    }

    pub(super) fn gamesdb_url(&self) -> Option<String> {
        gamesdb::url(self.platform(), &self.id)
    }

    pub(super) fn platform(&self) -> gamesdb::Platform {
        match self.store {
            Store::Steam => gamesdb::Platform::Steam,
            Store::Gog => gamesdb::Platform::Gog,
            Store::Epic => gamesdb::Platform::Epic,
        }
    }

    /// The language details asked for in `language` are kept in, which is
    /// English for a store without it.
    pub fn kept_in(&self, language: Language) -> Language {
        if self.languages().contains(&language) {
            language
        } else {
            Language::English
        }
    }

    /// The languages this store's games are kept in. GamesDB has only
    /// English.
    pub(super) fn languages(&self) -> &'static [Language] {
        match self.store {
            Store::Steam => &Language::ALL,
            Store::Gog | Store::Epic => &[Language::English],
        }
    }
}

/// A language details are asked for in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "de")]
    German,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::German];

    /// The one for wineo's language `tag`, or English when wineo has no
    /// other for it.
    pub fn for_tag(tag: &str) -> Self {
        match tag.split('-').next() {
            Some("de") => Self::German,
            _ => Self::English,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
        }
    }

    /// Steam's name for it.
    pub(super) fn steam_name(self) -> &'static str {
        match self {
            Self::English => "english",
            Self::German => "german",
        }
    }
}

/// What a source said about a game. Names are as they came, but for those
/// with nothing in them and those that are too long, so whatever shows one
/// cleans it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// GamesDB has two, the store's own first.
    pub titles: Vec<String>,
    pub summary: Option<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// GamesDB's.
    pub genres: Vec<Named>,
    pub themes: Vec<Named>,
    /// The game's Steam numbers from GamesDB, mistakes included.
    pub steam_ids: Vec<String>,
    /// Steam's number for what it is: 0 for a game, 4 for DLC.
    pub kind: Option<u32>,
    /// Steam's tags, the most voted first.
    pub tags: Vec<u32>,
    /// When it first came out.
    pub released: Option<Date>,
    /// The first day it was on Steam, early access included.
    pub on_steam: Option<Date>,
}

impl Record {
    pub(super) fn from_gamesdb(release: gamesdb::Release) -> Self {
        Self {
            titles: clean::names([release.title, release.game_title].into_iter().flatten()),
            summary: release.summary.as_deref().and_then(clean::summary),
            developers: clean::names(release.developers),
            publishers: clean::names(release.publishers),
            genres: named(release.genres),
            themes: named(release.themes),
            steam_ids: release.steam_ids,
            released: release.first_release.and_then(|day| day.parse().ok()),
            ..Self::default()
        }
    }

    /// A record from a file, which something else may have written, held to
    /// what one from a source is.
    fn checked(self) -> Self {
        Self {
            titles: clean::names(self.titles),
            summary: self.summary.as_deref().and_then(clean::plain),
            developers: clean::names(self.developers),
            publishers: clean::names(self.publishers),
            genres: named(self.genres),
            themes: named(self.themes),
            ..self
        }
    }

    /// Whether there's nothing in it to use. A title says nothing new.
    fn is_empty(&self) -> bool {
        *self
            == Self {
                titles: self.titles.clone(),
                kind: self.kind,
                ..Self::default()
            }
    }
}

/// `clean::names` for those with an id.
fn named(all: Vec<Named>) -> Vec<Named> {
    let kept = all.into_iter().filter_map(|Named { id, name }| {
        let name = clean::kept_name(name)?;
        Some(Named { id, name })
    });
    kept.take(clean::MAX_NAMES).collect()
}

/// What came back about one game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Said {
    Known(Box<Record>),
    Unknown,
    Failed(Text),
}

impl Said {
    /// A record with nothing to use is as good as none.
    pub(super) fn about(record: Record) -> Self {
        if record.is_empty() {
            Self::Unknown
        } else {
            Self::Known(Box::new(record))
        }
    }
}

/// What Steam calls a number and says it is. Kept apart from a `Record`, since
/// an answer with no more than this counts as `Said::Unknown`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Label {
    pub(super) title: Option<String>,
    pub(super) kind: Option<u32>,
}

/// What came back about one game, and its label when there was nothing else.
pub(super) struct Heard {
    pub(super) said: Said,
    pub(super) label: Option<Label>,
}

impl From<Said> for Heard {
    fn from(said: Said) -> Self {
        Self { said, label: None }
    }
}

/// The last good answer about a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoodCopy {
    pub fetched: Timestamp,
    pub record: Record,
}

/// What asking about a game has come to so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// None when no answer has had anything in it.
    pub copy: Option<GoodCopy>,
    /// How many times in a row asking has failed since an answer. With 0 and
    /// no copy, the source doesn't know the game.
    pub failures: u32,
    pub ask_again: Timestamp,
    /// The last answer had nothing in it, whatever older copy is kept. A
    /// failure since then is no answer.
    #[serde(default)]
    pub is_unknown: bool,
}

impl Saved {
    pub fn is_due(&self, now: Timestamp) -> bool {
        again::is_due(self.ask_again, self.failures, now)
    }
}

#[derive(Serialize, Deserialize)]
struct Contents {
    store: Store,
    id: String,
    language: Language,
    /// The title from an answer with nothing else in it, which makes no copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    only_title: Option<String>,
    #[serde(flatten)]
    saved: Saved,
}

pub(super) fn path(paths: &Paths, id: &StoreId, language: Language) -> PathBuf {
    let mut name = id.file_name();
    if id.store == Store::Steam {
        name = format!("{name}-{}", language.tag());
    }
    paths.details_dir().join(name + ".json")
}

/// What's in the small file at `path`, or None when it can't be read, is too
/// large, or holds something else.
pub(super) fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    read_up_to(path, FILE_LIMIT)
}

/// `read` for a file of at most `most` bytes.
pub(super) fn read_up_to<T: DeserializeOwned>(path: &Path, most: usize) -> Option<T> {
    // Opening a pipe would wait for somebody to write to it.
    if !path.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    let limit = most as u64 + 1;
    File::open(path)
        .ok()?
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > most {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Gives back why it couldn't be written.
pub(super) fn write(path: &Path, contents: &impl Serialize) -> Option<Message> {
    let bytes = serde_json::to_vec(contents).expect("text, numbers, and times are JSON");
    files::write_atomic(path, bytes)
        .err()
        .map(|error| Message::of(&error.into()))
}

/// What's saved for `id`. A file that can't be read, is too large, or is
/// about something else is the same as none. Never goes online.
pub fn load(paths: &Paths, id: &StoreId, language: Language) -> Option<Saved> {
    load_contents(paths, id, language).map(|contents| contents.saved)
}

/// What the source calls the game, in `language`. Never goes online.
pub(super) fn title(paths: &Paths, id: &StoreId, language: Language) -> Option<String> {
    let contents = load_contents(paths, id, language)?;
    let copied = contents
        .saved
        .copy
        .iter()
        .flat_map(|copy| &copy.record.titles);
    copied
        .chain(&contents.only_title)
        .find_map(|title| clean::name(title))
}

fn load_contents(paths: &Paths, id: &StoreId, language: Language) -> Option<Contents> {
    let mut contents: Contents = read(&path(paths, id, language))?;
    if let Some(copy) = &mut contents.saved.copy {
        copy.record = std::mem::take(&mut copy.record).checked();
    }
    (contents.store == id.store && contents.id == id.id && contents.language == language)
        .then_some(contents)
}

/// Saves what came back. A good copy stays through a failure and an answer
/// with nothing in it. Also gives back why it couldn't be written.
pub(super) fn keep(
    paths: &Paths,
    id: &StoreId,
    language: Language,
    heard: impl Into<Heard>,
    now: Timestamp,
) -> (Saved, Option<Message>) {
    let Heard { said, label } = heard.into();
    let (old, failed_before, was_unknown, old_title) = load_contents(paths, id, language).map_or(
        (None, 0, false, None),
        |Contents {
             saved, only_title, ..
         }| (saved.copy, saved.failures, saved.is_unknown, only_title),
    );
    let only_title = match said {
        // The copy has its own.
        Said::Known(_) => None,
        Said::Unknown | Said::Failed(_) => label.and_then(|label| label.title).or(old_title),
    };
    let is_unknown = match said {
        Said::Known(_) => false,
        Said::Unknown => true,
        Said::Failed(_) => was_unknown,
    };
    let (copy, failures, outcome) = match said {
        Said::Known(record) => {
            let copy = GoodCopy {
                fetched: now,
                record: *record,
            };
            // For when to ask again, an answer is an answer.
            (Some(copy), 0, Outcome::Unknown)
        }
        Said::Unknown => (old, 0, Outcome::Unknown),
        Said::Failed(reason) => (
            old,
            failed_before.saturating_add(1),
            Outcome::Failed(reason),
        ),
    };
    let contents = Contents {
        store: id.store,
        id: id.id.clone(),
        language,
        only_title,
        saved: Saved {
            copy,
            failures,
            ask_again: again::ask_again(&outcome, failures, now).unwrap_or(now),
            is_unknown,
        },
    };
    let unsaved = write(&path(paths, id, language), &contents);
    (contents.saved, unsaved)
}

#[cfg(test)]
mod tests;
