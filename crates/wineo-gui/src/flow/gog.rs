//! Import from GOG, like `wineo import gog`: every game you own, to install
//! (see `gog_install`), and the GOG games Heroic installed, to move into
//! wineo. A migration is reviewed, applied, then adds GOG's playtime and
//! art, which never fails the migration.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use iced::futures::channel::mpsc::unbounded;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{column, image, row, text};
use iced::{Center, Element, Fill, Task};
use wineo_core::art::Kind;
use wineo_core::cancel::Token;
use wineo_core::components::Component;
use wineo_core::config::GlobalConfig;
use wineo_core::download::{Https, Provider, Transport};
use wineo_core::gog::account::Session;
use wineo_core::gog::api::Client;
use wineo_core::gog::covers::{self, CoverError};
use wineo_core::gog::extras::{self, Request};
use wineo_core::gog::folder::{InstallSources, InstallState};
use wineo_core::gog::migrate::{
    self, MigrateError, Migration, Outcome, Plan, ReviewLabel, StateChange, Target,
};
use wineo_core::heroic::{HeroicGogGame, HeroicSource, gog_games};
use wineo_core::heroic_import::{self, Policy, RunnerSuggestion};
use wineo_core::key_store::{Keyring, SystemKeyring};
use wineo_core::paths::Paths;
use wineo_core::steamgriddb;
use wineo_core::text::Text as CoreText;

use super::Action;
use super::frame;
use super::gog_install::{self, Install, Leave, Offer};
use super::heroic::{self, Prerequisite};
use super::import_grid::{ImportGrid, Tile};
use super::review_card::{LABEL_WIDTH, ReviewCard};
use super::store_posters::{self, Cover, PosterLoad};
use crate::focus_button::ListRows;
use crate::language::{self, Saying, tr};
use crate::runner_label::Choice;
use crate::task;
use crate::theme::Palette;
use crate::ui::{accent_base, secondary_button};

const GRID_ID: &str = "gog-import-grid";

type Job = store_posters::Job<u64>;
type PosterSource = store_posters::Source<u64>;

/// What reaching GOG for its covers takes.
pub(super) struct Network {
    client: Client,
    transport: Box<dyn Transport>,
}

impl Network {
    fn open() -> Result<Self, Saying> {
        Ok(Self {
            client: wineo_core::gog::client_from_env().map_err(|error| Saying::top(&error))?,
            transport: Box::new(Https::new().map_err(|error| Saying::top_of(&error))?),
        })
    }
}

/// GOG's covers go by the game's id alone.
impl Cover for u64 {
    type Network = Network;

    fn cached(&self, paths: &Paths, _id: &str) -> Option<PathBuf> {
        covers::cached(paths, *self)
    }

    fn fetch(
        &self,
        paths: &Paths,
        _id: &str,
        network: &Network,
        token: &Token,
    ) -> Result<PathBuf, CoverError> {
        covers::cover(paths, &network.client, &*network.transport, *self, token)
    }

    fn discard(&self, paths: &Paths, _id: &str) {
        let _ = covers::discard(paths, *self);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Games,
    Review,
    Working,
    Finished,
    /// Installing an owned game, which `install` runs.
    Install,
}

#[derive(Debug, Clone)]
enum Standing {
    Ready(Box<Migration>),
    Already { environment: String },
    Failed(Saying),
}

#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    source: HeroicSource,
    game: HeroicGogGame,
    standing: Standing,
    /// Which Heroic the game is read from, when another config that lists
    /// it was set aside.
    heroic: Option<CoreText>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Listing {
    games: Vec<Candidate>,
    /// Heroic records that couldn't be used, as sentences.
    issues: Vec<Saying>,
    /// The owned games Heroic doesn't have, by what wineo has of them.
    owned: Vec<Owned>,
    /// Why the owned games aren't all listed, like being logged out.
    owned_note: Option<Saying>,
}

/// An owned game, and what wineo has of it, like `import gog --list` says.
#[derive(Debug, Clone)]
pub(crate) struct Owned {
    offer: Offer,
    state: OwnedState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum OwnedState {
    NotInstalled,
    /// Its install stopped; installing again finishes it.
    Unfinished,
    /// Installed by wineo, as this environment.
    Installed(String),
    /// Migrated from Heroic, as this environment.
    Imported(String),
}

/// One tile of the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Heroic(usize),
    Owned(usize),
}

/// One game ready to review: its migration, with a runner planned for a new
/// Windows environment when one could be.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    source: HeroicSource,
    heroic: Option<CoreText>,
    migration: Box<Migration>,
    runners: Vec<Choice>,
    runner: String,
    suggestion: Option<RunnerSuggestion>,
    missing_build: Option<(Component, Option<String>)>,
    /// Why it can't be migrated as it stands.
    blocking: Option<Saying>,
}

impl Prepared {
    fn ready(&self) -> bool {
        self.blocking.is_none()
            && self.missing_build.is_none()
            && self.migration.environment().is_some()
    }
}

/// What a migration did, for the finish page.
#[derive(Debug, Clone, Default)]
pub(crate) struct Report {
    lines: Vec<Saying>,
    warnings: Vec<Saying>,
    environment: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Back,
    Discard,
    KeepEditing,
    Listed(u64, Result<Listing, Saying>),
    Pick(usize),
    Prepared(u64, Result<Box<Prepared>, Saying>),
    Runner(String),
    CopyRunner,
    DownloadRunner,
    DownloadBuild(Component, Option<String>),
    PrerequisiteFinished(u64, Result<String, Saying>),
    Migrate,
    Cancel,
    Force,
    Progress(u64, Saying),
    Finished(u64, Result<Report, Saying>),
    BackToLibrary,
    /// Opens the install of the owned game at this index.
    Install(usize),
    /// An install's event, with the instance it belongs to, so a reply to
    /// a review that was left can't reach the next one.
    Installing(u64, Box<gog_install::Event>),
    /// A decoded poster, with the load it belongs to and the id of its tile.
    Poster(u64, String, Result<image::Handle, Saying>),
    /// The poster worker of this load has stopped, with or without a poster
    /// for every game it was given.
    PostersEnded(u64),
    /// The delay before the art progress bar shows has passed.
    ProgressDue(u64),
}

