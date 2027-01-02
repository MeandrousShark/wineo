//! The game panel's buttons from a controller: which ones there are, the
//! highlight that moves over them, and what a press on one does.
//!
//! The app keeps the highlight itself rather than asking iced what has
//! focus, so a button someone clicked or reached with Tab never changes what
//! the controller does. A highlighted button that goes away leaves nothing
//! highlighted, and a press then does nothing: it would otherwise mean Play
//! again just as a game quits.

use std::time::{Duration, Instant};

use iced::Task;
use iced::advanced::widget::operation::focusable;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::Id;
use wineo_core::library::PadAction;

use crate::app_pad::TextFocus;
use crate::checkup::{self, Scope};
use crate::keys::Direction;
use crate::library::Card;
use crate::pad::{self, Input};
use crate::{App, Message, panel, panel_details, sidebar, zoom};

/// Kept above and below a highlighted button, so scrolling to it leaves its
/// ring and the badge on its corner whole.
pub(crate) const REVEAL_ROOM: f32 = 12.0;

/// How long Stop or Cancel waits for its second press.
pub(crate) const SURE_FOR: Duration = Duration::from_secs(3);

/// How far one push scrolls the log.
const LOG_STEP: f32 = 60.0;

/// One of the panel's buttons. What stands in Play's place is a button of
/// its own, as is Force stop in Cancel's, so one never passes for another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The strip over the Library isn't the panel's, but it's above it, and
    /// these are the only buttons there that wait for an answer.
    LookUp,
    NoLookup,
    HideLookup,
    Star,
    EpicUpdate,
    Version,
    GogUpdate,
    Progress,
    /// The rest of a summary.
    About,
    /// What's known about its anti-cheat.
    AntiCheat,
    StorePage,
    ProtonDb,
    Wiki,
    Notes,
    Play,
    Install,
    EpicFinish,
    GogFinish,
    Stop,
    Log,
    Settings,
    Art,
    Actions,
    CheckCancel,
    CheckLog,
    Cancel,
    ForceCancel,
    CleanUp,
    SwitchRunner,
}

impl Spot {
    /// Its row and its place in that row, as the panel draws them. They're
    /// the same whatever else is there, so a row appearing above moves
    /// nothing.
    fn place(self) -> (u8, u8) {
        match self {
            Self::LookUp | Self::HideLookup => (0, 0),
            Self::NoLookup => (0, 1),
            Self::Star => (1, 0),
            Self::EpicUpdate => (2, 0),
            Self::Version => (3, 0),
            Self::GogUpdate => (4, 0),
            Self::Progress => (5, 0),
            Self::About => (6, 0),
            Self::AntiCheat => (7, 0),
            Self::StorePage => (8, 0),
            Self::ProtonDb => (8, 1),
            Self::Wiki => (8, 2),
            Self::Notes => (9, 0),
            Self::Play | Self::Install | Self::EpicFinish | Self::GogFinish => (10, 0),
            Self::Stop => (10, 1),
            Self::Log => (11, 0),
            Self::Settings => (11, 1),
            Self::Art => (11, 2),
            Self::Actions => (11, 3),
            Self::CheckCancel => (12, 0),
            Self::CheckLog => (12, 1),
            Self::Cancel | Self::ForceCancel => (13, 0),
            Self::CleanUp => (14, 0),
            Self::SwitchRunner => (15, 0),
        }
    }

    /// It stands in Play's place.
    pub(crate) fn is_main(self) -> bool {
        self.place() == Self::Play.place()
    }

