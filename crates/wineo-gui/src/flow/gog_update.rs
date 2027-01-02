//! Updating a GOG game, or finishing an interrupted update or install, like
//! `wineo update NAME`, on the track the game follows: a review of what
//! changes, the update with progress and cancel, then what changed and which
//! of your files it touched. A Windows installer that never started is
//! offered once as its own setup window.

use crate::ui::text_input;
use std::cell::RefCell;
use std::time::Duration;
use wineo_core::text::{Message as CoreMessage, Text as CoreText};

use iced::futures::channel::mpsc::unbounded;
use iced::widget::{column, row, text};
use iced::{Center, Element, Fill, Task};
use wineo_core::cancel::Token;
use wineo_core::gog::account::{AccountError, Session};
use wineo_core::gog::api::{Client, Secret};
use wineo_core::gog::folder::{JournalKind, Track};
use wineo_core::gog::update::galaxy::present::{
    Label, Reporter as GalaxyReporter, Wording, restart_lines,
};
use wineo_core::gog::update::galaxy::{self as core_galaxy, GalaxyError, PlannedUpdate};
use wineo_core::gog::update::windows::{Event as WindowsEvent, SetupError};
use wineo_core::gog::update::{
    self, Options, Pending, Plan, Reporter, ReviewLabel, UpdateError, Updated,
};
use wineo_core::key_store::{Keyring, SystemKeyring};
use wineo_core::paths::Paths;
use wineo_core::supervisor::{Notice, Watched};

use super::Action;
use super::frame;
use super::review_card::ReviewCard;
use crate::language::{self, Saying, tr};
use crate::task;
use crate::theme::Palette;
use crate::ui::{accent_base, secondary_button};

/// What a logged-out update that can't finish from saved packages says.
pub(crate) fn logged_out() -> String {
    tr!("gog-logged-out")
}

fn canceled() -> String {
    tr!("store-update-canceled")
}

pub(super) const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Planning,
    Review,
    Working,
    /// Asking whether to run an installer that never started as its own
    /// setup window.
    Question,
    /// Asking for the password of a private branch the plan needs.
    Password,
    Finished,
}

/// What planning found, cloneable for the page's events.
#[derive(Debug, Clone)]
pub(crate) enum Planned {
    UpToDate,
    /// A pinned game, with what to say instead of updating it.
    Pinned(CoreMessage),
    Update(Box<Pending>),
    Galaxy(Box<core_galaxy::update::Plan>),
    /// Only the branch or pin changes.
    Follow(Box<core_galaxy::FollowPlan>),
    /// The plan needs a private branch's password, and none is saved.
    NeedsPassword {
        title: String,
        branch: String,
    },
    /// GOG didn't list the branch with the password typed for it, which
    /// may be wrong, so it can be typed again.
    Refused {
        title: String,
        branch: String,
        message: Saying,
    },
}

/// An update to review and apply, on the track the game is on.
#[derive(Debug, Clone)]
pub(crate) enum Ready {
    Installer(Box<Pending>),
    Galaxy(Box<core_galaxy::update::Plan>),
    /// A change of branch or pin that moves no files.
    Follow(Box<core_galaxy::FollowPlan>),
}

/// How a review names the work, with the environment it's for.
fn action_line(kind: JournalKind, recovery: bool, name: &str) -> String {
    match (kind, recovery) {
        (JournalKind::Reinstall, false) => tr!("gog-update-action-reinstall", name = name),
        (JournalKind::Reinstall, true) => tr!("gog-update-action-reinstall-finish", name = name),
        (JournalKind::Repair, false) => tr!("gog-update-action-repair", name = name),
        (JournalKind::Repair, true) => tr!("gog-update-action-repair-finish", name = name),
        (JournalKind::Install, true) => tr!("gog-update-action-install-finish", name = name),
        (_, true) => tr!("gog-update-action-update-finish", name = name),
        (_, false) => tr!("gog-update-action-update", name = name),
    }
}

/// What a finished operation says it did, with its full stop.
fn done_line(kind: JournalKind, recovery: bool, name: &str) -> String {
    match (kind, recovery) {
        (JournalKind::Reinstall, false) => tr!("gog-update-done-reinstalled", name = name),
        (JournalKind::Reinstall, true) => tr!("gog-update-done-reinstall-finished", name = name),
        (JournalKind::Repair, false) => tr!("store-done-repaired", name = name),
        (JournalKind::Repair, true) => tr!("store-done-repair-finished", name = name),
        (JournalKind::Install, true) => tr!("gog-update-done-install-finished", name = name),
        (_, true) => tr!("store-done-update-finished", name = name),
        (_, false) => tr!("store-done-updated", name = name),
    }
}

/// How a review names a change of branch or pin.
fn follow_action(plan: &core_galaxy::FollowPlan, name: &str) -> String {
    if plan.to().pinned.is_some() && plan.to().pinned != plan.from().pinned {
        tr!("gog-update-action-pin", name = name)
    } else if plan.to().branch != plan.from().branch {
        tr!("gog-update-action-switch-branch", name = name)
    } else {
        tr!("gog-update-action-unpin", name = name)
    }
}

