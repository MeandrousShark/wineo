//! Looking game details up by itself (plan 0094): the question over the
//! Library, the first lookup's progress in its place, and the work behind
//! them. Core's `Fill` decides what to ask for; this runs it for as long as
//! the answer is yes, and tells it which game's panel is open.

use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use iced::futures::{SinkExt as _, Stream};
use iced::widget::{Space, column, row, text};
use iced::{Element, Length, Subscription, Task};
use wineo_core::cancel::Token;
#[cfg(test)]
use wineo_core::details;
use wineo_core::details::{Fill, Language, Next, Progress, Source, StoreId, Waiting, Wants, Why};
use wineo_core::library as saved;
use wineo_core::paths::Paths;
use wineo_core::text::Message as CoreMessage;

use crate::language::{Saying, tr};
use crate::library::Card;
use crate::panel_buttons::{PanelButton, Spot};
use crate::{App, Message, clock, focus_button, library_states, progress, rescan, task, ui, wake};

mod bar;

pub(crate) const YES_ID: &str = "library-lookup-yes";
pub(crate) const NO_ID: &str = "library-lookup-no";
pub(crate) const HIDE_ID: &str = "library-lookup-hide";

/// How long the panel stays on a game before that one goes first.
pub(crate) const REST: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(crate) struct Lookup {
    /// `[details]` as last read or written.
    saved: saved::Details,
    /// What the open Settings page last read, so only news from it counts.
    page: Option<Option<bool>>,
    /// An answer is being written, so the question's buttons wait for it.
    writing: bool,
    /// Hiding the strip is being written.
    hiding: bool,
    /// The strip was hidden or finished, whether that could be saved or not.
    hidden: bool,
    progress: Option<Progress>,
    waiting: Vec<Waiting>,
    /// Why nothing more is looked up until the app restarts.
    stuck: Option<CoreMessage>,
    /// The game whose panel is open, and since when.
    resting: Option<(String, Instant)>,
    wake: wake::Wake,
    pub(crate) desk: Desk,
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Answer(bool),
    /// With `[details]` as it's now, and how far along the lookup starts.
    Answered(Result<(saved::Details, Option<Progress>), Saying>),
    Hide,
    HideSaved(bool),
    Rested(u64),
    Counted(Progress, Vec<Waiting>),
    /// These games have something new saved.
    Found(Vec<StoreId>),
    /// A turn ended with news of no one game, as when the anti-cheat list
    /// came.
    Turned,
    /// It was turned off somewhere else.
    Off,
    Stuck(CoreMessage),
}

impl Event {
    /// Input from the Library, which an overlay or dialog blocks.
    pub(crate) fn is_input(&self) -> bool {
        matches!(self, Self::Answer(_) | Self::Hide)
    }
}

/// What the Settings page shows of the lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Status {
    /// While the first lookup, or one for new games, is under way.
    pub(crate) progress: Option<Progress>,
    pub(crate) waiting: Vec<Waiting>,
    pub(crate) stuck: Option<CoreMessage>,
}

/// What the app and the work behind it share.
#[derive(Clone)]
pub(crate) struct Desk(Arc<Shared>);

struct Shared {
    wants: Mutex<Wants>,
    look_again: std::sync::atomic::AtomicBool,
    /// Wakes work that has nothing to do.
    changed: tokio::sync::Notify,
    /// The running work's, to stop it with.
    token: Mutex<Token>,
    /// Makes the next turn panic.
    #[cfg(test)]
    breaks: std::sync::atomic::AtomicBool,
}

impl Default for Desk {
    fn default() -> Self {
        Self(Arc::new(Shared {
            wants: Mutex::new(Wants {
                front: None,
                language: Language::English,
            }),
            look_again: false.into(),
            changed: tokio::sync::Notify::new(),
            token: Mutex::new(Token::new()),
            #[cfg(test)]
            breaks: false.into(),
        }))
    }
}