    /// Its focus id on `name`'s panel.
    pub(crate) fn id(self, name: &str) -> Id {
        let checkup = |suffix| Id::from(Scope::Environment(name.to_owned()).id(suffix));
        Id::new(match self {
            Self::LookUp => crate::game_lookup::YES_ID,
            Self::NoLookup => crate::game_lookup::NO_ID,
            Self::HideLookup => crate::game_lookup::HIDE_ID,
            Self::Star => crate::library_actions::PANEL_FAVORITE_ID,
            Self::EpicUpdate | Self::GogUpdate => panel::PANEL_UPDATE_ID,
            Self::Version => panel::PANEL_VERSION_ID,
            Self::Progress => crate::panel_progress::BUTTON_ID,
            Self::About => panel_details::MORE_ID,
            Self::AntiCheat => panel_details::ANTICHEAT_ID,
            Self::StorePage => panel_details::STORE_PAGE_ID,
            Self::ProtonDb => panel_details::PROTONDB_ID,
            Self::Wiki => panel_details::WIKI_ID,
            Self::Notes => crate::notes_dialog::PANEL_BUTTON_ID,
            Self::Play | Self::EpicFinish | Self::GogFinish => panel::PANEL_PLAY_ID,
            Self::Install => panel::PANEL_INSTALL_ID,
            Self::Stop => panel::PANEL_STOP_ID,
            Self::Log => panel::PANEL_LOG_ID,
            Self::Settings => panel::PANEL_SETTINGS_ID,
            Self::Art => panel::PANEL_ART_ID,
            Self::Actions => panel::PANEL_ACTIONS_ID,
            Self::CheckCancel => return checkup("cancel"),
            Self::CheckLog => return checkup("log"),
            Self::Cancel => panel::PANEL_CANCEL_ID,
            Self::ForceCancel => panel::PANEL_FORCE_STOP_ID,
            Self::CleanUp => panel::PANEL_CLEANUP_ID,
            Self::SwitchRunner => panel::PANEL_SWITCH_ID,
        })
    }
}

/// A button as the panel has it now, with what a click on it sends.
#[derive(Debug, Clone)]
pub(crate) struct PanelButton {
    pub(crate) spot: Spot,
    pub(crate) enabled: bool,
    pub(crate) message: Message,
}

/// What the second press on Stop, Force stop, or Cancel would do. A first
/// press only counts toward the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asks {
    Stop,
    Cancel,
    Force,
}

impl Asks {
    /// Canceling once more forces it.
    pub(crate) fn cancel(cancelled: bool) -> Self {
        if cancelled { Self::Force } else { Self::Cancel }
    }
}

/// What's over the panel's buttons that a controller can use. The rest only
/// takes Back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cover {
    /// Whether to end a running after hook.
    Question,
    Progress,
    Actions,
    Log,
}

/// The controller is on the panel's buttons.
#[derive(Debug, Clone)]
pub(crate) struct OnPanel {
    /// The game whose panel it is.
    name: String,
    /// The highlighted button, which a press presses.
    at: Option<Spot>,
    /// Where the highlight was last, for the push after its button went.
    last: Option<Spot>,
    /// Whether a text field has focus is being asked, before anything is
    /// highlighted.
    entering: bool,
    /// Counts what's highlighted, so a late answer about one highlight never
    /// acts on the next.
    turn: u64,
    /// Where the highlighted button was in what the panel scrolls, by the
    /// last look.
    place: Option<(f32, f32)>,
    /// A page, a menu, or the log is over the buttons. The highlight waits
    /// under it and comes back with them.
    covered: bool,
    /// The pointer is what closes what's over the buttons, if it closes now.
    clicking: Option<Click>,
    /// The highlighted button was pressed and asks for a second press, until
    /// then.
    sure: Option<(Asks, Instant)>,
}

/// A click on what's over the panel's buttons, for as long as it can still
/// be what closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    /// The button is down. A click acts as it comes up, and the app hears of
    /// that after what it did.
    Down,
    /// What it clicked saves first and closes after.
    Saving,
}

/// What pressed a highlighted button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Presser {
    /// A controller, which Stop and Cancel ask twice.
    Pad,
    Key,
}

/// The one of `buttons` that a push lands on after `from` went: the nearest
/// row's, then the nearest in it.
fn nearest(buttons: &[Spot], from: Spot) -> Option<Spot> {
    let (row, column) = from.place();
    buttons.iter().copied().min_by_key(|spot| {
        let (at, along) = spot.place();
        (at.abs_diff(row), along.abs_diff(column))
    })
}

