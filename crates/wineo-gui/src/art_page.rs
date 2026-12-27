use crate::ui::{pick_list, text_input};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use iced::widget::{column, container, image, row, scrollable, stack, text};
use iced::{Center, ContentFit, Element, Fill, Task, border};
use wineo_core::art::{self, Kind, Origin, Resolved, Source};
use wineo_core::cancel::Token;
use wineo_core::config::{self, GlobalConfig};
use wineo_core::download::Https;
use wineo_core::environment::Currency;
use wineo_core::environment::Environment;
pub(crate) use wineo_core::environment::EnvironmentIdentity;
use wineo_core::key_store::SystemKeyring;
use wineo_core::library;
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;
use wineo_core::steamgriddb::{self, Api, Game, Keyring};
use wineo_core::{art_fetch, desktop};

use crate::ends::{MIN_LEFT, ends};
use crate::flow::artwork::{
    self as flow_artwork, Match, NOT_REMOVED, NOT_STORED, Outcome, changed_message,
};
use crate::language::{Saying, tr};
use crate::task;
use crate::theme::Palette;
use crate::ui::PickListStyle;
use crate::ui::{ScrollStyle, accent_base, secondary_button};
use crate::wheel;
use crate::{art_picker, artwork};

const PAGE_WIDTH: f32 = 860.0;
/// Each kind with the size of its preview.
const KIND_ROWS: [(Kind, u32, u32); 4] = [
    (Kind::Icon, 88, 88),
    (Kind::Grid, 80, 120),
    (Kind::Hero, 160, 75),
    (Kind::Logo, 150, 65),
];

pub(crate) fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Icon => tr!("art-kind-icon"),
        Kind::Grid => tr!("art-kind-grid"),
        Kind::Hero => tr!("art-kind-hero"),
        Kind::Logo => tr!("art-kind-logo"),
    }
}

/// The kind as a selector for the messages that word it inside a sentence,
/// so each language can inflect it there.
pub(crate) fn kind_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Icon => "icon",
        Kind::Grid => "grid",
        Kind::Hero => "hero",
        Kind::Logo => "logo",
    }
}

fn kind_location(kind: Kind) -> String {
    match kind {
        Kind::Icon => tr!("art-where-icon"),
        Kind::Grid => tr!("art-where-grid"),
        Kind::Hero => tr!("art-where-hero"),
        Kind::Logo => tr!("art-where-logo"),
    }
}

type Spot = (Option<String>, Kind);

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Back,
    Find(Kind),
    /// Fills every kind the environment has no art for, from its game.
    FetchMissing,
    Picker(u64, art_picker::Event),
    UseProgress(u64, u64, Option<u64>),
    Used(u64, u64, Spot, WriteOutcome),
    CancelUse,
    /// The fill's outcome, and the notes for the kinds that came up short.
    Filled(u64, WriteOutcome, Vec<(Kind, Saying)>),
    Settings,
    Showing(Showing),
    Browse(Kind),
    Picked(u64, Spot, Result<Option<PathBuf>, Saying>),
    Path(String),
    UsePath,
    CancelPath,
    Remove(Kind),
    Wrote(u64, Spot, WriteOutcome),
    Loaded(u64, Result<Snapshot, Saying>),
    Previewed(
        u64,
        Spot,
        Result<(image::Handle, Option<(u32, u32)>), Saying>,
    ),
    GameLoaded(u64, u64, Result<Option<Game>, LookupError>),
    /// Time to retry a failed game lookup, for the same lookup and game.
    RetryLookup(u64, u64),
    Change,
    SearchText(String),
    Search,
    Searched(u64, Result<Vec<Game>, Saying>),
    PickGame(Match),
    SaveGame,
    /// The identity is the one the save upgraded to, as `WriteOutcome`'s.
    GameSaved(u64, Game, Result<(), Saying>, Option<EnvironmentIdentity>),
    CancelChange,
}

/// What stopped a game lookup, which decides whether it retries on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LookupError {
    /// No key to use: the keyring kept it back, or none is really saved.
    /// Waiting doesn't change that, and asking again could prompt again.
    NoKey,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Showing(pub(crate) Option<String>);

impl std::fmt::Display for Showing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Some(target) => f.write_str(&tr!("art-showing-target", name = target.as_str())),
            None => f.write_str(&tr!("art-showing-environment")),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct WriteOutcome {
    changed: bool,
    error: Option<Saying>,
    /// What the write's `upgrade` gave, which the page adopts. None when the
    /// write got no further than that.
    identity: Option<EnvironmentIdentity>,
}

impl WriteOutcome {
    fn failed(error: Saying) -> Self {
        Self {
            changed: false,
            error: Some(error),
            identity: None,
        }
    }

    fn failed_with(error: Saying, identity: EnvironmentIdentity) -> Self {
        Self {
            identity: Some(identity),
            ..Self::failed(error)
        }
    }

    pub(crate) fn changed(&self) -> bool {
        self.changed
    }

    pub(crate) fn identity(&self) -> Option<EnvironmentIdentity> {
        self.identity
    }
}

#[derive(Debug, Clone)]
struct RowData {
    resolved: Option<Resolved>,
    preview: Option<image::Handle>,
    dimensions: Option<(u32, u32)>,
    preview_error: Option<Saying>,
    /// The file the preview (or its error) was decoded from at load time. A
    /// reload keeps the preview only while the file still has this identity.
    stamp: Option<Stamp>,
}

/// A file's modification time and size.
type Stamp = (std::time::SystemTime, u64);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Snapshot {
    targets: Vec<String>,
    game: Option<u64>,
    rows: BTreeMap<Spot, Option<Resolved>>,
    /// Each resolved file's modification time and size, so the rescan sees
    /// art replaced under the same name.
    files: BTreeMap<Spot, Option<Stamp>>,
}

#[derive(Debug, Clone)]
struct Change {
    search: String,
    matches: Vec<Match>,
    selected: Option<Match>,
    searching: bool,
    error: Option<Saying>,
    sequence: u64,
}

pub(crate) struct Step {
    pub(crate) task: Task<Event>,
    pub(crate) changed: bool,
}

impl Step {
    fn none() -> Self {
        Self {
            task: Task::none(),
            changed: false,
        }
    }
    fn task(task: Task<Event>) -> Self {
        Self {
            task,
            changed: false,
        }
    }
}

struct Download {
    spot: Spot,
    token: Token,
    status: Saying,
}

/// A fill in flight. It has no spot, since it works on every kind of the
/// environment's own art, so it isn't a `Download` on one row.
struct Filling {
    token: Token,
    status: Saying,
}

pub(crate) struct Page {
    pub(crate) name: String,
    /// What the card shows as its title, which Change searches for.
    pub(crate) title: String,
    pub(crate) generation: u64,
    pub(crate) identity: EnvironmentIdentity,
    /// For the early checks that `identity` is still current, made on every
    /// event and download chunk. The checks that decide don't use it.
    pub(crate) identity_cache: Arc<Mutex<library::Cache>>,
    showing: Option<String>,
    targets: Vec<String>,
    game_id: Option<u64>,
    game: Option<Game>,
    looked_up: Option<u64>,
    pub(crate) lookup_sequence: u64,
    /// The wait before retrying the last failed lookup, zero after success.
    lookup_backoff: Duration,
    /// The last lookup had no key to use, so none starts until `key_ready`.
    key_refused: bool,
    /// `key_ready` came during a lookup that may have asked before it.
    key_ready: bool,
    rows: BTreeMap<Spot, RowData>,
    row_errors: BTreeMap<Spot, Saying>,
    error: Option<Saying>,
    pub(crate) loading: bool,
    pub(crate) load_sequence: u64,
    chooser_sequence: u64,
    chooser_active: bool,
    path_kind: Option<Kind>,
    path: String,
    change: Option<Change>,
    pending_find: Option<Kind>,
    /// A fill waiting for Change to pick the game it needs.
    pending_fill: bool,
    picker: Option<art_picker::Picker>,
    picker_sequence: u64,
    thumbnails: Arc<Mutex<art_picker::ThumbnailCache>>,
    download: Option<Download>,
    filling: Option<Filling>,
    /// What stopped the last fill as a whole, apart from a kind's own note.
    fill_error: Option<Saying>,
    search_sequence: u64,
    pub(crate) write_sequence: u64,
    pub(crate) writing: bool,
}

impl Page {
    #[cfg(test)]
    pub(crate) fn new(name: String, generation: u64, identity: EnvironmentIdentity) -> Self {
        Self::with_thumbnail_cache(
            name,
            generation,
            identity,
            Arc::new(Mutex::new(art_picker::ThumbnailCache::default())),
        )
    }