pub(crate) struct Page {
    paths: Paths,
    step: Step,
    generation: u64,
    listing: Option<Listing>,
    picked: Option<usize>,
    prepared: Option<Prepared>,
    report: Option<Report>,
    token: Option<Token>,
    status: Saying,
    error: Option<Saying>,
    notes: Vec<Saying>,
    leave_prompt: bool,
    action: Option<Action>,
    install: Option<Box<Install>>,
    /// Which opened review `install` is; each one gets a new number.
    install_instance: u64,
    /// The environment whose interrupted install this page was opened to
    /// finish from the library, which it returns to instead of the grid.
    finishing: Option<String>,
    /// Its focus is the tile the keyboard is on, in grid order. Nothing is
    /// picked here, since a tile opens its game.
    grid: ImportGrid<Event>,
    posters: PosterLoad,
}

impl Page {
    pub(crate) fn new(paths: Paths) -> (Self, Task<Event>) {
        let mut page = Self::blank(paths);
        let task = page.list();
        (page, task)
    }

    /// Opens the install page for `offer`, whose environment's install
    /// stopped, without the grid of games: the library's Finish install
    /// does.
    pub(crate) fn finish_install(paths: Paths, offer: Offer) -> (Self, Task<Event>) {
        let mut page = Self::blank(paths);
        page.finishing = offer.unfinished.clone();
        let (install, task) = Install::new(page.paths.clone(), offer);
        page.install = Some(Box::new(install));
        page.install_instance = 1;
        page.step = Step::Install;
        let instance = page.install_instance;
        let task = task.map(move |event| Event::Installing(instance, Box::new(event)));
        (page, task)
    }

    /// The environment this page finishes the install of, when opened from
    /// the library for that.
    #[cfg(test)]
    pub(super) fn finishing_name(&self) -> Option<&str> {
        self.finishing.as_deref()
    }

    fn blank(paths: Paths) -> Self {
        Self {
            paths,
            step: Step::Games,
            generation: 0,
            listing: None,
            picked: None,
            prepared: None,
            report: None,
            token: None,
            status: Saying::default(),
            error: None,
            notes: Vec::new(),
            leave_prompt: false,
            action: None,
            install: None,
            install_instance: 0,
            finishing: None,
            grid: ImportGrid::new(GRID_ID, Event::ProgressDue, store_posters::next_load()),
            posters: PosterLoad::default(),
        }
    }

    fn next_generation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    pub(crate) fn busy(&self) -> bool {
        self.token.is_some() || self.install.as_ref().is_some_and(|install| install.busy())
    }

    /// The install's program list, while the install step shows.
    pub(crate) fn rows(&self) -> Option<ListRows> {
        match (self.step, &self.install) {
            (Step::Install, Some(install)) => install.rows(),
            _ => None,
        }
    }

    /// A listing, preparation, migration, or install is running.
    pub(crate) fn waiting(&self) -> bool {
        !self.status.is_empty()
            || self
                .install
                .as_ref()
                .is_some_and(|install| install.waiting())
    }