impl Desk {
    fn wants(&self) -> Wants {
        #[cfg(test)]
        assert!(
            !self.0.breaks.load(std::sync::atomic::Ordering::Relaxed),
            "a turn broke"
        );
        let wants = self.0.wants.lock();
        wants.unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn want(&self, wants: Wants) {
        let mut held = self.0.wants.lock().unwrap_or_else(PoisonError::into_inner);
        if *held != wants {
            *held = wants;
            self.0.changed.notify_one();
        }
    }

    fn look_again(&self) {
        use std::sync::atomic::Ordering;
        self.0.look_again.store(true, Ordering::Relaxed);
        self.0.changed.notify_one();
    }

    pub(crate) fn take_look_again(&self) -> bool {
        use std::sync::atomic::Ordering;
        self.0.look_again.swap(false, Ordering::Relaxed)
    }

    fn begin(&self) -> CancelOnDrop {
        let token = Token::new();
        let mut held = self.0.token.lock().unwrap_or_else(PoisonError::into_inner);
        *held = token.clone();
        CancelOnDrop(token)
    }

    fn cancel(&self) {
        let token = self.0.token.lock();
        token.unwrap_or_else(PoisonError::into_inner).cancel();
    }
}

/// A turn runs on a thread that outlives the stream, so the stream takes it
/// along when it ends.
struct CancelOnDrop(Token);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// The subscription's identity: there's one, on or off.
struct Filling {
    paths: Paths,
    desk: Desk,
}

impl Hash for Filling {
    fn hash<H: Hasher>(&self, state: &mut H) {
        "game-lookup".hash(state);
    }
}

fn stream(filling: &Filling) -> impl Stream<Item = Message> + use<> {
    let (paths, desk) = (filling.paths.clone(), filling.desk.clone());
    // Tests never go online, whatever they subscribe to.
    #[cfg(test)]
    crate::test_child::assert_offline(std::env::var(details::TEST_ADDRESS).ok().as_deref());
    iced::stream::channel(1, async move |mut output| {
        // Everything ends when the app stops listening.
        let _ = fill(paths, desk, &mut output).await;
    })
}

async fn fill(
    paths: Paths,
    desk: Desk,
    output: &mut iced::futures::channel::mpsc::Sender<Message>,
) -> Result<(), iced::futures::channel::mpsc::SendError> {
    let token = desk.begin();
    let mut fill = match Fill::new(&paths) {
        Ok(fill) => Box::new(fill),
        Err(error) => {
            let stuck = Event::Stuck(CoreMessage::of(&error));
            return output.send(Message::Lookup(stuck)).await;
        }
    };
    let mut told = None;
    let mut is_off = false;
    loop {
        // Reading the library can take a moment, and what it says is worth
        // showing before the first request.
        for is_turn in [false, true] {
            let (held, cancel) = (desk.clone(), token.0.clone());
            let turn = tokio::task::spawn_blocking(move || {
                if !is_turn {
                    if held.take_look_again() {
                        fill.look_again();
                    }
                    fill.refresh();
                    return (fill, Ok(Next::Again(Vec::new())));
                }
                let next = fill.turn(&|| held.wants(), &cancel);
                (fill, next)
            });
            let (back, next) = match turn.await {
                Ok(turn) => turn,
                // It panicked, and took `fill` with it.
                Err(error) => {
                    let stuck = Event::Stuck(task::unfinished(error));
                    return output.send(Message::Lookup(stuck)).await;
                }
            };
            fill = back;
            let next = match next {
                Ok(next) => next,
                Err(error) => Next::Stuck(CoreMessage::of(&error)),
            };
            if next != Next::Off {
                // Nothing is said while the library can't be read, so what
                // was said before stays.
                if let Some(progress) = fill.progress() {
                    let now = (progress, fill.waiting());
                    if told.as_ref() != Some(&now) {
                        told = Some(now.clone());
                        let counted = Event::Counted(now.0, now.1);
                        output.send(Message::Lookup(counted)).await?;
                    }
                    is_off = false;
                }
            }
            match next {
                Next::Again(_) if !is_turn => {}
                Next::Again(found) if found.is_empty() => {
                    output.send(Message::Lookup(Event::Turned)).await?;
                }
                Next::Again(found) => output.send(Message::Lookup(Event::Found(found))).await?,
                Next::Wait(wait) => rest(wait, &desk).await,
                Next::Off => {
                    told = None;
                    if !std::mem::replace(&mut is_off, true) {
                        output.send(Message::Lookup(Event::Off)).await?;
                    }
                    rest(OFF_REST, &desk).await;
                }
                Next::Canceled => return Ok(()),
                Next::Stuck(reason) => {
                    return output.send(Message::Lookup(Event::Stuck(reason))).await;
                }
            }
        }
    }
}

/// How often it looks whether it may go on, once another window said no.
const OFF_REST: Duration = Duration::from_secs(30);

async fn rest(wait: Duration, desk: &Desk) {
    let _ = tokio::time::timeout(wait, desk.0.changed.notified()).await;
}

/// The question's words.
pub(crate) fn question() -> String {
    tr!("lookup-question")
}

/// The progress bar's words.
pub(crate) fn words(progress: Progress) -> String {
    tr!(
        "lookup-progress",
        tried = progress.tried,
        count = progress.total
    )
}

/// What the Settings page says about a source that isn't asked for now.
pub(crate) fn waiting_line(waiting: &Waiting) -> String {
    let source = match waiting.source {
        Source::Steam => "Steam",
        Source::GamesDb => "GOG",
        Source::ProtonDb => "ProtonDB",
        Source::GitHub => "GitHub",
    };
    let when = wineo_core::time::clock(
        clock::timestamp(),
        waiting.until,
        &wineo_core::time::LocalZone::new(),
    );
    match waiting.why {
        Why::SlowDown => tr!("settings-lookup-slow-down", source = source, when = when),
        Why::NoConnection => tr!("settings-lookup-unreachable", source = source, when = when),
        Why::Paused => tr!("settings-lookup-paused", source = source, when = when),
    }
}

/// Writes the answer, then says what's saved and how much there is to do.
fn answer(
    paths: &Paths,
    watch: &rescan::Watch,
    yes: bool,
) -> Result<(saved::Details, Option<Progress>), Saying> {
    let result = saved::set_details_lookup(paths, yes);
    watch.refresh_library(paths);
    result.map_err(|error| Saying::top(&error))?;
    let details = saved::load(paths).details;
    Ok((details, yes.then(|| Progress::of(paths)).flatten()))
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Answer(yes) => {
            if app.lookup.writing || !app.lookup_asks() {
                return Task::none();
            }
            app.lookup.writing = true;
            let (paths, watch) = (app.paths.clone(), app.shown.clone());
            task::blocking(
                move || answer(&paths, &watch, yes),
                |result| Message::Lookup(Event::Answered(result)),
            )
        }
        Event::Answered(result) => {
            app.lookup.writing = false;
            match result {
                Ok((details, progress)) => {
                    app.lookup.progress = progress;
                    app.set_lookup(details);
                    let finished = app.finish_lookup_strip();
                    Task::batch([app.outdate_reads(), finished])
                }
                Err(error) => {
                    app.flag_notice(
                        error.framed(|error| tr!("lookup-answer-failed", error = error)),
                    );
                    Task::none()
                }
            }
        }
        Event::Hide => app.hide_lookup_strip(),
        Event::HideSaved(is_saved) => {
            app.lookup.hiding = false;
            if !is_saved {
                return Task::none();
            }
            let details = saved::Details {
                strip_done: true,
                ..app.lookup.saved
            };
            app.set_lookup(details);
            app.outdate_reads()
        }
        // `sync_lookup` runs after every update, and does the rest.
        Event::Rested(generation) => {
            app.lookup.wake.fired(generation);
            Task::none()
        }
        // The last of these can arrive after it was turned off.
        _ if !app.lookup_runs() => Task::none(),
        Event::Counted(progress, waiting) => {
            app.lookup.progress = Some(progress);
            app.lookup.waiting = waiting;
            app.finish_lookup_strip()
        }
        Event::Found(ids) => {
            let is_open = app
                .panel_card()
                .and_then(|card| card.store_id.as_ref())
                .is_some_and(|id| ids.contains(id));
            if is_open {
                app.reread_details();
            }
            app.recheck_start_warning()
        }
        Event::Turned => {
            app.reread_details();
            app.recheck_start_warning()
        }
        Event::Off => {
            app.lookup.rest();
            Task::none()
        }
        Event::Stuck(reason) => {
            app.lookup.rest();
            app.lookup.stuck = Some(reason);
            Task::none()
        }
    }
}