    pub(crate) fn with_thumbnail_cache(
        name: String,
        generation: u64,
        identity: EnvironmentIdentity,
        thumbnails: Arc<Mutex<art_picker::ThumbnailCache>>,
    ) -> Self {
        Self {
            name,
            title: String::new(),
            generation,
            identity,
            identity_cache: Arc::default(),
            showing: None,
            targets: Vec::new(),
            game_id: None,
            game: None,
            looked_up: None,
            lookup_sequence: 0,
            lookup_backoff: Duration::ZERO,
            key_refused: false,
            key_ready: false,
            rows: BTreeMap::new(),
            row_errors: BTreeMap::new(),
            error: None,
            loading: false,
            load_sequence: 0,
            chooser_sequence: 0,
            chooser_active: false,
            path_kind: None,
            path: String::new(),
            change: None,
            pending_find: None,
            pending_fill: false,
            picker: None,
            picker_sequence: 0,
            thumbnails,
            download: None,
            filling: None,
            fill_error: None,
            search_sequence: 0,
            write_sequence: 0,
            writing: false,
        }
    }

    pub(crate) fn busy(&self) -> bool {
        self.writing
    }

    /// Whether the environment is no longer the one the page opened on,
    /// through its cache. A library that can't be read doesn't say so, so
    /// the page stays and its next write reports the library.
    ///
    /// A page holding a fingerprint with a write in flight is never called
    /// replaced here: the write may have given the environment an id that
    /// an edit since doesn't change, and its own checks decide. Its result
    /// brings the id to adopt or says "changed", and `replaced_now` asks
    /// then.
    pub(crate) fn replaced(&self, paths: &Paths) -> bool {
        !self.upgrading() && self.replaced_now(paths)
    }

    /// `replaced` without waiting for a write in flight.
    pub(crate) fn replaced_now(&self, paths: &Paths) -> bool {
        currency(paths, &self.name, (self.identity, &self.identity_cache)).is_changed()
    }

    /// Whether a write in flight may bring an id for this page to adopt.
    pub(crate) fn upgrading(&self) -> bool {
        self.writing && self.identity.id().is_none()
    }

    /// Takes the identity a write upgraded to, once the app has cleared what
    /// it keyed under the old one. An edit no longer closes the page after.
    pub(crate) fn adopt(&mut self, identity: EnvironmentIdentity) {
        self.identity = identity;
    }

    #[cfg(test)]
    pub(crate) fn is_changing(&self) -> bool {
        self.change.is_some()
    }

    /// What Change's search box holds, while Change is open.
    #[cfg(test)]
    pub(crate) fn change_search(&self) -> Option<&str> {
        self.change.as_ref().map(|change| change.search.as_str())
    }

    pub(crate) fn finish_abandoned_write(&mut self, sequence: u64) {
        if self.write_sequence == sequence {
            self.writing = false;
            self.download = None;
            self.filling = None;
        }
    }

    pub(crate) fn game_label(&self, key_available: bool) -> String {
        match (self.game_id, self.game.as_ref()) {
            (Some(id), Some(game)) if key_available && game.id == id => {
                Match(game.clone()).to_string()
            }
            (Some(id), _) => id.to_string(),
            (None, _) => tr!("art-not-picked"),
        }
    }

    #[cfg(test)]
    pub(crate) fn lookup_backoff(&self) -> Duration {
        self.lookup_backoff
    }

    /// The sequence of the search Change is running.
    #[cfg(test)]
    pub(crate) fn searching(&self) -> Option<u64> {
        self.change
            .as_ref()
            .filter(|change| change.searching)
            .map(|change| change.sequence)
    }

    pub(crate) fn leave(&mut self) {
        self.load_sequence = self.load_sequence.wrapping_add(1);
        self.loading = false;
        self.lookup_sequence = self.lookup_sequence.wrapping_add(1);
        self.looked_up = None;
        self.lookup_backoff = Duration::ZERO;
        self.key_refused = false;
        self.key_ready = false;
        self.chooser_sequence = self.chooser_sequence.wrapping_add(1);
        self.chooser_active = false;
        self.path_kind = None;
        self.path.clear();
        self.search_sequence = self.search_sequence.wrapping_add(1);
        self.change = None;
        self.pending_find = None;
        self.pending_fill = false;
        self.fill_error = None;
        self.close_picker();
        // Opening the page again reloads its rows and decodes these anew.
        for row in self.rows.values_mut() {
            row.preview = None;
            row.dimensions = None;
            row.preview_error = None;
        }
    }

    pub(crate) fn load(
        &mut self,
        paths: &Paths,
        _decodes: Arc<tokio::sync::Semaphore>,
    ) -> Task<Event> {
        if self.writing {
            return Task::none();
        }
        self.load_sequence = self.load_sequence.wrapping_add(1);
        let sequence = self.load_sequence;
        self.loading = true;
        let paths = paths.clone();
        let name = self.name.clone();
        task::blocking(
            move || load_snapshot(&paths, &name),
            move |result| Event::Loaded(sequence, result),
        )
    }

    fn preview_tasks(
        &mut self,
        paths: &Paths,
        decodes: Arc<tokio::sync::Semaphore>,
    ) -> Task<Event> {
        let mut tasks = Vec::new();
        let sequence = self.load_sequence;
        for kind in Kind::ALL {
            let spot = (self.showing.clone(), kind);
            let Some(row) = self.rows.get(&spot) else {
                continue;
            };
            if row.preview.is_some() || row.preview_error.is_some() {
                continue;
            }
            let Some(resolved) = &row.resolved else {
                continue;
            };
            let path = resolved.found.path.clone();
            let cache = paths.art_cache_dir();
            let decodes = decodes.clone();
            let event_spot = spot.clone();
            tasks.push(Task::perform(
                async move {
                    let permit = decodes
                        .acquire_owned()
                        .await
                        .map_err(|error| Saying::top(&error))?;
                    tokio::task::spawn_blocking(move || {
                        let _permit = permit;
                        decode(&path, kind, &cache)
                    })
                    .await
                    .unwrap_or_else(|error| Err(Saying::top(&error)))
                },
                move |result| Event::Previewed(sequence, event_spot, result),
            ));
        }
        Task::batch(tasks)
    }

    #[cfg(test)]
    pub(crate) fn update(
        &mut self,
        paths: &Paths,
        event: Event,
        decodes: Arc<tokio::sync::Semaphore>,
    ) -> Step {
        self.update_with_key_availability(paths, event, decodes, false)
    }

    pub(crate) fn update_with_key_availability(
        &mut self,
        paths: &Paths,
        event: Event,
        decodes: Arc<tokio::sync::Semaphore>,
        key_available: bool,
    ) -> Step {
        let key_worked = self.used_key(&event);
        let mut step = self.handle(paths, event, decodes, key_available);
        if key_worked {
            let lookup = self.key_ready(paths, key_available);
            step.task = Task::batch([step.task, lookup]);
        }
        step
    }