    pub(crate) fn cancel(&mut self, force: bool) {
        if let Some(install) = &mut self.install {
            install.cancel(force);
            return;
        }
        if let Some(token) = &self.token {
            self.status = frame::request_stop(token, force);
        }
    }

    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.action.take()
    }

    pub(crate) fn submit(&mut self) -> Task<Event> {
        if let Some(install) = &mut self.install {
            let task = install.submit();
            return self.installing(task);
        }
        if self.busy() || self.waiting() {
            return Task::none();
        }
        match self.step {
            Step::Review => self.start(),
            Step::Finished => self.update(Event::BackToLibrary),
            Step::Games => self.open_focused(),
            Step::Working | Step::Install => Task::none(),
        }
    }

    pub(crate) fn back(&mut self) -> Task<Event> {
        // Esc answers the discard prompt like Keep editing. This runs before the
        // resets below so only the prompt changes.
        if self.leave_prompt {
            return self.update(Event::KeepEditing);
        }
        if let Some(install) = &mut self.install {
            let task = install.back();
            return self.installing(task);
        }
        if self.busy() {
            return Task::none();
        }
        // A reply to what this step started must not reopen it.
        self.next_generation();
        self.status.clear();
        self.error = None;
        match self.step {
            // A game was picked, so there is a draft to lose.
            Step::Games if self.picked.is_some() => self.leave_prompt = true,
            Step::Games => self.action = Some(Action::Choose),
            Step::Review => {
                self.notes.clear();
                self.step = Step::Games;
            }
            Step::Working | Step::Install => {}
            Step::Finished => self.exit(),
        }
        if self.step == Step::Games && self.action.is_none() && self.listing.is_some() {
            // The posters still loading belong to a load that is now stale,
            // so pick up the ones not yet decoded under a new one.
            self.load_posters()
        } else {
            self.posters.stop(&mut self.grid);
            Task::none()
        }
    }

    /// Wraps the install's task, and follows where it leaves to.
    fn installing(&mut self, task: Task<gog_install::Event>) -> Task<Event> {
        let leave = self
            .install
            .as_mut()
            .and_then(|install| install.take_leave());
        match leave {
            Some(Leave::Games) if self.finishing.is_some() => {
                self.action = Some(Action::Library {
                    name: self.finishing.clone(),
                    launch: false,
                });
            }
            Some(Leave::Games) => {
                self.install = None;
                self.step = Step::Games;
                self.error = None;
                // What it may have changed shows in the grid.
                return self.list();
            }
            Some(Leave::Library(name)) => {
                self.action = Some(Action::Library {
                    name,
                    launch: false,
                });
            }
            None => {}
        }
        let instance = self.install_instance;
        task.map(move |event| Event::Installing(instance, Box::new(event)))
    }

    /// The grid's tiles in order: every game, by title.
    fn entries(listing: &Listing) -> Vec<Entry> {
        let mut entries: Vec<(String, Entry)> = listing
            .games
            .iter()
            .enumerate()
            .map(|(index, candidate)| (candidate.game.title.to_lowercase(), Entry::Heroic(index)))
            .chain(
                listing
                    .owned
                    .iter()
                    .enumerate()
                    .map(|(index, owned)| (owned.offer.title.to_lowercase(), Entry::Owned(index))),
            )
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries.into_iter().map(|(_, entry)| entry).collect()
    }

    fn open(&mut self, entry: Entry) -> Task<Event> {
        match entry {
            Entry::Heroic(index) => self.update(Event::Pick(index)),
            Entry::Owned(index) => self.update(Event::Install(index)),
        }
    }

    fn open_focused(&mut self) -> Task<Event> {
        let entry = self
            .listing
            .as_ref()
            .zip(self.grid.focus)
            .and_then(|(listing, focus)| Self::entries(listing).get(focus).copied());
        match entry {
            Some(entry) => self.open(entry),
            None => Task::none(),
        }
    }

    /// Arrow keys move between tiles, and Enter or Space opens one.
    pub(crate) fn key(
        &mut self,
        key: &Key,
        _modifiers: keyboard::Modifiers,
        width: f32,
    ) -> Option<Task<Event>> {
        if self.step != Step::Games || self.waiting() || self.leave_prompt {
            return None;
        }
        let count = Self::entries(self.listing.as_ref()?).len();
        if let Some(task) = self.grid.arrow(key, width, count) {
            return Some(task);
        }
        match key.as_ref() {
            Key::Named(Named::Space | Named::Enter) | Key::Character(" ") => {
                Some(self.open_focused())
            }
            _ => None,
        }
    }

    fn exit(&mut self) {
        self.action = Some(Action::Library {
            name: self
                .report
                .as_ref()
                .and_then(|report| report.environment.clone()),
            launch: false,
        });
    }

    fn list(&mut self) -> Task<Event> {
        self.step = Step::Games;
        self.listing = None;
        self.posters.found.clear();
        self.posters.stop(&mut self.grid);
        self.status = Saying::said(|| tr!("gog-reading"));
        let generation = self.next_generation();
        let paths = self.paths.clone();
        task::blocking(
            move || load_listing(&paths),
            move |result| Event::Listed(generation, result),
        )
    }

    /// Loads the posters the listing has none of yet.
    fn load_posters(&mut self) -> Task<Event> {
        let jobs = self.poster_jobs();
        self.posters.start(
            &mut self.grid,
            &self.paths,
            jobs,
            Network::open,
            Event::Poster,
            Event::PostersEnded,
        )
    }

    /// A poster to load for every tile that has none yet, in grid order. A
    /// game wineo has uses the art it stored; the others use GOG's cover.
    fn poster_jobs(&self) -> Vec<Job> {
        let Some(listing) = &self.listing else {
            return Vec::new();
        };
        Self::entries(listing)
            .into_iter()
            .filter_map(|entry| {
                let (id, source) = match entry {
                    Entry::Heroic(index) => {
                        let candidate = &listing.games[index];
                        let id = candidate.game.id.clone();
                        let source = match &candidate.standing {
                            Standing::Already { environment } => {
                                PosterSource::Stored(environment.clone())
                            }
                            Standing::Ready(_) | Standing::Failed(_) => {
                                PosterSource::Cover(id.parse().ok()?)
                            }
                        };
                        (id, source)
                    }
                    Entry::Owned(index) => {
                        let owned = &listing.owned[index];
                        let source = match &owned.state {
                            OwnedState::Installed(name) | OwnedState::Imported(name) => {
                                PosterSource::Stored(name.clone())
                            }
                            OwnedState::NotInstalled | OwnedState::Unfinished => {
                                PosterSource::Cover(owned.offer.gog_id)
                            }
                        };
                        (owned.offer.gog_id.to_string(), source)
                    }
                };
                (!self.posters.found.contains_key(&id)).then_some(Job { id, source })
            })
            .collect()
    }

    fn prepare(&mut self, runner: Option<String>) -> Task<Event> {
        let Some(candidate) = self
            .picked
            .and_then(|index| self.listing.as_ref()?.games.get(index))
        else {
            return Task::none();
        };
        let Standing::Ready(migration) = &candidate.standing else {
            return Task::none();
        };
        let source = candidate.source.clone();
        let heroic = candidate.heroic.clone();
        let migration = migration.clone();
        self.error = None;
        let title = candidate.game.title.clone();
        self.status = Saying::said(move || tr!("gog-checking", title = title.as_str()));
        let generation = self.next_generation();
        let paths = self.paths.clone();
        task::blocking(
            move || prepare(&paths, source, heroic, migration, runner).map(Box::new),
            move |result| Event::Prepared(generation, result),
        )
    }

    fn prerequisite(&mut self, operation: Prerequisite) -> Task<Event> {
        let token = Token::new();
        self.token = Some(token.clone());
        self.status = operation.label();
        self.error = None;
        self.step = Step::Working;
        let generation = self.next_generation();
        let paths = self.paths.clone();
        let (sender, receiver) = unbounded();
        let work = task::blocking(
            move || {
                heroic::install_prerequisite(&paths, operation, &token, &|line| {
                    let _ = sender.unbounded_send(Event::Progress(generation, line));
                })
            },
            move |result| Event::PrerequisiteFinished(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn start(&mut self) -> Task<Event> {
        let Some(prepared) = self.prepared.clone() else {
            return Task::none();
        };
        if self.busy() || self.waiting() || !prepared.ready() {
            return Task::none();
        }
        let token = Token::new();
        self.token = Some(token.clone());
        self.step = Step::Working;
        self.error = None;
        let title = prepared.migration.game().title.clone();
        self.status = Saying::said(move || tr!("gog-migrating", title = title.as_str()));
        let generation = self.next_generation();
        let paths = self.paths.clone();
        let (sender, receiver) = unbounded();
        let work = task::blocking(
            move || {
                run(
                    &paths,
                    &prepared,
                    &token,
                    |line| {
                        let _ = sender.unbounded_send(Event::Progress(generation, line));
                    },
                    import_extras,
                )
            },
            move |result| Event::Finished(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    pub(crate) fn update(&mut self, event: Event) -> Task<Event> {
        match event {
            Event::Installing(instance, event) => match &mut self.install {
                Some(install) if instance == self.install_instance => {
                    let task = install.update(*event);
                    self.installing(task)
                }
                _ => Task::none(),
            },
            Event::Install(index) if self.step == Step::Games && !self.waiting() => {
                let Some(owned) = self
                    .listing
                    .as_ref()
                    .and_then(|listing| listing.owned.get(index))
                else {
                    return Task::none();
                };
                if !matches!(
                    owned.state,
                    OwnedState::NotInstalled | OwnedState::Unfinished
                ) {
                    return Task::none();
                }
                self.leave_prompt = false;
                self.error = None;
                self.notes.clear();
                let (install, task) = Install::new(self.paths.clone(), owned.offer.clone());
                self.install = Some(Box::new(install));
                self.install_instance = self.install_instance.wrapping_add(1);
                self.step = Step::Install;
                let instance = self.install_instance;
                task.map(move |event| Event::Installing(instance, Box::new(event)))
            }
            Event::Back => self.back(),
            Event::Discard => {
                self.leave_prompt = false;
                self.action = Some(Action::Choose);
                Task::none()
            }
            Event::KeepEditing => {
                self.leave_prompt = false;
                Task::none()
            }
            Event::Listed(generation, result) if generation == self.generation => {
                self.status.clear();
                match result {
                    Ok(listing) => {
                        self.listing = Some(listing);
                        return self.load_posters();
                    }
                    Err(error) => self.error = Some(error),
                }
                Task::none()
            }
            Event::Poster(generation, id, result) if generation == self.grid.poster_generation => {
                self.grid.progress.finish_one();
                self.posters.found.insert(id, result.ok());
                Task::none()
            }
            Event::PostersEnded(generation) if generation == self.grid.poster_generation => {
                self.grid.progress.finish_all();
                Task::none()
            }
            Event::ProgressDue(generation) => {
                self.grid.progress.reveal(generation);
                Task::none()
            }
            Event::Pick(index) if self.step == Step::Games && !self.waiting() => {
                let ready = self
                    .listing
                    .as_ref()
                    .and_then(|listing| listing.games.get(index))
                    .is_some_and(|game| matches!(game.standing, Standing::Ready(_)));
                if !ready {
                    return Task::none();
                }
                self.leave_prompt = false;
                self.picked = Some(index);
                self.grid.focus_visible = false;
                self.grid.focus = self.listing.as_ref().and_then(|listing| {
                    Self::entries(listing)
                        .iter()
                        .position(|entry| *entry == Entry::Heroic(index))
                });
                self.prepared = None;
                self.notes.clear();
                self.prepare(None)
            }
            Event::Prepared(generation, result) if generation == self.generation => {
                self.status.clear();
                match result {
                    Ok(prepared) => {
                        self.prepared = Some(*prepared);
                        self.step = Step::Review;
                    }
                    Err(error) => self.error = Some(error),
                }
                Task::none()
            }
            Event::Runner(name) if self.step == Step::Review && !self.waiting() => {
                self.prepare(Some(name))
            }
            Event::CopyRunner if self.step == Step::Review && !self.waiting() => {
                let Some(Prepared {
                    suggestion: Some(RunnerSuggestion::Copy(copy)),
                    ..
                }) = &self.prepared
                else {
                    return Task::none();
                };
                self.prerequisite(Prerequisite::CopyRunner(copy.clone()))
            }
            Event::DownloadRunner if self.step == Step::Review && !self.waiting() => {
                self.prerequisite(Prerequisite::Download(Provider::GeProton, None))
            }
            Event::DownloadBuild(component, version)
                if self.step == Step::Review && !self.waiting() =>
            {
                let provider = match component {
                    Component::Dxvk => Provider::Dxvk,
                    Component::Vkd3d => Provider::Vkd3d,
                };
                self.prerequisite(Prerequisite::Download(provider, version))
            }
            Event::PrerequisiteFinished(generation, result) if generation == self.generation => {
                self.token = None;
                self.status.clear();
                self.step = Step::Review;
                match result {
                    Ok(name) => {
                        self.notes.push({
                            let name = name.clone();
                            Saying::said(move || {
                                tr!("flows-prerequisite-installed", name = name.as_str())
                            })
                        });
                        // A copied or first runner becomes the pick; a build
                        // leaves the runner as it was.
                        let runner = self.prepared.as_ref().and_then(|prepared| {
                            (prepared.runner.is_empty()
                                || matches!(prepared.suggestion, Some(RunnerSuggestion::Copy(_))))
                            .then(|| name.clone())
                            .or_else(|| {
                                (!prepared.runner.is_empty()).then(|| prepared.runner.clone())
                            })
                        });
                        self.prepare(runner)
                    }
                    Err(error) => {
                        self.error = Some(error);
                        Task::none()
                    }
                }
            }
            Event::Migrate if self.step == Step::Review => self.start(),
            Event::Cancel if self.step == Step::Working => {
                self.cancel(false);
                Task::none()
            }
            Event::Force if self.step == Step::Working => {
                self.cancel(true);
                Task::none()
            }
            Event::Progress(generation, line)
                if generation == self.generation && self.step == Step::Working =>
            {
                if !self.token.as_ref().is_some_and(Token::is_canceled) {
                    self.status = line;
                }
                Task::none()
            }
            Event::Finished(generation, result) if generation == self.generation => {
                self.token = None;
                self.status.clear();
                match result {
                    Ok(report) => {
                        self.report = Some(report);
                        self.step = Step::Finished;
                    }
                    Err(error) => {
                        // Nothing changed, so the review is still there to
                        // go back to.
                        self.error = Some(error);
                        self.step = Step::Review;
                    }
                }
                Task::none()
            }
            Event::BackToLibrary if self.step == Step::Finished => {
                self.exit();
                Task::none()
            }
            _ => Task::none(),
        }
    }

    #[cfg(test)]
    pub(crate) fn view(&self, palette: Palette) -> Element<'_, Event> {
        self.view_at(palette, 900.0)
    }

    /// `width` is the dialog's, which sets how many tiles fit across.
    pub(crate) fn view_at(&self, palette: Palette, width: f32) -> Element<'_, Event> {
        let finished = self.step == Step::Finished
            || self
                .install
                .as_ref()
                .is_some_and(|install| install.finished());
        let back = secondary_button(tr!("flows-back"), palette)
            .on_press_maybe((!self.busy() && !finished).then_some(Event::Back));
        let mut page = column![]
            .spacing(12)
            .max_width(frame::PAGE_MAX_WIDTH)
            .height(Fill);
        if let (Step::Install, Some(install)) = (self.step, &self.install) {
            let (body, footer) = install.view(column![].spacing(14).width(Fill), palette);
            let instance = self.install_instance;
            let body =
                Element::from(body).map(move |event| Event::Installing(instance, Box::new(event)));
            page = page
                .push(row![back].align_y(Center))
                .push(frame::scroll_body(body, None, palette));
            if let Some(footer) = footer {
                page = page.push(frame::pinned(
                    footer.map(move |event| Event::Installing(instance, Box::new(event))),
                    palette,
                ));
            }
            return frame::page_frame(page);
        }
        let title = match self.step {
            Step::Games => tr!("gog-title-games"),
            Step::Review => tr!("gog-title-review"),
            Step::Working => tr!("gog-title-working"),
            Step::Finished => tr!("gog-title-finished"),
            Step::Install => tr!("gog-title-install"),
        };
        let mut body = column![crate::ui::page_title(title, palette)]
            .spacing(14)
            .width(Fill);
        if !self.status.is_empty() {
            body = body.push(frame::status_row(&self.status, palette));
        }
        if let Some(error) = &self.error {
            body = body.push(text(error).color(palette.danger));
        }
        for note in &self.notes {
            body = body.push(text(note).size(13).color(palette.muted));
        }
        match self.step {
            Step::Games => {}
            Step::Review => body = self.review_view(body, palette),
            Step::Working | Step::Install => {}
            Step::Finished => {
                if let Some(report) = &self.report {
                    for line in &report.lines {
                        body = body.push(text(line));
                    }
                    for warning in &report.warnings {
                        body = body.push(text(warning).size(13).color(palette.warning));
                    }
                }
            }
        }
        if self.leave_prompt {
            page = page.push(text(tr!("gog-discard-ask"))).push(
                row![
                    secondary_button(tr!("flows-keep-editing"), palette)
                        .on_press(Event::KeepEditing),
                    secondary_button(tr!("flows-discard"), palette).on_press(Event::Discard)
                ]
                .spacing(12),
            );
        }
        page = page.push(row![back].align_y(Center));
        // The title and notes scroll with the tiles, like the other import
        // grids.
        page = if self.step == Step::Games {
            page.push(self.games_view(body, palette, width))
        } else {
            page.push(frame::scroll_body(body, None, palette))
        };
        let footer: Option<Element<'_, Event>> = match self.step {
            Step::Review => self.prepared.as_ref().map(|prepared| {
                accent_base(tr!("gog-migrate"), palette.primary)
                    .on_press_maybe((prepared.ready() && !self.waiting()).then_some(Event::Migrate))
                    .into()
            }),
            Step::Working => self.token.as_ref().map(|token| {
                frame::cancel_button(token, Event::Cancel, Event::Force, palette).into()
            }),
            Step::Finished => Some(
                secondary_button(tr!("flows-back-to-library"), palette)
                    .on_press(Event::BackToLibrary)
                    .into(),
            ),
            // Only while the art is still being prepared, so the grid keeps
            // its room otherwise.
            Step::Games => self.grid.progress_bar(palette),
            Step::Install => None,
        };
        if let Some(footer) = footer {
            page = page.push(frame::pinned(footer, palette));
        }
        frame::page_frame(page)
    }

    fn games_view<'a>(
        &'a self,
        mut body: iced::widget::Column<'a, Event>,
        palette: Palette,
        width: f32,
    ) -> Element<'a, Event> {
        let Some(listing) = &self.listing else {
            return frame::scroll_body(body, None, palette);
        };
        for issue in &listing.issues {
            body = body.push(text(issue).size(13).color(palette.warning));
        }
        if let Some(note) = &listing.owned_note {
            body = body.push(text(note).size(13).color(palette.muted));
        }
        let entries = Self::entries(listing);
        if entries.is_empty() {
            let empty = if listing.owned_note.is_some() {
                tr!("gog-empty-heroic")
            } else {
                tr!("gog-empty-owned")
            };
            return frame::scroll_body(body.push(text(empty).color(palette.muted)), None, palette);
        }
        let tiles = entries.iter().enumerate().map(|(position, entry)| {
            let (id, title, reason, note, event) = match *entry {
                Entry::Heroic(index) => {
                    let candidate = &listing.games[index];
                    let (reason, note) = match &candidate.standing {
                        Standing::Ready(_) => (None, Some(tr!("gog-tile-in-heroic"))),
                        Standing::Already { environment } => (
                            Some(tr!("gog-tile-migrated", name = environment.as_str())),
                            None,
                        ),
                        Standing::Failed(reason) => (Some(reason.whole()), None),
                    };
                    (
                        candidate.game.id.clone(),
                        candidate.game.title.as_str(),
                        reason,
                        note,
                        Event::Pick(index),
                    )
                }
                Entry::Owned(index) => {
                    let owned = &listing.owned[index];
                    let (reason, note) = match &owned.state {
                        OwnedState::NotInstalled => (None, Some(tr!("gog-tile-not-installed"))),
                        OwnedState::Unfinished => (None, Some(tr!("gog-tile-unfinished"))),
                        OwnedState::Installed(name) => {
                            (Some(tr!("gog-tile-installed", name = name.as_str())), None)
                        }
                        OwnedState::Imported(name) => {
                            (Some(tr!("gog-tile-migrated", name = name.as_str())), None)
                        }
                    };
                    (
                        owned.offer.gog_id.to_string(),
                        owned.offer.title.as_str(),
                        reason,
                        note,
                        Event::Install(index),
                    )
                }
            };
            (
                Tile {
                    title,
                    poster: self.posters.get(&id),
                    reason: reason.map(Saying::plain),
                    note: note.map(Saying::plain),
                    chosen: false,
                    focus_ring: self.grid.focus_ring(position),
                    // Nearly every game here isn't installed, so
                    // dimming those like the library would wash out
                    // the whole grid.
                    dimmed: false,
                },
                event,
            )
        });
        self.grid.view(body.into(), tiles, width, palette)
    }

    fn review_view<'a>(
        &'a self,
        mut body: iced::widget::Column<'a, Event>,
        palette: Palette,
    ) -> iced::widget::Column<'a, Event> {
        let Some(prepared) = &self.prepared else {
            return body;
        };
        let mut card = ReviewCard::new(LABEL_WIDTH, palette);
        card.heading(&prepared.migration.game().title);
        for (label, value) in review_rows(&prepared.migration, prepared.heroic.as_ref()) {
            card.shown(label, value);
        }
        if matches!(prepared.migration.target(), Target::Windows { .. }) {
            let runner = Some(prepared.runner.as_str()).filter(|runner| !runner.is_empty());
            card.runner(&prepared.runners, runner, Event::Runner);
        }
        body = body.push(card.view());
        match &prepared.suggestion {
            Some(RunnerSuggestion::Copy(copy)) => {
                body = body.push(
                    text(tr!(
                        "flows-heroic-has-runner",
                        name = copy.name.as_str(),
                        path = copy.source.display().to_string()
                    ))
                    .color(palette.muted),
                );
                body = body.push(
                    secondary_button(tr!("flows-copy-heroic-runner"), palette)
                        .on_press_maybe((!self.waiting()).then_some(Event::CopyRunner)),
                );
            }
            Some(RunnerSuggestion::Choose {
                proton,
                copy_blocked,
            }) if prepared.runner.is_empty() => {
                body = body.push(
                    text(if *proton {
                        tr!("flows-choose-proton")
                    } else {
                        tr!("flows-choose-wine")
                    })
                    .color(palette.muted),
                );
                if let Some(reason) = copy_blocked {
                    body = body.push(
                        text(tr!(
                            "flows-heroic-copy-blocked",
                            reason = language::message(reason).whole()
                        ))
                        .color(palette.warning),
                    );
                }
            }
            _ => {}
        }
        if matches!(prepared.migration.target(), Target::Windows { .. })
            && prepared.runner.is_empty()
        {
            body = body.push(
                secondary_button(tr!("flows-download-ge-proton"), palette)
                    .on_press_maybe((!self.waiting()).then_some(Event::DownloadRunner)),
            );
        }
        if let Some(plan) = windows_plan(&prepared.migration) {
            for warning in heroic::review_warnings(&plan.warnings()) {
                body = body.push(text(warning).size(13).color(palette.warning));
            }
        }
        if let Some((component, version)) = &prepared.missing_build {
            body = body.push(
                text(tr!("gog-build-missing", name = component.label()))
                    .size(13)
                    .color(palette.warning),
            );
            body = body.push(
                secondary_button(
                    tr!("flows-download-build", name = component.label()),
                    palette,
                )
                .on_press_maybe(
                    (!self.waiting()).then(|| Event::DownloadBuild(*component, version.clone())),
                ),
            );
        }
        if let Some(blocking) = &prepared.blocking {
            body = body.push(text(blocking).color(palette.danger));
        }
        body
    }
}

