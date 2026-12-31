use crate::ui::NotedPlaceholder;
use crate::ui::{pick_list, text_input};
use std::path::{Path, PathBuf};
use wineo_core::text::Message as CoreMessage;

use iced::widget::{column, container, row, text};
use iced::{Center, Element, Fill, Task, border};
use wineo_core::cancel::Token;
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::config::{Arch, GlobalConfig};
use wineo_core::environment::EnvironmentIdentity;
use wineo_core::external_runners::Source;
use wineo_core::import::{self, ImportRequest, ImportedSettings, Inspection};
use wineo_core::paths::Paths;
use wineo_core::runner::{Family, Runner};
use wineo_core::runners::{CandidateKind, Runners};

use super::artwork::{
    ArtOffer, EntriesError, FetchError, FetchParts, Fetcher, default_fetcher, fetch_art_parts,
    refresh_entries,
};
use super::frame;
use crate::chips::input_style;
use crate::language::{Saying, tr};
use crate::runner_label;
use crate::task;
use crate::theme::Palette;
use crate::ui::{PickListStyle, accent_base, secondary_button};

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Source(String),
    PickSource,
    SourcePicked(u64, Result<Option<PathBuf>, Saying>),
    Name(String),
    /// True for Game, false for Software.
    Game(bool),
    Runner(String),
    Mode(bool),
    Destination(String),
    PickDestination,
    DestinationPicked(u64, Result<Option<PathBuf>, Saying>),
    Arch(Option<Arch>),
    Dependencies(bool),
    RunnersLoaded(Result<Box<RunnerListing>, Saying>),
    FetchArt(bool),
    ReviewLoaded(u64, Result<Box<Review>, Saying>),
    Progress(u64, Saying),
    Warning(u64, CoreMessage),
    Next,
    Import,
    ImportFinished(u64, Result<Box<ImportOutcome>, ImportFailure>),
    RetryArt,
    ArtRetried(u64, Result<(), EntriesError>),
    SkipArt,
    ArtSkipped(u64, Result<(), EntriesError>),
    SkipFetch,
    /// The fetch after the import, with its own sequence number.
    ArtFetched(u64, FetchParts),
    ChooseArt,
    UseRetained,
    Back,
    KeepEditing,
    Discard,
    OpenSettings,
    Library,
    Cancel,
    ForceStop,
}

#[derive(Debug, Clone)]
struct RunnerChoice {
    selection: String,
    name: String,
    family: Family,
    launcher: Option<Source>,
}