impl Lookup {
    /// `details` is from the read at start.
    pub(crate) fn new(details: saved::Details) -> Self {
        Self {
            saved: details,
            ..Self::default()
        }
    }

    pub(crate) fn writing(&self) -> bool {
        self.writing || self.hiding
    }

    /// Nothing is being looked up.
    fn rest(&mut self) {
        self.progress = None;
        self.waiting.clear();
    }

    /// Ends the work at once, for an app that's leaving.
    pub(crate) fn cancel(&self) {
        self.desk.cancel();
    }

    #[cfg(test)]
    pub(crate) fn saved(&self) -> saved::Details {
        self.saved
    }
}

impl App {
    fn may_look_up(&self) -> bool {
        self.paths.portable_root().is_none() && self.library_problem.is_none()
    }

    /// The question shows: there's no answer yet, and something to ask about.
    pub(crate) fn lookup_asks(&self) -> bool {
        self.lookup.saved.lookup.is_none()
            && self.may_look_up()
            && self.cards.iter().any(|card| card.store_id.is_some())
    }

    /// The progress the strip shows, for the first lookup only.
    pub(crate) fn lookup_strip(&self) -> Option<Progress> {
        let lookup = &self.lookup;
        let shows =
            self.lookup_runs() && self.may_look_up() && !lookup.saved.strip_done && !lookup.hidden;
        lookup
            .progress
            .filter(|progress| shows && !progress.is_done())
    }