fn windows_plan(migration: &Migration) -> Option<&heroic_import::GamePlan> {
    match migration.target() {
        Target::Windows { plan, .. } => plan.as_ref(),
        _ => None,
    }
}

/// The review's rows, the same ones `wineo import gog` prints, except the
/// runner, which the review picks below them.
fn review_rows(migration: &Migration, heroic: Option<&CoreText>) -> Vec<(String, String)> {
    let show = |path: &Path| path.display().to_string();
    migration
        .review_rows(heroic.cloned(), show)
        .into_iter()
        .filter_map(|(label, value)| {
            let label = match label {
                ReviewLabel::Environment => tr!("store-row-environment"),
                ReviewLabel::Folder => tr!("store-row-folder"),
                ReviewLabel::Heroic => tr!("store-row-heroic"),
                ReviewLabel::Track => tr!("store-row-track"),
                ReviewLabel::Version => tr!("store-row-version"),
                ReviewLabel::Language => tr!("store-row-language"),
                ReviewLabel::Dlc => tr!("store-row-dlc"),
                // One DLC per row; the rest have no label, so they sit under
                // the first.
                ReviewLabel::MoreDlc => String::new(),
                ReviewLabel::Runner => return None,
                ReviewLabel::Prefix => tr!("store-row-prefix"),
                ReviewLabel::FolderState => tr!("store-row-folder-state"),
            };
            Some((label, language::text(&value)))
        })
        .collect()
}