/// Where `direction` goes from `at`, stopping at the ends.
fn step(buttons: &[Spot], at: Spot, direction: Direction) -> Spot {
    let (row, column) = at.place();
    let rows = buttons.iter().map(|spot| spot.place().0);
    let next = match direction {
        Direction::Up => rows.filter(|other| *other < row).max(),
        Direction::Down => rows.filter(|other| *other > row).min(),
        Direction::Left | Direction::Right => {
            let along = buttons.iter().copied().filter(|spot| spot.place().0 == row);
            return match direction {
                Direction::Left => along
                    .filter(|spot| spot.place().1 < column)
                    .max_by_key(|spot| spot.place().1),
                _ => along
                    .filter(|spot| spot.place().1 > column)
                    .min_by_key(|spot| spot.place().1),
            }
            .unwrap_or(at);
        }
    };
    next.and_then(|next| {
        buttons
            .iter()
            .copied()
            .filter(|spot| spot.place().0 == next)
            .min_by_key(|spot| spot.place().1.abs_diff(column))
    })
    .unwrap_or(at)
}

fn unfocus() -> Task<Message> {
    iced::advanced::widget::operate(focusable::unfocus())
}

/// Shift comes down before Tab, so a modifier alone says nothing yet.
fn modifier(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            Named::Shift
                | Named::Control
                | Named::Alt
                | Named::AltGraph
                | Named::Super
                | Named::Meta
                | Named::CapsLock
        )
    )
}

fn presses(key: &Key) -> bool {
    matches!(
        key.as_ref(),
        Key::Named(Named::Enter | Named::Space) | Key::Character(" ")
    )
}

impl App {
    /// The buttons on `card`'s panel in the order it draws them, disabled
    /// ones too. The close button and the target picker aren't here: Back
    /// closes the panel, and a controller can't choose from the picker.
    pub(crate) fn panel_buttons(&self, card: &Card) -> Vec<PanelButton> {
        let mut buttons = self.lookup_buttons();
        let mut add = |spot, enabled, message| {
            buttons.push(PanelButton {
                spot,
                enabled,
                message,
            });
        };
        let name = || card.name.clone();
        add(
            Spot::Star,
            true,
            crate::library_actions::favorite_message(card),
        );
        if card.error.is_none() {
            // Every update asks this, and few games have one to wait for.
            let updates = || self.gog_update_enabled_with(&self.facts, card);
            if self.epic_row_offers(card) {
                add(Spot::EpicUpdate, updates(), Message::EpicUpdate(name()));
            }
            if crate::version_picker::has_version(card) {
                let open = crate::version_picker::Event::Open(name());
                add(Spot::Version, true, Message::Version(open));
            }
            if self.gog_row_offers(card) {
                add(Spot::GogUpdate, updates(), Message::GogUpdate(name()));
            }
            if self.progress_row_drawn(card) {
                let toggle = crate::panel_progress::Event::ToggleMenu;
                add(Spot::Progress, true, Message::Progress(toggle));
            }
            if self.summary_cut(card) {
                let more = panel_details::Event::More(name());
                add(Spot::About, true, Message::GameDetails(more));
            }
            if let Some(anticheat) = self.anticheat_shown(card) {
                let open = panel_details::Event::Open(anticheat.url.clone());
                add(Spot::AntiCheat, true, Message::GameDetails(open));
            }
            if let Some((_, url)) = self.store_page(card) {
                let open = panel_details::Event::Open(url.to_owned());
                add(Spot::StorePage, true, Message::GameDetails(open));
            }
            if let Some(url) = self.protondb_page(card) {
                let open = panel_details::Event::Open(url.to_owned());
                add(Spot::ProtonDb, true, Message::GameDetails(open));
            }
            let search = wineo_core::details::pcgamingwiki(&card.display_title);
            let open = panel_details::Event::Open(search);
            add(Spot::Wiki, true, Message::GameDetails(open));
            let open = crate::notes_dialog::Event::Open(name());
            add(Spot::Notes, true, Message::Notes(open));
        }
        if let Some(main) = self.main_button(card) {
            add(main.spot, main.enabled, main.message);
        }
        add(Spot::Stop, self.stop_button_enabled(card), Message::Stop);
        if self.log_source(card).is_some() {
            add(Spot::Log, true, Message::OpenLog);
        }
        add(Spot::Settings, true, Message::OpenSettings);
        add(Spot::Art, true, Message::OpenArt);
        add(Spot::Actions, true, Message::PanelContext(name()));
        let scope = Scope::Environment(name());
        if let Some(change) = self.checkup_change().filter(|change| change.scope == scope) {
            add(
                Spot::CheckCancel,
                !change.noncancellable,
                Message::Checkup(checkup::Event::Cancel),
            );
            if change.install.is_some() {
                let open = checkup::Event::OpenInstallLog(scope);
                add(Spot::CheckLog, true, Message::Checkup(open));
            }
        }
        if let Some(cancelled) = self.start_cancel(card) {
            let spot = if cancelled {
                Spot::ForceCancel
            } else {
                Spot::Cancel
            };
            add(spot, true, Message::CancelStart);
        }
        if self.clean_up_shown(card) {
            add(Spot::CleanUp, true, Message::CleanUp);
        }
        if self.switch_button_shown(card) {
            add(Spot::SwitchRunner, true, Message::SwitchRunner);
        }
        buttons
    }