    fn handle(
        &mut self,
        paths: &Paths,
        event: Event,
        decodes: Arc<tokio::sync::Semaphore>,
        key_available: bool,
    ) -> Step {
        match event {
            Event::Back => {
                self.close_picker();
                self.change = None;
                self.pending_find = None;
                self.pending_fill = false;
                Step::none()
            }
            Event::Find(kind) if !self.writing && key_available => {
                if self.game_id.is_some() {
                    Step::task(self.open_picker(paths, kind))
                } else {
                    self.pending_find = Some(kind);
                    self.pending_fill = false;
                    self.update_with_key_availability(paths, Event::Change, decodes, key_available)
                }
            }
            Event::FetchMissing if !self.writing && key_available => {
                if self.game_id.is_some() {
                    self.begin_fill(paths, decodes)
                } else {
                    self.pending_fill = true;
                    self.pending_find = None;
                    self.update_with_key_availability(paths, Event::Change, decodes, key_available)
                }
            }
            Event::Picker(visit, event)
                if visit == self.picker_sequence && self.picker.is_some() =>
            {
                match event {
                    art_picker::Event::Back => {
                        self.close_picker();
                        Step::none()
                    }
                    art_picker::Event::Use => self.begin_use(paths),
                    art_picker::Event::UseSelected(index) => {
                        self.picker.as_mut().unwrap().select(index);
                        self.begin_use(paths)
                    }
                    art_picker::Event::Cancel => {
                        self.cancel_use();
                        Step::none()
                    }
                    event => {
                        let task = self.picker.as_mut().unwrap().update(
                            paths,
                            self.game_id.unwrap(),
                            event,
                            decodes,
                        );
                        Step::task(task.map(move |event| Event::Picker(visit, event)))
                    }
                }
            }
            Event::CancelUse => {
                self.cancel_use();
                Step::none()
            }
            Event::Filled(sequence, result, notes)
                if self.writing && sequence == self.write_sequence =>
            {
                self.writing = false;
                self.filling = None;
                self.fill_error = result.error;
                for (kind, note) in notes {
                    self.row_errors.insert((None, kind), note);
                }
                // Reloaded even when nothing was stored, since a cancel can
                // follow a kind that was.
                Step {
                    task: self.load(paths, decodes),
                    changed: result.changed,
                }
            }
            Event::UseProgress(sequence, received, total)
                if self.writing && sequence == self.write_sequence =>
            {
                if let Some(download) = &mut self.download {
                    download.status = Saying::said(move || match total {
                        Some(total) => tr!(
                            "art-downloading-of",
                            received = crate::size::format_bytes(received),
                            total = crate::size::format_bytes(total)
                        ),
                        None => tr!(
                            "art-downloading",
                            received = crate::size::format_bytes(received)
                        ),
                    });
                }
                Step::none()
            }
            Event::Used(sequence, visit, spot, result)
                if self.writing && sequence == self.write_sequence =>
            {
                self.writing = false;
                self.download = None;
                if let Some(error) = result.error {
                    self.row_errors.insert(spot, error.clone());
                    if visit == self.picker_sequence
                        && let Some(picker) = &mut self.picker
                    {
                        picker.error = Some(error);
                    }
                }
                if result.changed {
                    if visit == self.picker_sequence {
                        self.close_picker();
                    }
                    Step {
                        task: self.load(paths, decodes),
                        changed: true,
                    }
                } else {
                    Step::none()
                }
            }
            Event::Settings => Step::none(),
            Event::Loaded(sequence, result) if sequence == self.load_sequence => {
                self.loading = false;
                match result {
                    Ok(snapshot) => {
                        self.error = None;
                        self.targets = snapshot.targets;
                        if self
                            .showing
                            .as_ref()
                            .is_some_and(|target| !self.targets.contains(target))
                        {
                            self.showing = None;
                        }
                        if self.game_id != snapshot.game {
                            self.close_picker();
                            self.game_id = snapshot.game;
                            self.game = None;
                            self.looked_up = None;
                            self.lookup_sequence = self.lookup_sequence.wrapping_add(1);
                        }
                        // A reload fires on any library change, so keep what was
                        // already decoded for files that did not change.
                        let mut old = std::mem::take(&mut self.rows);
                        let mut files = snapshot.files;
                        self.rows = snapshot
                            .rows
                            .into_iter()
                            .map(|(spot, resolved)| {
                                let stamp = files.remove(&spot).flatten();
                                let kept = old.remove(&spot).filter(|row| {
                                    stamp.is_some()
                                        && row.stamp == stamp
                                        && row.resolved.as_ref().map(|r| &r.found.path)
                                            == resolved.as_ref().map(|r| &r.found.path)
                                });
                                let (preview, dimensions, preview_error) = kept
                                    .map_or((None, None, None), |row| {
                                        (row.preview, row.dimensions, row.preview_error)
                                    });
                                (
                                    spot,
                                    RowData {
                                        resolved,
                                        preview,
                                        dimensions,
                                        preview_error,
                                        stamp,
                                    },
                                )
                            })
                            .collect();
                        let preview = self.preview_tasks(paths, decodes);
                        let game = self.lookup_game(paths, key_available);
                        Step::task(Task::batch([preview, game]))
                    }
                    Err(error) => {
                        self.error = Some(error);
                        Step::none()
                    }
                }
            }
            Event::Previewed(sequence, spot, result) if sequence == self.load_sequence => {
                if let Some(row) = self.rows.get_mut(&spot) {
                    match result {
                        Ok((preview, dimensions)) => {
                            row.preview = Some(preview);
                            row.dimensions = dimensions;
                        }
                        Err(error) => row.preview_error = Some(error),
                    }
                }
                Step::none()
            }
            Event::GameLoaded(sequence, id, result)
                if sequence == self.lookup_sequence && self.game_id == Some(id) =>
            {
                match result {
                    Ok(game) => {
                        self.lookup_backoff = Duration::ZERO;
                        if let Some(game) = game {
                            self.game = Some(game);
                        }
                        Step::none()
                    }
                    Err(LookupError::NoKey) => {
                        self.looked_up = None;
                        self.lookup_backoff = Duration::ZERO;
                        self.key_refused = !self.key_ready;
                        Step::task(self.lookup_game(paths, key_available))
                    }
                    // Page loads only come on a change now, so a failed lookup
                    // retries on its own instead of waiting for the next one.
                    Err(LookupError::Other) => {
                        self.looked_up = None;
                        self.lookup_backoff = next_backoff(self.lookup_backoff);
                        let delay = self.lookup_backoff;
                        Step::task(Task::perform(
                            async move { tokio::time::sleep(delay).await },
                            move |()| Event::RetryLookup(sequence, id),
                        ))
                    }
                }
            }
            Event::RetryLookup(sequence, id)
                if sequence == self.lookup_sequence && self.game_id == Some(id) =>
            {
                Step::task(self.lookup_game(paths, key_available))
            }
            Event::RetryLookup(..) => Step::none(),
            Event::Showing(showing) => {
                if showing.0.is_none()
                    || showing
                        .0
                        .as_ref()
                        .is_some_and(|target| self.targets.contains(target))
                {
                    self.showing = showing.0;
                    self.chooser_sequence = self.chooser_sequence.wrapping_add(1);
                    self.path_kind = None;
                    Step::task(self.preview_tasks(paths, decodes))
                } else {
                    Step::none()
                }
            }
            Event::Browse(kind) if !self.writing => {
                let Some(turn) = crate::picker::turn() else {
                    return Step::none();
                };

                self.chooser_sequence = self.chooser_sequence.wrapping_add(1);
                self.chooser_active = true;
                let sequence = self.chooser_sequence;
                let spot = (self.showing.clone(), kind);
                let event_spot = spot.clone();
                self.row_errors.remove(&spot);
                Step::task(
                    crate::picker::pick(
                        turn,
                        tr!("art-select-artwork", kind = kind_key(kind)),
                        false,
                    )
                    .map(move |result| Event::Picked(sequence, event_spot.clone(), result)),
                )
            }
            Event::Picked(sequence, spot, result)
                if !self.writing
                    && sequence == self.chooser_sequence
                    && self.chooser_active
                    && spot.0 == self.showing =>
            {
                self.chooser_active = false;
                match result {
                    Ok(Some(path)) => self.begin_manual(paths, spot, path),
                    Ok(None) => Step::none(),
                    Err(error) => {
                        self.row_errors.insert(spot.clone(), error);
                        self.path_kind = Some(spot.1);
                        self.path.clear();
                        Step::none()
                    }
                }
            }
            Event::Path(value) if self.path_kind.is_some() => {
                self.path = value;
                Step::none()
            }
            Event::UsePath if !self.writing => {
                let Some(kind) = self.path_kind else {
                    return Step::none();
                };
                let path = match paths.config_path(&self.path) {
                    Ok(path) => path,
                    Err(error) => {
                        self.row_errors
                            .insert((self.showing.clone(), kind), Saying::top(&error));
                        return Step::none();
                    }
                };
                let spot = (self.showing.clone(), kind);
                self.begin_manual(paths, spot, path)
            }
            Event::CancelPath => {
                self.path_kind = None;
                self.path.clear();
                Step::none()
            }
            Event::Remove(kind) if !self.writing => {
                let spot = (self.showing.clone(), kind);
                if self.rows.get(&spot).is_none_or(|row| {
                    row.resolved.as_ref().is_none_or(|resolved| {
                        self.showing.is_some() && resolved.origin == Origin::Environment
                    })
                }) {
                    return Step::none();
                }
                self.begin_write(paths, spot, None)
            }
            Event::Wrote(sequence, spot, result)
                if self.writing && sequence == self.write_sequence =>
            {
                self.writing = false;
                if let Some(error) = result.error {
                    self.row_errors.insert(spot, error);
                }
                if result.changed {
                    let task = self.load(paths, decodes);
                    Step {
                        task,
                        changed: true,
                    }
                } else {
                    Step::none()
                }
            }
            Event::Change if !self.writing && key_available => {
                self.search_sequence = self.search_sequence.wrapping_add(1);
                let title = self.title.trim();
                self.change = Some(Change {
                    search: if title.is_empty() { &self.name } else { title }.to_owned(),
                    matches: Vec::new(),
                    selected: None,
                    searching: false,
                    error: None,
                    sequence: self.search_sequence,
                });
                Step::none()
            }
            Event::SearchText(value) if key_available => {
                if let Some(change) = &mut self.change {
                    self.search_sequence = self.search_sequence.wrapping_add(1);
                    change.sequence = self.search_sequence;
                    change.search = value;
                    change.matches.clear();
                    change.selected = None;
                    change.searching = false;
                    change.error = None;
                }
                Step::none()
            }
            Event::Search if key_available => {
                let Some(change) = self.change.as_mut() else {
                    return Step::none();
                };
                if change.searching || change.search.trim().is_empty() {
                    return Step::none();
                }
                change.searching = true;
                change.error = None;
                let term = change.search.clone();
                let sequence = change.sequence;
                let paths = paths.clone();
                Step::task(task::blocking(
                    move || flow_artwork::search(&paths, &term),
                    move |result| Event::Searched(sequence, result),
                ))
            }
            Event::Searched(sequence, result) => {
                if let Some(change) = &mut self.change
                    && change.sequence == sequence
                {
                    change.searching = false;
                    match result {
                        Ok(games) => {
                            change.matches = games.into_iter().map(Match).collect();
                            change.selected = change.matches.first().cloned();
                            if change.matches.is_empty() {
                                change.error = Some(Saying::said(|| tr!("art-no-matches")));
                            }
                        }
                        Err(error) => change.error = Some(error),
                    }
                }
                Step::none()
            }
            Event::PickGame(game) if key_available => {
                if let Some(change) = &mut self.change {
                    change.selected = Some(game);
                }
                Step::none()
            }
            Event::SaveGame if !self.writing && key_available => {
                let Some(game) = self
                    .change
                    .as_ref()
                    .and_then(|change| change.selected.as_ref())
                    .map(|game| game.0.clone())
                else {
                    return Step::none();
                };
                self.writing = true;
                self.write_sequence = self.write_sequence.wrapping_add(1);
                self.load_sequence = self.load_sequence.wrapping_add(1);
                let sequence = self.write_sequence;
                let name = self.name.clone();
                let identity = self.identity;
                let paths = paths.clone();
                Step::task(task::blocking_value(
                    move || save_game(&paths, &name, game.id, identity),
                    move |result| {
                        let (saved, identity) = result.unwrap_or_else(|error| (Err(error), None));
                        Event::GameSaved(sequence, game.clone(), saved, identity)
                    },
                ))
            }
            Event::GameSaved(sequence, game, result, _)
                if self.writing && sequence == self.write_sequence =>
            {
                self.writing = false;
                match result {
                    Ok(()) => {
                        self.game_id = Some(game.id);
                        self.looked_up = Some(game.id);
                        self.lookup_sequence = self.lookup_sequence.wrapping_add(1);
                        self.game = Some(game);
                        self.change = None;
                        if std::mem::take(&mut self.pending_fill) {
                            // The fill reloads the rows when it is done.
                            let step = self.begin_fill(paths, decodes);
                            return Step {
                                changed: true,
                                ..step
                            };
                        }
                        let load = self.load(paths, decodes);
                        let picker = self
                            .pending_find
                            .take()
                            .map(|kind| self.open_picker(paths, kind))
                            .unwrap_or_else(Task::none);
                        Step {
                            task: Task::batch([load, picker]),
                            changed: true,
                        }
                    }
                    Err(error) => {
                        if let Some(change) = &mut self.change {
                            change.error = Some(error);
                        }
                        Step::none()
                    }
                }
            }
            Event::CancelChange if !self.writing => {
                self.change = None;
                self.pending_find = None;
                self.pending_fill = false;
                Step::none()
            }
            _ => Step::none(),
        }
    }