fn load_listing(paths: &Paths) -> Result<Listing, Saying> {
    if paths.portable_root().is_some() {
        return Err(Saying::top(&MigrateError::Portable));
    }
    let sources = heroic_import::sources(paths, None).map_err(|error| Saying::top(&error))?;
    let mut listing = listing_from(paths, &sources);
    let keyring = SystemKeyring::gog();
    match wineo_core::gog::client_from_env() {
        Ok(client) => add_owned(paths, &keyring, client, &mut listing),
        Err(error) => listing.owned_note = Some(Saying::top(&error)),
    }
    Ok(listing)
}

/// Adds the owned games Heroic doesn't have to `listing`, with what wineo
/// has of each, the way `import gog --list` tells them apart. Logged out, or
/// when GOG can't be asked, only the note says so: Heroic's games still
/// migrate without a login.
pub(crate) fn add_owned(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    listing: &mut Listing,
) {
    let mut session = match Session::open(paths, keyring, client) {
        Ok(Some(session)) => session,
        Ok(None) => {
            listing.owned_note = Some(Saying::said(|| tr!("gog-owned-logged-out")));
            return;
        }
        Err(error) => {
            listing.owned_note = Some(
                Saying::top(&error).framed(|error| tr!("gog-login-unreadable", error = error)),
            );
            return;
        }
    };
    let owned = match wineo_core::gog::owned::load(&mut session, false) {
        Ok(owned) => owned,
        Err(error) => {
            listing.owned_note = Some(
                Saying::top(&error).framed(|error| tr!("store-list-owned-failed", error = error)),
            );
            return;
        }
    };
    listing.owned_note = owned.warning.map(Into::into);
    let in_heroic: BTreeSet<&str> = listing
        .games
        .iter()
        .map(|candidate| candidate.game.id.as_str())
        .collect();
    let recorded = wineo_core::gog::update::recorded_games(paths);
    let sources = InstallSources::read(paths);
    let mut games: Vec<Owned> = owned
        .games
        .into_iter()
        .filter(|game| !in_heroic.contains(game.id.to_string().as_str()))
        .map(|game| {
            let configless = sources.unfinished_without_config(game.id);
            let (state, unfinished) = match (recorded.get(&game.id), configless) {
                (Some(name), _) => match sources.state(name, game.id) {
                    InstallState::Unfinished => (OwnedState::Unfinished, Some(name.clone())),
                    InstallState::Installed => (OwnedState::Installed(name.clone()), None),
                    InstallState::Imported => (OwnedState::Imported(name.clone()), None),
                },
                (None, Some(name)) => (OwnedState::Unfinished, Some(name.to_owned())),
                (None, None) => (OwnedState::NotInstalled, None),
            };
            Owned {
                offer: Offer {
                    gog_id: game.id,
                    title: game.title,
                    linux: game.works_on.linux,
                    windows: game.works_on.windows,
                    unfinished,
                },
                state,
            }
        })
        .collect();
    games.sort_by_cached_key(|owned| (owned.offer.title.to_lowercase(), owned.offer.gog_id));
    listing.owned = games;
}