impl RunnerChoice {
    fn label(&self) -> String {
        runner_label::noted(
            &format!("{} -> {}", self.selection, self.name),
            match self.family {
                Family::Proton => "Proton",
                Family::Wine => "Wine",
                Family::CrossOver => "CrossOver",
            },
            self.launcher,
        )
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RunnerListing {
    choices: Vec<RunnerChoice>,
    default: String,
    /// Whether Art to fetch has any kind on.
    fetch_kinds: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Review {
    inspection: Inspection,
    destination: PathBuf,
    runner_name: String,
    arch_missing: bool,
}

/// Why an import failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportFailure {
    error: Saying,
    /// The prefix is in place, and importing it from there finishes the job.
    adopt: bool,
}

impl From<&anyhow::Error> for ImportFailure {
    fn from(error: &anyhow::Error) -> Self {
        Self {
            error: Saying::top_of(error),
            adopt: error
                .downcast_ref::<import::Unregistered>()
                .is_some_and(|error| error.adopt),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ImportOutcome {
    name: String,
    /// Why the desktop entry couldn't be refreshed after the import.
    entry_error: Option<EntriesError>,
    /// What the import handed back for its art step to carry.
    identity: Option<EnvironmentIdentity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Details,
    Review,
    Working,
    ArtFailed,
    Finished,
}

pub(crate) struct Page {
    paths: Paths,
    capabilities: Capabilities,
    /// Opened on one prefix rather than from Add, so leaving doesn't end up
    /// there.
    chosen: bool,
    source: String,
    name: String,
    /// Game or software, asked right after the name; Game to start.
    game: bool,
    runner: String,
    runners: Vec<RunnerChoice>,
    adopt: bool,
    destination: String,
    arch: Option<Arch>,
    review: Option<Review>,
    step: Step,
    error: Option<Saying>,
    warning: Option<Saying>,
    status: Saying,
    show_dependencies: bool,
    dirty: bool,
    discard_prompt: bool,
    token: Option<Token>,
    generation: u64,
    action: Option<super::Action>,
    /// Whether Art to fetch has any kind on, once the settings are read.
    fetch_kinds: Option<bool>,
    /// The fetch checkbox: None until it's clicked, then what it was set to.
    /// Not an edit, so it never makes Back ask about discarding.
    fetch_choice: Option<bool>,
    /// The checkbox as it showed at Import, since the key may be gone by a
    /// Retry.
    fetch_art: bool,
    /// Set while Working fetches art rather than doing work Cancel stops.
    fetching: bool,
    fetch_token: Option<Token>,
    /// Counts fetches apart from `generation`, which the import's late
    /// Warning events carry, so starting a fetch doesn't drop them.
    fetch_sequence: u64,
    fetcher: Fetcher,
    /// Whether ArtFailed came from the fetch, not the desktop entry.
    fetch_failed: bool,
    /// Whether the fetch found the environment isn't the imported one, so
    /// only Skip is offered and it leaves the desktop entries alone.
    fetch_changed: bool,
    /// Whether the desktop entries were left alone because `library.toml`
    /// can't be read, so Skip finishes without touching them.
    entries_unreadable: bool,
    /// The identity the import returned, which every fetch and Retry uses.
    identity: Option<EnvironmentIdentity>,
    /// Whether the fetch has run and got through, so Retry only has the
    /// desktop entry left to redo.
    fetch_done: bool,
    notes: Vec<Saying>,
    imported_name: Option<String>,
    recovery_path: Option<PathBuf>,
}

impl Page {
    /// The page with the Linux list, as tests build it.
    #[cfg(test)]
    pub(crate) fn new(paths: Paths) -> (Self, Task<Event>) {
        Self::new_on(paths, Capabilities::LINUX)
    }

    pub(crate) fn new_on(paths: Paths, capabilities: Capabilities) -> (Self, Task<Event>) {
        let page = Self {
            paths: paths.clone(),
            capabilities,
            chosen: false,
            source: String::new(),
            name: String::new(),
            game: true,
            runner: String::new(),
            runners: Vec::new(),
            adopt: false,
            destination: String::new(),
            arch: None,
            review: None,
            step: Step::Details,
            error: None,
            warning: None,
            status: Saying::default(),
            show_dependencies: false,
            dirty: false,
            discard_prompt: false,
            token: None,
            generation: 0,
            action: None,
            fetch_kinds: None,
            fetch_choice: None,
            fetch_art: false,
            fetching: false,
            fetch_token: None,
            fetch_sequence: 0,
            fetcher: default_fetcher(),
            fetch_failed: false,
            fetch_changed: false,
            entries_unreadable: false,
            identity: None,
            fetch_done: false,
            notes: Vec::new(),
            imported_name: None,
            recovery_path: None,
        };
        let load = task::blocking(
            move || runner_choices(&paths, capabilities),
            |result| Event::RunnersLoaded(result.map(Box::new)),
        );
        (page, load)
    }

    /// The page for using the prefix at `source` where it is.
    pub(crate) fn in_place(
        paths: Paths,
        capabilities: Capabilities,
        source: &Path,
        name: &str,
    ) -> (Self, Task<Event>) {
        let (mut page, load) = Self::new_on(paths, capabilities);
        page.chosen = true;
        page.source = source.display().to_string();
        page.name = name.to_owned();
        page.adopt = true;
        (page, load)
    }

    /// The prefix asked about, the name, and whether it's used in place.
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn asked(&self) -> (&str, &str, bool) {
        (&self.source, &self.name, self.adopt)
    }

    /// Leaves without an import.
    fn leave(&self) -> super::Action {
        if self.chosen {
            super::Action::Library {
                name: None,
                launch: false,
            }
        } else {
            super::Action::Choose
        }
    }

    pub(crate) fn update_with_key_availability(
        &mut self,
        event: Event,
        key_available: bool,
    ) -> Task<Event> {
        match event {
            Event::Source(value) => {
                self.generation = self.generation.wrapping_add(1);
                self.source = value;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::PickSource => {
                let Some(turn) = crate::picker::turn() else {
                    return Task::none();
                };

                self.generation = self.generation.wrapping_add(1);
                let generation = self.generation;
                crate::picker::pick(turn, tr!("flow-prefix-picker-source"), true)
                    .map(move |result| Event::SourcePicked(generation, result))
            }
            Event::SourcePicked(generation, _) if generation != self.generation => Task::none(),
            Event::SourcePicked(_, Ok(Some(path))) => {
                self.generation = self.generation.wrapping_add(1);
                self.source = path.display().to_string();
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::SourcePicked(_, Ok(None)) => Task::none(),
            Event::SourcePicked(_, Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Event::Name(value) => {
                self.name = value;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::Game(game) => {
                // Picking what's already picked changes nothing, so it
                // shouldn't ask before leaving or drop the review.
                if self.game != game {
                    self.game = game;
                    self.dirty = true;
                    self.clear_review();
                }
                Task::none()
            }
            Event::Runner(value) => {
                self.runner = value;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::Mode(adopt) => {
                self.adopt = adopt;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::Destination(value) => {
                self.generation = self.generation.wrapping_add(1);
                self.destination = value;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::PickDestination => {
                let Some(turn) = crate::picker::turn() else {
                    return Task::none();
                };

                self.generation = self.generation.wrapping_add(1);
                let generation = self.generation;
                crate::picker::pick(turn, tr!("flow-prefix-picker-destination"), true)
                    .map(move |result| Event::DestinationPicked(generation, result))
            }
            Event::DestinationPicked(generation, _) if generation != self.generation => {
                Task::none()
            }
            Event::DestinationPicked(_, Ok(Some(path))) => {
                self.generation = self.generation.wrapping_add(1);
                self.destination = path.display().to_string();
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::DestinationPicked(_, Ok(None)) => Task::none(),
            Event::DestinationPicked(_, Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Event::Arch(arch) => {
                self.arch = arch;
                self.clear_review();
                self.begin_review()
            }
            Event::Dependencies(show) => {
                self.show_dependencies = show;
                Task::none()
            }
            Event::RunnersLoaded(Ok(listing)) => {
                if self.runner.is_empty() {
                    self.runner = listing.default;
                }
                self.runners = listing.choices;
                self.fetch_kinds = Some(listing.fetch_kinds);
                Task::none()
            }
            Event::RunnersLoaded(Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Event::ReviewLoaded(generation, result) => {
                if generation != self.generation || self.step != Step::Working {
                    return Task::none();
                }
                match result {
                    Ok(review) => {
                        let review = *review;
                        if review.arch_missing && self.arch.is_none() {
                            self.review = Some(review);
                            self.step = Step::Review;
                            self.error = Some(Saying::said(|| tr!("flow-prefix-no-arch")));
                        } else {
                            self.review = Some(review);
                            self.step = Step::Review;
                            self.error = None;
                        }
                    }
                    Err(error) => {
                        self.step = Step::Details;
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            // A late one mustn't overwrite "Fetching artwork...".
            Event::Progress(generation, status) => {
                if generation == self.generation && self.step == Step::Working && !self.fetching {
                    self.status = status;
                }
                Task::none()
            }
            Event::Warning(generation, warning) => {
                if generation == self.generation {
                    self.warning = Some(warning.into());
                }
                Task::none()
            }
            Event::Import => self.begin_import(key_available),
            // Not an edit, so it never makes Back ask about discarding.
            Event::FetchArt(on) => {
                if self.step == Step::Details {
                    self.fetch_choice = Some(on);
                }
                Task::none()
            }
            Event::Next => self.begin_review(),
            Event::ImportFinished(generation, result) => {
                if generation != self.generation || self.step != Step::Working {
                    return Task::none();
                }
                self.token = None;
                match result {
                    Ok(outcome) => {
                        let outcome = *outcome;
                        self.imported_name = Some(outcome.name);
                        self.identity = outcome.identity;
                        if let Some(error) = outcome.entry_error {
                            self.entries_failed(&error);
                            self.fetch_failed = false;
                            self.step = Step::ArtFailed;
                        } else if self.fetch_art {
                            return self.start_fetch();
                        } else {
                            self.error = None;
                            self.step = Step::Finished;
                        }
                    }
                    Err(ImportFailure { error, adopt }) => {
                        if !self.adopt
                            && adopt
                            && let Some(review) = &self.review
                        {
                            self.recovery_path = Some(review.destination.clone());
                        }
                        self.error = Some(error);
                        self.step = Step::Review;
                    }
                }
                Task::none()
            }
            Event::RetryArt => self.retry_art(),
            Event::ArtRetried(generation, result) => {
                if generation != self.generation || self.step != Step::Working {
                    return Task::none();
                }
                self.token = None;
                match result {
                    Ok(_) => {
                        self.error = None;
                        self.step = Step::Finished;
                    }
                    Err(error) => {
                        self.entries_failed(&error);
                        self.step = Step::ArtFailed;
                    }
                }
                Task::none()
            }
            Event::SkipArt => self.skip_art(),
            Event::ArtSkipped(generation, result) => {
                if generation != self.generation || self.step != Step::Working {
                    return Task::none();
                }
                self.token = None;
                self.step = Step::Finished;
                self.error = result.err().map(|error| error.saying().clone());
                // Only art that was still to be fetched is skipped.
                if self.fetch_art && !self.fetch_done {
                    self.notes.push(Saying::said(|| tr!("flows-art-skipped")));
                }
                Task::none()
            }
            Event::SkipFetch => {
                self.skip_fetch();
                Task::none()
            }
            Event::ArtFetched(sequence, result) => {
                if sequence != self.fetch_sequence || !self.fetching {
                    return Task::none();
                }
                self.fetching = false;
                let skipped = self
                    .fetch_token
                    .take()
                    .is_some_and(|token| token.is_canceled());
                let FetchParts {
                    art,
                    entries,
                    identity,
                } = result;
                // Only an import that handed over none takes the fetch's.
                self.identity = self.identity.or(identity);
                match (art, entries) {
                    (Ok(notes), entry) => {
                        // The art is in, so only the entry is left to retry.
                        self.fetch_done = true;
                        self.notes.extend(notes);
                        match entry {
                            Ok(()) => (self.error, self.step) = (None, Step::Finished),
                            Err(error) => {
                                self.entries_failed(&error);
                                self.step = Step::ArtFailed;
                            }
                        }
                    }
                    (Err(_), _) if skipped => {
                        self.notes.push(Saying::said(|| tr!("flows-art-skipped")));
                        self.error = None;
                        self.step = Step::Finished;
                    }
                    (Err(error), entry) => {
                        self.fetch_changed = error.is_changed();
                        self.entries_unreadable =
                            matches!(entry, Err(EntriesError::LibraryUnreadable(_)));
                        self.error = Some(match entry {
                            Ok(()) => error.saying(),
                            Err(entry) => error.with_entries(&entry).saying(),
                        });
                        self.fetch_failed = true;
                        self.step = Step::ArtFailed;
                    }
                }
                Task::none()
            }
            // Leaves for the library without launching, since there's nothing
            // to launch, and opens the Art page for what was imported.
            Event::ChooseArt => {
                if self.step == Step::Finished
                    && let Some(name) = self.imported_name.clone()
                {
                    self.action = Some(super::Action::Art { name });
                }
                Task::none()
            }
            Event::UseRetained => {
                if let Some(path) = self.recovery_path.take() {
                    self.source = path.display().to_string();
                    self.adopt = true;
                    self.destination.clear();
                    self.arch = None;
                    self.review = None;
                    self.step = Step::Details;
                    self.error = None;
                    self.dirty = true;
                }
                Task::none()
            }
            Event::Back => self.back(),
            Event::KeepEditing => {
                self.discard_prompt = false;
                Task::none()
            }
            Event::Discard => {
                self.discard_prompt = false;
                self.action = Some(self.leave());
                Task::none()
            }
            Event::OpenSettings => {
                if let Some(name) = self.imported_name.clone() {
                    self.action = Some(super::Action::Settings {
                        name,
                        launch: false,
                    });
                }
                Task::none()
            }
            Event::Library => {
                self.action = Some(super::Action::Library {
                    name: self.imported_name.clone(),
                    launch: false,
                });
                Task::none()
            }
            Event::Cancel => {
                self.cancel(false);
                Task::none()
            }
            Event::ForceStop => {
                self.cancel(true);
                Task::none()
            }
        }
    }

    pub(crate) fn view_with_key_availability(
        &self,
        palette: Palette,
        key_available: bool,
    ) -> Element<'_, Event> {
        let body = match self.step {
            Step::Details => self.details(palette, key_available),
            Step::Review => self.review_view(palette),
            Step::Working => column![
                text(&self.status).color(palette.muted),
                if self.fetching {
                    let skipping = self.fetch_token.as_ref().is_some_and(Token::is_canceled);
                    Some(
                        secondary_button(tr!("flows-skip"), palette)
                            .on_press_maybe((!skipping).then_some(Event::SkipFetch)),
                    )
                } else {
                    self.token.as_ref().map(|token| {
                        frame::cancel_button(token, Event::Cancel, Event::ForceStop, palette)
                    })
                }
            ]
            .spacing(14)
            .into(),
            Step::ArtFailed => column![
                text(self.art_failed_line()).color(palette.warning),
                row![]
                    .push((!self.fetch_changed).then(|| {
                        secondary_button(tr!("flows-retry-artwork"), palette)
                            .on_press(Event::RetryArt)
                    }))
                    .push(
                        secondary_button(tr!("flows-skip-artwork"), palette)
                            .on_press(Event::SkipArt),
                    )
                    .spacing(8),
            ]
            .spacing(12)
            .into(),
            Step::Finished => {
                let mut finished = column![
                    text(match self.imported_name.as_deref() {
                        Some(name) => tr!("flow-prefix-imported", name = name),
                        None => tr!("flow-prefix-imported-unnamed"),
                    })
                    .color(palette.success),
                    text(tr!("flow-prefix-targets-note")).color(palette.muted),
                ]
                .spacing(12);
                for note in &self.notes {
                    finished = finished.push(text(note.whole()).size(13).color(palette.muted));
                }
                finished
                    .push(
                        row![
                            secondary_button(tr!("flow-prefix-set-up-targets"), palette)
                                .on_press(Event::OpenSettings),
                            secondary_button(tr!("flows-choose-artwork"), palette)
                                .on_press(Event::ChooseArt),
                            secondary_button(tr!("flows-back-to-library"), palette)
                                .on_press(Event::Library)
                        ]
                        .spacing(8)
                        .wrap()
                        .vertical_spacing(8),
                    )
                    .into()
            }
        };
        let mut content = column![
            text(tr!("flow-prefix-title"))
                .size(22)
                .color(palette.foreground),
            body
        ]
        .spacing(18);
        if let Some(error) = &self.error {
            content = content.push(text(error.whole()).size(13).color(palette.danger));
        }
        if let Some(warning) = &self.warning {
            content = content.push(text(warning.whole()).size(13).color(palette.warning));
        }
        // Back goes with the forward action, so neither shows while a review is
        // still being prepared.
        let footer: Option<Element<'_, Event>> = match self.step {
            Step::Details => Some(
                accent_base(tr!("flow-prefix-review"), palette.primary)
                    .on_press(Event::Next)
                    .into(),
            ),
            // The retained copy is the likely next move after a failed import, so
            // it stays in view beside Import instead of scrolling away.
            Step::Review if self.review.is_some() => {
                let mut actions = row![
                    accent_base(tr!("flow-prefix-import"), palette.primary).on_press(Event::Import)
                ]
                .spacing(12)
                .align_y(Center);
                if self.recovery_path.is_some() {
                    actions = actions.push(
                        secondary_button(tr!("flow-prefix-use-retained"), palette)
                            .on_press(Event::UseRetained),
                    );
                }
                Some(actions.wrap().vertical_spacing(8).into())
            }
            _ => None,
        };
        let mut page = column![]
            .spacing(12)
            .max_width(frame::PAGE_MAX_WIDTH)
            .height(Fill);
        if footer.is_some() {
            page = page.push(row![
                secondary_button(tr!("flows-back"), palette).on_press(Event::Back)
            ]);
        }
        page = page.push(frame::scroll_body(content, None, palette));
        if let Some(footer) = footer {
            page = page.push(frame::pinned(footer, palette));
        }
        let base = frame::page_frame(page);
        if self.discard_prompt {
            iced::widget::stack![base, discard_prompt(palette)].into()
        } else {
            base
        }
    }

    /// Fetching art isn't busy: closing may go ahead, since the fetch stops
    /// at its token and writes only to an environment that's still there.
    pub(crate) fn busy(&self) -> bool {
        matches!(self.step, Step::Working) && !self.fetching
    }

    /// What ArtFailed says, by what failed: the fetch, or the desktop entry.
    fn art_failed_line(&self) -> String {
        let name = self
            .imported_name
            .clone()
            .unwrap_or_else(|| tr!("flow-prefix-unnamed"));
        if self.fetch_failed {
            tr!("flow-prefix-fetch-failed", name = name)
        } else {
            tr!("flow-prefix-entry-failed", name = name)
        }
    }

    fn art_offer(&self, key_available: bool) -> ArtOffer {
        ArtOffer::new(self.fetch_kinds, key_available, self.fetch_choice)
    }

    /// Stops the art fetch, if one runs, when the window closes.
    pub(crate) fn cancel_fetch(&self) {
        if let Some(token) = &self.fetch_token {
            token.cancel();
        }
    }

    pub(crate) fn cancel(&mut self, force: bool) {
        if let Some(token) = &self.token {
            if force {
                token.force();
                self.status = Saying::said(|| tr!("status-force-stopping"));
            } else {
                token.cancel();
                self.status = Saying::said(|| tr!("status-canceling"));
            }
        }
    }

    pub(crate) fn take_action(&mut self) -> Option<super::Action> {
        self.action.take()
    }

    /// Ctrl+Enter. `key_available` matters, since Import captures the fetch
    /// checkbox as it shows.
    pub(crate) fn submit(&mut self, key_available: bool) -> Task<Event> {
        // The prompt is over the page, so what's behind it isn't pressed.
        if self.busy() || self.discard_prompt {
            return Task::none();
        }
        match self.step {
            Step::Details => self.begin_review(),
            Step::Review => self.begin_import(key_available),
            Step::ArtFailed => self.retry_art(),
            Step::Finished => {
                self.action = Some(super::Action::Library {
                    name: self.imported_name.clone(),
                    launch: false,
                });
                Task::none()
            }
            Step::Working => Task::none(),
        }
    }

    pub(crate) fn back(&mut self) -> Task<Event> {
        // Esc answers the discard prompt like Keep editing instead of asking again.
        if self.discard_prompt {
            self.discard_prompt = false;
            return Task::none();
        }
        match self.step {
            Step::Details => {
                if self.dirty {
                    self.discard_prompt = true;
                } else {
                    self.action = Some(self.leave());
                }
                Task::none()
            }
            Step::Review => {
                self.step = Step::Details;
                self.error = None;
                Task::none()
            }
            Step::ArtFailed | Step::Finished => {
                self.action = Some(super::Action::Library {
                    name: self.imported_name.clone(),
                    launch: false,
                });
                Task::none()
            }
            Step::Working => {
                self.skip_fetch();
                Task::none()
            }
        }
    }

    fn details(&self, palette: Palette, key_available: bool) -> Element<'_, Event> {
        let runner_options: Vec<String> = self.runners.iter().map(RunnerChoice::label).collect();
        let selected = self
            .runners
            .iter()
            .find(|runner| runner.selection == self.runner)
            .map(RunnerChoice::label);
        let mut fields = column![
            text(tr!("flow-prefix-source-label")).color(palette.foreground),
            row![
                text_input(&tr!("flow-prefix-source-placeholder"), &self.source)
                    .on_input(Event::Source)
                    .width(Fill)
                    .padding(8)
                    .style(move |_, status| input_style(palette, status)),
                secondary_button(tr!("flows-browse"), palette).on_press(Event::PickSource)
            ]
            .spacing(8),
            text(tr!("flows-environment-name")).color(palette.foreground),
            text_input(&tr!("flows-name"), &self.name)
                .on_input(Event::Name)
                .padding(8)
                .style(move |_, status| input_style(palette, status)),
            text(tr!("flow-prefix-kind-label")).color(palette.foreground),
            row![
                answer_button(
                    if self.game {
                        tr!("flow-prefix-game-selected")
                    } else {
                        tr!("flow-prefix-game")
                    },
                    true,
                    palette
                ),
                answer_button(
                    if self.game {
                        tr!("flow-prefix-software")
                    } else {
                        tr!("flow-prefix-software-selected")
                    },
                    false,
                    palette
                ),
            ]
            .spacing(8),
            text(tr!("flow-prefix-runner-label")).color(palette.foreground),
            pick_list(runner_options, selected, |value| Event::Runner(
                value.split(" -> ").next().unwrap_or(&value).to_owned()
            ))
            .noted_placeholder(tr!("flow-prefix-runner-placeholder"))
            .width(Fill)
            .wineo_style(palette),
            row![
                secondary_button(
                    if self.adopt {
                        tr!("flow-prefix-in-place-selected")
                    } else {
                        tr!("flow-prefix-in-place")
                    },
                    palette
                )
                .on_press(Event::Mode(true)),
                secondary_button(
                    if !self.adopt {
                        tr!("flow-prefix-copy-default")
                    } else {
                        tr!("flow-prefix-copy")
                    },
                    palette
                )
                .on_press(Event::Mode(false))
            ]
            .spacing(8),
        ]
        .spacing(8);
        if self.adopt {
            fields = fields.push(
                text(tr!("flow-prefix-in-place-warning"))
                    .size(13)
                    .color(palette.warning),
            );
        } else {
            fields = fields
                .push(text(tr!("flow-prefix-destination-label")).color(palette.foreground))
                .push(
                    row![
                        text_input(&tr!("flows-destination-placeholder"), &self.destination)
                            .on_input(Event::Destination)
                            .width(Fill)
                            .padding(8)
                            .style(move |_, status| input_style(palette, status)),
                        secondary_button(tr!("flows-browse"), palette)
                            .on_press(Event::PickDestination)
                    ]
                    .spacing(8),
                );
        }
        fields = fields.push(self.art_offer(key_available).view(
            palette,
            &tr!("flow-prefix-import"),
            Event::FetchArt,
        ));
        fields.into()
    }

    fn review_view(&self, palette: Palette) -> Element<'_, Event> {
        let Some(review) = &self.review else {
            return text(tr!("flows-preparing-review")).into();
        };
        let destination = if self.adopt {
            tr!(
                "flow-prefix-use-in-place-line",
                path = review.inspection.source_root.display().to_string()
            )
        } else {
            tr!(
                "flows-copy-to",
                path = review.destination.display().to_string()
            )
        };
        let mut content = column![
            text(tr!("flow-prefix-review-heading", name = self.name.as_str()))
                .size(18)
                .color(palette.foreground),
            text(tr!(
                "flow-prefix-kind-line",
                kind = if self.game {
                    tr!("flow-prefix-game")
                } else {
                    tr!("flow-prefix-software")
                }
            ))
            .color(palette.foreground),
            text(tr!(
                "flow-prefix-source-line",
                path = review.inspection.source_root.display().to_string()
            ))
            .color(palette.foreground),
            text(destination).color(palette.foreground),
            text(tr!(
                "flow-prefix-runner-line",
                selection = self.runner.as_str(),
                name = review.runner_name.as_str()
            ))
            .color(palette.foreground),
            text(tr!(
                "flow-prefix-layout-line",
                layout = crate::words::prefix_layout(review.inspection.layout),
                arch = review.inspection.arch.to_string()
            ))
            .color(palette.foreground),
            text(tr!("flow-prefix-idle-warning"))
                .size(13)
                .color(palette.warning),
        ]
        .spacing(10);
        if review.arch_missing {
            content = content.push(text(tr!("flow-prefix-arch-missing")).color(palette.warning));
            content = content.push(
                pick_list(self.arch_picks(), self.arch, |arch| Event::Arch(Some(arch)))
                    .noted_placeholder(tr!("flow-prefix-arch-placeholder"))
                    .wineo_style(palette),
            );
        }
        if !review.inspection.external_dependencies.is_empty() {
            let count = review.inspection.external_dependencies.len();
            content = content.push(
                secondary_button(
                    if self.show_dependencies {
                        tr!("flows-hide-dependencies", count = count)
                    } else {
                        tr!("flows-show-dependencies", count = count)
                    },
                    palette,
                )
                .on_press(Event::Dependencies(!self.show_dependencies)),
            );
            if self.show_dependencies {
                for dependency in &review.inspection.external_dependencies {
                    content = content.push(
                        text(format!(
                            "{} -> {}",
                            dependency.source.display(),
                            dependency.target.display()
                        ))
                        .size(13)
                        .color(palette.muted),
                    );
                }
            }
        }
        if self.recovery_path.is_some() {
            content = content.push(
                text(tr!("flow-prefix-retained-note"))
                    .size(13)
                    .color(palette.warning),
            );
        }
        content.into()
    }

    fn begin_review(&mut self) -> Task<Event> {
        if self.step == Step::Working {
            return Task::none();
        }
        let source = self.source.clone();
        let name = self.name.clone();
        let runner = self.runner.clone();
        if source.trim().is_empty() || name.trim().is_empty() || runner.is_empty() {
            self.error = Some(Saying::said(|| tr!("flow-prefix-fields-needed")));
            return Task::none();
        }
        self.error = None;
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flow-prefix-inspecting"));
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let paths = self.paths.clone();
        let adopt = self.adopt;
        let destination = self.destination.clone();
        let arch = self.arch;
        task::blocking(
            move || inspect_review(&paths, &source, &name, &runner, adopt, &destination, arch),
            move |result| Event::ReviewLoaded(generation, result.map(Box::new)),
        )
    }

    fn begin_import(&mut self, key_available: bool) -> Task<Event> {
        if self.step != Step::Review || self.busy() {
            return Task::none();
        }
        let Some(review) = self.review.clone() else {
            return Task::none();
        };
        if review.arch_missing && self.arch.is_none() {
            self.error = Some(Saying::said(|| tr!("flow-prefix-arch-needed")));
            return Task::none();
        }
        // The fetch runs after the import, by when the key may be gone.
        self.fetch_art = self.art_offer(key_available) == ArtOffer::Fetch(true);
        self.fetch_failed = false;
        self.fetch_done = false;
        self.notes.clear();
        let token = Token::new();
        self.token = Some(token.clone());
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flow-prefix-importing"));
        self.error = None;
        self.warning = None;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let request = ImportRequest {
            source: review.inspection.source_root.clone(),
            name: self.name.clone(),
            runner: self.runner.clone(),
            destination: (!self.adopt).then(|| review.destination.clone()),
            adopt: self.adopt,
            arch: self.arch,
        };
        let settings = import_settings(self.game);
        let paths = self.paths.clone();
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        let progress_generation = generation;
        let work = Task::perform(
            async move {
                task::join(
                    move || {
                        let global = GlobalConfig::load(&paths)?;
                        let (imported, identity) = import::execute_reviewed(
                            &paths,
                            &global,
                            request,
                            Some(&review.inspection),
                            settings.as_ref(),
                            &token,
                            {
                                let mut copied = 0_u64;
                                move |progress| {
                                    if let import::ImportProgress::Warning(warning) = &progress {
                                        let _ = sender.unbounded_send(Event::Warning(
                                            progress_generation,
                                            warning.clone(),
                                        ));
                                    }
                                    if let import::ImportProgress::Copied { .. } = progress {
                                        copied += 1;
                                        if copied.is_multiple_of(250) {
                                            let _ = sender.unbounded_send(Event::Progress(
                                                progress_generation,
                                                Saying::said(move || {
                                                    tr!("flows-copied", count = copied)
                                                }),
                                            ));
                                        }
                                    }
                                }
                            },
                        )?;
                        // Art leaves the worker, but the entry still gets
                        // refreshed, so a card made from the import has one.
                        let entry_error =
                            refresh_entries(&paths, &imported.name, identity, true).err();
                        Ok::<_, anyhow::Error>(ImportOutcome {
                            name: imported.name,
                            entry_error,
                            identity,
                        })
                    },
                    anyhow::Error::from,
                )
                .await
                .map_err(|error| ImportFailure::from(&error))
            },
            move |result| Event::ImportFinished(generation, result.map(Box::new)),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn retry_art(&mut self) -> Task<Event> {
        if self.step != Step::ArtFailed || self.busy() || self.fetch_changed {
            return Task::none();
        }
        let Some(name) = self.imported_name.clone() else {
            return Task::none();
        };
        // The fetch is what failed, or never ran, so run it again; once it got
        // through, only the entry is left.
        if self.fetch_art && !self.fetch_done {
            return self.start_fetch();
        }
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flow-prefix-refreshing"));
        self.error = None;
        self.entries_unreadable = false;
        self.token = Some(Token::new());
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let paths = self.paths.clone();
        let identity = self.identity;
        task::blocking_value(
            move || refresh_entries(&paths, &name, identity, true),
            move |result| {
                Event::ArtRetried(
                    generation,
                    result.unwrap_or_else(|error| Err(EntriesError::Failed(error))),
                )
            },
        )
    }

    /// Fetches art on Working, with Skip, then reapplies the desktop entry.
    /// Retry artwork comes here too. It counts on its own sequence, so the
    /// import's late events, which carry `generation`, still land.
    fn start_fetch(&mut self) -> Task<Event> {
        let Some(name) = self.imported_name.clone() else {
            return Task::none();
        };
        self.fetch_sequence = self.fetch_sequence.wrapping_add(1);
        let sequence = self.fetch_sequence;
        let token = Token::new();
        self.fetch_token = Some(token.clone());
        self.token = None;
        self.fetching = true;
        self.fetch_failed = false;
        self.fetch_changed = false;
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flows-fetching-art"));
        self.error = None;
        let paths = self.paths.clone();
        // The Name as typed, since Import prefix has no separate title.
        let title = self.name.clone();
        let fetcher = self.fetcher.clone();
        let identity = self.identity;
        task::blocking_value(
            move || fetch_art_parts(&paths, &name, &title, identity, &token, &fetcher),
            // A worker that panicked counts as a failed fetch.
            move |result| {
                Event::ArtFetched(
                    sequence,
                    result.unwrap_or_else(|error| FetchParts {
                        art: Err(FetchError::Other(error)),
                        entries: Ok(()),
                        identity,
                    }),
                )
            },
        )
    }

    /// The fetch's result lands, and Working leaves, once the worker sees the
    /// token.
    fn skip_fetch(&mut self) {
        if self.fetching
            && let Some(token) = &self.fetch_token
            && !token.is_canceled()
        {
            token.cancel();
            self.status = Saying::said(|| tr!("flows-skipping-art"));
        }
    }

    fn skip_art(&mut self) -> Task<Event> {
        if self.step != Step::ArtFailed || self.busy() {
            return Task::none();
        }
        let Some(name) = self.imported_name.clone() else {
            return Task::none();
        };
        // Its desktop entries belong to whatever replaced the import, or
        // can't be told apart from a replacement's.
        if self.fetch_changed || self.entries_unreadable {
            self.fetch_changed = false;
            self.entries_unreadable = false;
            self.error = None;
            if self.fetch_art && !self.fetch_done {
                self.notes.push(Saying::said(|| tr!("flows-art-skipped")));
            }
            self.step = Step::Finished;
            return Task::none();
        }
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flow-prefix-refreshing"));
        self.error = None;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let paths = self.paths.clone();
        let identity = self.identity;
        task::blocking_value(
            move || refresh_entries(&paths, &name, identity, true),
            move |result| {
                Event::ArtSkipped(
                    generation,
                    result.unwrap_or_else(|error| Err(EntriesError::Failed(error))),
                )
            },
        )
    }

    /// Shows why the desktop entries weren't refreshed.
    fn entries_failed(&mut self, error: &EntriesError) {
        self.entries_unreadable = matches!(error, EntriesError::LibraryUnreadable(_));
        self.fetch_failed = false;
        self.error = Some(error.saying().clone());
    }

    /// The architectures a folder that doesn't record one can be. CrossOver
    /// has no 32-bit bottles.
    fn arch_picks(&self) -> Vec<Arch> {
        if self.capabilities.has(Feature::LinuxRunners) {
            vec![Arch::Win64, Arch::Win32]
        } else {
            vec![Arch::Win64]
        }
    }

    fn clear_review(&mut self) {
        self.review = None;
        self.recovery_path = None;
        if self.step == Step::Review {
            self.step = Step::Details;
        }
        self.error = None;
    }
}

fn runner_choices(paths: &Paths, capabilities: Capabilities) -> Result<RunnerListing, Saying> {
    let linux = capabilities.has(Feature::LinuxRunners);
    let global = GlobalConfig::load(paths).map_err(|error| Saying::top(&error))?;
    let runners = Runners::new(paths, &global).map_err(|error| Saying::top(&error))?;
    let listing = runners.list().map_err(|error| Saying::top(&error))?;
    let mut choices: Vec<_> = runners
        .candidates(&listing)
        .into_iter()
        // Only CrossOver runs Windows programs where Wine and Proton can't.
        .filter(|candidate| linux || candidate.kind == CandidateKind::CrossOver)
        .filter_map(|candidate| candidate.runner.ok())
        .map(|runner| choice(paths, runner))
        .collect();
    choices.sort_by(|a, b| a.selection.cmp(&b.selection));
    choices.dedup_by(|a, b| a.selection == b.selection);
    let default = choices
        .iter()
        .find(|runner| runner.selection == global.defaults.runner)
        .or_else(|| choices.first())
        .map(|runner| runner.selection.clone())
        .unwrap_or_default();
    Ok(RunnerListing {
        choices,
        default,
        fetch_kinds: !global.art.fetch.kinds().is_empty(),
    })
}

/// One of the Game or Software buttons, which Tab reaches like the newer
/// flows' answers.
fn answer_button(label: String, game: bool, palette: Palette) -> Element<'static, Event> {
    crate::focus_button::answer(
        secondary_button(label, palette)
            .on_press(Event::Game(game))
            .into(),
        true,
        if game { GAME_ID } else { SOFTWARE_ID },
        Event::Game(game),
    )
}

/// Software passes nothing, so its config is what an import always wrote.
fn import_settings(game: bool) -> Option<ImportedSettings> {
    game.then(|| ImportedSettings {
        tags: vec!["game".to_owned()],
        ..ImportedSettings::default()
    })
}

fn choice(paths: &Paths, runner: Runner) -> RunnerChoice {
    RunnerChoice {
        selection: runner.selection().to_owned(),
        name: runner.name().to_owned(),
        family: runner.family(),
        launcher: runner_label::launcher(paths, &runner),
    }
}

fn inspect_review(
    paths: &Paths,
    source: &str,
    name: &str,
    runner_selection: &str,
    adopt: bool,
    destination: &str,
    arch: Option<Arch>,
) -> Result<Review, Saying> {
    let source = paths
        .absolute(source)
        .map_err(|error| Saying::top(&error))?;
    let global = GlobalConfig::load(paths).map_err(|error| Saying::top(&error))?;
    let runner = Runners::new(paths, &global)
        .and_then(|runners| runners.resolve(runner_selection))
        .map_err(|error| Saying::top(&error))?;
    let inspection = match import::inspect(&source, Some(&runner), arch) {
        Ok(inspection) => (inspection, false),
        Err(error) if error.downcast_ref::<import::ArchUnknown>().is_some() && arch.is_none() => {
            let inspection = import::inspect(&source, Some(&runner), Some(Arch::Win64))
                .map_err(|error| Saying::top_of(&error))?;
            (inspection, true)
        }
        Err(error) => return Err(Saying::top_of(&error)),
    };
    let request = ImportRequest {
        source,
        name: name.to_owned(),
        runner: runner_selection.to_owned(),
        destination: if adopt || destination.trim().is_empty() {
            None
        } else {
            Some(
                paths
                    .absolute(destination)
                    .map_err(|error| Saying::top(&error))?,
            )
        },
        adopt,
        arch,
    };
    let destination = import::preflight(paths, &global, &request, &inspection.0)
        .map_err(|error| Saying::top_of(&error))?;
    Ok(Review {
        inspection: inspection.0,
        destination,
        runner_name: runner_label::labeled(runner.name(), runner_label::launcher(paths, &runner)),
        arch_missing: inspection.1,
    })
}

const GAME_ID: &str = "import-prefix-game";
const SOFTWARE_ID: &str = "import-prefix-software";

fn discard_prompt(palette: Palette) -> Element<'static, Event> {
    container(
        column![
            text(tr!("flow-prefix-discard-title"))
                .size(18)
                .color(palette.foreground),
            text(tr!("flow-prefix-discard-body")).color(palette.muted),
            row![
                secondary_button(tr!("flows-keep-editing"), palette).on_press(Event::KeepEditing),
                secondary_button(tr!("flows-discard"), palette).on_press(Event::Discard)
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .padding(24)
    .style(move |_| {
        container::Style::default()
            .background(palette.surface)
            .border(border::rounded(10).width(1).color(palette.border))
    })
    .center(Fill)
    .into()
}

#[cfg(test)]
mod art_tests;
#[cfg(test)]
mod capability_tests;
#[cfg(test)]
mod kind_tests;

#[cfg(test)]
mod tests {
    use crate::test_script::write_script;
    use std::ffi::OsString;
    use std::fs;

    use std::path::Path;

    use super::*;

    fn paths(root: &Path) -> Paths {
        let home = root.to_owned();
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap()
    }

    fn fake_runner(paths: &Paths) {
        let root = paths.default_runner_root().join("fake-wine").join("bin");
        fs::create_dir_all(&root).unwrap();
        for program in ["wine", "wineserver"] {
            let path = root.join(program);
            write_script(&path, "#!/bin/sh\nexit 0\n");
        }
    }

    #[test]
    fn one_opened_on_a_prefix_doesnt_leave_to_add() {
        let root = tempfile::tempdir().unwrap();
        let source = prefix(root.path(), Some(Arch::Win64));
        let mut page =
            Page::in_place(paths(root.path()), Capabilities::current(), &source, "old").0;
        let _ = page.update_with_key_availability(Event::Name("other".into()), false);
        let _ = page.update_with_key_availability(Event::Back, false);
        assert!(page.discard_prompt && page.action.is_none());
        let _ = page.update_with_key_availability(Event::Discard, false);
        assert!(matches!(
            page.action,
            Some(super::super::Action::Library {
                name: None,
                launch: false
            })
        ));
    }

    fn prefix(root: &Path, arch: Option<Arch>) -> PathBuf {
        let prefix = root.join("source-prefix");
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        let marker = arch.map_or(String::new(), |arch| format!("#arch={}\n", arch.as_str()));
        fs::write(
            prefix.join("system.reg"),
            format!("WINE REGISTRY Version 2\n{marker}"),
        )
        .unwrap();
        prefix
    }

    fn request(review: &Review) -> ImportRequest {
        ImportRequest {
            source: review.inspection.source_root.clone(),
            name: "imported".to_owned(),
            runner: "fake-wine".to_owned(),
            destination: Some(review.destination.clone()),
            adopt: false,
            arch: Some(review.inspection.arch),
        }
    }

    #[test]
    fn a_second_browse_leaves_the_first_one_open() {
        let root = tempfile::tempdir().unwrap();
        let (mut page, _) = Page::new(paths(root.path()));
        for browse in [|| Event::PickSource, || Event::PickDestination] {
            crate::picker::tests::browse_twice(
                &mut page,
                |page| page.update_with_key_availability(browse(), false),
                |page| page.generation,
            );
        }
    }

    #[test]
    fn review_is_read_only_and_stale_source_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        let source = prefix(root.path(), Some(Arch::Win64));
        let review = inspect_review(
            &paths,
            source.to_str().unwrap(),
            "imported",
            "fake-wine",
            false,
            "",
            None,
        )
        .unwrap();
        assert_eq!(review.inspection.layout, import::ImportLayout::Wine);
        assert!(!review.destination.exists());
        assert!(!paths.environment_config("imported").exists());

        fs::write(
            source.join("system.reg"),
            "WINE REGISTRY Version 2\n#arch=win64\nchanged\n",
        )
        .unwrap();
        let error = import::execute_reviewed(
            &paths,
            &GlobalConfig::default(),
            request(&review),
            Some(&review.inspection),
            None,
            &Token::new(),
            |_| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("changed"));
        assert!(!review.destination.exists());
        assert!(!paths.environment_config("imported").exists());
    }

    #[test]
    fn canceled_copy_does_not_register_or_publish_prefix() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        let source = prefix(root.path(), Some(Arch::Win64));
        let review = inspect_review(
            &paths,
            source.to_str().unwrap(),
            "imported",
            "fake-wine",
            false,
            "",
            None,
        )
        .unwrap();
        let token = Token::new();
        token.cancel();
        let result = import::execute_reviewed(
            &paths,
            &GlobalConfig::default(),
            request(&review),
            Some(&review.inspection),
            None,
            &token,
            |_| {},
        );
        assert!(result.is_err());
        assert!(!review.destination.exists());
        assert!(!paths.environment_config("imported").exists());
    }

    #[test]
    fn missing_architecture_is_requested_only_when_inspection_cannot_detect_it() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        let source = prefix(root.path(), None);
        let review = inspect_review(
            &paths,
            source.to_str().unwrap(),
            "imported",
            "fake-wine",
            true,
            "",
            None,
        )
        .unwrap();
        assert!(review.arch_missing);
        assert_eq!(review.inspection.arch, Arch::Win64);
        assert!(!paths.environment_config("imported").exists());
    }

    #[test]
    fn submit_uses_the_visible_primary_action_and_ignores_busy_pages() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        let source = prefix(root.path(), Some(Arch::Win64));
        let mut page = Page::new(paths).0;
        page.source = source.display().to_string();
        page.name = "imported".to_owned();
        page.runner = "fake-wine".to_owned();
        let _task = page.submit(false);
        assert_eq!(page.step, Step::Working);
        drop(_task);

        let review = inspect_review(
            &page.paths,
            &page.source,
            &page.name,
            &page.runner,
            false,
            "",
            None,
        )
        .unwrap();
        page.step = Step::Review;
        page.review = Some(review);
        let _task = page.submit(false);
        assert_eq!(page.status, "Importing prefix...");
        drop(_task);

        page.action = None;
        let status = page.status.clone();
        let _task = page.submit(false);
        assert!(page.action.is_none());
        assert_eq!(page.status, status);
    }

    #[test]
    fn back_is_at_the_top_and_the_forward_action_is_pinned_at_the_bottom() {
        use crate::layout_probe::{
            assert_back_on_top_and_forward_pinned, bounds_at, click_at, probe,
        };

        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        let source = prefix(root.path(), Some(Arch::Win64));
        let mut page = Page::new(paths).0;
        page.source = source.display().to_string();
        page.name = "imported".to_owned();
        page.runner = "fake-wine".to_owned();
        let review = inspect_review(
            &page.paths,
            &page.source,
            &page.name,
            &page.runner,
            false,
            "",
            None,
        )
        .unwrap();
        for (label, step, retained) in [
            ("details", Step::Details, false),
            ("review", Step::Review, false),
            ("review with a retained copy", Step::Review, true),
        ] {
            page.step = step;
            page.review = Some(review.clone());
            page.recovery_path = retained.then(|| root.path().join("retained"));
            for (width, height) in [(280.0, 240.0), (900.0, 240.0), (900.0, 720.0)] {
                let inset = iced::Rectangle::new(
                    iced::Point::new(24.0, 24.0),
                    iced::Size::new(width - 48.0, height - 48.0),
                );
                let mut view = page.view_with_key_availability(Palette::DARK, false);
                let probe = probe(&mut view, iced::Size::new(width, height));
                let case = format!("{label} at {width}x{height}");
                assert_back_on_top_and_forward_pinned(&probe, inset, &case);
                let spilled = probe.outside(inset);
                assert!(spilled.is_empty(), "{case}: {spilled:?}");
            }
            let size = iced::Size::new(900.0, 720.0);
            let view = || page.view_with_key_availability(Palette::DARK, false);
            let forward = if step == Step::Details {
                "Next"
            } else {
                "Import"
            };
            assert_eq!(click_at(view(), size, &[0, 0, 0]), ["Back"], "{label}");
            if !retained {
                assert_eq!(click_at(view(), size, &[0, 2, 0]), [forward], "{label}");
            }
            if retained {
                // Beside Import at a normal width, wrapped under it when narrow.
                for (width, wrapped) in [(900.0, false), (280.0, true)] {
                    let mut strip = view();
                    let size = iced::Size::new(width, 720.0);
                    let probe = probe(&mut strip, size);
                    let import = bounds_at(&probe.node, &[0, 2, 0, 0]);
                    let kept = bounds_at(&probe.node, &[0, 2, 0, 1]);
                    if wrapped {
                        assert!(
                            kept.y >= import.y + import.height - 0.01,
                            "{import:?} {kept:?}"
                        );
                    } else {
                        assert!(
                            kept.x >= import.x + import.width - 0.01,
                            "{import:?} {kept:?}"
                        );
                    }
                    assert_eq!(
                        click_at(view(), size, &[0, 2, 0, 0]),
                        ["Import"],
                        "{label} at {width}"
                    );
                    assert_eq!(
                        click_at(view(), size, &[0, 2, 0, 1]),
                        ["UseRetained"],
                        "{label} at {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_second_back_dismisses_the_discard_prompt_and_keeps_the_draft() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page::new(paths(root.path())).0;
        let _ = page.update_with_key_availability(Event::Name("draft".to_owned()), false);
        let _ = page.update_with_key_availability(Event::Back, false);
        assert!(page.discard_prompt);
        // Esc sends Back again, which must answer the prompt like Keep editing.
        let _ = page.update_with_key_availability(Event::Back, false);
        assert!(!page.discard_prompt);
        assert_eq!(page.name, "draft");
        assert!(page.dirty);
        assert_eq!(page.step, Step::Details);
        assert!(page.take_action().is_none());
    }

    fn art_failed_page(root: &Path) -> Page {
        let mut page = Page::new(paths(root)).0;
        page.imported_name = Some("imported".to_owned());
        page.step = Step::ArtFailed;
        page
    }

    #[test]
    fn retry_artwork_that_succeeds_finishes() {
        let root = tempfile::tempdir().unwrap();
        let mut page = art_failed_page(root.path());
        let _ = page.update_with_key_availability(Event::RetryArt, false);
        assert!(page.busy());
        let generation = page.generation;
        let _ = page.update_with_key_availability(Event::ArtRetried(generation, Ok(())), false);
        assert_eq!(page.step, Step::Finished);
        assert!(!page.busy());
        assert!(page.error.is_none());
    }

    #[test]
    fn retry_artwork_that_fails_returns_to_art_failed() {
        let root = tempfile::tempdir().unwrap();
        let mut page = art_failed_page(root.path());
        let _ = page.update_with_key_availability(Event::RetryArt, false);
        let generation = page.generation;
        let _ = page.update_with_key_availability(
            Event::ArtRetried(
                generation,
                Err(EntriesError::Failed("boom".to_owned().into())),
            ),
            false,
        );
        assert_eq!(page.step, Step::ArtFailed);
        assert_eq!(page.error.as_deref(), Some("boom"));
        assert!(!page.busy());
    }

    #[test]
    fn a_stale_retry_result_is_ignored() {
        let root = tempfile::tempdir().unwrap();
        let mut page = art_failed_page(root.path());
        let _ = page.update_with_key_availability(Event::RetryArt, false);
        let stale = page.generation.wrapping_sub(1);
        let _ = page.update_with_key_availability(
            Event::ArtRetried(stale, Err(EntriesError::Failed("stale".to_owned().into()))),
            false,
        );
        assert_eq!(page.step, Step::Working);
        assert!(page.busy());
        assert!(page.token.is_some());
        assert!(page.error.is_none());
    }
}
