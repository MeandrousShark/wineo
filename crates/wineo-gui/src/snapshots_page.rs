use crate::ui::{pick_list, text_input};
use std::fs;

use iced::futures::channel::mpsc::unbounded;
use iced::widget::{column, container, row, scrollable, text};
use iced::{Center, Element, Fill, Task};
use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::environment::{self, Environment};
use wineo_core::import::{ImportLayout, ImportProgress};
use wineo_core::name;
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;
use wineo_core::snapshot::{
    self, CreateInspection, RestoreInspection, SnapshotEvent, SnapshotInfo,
};

use crate::language::{Saying, tr};
use crate::logview::{self, LogView};
use crate::task;
use crate::theme::Palette;
use crate::ui::{
    PickListStyle, ScrollStyle, accent_button, page_title, secondary_button, section,
    section_heading,
};

const SNAPSHOT_LIST_HEIGHT: f32 = 180.0;
const REPORT_HEIGHT: f32 = 220.0;
const REPORT_ID: &str = "snapshot-report";
const RESULT_ID: &str = "snapshot-result";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReportKind {
    Review,
    Result,
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Back,
    Checkup,
    Select(String),
    Refresh,
    Label(String),
    CreateReview,
    RestoreReview(String),
    DeleteReview(String),
    RecoverReview,
    ShowConfig(bool),
    ReportAction(ReportKind, iced::widget::text_editor::Action),
    ReportScrolled(ReportKind, iced::widget::scrollable::Viewport),
    CopyReport(ReportKind),
    FollowReport(ReportKind),
    Confirm,
    Dismiss,
    Cancel,
    EnvironmentsLoaded(u64, Result<Vec<Choice>, Saying>),
    Loaded(u64, Result<Loaded, Saying>),
    Progress(u64, Saying),
    Finishing(u64),
    Reviewed(u64, Result<Review, Saying>),
    Finished(u64, Result<Outcome, Saying>),
}

impl Event {
    pub(crate) fn starts_work(&self) -> bool {
        matches!(
            self,
            Self::CreateReview
                | Self::RestoreReview(_)
                | Self::DeleteReview(_)
                | Self::RecoverReview
                | Self::Confirm
        )
    }