/// Every GOG game the Heroic configurations installed, planned so the page
/// can mark the ones already migrated. Planning only reads.
pub(crate) fn listing_from(paths: &Paths, sources: &[HeroicSource]) -> Listing {
    let found = gog_games(sources);
    let mut listing = Listing::default();
    listing
        .issues
        .extend(found.problems.into_iter().map(|problem| {
            let id = problem.id;
            Saying::from(problem.message).framed(move |message| match &id {
                Some(id) => tr!("gog-issue-game", id = id.as_str(), message = message),
                None => tr!("gog-issue-heroic", message = message),
            })
        }));
    // A game the configs put in different folders is never dropped quietly.
    listing
        .issues
        .extend(found.conflicts.iter().map(|conflict| {
            let (id, count) = (conflict.id.clone(), conflict.places.len());
            let places = conflict.places_text(|folder| folder.display().to_string());
            Saying::said(move || {
                tr!(
                    "gog-issue-conflict",
                    id = id.as_str(),
                    count = count,
                    places = language::text(&places)
                )
            })
        }));
    for entry in found.games {
        let source = entry.source;
        let heroic = migrate::heroic_note(&entry, |path| path.display().to_string());
        let standing = match migrate::plan(paths, source, &entry.game.id) {
            Ok(Plan::Migrate(migration)) => Standing::Ready(Box::new(migration)),
            Ok(Plan::AlreadyMigrated { environment, .. }) => Standing::Already { environment },
            Ok(Plan::NotInstalled { .. }) => continue,
            Err(error) => Standing::Failed(Saying::of(&error)),
        };
        listing.games.push(Candidate {
            source: source.clone(),
            game: entry.game,
            standing,
            heroic,
        });
    }
    listing
        .games
        .sort_by_cached_key(|candidate| candidate.game.title.to_lowercase());
    listing
}