    /// A row of this plan's shows under the toolbar.
    #[cfg(test)]
    pub(crate) fn lookup_row_shown(&self) -> bool {
        self.lookup_asks() || self.lookup_strip().is_some()
    }

    /// `details::is_allowed` as last read, whether or not anything is looked
    /// up now. Before a start `Look` asks the disk, which decides.
    pub(crate) fn lookup_allowed(&self) -> bool {
        self.lookup.saved.lookup == Some(true) && self.may_look_up()
    }

    fn lookup_runs(&self) -> bool {
        self.lookup.saved.lookup == Some(true)
            && self.lookup.stuck.is_none()
            && self.paths.portable_root().is_none()
            && !self.left
            && !self.closing
            && !self.exiting
    }

    pub(crate) fn lookup_subscription(&self) -> Subscription<Message> {
        if !self.lookup_runs() {
            return Subscription::none();
        }
        let filling = Filling {
            paths: self.paths.clone(),
            desk: self.lookup.desk.clone(),
        };
        Subscription::run_with(filling, stream)
    }

    /// `[details]` as a read or write has it now.
    pub(crate) fn set_lookup(&mut self, details: saved::Details) {
        self.shown.show_lookup(details);
        self.lookup.saved = details;
        if details.lookup != Some(true) {
            self.lookup.rest();
        }
    }

    pub(crate) fn lookup_status(&self) -> Status {
        Status {
            progress: self.lookup.progress.filter(|progress| !progress.is_done()),
            waiting: self.lookup.waiting.clone(),
            stuck: self.lookup.stuck.clone(),
        }
    }

    /// The first lookup is over once every game was tried, or none is left.
    /// The question is only asked with games to look up, so there was one.
    fn finish_lookup_strip(&mut self) -> Task<Message> {
        let lookup = &self.lookup;
        let is_done = lookup.progress.is_some_and(Progress::is_done);
        if is_done && lookup.saved.lookup == Some(true) {
            self.hide_lookup_strip()
        } else {
            Task::none()
        }
    }

    /// Hides the strip for good, or until the app restarts if that can't be
    /// saved.
    fn hide_lookup_strip(&mut self) -> Task<Message> {
        if self.lookup.hidden || self.lookup.saved.strip_done {
            return Task::none();
        }
        self.lookup.hidden = true;
        self.lookup.hiding = true;
        let (paths, watch) = (self.paths.clone(), self.shown.clone());
        task::blocking_value(
            move || {
                let result = saved::set_details_strip_done(&paths, true);
                watch.refresh_library(&paths);
                result.is_ok()
            },
            |saved| Message::Lookup(Event::HideSaved(saved.unwrap_or(false))),
        )
    }

    /// A game was given another Steam number.
    pub(crate) fn look_up_again(&self) {
        self.lookup.desk.look_again();
    }

    /// The library was read again and has other games, ids, or numbers than
    /// before.
    pub(crate) fn lookup_cards_changed(&self, cards: &[Card]) {
        // A number only changes the rating of a game that has an id.
        let ids = |cards: &[Card]| -> Vec<(String, Option<StoreId>, Option<saved::AppId>)> {
            cards
                .iter()
                .map(|card| (card.name.clone(), card.store_id.clone(), card.app_id))
                .collect()
        };
        if self.lookup_runs() && ids(&self.cards) != ids(cards) {
            self.lookup.desk.look_again();
        }
    }