    pub(crate) fn has_overlay(&self) -> bool {
        self.picker.is_some() || self.change.is_some()
    }

    pub(crate) fn picker_event(&self, event: art_picker::Event) -> Option<Event> {
        self.picker
            .as_ref()
            .map(|_| Event::Picker(self.picker_sequence, event))
    }

    /// Forgets a fill waiting for Change's game, for a window that is closing:
    /// the game's save may still land, but nothing more should start then.
    pub(crate) fn drop_pending_fill(&mut self) {
        self.pending_fill = false;
    }

    #[cfg(test)]
    pub(crate) fn has_pending_fill(&self) -> bool {
        self.pending_fill
    }

    pub(crate) fn use_token(&self) -> Option<Token> {
        self.download
            .as_ref()
            .map(|download| download.token.clone())
            .or_else(|| self.filling.as_ref().map(|filling| filling.token.clone()))
    }

    fn cancel_use(&self) {
        if let Some(token) = self.use_token() {
            token.cancel();
        }
    }

    fn close_picker(&mut self) {
        if let Some(picker) = self.picker.take() {
            picker.cancel_thumbnails();
        }
        self.picker_sequence = self.picker_sequence.wrapping_add(1);
    }

    pub(crate) fn cancel_thumbnails(&self) {
        if let Some(picker) = &self.picker {
            picker.cancel_thumbnails();
        }
    }

    fn open_picker(&mut self, paths: &Paths, kind: Kind) -> Task<Event> {
        self.close_picker();
        self.path_kind = None;
        let visit = self.picker_sequence;
        let mut picker = art_picker::Picker::with_cache(kind, 0, self.thumbnails.clone());
        let task = picker.load(paths, self.game_id.unwrap());
        self.picker = Some(picker);
        task.map(move |event| Event::Picker(visit, event))
    }

    /// Fills the environment's own art, whatever the page is showing, since
    /// targets inherit it and a fill never makes an override.
    fn begin_fill(&mut self, paths: &Paths, decodes: Arc<tokio::sync::Semaphore>) -> Step {
        let Some(game) = self.game_id else {
            return Step::none();
        };
        if self.writing {
            return Step::none();
        }
        self.writing = true;
        self.write_sequence = self.write_sequence.wrapping_add(1);
        self.load_sequence = self.load_sequence.wrapping_add(1);
        let sequence = self.write_sequence;
        // The fill is of the environment's art, so that is what the page
        // shows, with every kind's note.
        let previews = if self.showing.is_some() {
            self.showing = None;
            self.chooser_sequence = self.chooser_sequence.wrapping_add(1);
            self.path_kind = None;
            self.preview_tasks(paths, decodes)
        } else {
            Task::none()
        };
        let token = Token::new();
        self.filling = Some(Filling {
            token: token.clone(),
            status: Saying::said(|| tr!("art-fetching-missing")),
        });
        self.fill_error = None;
        for kind in Kind::ALL {
            self.row_errors.remove(&(None, kind));
        }
        let game_name = self
            .game
            .as_ref()
            .filter(|known| known.id == game)
            .map_or_else(|| game.to_string(), |known| known.name.clone());
        let paths = paths.clone();
        let name = self.name.clone();
        let identity = self.identity;
        let cache = self.identity_cache.clone();
        let fill = task::blocking_value(
            move || {
                let result = (|| {
                    let key = steamgriddb::require_key(
                        &paths,
                        |key| std::env::var_os(key),
                        &SystemKeyring::steamgriddb(),
                    )
                    .map_err(|error| Saying::top(&error))?;
                    let https = Https::new().map_err(|error| Saying::top_of(&error))?;
                    Ok::<_, Saying>(fill_missing_for(
                        &paths,
                        &name,
                        (identity, &cache),
                        &Api::new(&https, &key.value),
                        (game, &game_name),
                        &token,
                    ))
                })();
                result.unwrap_or_else(|error| (WriteOutcome::failed(error), Vec::new()))
            },
            move |result| {
                let (outcome, notes) =
                    result.unwrap_or_else(|error| (WriteOutcome::failed(error), Vec::new()));
                Event::Filled(sequence, outcome, notes)
            },
        );
        Step::task(Task::batch([previews, fill]))
    }