/// Settles what the review shows: the runner for a new Windows environment,
/// as Heroic import picks it, and whatever would stop `apply`.
fn prepare(
    paths: &Paths,
    source: HeroicSource,
    heroic: Option<CoreText>,
    mut migration: Box<Migration>,
    runner: Option<String>,
) -> Result<Prepared, Saying> {
    let global = GlobalConfig::load(paths).map_err(|error| Saying::top(&error))?;
    let mut prepared = Prepared {
        source,
        heroic,
        migration: Box::new(Migration::clone(&migration)),
        runners: Vec::new(),
        runner: String::new(),
        suggestion: None,
        missing_build: None,
        blocking: None,
    };
    if let Target::Windows { imported, .. } = migration.target() {
        let imported = imported.clone();
        let (runners, choices) = heroic::runner_choices(paths, &global, true)?;
        let (suggestion, suggested) =
            heroic::suggest(paths, &global, &runners, &choices, &imported)?;
        prepared.runners = choices;
        prepared.suggestion = Some(suggestion);
        prepared.runner = runner.unwrap_or(suggested);
        if !prepared.runner.is_empty()
            && let Err(error) = migration.plan_runner(paths, &global, &prepared.runner, None, None)
        {
            prepared.blocking = Some(Saying::of(&error));
        }
    }
    // New environments get desktop entries like a Heroic import's. GOG games
    // only migrate into the host root, which is where entries are written.
    let desktop = paths.portable_root().is_none();
    if let Some(plan) = migration.native_plan_mut() {
        plan.set_desktop_enabled(desktop);
    }
    if let Some(plan) = migration.game_plan_mut() {
        plan.set_desktop_enabled(desktop);
        plan.resolve(Policy::Defaults);
        if prepared.blocking.is_none()
            && let Some(finding) = plan.blocking().next()
        {
            prepared.blocking = Some(finding.issue.message.clone().into());
        }
        match plan.missing_build(paths, &global) {
            Ok(missing) => {
                prepared.missing_build = missing.map(|missing| (missing.component, missing.version))
            }
            Err(error) => {
                prepared.blocking.get_or_insert_with(|| Saying::top(&error));
            }
        }
    }
    if prepared.blocking.is_none() && migration.name_taken(paths) {
        let name = migration.environment().unwrap_or_default();
        prepared.blocking = Some(Saying::top(&wineo_core::Error::EnvironmentExists(
            name.to_owned(),
        )));
    }
    prepared.migration = migration;
    Ok(prepared)
}