    fn working_buttons(&self) -> Vec<Spot> {
        self.panel_card()
            .map(|card| self.panel_buttons(card))
            .unwrap_or_default()
            .into_iter()
            .filter(|button| button.enabled)
            .map(|button| button.spot)
            .collect()
    }

    /// The highlighted button, while nothing is over it.
    pub(crate) fn highlighted(&self) -> Option<Spot> {
        self.on_panel
            .as_ref()
            .filter(|state| !state.covered)
            .and_then(|state| state.at)
    }

    /// The controller is on the panel's buttons, with nothing over them.
    pub(crate) fn on_panel_buttons(&self) -> bool {
        self.on_panel.is_some() && !self.library_covered()
    }

    /// A direction held through the end would go on to move the library, so
    /// it takes a new push there.
    pub(crate) fn leave_panel_buttons(&mut self) {
        if self.on_panel.take().is_some() {
            self.pads.stop_repeat();
        }
    }

    /// Gives a button its keyboard focus back after what it opened, unless
    /// the controller's highlight returns there instead, since two buttons
    /// would then have a ring.
    pub(crate) fn refocus(&self, id: &'static str) -> Task<Message> {
        if self
            .on_panel
            .as_ref()
            .is_some_and(|state| state.clicking.is_none())
        {
            Task::none()
        } else {
            iced::widget::operation::focus(Id::new(id))
        }
    }

    /// The right stick or the Panel action, off the panel's buttons. Until
    /// it's known that no text field has focus nothing is highlighted, and
    /// a press meanwhile does nothing rather than play.
    pub(crate) fn enter_panel_buttons(&mut self) -> Task<Message> {
        if self.on_panel.is_some() || !self.pad_drives_library() || !self.panel_motion.interactive()
        {
            return Task::none();
        }
        let Some(card) = self.panel_card() else {
            return Task::none();
        };
        let name = card.name.clone();
        let turn = self.next_turn();
        self.on_panel = Some(OnPanel {
            name,
            at: None,
            last: None,
            entering: true,
            turn,
            place: None,
            covered: false,
            clicking: None,
            sure: None,
        });
        // Held, the stick would go on from the button it's about to land on.
        self.pads.stop_repeat();
        iced::advanced::widget::operate(TextFocus::default())
            .map(move |focused| Message::PadPanel(turn, focused))
    }

    fn next_turn(&mut self) -> u64 {
        self.panel_turns = self.panel_turns.wrapping_add(1);
        self.panel_turns
    }

    /// Whether a text field has focus, for the `enter_panel_buttons` of that
    /// turn.
    pub(crate) fn panel_entered(&mut self, turn: u64, text_focused: bool) -> Task<Message> {
        if !self
            .on_panel
            .as_ref()
            .is_some_and(|state| state.entering && state.turn == turn)
        {
            return Task::none();
        }
        // A page that opened meanwhile has the focus, and may have a field of
        // its own.
        let covered = self.library_covered();
        if text_focused && !covered {
            self.leave_panel_buttons();
            return Task::none();
        }
        if let Some(state) = &mut self.on_panel {
            state.entering = false;
        }
        if covered {
            return self.highlight(self.first_button());
        }
        unfocus().chain(self.highlight(self.first_button()))
    }

    fn first_button(&self) -> Option<Spot> {
        let buttons = self.working_buttons();
        let find = |wanted: fn(Spot) -> bool| buttons.iter().copied().find(|spot| wanted(*spot));
        find(|spot| spot == Spot::Stop)
            .or_else(|| find(Spot::is_main))
            .or_else(|| buttons.first().copied())
    }