/// What a finished change of branch or pin says it did.
fn follow_done(plan: &core_galaxy::FollowPlan) -> String {
    let name = plan.environment();
    let to = plan.to();
    if let (Some(build), true) = (&to.pinned, to.pinned != plan.from().pinned) {
        return tr!(
            "gog-update-done-pinned",
            name = name,
            build = build.as_str()
        );
    }
    match (&to.branch, to.branch != plan.from().branch) {
        (None, true) => tr!("gog-update-done-default-branch", name = name),
        (Some(branch), true) => tr!(
            "gog-update-done-branch",
            name = name,
            branch = branch.as_str()
        ),
        _ => tr!("gog-update-done-follows-again", name = name),
    }
}

impl Ready {
    /// What the page is doing to `name`, for its title and status.
    fn action(&self, name: &str) -> String {
        match self {
            Self::Installer(pending) => action_line(pending.kind(), pending.is_recovery(), name),
            Self::Galaxy(plan) => action_line(plan.kind(), plan.is_recovery(), name),
            Self::Follow(plan) => follow_action(plan, name),
        }
    }

    fn kind(&self) -> JournalKind {
        match self {
            Self::Installer(pending) => pending.kind(),
            Self::Galaxy(plan) => plan.kind(),
            Self::Follow(_) => JournalKind::Update,
        }
    }

    fn is_recovery(&self) -> bool {
        match self {
            Self::Installer(pending) => pending.is_recovery(),
            Self::Galaxy(plan) => plan.is_recovery(),
            Self::Follow(_) => false,
        }
    }

    fn warnings(&self) -> &[CoreMessage] {
        match self {
            Self::Installer(pending) => pending.warnings(),
            Self::Galaxy(plan) => plan.warnings(),
            Self::Follow(plan) => plan.warnings(),
        }
    }

    /// The review's main button.
    fn button(&self) -> String {
        if matches!(self, Self::Follow(_)) {
            return tr!("gog-update-button-switch");
        }
        match (self.kind(), self.is_recovery()) {
            (_, true) => tr!("gog-update-button-finish"),
            (JournalKind::Repair, false) => tr!("gog-update-button-repair"),
            (JournalKind::Reinstall, false) => tr!("gog-update-button-reinstall"),
            _ => tr!("gog-update-button-update"),
        }
    }

    /// Whether this runs an installer as its own setup window, which only
    /// an installer-track update does.
    fn wizard(&self) -> bool {
        matches!(self, Self::Installer(pending) if pending.wizard())
    }
}

/// Why an update didn't finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Canceled. `journal` says whether it had started changing the game
    /// folder, which leaves an update to finish.
    Canceled {
        journal: bool,
    },
    /// The game's Windows installer never started on a first attempt, and
    /// running it as its own setup window may get further. `message` says
    /// what happened, for when that's declined.
    NotStarted {
        label: Saying,
        message: Saying,
    },
    Failed(Saying),
}

impl Failure {
    #[cfg(test)]
    fn message(&self, name: &str) -> String {
        self.message_for(name, false).whole()
    }