    pub(crate) fn is_input(&self) -> bool {
        !matches!(
            self,
            Self::EnvironmentsLoaded(..)
                | Self::Loaded(..)
                | Self::Progress(..)
                | Self::Finishing(..)
                | Self::Reviewed(..)
                | Self::Finished(..)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    name: String,
    problem: Option<Saying>,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.problem.is_some() {
            f.write_str(&tr!("snapshots-needs-attention", name = self.name.as_str()))
        } else {
            f.write_str(&self.name)
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Loaded {
    snapshots: Result<Vec<SnapshotInfo>, Saying>,
    recovery: Recovery,
}

#[derive(Debug, Clone)]
enum Recovery {
    None,
    Ready,
    Invalid(Saying),
}

#[derive(Debug, Clone)]
pub(crate) enum Review {
    Create(CreateInspection),
    // Boxed: an inspection is far larger than every other review.
    Restore(Box<RestoreInspection>),
    Delete(String),
    Recover,
}

#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    Created(String),
    Restored {
        label: String,
        retained_old_prefix: Option<std::path::PathBuf>,
    },
    Deleted(String),
    Recovered,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Back,
    Checkup,
}

pub(crate) struct Page {
    paths: Paths,
    choices: Vec<Choice>,
    choices_error: Option<Saying>,
    selected: Option<String>,
    loaded: Option<Loaded>,
    label: String,
    review: Option<Review>,
    review_report: String,
    review_log: LogView,
    show_config: bool,
    status: Option<Saying>,
    error: Option<Saying>,
    result: Option<Saying>,
    /// What `result_log` holds, in the language it was drawn in.
    result_report: String,
    result_log: LogView,
    /// The result is a restore's, which offers a checkup.
    restored: bool,
    outcome: Option<Outcome>,
    action: Option<Action>,
    generation: u64,
    loading: bool,
    working: bool,
    finishing: bool,
    token: Option<Token>,
}

impl Page {
    /// What the page shows that a reason can sit beside: the environment,
    /// which review or confirmation is up, and whether it is loading or
    /// working.
    pub(crate) fn screen(&self) -> impl std::hash::Hash {
        (
            self.selected.as_deref(),
            self.review.as_ref().map(std::mem::discriminant),
            self.working,
            self.loading,
            self.loaded.is_some(),
        )
    }

    #[cfg(test)]
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn new(paths: Paths) -> (Self, Task<Event>) {
        let mut page = Self {
            paths,
            choices: Vec::new(),
            choices_error: None,
            selected: None,
            loaded: None,
            label: String::new(),
            review: None,
            review_report: String::new(),
            result_report: String::new(),
            review_log: LogView::default(),
            show_config: false,
            status: None,
            error: None,
            result: None,
            result_log: LogView::default(),
            restored: false,
            outcome: None,
            action: None,
            generation: 0,
            loading: false,
            working: false,
            finishing: false,
            token: None,
        };
        let task = page.refresh_environments();
        (page, task)
    }

    pub(crate) fn selected_name(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn ask_recovery(&mut self) {
        self.review = Some(Review::Recover);
    }

    /// A confirmation is up.
    pub(crate) fn reviewing(&self) -> bool {
        self.review.is_some()
    }

    pub(crate) fn busy(&self) -> bool {
        self.working
    }

    pub(crate) fn finishing(&self) -> bool {
        self.finishing
    }

    pub(crate) fn cancel(&mut self) {
        if !self.finishing
            && let Some(token) = &self.token
        {
            token.cancel();
            self.status = Some(Saying::said(|| tr!("snapshots-canceling")));
        }
    }

    pub(crate) fn take_outcome(&mut self) -> Option<Outcome> {
        self.outcome.take()
    }

    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.action.take()
    }

    pub(crate) fn submit(&mut self) -> Task<Event> {
        if self.review.is_some() {
            self.update(Event::Confirm)
        } else {
            self.update(Event::CreateReview)
        }
    }

    pub(crate) fn select(&mut self, name: String) -> Task<Event> {
        if self.working || self.selected.as_deref() == Some(name.as_str()) {
            return Task::none();
        }
        self.selected = Some(name);
        self.clear_review();
        self.loaded = None;
        self.error = None;
        self.refresh_environments()
    }

    pub(crate) fn update(&mut self, event: Event) -> Task<Event> {
        match event {
            Event::Back => {
                if self.review.is_some() && !self.working {
                    self.clear_review();
                } else {
                    self.action = Some(Action::Back);
                }
                Task::none()
            }
            Event::Checkup => {
                self.action = Some(Action::Checkup);
                Task::none()
            }
            Event::Select(name) => self.select(name),
            Event::Refresh if !self.working => self.refresh_environments(),
            Event::Label(label) if !self.working => {
                self.label = label;
                self.error = None;
                self.clear_review();
                Task::none()
            }
            Event::CreateReview if !self.working => self.inspect_create(),
            Event::RestoreReview(label) if !self.working => self.inspect_restore(label),
            Event::DeleteReview(label) if !self.working => {
                self.set_review(Review::Delete(label));
                self.error = None;
                Task::none()
            }
            Event::RecoverReview if !self.working => {
                if self
                    .loaded
                    .as_ref()
                    .is_some_and(|loaded| matches!(loaded.recovery, Recovery::Ready))
                {
                    self.set_review(Review::Recover);
                    self.error = None;
                }
                Task::none()
            }
            Event::ShowConfig(show) => {
                if self.show_config != show {
                    self.show_config = show;
                    self.refresh_review_report();
                }
                Task::none()
            }
            Event::ReportAction(kind, action) => {
                let source = self.report_text(kind).to_owned();
                if self.report_log_mut(kind).perform(action, || source.clone()) {
                    return logview::snap_to_end(report_id(kind));
                }
                Task::none()
            }
            Event::ReportScrolled(kind, viewport) => {
                let source = self.report_text(kind).to_owned();
                let bounds = viewport.absolute_offset();
                let content = viewport.content_bounds();
                let viewport_bounds = viewport.bounds();
                if self.report_log_mut(kind).scrolled(
                    bounds.y,
                    viewport_bounds.height,
                    content.height,
                    || source.clone(),
                ) {
                    return logview::snap_to_end(report_id(kind));
                }
                Task::none()
            }
            Event::CopyReport(kind) => {
                let report = self.report_text(kind).to_owned();
                let copied = copied_report(self.report_log_mut(kind), &report);
                iced::clipboard::write(copied)
            }
            Event::FollowReport(kind) => {
                let source = self.report_text(kind).to_owned();
                if self.report_log_mut(kind).follow(|| source.clone()) {
                    return logview::snap_to_end(report_id(kind));
                }
                Task::none()
            }
            Event::Confirm if !self.working => self.execute_review(),
            Event::Dismiss if !self.working => {
                self.clear_review();
                Task::none()
            }
            Event::Cancel => {
                self.cancel();
                Task::none()
            }
            Event::EnvironmentsLoaded(generation, result) if generation == self.generation => {
                match result {
                    Ok(choices) => {
                        self.choices = choices;
                        self.choices_error = None;
                        if self.selected.as_ref().is_none_or(|name| {
                            !self.choices.iter().any(|choice| &choice.name == name)
                        }) {
                            self.selected = self.choices.first().map(|choice| choice.name.clone());
                        }
                    }
                    Err(error) => self.choices_error = Some(error),
                }
                self.load_selected()
            }
            Event::Loaded(generation, result) if generation == self.generation => {
                self.loading = false;
                match result {
                    Ok(loaded) => self.loaded = Some(loaded),
                    Err(error) => self.error = Some(error),
                }
                Task::none()
            }
            Event::Progress(generation, status)
                if generation == self.generation && self.working =>
            {
                self.status = Some(status);
                Task::none()
            }
            Event::Finishing(generation) if generation == self.generation && self.working => {
                self.finishing = true;
                self.status = Some(Saying::said(|| tr!("snapshots-finishing")));
                Task::none()
            }
            Event::Reviewed(generation, result)
                if generation == self.generation && self.working =>
            {
                self.end_work();
                match result {
                    Ok(review) => {
                        self.set_review(review);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error),
                }
                Task::none()
            }
            Event::Finished(generation, result)
                if generation == self.generation && self.working =>
            {
                self.end_work();
                self.clear_review();
                match result {
                    Ok(outcome) => {
                        let done = outcome.clone();
                        let paths = self.paths.clone();
                        let result = Saying::said(move || match &done {
                            Outcome::Created(label) => {
                                tr!("snapshots-created", label = label.as_str())
                            }
                            Outcome::Restored {
                                label,
                                retained_old_prefix,
                            } => match retained_old_prefix {
                                Some(path) => tr!(
                                    "snapshots-restored-keep-prefix",
                                    label = label.as_str(),
                                    path = paths.contract_text(&path.display().to_string())
                                ),
                                None => tr!("snapshots-restored", label = label.as_str()),
                            },
                            Outcome::Deleted(label) => {
                                tr!("snapshots-deleted", label = label.as_str())
                            }
                            Outcome::Recovered => tr!("snapshots-recovered"),
                            Outcome::Failed => unreachable!(),
                        });
                        self.set_result(result);
                        self.restored = matches!(outcome, Outcome::Restored { .. });
                        self.error = None;
                        self.outcome = Some(outcome);
                    }
                    Err(error) => {
                        self.error = Some(error);
                        self.outcome = Some(Outcome::Failed);
                    }
                }
                self.refresh_environments()
            }
            _ => Task::none(),
        }
    }

    fn refresh_environments(&mut self) -> Task<Event> {
        if self.working {
            return Task::none();
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.loading = true;
        let paths = self.paths.clone();
        task::blocking(
            move || read_choices(&paths),
            move |result| Event::EnvironmentsLoaded(generation, result),
        )
    }

    fn load_selected(&mut self) -> Task<Event> {
        let Some(name) = self.selected.clone() else {
            self.loading = false;
            self.loaded = None;
            return Task::none();
        };
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.loading = true;
        let paths = self.paths.clone();
        task::blocking(
            move || read_selected(&paths, &name),
            move |result| Event::Loaded(generation, result),
        )
    }

    fn begin_work(&mut self, status: Saying, cancellable: bool) -> (u64, Token) {
        self.generation = self.generation.wrapping_add(1);
        self.working = true;
        self.finishing = !cancellable;
        self.status = Some(status);
        self.error = None;
        self.result = None;
        self.result_log = LogView::default();
        self.restored = false;
        let token = Token::new();
        self.token = Some(token.clone());
        (self.generation, token)
    }

    fn end_work(&mut self) {
        self.working = false;
        self.finishing = false;
        self.status = None;
        self.token = None;
    }

    fn clear_review(&mut self) {
        self.review = None;
        self.review_report.clear();
        self.review_log = LogView::default();
        self.show_config = false;
    }

    fn set_review(&mut self, review: Review) {
        self.review = Some(review);
        self.show_config = false;
        self.refresh_review_report();
    }

    fn refresh_review_report(&mut self) {
        let Some(review) = &self.review else {
            self.review_report.clear();
            self.review_log = LogView::default();
            return;
        };
        self.review_report = review_report(&self.paths, review, self.show_config);
        self.review_log = LogView::default();
        let _ = self.review_log.resync(&self.review_report);
    }

    fn set_result(&mut self, result: Saying) {
        self.restored = false;
        self.result = Some(result);
        self.refresh_result_report();
    }

    fn refresh_result_report(&mut self) {
        self.result_report = self.result.as_ref().map(Saying::whole).unwrap_or_default();
        self.result_log = LogView::default();
        let _ = self.result_log.resync(&self.result_report);
    }

    /// Writes the reports again after a switch of language, since a log view
    /// keeps the text it was given.
    pub(crate) fn reword(&mut self) {
        self.refresh_review_report();
        self.refresh_result_report();
    }

    fn report_text(&self, kind: ReportKind) -> &str {
        match kind {
            ReportKind::Review => &self.review_report,
            ReportKind::Result => &self.result_report,
        }
    }

    fn report_log_mut(&mut self, kind: ReportKind) -> &mut LogView {
        match kind {
            ReportKind::Review => &mut self.review_log,
            ReportKind::Result => &mut self.result_log,
        }
    }

    fn inspect_create(&mut self) -> Task<Event> {
        let Some(name) = self.selected.clone() else {
            return Task::none();
        };
        let label = self.label.clone();
        if !name::is_valid(&label) {
            self.error = Some(Saying::said(|| tr!("snapshots-invalid-label")));
            return Task::none();
        }
        self.clear_review();
        let (generation, token) = self.begin_work(Saying::said(|| tr!("snapshots-waiting")), true);
        let paths = self.paths.clone();
        let (sender, receiver) = unbounded();
        let work = task::blocking(
            move || -> Result<Review, Saying> {
                let global = GlobalConfig::load(&paths).map_err(|error| Saying::top(&error))?;
                wait_idle(&paths, &global, &name, &token)
                    .map_err(|error| Saying::top_of(&error))?;
                let review = snapshot::inspect_create_with(
                    &paths,
                    &global,
                    &name,
                    &label,
                    &token,
                    |progress| {
                        let _ = sender.unbounded_send(Event::Progress(
                            generation,
                            progress_status(&progress),
                        ));
                    },
                )
                .map_err(|error| Saying::top_of(&error))?;
                Ok(Review::Create(review))
            },
            move |result| Event::Reviewed(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn inspect_restore(&mut self, label: String) -> Task<Event> {
        let Some(name) = self.selected.clone() else {
            return Task::none();
        };
        self.clear_review();
        let (generation, token) = self.begin_work(Saying::said(|| tr!("snapshots-waiting")), true);
        let paths = self.paths.clone();
        let (sender, receiver) = unbounded();
        let work = task::blocking(
            move || -> Result<Review, Saying> {
                let global = GlobalConfig::load(&paths).map_err(|error| Saying::top(&error))?;
                wait_idle(&paths, &global, &name, &token)
                    .map_err(|error| Saying::top_of(&error))?;
                let review = snapshot::inspect_restore_with(
                    &paths,
                    &global,
                    &name,
                    &label,
                    &token,
                    |progress| {
                        let _ = sender.unbounded_send(Event::Progress(
                            generation,
                            progress_status(&progress),
                        ));
                    },
                )
                .map_err(|error| Saying::top_of(&error))?;
                Ok(Review::Restore(Box::new(review)))
            },
            move |result| Event::Reviewed(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn execute_review(&mut self) -> Task<Event> {
        let Some(review) = self.review.clone() else {
            return Task::none();
        };
        let Some(name) = self.selected.clone() else {
            return Task::none();
        };
        let cancellable = matches!(review, Review::Create(_) | Review::Restore(_));
        let status = match &review {
            Review::Create(_) | Review::Restore(_) => {
                Saying::said(|| tr!("snapshots-checking-reviewed"))
            }
            Review::Delete(_) => Saying::said(|| tr!("snapshots-deleting")),
            Review::Recover => Saying::said(|| tr!("snapshots-rolling-back")),
        };
        let (generation, token) = self.begin_work(status, cancellable);
        let paths = self.paths.clone();
        let (sender, receiver) = unbounded();
        let work = task::blocking(
            move || -> Result<Outcome, Saying> {
                let result = match review {
                    Review::Create(review) => {
                        let global =
                            GlobalConfig::load(&paths).map_err(|error| Saying::top(&error))?;
                        snapshot::create_reviewed_with(&paths, &global, &review, &token, |event| {
                            let _ = sender.unbounded_send(event_message(generation, event));
                        })
                        .map(|info| Outcome::Created(info.label))
                        .map_err(|error| Saying::top_of(&error))
                    }
                    Review::Restore(review) => {
                        let global =
                            GlobalConfig::load(&paths).map_err(|error| Saying::top(&error))?;
                        snapshot::restore_reviewed_with(&paths, &global, &review, &token, |event| {
                            let _ = sender.unbounded_send(event_message(generation, event));
                        })
                        .map(|outcome| Outcome::Restored {
                            label: review.label,
                            retained_old_prefix: outcome.retained_old_prefix,
                        })
                        .map_err(|error| Saying::top_of(&error))
                    }
                    Review::Delete(label) => snapshot::delete(&paths, &name, &label)
                        .map(|()| Outcome::Deleted(label))
                        .map_err(|error| Saying::top_of(&error)),
                    Review::Recover => snapshot::recover(&paths, &name)
                        .map(|()| Outcome::Recovered)
                        .map_err(|error| Saying::top_of(&error)),
                };
                result.map_err(|error| error.contracted(&paths))
            },
            move |result| Event::Finished(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    pub(crate) fn view(&self, palette: Palette, busy: bool) -> Element<'_, Event> {
        let enabled = !busy && !self.working;
        let reviewing = self.review.is_some();
        let mut content = column![
            row![
                page_title(tr!("sidebar-snapshots"), palette).width(Fill),
                secondary_button(tr!("pages-back"), palette).on_press(Event::Back),
                secondary_button(tr!("pages-refresh"), palette)
                    .on_press_maybe(enabled.then_some(Event::Refresh)),
            ]
            .spacing(8)
            .align_y(Center)
        ]
        .spacing(16);
        let selected_choice = self
            .choices
            .iter()
            .find(|choice| self.selected.as_deref() == Some(&choice.name));
        let mut environment = column![
            section_heading(tr!("snapshots-environment"), palette),
            pick_list(self.choices.as_slice(), selected_choice, |choice| {
                Event::Select(choice.name)
            })
            .on_open(Event::Refresh)
            .wineo_style(palette),
        ]
        .spacing(12);
        if let Some(error) = &self.choices_error {
            environment = environment.push(text(error).color(palette.danger));
        }
        if let Some(choice) = selected_choice
            && let Some(problem) = &choice.problem
        {
            environment = environment.push(text(problem).color(palette.warning));
        }
        content = content.push(section(environment, palette));

        if !reviewing {
            let mut snapshot_rows =
                column![section_heading(tr!("snapshots-saved"), palette)].spacing(12);
            if let Some(loaded) = &self.loaded {
                match &loaded.recovery {
                    Recovery::Ready => {
                        snapshot_rows = snapshot_rows
                            .push(text(tr!("snapshots-needs-recovery")).color(palette.warning));
                        snapshot_rows = snapshot_rows.push(accent_button(
                            tr!("snapshots-roll-back"),
                            palette.warning,
                            enabled,
                            Event::RecoverReview,
                        ));
                    }
                    Recovery::Invalid(error) => {
                        snapshot_rows = snapshot_rows.push(
                            text(
                                error.within(|error| tr!("snapshots-marker-error", error = error)),
                            )
                            .color(palette.danger),
                        )
                    }
                    Recovery::None => {}
                }
                match &loaded.snapshots {
                    Ok(snapshots) => {
                        if snapshots.is_empty() {
                            snapshot_rows = snapshot_rows
                                .push(text(tr!("snapshots-none")).color(palette.muted));
                        } else {
                            let mut rows = column![].spacing(8);
                            for (index, info) in snapshots.iter().enumerate() {
                                if index > 0 {
                                    rows = rows.push(crate::ui::separator(palette));
                                }
                                rows = rows.push(
                                    column![
                                        row![
                                            text(info.label.as_str())
                                                .width(Fill)
                                                .color(palette.foreground),
                                            secondary_button(tr!("snapshots-restore"), palette)
                                                .on_press_maybe(enabled.then(|| {
                                                    Event::RestoreReview(info.label.clone())
                                                })),
                                            accent_button(
                                                tr!("snapshots-delete"),
                                                palette.danger,
                                                enabled,
                                                Event::DeleteReview(info.label.clone()),
                                            ),
                                        ]
                                        .spacing(8)
                                        .align_y(Center),
                                        text(info.created_at.as_str())
                                            .size(13)
                                            .color(palette.muted)
                                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                                    ]
                                    .spacing(4),
                                );
                            }
                            snapshot_rows = snapshot_rows.push(
                                scrollable(rows)
                                    .wineo_style(palette)
                                    .height(SNAPSHOT_LIST_HEIGHT),
                            );
                        }
                    }
                    Err(error) => {
                        snapshot_rows = snapshot_rows.push(
                            text(error.within(|error| tr!("snapshots-list-failed", error = error)))
                                .color(palette.danger),
                        )
                    }
                }
            }
            if self.loading {
                snapshot_rows =
                    snapshot_rows.push(text(tr!("snapshots-loading")).color(palette.muted));
            }
            if !self.loading && self.selected.is_none() {
                snapshot_rows =
                    snapshot_rows.push(text(tr!("snapshots-no-environments")).color(palette.muted));
            }
            content = content.push(section(snapshot_rows, palette));

            if self.selected.is_some()
                && self
                    .loaded
                    .as_ref()
                    .is_some_and(|loaded| matches!(loaded.recovery, Recovery::None))
            {
                content = content.push(section(
                    column![
                        section_heading(tr!("snapshots-create-title"), palette),
                        row![
                            text_input(&tr!("snapshots-label"), &self.label).on_input(Event::Label),
                            accent_button(
                                tr!("snapshots-create-ellipsis"),
                                palette.primary,
                                enabled,
                                Event::CreateReview,
                            ),
                        ]
                        .spacing(8)
                    ]
                    .spacing(12),
                    palette,
                ));
            }
        }
        if let Some(review) = &self.review {
            content = content.push(section(
                review_view(
                    review,
                    &self.review_report,
                    &self.review_log,
                    self.show_config,
                    palette,
                    enabled,
                ),
                palette,
            ));
        }
        let mut feedback = column![].spacing(8);
        if let Some(status) = &self.status {
            feedback = feedback.push(text(status).color(palette.muted));
            if self.working && !self.finishing {
                feedback = feedback
                    .push(secondary_button(tr!("pages-cancel"), palette).on_press(Event::Cancel));
            }
        }
        if let Some(error) = &self.error {
            feedback = feedback.push(text(error).color(palette.danger)).push(
                secondary_button(tr!("pages-refresh"), palette)
                    .on_press_maybe(enabled.then_some(Event::Refresh)),
            );
        }
        if self.result.is_some() {
            feedback = feedback
                .push(section_heading(tr!("snapshots-result"), palette).color(palette.success));
            feedback = feedback.push(report_panel(
                &self.result_log,
                &self.result_report,
                ReportKind::Result,
                palette,
                72.0,
            ));
            if self.restored {
                feedback = feedback.push(
                    secondary_button(tr!("snapshots-check"), palette).on_press(Event::Checkup),
                );
            }
        }
        if self.status.is_some() || self.error.is_some() || self.result.is_some() {
            content = content.push(section(feedback, palette));
        }
        scrollable(container(content).padding(24).width(Fill))
            .wineo_style(palette)
            .height(Fill)
            .into()
    }
}

fn read_choices(paths: &Paths) -> Result<Vec<Choice>, Saying> {
    let names = environment::names(paths).map_err(|error| Saying::top(&error))?;
    let mut choices = Vec::new();
    for name in names {
        match Environment::load(paths, &name) {
            Ok(env) if env.config.wine().is_some() => choices.push(Choice {
                name,
                problem: None,
            }),
            Ok(_) => {}
            Err(error) => choices.push(Choice {
                name,
                problem: Some(Saying::top(&error).contracted(paths)),
            }),
        }
    }
    Ok(choices)
}

fn read_selected(paths: &Paths, name: &str) -> Result<Loaded, Saying> {
    let recovery = match fs::symlink_metadata(paths.restore_marker(name)) {
        Ok(_) => match snapshot::inspect_recovery(paths, name) {
            Ok(()) => Recovery::Ready,
            Err(error) => Recovery::Invalid(Saying::top_of(&error).contracted(paths)),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Recovery::None,
        Err(error) => Recovery::Invalid(Saying::top(&error).contracted(paths)),
    };
    let snapshots =
        snapshot::list(paths, name).map_err(|error| Saying::top_of(&error).contracted(paths));
    Ok(Loaded {
        snapshots,
        recovery,
    })
}

fn wait_idle(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    token: &Token,
) -> anyhow::Result<()> {
    let env = Environment::load(paths, name)?;
    let wine = env.wine()?;
    let (runner, _build_guard) =
        Runners::new(paths, global)?.resolve_locked(paths, &wine.runner)?;
    runner.wait_idle_for_copy(&env.prefix(paths)?, token)?;
    Ok(())
}

fn progress_status(progress: &ImportProgress) -> Saying {
    match progress {
        ImportProgress::Checking { entries } => {
            let entries = *entries;
            Saying::said(move || tr!("snapshots-progress-checking", count = entries))
        }
        ImportProgress::Started { entries } => {
            let entries = *entries;
            Saying::said(move || tr!("snapshots-progress-started", count = entries))
        }
        ImportProgress::Copied { path } => {
            let path = path.display().to_string();
            Saying::said(move || tr!("snapshots-progress-copied", path = path.as_str()))
        }
        ImportProgress::Finished { .. } => Saying::said(|| tr!("snapshots-progress-finished")),
        ImportProgress::Warning(warning) => warning.clone().into(),
    }
}

fn event_message(generation: u64, event: SnapshotEvent) -> Event {
    match event {
        SnapshotEvent::Progress(progress) => {
            Event::Progress(generation, progress_status(&progress))
        }
        SnapshotEvent::Finishing => Event::Finishing(generation),
    }
}

fn layout_label(layout: ImportLayout) -> String {
    match layout {
        ImportLayout::Wine => tr!("snapshots-layout-wine"),
        ImportLayout::Proton => tr!("snapshots-layout-proton"),
    }
}

fn review_view<'a>(
    review: &'a Review,
    report: &'a str,
    report_log: &'a LogView,
    show_config: bool,
    palette: Palette,
    enabled: bool,
) -> Element<'a, Event> {
    let mut content = column![].spacing(8);
    match review {
        Review::Create(review) => {
            content = content
                .push(section_heading(tr!("snapshots-create-title"), palette))
                .push(text(tr!(
                    "snapshots-create-ask",
                    label = review.label.as_str()
                )))
                .push(text(tr!("snapshots-create-note")).color(palette.warning))
                .push(report_panel(
                    report_log,
                    report,
                    ReportKind::Review,
                    palette,
                    REPORT_HEIGHT,
                ));
        }
        Review::Restore(review) => {
            content = content
                .push(section_heading(tr!("snapshots-restore-title"), palette))
                .push(text(tr!(
                    "snapshots-restore-ask",
                    name = review.name.as_str(),
                    label = review.label.as_str()
                )))
                .push(text(tr!("snapshots-restore-note")).color(palette.warning))
                .push(
                    secondary_button(
                        if show_config {
                            tr!("snapshots-hide-config")
                        } else {
                            tr!("snapshots-show-config")
                        },
                        palette,
                    )
                    .on_press(Event::ShowConfig(!show_config)),
                )
                .push(report_panel(
                    report_log,
                    report,
                    ReportKind::Review,
                    palette,
                    REPORT_HEIGHT,
                ));
        }
        Review::Delete(label) => {
            content = content
                .push(section_heading(tr!("snapshots-delete-title"), palette))
                .push(text(tr!("snapshots-delete-ask", label = label.as_str())))
                .push(text(tr!("snapshots-delete-note")).color(palette.warning));
        }
        Review::Recover => {
            content = content
                .push(section_heading(tr!("snapshots-recover-title"), palette))
                .push(text(tr!("snapshots-recover-ask")))
                .push(text(tr!("snapshots-recover-note")).color(palette.warning));
        }
    }
    content = content.push(
        row![
            secondary_button(tr!("pages-cancel"), palette)
                .on_press_maybe(enabled.then_some(Event::Dismiss)),
            accent_button(
                match review {
                    Review::Create(_) => tr!("snapshots-create"),
                    Review::Restore(_) => tr!("snapshots-restore"),
                    Review::Delete(_) => tr!("snapshots-delete"),
                    Review::Recover => tr!("snapshots-roll-back"),
                },
                if matches!(review, Review::Delete(_)) {
                    palette.danger
                } else {
                    palette.primary
                },
                enabled,
                Event::Confirm,
            ),
        ]
        .spacing(8),
    );
    container(content).width(Fill).into()
}

fn report_panel<'a>(
    log: &'a LogView,
    report: &str,
    kind: ReportKind,
    palette: Palette,
    height: f32,
) -> Element<'a, Event> {
    column![
        logview::controls(
            log,
            !report.is_empty(),
            Event::CopyReport(kind),
            Event::FollowReport(kind),
            palette,
        ),
        logview::editor(
            log,
            palette,
            height,
            report_id(kind),
            move |action| Event::ReportAction(kind, action),
            move |viewport| Event::ReportScrolled(kind, viewport),
        ),
    ]
    .spacing(6)
    .into()
}

fn report_id(kind: ReportKind) -> &'static str {
    match kind {
        ReportKind::Review => REPORT_ID,
        ReportKind::Result => RESULT_ID,
    }
}

fn copied_report(log: &mut LogView, report: &str) -> String {
    log.mark_copied();
    report.to_owned()
}

fn review_report(paths: &Paths, review: &Review, show_config: bool) -> String {
    match review {
        Review::Create(review) => {
            let mut report = tr!(
                "snapshots-report-create",
                prefix = paths.contract_text(&review.prefix.display().to_string()),
                runner = review.runner.as_str(),
                layout = layout_label(review.layout),
                destination = paths.contract_text(&review.snapshot.display().to_string())
            );
            report.push('\n');
            if review.external_dependencies.is_empty() {
                report.push_str(&tr!("snapshots-report-no-links"));
                report.push('\n');
            } else {
                for link in &review.external_dependencies {
                    report.push_str(&tr!(
                        "snapshots-report-link",
                        source = link.source.display().to_string(),
                        target = link.target.display().to_string()
                    ));
                    report.push('\n');
                }
            }
            report
        }
        Review::Restore(review) => {
            let mut report = tr!(
                "snapshots-report-restore",
                prefix = paths.contract_text(&review.prefix.display().to_string()),
                snapshot = paths.contract_text(&review.snapshot.display().to_string()),
                current = review.current_runner.as_str(),
                saved = review.saved_runner.as_str(),
                layout = layout_label(review.layout)
            );
            report.push('\n');
            if show_config {
                report.push('\n');
                report.push_str(&tr!("snapshots-report-current-config"));
                report.push('\n');
                report.push_str(&review.current_config);
                report.push_str("\n\n");
                report.push_str(&tr!("snapshots-report-saved-config"));
                report.push('\n');
                report.push_str(&review.saved_config);
                report.push('\n');
            }
            report
        }
        Review::Delete(_) | Review::Recover => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text_editor::{Action, Edit};
    use std::sync::Arc;

    fn isolated_paths() -> (tempfile::TempDir, Paths) {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().as_os_str().to_owned();
        let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.clone())).unwrap();
        (root, paths)
    }

    #[test]
    fn large_review_report_stays_complete_read_only_and_bounded() {
        let report = (0..5_000)
            .map(|index| format!("entry {index}\n"))
            .collect::<String>();
        let mut log = LogView::default();
        assert!(log.resync(&report));

        assert_eq!(log.content().text(), report);
        assert!(log.content().text().ends_with("entry 4999\n"));
        assert!(!log.perform(
            Action::Edit(Edit::Paste(Arc::new("changed".into()))),
            || unreachable!(),
        ));
        assert_eq!(log.content().text(), report);
        assert_eq!(copied_report(&mut log, &report), report);
        assert!(log.copied());

        let editor = logview::editor(
            &log,
            crate::theme::Palette::DARK,
            REPORT_HEIGHT,
            REPORT_ID,
            |action| Event::ReportAction(ReportKind::Review, action),
            |viewport| Event::ReportScrolled(ReportKind::Review, viewport),
        );
        assert_eq!(
            editor.as_widget().size().height,
            iced::Length::Fixed(REPORT_HEIGHT)
        );
    }

    #[test]
    fn stale_worker_events_do_not_change_page() {
        let (mut page, _) = Page::new(test_paths());
        let _ = page.update(Event::Progress(999, "old".into()));
        let _ = page.update(Event::Finished(999, Ok(Outcome::Recovered)));
        assert!(!page.busy());
        assert!(page.take_outcome().is_none());
    }

    #[test]
    fn only_a_restore_offers_a_checkup() {
        let (mut page, _) = Page::new(test_paths());
        let offered = |page: &Page| {
            crate::layout_probe::texts(
                page.view(crate::theme::Palette::DARK, false),
                iced::Size::new(1200.0, 2000.0),
            )
            .iter()
            .any(|text| text == "Check for problems")
        };
        let (generation, _) = page.begin_work("working".into(), true);
        let _ = page.update(Event::Finished(
            generation,
            Ok(Outcome::Created("before".into())),
        ));
        assert!(page.result.is_some());
        assert!(!offered(&page), "a created snapshot");

        let (generation, _) = page.begin_work("working".into(), true);
        let _ = page.update(Event::Finished(
            generation,
            Ok(Outcome::Restored {
                label: "before".into(),
                retained_old_prefix: None,
            }),
        ));
        assert!(offered(&page), "a restore");

        let (generation, _) = page.begin_work("working".into(), true);
        let _ = page.update(Event::Finished(
            generation,
            Ok(Outcome::Deleted("before".into())),
        ));
        assert!(!offered(&page), "a deleted snapshot");
    }

    #[test]
    fn cancel_does_not_interrupt_finishing_work() {
        let (mut page, _) = Page::new(test_paths());
        let (generation, token) = page.begin_work("working".into(), true);
        let _ = page.update(Event::Finishing(generation));
        page.cancel();
        assert!(page.finishing());
        assert!(!token.is_canceled());
    }

    #[test]
    fn picker_includes_broken_registrations_and_skips_native() {
        let (_root, paths) = isolated_paths();
        fs::create_dir_all(paths.environments_dir()).unwrap();
        fs::write(paths.environment_config("broken"), "this is invalid").unwrap();
        fs::write(paths.environment_config("native"), "kind = 'native'\n").unwrap();
        let choices = read_choices(&paths).unwrap();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].name, "broken");
        assert!(choices[0].problem.is_some());
    }

    #[test]
    fn malformed_restore_marker_is_not_offered_for_rollback() {
        let (_root, paths) = isolated_paths();
        let marker = paths.restore_marker("broken");
        fs::create_dir_all(marker.parent().unwrap()).unwrap();
        fs::write(&marker, "bad marker").unwrap();
        let loaded = read_selected(&paths, "broken").unwrap();
        assert!(matches!(loaded.recovery, Recovery::Invalid(_)));
    }

    #[test]
    fn selection_cannot_replace_active_worker() {
        let (mut page, _) = Page::new(test_paths());
        page.selected = Some("first".into());
        let (generation, _) = page.begin_work("working".into(), true);
        let _ = page.select("second".into());
        assert_eq!(page.selected_name(), Some("first"));
        assert_eq!(page.generation, generation);
    }

    fn test_paths() -> Paths {
        Paths::from_lookup(|key| (key == "HOME").then(|| "/tmp".into())).unwrap()
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;

    /// The logs hold text, so a switch writes them again.
    #[test]
    fn a_switch_of_language_words_the_result_again() {
        use crate::language::sweep::Sweep;
        let mut app = crate::tests::app();
        let (mut page, _) = Page::new(app.paths.clone());
        let (generation, _) = page.begin_work("working".into(), true);
        let _ = page.update(Event::Finished(
            generation,
            Ok(Outcome::Deleted("ystrad".into())),
        ));
        let english = page.result_report.clone();
        assert!(english.contains("ystrad"), "{english}");
        app.snapshots_page = Some(page);
        app.appearance.language = Some("en-x-pirate".into());
        let shown = wineo_l10n::with_language("en-x-pseudo", || {
            app.sync_language();
            app.snapshots_page.as_ref().unwrap().result_report.clone()
        });
        assert_ne!(shown, english);
        let mut sweep = Sweep::default();
        sweep.labels("the result", &[shown], &["ystrad"]);
        sweep.done();
    }

    #[test]
    fn a_snapshot_choice_reads_from_a_catalog_under_pseudo() {
        use crate::language::sweep::Sweep;
        wineo_l10n::with_language("en-x-pseudo", || {
            let mut sweep = Sweep::default();
            let choices = [None, Some("broken".to_owned())].map(|problem| {
                Choice {
                    name: "before-boss".into(),
                    problem: problem.map(Into::into),
                }
                .to_string()
            });
            sweep.labels("snapshot choices", &choices, &["before-boss"]);
            sweep.done();
        });
    }

    #[test]
    fn copy_progress_counts_one_entry_in_the_singular() {
        let line = |entries| progress_status(&ImportProgress::Checking { entries });
        assert_eq!(line(1), "Checking 1 entry...");
        assert_eq!(line(2), "Checking 2 entries...");
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(line(1), "Havin' a look at 1 entry...");
            assert_eq!(line(5), "Havin' a look at 5 entries...");
        });
    }

    #[test]
    fn a_layout_is_named_by_the_catalog() {
        assert_eq!(layout_label(ImportLayout::Wine), "Wine");
        assert_eq!(layout_label(ImportLayout::Proton), "Proton compatdata");
        wineo_l10n::with_language("en-x-pseudo", || {
            assert_eq!(layout_label(ImportLayout::Wine), "[Ŵîñé]");
            assert_ne!(layout_label(ImportLayout::Proton), "Proton compatdata");
        });
    }

    #[test]
    fn progress_is_worded_when_its_drawn() {
        const CATALOG: &str = "core-list-items = WARNED OF { $items }";
        let made = [
            ImportProgress::Copied { path: "/p".into() },
            ImportProgress::Warning(wineo_core::text::listed(&["a".into()]).into()),
        ]
        .map(|progress| progress_status(&progress));
        assert_eq!(made[0], "Copying /p...");
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(made[0], "Copyin' /p...");
        });
        wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
            assert_eq!(made[1], "WARNED OF a");
        });
    }