    fn highlight(&mut self, spot: Option<Spot>) -> Task<Message> {
        let turn = self.next_turn();
        let Some(state) = &mut self.on_panel else {
            return Task::none();
        };
        state.at = spot;
        state.turn = turn;
        state.place = None;
        state.sure = None;
        if spot.is_some() {
            state.last = spot;
        }
        self.reveal_highlighted()
    }

    fn reveal_highlighted(&self) -> Task<Message> {
        self.highlighted_id().map_or_else(Task::none, |id| {
            iced::advanced::widget::operate(crate::library_menu::reveal_control(
                panel::PANEL_SCROLL_ID,
                id,
                REVEAL_ROOM,
            ))
            .discard()
        })
    }

    pub(crate) fn highlighted_id(&self) -> Option<Id> {
        let at = self.highlighted()?;
        Some(at.id(&self.on_panel.as_ref()?.name))
    }

    /// Asks where the highlighted button is, and hears back only when that's
    /// not where it was: a row above it came or went, or the window changed.
    fn watch_highlighted(&self) -> Task<Message> {
        let (Some(id), Some(state)) = (self.highlighted_id(), &self.on_panel) else {
            return Task::none();
        };
        let (turn, was) = (state.turn, state.place);
        iced::advanced::widget::operate(crate::library_menu::seek(id, move |found| {
            let place = found?.place();
            let same = was
                .is_some_and(|was| (was.0 - place.0).abs() < 0.5 && (was.1 - place.1).abs() < 0.5);
            (!same).then_some(place)
        }))
        .map(move |place| Message::PanelPlace(turn, place))
    }

    /// The answer to `watch_highlighted`.
    pub(crate) fn highlight_placed(&mut self, turn: u64, place: (f32, f32)) -> Task<Message> {
        let Some(state) = self.on_panel.as_mut().filter(|state| state.turn == turn) else {
            return Task::none();
        };
        state.place = Some(place);
        self.reveal_highlighted()
    }

    fn move_highlight(&mut self, direction: Direction) -> Task<Message> {
        let Some(state) = self.on_panel.as_ref().filter(|state| !state.entering) else {
            return Task::none();
        };
        let buttons = self.working_buttons();
        let next = match (state.at, state.last) {
            (Some(at), _) => Some(step(&buttons, at, direction)),
            (None, Some(last)) => nearest(&buttons, last),
            (None, None) => self.first_button(),
        };
        self.highlight(next)
    }

    /// The highlighted button as it is now rather than as it was drawn, if
    /// it still works.
    fn pressable(&self) -> Option<PanelButton> {
        let at = self.highlighted()?;
        self.panel_buttons(self.panel_card()?)
            .into_iter()
            .find(|button| button.spot == at && button.enabled)
    }

    /// What `spot` asks a second press for, or None when one does.
    fn asks(&self, spot: Spot) -> Option<Asks> {
        match spot {
            Spot::Stop => self.stop_asks(self.panel_card()?),
            Spot::Cancel => Some(Asks::Cancel),
            Spot::ForceCancel => Some(Asks::Force),
            Spot::CheckCancel => Some(Asks::cancel(self.checkup_change()?.token.is_canceled())),
            _ => None,
        }
    }

    /// `spot` says "Sure?" for now.
    pub(crate) fn asks_sure(&self, spot: Spot) -> bool {
        self.highlighted() == Some(spot) && self.sure_until().is_some()
    }

    pub(crate) fn sure_until(&self) -> Option<Instant> {
        self.on_panel.as_ref()?.sure.map(|(_, until)| until)
    }

    /// A press on the highlighted button, once it's known to be in view.
    fn press_seen(&self, by: Presser) -> Task<Message> {
        let (Some(id), Some(state)) = (self.highlighted_id(), &self.on_panel) else {
            return Task::none();
        };
        let turn = state.turn;
        let asks = state.at.and_then(|at| self.asks(at));
        iced::advanced::widget::operate(crate::library_menu::seek(id, |found| {
            Some(found.is_some_and(|found| found.in_view()))
        }))
        .map(move |in_view| Message::PanelPress(turn, by, asks, in_view))
    }

