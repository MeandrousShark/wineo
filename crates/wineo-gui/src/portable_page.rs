use crate::ui::text_input;
use std::path::{Path, PathBuf};
use wineo_core::text::{Message as CoreMessage, Text as CoreText};

use iced::widget::{column, container, row, scrollable, text};
use iced::{Element, Fill, Task};
use wineo_core::cancel::Token;
use wineo_core::config::{GlobalConfig, Kind};
use wineo_core::environment::Environment;
use wineo_core::import::ImportProgress;
use wineo_core::paths::Paths;
use wineo_core::portable::{self, CopyEvent, CopyInspection, NativeCopyInspection, Storage};
use wineo_core::runners::Runners;

use crate::chips::input_style;
use crate::language::{self, Saying, tr};
use crate::task;
use crate::theme::Palette;
use crate::ui::{ScrollStyle, accent_base, secondary_button};

#[derive(Debug, Clone)]
pub(crate) enum Event {
    SourceLoaded(Result<bool, Saying>),
    Folder(String),
    Browse,
    Picked(u64, Result<Option<PathBuf>, Saying>),
    Review,
    Submit,
    ReviewLoaded(u64, Result<Box<Review>, Saying>),
    Progress(u64, Saying),
    Publishing(u64),
    /// The copy fell back to default settings and says why.
    Warning(u64, CoreMessage),
    Copy,
    CopyFinished(u64, Result<(), Saying>),
    CopyAnother,
    Cancel,
    Back,
    KeepEditing,
    Discard,
}

impl Event {
    pub(crate) fn starts_work(&self) -> bool {
        matches!(self, Self::Review | Self::Copy | Self::Submit)
    }