    /// Tells the work which game's panel is open, once it has stayed on that
    /// one, and the Settings page how far the work is. One place for every
    /// path that changes either.
    pub(crate) fn sync_lookup(&mut self) -> Task<Message> {
        let page = self
            .settings
            .as_ref()
            .and_then(|page| page.details_lookup());
        let mut reads = Task::none();
        if page != self.lookup.page {
            self.lookup.page = page;
            if let Some(lookup) = page.filter(|lookup| *lookup != self.lookup.saved.lookup) {
                // A yes given there counts the strip as done.
                let strip_done = self.lookup.saved.strip_done || lookup == Some(true);
                self.set_lookup(saved::Details { lookup, strip_done });
                reads = self.outdate_reads();
            }
        }
        let status = self.lookup_status();
        if let Some(page) = &mut self.settings
            && page.lookup != status
        {
            page.lookup = status;
        }
        let runs = self.lookup_runs();
        let front = self
            .panel_card()
            .filter(|card| {
                runs && card.store_id.is_some()
                    && !self.panel_hidden()
                    && self.main_window.is_some()
            })
            .map(|card| card.name.clone());
        let now = clock::now();
        if front.as_ref() != self.lookup.resting.as_ref().map(|(name, _)| name) {
            self.lookup.resting = front.map(|name| (name, now));
        }
        let resting = self.lookup.resting.as_ref();
        let has_rested = resting.is_some_and(|(_, since)| now >= *since + REST);
        let front = resting.filter(|_| has_rested).map(|(name, _)| name.clone());
        let due = resting
            .filter(|_| !has_rested)
            .map(|(_, since)| *since + REST);
        // The saved language, since one only tried out asks for nothing.
        let env = &self.language_env;
        let language = crate::boot_language(|name| env.lookup(name), &self.appearance);
        self.lookup.desk.want(Wants {
            front,
            language: Language::for_tag(language.tag),
        });
        let rested = self
            .lookup
            .wake
            .arm(due, |generation| Message::Lookup(Event::Rested(generation)));
        Task::batch([reads, rested])
    }

    /// The strip's buttons, as they are in the panel's order.
    pub(crate) fn lookup_buttons(&self) -> Vec<PanelButton> {
        let button = |spot, enabled, event| PanelButton {
            spot,
            enabled,
            message: Message::Lookup(event),
        };
        if self.lookup_asks() {
            let enabled = !self.lookup.writing;
            vec![
                button(Spot::LookUp, enabled, Event::Answer(true)),
                button(Spot::NoLookup, enabled, Event::Answer(false)),
            ]
        } else if self.lookup_strip().is_some() {
            vec![button(Spot::HideLookup, true, Event::Hide)]
        } else {
            Vec::new()
        }
    }

    /// The question, or the first lookup's progress, above the grid. Always
    /// there, so a strip after it keeps its place and focus.
    pub(crate) fn lookup_row(&self) -> Element<'_, Message> {
        let palette = self.palette;
        if self.lookup_asks() {
            let enabled = !self.lookup.writing;
            let yes = Message::Lookup(Event::Answer(true));
            let no = Message::Lookup(Event::Answer(false));
            let yes = focus_button::control(
                ui::accent_control(tr!("lookup-yes"), palette.primary, enabled, yes.clone()).into(),
                enabled,
                YES_ID,
                yes,
            );
            let no = focus_button::control(
                ui::secondary_button(tr!("lookup-no"), palette)
                    .on_press_maybe(enabled.then(|| no.clone()))
                    .into(),
                enabled,
                NO_ID,
                no,
            );
            let actions = row![
                self.at_spot(yes, Spot::LookUp),
                self.at_spot(no, Spot::NoLookup)
            ]
            .spacing(8)
            .wrap();
            return self.strip(palette.primary, question(), Some(actions.into()));
        }
        let Some(progress) = self.lookup_strip() else {
            return Space::new().into();
        };
        let hide = Message::Lookup(Event::Hide);
        let hide = focus_button::control(
            ui::secondary_button(tr!("lookup-hide"), palette)
                .on_press(hide.clone())
                .into(),
            true,
            HIDE_ID,
            hide,
        );
        let count = text(words(progress)).size(12).color(palette.muted);
        let strip = library_states::strip_box(
            palette.primary,
            bar::row(
                library_states::mark(palette.primary),
                progress::track(progress.tried, progress.total, palette)
                    .length(Length::Fill)
                    .into(),
                count.into(),
                self.at_spot(hide, Spot::HideLookup),
            ),
        );
        // There with or without the filter tab, so it doesn't move with it.
        column![Space::new().height(crate::filter_tab::STRIP_ROOM), strip].into()
    }
}

#[cfg(test)]
pub(crate) mod tests;