    /// The answer to `press_seen`, dropped if the button has come to mean
    /// something else since. The wheel can scroll the button away, and a
    /// press on what nobody sees only brings it back.
    pub(crate) fn panel_pressed(
        &mut self,
        turn: u64,
        by: Presser,
        asks: Option<Asks>,
        in_view: bool,
    ) -> Task<Message> {
        let same = self.on_panel.as_ref().is_some_and(|state| {
            state.turn == turn && state.at.and_then(|at| self.asks(at)) == asks
        });
        if !same {
            return Task::none();
        }
        if !in_view {
            // Another press already waiting was on what nobody saw too.
            let turn = self.next_turn();
            if let Some(state) = &mut self.on_panel {
                state.turn = turn;
            }
            return self.reveal_highlighted();
        }
        match by {
            Presser::Pad => self.confirm_highlighted(),
            Presser::Key => self.press_highlighted(),
        }
    }

    /// The controller's confirm on the highlighted button.
    fn confirm_highlighted(&mut self) -> Task<Message> {
        let Some(button) = self.pressable() else {
            return Task::none();
        };
        let now = self.pad_now();
        if let Some(asks) = self.asks(button.spot)
            && let Some(state) = &mut self.on_panel
            && !state
                .sure
                .is_some_and(|(asked, until)| asked == asks && now < until)
        {
            state.sure = Some((asks, now + SURE_FOR));
            return Task::none();
        }
        self.press(button)
    }

    /// Presses the highlighted button as a click would.
    fn press_highlighted(&mut self) -> Task<Message> {
        self.pressable()
            .map_or_else(Task::none, |button| self.press(button))
    }

    fn press(&mut self, button: PanelButton) -> Task<Message> {
        let once = self.asks(button.spot).is_some();
        let task = self.update(button.message);
        // Stop and Cancel turn into Force stop, which more of the same
        // presses mustn't reach.
        if once && let Some(state) = &mut self.on_panel {
            state.at = None;
            state.sure = None;
        }
        task
    }

    /// What's over the panel's buttons, if the controller can use it.
    fn cover(&self) -> Option<Cover> {
        let state = self.on_panel.as_ref()?;
        if self.section != sidebar::Section::Library {
            return None;
        }
        // `pad_on_start_warning` has every press while that one's open.
        if self.hook_stop_confirm.is_some() {
            let on_top = !self.close_prompt && !self.panel_view_open();
            return on_top.then_some(Cover::Question);
        }
        if self.dialog_open()
            || self.settings.is_some()
            || self.art_page.is_some()
            || self.feature_page_open()
        {
            None
        } else if self.progress_menu_shown() {
            Some(Cover::Progress)
        } else if self.library_menu_shown() {
            None
        } else if self.action_menu.is_some() {
            (self.action_menu.as_ref() == Some(&state.name)).then_some(Cover::Actions)
        } else if self.panel_log_visible() && !self.version_visible() {
            Some(Cover::Log)
        } else {
            None
        }
    }

    /// A controller press while something is over the panel's buttons. None
    /// leaves Back and the rest to do what they always do there.
    fn pad_over_panel(&mut self, input: Input) -> Option<Task<Message>> {
        let cover = self.cover()?;
        let direction = match input {
            Input::Move(direction, _) | Input::Right(direction, _) => direction,
            Input::Button(button, detected) => {
                let button = pad::bound(&self.input, button, detected);
                let confirm = self.input.bindings().action(button) == Some(PadAction::Confirm);
                return confirm.then(|| match cover {
                    Cover::Log => Task::none(),
                    _ => iced::advanced::widget::operate(crate::more_menu::focused_id())
                        .map(move |id| Message::PadChose(cover, id)),
                });
            }
        };
        let vertical = match direction {
            Direction::Up => Some(Named::ArrowUp),
            Direction::Down => Some(Named::ArrowDown),
            Direction::Left | Direction::Right => None,
        };
        Some(match (cover, vertical) {
            (Cover::Question, None) => {
                iced::widget::operation::focus(Id::new(if direction == Direction::Left {
                    panel::HOOK_CANCEL_ID
                } else {
                    panel::HOOK_CONFIRM_ID
                }))
            }
            (Cover::Progress, Some(key)) => {
                crate::panel_progress::key(self, &Key::Named(key), Modifiers::empty())
            }
            (Cover::Actions, Some(key)) => self.action_menu_key(&Key::Named(key)),
            (Cover::Log, Some(key)) => {
                let y = if key == Named::ArrowUp {
                    -LOG_STEP
                } else {
                    LOG_STEP
                };
                iced::advanced::widget::operate(crate::logview::scroll_by(panel::LOG_ID, y))
                    .map(Message::LogStepped)
            }
            _ => Task::none(),
        })
    }