    /// Under the pseudo-locale the page shows only catalog text, besides
    /// names, labels, and paths: environments, snapshots, a review, work,
    /// each outcome, and errors.
    #[test]
    fn the_snapshots_page_is_all_from_catalogs() {
        use crate::language::sweep::Sweep;
        wineo_l10n::with_language("en-x-pseudo", || {
            let mut sweep = Sweep::default();
            let size = iced::Size::new(1200.0, 2000.0);
            let data = [
                "vossk",
                "vrakt",
                "forra",
                "2026-01-02T03:04:05Z",
                "/tmp/old-prefix",
                "config is invalid",
                "marker is malformed",
                "disk full",
            ];
            let paths = Paths::from_lookup(|key| (key == "HOME").then(|| "/tmp".into())).unwrap();
            let (mut page, _) = Page::new(paths);
            sweep.look("loading", page.view(Palette::DARK, false), size, &data);
            let generation = page.generation;
            let _ = page.update(Event::EnvironmentsLoaded(
                generation,
                Ok(vec![
                    Choice {
                        name: "vossk".into(),
                        problem: None,
                    },
                    Choice {
                        name: "vrakt".into(),
                        problem: Some("config is invalid".into()),
                    },
                ]),
            ));
            let generation = page.generation;
            let _ = page.update(Event::Loaded(
                generation,
                Ok(Loaded {
                    snapshots: Ok(vec![SnapshotInfo {
                        label: "forra".into(),
                        created_at: "2026-01-02T03:04:05Z".into(),
                        path: "/tmp/snapshots/before".into(),
                    }]),
                    recovery: Recovery::Ready,
                }),
            ));
            sweep.look("snapshots", page.view(Palette::DARK, false), size, &data);
            let _ = page.update(Event::DeleteReview("forra".into()));
            sweep.look(
                "reviewing a delete",
                page.view(Palette::DARK, false),
                size,
                &data,
            );
            let _ = page.update(Event::Dismiss);
            let _ = page.update(Event::RecoverReview);
            sweep.look(
                "reviewing a recovery",
                page.view(Palette::DARK, false),
                size,
                &data,
            );
            let _ = page.update(Event::Dismiss);
            for outcome in [
                Ok(Outcome::Created("forra".into())),
                Ok(Outcome::Restored {
                    label: "forra".into(),
                    retained_old_prefix: None,
                }),
                Ok(Outcome::Restored {
                    label: "forra".into(),
                    retained_old_prefix: Some("/tmp/old-prefix".into()),
                }),
                Ok(Outcome::Deleted("forra".into())),
                Ok(Outcome::Recovered),
                Err("disk full".into()),
            ] {
                let (generation, _) =
                    page.begin_work(Saying::said(|| tr!("snapshots-finishing")), true);
                let _ = page.update(Event::Progress(
                    generation,
                    progress_status(&ImportProgress::Checking { entries: 3 }),
                ));
                sweep.look("working", page.view(Palette::DARK, true), size, &data);
                page.cancel();
                sweep.look("canceling", page.view(Palette::DARK, true), size, &data);
                let place = format!("finished: {outcome:?}");
                let _ = page.update(Event::Finished(generation, outcome));
                sweep.look(&place, page.view(Palette::DARK, false), size, &data);
            }
            let generation = page.generation;
            let _ = page.update(Event::Loaded(
                generation,
                Ok(Loaded {
                    snapshots: Err("disk full".into()),
                    recovery: Recovery::Invalid("marker is malformed".into()),
                }),
            ));
            sweep.look(
                "unreadable snapshots",
                page.view(Palette::DARK, false),
                size,
                &data,
            );
            let generation = page.generation;
            let _ = page.update(Event::EnvironmentsLoaded(
                generation,
                Err("disk full".into()),
            ));
            sweep.look(
                "unreadable environments",
                page.view(Palette::DARK, false),
                size,
                &data,
            );
            sweep.done();
        });
    }

    #[test]
    fn a_delete_has_no_report_and_a_broken_environment_says_so() {
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| "/tmp".into())).unwrap();
        let report = review_report(&paths, &Review::Delete("x".into()), false);
        assert_eq!(report, "");
        let choice = Choice {
            name: "game".into(),
            problem: Some("broken".into()),
        };
        assert_eq!(choice.to_string(), "game (needs attention)");
    }
}