/// Migrates, then imports GOG's playtime and art and writes desktop entries.
/// A migration that finished stays done even when canceled at the end; the
/// extras after it stop at the cancel and say what they skipped.
fn run(
    paths: &Paths,
    prepared: &Prepared,
    token: &Token,
    mut progress: impl FnMut(Saying),
    extras: impl FnOnce(&Paths, &GlobalConfig, &str, u64, &str, &Token) -> Extras,
) -> Result<Report, Saying> {
    let global = GlobalConfig::load(paths).map_err(|error| Saying::top(&error))?;
    let migration = &prepared.migration;
    let title = migration.game().title.clone();
    let outcome = migrate::apply(paths, &global, &prepared.source, migration, token, |_| {})
        .map_err(|error| {
            if token.is_canceled() {
                Saying::said(|| tr!("gog-import-canceled"))
            } else {
                Saying::of(&error)
            }
        })?;
    let mut report = Report::default();
    let migrated = match outcome {
        Outcome::AlreadyMigrated {
            environment,
            folder,
        } => {
            report.lines.push({
                let name = environment.clone();
                let folder = folder.display().to_string();
                Saying::said(move || {
                    tr!(
                        "gog-already-migrated",
                        name = name.as_str(),
                        folder = folder.as_str()
                    )
                })
            });
            report.environment = Some(environment);
            return Ok(report);
        }
        Outcome::Migrated(migrated) => migrated,
    };
    report.environment = Some(migrated.environment.clone());
    if let Some(registered) = &migrated.registered {
        report
            .warnings
            .extend(heroic::playtime_saying(&registered.playtime));
        report
            .warnings
            .extend(registered.warnings.iter().cloned().map(Into::into));
    }
    let icon = if token.is_canceled() {
        report
            .warnings
            .push(Saying::said(|| tr!("gog-skipped-canceled")));
        false
    } else {
        progress(adding_extras(&title));
        match migration.game().id.parse::<u64>() {
            Ok(gog_id) => {
                let extras = extras(paths, &global, &migrated.environment, gog_id, &title, token);
                report.lines.extend(extras.lines);
                report.warnings.extend(extras.notes);
                extras.icon
            }
            Err(_) => false,
        }
    };
    // Last, so a new icon is in the entries.
    match &migrated.registered {
        Some(registered) => match registered.finish(paths, &global) {
            Ok(changes) => report
                .lines
                .extend(changes.iter().map(crate::settings::desktop_line)),
            Err(error) => report.warnings.push(
                Saying::top(&error).framed(|error| tr!("flows-desktop-entry-error", error = error)),
            ),
        },
        None if icon && wineo_core::desktop::supported(paths).is_ok() => {
            if let Err(error) = wineo_core::desktop::apply(paths, &migrated.environment, false) {
                report.warnings.push(entries_failed(Saying::top(&error)));
            }
        }
        None => {}
    }
    report.lines.insert(0, {
        let title = title.clone();
        let name = migrated.environment.clone();
        Saying::said(move || tr!("gog-migrated", title = title.as_str(), name = name.as_str()))
    });
    if matches!(migrated.state, StateChange::Reclaim { journal: true }) {
        let galaxy_install = crate::gog_library::galaxy_install(paths, &migrated.environment);
        report
            .lines
            .push(interrupted_line(galaxy_install, &migrated.environment));
    }
    report.lines.push(Saying::said(heroic_note));
    Ok(report)
}

/// What a reclaimed folder's journal leaves to do: a Galaxy first install is
/// finished from the install page, anything else by updating.
fn interrupted_line(galaxy_install: bool, name: &str) -> Saying {
    let name = name.to_owned();
    if galaxy_install {
        Saying::said(move || tr!("gog-interrupted-install", name = name.as_str()))
    } else {
        Saying::said(move || tr!("gog-interrupted-update", name = name.as_str()))
    }
}

/// What to do about the game's entry in Heroic once it is migrated.
pub(crate) fn heroic_note() -> String {
    tr!("gog-heroic-note")
}

/// What importing GOG's extras said.
#[derive(Debug, Default)]
pub(super) struct Extras {
    pub(super) lines: Vec<Saying>,
    pub(super) notes: Vec<Saying>,
    icon: bool,
}

/// The status line while GOG's playtime and art are added.
pub(super) fn adding_extras(title: &str) -> Saying {
    let title = title.to_owned();
    Saying::said(move || tr!("gog-adding-extras", title = title.as_str()))
}

/// Desktop entries that couldn't be written once a game was in.
pub(super) fn entries_failed(error: Saying) -> Saying {
    error.framed(|error| tr!("store-desktop-entries-failed", error = error))
}

impl From<extras::Report> for Extras {
    fn from(report: extras::Report) -> Self {
        Self {
            lines: report.lines().into_iter().map(Into::into).collect(),
            icon: report.art.iter().any(|filled| filled.kind == Kind::Icon),
            notes: report.notes.into_iter().map(Into::into).collect(),
        }
    }
}

/// Imports GOG's playtime and art, like `import gog` does after migrating.
/// Every problem is a note; nothing here fails.
pub(super) fn import_extras(
    paths: &Paths,
    global: &GlobalConfig,
    environment: &str,
    gog_id: u64,
    title: &str,
    token: &Token,
) -> Extras {
    let mut out = Extras::default();
    let keyring = SystemKeyring::gog();
    // Playtime needs the login and art doesn't, so a login that can't be read
    // only costs the playtime.
    let mut session = match wineo_core::gog::client_from_env() {
        Ok(client) => match Session::open(paths, &keyring, client) {
            Ok(session) => session,
            Err(error) => {
                out.notes.push(
                    Saying::top(&error).framed(|error| tr!("gog-skipped-playtime", error = error)),
                );
                None
            }
        },
        Err(error) => {
            out.notes.push(
                Saying::top(&error).framed(|error| tr!("gog-skipped-playtime", error = error)),
            );
            None
        }
    };
    let transport = match Https::new() {
        Ok(transport) => transport,
        Err(error) => {
            out.notes.push(
                Saying::of(&error)
                    .framed(|error| tr!("gog-skipped-playtime-and-art", error = error)),
            );
            return out;
        }
    };
    let key = match steamgriddb::find_key(
        paths,
        |name| std::env::var_os(name),
        &SystemKeyring::steamgriddb(),
    ) {
        Ok(key) => key.map(|key| key.value),
        Err(error) => {
            out.notes.push(
                Saying::top(&error).framed(|error| tr!("store-skipped-steamgriddb", error = error)),
            );
            None
        }
    };
    let language = steamgriddb::language(|name| std::env::var_os(name));
    let kinds = global.art.fetch.kinds();
    let request = Request {
        name: environment,
        gog_id,
        title,
        kinds: &kinds,
        transport: &transport,
        steamgriddb_key: key.as_deref(),
        language: &language,
    };
    match extras::import(paths, session.as_mut(), &request, token) {
        Ok(report) => {
            let imported = Extras::from(report);
            out.lines = imported.lines;
            out.notes.extend(imported.notes);
            out.icon = imported.icon;
        }
        Err(error) => out
            .notes
            .push(Saying::of(&error).framed(|error| tr!("gog-extras-failed", error = error))),
    }
    out
}

#[cfg(test)]
mod tests;