    /// The controller's confirm on the row or button `id`, if what it's in
    /// is still there and it still works.
    pub(crate) fn pad_chose(&mut self, cover: Cover, id: Option<Id>) -> Task<Message> {
        let Some(id) = id.filter(|_| self.cover() == Some(cover)) else {
            return Task::none();
        };
        let message = match cover {
            Cover::Question if id == Id::new(panel::HOOK_CANCEL_ID) => {
                Some(Message::CancelHookStop)
            }
            Cover::Question if id == Id::new(panel::HOOK_CONFIRM_ID) => {
                Some(Message::ConfirmHookStop)
            }
            Cover::Progress => crate::panel_progress::choice_of(&id)
                .map(|choice| Message::Progress(crate::panel_progress::Event::Pick(choice))),
            Cover::Actions => self
                .action_menu_rows()
                .into_iter()
                .find(|row| id == Id::new(row.id))
                .map(|row| row.message),
            Cover::Question | Cover::Log => None,
        };
        message.map_or_else(Task::none, |message| self.update(message))
    }

    /// A controller press while on the panel's buttons, or None to go on as
    /// it would off them.
    pub(crate) fn pad_on_panel(&mut self, input: Input) -> Option<Task<Message>> {
        if !self.on_panel_buttons() {
            return self.pad_over_panel(input);
        }
        let action = match input {
            // Its game went and took the panel along.
            Input::Move(..) | Input::Right(..) if self.panel_card().is_none() => {
                self.leave_panel_buttons();
                return None;
            }
            Input::Move(direction, _) | Input::Right(direction, _) => {
                return Some(self.move_highlight(direction));
            }
            Input::Button(button, detected) => {
                self.input
                    .bindings()
                    .action(pad::bound(&self.input, button, detected))
            }
        };
        match action? {
            PadAction::Confirm => Some(self.press_seen(Presser::Pad)),
            PadAction::Back | PadAction::Panel => {
                self.leave_panel_buttons();
                Some(Task::none())
            }
            _ => None,
        }
    }

    /// Runs what a controller press stands for as the key it is, without
    /// `panel_key` taking it for one from the keyboard.
    pub(crate) fn update_from_pad(&mut self, message: Message) -> Task<Message> {
        let outer = std::mem::replace(&mut self.pad_acting, true);
        let task = self.update(message);
        self.pad_acting = outer;
        task
    }

    /// A key while on the panel's buttons. Enter and Space press the
    /// highlighted one, Tab goes on from it, and any other leaves them and
    /// does what it does. None lets the key through.
    ///
    /// What a widget made of a key comes before the key does. By then a page
    /// the key closed is gone, so a key a widget took ends nothing here. The
    /// shortcuts taken over the library end it by what they send.
    pub(crate) fn panel_key(
        &mut self,
        message: &Message,
        mouse_back: bool,
    ) -> Option<Task<Message>> {
        if self.pad_acting || !self.on_panel_buttons() {
            return None;
        }
        let (key, modifiers) = match message {
            // A held one pressed something already.
            Message::KeyRepeat(key, ..) => return presses(key).then(Task::none),
            Message::Key(key, modifiers, status)
                if !mouse_back && *status == iced::event::Status::Ignored =>
            {
                (key, *modifiers)
            }
            Message::Key(..) if !mouse_back => return None,
            Message::Key(..)
            | Message::Section(_)
            | Message::Undo
            | Message::Zoom(zoom::Event::Key(_)) => {
                self.leave_panel_buttons();
                return None;
            }
            _ => return None,
        };
        if modifier(key) {
            return None;
        }
        if presses(key) {
            // Its repeats would go on to whatever this opens.
            self.flow_held_key = Some(key.clone());
            return Some(self.press_seen(Presser::Key));
        }
        if *key == Key::Named(Named::Tab) && !crate::modifiers::primary(modifiers) {
            return self.tab_from_highlighted(modifiers);
        }
        self.leave_panel_buttons();
        None
    }