    fn begin_use(&mut self, paths: &Paths) -> Step {
        if self.writing {
            return Step::none();
        }
        let Some(picker) = &self.picker else {
            return Step::none();
        };
        let Some(image) = picker.selected().cloned() else {
            return Step::none();
        };
        let spot = (self.showing.clone(), picker.kind);
        self.writing = true;
        self.write_sequence = self.write_sequence.wrapping_add(1);
        self.load_sequence = self.load_sequence.wrapping_add(1);
        let sequence = self.write_sequence;
        let visit = self.picker_sequence;
        let token = Token::new();
        self.download = Some(Download {
            spot: spot.clone(),
            token: token.clone(),
            status: Saying::said(|| tr!("art-downloading-start")),
        });
        self.row_errors.remove(&spot);
        self.picker.as_mut().unwrap().error = None;
        let paths = paths.clone();
        let name = self.name.clone();
        let identity = self.identity;
        let cache = self.identity_cache.clone();
        let event_spot = spot.clone();
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        let work = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let result = (|| {
                        let key = steamgriddb::require_key(
                            &paths,
                            |key| std::env::var_os(key),
                            &SystemKeyring::steamgriddb(),
                        )
                        .map_err(|error| Saying::top(&error))?;
                        let https = Https::new().map_err(|error| Saying::top_of(&error))?;
                        Ok::<_, Saying>(use_image_for(
                            &paths,
                            &name,
                            (identity, &cache),
                            &spot,
                            &Api::new(&https, &key.value),
                            &image,
                            |received, total| {
                                let _ = sender
                                    .unbounded_send(Event::UseProgress(sequence, received, total));
                            },
                            &token,
                        ))
                    })();
                    result.unwrap_or_else(WriteOutcome::failed)
                })
                .await
                .unwrap_or_else(|error| WriteOutcome::failed(Saying::top(&error)))
            },
            move |result| Event::Used(sequence, visit, event_spot, result),
        );
        Step::task(Task::batch([Task::run(receiver, |event| event), work]))
    }

    pub(crate) fn lookup_game(&mut self, paths: &Paths, key_available: bool) -> Task<Event> {
        let Some(id) = self.game_id.filter(|_| key_available) else {
            return Task::none();
        };
        if self.looked_up == Some(id) || self.key_refused {
            return Task::none();
        }
        self.looked_up = Some(id);
        self.key_ready = false;
        self.lookup_sequence = self.lookup_sequence.wrapping_add(1);
        let sequence = self.lookup_sequence;
        let paths = paths.clone();
        task::blocking_value(
            move || {
                lookup_game(
                    &paths,
                    id,
                    |key| std::env::var_os(key),
                    &SystemKeyring::steamgriddb(),
                )
            },
            move |result| {
                let result = result.unwrap_or(Err(LookupError::Other));
                Event::GameLoaded(sequence, id, result)
            },
        )
    }

    /// Whether `event` is the result of something that needed the key and got
    /// it. One the page drops doesn't count, since it may be from before the
    /// keyring stopped a lookup.
    fn used_key(&self, event: &Event) -> bool {
        match event {
            Event::Searched(sequence, Ok(_)) => self
                .change
                .as_ref()
                .is_some_and(|change| change.sequence == *sequence),
            Event::Picker(visit, art_picker::Event::Listed(sequence, Ok(_))) => {
                *visit == self.picker_sequence
                    && self
                        .picker
                        .as_ref()
                        .is_some_and(|picker| picker.list_sequence() == *sequence)
            }
            Event::Used(sequence, _, _, result) | Event::Filled(sequence, result, _) => {
                self.writing && *sequence == self.write_sequence && result.error.is_none()
            }
            _ => false,
        }
    }

    /// The keyring may give the key now: a new one was saved, or something
    /// else on the page just used it. Tries a lookup it stopped again.
    pub(crate) fn key_ready(&mut self, paths: &Paths, key_available: bool) -> Task<Event> {
        self.key_ready = true;
        if std::mem::take(&mut self.key_refused) {
            self.lookup_game(paths, key_available)
        } else {
            Task::none()
        }
    }

    fn begin_manual(&mut self, paths: &Paths, spot: Spot, path: PathBuf) -> Step {
        self.path_kind = None;
        self.path.clear();
        self.begin_write(paths, spot, Some(path))
    }

    fn begin_write(&mut self, paths: &Paths, spot: Spot, path: Option<PathBuf>) -> Step {
        if self.writing {
            return Step::none();
        }
        self.writing = true;
        self.write_sequence = self.write_sequence.wrapping_add(1);
        self.load_sequence = self.load_sequence.wrapping_add(1);
        let sequence = self.write_sequence;
        self.row_errors.remove(&spot);
        let event_spot = spot.clone();
        let paths = paths.clone();
        let name = self.name.clone();
        let identity = self.identity;
        let cache = self.identity_cache.clone();
        Step::task(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    write_art_for(&paths, &name, (identity, &cache), &spot, path.as_deref())
                })
                .await
                .unwrap_or_else(|error| WriteOutcome::failed(Saying::top(&error)))
            },
            move |result| Event::Wrote(sequence, event_spot, result),
        ))
    }

    pub(crate) fn view_with_key_availability(
        &self,
        palette: Palette,
        key_available: bool,
    ) -> Element<'_, Event> {
        if let Some(picker) = &self.picker {
            let visit = self.picker_sequence;
            return picker
                .view(
                    palette,
                    &tr!(
                        "art-picker-title",
                        kind = kind_key(picker.kind),
                        name = self.name.as_str()
                    ),
                    self.download
                        .as_ref()
                        .map(|download| download.status.whole())
                        .as_deref(),
                )
                .map(move |event| Event::Picker(visit, event));
        }
        // Each side wraps on its own so a long name or game label drops Change
        // to the next line instead of squeezing it.
        let header = ends(
            row![
                secondary_button(tr!("pages-back"), palette).on_press(Event::Back),
                text(tr!("art-title", name = self.name.as_str())).size(20),
            ]
            .spacing(16)
            .align_y(Center),
            row![
                text(tr!("art-game")).size(12).color(palette.muted),
                text(self.game_label(key_available)).size(14),
                secondary_button(tr!("art-change"), palette)
                    .on_press_maybe((key_available && !self.writing).then_some(Event::Change)),
            ]
            .spacing(16)
            .align_y(Center)
            .wrap()
            .vertical_spacing(8),
            16.0,
            MIN_LEFT,
        );
        let mut body = column![header].spacing(14);
        if !key_available {
            body = body.push(
                row![
                    text(tr!("art-needs-key")).size(12).color(palette.muted),
                    secondary_button(tr!("art-settings"), palette).on_press(Event::Settings),
                ]
                .spacing(10)
                .align_y(Center)
                .wrap()
                .vertical_spacing(8),
            );
        }
        if let Some(error) = &self.error {
            body = body.push(text(error).color(palette.danger));
        }
        if self.loading && self.rows.is_empty() {
            body = body.push(text(tr!("art-loading")).color(palette.muted));
        }
        if key_available && let Some(change) = &self.change {
            body = body.push(self.change_view(change, palette));
        } else {
            body = body.push(ends(
                self.showing_view(palette),
                self.fill_view(palette, key_available),
                16.0,
                MIN_LEFT,
            ));
            if let Some(error) = &self.fill_error {
                body = body.push(text(error).color(palette.danger));
            }
            for (kind, width, height) in KIND_ROWS {
                body = body.push(self.row_view((kind, width, height), palette, key_available));
            }
            if let Some(kind) = self.path_kind {
                body = body.push(self.path_view(kind, palette));
            }
        }
        let scroll = scrollable(
            container(body)
                .max_width(PAGE_WIDTH)
                .width(Fill)
                .padding(24)
                .center_x(Fill),
        )
        .wineo_style(palette)
        .height(Fill);
        container(wheel::scale(scroll, crate::WHEEL_STEP_SCALE))
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style::default().background(palette.background))
            .into()
    }

    /// Fetch missing, with the fill's status and Cancel before it while one
    /// runs. It wraps so the status never squeezes the button.
    fn fill_view(&self, palette: Palette, key_available: bool) -> Element<'_, Event> {
        let mut controls = row![].spacing(8).align_y(Center);
        if let Some(filling) = &self.filling {
            controls = controls.push(text(&filling.status).size(12));
            controls = controls
                .push(secondary_button(tr!("pages-cancel"), palette).on_press(Event::CancelUse));
        }
        controls
            .push(
                secondary_button(tr!("art-fetch-missing"), palette).on_press_maybe(
                    (key_available && !self.writing).then_some(Event::FetchMissing),
                ),
            )
            .wrap()
            .vertical_spacing(8)
            .into()
    }

    fn showing_view(&self, palette: Palette) -> Element<'_, Event> {
        let choices: Vec<Showing> = std::iter::once(Showing(None))
            .chain(
                self.targets
                    .iter()
                    .cloned()
                    .map(|target| Showing(Some(target))),
            )
            .collect();
        let mut controls = row![text(tr!("art-showing")).size(13).color(palette.muted)]
            .spacing(8)
            .align_y(Center);
        let wrapped = choices.len() <= 4;
        if choices.len() <= 4 {
            for choice in choices {
                let chosen = self.showing == choice.0;
                let label = choice.to_string();
                let choice_button = if chosen {
                    accent_base(label, palette.primary)
                } else {
                    secondary_button(label, palette)
                };
                controls = controls.push(choice_button.on_press(Event::Showing(choice)));
            }
        } else {
            controls = controls.push(
                pick_list(choices, Some(Showing(self.showing.clone())), Event::Showing)
                    .wineo_style(palette),
            );
        }
        // Wrapping keeps long target names from squeezing the later buttons.
        if wrapped {
            controls.wrap().vertical_spacing(8).into()
        } else {
            controls.into()
        }
    }

    fn row_view(
        &self,
        row: (Kind, u32, u32),
        palette: Palette,
        key_available: bool,
    ) -> Element<'_, Event> {
        let (kind, width, height) = row;
        let spot = (self.showing.clone(), kind);
        let row_data = self.rows.get(&spot);
        let inherited = self.inherited(kind);
        let has_override = self.has_override(kind);
        let preview: Element<'_, Event> =
            if let Some(handle) = row_data.and_then(|row| row.preview.as_ref()) {
                image(handle.clone())
                    .width(width)
                    .height(height)
                    .content_fit(ContentFit::Contain)
                    .opacity(if inherited { 0.45_f32 } else { 1.0_f32 })
                    .into()
            } else {
                container(
                    text(preview_placeholder(row_data))
                        .size(12)
                        .color(palette.muted),
                )
                .width(width)
                .height(height)
                .center(Fill)
                .into()
            };
        let preview = container(if kind == Kind::Logo {
            stack![checker(width, height, palette), preview].into()
        } else {
            preview
        })
        .width(width)
        .height(height);
        let mut details =
            column![
                text(kind_name(kind)).size(17).color(
                    palette
                        .foreground
                        .scale_alpha(if inherited { 0.55 } else { 1.0 })
                ),
                text(row_data.map_or_else(|| tr!("pages-none"), source_label))
                    .size(13)
                    .color(palette.muted),
                text(kind_location(kind)).size(12).color(palette.muted),
            ]
            .spacing(5);
        if inherited {
            details = details.push(
                text(tr!("art-from-environment"))
                    .size(12)
                    .color(palette.muted),
            );
        }
        if let Some(error) = self
            .row_errors
            .get(&spot)
            .or_else(|| row_data.and_then(|row| row.preview_error.as_ref()))
        {
            details = details.push(text(error).size(12).color(palette.danger));
        }
        if let Some(download) = &self.download
            && download.spot == spot
        {
            details = details.push(
                row![
                    text(&download.status).size(12),
                    secondary_button(tr!("pages-cancel"), palette).on_press(Event::CancelUse),
                ]
                .spacing(8)
                .wrap()
                .vertical_spacing(8),
            );
        }
        let actions = column![
            secondary_button(tr!("art-find"), palette)
                .on_press_maybe((key_available && !self.writing).then_some(Event::Find(kind))),
            secondary_button(tr!("pages-browse"), palette)
                .on_press_maybe((!self.writing).then_some(Event::Browse(kind))),
            secondary_button(
                if self.showing.is_some() && has_override {
                    tr!("art-use-environment")
                } else {
                    tr!("pages-remove")
                },
                palette
            )
            .on_press_maybe((!self.writing && has_override).then_some(Event::Remove(kind))),
        ]
        .spacing(5);
        // The text wraps under the preview and the actions drop below the
        // text, so a narrow window never leaves the text a sliver.
        container(ends(
            row![preview, details]
                .spacing(16)
                .align_y(Center)
                .wrap()
                .vertical_spacing(10),
            actions,
            16.0,
            MIN_LEFT,
        ))
        .padding(14)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(
                    palette
                        .surface
                        .scale_alpha(if inherited { 0.65 } else { 1.0 }),
                )
                .border(border::rounded(8).width(1).color(palette.border))
        })
        .into()
    }

    fn inherited(&self, kind: Kind) -> bool {
        self.showing.is_some()
            && self
                .rows
                .get(&(self.showing.clone(), kind))
                .and_then(|row| row.resolved.as_ref())
                .is_some_and(|resolved| resolved.origin == Origin::Environment)
    }

    pub(crate) fn has_override(&self, kind: Kind) -> bool {
        self.rows
            .get(&(self.showing.clone(), kind))
            .and_then(|row| row.resolved.as_ref())
            .is_some_and(|resolved| self.showing.is_none() || resolved.origin == Origin::Target)
    }

    #[cfg(test)]
    pub(crate) fn has_preview(&self, spot: &Spot) -> bool {
        self.rows.get(spot).is_some_and(|row| row.preview.is_some())
    }

    #[cfg(test)]
    pub(crate) fn has_target(&self, target: &str) -> bool {
        self.targets.iter().any(|existing| existing == target)
    }

    fn path_view(&self, kind: Kind, palette: Palette) -> Element<'_, Event> {
        container(
            column![
                text(tr!("art-enter-path", kind = kind_key(kind))).size(13),
                row![
                    text_input(&tr!("art-file-path"), &self.path)
                        .on_input(Event::Path)
                        .on_submit(Event::UsePath)
                        .width(Fill),
                    accent_base(tr!("art-use-file"), palette.primary).on_press_maybe(
                        (!self.path.is_empty() && !self.writing).then_some(Event::UsePath)
                    ),
                    secondary_button(tr!("pages-cancel"), palette).on_press(Event::CancelPath),
                ]
                .spacing(8),
            ]
            .spacing(8),
        )
        .padding(14)
        .width(Fill)
        .into()
    }

    fn change_view<'a>(&self, change: &'a Change, palette: Palette) -> Element<'a, Event> {
        let mut content = column![
            row![
                text(tr!("art-choose-game")).size(17),
                secondary_button(tr!("pages-back"), palette)
                    .on_press_maybe((!self.writing).then_some(Event::CancelChange)),
            ]
            .spacing(12)
            .align_y(Center),
            row![
                text_input(&tr!("art-search-games"), &change.search)
                    .on_input(Event::SearchText)
                    .on_submit(Event::Search)
                    .width(Fill),
                secondary_button(tr!("art-search"), palette).on_press_maybe(
                    (!change.searching && !change.search.trim().is_empty())
                        .then_some(Event::Search)
                ),
            ]
            .spacing(8),
        ]
        .spacing(10);
        if change.searching {
            content = content.push(text(tr!("art-searching")).color(palette.muted));
        }
        if !change.matches.is_empty() {
            content = content.push(text(tr!("art-game-matches")).size(13).color(palette.muted));
            content = content.push(
                pick_list(
                    change.matches.clone(),
                    change.selected.clone(),
                    Event::PickGame,
                )
                .wineo_style(palette),
            );
        }
        if let Some(error) = &change.error {
            content = content.push(text(error).color(palette.danger));
        }
        content = content.push(
            accent_base(tr!("art-use-game"), palette.primary).on_press_maybe(
                (change.selected.is_some() && !self.writing).then_some(Event::SaveGame),
            ),
        );
        container(content)
            .padding(14)
            .width(Fill)
            .style(move |_| {
                container::Style::default()
                    .background(palette.surface)
                    .border(border::rounded(8).width(1).color(palette.border))
            })
            .into()
    }
}