    pub(crate) fn is_input(&self) -> bool {
        matches!(
            self,
            Self::Folder(_)
                | Self::Browse
                | Self::Review
                | Self::Submit
                | Self::Copy
                | Self::CopyAnother
                | Self::Cancel
                | Self::Back
                | Self::KeepEditing
                | Self::Discard
        )
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Review {
    Wine(Box<CopyInspection>),
    Native(Box<NativeCopyInspection>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Details,
    Inspecting,
    Review,
    Copying,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Back,
}

pub(crate) struct Page {
    paths: Paths,
    source: String,
    folder: String,
    native: Option<bool>,
    source_error: Option<Saying>,
    review: Option<Review>,
    step: Step,
    generation: u64,
    token: Option<Token>,
    status: Saying,
    error: Option<Saying>,
    dirty: bool,
    discard_prompt: bool,
    finishing: bool,
    action: Option<Action>,
    outcome: Option<String>,
    warnings: Vec<Saying>,
}

impl Page {
    /// Which step is up, which is when its review or confirmation arrives.
    pub(crate) fn screen(&self) -> impl std::hash::Hash {
        (std::mem::discriminant(&self.step), self.discard_prompt)
    }

    pub(crate) fn new(paths: Paths, name: String) -> (Self, Task<Event>) {
        let page = Self {
            paths: paths.clone(),
            source: name.clone(),
            folder: String::new(),
            native: None,
            source_error: None,
            review: None,
            step: Step::Details,
            generation: 0,
            token: None,
            status: Saying::default(),
            error: None,
            dirty: false,
            discard_prompt: false,
            finishing: false,
            action: None,
            outcome: None,
            warnings: Vec::new(),
        };
        let load = task::blocking(
            move || {
                Environment::load(&paths, &name)
                    .map_err(|error| Saying::top(&error))
                    .and_then(|environment| match &environment.config.kind {
                        Kind::Wine(_) => Ok(false),
                        Kind::Native => Ok(true),
                        Kind::Proxied(_) => Err(Saying::top(&environment.config.no_prefix(&name))),
                    })
            },
            Event::SourceLoaded,
        );
        (page, load)
    }

    pub(crate) fn update(&mut self, event: Event) -> Task<Event> {
        match event {
            Event::Submit => self.submit(),
            Event::SourceLoaded(Ok(native)) => {
                self.native = Some(native);
                Task::none()
            }
            Event::SourceLoaded(Err(error)) => {
                self.source_error = Some(error);
                Task::none()
            }
            Event::Folder(folder) => {
                if folder != self.folder {
                    self.folder = folder;
                    self.dirty = true;
                    self.clear_review();
                }
                Task::none()
            }
            Event::Browse => {
                let Some(turn) = crate::picker::turn() else {
                    return Task::none();
                };

                self.generation = self.generation.wrapping_add(1);
                let generation = self.generation;
                crate::picker::pick(turn, tr!("portable-choose-folder"), true)
                    .map(move |result| Event::Picked(generation, result))
            }
            Event::Picked(generation, _) if generation != self.generation => Task::none(),
            Event::Picked(_, Ok(Some(path))) => {
                self.folder = path.display().to_string();
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::Picked(_, Ok(None)) => Task::none(),
            Event::Picked(_, Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Event::Review => self.begin_review(),
            Event::ReviewLoaded(generation, result) => {
                if generation != self.generation || self.step != Step::Inspecting {
                    return Task::none();
                }
                self.token = None;
                self.outcome = Some(self.source.clone());
                match result {
                    Ok(review) => {
                        self.review = Some(*review);
                        self.step = Step::Review;
                        self.error = None;
                    }
                    Err(error) => {
                        self.step = Step::Details;
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            Event::Progress(generation, status) => {
                if generation == self.generation
                    && matches!(self.step, Step::Inspecting | Step::Copying)
                {
                    self.status = status;
                }
                Task::none()
            }
            Event::Publishing(generation) => {
                if generation == self.generation && self.step == Step::Copying {
                    self.finishing = true;
                    self.status = Saying::said(|| tr!("portable-finishing"));
                }
                Task::none()
            }
            Event::Warning(generation, warning) => {
                // It can come after the copy's end, which is sent another way.
                if generation == self.generation
                    && matches!(self.step, Step::Copying | Step::Finished)
                {
                    self.warnings.push(Saying::from(warning).one_line());
                }
                Task::none()
            }
            Event::Copy => self.begin_copy(),
            Event::CopyAnother => {
                if self.step == Step::Finished {
                    self.folder.clear();
                    self.review = None;
                    self.step = Step::Details;
                    self.status.clear();
                    self.error = None;
                    self.dirty = false;
                    self.outcome = None;
                    self.warnings.clear();
                }
                Task::none()
            }
            Event::CopyFinished(generation, result) => {
                if generation != self.generation || self.step != Step::Copying {
                    return Task::none();
                }
                self.token = None;
                self.finishing = false;
                self.outcome = Some(self.source.clone());
                match result {
                    Ok(()) => {
                        self.step = Step::Finished;
                        self.error = None;
                    }
                    Err(error) => {
                        self.step = Step::Review;
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            Event::Cancel => {
                self.cancel();
                Task::none()
            }
            Event::Back => self.back(),
            Event::KeepEditing => {
                self.discard_prompt = false;
                Task::none()
            }
            Event::Discard => {
                self.discard_prompt = false;
                self.folder.clear();
                self.dirty = false;
                self.clear_review();
                self.action = Some(Action::Back);
                Task::none()
            }
        }
    }

    pub(crate) fn view(&self, palette: Palette, busy: bool) -> Element<'_, Event> {
        let can_edit = !busy && !self.busy() && self.paths.portable_root().is_none();
        let body = match self.step {
            Step::Details => self.details(palette, can_edit),
            Step::Inspecting | Step::Copying => column![
                text(&self.status).color(palette.muted),
                secondary_button(
                    if self.finishing {
                        tr!("portable-finishing")
                    } else {
                        tr!("pages-cancel")
                    },
                    palette
                )
                .on_press_maybe((!self.finishing).then_some(Event::Cancel)),
            ]
            .spacing(14)
            .into(),
            Step::Review => self.review_view(palette, !busy),
            Step::Finished => self.finished_view(palette),
        };
        let mut content = column![
            text(tr!("portable-title"))
                .size(22)
                .color(palette.foreground),
            body
        ]
        .spacing(18)
        .max_width(820);
        if let Some(error) = &self.source_error {
            content = content.push(text(error.whole()).size(13).color(palette.danger));
        }
        if let Some(error) = &self.error {
            content = content.push(text(error.whole()).size(13).color(palette.danger));
        }
        let base: Element<'_, Event> =
            container(scrollable(content).wineo_style(palette).height(Fill))
                .padding(24)
                .width(Fill)
                .height(Fill)
                .into();
        if self.discard_prompt {
            iced::widget::stack![base, discard_prompt(palette)].into()
        } else {
            base
        }
    }

    pub(crate) fn busy(&self) -> bool {
        matches!(self.step, Step::Inspecting | Step::Copying)
    }

    pub(crate) fn finishing(&self) -> bool {
        self.finishing
    }

    /// Puts the copy where it publishes, so a test can see what waits on it.
    #[cfg(test)]
    pub(crate) fn set_finishing(&mut self) {
        self.finishing = true;
    }

    pub(crate) fn cancel(&mut self) {
        if self.finishing {
            return;
        }
        if let Some(token) = &self.token {
            token.cancel();
            self.status = Saying::said(|| tr!("portable-canceling"));
        }
    }

    pub(crate) fn submit(&mut self) -> Task<Event> {
        match self.step {
            Step::Details => self.begin_review(),
            Step::Review => self.begin_copy(),
            Step::Finished => {
                self.action = Some(Action::Back);
                Task::none()
            }
            Step::Inspecting | Step::Copying => Task::none(),
        }
    }

    pub(crate) fn back(&mut self) -> Task<Event> {
        match self.step {
            Step::Details => {
                if self.dirty {
                    self.discard_prompt = true;
                } else {
                    self.action = Some(Action::Back);
                }
                Task::none()
            }
            Step::Review => {
                self.step = Step::Details;
                self.error = None;
                Task::none()
            }
            Step::Finished => {
                self.action = Some(Action::Back);
                Task::none()
            }
            Step::Inspecting | Step::Copying => Task::none(),
        }
    }

    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.action.take()
    }

    pub(crate) fn take_outcome(&mut self) -> Option<String> {
        self.outcome.take()
    }

    pub(crate) fn success_message(&self) -> Option<Saying> {
        (self.step == Step::Finished).then(|| {
            let folder = self
                .review
                .as_ref()
                .map(review_folder)
                .unwrap_or_else(|| self.folder.clone());
            let name = self.source.clone();
            Saying::said(move || {
                tr!(
                    "portable-copied-to",
                    name = name.as_str(),
                    folder = folder.as_str()
                )
            })
        })
    }

    fn details(&self, palette: Palette, enabled: bool) -> Element<'_, Event> {
        let source_root = self.paths.portable_root().is_some();
        let mut fields = column![
            text(tr!("portable-source", name = self.source.as_str())).color(palette.muted),
            text(tr!("portable-folder")).color(palette.foreground),
            row![
                text_input(&tr!("portable-folder-placeholder"), &self.folder)
                    .on_input_maybe(enabled.then_some(Event::Folder))
                    .width(Fill)
                    .padding(8)
                    .style(move |_, status| input_style(palette, status)),
                secondary_button(tr!("pages-browse"), palette)
                    .on_press_maybe(enabled.then_some(Event::Browse)),
            ]
            .spacing(8),
        ]
        .spacing(8);
        if source_root {
            fields = fields.push(
                text(tr!("portable-from-standard"))
                    .size(13)
                    .color(palette.warning),
            );
        }
        fields = fields.push(
            row![
                secondary_button(tr!("pages-back"), palette)
                    .on_press_maybe((!self.busy()).then_some(Event::Back)),
                accent_base(tr!("portable-review"), palette.primary).on_press_maybe(
                    (enabled && self.native.is_some() && self.source_error.is_none())
                        .then_some(Event::Review)
                ),
            ]
            .spacing(8),
        );
        fields.into()
    }

    fn review_view(&self, palette: Palette, enabled: bool) -> Element<'_, Event> {
        let mut content = column![
            text(tr!("portable-copy-name", name = self.source.as_str()))
                .size(18)
                .color(palette.foreground)
        ]
        .spacing(8);
        if let Some(review) = &self.review {
            content = push_review(content, review, palette);
        } else {
            content = content.push(text(tr!("portable-preparing")).color(palette.muted));
        }
        content = content.push(
            row![
                secondary_button(tr!("pages-back"), palette)
                    .on_press_maybe(enabled.then_some(Event::Back)),
                secondary_button(tr!("portable-review-again"), palette)
                    .on_press_maybe(enabled.then_some(Event::Review)),
                accent_base(tr!("portable-copy"), palette.primary)
                    .on_press_maybe((enabled && self.review.is_some()).then_some(Event::Copy)),
            ]
            .spacing(8),
        );
        content.into()
    }

    fn finished_view(&self, palette: Palette) -> Element<'_, Event> {
        let folder = self
            .review
            .as_ref()
            .map(review_folder)
            .unwrap_or_else(|| self.folder.clone());
        let mut content = column![
            text(tr!("portable-copied", name = self.source.as_str())).color(palette.success),
            text(folder).color(palette.foreground),
            text(tr!("portable-unchanged")).color(palette.muted),
        ]
        .spacing(8);
        if let Some(review) = &self.review {
            content = push_warnings(content, review, palette);
        }
        for warning in &self.warnings {
            let warning = warning
                .worded()
                .within(|warning| tr!("portable-warning", warning = warning));
            content = content.push(text(warning).color(palette.warning));
        }
        content = content.push(
            row![
                secondary_button(tr!("portable-another"), palette).on_press(Event::CopyAnother),
                secondary_button(tr!("pages-back"), palette).on_press(Event::Back),
            ]
            .spacing(8),
        );
        content.into()
    }

    fn begin_review(&mut self) -> Task<Event> {
        if self.busy() || self.paths.portable_root().is_some() {
            return Task::none();
        }
        if self.source_error.is_some() || self.native.is_none() {
            self.error = Some(Saying::said(|| tr!("portable-source-failed")));
            return Task::none();
        }
        if self.folder.trim().is_empty() {
            self.error = Some(Saying::said(|| tr!("portable-choose-error")));
            return Task::none();
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let paths = self.paths.clone();
        let folder = self.folder.trim().to_owned();
        let source = self.source.clone();
        let token = Token::new();
        self.token = Some(token.clone());
        self.step = Step::Inspecting;
        self.status = Saying::said(|| tr!("portable-waiting"));
        self.error = None;
        self.outcome = None;
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        let progress_generation = generation;
        let work = Task::perform(
            async move {
                task::join(
                    move || {
                        let to = explicit_destination(&folder)
                            .map_err(|error| Saying::top_of(&error))?;
                        reviewed(inspect_copy(
                            &paths,
                            &to,
                            &source,
                            &token,
                            |runner, prefix, token| runner.wait_idle_for_copy(prefix, token),
                            |progress| send_progress(&sender, progress_generation, progress),
                        ))
                    },
                    |error| Saying::top(&error),
                )
                .await
            },
            move |result| Event::ReviewLoaded(generation, result.map(Box::new)),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn begin_copy(&mut self) -> Task<Event> {
        if self.step != Step::Review || self.busy() {
            return Task::none();
        }
        let Some(review) = self.review.clone() else {
            return Task::none();
        };
        let folder = review_folder(&review);
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let paths = self.paths.clone();
        let token = Token::new();
        self.token = Some(token.clone());
        self.step = Step::Copying;
        self.status = Saying::said(|| tr!("portable-rechecking"));
        self.error = None;
        self.finishing = false;
        self.outcome = None;
        self.warnings.clear();
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        let progress_generation = generation;
        let work = Task::perform(
            async move {
                task::join(
                    move || {
                        let to = explicit_destination(&folder)?;
                        let mut copied = 0_u64;
                        match review {
                            Review::Wine(review) => {
                                let global = GlobalConfig::load(&paths)?;
                                portable::execute_reviewed_with(
                                    &paths,
                                    &to,
                                    &global,
                                    &review,
                                    &token,
                                    |event| {
                                        send_copy_event(
                                            &sender,
                                            progress_generation,
                                            event,
                                            &mut copied,
                                        )
                                    },
                                )?;
                            }
                            Review::Native(review) => {
                                portable::execute_native_with(
                                    &paths,
                                    &to,
                                    &review,
                                    &token,
                                    |event| {
                                        send_copy_event(
                                            &sender,
                                            progress_generation,
                                            event,
                                            &mut copied,
                                        )
                                    },
                                )?;
                            }
                        }
                        Ok::<_, anyhow::Error>(())
                    },
                    anyhow::Error::from,
                )
                .await
                .map_err(|error| Saying::top_of(&error))
            },
            move |result| Event::CopyFinished(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn clear_review(&mut self) {
        self.review = None;
        if self.step == Step::Review {
            self.step = Step::Details;
        }
        self.error = None;
    }
}

fn explicit_destination(folder: &str) -> anyhow::Result<Paths> {
    Ok(Paths::from_env(Some(Path::new(folder)))?)
}

/// What the page shows of a review, or of one canceled before it began.
fn reviewed(result: anyhow::Result<Option<Review>>) -> Result<Review, Saying> {
    result
        .map_err(|error| Saying::top_of(&error))?
        .ok_or_else(|| Saying::said(|| tr!("portable-canceled-waiting")))
}

/// None when it was canceled while waiting for the source to become idle.
fn inspect_copy(
    paths: &Paths,
    to: &Paths,
    source: &str,
    token: &Token,
    wait: impl FnOnce(&wineo_core::runner::Runner, &Path, &Token) -> wineo_core::error::Result<()>,
    progress: impl FnMut(ImportProgress),
) -> anyhow::Result<Option<Review>> {
    let environment = Environment::load(paths, source)?;
    if let Kind::Proxied(_) = environment.config.kind {
        return Err(environment.config.no_prefix(source).into());
    }
    if let Some(wine) = environment.config.wine() {
        let global = GlobalConfig::load(paths)?;
        let (runner, _build_guard) =
            Runners::new(paths, &global)?.resolve_locked(paths, &wine.runner)?;
        let prefix = environment.prefix(paths)?;
        wait(&runner, &prefix, token)?;
        if token.is_canceled() {
            return Ok(None);
        }
        let review = portable::inspect_with(paths, to, &global, source, token, progress)?;
        Ok(Some(Review::Wine(Box::new(review))))
    } else {
        let review = portable::inspect_native_with(paths, to, source, token, progress)?;
        Ok(Some(Review::Native(Box::new(review))))
    }
}

fn send_progress(
    sender: &iced::futures::channel::mpsc::UnboundedSender<Event>,
    generation: u64,
    progress: ImportProgress,
) {
    let status = match progress {
        ImportProgress::Checking { entries } if entries.is_multiple_of(250) => {
            Some(Saying::said(move || {
                tr!("portable-progress-checking", count = entries)
            }))
        }
        ImportProgress::Checking { .. } => None,
        ImportProgress::Started { entries } => Some(Saying::said(move || {
            tr!("portable-progress-copying", count = entries)
        })),
        ImportProgress::Copied { .. } => None,
        ImportProgress::Finished { entries } => Some(Saying::said(move || {
            tr!("portable-progress-checked", count = entries)
        })),
        ImportProgress::Warning(warning) => Some(warning.into()),
    };
    if let Some(status) = status {
        let _ = sender.unbounded_send(Event::Progress(generation, status));
    }
}

fn send_copy_event(
    sender: &iced::futures::channel::mpsc::UnboundedSender<Event>,
    generation: u64,
    event: CopyEvent,
    copied: &mut u64,
) {
    match event {
        CopyEvent::Progress(ImportProgress::Copied { .. }) => {
            *copied += 1;
            if (*copied).is_multiple_of(100) {
                let copied = *copied;
                let _ = sender.unbounded_send(Event::Progress(
                    generation,
                    Saying::said(move || tr!("portable-progress-copied-so-far", count = copied)),
                ));
            }
        }
        CopyEvent::Progress(ImportProgress::Finished { entries }) => {
            let _ = sender.unbounded_send(Event::Progress(
                generation,
                Saying::said(move || tr!("portable-progress-copied", count = entries)),
            ));
        }
        CopyEvent::Progress(progress) => send_progress(sender, generation, progress),
        CopyEvent::Publishing => {
            let _ = sender.unbounded_send(Event::Publishing(generation));
        }
        CopyEvent::Warning(warning) => {
            let _ = sender.unbounded_send(Event::Warning(generation, warning));
        }
    }
}

fn push_review<'a>(
    mut content: iced::widget::Column<'a, Event>,
    review: &Review,
    palette: Palette,
) -> iced::widget::Column<'a, Event> {
    match review {
        Review::Wine(review) => {
            content = content
                .push(label(
                    tr!(
                        "portable-source-prefix",
                        path = review.source_root.display().to_string()
                    ),
                    palette,
                ))
                .push(label(
                    tr!(
                        "portable-folder-line",
                        path = review.folder.display().to_string()
                    ),
                    palette,
                ))
                .push(label(
                    tr!(
                        "portable-destination-prefix",
                        path = review.destination.display().to_string()
                    ),
                    palette,
                ))
                .push(label(
                    tr!(
                        "portable-runner-layout",
                        runner = review.runner.as_str(),
                        layout = crate::words::prefix_layout(review.layout)
                    ),
                    palette,
                ))
                .push(label(
                    tr!("portable-targets", list = list_or_none(&review.targets)),
                    palette,
                ))
                .push(label(
                    tr!("portable-snapshots", list = list_or_none(&review.snapshots)),
                    palette,
                ))
                .push(label(tr!("portable-art-copied"), palette))
                .push(label(tr!("portable-desktop-disabled"), palette));
            content = push_copy_policy(
                content,
                review.first_copy,
                review.copies_global_config,
                &review.copied_templates,
                palette,
            );
            match review.storage {
                Storage::Reflink => {}
                Storage::FullCopy => {
                    content = content
                        .push(label(tr!("portable-full-space"), palette).color(palette.warning))
                }
                Storage::Unknown => {
                    content = content.push(
                        label(tr!("portable-reflink-unknown"), palette).color(palette.warning),
                    )
                }
            }
            if !review.snapshots.is_empty() {
                content = content.push(label(tr!("portable-snapshots-reflinks"), palette));
            }
            content = push_values(
                content,
                tr!("portable-changed-settings"),
                &changes(&review.changed_settings),
                palette,
            );
            content = push_values(
                content,
                tr!("portable-external-paths"),
                &review.external_target_paths,
                palette,
            );
            content = push_values(
                content,
                tr!("portable-literal-paths"),
                &review.literal_source_paths,
                palette,
            );
            content = push_values(
                content,
                tr!("portable-external-files"),
                &review
                    .external_dependencies
                    .iter()
                    .map(|link| format!("{} -> {}", link.source.display(), link.target.display()))
                    .collect::<Vec<_>>(),
                palette,
            );
            content = push_values(
                content,
                tr!("portable-snapshot-links"),
                &review
                    .snapshot_links
                    .iter()
                    .map(|link| format!("{} -> {}", link.source.display(), link.target.display()))
                    .collect::<Vec<_>>(),
                palette,
            );
        }
        Review::Native(review) => {
            content = content
                .push(label(
                    tr!("portable-source", name = review.name.as_str()),
                    palette,
                ))
                .push(label(
                    tr!(
                        "portable-folder-line",
                        path = review.folder.display().to_string()
                    ),
                    palette,
                ))
                .push(label(
                    tr!("portable-targets", list = list_or_none(&review.targets)),
                    palette,
                ))
                .push(label(tr!("portable-program-files"), palette).color(palette.warning))
                .push(label(tr!("portable-art-copied"), palette))
                .push(label(tr!("portable-desktop-disabled"), palette));
            content = push_copy_policy(
                content,
                review.first_copy,
                review.copies_global_config,
                &review.copied_templates,
                palette,
            );
            content = push_values(
                content,
                tr!("portable-changed-settings"),
                &changes(&review.changed_settings),
                palette,
            );
            content = push_values(
                content,
                tr!("portable-external-paths"),
                &review.external_target_paths,
                palette,
            );
        }
    }
    content
}

fn push_copy_policy<'a>(
    mut content: iced::widget::Column<'a, Event>,
    first_copy: bool,
    copies_global_config: bool,
    templates: &[String],
    palette: Palette,
) -> iced::widget::Column<'a, Event> {
    if first_copy {
        content = content.push(label(
            if copies_global_config {
                tr!("portable-first-with-config")
            } else {
                tr!("portable-first-no-config")
            },
            palette,
        ));
        content = push_values(content, tr!("portable-templates"), templates, palette);
    } else {
        content = content.push(label(tr!("portable-keeps-config"), palette));
    }
    content
}

fn push_warnings<'a>(
    mut content: iced::widget::Column<'a, Event>,
    review: &Review,
    palette: Palette,
) -> iced::widget::Column<'a, Event> {
    let warnings = match review {
        Review::Wine(review) => {
            let mut warnings = Vec::new();
            if review.storage == Storage::FullCopy {
                warnings.push(tr!("portable-took-full-space"));
            } else if review.storage == Storage::Unknown {
                warnings.push(tr!("portable-reflink-was-unknown"));
            }
            if !review.external_dependencies.is_empty()
                || !review.external_target_paths.is_empty()
                || !review.literal_source_paths.is_empty()
            {
                warnings.push(tr!("portable-still-original"));
            }
            if !review.snapshot_links.is_empty() {
                warnings.push(tr!("portable-still-snapshot-links"));
            }
            warnings
        }
        Review::Native(review) => {
            let mut warnings = vec![tr!("portable-program-files")];
            if !review.external_target_paths.is_empty() {
                warnings.push(tr!("portable-still-outside"));
            }
            warnings
        }
    };
    for warning in warnings {
        content = content.push(label(warning, palette).color(palette.warning));
    }
    content
}

fn review_folder(review: &Review) -> String {
    match review {
        Review::Wine(review) => review.folder.display().to_string(),
        Review::Native(review) => review.folder.display().to_string(),
    }
}

/// What the copy's config changes, in the language in effect.
fn changes(settings: &[CoreText]) -> Vec<String> {
    settings.iter().map(language::text).collect()
}

fn list_or_none(values: &[String]) -> String {
    if values.is_empty() {
        tr!("pages-none")
    } else {
        language::list(values)
    }
}

fn push_values<'a>(
    mut content: iced::widget::Column<'a, Event>,
    title: String,
    values: &[String],
    palette: Palette,
) -> iced::widget::Column<'a, Event> {
    content = content.push(label(title, palette));
    if values.is_empty() {
        content = content.push(label(tr!("pages-none"), palette));
    } else {
        for value in values {
            content = content.push(label(value.clone(), palette));
        }
    }
    content
}

fn label<'a>(value: String, palette: Palette) -> iced::widget::Text<'a> {
    text(value).size(13).color(palette.foreground)
}

fn discard_prompt(palette: Palette) -> Element<'static, Event> {
    container(
        column![
            text(tr!("portable-discard-title"))
                .size(18)
                .color(palette.foreground),
            text(tr!("portable-discard-note")).color(palette.muted),
            row![
                secondary_button(tr!("portable-keep-editing"), palette)
                    .on_press(Event::KeepEditing),
                secondary_button(tr!("pages-discard"), palette).on_press(Event::Discard),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .padding(24)
    .style(move |_| {
        iced::widget::container::Style::default()
            .background(palette.surface)
            .border(iced::border::rounded(10).width(1).color(palette.border))
    })
    .center(Fill)
    .into()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::ffi::OsString;

    use super::*;

    /// What the page shows of `warning` once the copy it came from is done.
    pub(crate) fn finished_with(paths: &Paths, warning: CoreMessage) -> String {
        let (mut page, _) = Page::new(paths.clone(), "origin".into());
        page.step = Step::Copying;
        let _ = page.update(Event::Warning(page.generation, warning));
        page.step = Step::Finished;
        let size = iced::Size::new(900.0, 720.0);
        crate::layout_probe::texts(page.finished_view(Palette::DARK), size)
            .into_iter()
            .find(|text| text.contains("last"))
            .unwrap()
    }

    fn paths(root: &Path) -> Paths {
        let home = root.to_owned();
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap()
    }

    #[test]
    fn a_second_browse_leaves_the_first_one_open() {
        let root = tempfile::tempdir().unwrap();
        let (mut page, _) = Page::new(paths(root.path()), "origin".into());
        crate::picker::tests::browse_twice(
            &mut page,
            |page| page.update(Event::Browse),
            |page| page.generation,
        );
    }

    #[test]
    fn publishing_is_a_non_cancellable_boundary() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page {
            paths: paths(root.path()),
            source: "origin".into(),
            folder: String::new(),
            native: Some(false),
            source_error: None,
            review: None,
            step: Step::Copying,
            generation: 4,
            token: Some(Token::new()),
            status: Saying::default(),
            error: None,
            dirty: false,
            discard_prompt: false,
            finishing: false,
            action: None,
            outcome: None,
            warnings: Vec::new(),
        };
        let token = page.token.as_ref().unwrap().clone();

        let _ = page.update(Event::Publishing(4));
        page.cancel();

        assert!(page.finishing());
        assert!(!token.is_canceled());
        assert_eq!(page.status, "Finishing changes...");
    }

    #[test]
    fn copy_completion_is_persistent_and_refreshable_on_failure() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page {
            paths: paths(root.path()),
            source: "origin".into(),
            folder: String::new(),
            native: Some(false),
            source_error: None,
            review: None,
            step: Step::Copying,
            generation: 7,
            token: Some(Token::new()),
            status: "Copying...".into(),
            error: None,
            dirty: false,
            discard_prompt: false,
            finishing: false,
            action: None,
            outcome: None,
            warnings: Vec::new(),
        };

        let _ = page.update(Event::CopyFinished(
            7,
            Err("move the copied files aside".into()),
        ));

        assert_eq!(page.step, Step::Review);
        assert_eq!(page.error.as_deref(), Some("move the copied files aside"));
        assert_eq!(page.take_outcome().as_deref(), Some("origin"));
        assert_eq!(page.take_outcome(), None);
    }

    #[test]
    fn canceled_review_keeps_its_error_and_refreshes_the_source() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page {
            paths: paths(root.path()),
            source: "origin".into(),
            folder: "/tmp/portable".into(),
            native: Some(false),
            source_error: None,
            review: None,
            step: Step::Inspecting,
            generation: 8,
            token: Some(Token::new()),
            status: "Canceling...".into(),
            error: None,
            dirty: true,
            discard_prompt: false,
            finishing: false,
            action: None,
            outcome: None,
            warnings: Vec::new(),
        };

        let _ = page.update(Event::ReviewLoaded(8, Err("import cancelled".into())));

        assert_eq!(page.step, Step::Details);
        assert_eq!(page.error.as_deref(), Some("import cancelled"));
        assert_eq!(page.take_outcome().as_deref(), Some("origin"));
    }

    #[test]
    fn stale_worker_events_do_not_change_the_current_page() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page {
            paths: paths(root.path()),
            source: "origin".into(),
            folder: "/tmp/portable".into(),
            native: Some(false),
            source_error: None,
            review: None,
            step: Step::Details,
            generation: 3,
            token: None,
            status: "Ready".into(),
            error: None,
            dirty: true,
            discard_prompt: false,
            finishing: false,
            action: None,
            outcome: None,
            warnings: Vec::new(),
        };

        let _ = page.update(Event::Progress(2, "old status".into()));
        let _ = page.update(Event::CopyFinished(2, Ok(())));

        assert_eq!(page.status, "Ready");
        assert_eq!(page.step, Step::Details);
        assert_eq!(page.take_outcome(), None);
    }

    #[test]
    fn finished_page_keeps_result_until_another_copy_is_requested() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page {
            paths: paths(root.path()),
            source: "origin".into(),
            folder: "/tmp/first-copy".into(),
            native: Some(false),
            source_error: None,
            review: None,
            step: Step::Finished,
            generation: 2,
            token: None,
            status: Saying::default(),
            error: None,
            dirty: false,
            discard_prompt: false,
            finishing: false,
            action: None,
            outcome: Some("origin".into()),
            warnings: Vec::new(),
        };

        let _ = page.update(Event::Back);
        assert_eq!(page.step, Step::Finished);
        assert_eq!(page.outcome.as_deref(), Some("origin"));

        let _ = page.update(Event::CopyAnother);

        assert_eq!(page.step, Step::Details);
        assert_eq!(page.source, "origin");
        assert!(page.folder.is_empty());
        assert_eq!(page.outcome, None);
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;

    fn status(progress: ImportProgress) -> Option<Saying> {
        let (sender, mut receiver) = iced::futures::channel::mpsc::unbounded();
        send_progress(&sender, 1, progress);
        match receiver.try_recv() {
            Ok(Event::Progress(1, status)) => Some(status),
            Ok(_) => unreachable!(),
            Err(_) => None,
        }
    }

    #[test]
    fn one_checked_file_is_singular() {
        let checked = |entries| status(ImportProgress::Finished { entries });
        assert_eq!(checked(1).as_deref(), Some("Checked 1 file."));
        assert_eq!(checked(3).as_deref(), Some("Checked 3 files."));
        let copying = |entries| status(ImportProgress::Started { entries });
        assert_eq!(copying(1).as_deref(), Some("Copying 1 file..."));
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(copying(2).as_deref(), Some("Copyin' 2 files..."));
        });
    }