    /// Leaves the panel for the control after or before the highlighted
    /// one. With none, Tab does what it does in the library.
    fn tab_from_highlighted(&mut self, modifiers: Modifiers) -> Option<Task<Message>> {
        let id = self.highlighted_id();
        self.leave_panel_buttons();
        let id = id?;
        let walk = if modifiers.shift() {
            iced::widget::operation::focus_previous()
        } else {
            iced::widget::operation::focus_next()
        };
        let reveal = self.reveal_tabbed();
        Some(iced::widget::operation::focus(id).chain(walk).chain(reveal))
    }

    /// The pointer moved or pressed. Over a page or menu the buttons aren't
    /// in use, and the highlight waits for it to close.
    pub(crate) fn pointer_leaves_panel(&mut self) {
        if self.on_panel_buttons() {
            self.leave_panel_buttons();
        }
    }

    /// The pointer's button went down or came up.
    pub(crate) fn pointer_clicks(&mut self, down: bool) {
        let saving = self.cover_working();
        if let Some(state) = &mut self.on_panel {
            state.clicking = match state.clicking {
                _ if down => Some(Click::Down),
                Some(Click::Down) if saving => Some(Click::Saving),
                _ => None,
            };
        }
    }

    /// What's over the panel's buttons is busy with something it closes
    /// after.
    fn cover_working(&self) -> bool {
        self.notes_saving()
            || self.settings.as_ref().is_some_and(|page| page.saving)
            || self.flow.as_ref().is_some_and(crate::flow::Page::busy)
    }

    /// The player moved to the game `name`, which ends the highlight on
    /// another's panel. Only for what a press, a click, or the wheel does:
    /// a selection the app makes leaves nothing highlighted instead.
    pub(crate) fn player_chose(&mut self, name: Option<&str>) {
        if self
            .on_panel
            .as_ref()
            .is_some_and(|state| Some(state.name.as_str()) != name)
        {
            self.leave_panel_buttons();
        }
    }

    /// Keeps the highlight true to the panel after every update, and on no
    /// button once its own is gone or disabled.
    ///
    /// A press is the library's again only once the player leaves the panel,
    /// closes it, or chooses another game, which end the highlight where
    /// they happen, or once the controller doesn't count here. Anything else
    /// only waits or takes the button away, so what this doesn't know of
    /// can't turn a press into Play. That goes for a game that disappears:
    /// the panel may close or show the one selected in its place, and
    /// nobody chose that.
    pub(crate) fn sync_panel_buttons(&mut self) -> Task<Message> {
        let Some(state) = &self.on_panel else {
            return Task::none();
        };
        let covered = self.library_covered();
        let clicked_shut = state.clicking.is_some() && state.covered && !covered;
        if !self.pad_gate_open() || !self.input.controller || clicked_shut {
            self.leave_panel_buttons();
            return Task::none();
        }
        let shown = self.selected.clone().filter(|_| self.panel_open);
        let entering = state.entering;
        let moved = shown.as_ref() != Some(&state.name);
        if moved {
            if let Some(state) = &mut self.on_panel {
                state.at = None;
                state.last = None;
                state.sure = None;
                state.entering = false;
                if let Some(name) = shown {
                    state.name = name;
                }
            }
            self.pads.stop_repeat();
        }
        let Some(state) = &self.on_panel else {
            return Task::none();
        };
        let gone = !covered
            && state
                .at
                .is_some_and(|at| !self.working_buttons().contains(&at));
        let now = self.pad_now();
        let sure = state.sure.filter(|(asks, until)| {
            !gone && now < *until && state.at.and_then(|at| self.asks(at)) == Some(*asks)
        });
        let working = self.cover_working();
        let Some(state) = &mut self.on_panel else {
            return Task::none();
        };
        state.sure = sure;
        if !covered || (state.clicking == Some(Click::Saving) && !working) {
            state.clicking = None;
        }
        let was = std::mem::replace(&mut state.covered, covered);
        let uncovered = was && !covered;
        if gone {
            state.at = None;
        }
        let at = state.at;
        if gone || was != covered {
            // Only a new push goes on from here.
            self.pads.stop_repeat();
        }
        if uncovered {
            return unfocus().chain(self.highlight(at));
        }
        if moved && entering && !covered {
            return unfocus();
        }
        self.watch_highlighted()
    }
}

#[cfg(test)]
pub(crate) mod tests;