fn source_label(row: &RowData) -> String {
    let source = match row.resolved.as_ref() {
        Some(Resolved {
            source: Some(Source::SteamGridDb(id)),
            ..
        }) => tr!("art-source-steamgriddb", id = *id),
        Some(Resolved {
            source: Some(Source::Gog(game)),
            ..
        }) => tr!("art-source-gog", game = *game),
        Some(Resolved {
            source: Some(Source::Epic(game)),
            ..
        }) => tr!("art-source-epic", game = game.as_str()),
        Some(Resolved { .. }) => tr!("art-source-manual"),
        None => tr!("pages-none"),
    };
    match row.dimensions {
        Some((width, height)) => tr!(
            "art-source-size",
            source = source,
            width = width,
            height = height
        ),
        None => source,
    }
}

fn checker<'a>(width: u32, height: u32, palette: Palette) -> Element<'a, Event> {
    let mut rows = column![];
    let cell_width = width / 10;
    let cell_height = height / 4;
    for y in 0..4 {
        let mut cells = row![];
        for x in 0..10 {
            let color = if (x + y) % 2 == 0 {
                palette.border
            } else {
                palette.surface
            };
            cells = cells.push(
                container(iced::widget::Space::new())
                    .width(cell_width)
                    .height(cell_height)
                    .style(move |_| container::Style::default().background(color)),
            );
        }
        rows = rows.push(cells);
    }
    rows.into()
}