    #[test]
    fn a_review_canceled_while_waiting_is_worded_when_its_drawn() {
        let home = crate::english_text::Home::new();
        home.runner("fake-wine");
        let prefix = home.path().join("prefix");
        home.config(
            "origin",
            &format!(
                "prefix = {:?}\nrunner = 'fake-wine'\narch = 'win64'\n",
                prefix.display().to_string()
            ),
        );
        let to = Paths::from_env(Some(&home.path().join("usb"))).unwrap();
        let review = inspect_copy(
            &home.paths,
            &to,
            "origin",
            &Token::new(),
            |_, _, token| {
                token.cancel();
                Ok(())
            },
            |_| {},
        );
        let error = reviewed(review).unwrap_err();
        assert_eq!(
            error,
            "portable copy canceled while waiting for the source to become idle"
        );
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(
                error,
                "portable copy belayed while waitin' fer the source to settle down"
            );
        });
    }

    #[test]
    fn progress_and_changes_are_worded_when_theyre_drawn() {
        const CATALOG: &str = "
core-list-items = WARNED OF { $items }
core-clone-desktop-disabled = { $setting } IS OFF
";
        let line = status(ImportProgress::Started { entries: 2 }).unwrap();
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(line, "Copyin' 2 files...");
        });
        let warning = wineo_core::text::listed(&["a".into()]).into();
        let line = status(ImportProgress::Warning(warning)).unwrap();

        let home = crate::english_text::Home::new();
        home.config(
            "origin",
            "kind = 'native'\n[targets.game]\nexe = '/bin/true'\ndesktop = true\n",
        );
        let to = Paths::from_env(Some(&home.path().join("usb"))).unwrap();
        let review = portable::inspect_native(&home.paths, &to, "origin").unwrap();
        let (mut page, _) = Page::new(home.paths.clone(), "origin".into());
        page.step = Step::Review;
        page.review = Some(Review::Native(Box::new(review)));
        let shown = || {
            let size = iced::Size::new(900.0, 1200.0);
            crate::layout_probe::texts(page.view(Palette::DARK, false), size)
        };
        assert!(shown().contains(&"targets.game.desktop disabled".to_owned()));
        wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
            assert_eq!(line, "WARNED OF a");
            let shown = shown();
            assert!(
                shown.contains(&"targets.game.desktop IS OFF".to_owned()),
                "{shown:?}"
            );
        });
    }

    /// Core's warnings and the copy's end reach the page by different ways.
    #[test]
    fn a_warning_shows_whether_it_comes_before_the_end_or_after() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths = Paths::from_lookup(move |key| {
            (key == "HOME").then(|| std::ffi::OsString::from(home.as_os_str()))
        })
        .unwrap();
        let warned = || Event::Warning(1, CoreText::plain("notes kept").into());
        let ended = || Event::CopyFinished(1, Ok(()));
        for events in [[warned(), ended()], [ended(), warned()]] {
            let (mut page, _) = Page::new(paths.clone(), "origin".into());
            page.step = Step::Copying;
            page.generation = 1;
            for event in events {
                let _ = page.update(event);
            }
            let shown = crate::layout_probe::texts(
                page.view(Palette::DARK, false),
                iced::Size::new(1000.0, 1400.0),
            );
            assert!(
                shown.iter().any(|line| line == "Warning: notes kept"),
                "{shown:?}"
            );

            // One from before the next copy isn't about it.
            let _ = page.update(Event::CopyAnother);
            let _ = page.update(warned());
            assert!(page.warnings.is_empty());
        }
    }

    /// Under the pseudo-locale the page shows only catalog text, besides
    /// names, folders, and outside text, at each step but the review,
    /// whose inspection only core can make.
    #[test]
    fn the_portable_page_is_all_from_catalogs() {
        use crate::language::sweep::Sweep;
        wineo_l10n::with_language("en-x-pseudo", || {
            let root = tempfile::tempdir().unwrap();
            let home = root.path().to_owned();
            let paths = Paths::from_lookup(move |key| {
                (key == "HOME").then(|| std::ffi::OsString::from(home.as_os_str()))
            })
            .unwrap();
            let page = |step: Step| Page {
                paths: paths.clone(),
                source: "origin".into(),
                folder: "/tmp/portable".into(),
                native: Some(false),
                source_error: None,
                review: None,
                step,
                generation: 1,
                token: Some(Token::new()),
                status: Saying::default(),
                error: None,
                dirty: true,
                discard_prompt: false,
                finishing: false,
                action: None,
                outcome: None,
                warnings: Vec::new(),
            };
            let data = ["origin", "/tmp/portable", "ystrad", "disk full"];
            let size = iced::Size::new(1000.0, 1400.0);
            let mut sweep = Sweep::default();
            let mut details = page(Step::Details);
            details.error = Some(crate::language::sweep::core_failure().into());
            details.source_error = Some("disk full".into());
            sweep.look("details", details.view(Palette::DARK, false), size, &data);
            let _ = details.update(Event::Back);
            sweep.look(
                "discard prompt",
                details.view(Palette::DARK, false),
                size,
                &data,
            );

            let mut copying = page(Step::Copying);
            let line = status(ImportProgress::Started { entries: 2 }).unwrap();
            let _ = copying.update(Event::Progress(1, line));
            let _ = copying.update(Event::Warning(
                1,
                wineo_core::text::Text::plain("disk full").into(),
            ));
            sweep.look("copying", copying.view(Palette::DARK, true), size, &data);
            let _ = copying.update(Event::Publishing(1));
            sweep.look("finishing", copying.view(Palette::DARK, true), size, &data);
            let _ = copying.update(Event::CopyFinished(1, Ok(())));
            sweep.look("finished", copying.view(Palette::DARK, false), size, &data);
            sweep.look(
                "inspecting",
                page(Step::Inspecting).view(Palette::DARK, true),
                size,
                &data,
            );
            sweep.done();
        });
    }

    #[test]
    fn an_empty_list_reads_as_the_languages_word_for_none() {
        assert_eq!(list_or_none(&[]), "None");
        assert_eq!(list_or_none(&["a".into(), "b".into()]), "a, b");
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(list_or_none(&[]), "Nothin'");
        });
        const CATALOG: &str = "core-list-comma = { \" + \" }\ncore-list-items = { $items }";
        wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
            assert_eq!(list_or_none(&["a".into(), "b".into()]), "a + b");
        });
    }
}