    /// What the page says, naming an interrupted install as one.
    fn message_for(&self, name: &str, install: bool) -> Saying {
        match self {
            Self::Canceled { journal: true } if install => {
                let hint = finish_hint(JournalKind::Install, name);
                Saying::said(move || tr!("store-install-interrupted", hint = hint.whole()))
            }
            Self::Canceled { journal: true } => {
                let hint = finish_hint(JournalKind::Update, name);
                Saying::said(move || tr!("store-update-interrupted", hint = hint.whole()))
            }
            Self::Canceled { journal: false } => Saying::said(canceled),
            Self::NotStarted { message, .. } | Self::Failed(message) => message.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Back,
    Planned(u64, Result<Planned, Saying>),
    Update,
    /// The answer to the setup window question.
    SetupWindow(bool),
    /// The private branch's password, as typed.
    Password(Secret),
    /// Plans again with the password typed.
    Continue,
    Cancel,
    Force,
    Progress(u64, Saying),
    Finished(u64, Result<Box<Updated>, Failure>),
    BackToLibrary,
}

pub(crate) struct Page {
    paths: Paths,
    name: String,
    step: Step,
    generation: u64,
    ready: Option<Ready>,
    updated: Option<Box<Updated>>,
    /// Set once an update finished, until the app takes it to clear the
    /// card's badge.
    done: Option<String>,
    token: Option<Token>,
    status: Saying,
    error: Option<Saying>,
    note: Option<Saying>,
    /// The installer the setup window question is about.
    question: Option<Failure>,
    /// Set while planning again to run the setup window, which then starts
    /// without another review.
    wizard: bool,
    /// What planning asks for: a branch or build, a repair, or a move.
    options: Options,
    /// The private branch the password question is about, and its title.
    asked: Option<(String, String)>,
    password: Secret,
    action: Option<Action>,
}

impl Page {
    pub(crate) fn new(paths: Paths, name: String) -> (Self, Task<Event>) {
        Self::with_options(paths, name, Options::default())
    }

    /// A page that plans with `options`, as the Version picker asks.
    pub(crate) fn with_options(
        paths: Paths,
        name: String,
        options: Options,
    ) -> (Self, Task<Event>) {
        let mut page = Self {
            paths,
            name,
            step: Step::Planning,
            generation: 0,
            ready: None,
            updated: None,
            done: None,
            token: None,
            status: Saying::default(),
            error: None,
            note: None,
            question: None,
            wizard: false,
            options,
            asked: None,
            password: Secret::new(""),
            action: None,
        };
        let task = page.plan();
        (page, task)
    }

    fn next_generation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    pub(crate) fn busy(&self) -> bool {
        self.token.is_some()
    }

    pub(crate) fn waiting(&self) -> bool {
        !self.status.is_empty()
    }

    pub(crate) fn cancel(&mut self, force: bool) {
        if let Some(token) = &self.token {
            self.status = frame::request_stop(token, force);
        }
    }

    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.action.take()
    }

    /// The environment an update just finished for, once.
    pub(crate) fn take_updated(&mut self) -> Option<String> {
        self.done.take()
    }

    pub(crate) fn submit(&mut self) -> Task<Event> {
        match self.step {
            Step::Review => self.start(),
            Step::Question => self.update(Event::SetupWindow(true)),
            Step::Password => self.update(Event::Continue),
            Step::Finished => self.update(Event::BackToLibrary),
            Step::Planning | Step::Working => Task::none(),
        }
    }

    pub(crate) fn back(&mut self) -> Task<Event> {
        if self.busy() {
            return Task::none();
        }
        self.next_generation();
        self.status.clear();
        self.exit();
        Task::none()
    }

    fn exit(&mut self) {
        self.asked = None;
        self.password = Secret::new("");
        self.action = Some(Action::Library {
            name: Some(self.name.clone()),
            launch: false,
        });
    }

    fn plan(&mut self) -> Task<Event> {
        self.plan_with(None)
    }

    /// Plans, with `password` for the private branch the plan uses.
    fn plan_with(&mut self, password: Option<Secret>) -> Task<Event> {
        self.plan_job(password).spawn()
    }

    /// Starts planning, with the work left to run.
    fn plan_job(&mut self, password: Option<Secret>) -> PlanJob {
        self.step = Step::Planning;
        let title = self.name.clone();
        self.status = Saying::said(move || tr!("gog-checking-with-gog", title = title.as_str()));
        let generation = self.next_generation();
        let (paths, name) = (self.paths.clone(), self.name.clone());
        // Planning is work too: Back waits for it, Cancel stops it, and
        // closing the window asks first.
        let token = Token::new();
        self.token = Some(token.clone());
        let options = self.planning_options(password);
        PlanJob {
            generation,
            paths,
            name,
            options,
            token,
        }
    }

    /// Continue: plans again with the password typed, which the page then
    /// forgets. None while there's nothing to send.
    fn continue_job(&mut self) -> Option<PlanJob> {
        if self.step != Step::Password || self.password.expose().is_empty() {
            return None;
        }
        let password = std::mem::replace(&mut self.password, Secret::new(""));
        self.error = None;
        Some(self.plan_job(Some(password)))
    }

    /// The generation its planning answers carry.
    #[cfg(test)]
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// What the page was opened to do.
    #[cfg(test)]
    pub(crate) fn options(&self) -> &Options {
        &self.options
    }

    /// What the next plan asks core for.
    fn planning_options(&self, password: Option<Secret>) -> Options {
        Options {
            wizard: self.wizard,
            password,
            ..self.options.clone()
        }
    }

    fn start(&mut self) -> Task<Event> {
        let Some(ready) = self.ready.clone() else {
            return Task::none();
        };
        if self.busy() || self.waiting() {
            return Task::none();
        }
        let token = Token::new();
        self.token = Some(token.clone());
        self.step = Step::Working;
        self.error = None;
        let (doing, name) = (ready.clone(), self.name.clone());
        self.status = Saying::said(move || tr!("gog-update-working", action = doing.action(&name)));
        let generation = self.next_generation();
        let paths = self.paths.clone();
        let (sender, receiver) = unbounded();
        let work = Task::perform(
            task::join(
                move || {
                    let client = wineo_core::gog::client_from_env()
                        .map_err(|error| Failure::Failed(Saying::top(&error)))?;
                    apply_ready(&paths, &keyring(), client, &ready, &token, |line| {
                        let _ = sender.unbounded_send(Event::Progress(generation, line));
                    })
                    .map(Box::new)
                },
                |error| Failure::Failed(Saying::top(&error)),
            ),
            move |result| Event::Finished(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    pub(crate) fn update(&mut self, event: Event) -> Task<Event> {
        match event {
            Event::Back => self.back(),
            Event::Planned(generation, result) if generation == self.generation => {
                self.status.clear();
                self.token = None;
                self.asked = None;
                match result {
                    Ok(Planned::UpToDate) => {
                        self.note = Some(Saying::said(|| tr!("store-up-to-date")));
                        self.done = Some(self.name.clone());
                        self.step = Step::Finished;
                    }
                    Ok(Planned::Pinned(message)) => {
                        self.note = Some(message.into());
                        self.done = Some(self.name.clone());
                        self.step = Step::Finished;
                    }
                    Ok(Planned::Update(pending)) => {
                        return self.reviewed(Ready::Installer(pending));
                    }
                    Ok(Planned::Galaxy(plan)) => return self.reviewed(Ready::Galaxy(plan)),
                    Ok(Planned::Follow(plan)) => return self.reviewed(Ready::Follow(plan)),
                    Ok(Planned::NeedsPassword { title, branch }) => {
                        self.asked = Some((branch, title));
                        self.password = Secret::new("");
                        self.error = None;
                        self.step = Step::Password;
                    }
                    Ok(Planned::Refused {
                        title,
                        branch,
                        message,
                    }) => {
                        self.asked = Some((branch, title));
                        self.password = Secret::new("");
                        self.error = Some(message);
                        self.step = Step::Password;
                    }
                    Err(error) => {
                        if self.wizard {
                            self.step = Step::Finished;
                        }
                        self.wizard = false;
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            Event::Update if self.step == Step::Review => self.start(),
            Event::SetupWindow(run) if self.step == Step::Question => {
                let Some(question) = self.question.take() else {
                    return Task::none();
                };
                if run {
                    self.wizard = true;
                    self.error = None;
                    return self.plan();
                }
                let install = self.installs();
                self.error = Some(question.message_for(&self.name, install));
                self.step = Step::Finished;
                Task::none()
            }
            Event::Password(password) if self.step == Step::Password => {
                self.password = password;
                Task::none()
            }
            Event::Continue => self.continue_job().map_or_else(Task::none, PlanJob::spawn),
            Event::Cancel if matches!(self.step, Step::Planning | Step::Working) => {
                self.cancel(false);
                Task::none()
            }
            Event::Force if matches!(self.step, Step::Planning | Step::Working) => {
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
                self.step = Step::Finished;
                match result {
                    Ok(updated) => {
                        self.done = Some(self.name.clone());
                        self.updated = Some(updated);
                    }
                    // Asked once: a setup window that also never starts is
                    // only reported.
                    Err(failure @ Failure::NotStarted { .. })
                        if self.ready.as_ref().is_some_and(|ready| !ready.wizard()) =>
                    {
                        self.question = Some(failure);
                        self.step = Step::Question;
                    }
                    Err(failure) => {
                        let install = self.installs();
                        self.error = Some(failure.message_for(&self.name, install));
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

    /// Shows `ready` for review, or runs it at once when the setup window
    /// was asked for.
    fn reviewed(&mut self, ready: Ready) -> Task<Event> {
        self.ready = Some(ready);
        self.step = Step::Review;
        if std::mem::take(&mut self.wizard) {
            return self.start();
        }
        Task::none()
    }

    /// Whether this finishes an interrupted install rather than updating.
    fn installs(&self) -> bool {
        self.ready
            .as_ref()
            .is_some_and(|ready| ready.kind() == JournalKind::Install)
    }

    pub(crate) fn view(&self, palette: Palette) -> Element<'_, Event> {
        let title = match (self.step, self.ready.as_ref()) {
            (Step::Planning, _) | (_, None) => {
                tr!("gog-update-action-update", name = self.name.as_str())
            }
            (_, Some(ready)) => ready.action(&self.name),
        };
        let heading = text(title)
            .size(22)
            .font(crate::fonts::semibold())
            .color(palette.foreground);
        let mut body = column![heading].spacing(14).width(Fill);
        if !self.status.is_empty() {
            body = body.push(frame::status_row(&self.status, palette));
        }
        if let Some(error) = &self.error {
            body = body.push(text(error).color(palette.danger));
        }
        if let Some(note) = &self.note {
            body = body.push(text(note));
        }
        if let Some(Failure::NotStarted { label, .. }) = &self.question {
            body = body.push(text(setup_question(label)));
        }
        if let (Step::Password, Some((branch, title))) = (self.step, &self.asked) {
            body = body.push(text(tr!(
                "gog-update-branch-private",
                branch = branch.as_str(),
                title = title.as_str()
            )));
            body = body.push(
                text_input(&tr!("store-password"), self.password.expose())
                    .secure(true)
                    .on_input(|value| Event::Password(Secret::new(value)))
                    .on_submit(Event::Continue)
                    .padding([6, 10])
                    .width(Fill)
                    .style(move |_, status| crate::chips::input_style(palette, status)),
            );
        }
        match (self.step, &self.ready, &self.updated) {
            (Step::Review | Step::Working, Some(ready), _) => {
                let mut card = ReviewCard::new(160.0, palette);
                for (label, value) in ready_rows(&self.paths, ready) {
                    card.shown(label, value);
                }
                body = body.push(card.view());
                if let Ready::Galaxy(plan) = ready {
                    for note in plan.note_lines() {
                        body = body.push(text(language::text(&note)).size(13).color(palette.muted));
                    }
                }
                for warning in ready.warnings() {
                    body = body.push(
                        text(language::message(warning).whole())
                            .size(13)
                            .color(palette.warning),
                    );
                }
            }
            (Step::Finished, Some(ready), Some(updated)) => {
                for line in ready_lines(ready, updated) {
                    body = body.push(text(line));
                }
                for (heading, items) in ready_lists(ready, updated) {
                    let mut list = column![crate::ui::section_heading(heading, palette)].spacing(4);
                    for item in items {
                        list = list.push(text(item).size(13));
                    }
                    body = body.push(list);
                }
                for line in restart_lines(&updated.needs_restart) {
                    body = body.push(text(language::text(&line)).size(13));
                }
                // The plan's warnings came first, and the review showed them.
                for warning in updated.warnings.iter().skip(ready.warnings().len()) {
                    body = body.push(
                        text(language::message(warning).whole())
                            .size(13)
                            .color(palette.warning),
                    );
                }
            }
            _ => {}
        }
        let back = secondary_button(tr!("flows-back"), palette)
            .on_press_maybe((!self.busy() && self.step != Step::Finished).then_some(Event::Back));
        let mut page = column![row![back], frame::scroll_body(body, None, palette)]
            .spacing(12)
            .max_width(frame::PAGE_MAX_WIDTH)
            .height(Fill);
        let footer: Option<Element<'_, Event>> = match self.step {
            Step::Review => self.ready.as_ref().map(|ready| {
                accent_base(ready.button(), palette.primary)
                    .on_press(Event::Update)
                    .into()
            }),
            Step::Password => Some(
                accent_base(tr!("store-continue"), palette.primary)
                    .on_press_maybe((!self.password.expose().is_empty()).then_some(Event::Continue))
                    .into(),
            ),
            Step::Planning | Step::Working => self.token.as_ref().map(|token| {
                frame::cancel_button(token, Event::Cancel, Event::Force, palette).into()
            }),
            Step::Question => Some(setup_window_buttons(palette, Event::SetupWindow)),
            Step::Finished => Some(
                secondary_button(tr!("flows-back-to-library"), palette)
                    .on_press(Event::BackToLibrary)
                    .into(),
            ),
        };
        if let Some(footer) = footer {
            page = page.push(frame::pinned(footer, palette));
        }
        frame::page_frame(page)
    }
}

/// Planning the page started, to run off the UI thread. The options hold a
/// typed password only until it runs.
pub(crate) struct PlanJob {
    pub(crate) generation: u64,
    paths: Paths,
    name: String,
    options: Options,
    token: Token,
}

impl PlanJob {
    pub(crate) fn run(self, keyring: &dyn Keyring, client: Client) -> Result<Planned, Saying> {
        plan_with_options(
            &self.paths,
            keyring,
            client,
            &self.name,
            self.options,
            &self.token,
        )
    }

    fn spawn(self) -> Task<Event> {
        let generation = self.generation;
        task::blocking(
            move || {
                let client =
                    wineo_core::gog::client_from_env().map_err(|error| Saying::top(&error))?;
                self.run(&keyring(), client)
            },
            move |result| Event::Planned(generation, result),
        )
    }
}

fn keyring() -> SystemKeyring {
    SystemKeyring::gog()
}

/// The question offered when a Windows installer never started.
pub(crate) fn setup_window_question(label: &str) -> String {
    tr!("gog-setup-question", label = label)
}

/// `setup_window_question` for a game's label, in one language.
pub(crate) fn setup_question(label: &Saying) -> String {
    language::as_one(|| setup_window_question(&label.whole()))
}

/// The answers to `setup_window_question`, the forward one accented.
pub(crate) fn setup_window_buttons<'a, E: Clone + 'a>(
    palette: Palette,
    answer: impl Fn(bool) -> E,
) -> Element<'a, E> {
    row![
        secondary_button(tr!("flows-no"), palette).on_press(answer(false)),
        accent_base(tr!("gog-setup-run"), palette.primary).on_press(answer(true)),
    ]
    .spacing(12)
    .align_y(Center)
    .wrap()
    .vertical_spacing(8)
    .into()
}

/// Plans updating `name`. Logged out, a game whose interrupted update has
/// its packages saved can still finish; anything else needs the login.
/// GOG's answers can't be interrupted, so a cancel takes effect once they
/// arrive, and the plan is then dropped.
#[cfg(test)]
pub(crate) fn plan_with(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    name: &str,
    token: &Token,
) -> Result<Planned, Saying> {
    plan_with_options(paths, keyring, client, name, Options::default(), token)
}

/// `plan_with`, with `options`: a branch or build, a repair, a move, a
/// password, or a Windows installer run as its own setup window. A private
/// branch with no password saved asks for one rather than failing.
pub(crate) fn plan_with_options(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    name: &str,
    options: Options,
    token: &Token,
) -> Result<Planned, Saying> {
    let mut session = Session::open(paths, keyring, client).map_err(|error| Saying::top(&error))?;
    let logged_out = session.is_none();
    let typed = options.password.is_some();
    let planned = core_galaxy::plan_update(paths, session.as_mut(), name, options, token);
    if token.is_canceled() {
        return Err(canceled_message(paths, name));
    }
    if let Err(error) = &planned
        && let Some(GalaxyError::NeedsPassword { title, branch, .. }) =
            error.downcast_ref::<GalaxyError>()
    {
        return Ok(Planned::NeedsPassword {
            title: title.clone(),
            branch: branch.clone(),
        });
    }
    if typed
        && let Err(error) = &planned
        && let Some(refused @ GalaxyError::Refused { title, branch }) =
            error.downcast_ref::<GalaxyError>()
    {
        return Ok(Planned::Refused {
            title: title.clone(),
            branch: branch.clone(),
            message: Saying::top(refused),
        });
    }
    match planned {
        Ok(
            PlannedUpdate::Installer(Plan::UpToDate { .. })
            | PlannedUpdate::Galaxy(core_galaxy::update::Planned::UpToDate { .. }),
        ) => Ok(Planned::UpToDate),
        Ok(PlannedUpdate::Installer(Plan::Update(pending))) => {
            Ok(Planned::Update(Box::new(pending)))
        }
        Ok(PlannedUpdate::Galaxy(core_galaxy::update::Planned::Update(plan))) => {
            Ok(Planned::Galaxy(Box::new(plan)))
        }
        Ok(PlannedUpdate::Galaxy(core_galaxy::update::Planned::Pinned(pinned))) => {
            Ok(Planned::Pinned(pinned.message()))
        }
        Ok(PlannedUpdate::Galaxy(core_galaxy::update::Planned::Follow(plan))) => {
            Ok(Planned::Follow(Box::new(plan)))
        }

        Err(error)
            if logged_out
                && matches!(
                    error.downcast_ref::<AccountError>(),
                    Some(AccountError::LoggedOut)
                ) =>
        {
            let message = Saying::said(self::logged_out);
            Err(match update::journal_of(paths, name) {
                Some(journal) => message.with_hint(finish_hint(journal.kind, name)),
                None => message,
            })
        }
        Err(error) => Err(planning_failed(paths, name, &error)),
    }
}

/// What a cancel during planning says: that an update is left to finish when
/// the folder has a journal, else only that it was canceled.
fn canceled_message(paths: &Paths, name: &str) -> Saying {
    match update::journal_of(paths, name) {
        Some(journal) => Failure::Canceled { journal: true }
            .message_for(name, journal.kind == JournalKind::Install),
        None => Saying::said(canceled),
    }
}

/// A planning failure, ending with how to finish the game's unfinished
/// operation when the folder has a journal. A Galaxy install's journal can't
/// be finished here, so it says to use the library instead of core's
/// refusal.
fn planning_failed(paths: &Paths, name: &str, error: &anyhow::Error) -> Saying {
    let message = Saying::of(error);
    let Some(journal) = update::journal_of(paths, name) else {
        return message;
    };
    if journal.kind == JournalKind::Install && journal.target.track == Track::Galaxy {
        let name = name.to_owned();
        return Saying::said(move || tr!("gog-install-didnt-finish", name = name.as_str()));
    }
    message.with_hint(finish_hint(journal.kind, name))
}

/// Applies `pending`, sending a status line for each step and about ten a
/// second while bytes move.
pub(crate) fn apply_with(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    pending: &Pending,
    token: &Token,
    mut say: impl FnMut(Saying),
) -> Result<Updated, Failure> {
    let mut session = Session::open(paths, keyring, client)
        .map_err(|error| Failure::Failed(Saying::top(&error)))?;
    let logged_out = session.is_none();
    let mut reporter = Reporter::new(pending.product_labels(), PROGRESS_INTERVAL);
    update::apply(paths, session.as_mut(), pending, token, |step| {
        if let Some(line) = reporter.line(&step) {
            say(line.into());
        }
    })
    .map_err(|error| {
        let hint = |failure| hinted(paths, pending.environment(), failure);
        if let Some(UpdateError::Canceled { journal }) = error.downcast_ref::<UpdateError>() {
            return Failure::Canceled { journal: *journal };
        }
        if let Some(failure) = setup_failure(&error, pending) {
            return if says_hint(&error, pending.is_recovery()) {
                failure
            } else {
                hint(failure)
            };
        }
        if logged_out
            && matches!(
                error.downcast_ref::<AccountError>(),
                Some(AccountError::LoggedOut)
            )
        {
            return hint(Failure::Failed(Saying::said(self::logged_out)));
        }
        hint(Failure::Failed(Saying::of(&error)))
    })
}

/// Applies `ready` on its track.
pub(crate) fn apply_ready(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    ready: &Ready,
    token: &Token,
    say: impl FnMut(Saying),
) -> Result<Updated, Failure> {
    match ready {
        Ready::Installer(pending) => apply_with(paths, keyring, client, pending, token, say),
        Ready::Galaxy(plan) => apply_galaxy_with(paths, keyring, client, plan, token, say),
        Ready::Follow(plan) => apply_follow(paths, plan, token),
    }
}

/// Records a change of branch or pin, which needs neither GOG nor a login.
pub(crate) fn apply_follow(
    paths: &Paths,
    plan: &core_galaxy::FollowPlan,
    token: &Token,
) -> Result<Updated, Failure> {
    core_galaxy::switch::apply(paths, plan, token).map_err(|error| {
        if let Some(UpdateError::Canceled { journal }) = error.downcast_ref::<UpdateError>() {
            return Failure::Canceled { journal: *journal };
        }
        Failure::Failed(Saying::of(&error))
    })
}

/// Applies a Galaxy `plan`, sending a status line for each stage and about
/// ten a second while bytes move.
pub(crate) fn apply_galaxy_with(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    plan: &core_galaxy::update::Plan,
    token: &Token,
    say: impl FnMut(Saying),
) -> Result<Updated, Failure> {
    let mut session = Session::open(paths, keyring, client)
        .map_err(|error| Failure::Failed(Saying::top(&error)))?;
    // A Galaxy update fetches from GOG whatever it finishes.
    let Some(session) = session.as_mut() else {
        return Err(Failure::Failed(Saying::said(self::logged_out)));
    };
    let say = RefCell::new(say);
    let mut reporter = GalaxyReporter::new(PROGRESS_INTERVAL);
    core_galaxy::update::apply_with_events(
        paths,
        session,
        plan,
        token,
        |step| {
            if let Some(line) = reporter.line(&step) {
                (say.borrow_mut())(line.into());
            }
        },
        |event| {
            let line = match event {
                WindowsEvent::Watched(Watched::Notice(Notice::Stopping)) => {
                    Some(Saying::said(|| tr!("gog-update-setup-canceling")))
                }
                WindowsEvent::Watched(Watched::Notice(Notice::Killing)) => {
                    Some(Saying::said(|| tr!("gog-update-setup-killing")))
                }
                WindowsEvent::Watched(Watched::Notice(Notice::Warning(error))) => {
                    let error = Saying::top(&error);
                    Some(Saying::made(move || {
                        error
                            .worded()
                            .inside(|error| tr!("gog-update-setup-warning", error = error))
                    }))
                }
                _ => None,
            };
            if let Some(line) = line {
                (say.borrow_mut())(line);
            }
        },
    )
    .map_err(|error| {
        if let Some(UpdateError::Canceled { journal }) = error.downcast_ref::<UpdateError>() {
            return Failure::Canceled { journal: *journal };
        }
        if let Some(GalaxyError::Setup {
            title,
            label,
            detail,
        }) = error.downcast_ref::<GalaxyError>()
        {
            let (title, label, detail) = (title.clone(), label.clone(), detail.clone());
            return Failure::Failed(Saying::made(move || {
                language::message(&detail).inside(|detail| {
                    tr!(
                        "gog-setup-step-failed",
                        title = title.as_str(),
                        label = language::text(&label),
                        detail = detail
                    )
                })
            }));
        }
        Failure::Failed(Saying::of(&error))
    })
    .map_err(|failure| hinted(paths, plan.environment(), failure))
}

/// How to finish what `kind` left, in the app's words.
fn finish_hint(kind: JournalKind, name: &str) -> Saying {
    let name = name.to_owned();
    Saying::said(move || {
        if kind == JournalKind::Install {
            tr!("gog-finish-install-hint", name = name.as_str())
        } else {
            tr!("store-finish-update-hint", name = name.as_str())
        }
    })
}

/// Ends a failure's message with how to finish the game's unfinished
/// operation, decided by the journal still being in its folder and not by
/// what failed. A cancel says its own, and what `says_hint` names never
/// comes here.
fn hinted(paths: &Paths, name: &str, failure: Failure) -> Failure {
    let Failure::Failed(message) = failure else {
        return failure;
    };
    let Some(journal) = update::journal_of(paths, name) else {
        return Failure::Failed(message);
    };
    Failure::Failed(message.with_hint(finish_hint(journal.kind, name)))
}

/// Whether `setup_failure` words `error` with how to finish the game in it.
fn says_hint(error: &anyhow::Error, recovery: bool) -> bool {
    match error.downcast_ref() {
        Some(SetupError::Partway { .. }) => true,
        Some(SetupError::NotStarted { .. }) => recovery,
        _ => false,
    }
}

/// How a Windows installer that stopped on its own left things, like
/// `wineo update` says it. An installer that never started on a first
/// attempt changed nothing, since the update drops its journal then;
/// finishing one keeps it.
fn setup_failure(error: &anyhow::Error, pending: &Pending) -> Option<Failure> {
    let name = pending.environment();
    let recovery = pending.is_recovery();
    let finish = finish_hint(pending.kind(), name);
    match error.downcast_ref::<SetupError>()? {
        SetupError::Canceled { .. } if recovery => Some(Failure::Canceled { journal: true }),
        SetupError::Canceled { .. } => Some(Failure::Canceled { journal: false }),
        SetupError::NotStarted {
            label,
            code,
            wizard,
            ..
        } => {
            let (shown, code) = (label.clone(), code.to_string());
            let message = Saying::made(move || {
                let label = language::text(&shown);
                if recovery {
                    tr!(
                        "gog-installer-never-started-recovery",
                        label = label,
                        code = code.as_str(),
                        hint = finish.whole()
                    )
                } else {
                    tr!(
                        "gog-installer-never-started",
                        label = label,
                        code = code.as_str()
                    )
                }
                .into()
            });
            Some(if *wizard {
                Failure::NotStarted {
                    label: label.clone().into(),
                    message,
                }
            } else {
                Failure::Failed(message)
            })
        }
        // Its own message names the CLI's way to finish it.
        SetupError::Partway { label, detail, .. } => Some(Failure::Failed(partway(
            label.clone(),
            detail.clone(),
            finish,
        ))),
        _ => None,
    }
}

/// An installer that failed after it started changing the game, with how to
/// finish it.
pub(super) fn partway(label: CoreText, detail: CoreMessage, hint: Saying) -> Saying {
    Saying::made(move || {
        language::message(&detail).inside(|detail| {
            tr!(
                "gog-installer-partway",
                label = language::text(&label),
                detail = detail,
                hint = hint.whole()
            )
        })
    })
}

/// The review's rows, the ones `wineo update NAME` prints.
pub(crate) fn review_rows(pending: &Pending) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = pending
        .review_rows(|path| path.display().to_string())
        .into_iter()
        .map(|(label, value)| {
            let label = match label {
                ReviewLabel::Folder => tr!("store-row-folder"),
                ReviewLabel::Product(label) => language::text(&label),
                ReviewLabel::Owner => tr!("store-row-owner"),
                ReviewLabel::Download => tr!("store-row-download"),
                ReviewLabel::Unpacked => tr!("store-row-unpacked"),
            };
            (label, language::text(&value))
        })
        .collect();
    // A game moving off Galaxy says so, right after the folder, as the CLI's
    // review does.
    if let Some(from) = pending.moves_from() {
        let to = pending.target().track;
        rows.insert(
            1,
            (
                tr!("store-row-track"),
                tr!(
                    "gog-track-move",
                    from = super::gog_install::track_name(from),
                    to = super::gog_install::track_name(to)
                ),
            ),
        );
    }
    rows
}

/// The review's rows on either track.
fn ready_rows(paths: &Paths, ready: &Ready) -> Vec<(String, String)> {
    match ready {
        Ready::Installer(pending) => review_rows(pending),
        Ready::Galaxy(plan) => galaxy_review_rows(paths, plan),
        Ready::Follow(plan) => plan
            .review_rows(|path| path.display().to_string(), Wording::App)
            .into_iter()
            .map(|row| galaxy_row(row, None))
            .collect(),
    }
}

/// A Galaxy update's review rows, the ones `wineo update NAME` prints.
pub(crate) fn galaxy_review_rows(
    paths: &Paths,
    plan: &core_galaxy::update::Plan,
) -> Vec<(String, String)> {
    let repair = plan.kind() == JournalKind::Repair;
    plan.review_rows(paths, |path| path.display().to_string(), Wording::App)
        .into_iter()
        .map(|(label, value)| match label {
            // A repair's download is no size, so the app words it.
            Label::Download if repair => (galaxy_label(label), tr!("gog-download-repair")),
            _ => galaxy_row((label, value), plan.moves_from()),
        })
        .collect()
}

/// A Galaxy row as the app shows it: its label in the app's words, and the
/// track by the app's names for the tracks, moving from `from` if it does.
fn galaxy_row((label, value): (Label, CoreText), from: Option<Track>) -> (String, String) {
    let value = match (&label, from) {
        (Label::Track, Some(from)) => tr!(
            "gog-track-move",
            from = super::gog_install::track_name(from),
            to = super::gog_install::track_name(Track::Galaxy)
        ),
        (Label::Track, None) => super::gog_install::track_name(Track::Galaxy),
        _ => language::text(&value),
    };
    (galaxy_label(label), value)
}

/// A Galaxy row's label as the app words it.
pub(crate) fn galaxy_label(label: Label) -> String {
    match label {
        Label::Folder => tr!("store-row-folder"),
        Label::Track => tr!("store-row-track"),
        Label::Branch => tr!("store-row-branch"),
        Label::Pin => tr!("store-row-pin"),
        Label::Owner => tr!("store-row-owner"),
        Label::Product(label) => language::text(&label),
        Label::Version => tr!("store-row-version"),
        Label::Dlc => tr!("store-row-dlc"),
        Label::Support => tr!("store-row-support"),
        Label::Check => tr!("store-row-check"),
        Label::Setup => tr!("store-row-setup"),
        Label::Download => tr!("store-row-download"),
    }
}

/// What a finished update says on either track.
fn ready_lines(ready: &Ready, updated: &Updated) -> Vec<String> {
    match ready {
        Ready::Installer(pending) => result_lines(pending, updated),
        Ready::Galaxy(plan) => galaxy_result_lines(plan, updated),
        Ready::Follow(plan) => {
            let mut lines = vec![follow_done(plan)];
            if updated.claimed {
                lines.push(now_owns(updated));
            }
            lines
        }
    }
}

/// What a finished Galaxy update says, before the lists of your files.
pub(crate) fn galaxy_result_lines(
    plan: &core_galaxy::update::Plan,
    updated: &Updated,
) -> Vec<String> {
    let mut lines = vec![done_line(
        plan.kind(),
        plan.is_recovery(),
        plan.environment(),
    )];
    lines.extend(plan.changes(updated).into_iter().map(|(label, change)| {
        tr!(
            "store-label-value",
            label = language::text(&label),
            change = language::text(&change)
        )
    }));
    if updated.claimed {
        lines.push(now_owns(updated));
    }
    lines
}

/// Says the environment took the folder over.
fn now_owns(updated: &Updated) -> String {
    tr!(
        "gog-update-now-owns",
        name = updated.environment.as_str(),
        folder = updated.folder.display().to_string()
    )
}

/// The files of yours a finished update touched, on either track.
fn ready_lists(ready: &Ready, updated: &Updated) -> Vec<(String, Vec<String>)> {
    match ready {
        Ready::Installer(_) | Ready::Follow(_) => result_lists(updated),
        // A repair or reinstall saves what didn't match GOG's.
        Ready::Galaxy(plan) => lists_under(
            updated,
            if matches!(plan.kind(), JournalKind::Repair | JournalKind::Reinstall) {
                tr!("gog-update-saved-aside-repair")
            } else {
                tr!("gog-update-saved-aside")
            },
        ),
    }
}

/// What a finished update says, before the lists of your files.
pub(crate) fn result_lines(pending: &Pending, updated: &Updated) -> Vec<String> {
    let mut lines = vec![done_line(
        pending.kind(),
        pending.is_recovery(),
        pending.environment(),
    )];
    lines.extend(pending.changes(updated).into_iter().map(|(label, change)| {
        tr!(
            "store-label-value",
            label = language::text(&label),
            change = language::text(&change)
        )
    }));
    if updated.claimed {
        lines.push(now_owns(updated));
    }
    lines
}

/// The files of yours an update touched, under the CLI's headings.
pub(crate) fn result_lists(updated: &Updated) -> Vec<(String, Vec<String>)> {
    lists_under(updated, tr!("gog-update-saved-aside"))
}

fn lists_under(updated: &Updated, saved_heading: String) -> Vec<(String, Vec<String>)> {
    let mut lists = Vec::new();
    if !updated.saved.is_empty() {
        lists.push((
            saved_heading,
            updated
                .saved
                .iter()
                .map(|saved| format!("{} -> {}", saved.path, saved.saved_as))
                .collect(),
        ));
    }
    if !updated.kept.is_empty() {
        lists.push((tr!("gog-update-kept"), updated.kept.clone()));
    }
    if !updated.overwritten.is_empty() {
        lists.push((tr!("gog-update-overwrote"), updated.overwritten.clone()));
    }
    lists
}

#[cfg(test)]
mod tests;