pub(crate) fn load_snapshot(paths: &Paths, name: &str) -> Result<Snapshot, Saying> {
    let environment = Environment::load(paths, name).map_err(|error| Saying::top(&error))?;
    let config = art::ArtConfig::load(&paths.art_dir(name)).map_err(|error| Saying::top(&error))?;
    let mut rows = BTreeMap::new();
    let targets: Vec<_> = environment.config.targets.keys().cloned().collect();
    for target in std::iter::once(None).chain(targets.iter().map(|target| Some(target.as_str()))) {
        for kind in Kind::ALL {
            let resolved = art::resolve(&paths.art_dir(name), &config, target, kind)
                .map_err(|error| Saying::top(&error))?;
            rows.insert((target.map(str::to_owned), kind), resolved);
        }
    }
    let files = rows
        .iter()
        .filter_map(|(spot, resolved)| {
            let resolved = resolved.as_ref()?;
            let stamp = fs::metadata(&resolved.found.path)
                .ok()
                .and_then(|metadata| Some((metadata.modified().ok()?, metadata.len())));
            Some((spot.clone(), stamp))
        })
        .collect();
    Ok(Snapshot {
        targets,
        game: config.game,
        rows,
        files,
    })
}

/// What a row without a decoded preview says. A failed decode must not read
/// as still loading.
fn preview_placeholder(row: Option<&RowData>) -> String {
    match row {
        Some(row) if row.preview_error.is_some() => tr!("art-cant-show"),
        Some(row) if row.resolved.is_some() => tr!("pages-loading"),
        _ => tr!("art-no-art"),
    }
}

fn decode(
    path: &Path,
    kind: Kind,
    cache: &Path,
) -> Result<(image::Handle, Option<(u32, u32)>), Saying> {
    let dimensions = if path.extension().is_some_and(|extension| extension == "svg") {
        fs::read(path)
            .ok()
            .and_then(|bytes| {
                resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default()).ok()
            })
            .map(|tree| tree.size().to_int_size())
            .map(|size| (size.width(), size.height()))
    } else {
        ::image::image_dimensions(path).ok()
    };
    let kind = match kind {
        Kind::Icon => artwork::Kind::Logo,
        Kind::Grid => artwork::Kind::Grid,
        Kind::Hero => artwork::Kind::Hero,
        Kind::Logo => artwork::Kind::Logo,
    };
    let preview =
        artwork::decode(path, kind, Some(cache)).map_err(|error| Saying::top_of(&error))?;
    Ok((preview, dimensions))
}

const FIRST_LOOKUP_RETRY: Duration = Duration::from_secs(4);
const LAST_LOOKUP_RETRY: Duration = Duration::from_secs(64);

pub(crate) fn next_backoff(previous: Duration) -> Duration {
    (previous * 2).clamp(FIRST_LOOKUP_RETRY, LAST_LOOKUP_RETRY)
}

fn lookup_game(
    paths: &Paths,
    id: u64,
    lookup: impl Fn(&str) -> Option<OsString>,
    keyring: &dyn Keyring,
) -> Result<Option<Game>, LookupError> {
    let key = steamgriddb::require_key(paths, lookup, keyring).map_err(|error| match error {
        wineo_core::Error::Keyring(_) | wineo_core::Error::NoSteamGridDbKey => LookupError::NoKey,
        _ => LookupError::Other,
    })?;
    let https = Https::new().map_err(|_| LookupError::Other)?;
    Api::new(&https, &key.value)
        .game(id)
        .map_err(|_| LookupError::Other)
}

#[cfg(test)]
pub(crate) fn canceled_use_outcome() -> WriteOutcome {
    WriteOutcome::failed("download canceled".into())
}

/// Records the environment's SteamGridDB game, refusing once the environment
/// is not the one `identity` was read from. That is checked under the art
/// lock, together with the write. Returns the identity it upgraded to.
fn save_game(
    paths: &Paths,
    name: &str,
    game: u64,
    identity: EnvironmentIdentity,
) -> (Result<(), Saying>, Option<EnvironmentIdentity>) {
    let saved_or = |error| match error {
        wineo_core::Error::ArtEnvironmentChanged(_) => {
            Saying::said(|| tr!("art-changed-before-game"))
        }
        error => Saying::top(&error),
    };
    let identity = match identity.upgrade(paths, name) {
        Ok(identity) => identity,
        Err(error) => return (Err(saved_or(error)), None),
    };
    (
        art::save_game_for(paths, name, game, identity, None).map_err(saved_or),
        Some(identity),
    )
}

#[cfg(test)]
pub(crate) fn write_art(
    paths: &Paths,
    name: &str,
    spot: &Spot,
    path: Option<&Path>,
) -> WriteOutcome {
    let Some(identity) = EnvironmentIdentity::peek(paths, name) else {
        return WriteOutcome::failed("environment no longer exists".into());
    };
    write_art_for(paths, name, (identity, &Mutex::default()), spot, path)
}

/// `write_art` with the identity a page holds, for tests that start from
/// an older one.
#[cfg(test)]
pub(crate) fn write_art_with(
    paths: &Paths,
    name: &str,
    identity: EnvironmentIdentity,
    spot: &Spot,
    path: Option<&Path>,
) -> WriteOutcome {
    write_art_for(paths, name, (identity, &Mutex::default()), spot, path)
}

/// Whether `identity` is still current, read through the page's cache. Only
/// an early check: the write's own check under the art lock decides.
fn currency(
    paths: &Paths,
    name: &str,
    (identity, cache): (EnvironmentIdentity, &Mutex<library::Cache>),
) -> Currency {
    let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
    identity.is_current_with(paths, name, &mut cache)
}

/// What an early check is about to let happen.
#[derive(Clone, Copy)]
enum Guarded {
    Store,
    Remove,
    /// The desktop entries, after an icon is already stored or removed.
    Entries,
}

impl Guarded {
    /// The message for a library that can't be read, which isn't a
    /// replacement. Artwork's is in core's words.
    fn unreadable(self, name: &str) -> Saying {
        let outcome = match self {
            Self::Store => wineo_core::error::ArtOutcome::Stored,
            Self::Remove => wineo_core::error::ArtOutcome::Removed,
            Self::Entries => return flow_artwork::entries_unreadable(name),
        };
        Saying::top(&wineo_core::Error::ArtLibraryUnreadable {
            env: name.to_owned(),
            outcome,
        })
    }
}

/// Why an early check stops `step`, or None to go on.
fn refused(
    paths: &Paths,
    name: &str,
    held: (EnvironmentIdentity, &Mutex<library::Cache>),
    step: Guarded,
) -> Option<Saying> {
    let id = held.0.id().is_some();
    match currency(paths, name, held) {
        Currency::Current => None,
        Currency::Changed => Some(match step {
            Guarded::Store => changed_message(name, id, NOT_STORED),
            Guarded::Remove => changed_message(name, id, NOT_REMOVED),
            Guarded::Entries => Saying::said(|| tr!("art-changed-before-entries")),
        }),
        Currency::LibraryUnreadable => Some(step.unreadable(name)),
    }
}

/// The desktop entries after an icon changed: reconciled while the
/// environment is current, and left alone otherwise. A replacement's say
/// `changed` if given; a library that can't be read says so, except on a
/// portable root, which has no entries.
fn entries_after_icon(
    paths: &Paths,
    name: &str,
    held: (EnvironmentIdentity, &Mutex<library::Cache>),
    changed: Option<Saying>,
) -> Option<Saying> {
    match currency(paths, name, held) {
        Currency::Current => reconcile_desktop(paths, name).err(),
        Currency::Changed => changed,
        Currency::LibraryUnreadable if desktop::supported(paths).is_ok() => {
            Some(Guarded::Entries.unreadable(name))
        }
        Currency::LibraryUnreadable => None,
    }
}

/// The page's message for an environment that changed under a write, and the
/// error's own for anything else. `id` is whether the write held an id, and
/// `outcome` what wasn't done to the art.
fn changed_or(error: &anyhow::Error, id: bool, outcome: Outcome) -> Saying {
    match error
        .chain()
        .find_map(|cause| cause.downcast_ref::<wineo_core::Error>())
    {
        Some(wineo_core::Error::ArtEnvironmentChanged(env)) => changed_message(env, id, outcome),
        _ => Saying::top_of(error),
    }
}

/// The page's identity for a write, upgraded first so a page on an
/// environment from before ids writes, and checks from then on, with the id.
/// Off the UI thread, since it may write `library.toml`. Callers check
/// first what they can, so a write that can't happen mints no id.
fn upgraded(
    paths: &Paths,
    name: &str,
    identity: EnvironmentIdentity,
    outcome: Outcome,
) -> Result<EnvironmentIdentity, WriteOutcome> {
    identity.upgrade(paths, name).map_err(|error| {
        WriteOutcome::failed(changed_or(
            &anyhow::Error::from(error),
            identity.id().is_some(),
            outcome,
        ))
    })
}

fn write_art_for(
    paths: &Paths,
    name: &str,
    held: (EnvironmentIdentity, &Mutex<library::Cache>),
    spot: &Spot,
    path: Option<&Path>,
) -> WriteOutcome {
    let (step, outcome) = if path.is_some() {
        (Guarded::Store, NOT_STORED)
    } else {
        (Guarded::Remove, NOT_REMOVED)
    };
    // What can be checked without an identity comes first.
    let checked = match path {
        Some(path) => flow_artwork::preview_with_format(path, spot.1).map(|_| ()),
        None => art::check_something_to_remove(paths, name, spot.0.as_deref(), spot.1)
            .map_err(|error| Saying::top(&error)),
    };
    if let Err(error) = checked {
        return WriteOutcome::failed(error);
    }
    let identity = match upgraded(paths, name, held.0, outcome) {
        Ok(identity) => identity,
        Err(outcome) => return outcome,
    };
    let id = identity.id().is_some();
    let held = (identity, held.1);
    if let Some(error) = refused(paths, name, held, step) {
        return WriteOutcome::failed_with(error, identity);
    }
    let result = match path {
        Some(path) => art::set_manual(paths, name, spot.0.as_deref(), spot.1, path, identity)
            .map(|_| ())
            .map_err(|error| changed_or(&error.into(), id, NOT_STORED)),
        // Checked under the art lock, with the removal.
        None => art::remove(paths, name, spot.0.as_deref(), spot.1, identity)
            .map(|_| ())
            .map_err(|error| changed_or(&error.into(), id, NOT_REMOVED)),
    };
    if let Err(error) = result {
        return WriteOutcome::failed_with(error, identity);
    }
    let error = if spot.1 == Kind::Icon {
        let changed = refused(paths, name, held, Guarded::Entries);
        entries_after_icon(paths, name, held, changed)
    } else {
        None
    };
    WriteOutcome {
        changed: true,
        error,
        identity: Some(identity),
    }
}

/// Fills every kind of the environment's art that has none from `game`, which
/// is the id and the name to word a kind's "nothing found" with. A kind's
/// own failure comes back as its note, with the whole fill's in the outcome.
fn fill_missing_for(
    paths: &Paths,
    name: &str,
    held: (EnvironmentIdentity, &Mutex<library::Cache>),
    api: &Api,
    (game, game_name): (u64, &str),
    token: &Token,
) -> (WriteOutcome, Vec<(Kind, Saying)>) {
    let failed = |outcome| (outcome, Vec::new());
    if token.is_canceled() {
        return failed(WriteOutcome::failed(Saying::top(
            &wineo_core::Error::Canceled(wineo_core::error::Work::Download),
        )));
    }
    let identity = match upgraded(paths, name, held.0, NOT_STORED) {
        Ok(identity) => identity,
        Err(outcome) => return failed(outcome),
    };
    let id = identity.id().is_some();
    let held = (identity, held.1);
    let language = steamgriddb::language(|key| std::env::var_os(key));
    let mut notes: Vec<(Kind, Saying)> = Vec::new();
    let mut error: Option<Saying> = None;
    let mut stored = false;
    let mut icon = false;
    // The game is the one the page shows, which Change just recorded or art.toml
    // already held, so nothing is recorded here and a cancel keeps what the
    // kinds before it stored.
    for kind in Kind::ALL {
        let canceled = || {
            Saying::top(&wineo_core::Error::Canceled(
                wineo_core::error::Work::Download,
            ))
        };
        let result = art_fetch::fetch_kind_for(
            paths,
            name,
            None,
            kind,
            api,
            game,
            &language,
            art_fetch::Mode::Fill,
            identity,
            token,
        );
        match result {
            Ok(art_fetch::Fetched::Stored { .. }) => {
                stored = true;
                icon |= kind == Kind::Icon;
            }
            // A kind that finished after a cancel says nothing; the cancel does.
            Ok(art_fetch::Fetched::NoneFound) if !token.is_canceled() => {
                let game = game_name.to_owned();
                let note = Saying::said(move || {
                    tr!(
                        "flow-artwork-none-found-for",
                        kind = kind_key(kind),
                        game = game.as_str()
                    )
                });
                notes.push((kind, note));
            }
            Ok(_) => {}
            Err(_) if token.is_canceled() => {
                error = Some(canceled());
                break;
            }
            Err(failure) => {
                let whole = matches!(
                    failure
                        .chain()
                        .find_map(|cause| cause.downcast_ref::<wineo_core::Error>()),
                    Some(
                        wineo_core::Error::ArtEnvironmentChanged(_)
                            | wineo_core::Error::ArtLibraryUnreadable { .. }
                    )
                );
                let message = changed_or(&failure, id, NOT_STORED);
                if whole {
                    // The same for every kind, so it's said once.
                    error = Some(message);
                    break;
                }
                notes.push((kind, message));
            }
        }
    }
    // A cancel during the last kind has no later kind to refuse it.
    if error.is_none() && token.is_canceled() {
        error = Some(Saying::top(&wineo_core::Error::Canceled(
            wineo_core::error::Work::Download,
        )));
    }
    // After a cancel too, since an icon stored before it is already in use.
    let entries = if icon {
        entries_after_icon(paths, name, held, None)
    } else {
        None
    };
    (
        WriteOutcome {
            changed: stored,
            // Both lines, since a cancel doesn't make a failed entry fine.
            error: match (error, entries) {
                (Some(error), Some(entries)) => Some(Saying::lines(vec![error, entries])),
                (error, entries) => error.or(entries),
            },
            identity: Some(identity),
        },
        notes,
    )
}

#[allow(clippy::too_many_arguments)]
fn use_image_for(
    paths: &Paths,
    name: &str,
    held: (EnvironmentIdentity, &Mutex<library::Cache>),
    spot: &Spot,
    api: &Api,
    image: &steamgriddb::Image,
    mut progress: impl FnMut(u64, Option<u64>),
    token: &Token,
) -> WriteOutcome {
    if token.is_canceled() {
        return WriteOutcome::failed(Saying::top(&wineo_core::Error::Canceled(
            wineo_core::error::Work::Download,
        )));
    }
    let identity = match upgraded(paths, name, held.0, NOT_STORED) {
        Ok(identity) => identity,
        Err(outcome) => return outcome,
    };
    let id = identity.id().is_some();
    let held = (identity, held.1);
    if let Some(error) = refused(paths, name, held, Guarded::Store) {
        return WriteOutcome::failed_with(error, identity);
    }
    // Why a check during the download canceled it, which the cancel's own
    // error would hide.
    let mut stopped = None;
    let result = art_fetch::use_image(
        paths,
        name,
        spot.0.as_deref(),
        spot.1,
        api,
        image,
        |received, total| {
            if stopped.is_none() {
                stopped = refused(paths, name, held, Guarded::Store);
                if stopped.is_some() {
                    token.cancel();
                }
            }
            progress(received, total);
        },
        token,
        identity,
    );
    if let Err(error) = result {
        let error = stopped.unwrap_or_else(|| changed_or(&error, id, NOT_STORED));
        return WriteOutcome::failed_with(error, identity);
    }
    let error = if spot.1 == Kind::Icon {
        entries_after_icon(paths, name, held, None)
    } else {
        None
    };
    WriteOutcome {
        changed: true,
        error,
        identity: Some(identity),
    }
}

fn reconcile_desktop(paths: &Paths, name: &str) -> Result<(), Saying> {
    let environment = Environment::load(paths, name).map_err(|error| Saying::top(&error))?;
    // A config that fell back to defaults isn't reported here, since the
    // checkup already lists it as `global_config_invalid`.
    let global = GlobalConfig::load_or_default(paths)
        .map_err(|error| Saying::top(&error))?
        .config;
    match &environment.config.kind {
        config::Kind::Native => desktop::reconcile_native(paths, &global, &environment),
        // Proxied environments get no entries yet.
        config::Kind::Proxied(_) => Ok(Vec::new()),
        config::Kind::Wine(wine) => {
            let runner = Runners::new(paths, &global)
                .and_then(|runners| runners.resolve(&wine.runner))
                .map_err(|error| Saying::top(&error))?;
            let prefix = environment
                .prefix(paths)
                .map_err(|error| Saying::top(&error))?;
            desktop::reconcile(paths, &global, &environment, Some(&runner), &prefix)
        }
    }
    .map(|_| ())
    .map_err(|error| Saying::top(&error))
}

#[cfg(test)]
mod tests;
