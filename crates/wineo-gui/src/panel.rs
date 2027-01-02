use crate::ui::pick_list;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use iced::widget::{
    Space, button, column, container, image, row, scrollable, stack, text, text_editor,
};
use iced::{Center, Color, ContentFit, Element, Fill, Task, border};
use wineo_core::cancel::Token;
use wineo_core::error::Error;
use wineo_core::gog::update::galaxy::present::Wording;
use wineo_core::hooks::Phase;
use wineo_core::launch::LaunchEvent;
use wineo_core::library::{PadAction, PadButton};
use wineo_core::operation::Operation as CoreOperation;
use wineo_core::runtime::State;
use wineo_core::steam_install;
use wineo_core::winetricks::WinetricksEvent;

use crate::artwork;
use crate::focus_button;
use crate::gog_library::Badge;
use crate::grid::BadgePress;
use crate::language::{self, Saying, tr};
use crate::library::Card;
use crate::logview::{self, LogView};
use crate::panel_buttons::{Asks, PanelButton, Spot};
use crate::prefix_facts::{Facts, Live};
use crate::pressed::Handoff;
use crate::theme::Palette;
use crate::ui::{self, PickListStyle, ScrollStyle, secondary_button};
use crate::worker::LogSource;
use crate::{App, Message, Operation, OperationKind, worker};

const PANEL_WIDTH: f32 = 420.0;
const PANEL_ACTION_WIDTH: f32 = 82.0;
/// The header's space on either side, and between its title and the star,
/// which the star's controller badge may use.
pub(crate) const HEADER_MARGIN: f32 = 16.0;
pub(crate) const STAR_GAP: f32 = 12.0;
/// Between the close button and the panel's edges.
pub(crate) const CLOSE_MARGIN: f32 = 12.0;
pub(crate) const PANEL_SWITCH_ID: &str = "panel-switch-runner";
pub(crate) const LOG_ID: &str = "panel-log";
const LOG_LINES: usize = 2000;
pub(crate) const PANEL_PLAY_ID: &str = "panel-play";
pub(crate) const PANEL_INSTALL_ID: &str = "panel-install";
/// How strongly art for a game that isn't installed is dimmed, on its card
/// and in its panel.
pub(crate) const DIMMED_OPACITY: f32 = 0.45;
pub(crate) const PANEL_STOP_ID: &str = "panel-stop";
pub(crate) const PANEL_LOG_ID: &str = "panel-log";
pub(crate) const PANEL_SETTINGS_ID: &str = "panel-settings";
pub(crate) const PANEL_ART_ID: &str = "panel-art";
pub(crate) const PANEL_ACTIONS_ID: &str = "panel-actions";
pub(crate) const PANEL_VERSION_ID: &str = "panel-version";
pub(crate) const PANEL_UPDATE_ID: &str = "panel-update";
pub(crate) const PANEL_CANCEL_ID: &str = "panel-cancel";
pub(crate) const PANEL_FORCE_STOP_ID: &str = "panel-force-stop";
pub(crate) const HOOK_CANCEL_ID: &str = "hook-stop-cancel";
pub(crate) const HOOK_CONFIRM_ID: &str = "hook-stop-confirm";
pub(crate) const PANEL_CLEANUP_ID: &str = "panel-cleanup";
/// Everything under the header, while no log or checkup fills the panel.
pub(crate) const PANEL_SCROLL_ID: &str = "panel-scroll";
/// Stop turns into Force stop only after this long, so a double-click on
/// Stop can't kill a game that was about to close.
pub(crate) const FORCE_STOP_DELAY: Duration = Duration::from_secs(3);

/// Wakes the app when Stop may become Force stop. The panel compares the
/// deadline against the clock in `view`, which otherwise only reruns on the
/// next unrelated message.
pub(crate) async fn force_stop_due(at: Instant) -> Message {
    tokio::time::sleep_until(at.into()).await;
    Message::ForceStopDue
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PanelError {
    pub(crate) text: Saying,
    pub(crate) cleanup: bool,
    pub(crate) output: Option<String>,
}

impl PanelError {
    pub(crate) fn from_error(error: &anyhow::Error) -> Self {
        match error.downcast_ref::<Error>() {
            Some(Error::LostRun(_)) => Self {
                text: Saying::of(error),
                cleanup: true,
                output: None,
            },
            Some(Error::Busy {
                holder,
                holder_label,
                ..
            }) => Self {
                text: match *holder {
                    None => Saying::from(holder_label.clone())
                        .framed(|holder| tr!("panel-busy-holder", holder = holder)),
                    Some(holder) => Saying::said(move || match holder {
                        CoreOperation::Hook(Phase::Before) => tr!("panel-busy-before-hook"),
                        CoreOperation::Hook(Phase::After) => tr!("panel-busy-after-hook"),
                        CoreOperation::Create => tr!("panel-busy-with-create"),
                        CoreOperation::Remove => tr!("panel-busy-with-remove"),
                        CoreOperation::Winetricks => tr!("panel-busy-with-winetricks"),
                        CoreOperation::Configure => tr!("panel-busy-with-configure"),
                        CoreOperation::Launch => tr!("panel-busy-with-launch"),
                        CoreOperation::Install => tr!("panel-busy-with-install"),
                        CoreOperation::Cleanup => tr!("panel-busy-with-cleanup"),
                        CoreOperation::Snapshot => tr!("panel-busy-with-snapshot"),
                        CoreOperation::Copy => tr!("panel-busy-with-copy"),
                        CoreOperation::Trash => tr!("panel-busy-with-trash"),
                        CoreOperation::Migrate => tr!("panel-busy-with-migrate"),
                        CoreOperation::Update => tr!("panel-busy-with-update"),
                    }),
                },
                cleanup: false,
                output: None,
            },
            _ => Self {
                text: Saying::of(error),
                cleanup: false,
                output: None,
            },
        }
    }
}

#[derive(Default)]
pub(crate) struct LogBuffer {
    lines: VecDeque<String>,
    pending: String,
    view: LogView,
}

const PENDING_CAP: usize = 64 * 1024;

impl LogBuffer {
    /// Returns true when the log view should snap to the end.
    #[must_use]
    pub(crate) fn push(&mut self, chunk: &str) -> bool {
        let chunk = logview::normalize(chunk);
        self.pending.push_str(&chunk);
        let mut dropped = String::new();
        while let Some(end) = self.pending.find('\n') {
            let line = self.pending[..end].to_owned();
            self.pending.drain(..=end);
            self.lines.push_back(line);
            if self.lines.len() > LOG_LINES
                && let Some(old) = self.lines.pop_front()
            {
                dropped.push_str(&old);
                dropped.push('\n');
            }
        }
        if self.pending.len() > PENDING_CAP {
            // The cut lands inside the partial line, which the view cannot
            // mirror as a front trim.
            let mut start = self.pending.len() - PENDING_CAP;
            // Output is arbitrary UTF-8, and draining mid-character panics.
            while !self.pending.is_char_boundary(start) {
                start += 1;
            }
            self.pending.drain(..start);
            self.view.resync(&Self::render(&self.lines, &self.pending))
        } else {
            self.view.push(&chunk, &dropped, || {
                Self::render(&self.lines, &self.pending)
            })
        }
    }
    fn render(lines: &VecDeque<String>, pending: &str) -> String {
        let mut text = lines.iter().cloned().collect::<Vec<_>>().join("\n");
        // Test the deque, not the text: a log of only blank lines is still
        // "\n" separated, and the view is a plain concatenation of chunks.
        if !lines.is_empty() {
            text.push('\n');
        }
        text.push_str(pending);
        text
    }
    pub(crate) fn display(&self) -> String {
        Self::render(&self.lines, &self.pending)
    }
    pub(crate) fn view(&self) -> &LogView {
        &self.view
    }
    #[must_use]
    pub(crate) fn act(&mut self, action: text_editor::Action) -> bool {
        self.view
            .perform(action, || Self::render(&self.lines, &self.pending))
    }
    #[must_use]
    pub(crate) fn follow(&mut self) -> bool {
        self.view
            .follow(|| Self::render(&self.lines, &self.pending))
    }
    #[must_use]
    pub(crate) fn scrolled(&mut self, reached: logview::Reached) -> bool {
        self.view
            .scrolled(reached.offset, reached.height, reached.content, || {
                Self::render(&self.lines, &self.pending)
            })
    }
    pub(crate) fn has_text(&self) -> bool {
        !self.lines.is_empty() || !self.pending.is_empty()
    }
    pub(crate) fn copy(&mut self) -> String {
        self.view.mark_copied();
        self.display()
    }
}

/// The panel's status line for a launch's progress.
pub(crate) fn event_status(event: &LaunchEvent) -> Option<Saying> {
    match event {
        LaunchEvent::Winetricks(event) => winetricks_status(event),
        LaunchEvent::BuildingPrefix { .. } => Some(Saying::said(|| tr!("status-building-prefix"))),
        LaunchEvent::AskingEpic => Some(Saying::said(|| tr!("status-asking-epic"))),
        LaunchEvent::Starting | LaunchEvent::Started => {
            Some(Saying::said(|| tr!("status-starting")))
        }
        LaunchEvent::AfterHook(_) => Some(Saying::said(|| tr!("status-after-hook"))),
        _ => None,
    }
}

/// `verb` is winetricks' own name for what it installs, never translated.
pub(crate) fn winetricks_status(event: &WinetricksEvent) -> Option<Saying> {
    match event {
        WinetricksEvent::Progress(step) => {
            let step = step.clone();
            Some(Saying::said(move || match step.total {
                1 => tr!("status-installing-verb", verb = step.verb.as_str()),
                total => tr!(
                    "status-installing-step",
                    verb = step.verb.as_str(),
                    position = step.position,
                    total = total
                ),
            }))
        }
        WinetricksEvent::Installing(verbs) => {
            let verbs = verbs.clone();
            Some(Saying::said(move || {
                tr!("status-installing-verb", verb = language::list(&verbs))
            }))
        }
        _ => None,
    }
}

pub(crate) fn play_enabled(card: &Card, operation_busy: bool, target: Option<&str>) -> bool {
    card.error.is_none()
        && card.refused.is_none()
        && !card.busy
        && !card.active()
        && card.install_allows_play()
        && !card.gog_blocks_play()
        && !card.epic_unfinished()
        && !operation_busy
        && target.is_some()
}

/// Install hands off to Steam, so it only waits on another Steam request.
pub(crate) fn install_enabled(card: &Card, request_busy: bool) -> bool {
    card.error.is_none()
        && card.refused.is_none()
        && !card.busy
        && !card.active()
        && card.installable()
        && !request_busy
}

impl App {
    /// Whether Update or Finish update can start for `card` now.
    pub(crate) fn gog_update_enabled(&self, card: &Card) -> bool {
        self.gog_update_enabled_with(&Live(&self.paths), card)
    }

    pub(crate) fn gog_update_enabled_with(&self, facts: &dyn Facts, card: &Card) -> bool {
        card.error.is_none()
            && card.refused.is_none()
            && !card.busy
            && !card.active()
            && self.operation.is_none()
            && !self.management_busy()
            && self.remove_reason_with(facts, &card.name).is_none()
    }

    /// The badge a poster and a list row show for store work.
    pub(crate) fn store_badge(&self, card: &Card) -> Option<Badge> {
        if card.refused.is_some() {
            return None;
        }
        crate::gog_library::badge(card.gog.as_ref(), self.gog_updates.status(&card.name)).or_else(
            || crate::epic_library::badge(card.epic.as_ref(), self.epic_updates.status(&card.name)),
        )
    }

    /// What a press on `card`'s `badge` does. Update available does what the
    /// panel's button does, GOG's before Epic's.
    pub(crate) fn badge_press(&self, card: &Card, badge: Badge, hovered: bool) -> BadgePress {
        if badge != Badge::UpdateAvailable {
            return BadgePress::Card;
        }
        let update = if self.gog_update_action(&card.name) {
            Message::GogUpdate(card.name.clone())
        } else if self.epic_update_action(&card.name) {
            Message::EpicUpdate(card.name.clone())
        } else {
            return BadgePress::Nothing;
        };
        // Only the hovered card's badge can look any different, and asking for
        // every card on every frame would add up.
        if hovered && !self.gog_update_enabled_with(&self.facts, card) {
            BadgePress::Nothing
        } else {
            BadgePress::Update(Box::new(update))
        }
    }

    /// Whether the menu offers Update for an Epic game: the background check
    /// found one, with nothing to finish first.
    pub(crate) fn epic_update_action(&self, name: &str) -> bool {
        self.epic_updates
            .status(name)
            .is_some_and(crate::epic_library::updatable)
            && self.cards.iter().any(|card| {
                card.name == name && card.epic_here().is_some() && !card.epic_unfinished()
            })
    }

    /// Whether the menu offers Update: a GOG game, on either track, the
    /// background check found an update for, with nothing to finish first.
    pub(crate) fn gog_update_action(&self, name: &str) -> bool {
        self.gog_updates
            .status(name)
            .is_some_and(crate::gog_library::updatable)
            && self
                .cards
                .iter()
                .any(|card| card.name == name && card.gog_here().is_some() && !card.finish_update())
    }
}

pub(crate) fn stop_enabled(card: &Card, operation_busy: bool) -> bool {
    (!card.busy && card.active() || matches!(card.busy_holder, Some(CoreOperation::Hook(_))))
        && !operation_busy
}

fn busy_notice(card: &Card, operation_busy: bool) -> Option<(String, bool)> {
    if let Some(holder) = &card.busy_holder {
        Some((crate::words::busy_with(*holder), false))
    } else if card.unresolved {
        Some((tr!("panel-unresolved"), !operation_busy))
    } else if card.lost {
        Some((tr!("panel-lost-run"), !operation_busy))
    } else {
        None
    }
}

impl App {
    /// What stands in Play's place on `card`'s panel. A game that can't run
    /// here has only a label there, and one that can't be read has nothing.
    pub(crate) fn main_button(&self, card: &Card) -> Option<PanelButton> {
        if card.error.is_some() || card.refused.is_some() {
            return None;
        }
        let updates = || self.gog_update_enabled_with(&self.facts, card);
        let (spot, enabled, message) = if card.installable() {
            let enabled = install_enabled(card, self.steam_request.is_some());
            (Spot::Install, enabled, Message::Install)
        } else if card.epic_unfinished() {
            let finish = Message::EpicUpdate(card.name.clone());
            (Spot::EpicFinish, updates(), finish)
        } else if card.finish_update() {
            let finish = Message::GogUpdate(card.name.clone());
            (Spot::GogFinish, updates(), finish)
        } else {
            let enabled = play_enabled(
                card,
                self.drawn_operation_busy(card),
                self.drawn_target(card),
            );
            (Spot::Play, enabled, Message::Play)
        };
        Some(PanelButton {
            spot,
            enabled,
            message,
        })
    }

    pub(crate) fn stop_button_enabled(&self, card: &Card) -> bool {
        let operation_busy = self.drawn_operation_busy(card);
        let own_start = self.operation.as_ref().is_some_and(|operation| {
            operation.name == card.name && operation.kind == OperationKind::Start
        });
        let own_starting = card.state == State::Starting && own_start;
        let own_hook = (matches!(card.busy_holder, Some(CoreOperation::Hook(_)))
            || self.after_hook_active(card))
            && own_start;
        self.force_stop_ready(card, self.pad_now())
            || (self.after_hook_active(card) && !operation_busy)
            || self.own_stop_waiting_on_after(card)
            || own_hook
            || own_starting
            || stop_enabled(card, operation_busy)
    }

    /// Whether Epic's Update row has a button. The menu's Update goes to GOG
    /// when GOG has one, so Epic's row only offers it when GOG doesn't.
    pub(crate) fn epic_row_offers(&self, card: &Card) -> bool {
        card.refused.is_none()
            && self.epic_update_action(&card.name)
            && !self.gog_update_action(&card.name)
    }

    pub(crate) fn gog_row_offers(&self, card: &Card) -> bool {
        card.refused.is_none() && self.gog_update_action(&card.name)
    }

    /// Whether our own start of `card` can be canceled, and if so whether it
    /// has been already, which makes the next one a force stop.
    pub(crate) fn start_cancel(&self, card: &Card) -> Option<bool> {
        self.operation
            .as_ref()
            .filter(|operation| {
                operation.name == card.name
                    && operation.kind == OperationKind::Start
                    && card.state != State::Starting
                    && card.busy_holder != Some(CoreOperation::Hook(Phase::After))
                    && !operation.after_hook
            })
            .map(|operation| operation.cancelled)
    }

    /// Clean up under the panel's error, when no notice has one already.
    fn error_clean_up(&self, card: &Card, error: &PanelError) -> bool {
        error.cleanup
            && !card.needs_cleanup()
            && card.busy_holder.is_none()
            && !self.drawn_operation_busy(card)
    }

    pub(crate) fn clean_up_shown(&self, card: &Card) -> bool {
        busy_notice(card, self.drawn_operation_busy(card)).is_some_and(|(_, cleanup)| cleanup)
            || self
                .panel_error
                .as_ref()
                .is_some_and(|error| self.error_clean_up(card, error))
    }

    pub(crate) fn switch_button_shown(&self, card: &Card) -> bool {
        self.panel_error.is_some()
            && self.switch_shown().is_some()
            && !self.runner_switch_running()
            && !self.drawn_operation_busy(card)
    }

    pub(crate) fn chosen_target<'a>(&'a self, card: &'a Card) -> Option<&'a str> {
        self.target.as_deref().or(card.default_target.as_deref())
    }
    /// The target the panel draws: a closing panel keeps the one it had
    /// while it fades out, since closing clears `target`, unless another
    /// card was selected meanwhile.
    pub(crate) fn drawn_target<'a>(&'a self, card: &'a Card) -> Option<&'a str> {
        match self.panel_motion.exit_target() {
            Some((name, target)) if !self.panel_open && *name == card.name => Some(target),
            _ => self.chosen_target(card),
        }
    }
    /// Whether other work keeps `card` from starting, as the panel draws it:
    /// from the stored facts, which a launch reads again live.
    pub(crate) fn drawn_operation_busy(&self, card: &Card) -> bool {
        self.operation.is_some() || self.tool_blocks_launch_with(&self.facts, &card.name)
    }
    /// The panel's log shows: open, and in a panel that isn't hidden by a
    /// coverflow card.
    pub(crate) fn panel_log_visible(&self) -> bool {
        self.log_view
            && self.checkup_log_scope != Some(crate::checkup::Scope::Global)
            && !self.panel_hidden_by_card()
    }
    /// Closes the log, and the Version view, which takes the same place in
    /// the panel, so whatever leaves one leaves both.
    pub(crate) fn close_log(&mut self) {
        self.close_version();
        if let Some(token) = self.log_token.take() {
            token.cancel();
        }
        self.log_view = false;
        self.log_error = None;
        self.checkup_log_scope = None;
        self.log_generation = self.log_generation.wrapping_add(1);
    }
    pub(crate) fn close_panel(&mut self) {
        self.close_log();
        self.close_checkup();
        // Taken before closing, so closing again mid-exit keeps it.
        let exit_target = self
            .selected
            .as_ref()
            .and_then(|name| self.cards.iter().find(|card| &card.name == name))
            .and_then(|card| {
                self.drawn_target(card)
                    .map(|target| (card.name.clone(), target.to_owned()))
            });
        self.panel_open = false;
        self.panel_motion
            .close(std::time::Instant::now(), exit_target);
        self.target = None;
        self.panel_error = None;
        self.panel_note = None;
    }
    pub(crate) fn start_selected(&mut self) -> Task<Message> {
        let Some(name) = self.selected.clone() else {
            return Task::none();
        };
        match self.startable(&name) {
            Some(target) => self.start_or_ask(name, target, false),
            None => Task::none(),
        }
    }
    /// A start from the tray, through the same checks and operation slot as
    /// Play. One that can't start now shows the window on that card.
    pub(crate) fn start_named(&mut self, name: String) -> Task<Message> {
        if let Some(show) = self.show_start_warning() {
            return show;
        }
        if self.tray_card_gone(&name) {
            return self.show_window();
        }
        // The menu never offers a hidden or Linux-only card, so a click that
        // raced its update goes to the card rather than starting it.
        if self
            .cards
            .iter()
            .any(|card| card.name == name && (card.hidden || card.refused.is_some()))
        {
            return self.tray_blocked(name, Saying::said(crate::tray::play_blocked));
        }
        match self.startable(&name) {
            Some(target) => self.start_or_ask(name, target, true),
            None => self.tray_blocked(name, Saying::said(crate::tray::play_blocked)),
        }
    }
    /// The target a start of `name` would use, when Play would start it
    /// now: the panel's pick for the selected card, else the default.
    pub(crate) fn startable(&self, name: &str) -> Option<String> {
        let card = self.cards.iter().find(|card| card.name == name)?;
        let target = if self.selected.as_deref() == Some(name) {
            self.chosen_target(card)
        } else {
            card.default_target.as_deref()
        }?
        .to_owned();
        play_enabled(
            card,
            self.operation.is_some() || self.tool_blocks_launch(name),
            Some(&target),
        )
        .then_some(target)
    }
    /// Whether `name` could start `target` now, whatever the panel has
    /// picked by now.
    pub(crate) fn can_start(&self, name: &str, target: &str) -> bool {
        let busy = self.operation.is_some() || self.tool_blocks_launch(name);
        self.has_target(name, target)
            && self
                .cards
                .iter()
                .any(|card| card.name == name && play_enabled(card, busy, Some(target)))
    }
    pub(crate) fn begin_start(&mut self, name: String, target: String) -> Task<Message> {
        self.launch(name, target, None)
    }
    /// Starts what was confirmed, if it's still that once the launch reads it.
    pub(crate) fn begin_confirmed(&mut self, handoff: Handoff) -> Task<Message> {
        let (name, target) = (handoff.start.name.clone(), handoff.start.target.clone());
        self.launch(name, target, Some(handoff))
    }
    fn launch(
        &mut self,
        name: String,
        target: String,
        confirmed: Option<Handoff>,
    ) -> Task<Message> {
        #[cfg(test)]
        {
            self.start_warning.dispatched = Some((name.clone(), target.clone()));
        }
        // The game takes the pad from here; the gate opens on the next real
        // focus.
        self.close_pad_gate();
        let token = Token::new();
        let install_done = Token::new();
        self.operation = Some(Operation {
            name: name.clone(),
            kind: OperationKind::Start,
            token: Some(token.clone()),
            cancelled: false,
            status: Saying::said(|| tr!("status-starting")),
            install_done: Some(install_done.clone()),
            installing: false,
            after_hook: false,
        });
        self.clear_panel_messages(&name);
        // Asked here, before `sync_adapter` tells the reader to let go.
        let let_go = crate::pad::adapter::let_go(self.adapter.held());
        worker::start(
            self.paths.clone(),
            name,
            target,
            confirmed,
            token,
            install_done,
            let_go,
        )
    }
    pub(crate) fn install_selected(&mut self) -> Task<Message> {
        let Some(card) = self
            .selected
            .as_ref()
            .and_then(|name| self.cards.iter().find(|card| &card.name == name))
        else {
            return Task::none();
        };
        if !install_enabled(card, self.steam_request.is_some()) {
            return Task::none();
        }
        let name = card.name.clone();
        self.ask_steam(name, steam_install::Action::Install)
    }
    /// Uninstall from the menu. The card is selected first, so Steam's answer
    /// or a refusal shows in its panel.
    pub(crate) fn uninstall(&mut self, name: String) -> Task<Message> {
        self.action_menu = None;
        if self.steam_request.is_some() || !self.uninstall_action(&name) {
            return Task::none();
        }
        let select = if self.selected.as_deref() != Some(&name) || !self.panel_open {
            self.update(Message::OpenCard(name.clone()))
        } else {
            Task::none()
        };
        Task::batch([
            select,
            self.ask_steam(name, steam_install::Action::Uninstall),
        ])
    }
    fn ask_steam(&mut self, name: String, action: steam_install::Action) -> Task<Message> {
        // Steam comes forward, like a launch.
        self.close_pad_gate();
        self.steam_request = Some(name.clone());
        self.panel_error = None;
        self.panel_note = None;
        worker::steam_request(self.paths.clone(), name, action)
    }
    /// The hero and logo as drawn: grayscale for a game that isn't
    /// installed, matching its card.
    pub(crate) fn panel_images(
        &self,
        card: &Card,
        hero: Option<&crate::library::ArtFile>,
        logo: Option<&crate::library::ArtFile>,
    ) -> (Option<&image::Handle>, Option<&image::Handle>) {
        let dimmed = card.not_installed();
        (
            hero.and_then(|art| {
                self.images
                    .shown(&(art.clone(), artwork::Kind::Hero), dimmed)
            }),
            logo.and_then(|art| {
                self.images
                    .shown(&(art.clone(), artwork::Kind::Logo), dimmed)
            }),
        )
    }
    fn after_hook_active(&self, card: &Card) -> bool {
        card.busy_holder == Some(CoreOperation::Hook(Phase::After))
            || self.operation.as_ref().is_some_and(|operation| {
                operation.name == card.name
                    && operation.kind == OperationKind::Start
                    && operation.after_hook
            })
    }
    /// What Stop would do now, for a controller's second press. None while
    /// an after hook runs, since that has a question of its own.
    pub(crate) fn stop_asks(&self, card: &Card) -> Option<Asks> {
        if self.after_hook_active(card) {
            return None;
        }
        if self.force_stop_ready(card, self.pad_now()) {
            return Some(Asks::Force);
        }
        let own_start = self.operation.as_ref().filter(|operation| {
            operation.name == card.name && operation.kind == OperationKind::Start
        });
        Some(match own_start {
            Some(start) if matches!(card.busy_holder, Some(CoreOperation::Hook(_))) => {
                Asks::cancel(start.cancelled)
            }
            _ => Asks::Stop,
        })
    }
    /// Our own Stop waits on the after hook with no deadline, so it mustn't
    /// lock out the Stop that offers to kill that hook.
    fn own_stop_waiting_on_after(&self, card: &Card) -> bool {
        self.after_hook_active(card)
            && self.operation.as_ref().is_some_and(|operation| {
                operation.name == card.name && operation.kind == OperationKind::Stop
            })
    }
    /// Our own polite Stop has had `FORCE_STOP_DELAY` and the program still
    /// hasn't closed. An after hook keeps its own Kill confirmation instead.
    pub(crate) fn force_stop_ready(&self, card: &Card, now: Instant) -> bool {
        !self.after_hook_active(card)
            && self.operation.as_ref().is_some_and(|operation| {
                operation.name == card.name
                    && operation.kind == OperationKind::Stop
                    && !operation.cancelled
            })
            && self
                .force_stop_at
                .as_ref()
                .is_some_and(|(name, at)| *name == card.name && now >= *at)
    }
    pub(crate) fn stop_selected(&mut self) -> Task<Message> {
        let Some(card) = self
            .selected
            .as_ref()
            .and_then(|name| self.cards.iter().find(|card| &card.name == name))
        else {
            return Task::none();
        };
        if self.force_stop_ready(card, self.pad_now()) {
            let name = card.name.clone();
            if let Some(operation) = &mut self.operation {
                operation.cancelled = true;
                operation.status = Saying::said(|| tr!("status-force-stopping"));
            }
            self.force_stop_at = None;
            return worker::stop(self.paths.clone(), name, true);
        }
        let cleanup = card.busy_holder.is_none()
            && (card.needs_cleanup()
                || self.panel_error.as_ref().is_some_and(|error| error.cleanup));
        let own_start = self.operation.as_ref().is_some_and(|operation| {
            operation.name == card.name && operation.kind == OperationKind::Start
        });
        let own = own_start || self.own_stop_waiting_on_after(card);
        if !cleanup
            && !self.after_hook_active(card)
            && !stop_enabled(card, self.operation.is_some() && !own)
        {
            return Task::none();
        }
        if (self.operation.is_some() && !own) || self.tool_prefix_busy(&card.name) {
            return Task::none();
        }
        let name = card.name.clone();
        if self.after_hook_active(card) {
            self.hook_stop_identity = wineo_core::operation::Locks::new(&self.paths)
                .hook_group(&name)
                .ok()
                .flatten()
                .filter(|(phase, _)| *phase == Phase::After)
                .map(|(_, running)| running);
            self.hook_stop_confirm = Some(name);
            return iced::widget::operation::focus(iced::widget::Id::new(HOOK_CANCEL_ID));
        }
        if own_start && matches!(card.busy_holder, Some(CoreOperation::Hook(_))) {
            return self.update(Message::CancelStart);
        }
        // While Steam is Starting, its handoff has returned, so Stop can replace Start.
        // Other in-flight starts must finish first.
        if own_start && card.state != State::Starting {
            return Task::none();
        }
        if !own_start || card.state == State::Starting {
            return self.begin_stop(name);
        }
        worker::stop(self.paths.clone(), name, false)
    }
    /// A normal stop from the tray, through the same operation slot as Stop.
    /// Force stop and the hooks' prompts stay in the panel, so anything but
    /// a plain stop of a running card shows the window on it instead.
    pub(crate) fn stop_named(&mut self, name: String) -> Task<Message> {
        if self.tray_card_gone(&name) {
            return self.show_window();
        }
        let plain = self
            .cards
            .iter()
            .find(|card| card.name == name)
            .is_some_and(|card| {
                card.busy_holder.is_none()
                    && stop_enabled(card, self.operation.is_some())
                    && !self.tool_prefix_busy(&card.name)
            });
        if !plain {
            return self.tray_blocked(name, Saying::said(crate::tray::stop_blocked));
        }
        self.tray.stopping = Some(name.clone());
        self.begin_stop(name)
    }
    fn begin_stop(&mut self, name: String) -> Task<Message> {
        self.operation = Some(Operation {
            name: name.clone(),
            kind: OperationKind::Stop,
            token: None,
            cancelled: false,
            status: Saying::said(|| tr!("status-stopping")),
            install_done: None,
            installing: false,
            after_hook: false,
        });
        let at = self.pad_now() + FORCE_STOP_DELAY;
        self.force_stop_at = Some((name.clone(), at));
        self.clear_panel_messages(&name);
        Task::batch([
            worker::stop(self.paths.clone(), name, false),
            Task::perform(force_stop_due(at), |message| message),
        ])
    }
    /// A new start or stop of `name` replaces what its panel said, and any
    /// error a tray stop held for it.
    fn clear_panel_messages(&mut self, name: &str) {
        if self.selected.as_deref() == Some(name) {
            self.panel_error = None;
            self.panel_note = None;
        }
        if self
            .tray
            .held_error
            .as_ref()
            .is_some_and(|(held, _)| held == name)
        {
            self.tray.held_error = None;
        }
    }
    pub(crate) fn confirm_hook_stop(&mut self) -> Task<Message> {
        let Some(name) = self.hook_stop_confirm.take() else {
            return Task::none();
        };
        let expected = self.hook_stop_identity.take().or_else(|| {
            wineo_core::operation::Locks::new(&self.paths)
                .hook_group(&name)
                .ok()
                .flatten()
                .filter(|(phase, _)| *phase == Phase::After)
                .map(|(_, running)| running)
        });
        if self.selected.as_deref() != Some(&name) {
            return Task::none();
        }
        let Some(expected) = expected else {
            self.panel_note = Some(worker::after_hook_ended_note());
            return Task::none();
        };
        let own_start = self.operation.as_ref().is_some_and(|operation| {
            operation.name == name && operation.kind == OperationKind::Start
        });
        if !own_start {
            self.operation = Some(Operation {
                name: name.clone(),
                kind: OperationKind::Stop,
                token: None,
                cancelled: false,
                status: Saying::said(|| tr!("status-stopping")),
                install_done: None,
                installing: false,
                after_hook: false,
            });
            self.panel_error = None;
            self.panel_note = None;
        }
        worker::stop_after(self.paths.clone(), name, Some(expected))
    }

    pub(crate) fn hook_stop_key(
        &mut self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        use iced::keyboard::{Key, key::Named};
        match key {
            Key::Named(Named::Escape) => {
                self.hook_stop_confirm = None;
                self.hook_stop_identity = None;
                Task::none()
            }
            Key::Named(Named::Tab) => iced::advanced::widget::operate(focus_button::cycle(
                &[HOOK_CANCEL_ID, HOOK_CONFIRM_ID],
                modifiers.shift(),
            ))
            .discard(),
            _ => Task::none(),
        }
    }

    pub(crate) fn hook_stop_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let content = column![
            ui::section_heading(tr!("panel-hook-kill-title"), palette),
            text(self.hook_stop_confirm.as_deref().unwrap_or_default())
                .size(14)
                .color(palette.muted),
            row![
                Space::new().width(Fill),
                focus_button::control(
                    ui::secondary_button(tr!("panel-cancel"), palette)
                        .on_press(Message::CancelHookStop)
                        .into(),
                    true,
                    HOOK_CANCEL_ID,
                    Message::CancelHookStop,
                ),
                focus_button::control(
                    ui::accent_button(
                        tr!("panel-hook-kill"),
                        palette.danger,
                        true,
                        Message::ConfirmHookStop,
                    ),
                    true,
                    HOOK_CONFIRM_ID,
                    Message::ConfirmHookStop,
                ),
            ]
            .spacing(12),
        ]
        .spacing(16);
        container(content)
            .padding(24)
            .width((self.window_size.width - 40.0).clamp(280.0, 600.0))
            .style(move |_| ui::section_style(palette))
            .into()
    }

    pub(crate) fn open_log(&mut self) -> Task<Message> {
        let Some(card) = self
            .selected
            .as_ref()
            .and_then(|name| self.cards.iter().find(|card| &card.name == name))
        else {
            return Task::none();
        };
        let Some(source) = self.log_source(card) else {
            return Task::none();
        };
        self.open_log_for(card.name.clone(), source)
    }

    pub(crate) fn open_log_for(&mut self, name: String, source: LogSource) -> Task<Message> {
        self.close_log();
        self.log_view = true;
        self.log_install = matches!(source, LogSource::Install(_));
        self.log_buffer = LogBuffer::default();
        let token = Token::new();
        self.log_token = Some(token.clone());
        worker::log(self.paths.clone(), name, self.log_generation, token, source)
    }
    pub(crate) fn log_content(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let mut body = column![].spacing(8).push(
            row![
                secondary_button(tr!("panel-log-back"), palette).on_press(Message::CloseLog),
                logview::controls(
                    self.log_buffer.view(),
                    self.log_buffer.has_text(),
                    Message::CopyLog,
                    Message::LogFollow,
                    palette,
                ),
                text(if self.log_install {
                    tr!("panel-log-install")
                } else {
                    tr!("panel-log-output")
                })
                .size(14)
                .color(palette.muted)
            ]
            .spacing(8)
            .align_y(Center),
        );
        if let Some(error) = &self.log_error {
            body = body.push(text(error).color(palette.danger));
        }
        body.push(logview::editor(
            self.log_buffer.view(),
            palette,
            Fill,
            LOG_ID,
            Message::LogAction,
            Message::LogScrolled,
        ))
        .into()
    }
    /// The log the panel can show for a card right now. An install in progress
    /// wins over the state, because the environment is still Inactive then.
    pub(crate) fn log_source(&self, card: &Card) -> Option<LogSource> {
        if let Some(source) = self.checkup_log_source(&card.name) {
            return Some(source);
        }
        let installing = self.operation.as_ref().filter(|operation| {
            operation.name == card.name
                && operation.kind == OperationKind::Start
                && operation.installing
        });
        if let Some(done) = installing.and_then(|operation| operation.install_done.clone()) {
            Some(LogSource::Install(done))
        } else if card.state != State::Inactive {
            Some(LogSource::Output)
        } else {
            None
        }
    }
    pub(crate) fn load_panel_art(&mut self) -> Task<Message> {
        let keys = self.panel_art_keys();
        for (key, _) in &keys {
            self.images.touch(key);
        }
        self.load_images(keys)
    }
    /// The panel's hero and logo, and whether they are drawn dimmed. A
    /// closing panel still draws until its exit animation ends, so its art
    /// counts until then, chosen the way `panel` chooses it.
    pub(crate) fn panel_art_keys(&self) -> Vec<(crate::ArtKey, bool)> {
        if !self.panel_open && !self.panel_reserved() {
            return Vec::new();
        }
        let Some(card) = self
            .selected
            .as_ref()
            .and_then(|name| self.cards.iter().find(|card| &card.name == name))
        else {
            return Vec::new();
        };
        let dimmed = card.not_installed();
        self.drawn_target(card)
            .and_then(|target| card.panel_art.get(target))
            .map(|art| {
                [
                    (art.hero.as_ref(), artwork::Kind::Hero),
                    (art.logo.as_ref(), artwork::Kind::Logo),
                ]
            })
            .into_iter()
            .flatten()
            .filter_map(|(art, kind)| art.map(|art| ((art.clone(), kind), dimmed)))
            .collect()
    }
    /// The panel's button for `spot`, with the ring and the confirm badge
    /// while a controller has it highlighted. Otherwise Play and the star
    /// have the badge of the button that presses them from the library, once
    /// the panel has stopped sliding.
    pub(crate) fn at_spot<'a>(
        &self,
        button: Element<'a, Message>,
        spot: Spot,
    ) -> Element<'a, Message> {
        let action = match spot {
            Spot::Star => PadAction::Favorite,
            _ => PadAction::Confirm,
        };
        let highlighted = self.highlighted() == Some(spot);
        let hint = if highlighted {
            self.pad_button(PadAction::Confirm)
        } else if spot == Spot::Star || spot.is_main() {
            self.still_hint(action)
        } else {
            None
        };
        crate::pad::badge::badge(button, action, hint, highlighted, self.palette)
    }

    fn still_hint(&self, action: PadAction) -> Option<(crate::pad::Style, PadButton)> {
        self.panel_motion
            .interactive()
            .then(|| self.panel_hint(action))
            .flatten()
    }

    pub(crate) fn panel<'a>(&'a self, card: &'a Card) -> Element<'a, Message> {
        let palette = self.palette;
        let hero_height = 220;
        let target = self.drawn_target(card);
        let art = target.and_then(|target| card.panel_art.get(target));
        let hero = art.and_then(|art| art.hero.as_ref());
        let logo = art.and_then(|art| art.logo.as_ref());
        let (hero_image, logo_image) = self.panel_images(card, hero, logo);
        let art_opacity = if card.not_installed() {
            DIMMED_OPACITY
        } else {
            1.0
        };
        let hero: Element<'_, Message> = match hero_image {
            Some(handle) => image(handle.clone())
                .width(Fill)
                .height(hero_height)
                .content_fit(ContentFit::Cover)
                .opacity(art_opacity)
                .into(),
            None => container(Space::new())
                .width(Fill)
                .height(hero_height)
                .style(move |_| container::Style::default().background(palette.surface))
                .into(),
        };
        let banner = container(hero).width(Fill).height(hero_height).clip(true);
        let close = button(text("x").size(16).color(Color::WHITE).center())
            .width(28)
            .height(28)
            .padding(0)
            .on_press(Message::ClosePanel)
            .style(|_, status| button::Style {
                background: Some(
                    Color::BLACK
                        .scale_alpha(if matches!(status, button::Status::Hovered) {
                            0.75
                        } else {
                            0.55
                        })
                        .into(),
                ),
                border: border::rounded(14),
                ..button::Style::default()
            });
        let mut banner_layers = stack![banner];
        if let Some(handle) = logo_image {
            let logo_layer = image(handle.clone())
                .height(72)
                .content_fit(ContentFit::Contain)
                .opacity(art_opacity)
                .expand(true);
            let logo_overlay = container(logo_layer)
                .width(Fill)
                .height(112)
                .padding(iced::Padding {
                    top: 24.0,
                    right: 16.0,
                    bottom: 8.0,
                    left: 16.0,
                })
                .align_left(Fill)
                .align_bottom(Fill)
                .style(move |_| {
                    if hero_image.is_some() {
                        let gradient =
                            iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                                .add_stop(0.0, Color::BLACK.scale_alpha(0.0))
                                .add_stop(1.0, Color::BLACK.scale_alpha(0.78));
                        container::Style::default().background(gradient)
                    } else {
                        container::Style::default()
                    }
                });
            banner_layers = banner_layers.push(
                container(logo_overlay)
                    .width(Fill)
                    .height(hero_height)
                    .align_bottom(Fill),
            );
        }
        banner_layers = banner_layers.push(
            container(crate::pad::badge::badge(
                close.into(),
                PadAction::Back,
                self.still_hint(PadAction::Back),
                false,
                palette,
            ))
            .width(Fill)
            .height(hero_height)
            .align_right(Fill)
            .align_top(Fill)
            .padding(CLOSE_MARGIN),
        );
        let mut body = column![banner_layers].spacing(0).width(Fill);
        let mut heading = column![ui::page_title(&card.display_title, palette)].spacing(4);
        if card.display_title != card.name {
            heading = heading.push(text(&card.name).size(13).color(palette.muted));
        }
        let heading = crate::ends::ends(
            heading.width(Fill),
            self.at_spot(self.favorite_star(card), Spot::Star),
            STAR_GAP,
            crate::ends::MIN_LEFT,
        );
        body = body.push(
            container(heading)
                .width(Fill)
                .padding([12.0, HEADER_MARGIN]),
        );
        let operation_busy = self.drawn_operation_busy(card);
        let mut actions = row![].spacing(8).align_y(Center);
        let mut target_picker: Option<Element<'_, Message>> = None;
        if card.error.is_none() {
            let play = match self.main_button(card) {
                None => crate::linux_only::panel_label(palette),
                Some(PanelButton {
                    spot,
                    enabled,
                    message,
                }) => {
                    let (label, id) = match spot {
                        Spot::Install => (tr!("panel-install"), PANEL_INSTALL_ID),
                        Spot::EpicFinish => (
                            card.epic
                                .as_ref()
                                .map(crate::epic_library::EpicCard::finish_label)
                                .unwrap_or_default(),
                            PANEL_PLAY_ID,
                        ),
                        Spot::GogFinish => (
                            card.gog
                                .as_ref()
                                .map(crate::gog_library::GogCard::finish_label)
                                .unwrap_or_default(),
                            PANEL_PLAY_ID,
                        ),
                        _ => (card.launch_button_label(), PANEL_PLAY_ID),
                    };
                    self.at_spot(
                        panel_action_button(label, palette.primary, enabled, message, id),
                        spot,
                    )
                }
            };
            actions = actions.push(play);
            if card.targets.len() > 1 {
                target_picker = Some(
                    row![
                        text(tr!("panel-launch-target")).size(14),
                        pick_list(
                            card.targets.clone(),
                            self.drawn_target(card).map(str::to_owned),
                            Message::TargetPicked,
                        )
                        .wineo_style(palette)
                        .width(Fill),
                    ]
                    .spacing(12)
                    .align_y(Center)
                    .into(),
                );
            }
        }
        let label = if self.force_stop_ready(card, self.pad_now()) {
            tr!("panel-force-stop")
        } else {
            tr!("panel-stop")
        };
        let width = panel_action_width(&label);
        let stop = action_button_of(
            if self.asks_sure(Spot::Stop) {
                tr!("panel-sure")
            } else {
                label
            },
            width,
            palette.danger,
            self.stop_button_enabled(card),
            Message::Stop,
            PANEL_STOP_ID,
        );
        actions = actions.push(self.at_spot(stop, Spot::Stop));
        let has_log = self.log_source(card).is_some();
        let mut inner = column![].spacing(8).width(Fill);
        let version_visible = self.version_visible();
        if self.panel_log_visible() {
            inner = inner.push(self.log_content());
        } else if version_visible {
            inner = inner.push(self.version_content());
        } else if self.checkup_visible() {
            inner = inner
                .push(self.checkup_view(crate::checkup::Scope::Environment(card.name.clone())));
        } else if let Some(error) = &card.error {
            inner = inner.push(error_box(error, palette));
        } else {
            inner = inner.push(detail_row(
                &tr!("panel-state"),
                &card.state_label(),
                palette,
            ));
            if let Some(steam) = &card.steam {
                inner = inner.push(detail_row(
                    &tr!("panel-launcher"),
                    &crate::words::store(wineo_core::source::Store::Steam),
                    palette,
                ));
                if let Some(proton) = &steam.proton {
                    inner = inner.push(detail_row(&tr!("panel-proton"), proton, palette));
                }
                if let Some(size) = steam.size {
                    inner = inner.push(detail_row(
                        &tr!("panel-install-size"),
                        &crate::size::format_bytes(size),
                        palette,
                    ));
                }
                if card.state == State::Starting {
                    inner = inner.push(
                        text(tr!("status-waiting-steam"))
                            .size(14)
                            .color(palette.muted),
                    );
                }
                if let Some(warning) = card.install_warning() {
                    inner = inner.push(text(warning).size(14).color(palette.warning));
                }
            }
            if let Some(note) = card.gog_here().and_then(|gog| gog.blocked_note()) {
                inner = inner.push(text(note).size(14).color(palette.warning));
            }
            if let Some(gog) = card.gog.as_ref().filter(|_| card.finish_update()) {
                inner = inner.push(
                    text(crate::gog_library::interrupted_note(gog.install))
                        .size(14)
                        .color(palette.warning),
                );
            }
            if let Some(epic) = card.epic.as_ref().filter(|_| card.epic_unfinished()) {
                inner = inner.push(
                    text(epic.interrupted_note())
                        .size(14)
                        .color(palette.warning),
                );
            }
            if card.refused.is_none()
                && !card.epic_unfinished()
                && let Some(status) = self.epic_updates.status(&card.name)
            {
                inner = inner.push(update_row(
                    &crate::epic_library::status_label(status),
                    self.epic_row_offers(card)
                        .then(|| Message::EpicUpdate(card.name.clone())),
                    self.gog_update_enabled_with(&self.facts, card),
                    palette,
                    |button| self.at_spot(button, Spot::EpicUpdate),
                ));
                if let Some(reason) = &status.reason {
                    inner = inner.push(
                        text(language::message(reason).whole())
                            .size(13)
                            .color(palette.muted),
                    );
                }
            }
            if crate::version_picker::has_version(card) {
                let change = panel_secondary_button(
                    tr!("panel-version-change"),
                    palette,
                    PANEL_VERSION_ID,
                    Message::Version(crate::version_picker::Event::Open(card.name.clone())),
                );
                inner = inner.push(version_row(
                    self.version_value(card),
                    self.at_spot(change, Spot::Version),
                    palette,
                ));
            }
            if card.refused.is_none()
                && !card.finish_update()
                && let Some(status) = self.gog_updates.status(&card.name)
            {
                inner = inner.push(update_row(
                    &crate::gog_library::status_label(status),
                    self.gog_row_offers(card)
                        .then(|| Message::GogUpdate(card.name.clone())),
                    self.gog_update_enabled_with(&self.facts, card),
                    palette,
                    |button| self.at_spot(button, Spot::GogUpdate),
                ));
                if let Some(reason) = &status.reason {
                    inner = inner.push(
                        text(language::message(&reason.note_for(Wording::App)).whole())
                            .size(13)
                            .color(palette.muted),
                    );
                } else if let Some(note) = status.pin_note_for(Wording::App) {
                    // Nothing newer, but the pin stays visible.
                    inner = inner.push(
                        text(language::message(&note).whole())
                            .size(13)
                            .color(palette.muted),
                    );
                }
            }
            inner = inner.push(detail_row(
                &tr!("panel-playtime"),
                &card.playtime(),
                palette,
            ));
            inner = inner.push(detail_row(
                &tr!("panel-sessions"),
                &card.sessions_label(),
                palette,
            ));
            inner = inner.push(detail_row(
                &tr!("panel-last-played"),
                &card.last_played_label(),
                palette,
            ));
            if self.progress_row_drawn(card) {
                inner = inner.push(self.progress_row(card));
            }
            if !card.tags.is_empty() {
                inner = inner.push(detail_row(
                    &tr!("panel-tags"),
                    &language::list(&card.tags),
                    palette,
                ));
            }
            inner = inner.push(self.details_block(card));
            inner = inner.push(self.notes_block(card));
        }
        if !self.panel_log_visible() && !version_visible && !self.checkup_visible() {
            if let Some(target_picker) = target_picker {
                inner = inner.push(target_picker);
            }
            inner = inner.push(ui::separator(palette));
            inner = inner.push(actions);
            let mut extra = row![].spacing(8);
            if has_log {
                let log =
                    panel_log_button(tr!("panel-log"), palette, PANEL_LOG_ID, Message::OpenLog);
                extra = extra.push(self.at_spot(log, Spot::Log));
            }
            for (label, spot, id, message) in [
                (
                    tr!("panel-settings"),
                    Spot::Settings,
                    PANEL_SETTINGS_ID,
                    Message::OpenSettings,
                ),
                (tr!("panel-art"), Spot::Art, PANEL_ART_ID, Message::OpenArt),
                (
                    tr!("panel-actions"),
                    Spot::Actions,
                    PANEL_ACTIONS_ID,
                    Message::PanelContext(card.name.clone()),
                ),
            ] {
                let button = panel_secondary_button(label, palette, id, message);
                extra = extra.push(self.at_spot(button, spot));
            }
            inner = inner.push(extra);
        } else if version_visible && card.finish_update() {
            // The view can't change anything until the operation finishes,
            // so Finish update stays in reach.
            inner = inner.push(ui::separator(palette));
            inner = inner.push(actions);
        }
        inner =
            inner.push(self.checkup_status(&crate::checkup::Scope::Environment(card.name.clone())));
        if let Some(operation) = self.operation.as_ref().filter(|op| op.name == card.name) {
            inner = inner.push(
                row![
                    crate::spinner::spinner(palette, 16.0),
                    text(&operation.status).size(14).color(palette.muted)
                ]
                .spacing(8)
                .align_y(Center),
            );
            if let Some(cancelled) = self.start_cancel(card) {
                let (label, id, spot) = if cancelled {
                    (
                        tr!("panel-force-stop"),
                        PANEL_FORCE_STOP_ID,
                        Spot::ForceCancel,
                    )
                } else {
                    (tr!("panel-cancel"), PANEL_CANCEL_ID, Spot::Cancel)
                };
                let cancel = if self.asks_sure(spot) {
                    sure_button(&label, id, Message::CancelStart, palette)
                } else {
                    panel_secondary_button(label, palette, id, Message::CancelStart)
                };
                inner = inner.push(self.at_spot(cancel, spot));
            }
        }
        if self.steam_request.as_deref() == Some(&card.name) {
            inner = inner.push(
                row![
                    crate::spinner::spinner(palette, 16.0),
                    text(tr!("status-asking-steam"))
                        .size(14)
                        .color(palette.muted)
                ]
                .spacing(8)
                .align_y(Center),
            );
        }
        if let Some(note) = &self.panel_note {
            inner = inner.push(text(note).size(12).color(palette.muted));
        }
        if let Some((notice, cleanup)) = busy_notice(card, operation_busy) {
            inner = inner.push(text(notice).size(12).color(palette.muted));
            if cleanup {
                inner = inner.push(self.at_spot(clean_up_button(palette), Spot::CleanUp));
            }
        }
        if let Some(error) = &self.panel_error {
            let mut box_content =
                column![text(&error.text).size(14).color(palette.danger)].spacing(8);
            if let Some(output) = &error.output {
                box_content = box_content.push(
                    text(output)
                        .size(12)
                        .font(iced::Font::MONOSPACE)
                        .color(palette.foreground),
                );
            }
            if self.error_clean_up(card, error) {
                box_content =
                    box_content.push(self.at_spot(clean_up_button(palette), Spot::CleanUp));
            }
            if let Some(offer) = self.switch_shown()
                && self.switch_button_shown(card)
            {
                let switch = panel_secondary_button(
                    tr!("panel-switch-runner", runner = offer.to.as_str()),
                    palette,
                    PANEL_SWITCH_ID,
                    Message::SwitchRunner,
                );
                box_content = box_content.push(self.at_spot(switch, Spot::SwitchRunner));
            }
            inner = inner.push(
                container(box_content)
                    .width(Fill)
                    .padding(8)
                    .style(move |_| {
                        container::Style::default()
                            .background(palette.danger.scale_alpha(0.15))
                            .border(border::rounded(6))
                    }),
            );
        }
        if self.panel_log_visible() || self.checkup_visible() {
            body = body.push(ui::section(inner, palette).height(Fill));
        } else {
            body = body.push(
                scrollable(ui::section(inner, palette))
                    .id(iced::widget::Id::new(PANEL_SCROLL_ID))
                    .wineo_style(palette)
                    .height(Fill),
            );
        }
        container(body)
            .width(PANEL_WIDTH)
            .height(Fill)
            .style(move |_| panel_style(palette))
            .into()
    }
}

/// The Update row. When the Actions menu offers Update, its value is a button
/// that sends the menu item's message, disabled exactly when that item is.
/// `drawn` puts the controller's highlight on that button.
fn update_row(
    value: &str,
    offered: Option<Message>,
    enabled: bool,
    palette: Palette,
    drawn: impl FnOnce(Element<'static, Message>) -> Element<'static, Message>,
) -> Element<'static, Message> {
    let Some(message) = offered else {
        return detail_row(&tr!("panel-update"), value, palette);
    };
    let content = ui::secondary_button(value.to_owned(), palette)
        .on_press_maybe(enabled.then(|| message.clone()))
        .into();
    // The label keeps its own width, so `ends` stacks the button only when
    // the two can't share a line.
    crate::ends::ends(
        text(tr!("panel-update")).color(palette.muted),
        drawn(focus_button::control(
            content,
            enabled,
            PANEL_UPDATE_ID,
            message,
        )),
        8.0,
        160.0,
    )
}

fn clean_up_button(palette: Palette) -> Element<'static, Message> {
    panel_secondary_button(
        tr!("panel-clean-up"),
        palette,
        PANEL_CLEANUP_ID,
        Message::CleanUp,
    )
}

/// The docked panel's frame, which the notes view shares while it stands in
/// for the panel.
pub(crate) fn panel_style(palette: Palette) -> container::Style {
    container::Style::default()
        .background(palette.background)
        .border(border::rounded(0).width(1).color(palette.border))
        .shadow(iced::Shadow {
            color: Color::BLACK.scale_alpha(0.16),
            offset: iced::Vector::new(-6.0, 0.0),
            blur_radius: 16.0,
        })
}

fn panel_action_button(
    label: impl Into<String>,
    color: Color,
    enabled: bool,
    message: Message,
    id: &'static str,
) -> Element<'static, Message> {
    let label = label.into();
    let width = panel_action_width(&label);
    action_button_of(label, width, color, enabled, message, id)
}

fn action_button_of(
    label: String,
    width: f32,
    color: Color,
    enabled: bool,
    message: Message,
    id: &'static str,
) -> Element<'static, Message> {
    let content = ui::accent_control(label, color, enabled, message.clone())
        .width(width)
        .into();
    focus_button::control(content, enabled, id, message)
}

/// Play, Stop, and Log share one width; a longer label like Finish update
/// grows its button to fit on one line instead of wrapping.
pub(crate) fn panel_action_width(label: &str) -> f32 {
    // The accent button's padding on both sides, and a pixel of slack so
    // rounding never wraps the last letter.
    const PADDING: f32 = 2.0 * 16.0 + 2.0;
    let text = crate::tile_title::wrapped_size(label, f32::INFINITY, 14.0, iced::Font::DEFAULT);
    PANEL_ACTION_WIDTH.max((text.width + PADDING).ceil())
}

fn panel_secondary_button(
    label: String,
    palette: Palette,
    id: &'static str,
    message: Message,
) -> Element<'static, Message> {
    let content = ui::secondary_button(label, palette)
        .on_press(message.clone())
        .into();
    focus_button::control(content, true, id, message)
}

/// "Sure?" in place of the secondary button `label`, which keeps its width
/// so nothing beside it moves.
pub(crate) fn sure_button(
    label: &str,
    id: impl Into<iced::widget::Id>,
    message: Message,
    palette: Palette,
) -> Element<'static, Message> {
    let text = crate::tile_title::wrapped_size(label, f32::INFINITY, 14.0, iced::Font::DEFAULT);
    let content = ui::secondary_button(tr!("panel-sure"), palette)
        .width(text.width + 2.0 * ui::SECONDARY_PADDING_X)
        .on_press(message.clone())
        .into();
    focus_button::control(content, true, id, message)
}

fn panel_log_button(
    label: String,
    palette: Palette,
    id: &'static str,
    message: Message,
) -> Element<'static, Message> {
    // As wide as the actions above it, or wider when the word needs it.
    let width = panel_action_width(&label);
    let content = ui::secondary_button(label, palette)
        .width(width)
        .on_press(message.clone())
        .into();
    focus_button::control(content, true, id, message)
}

/// The installed version, with Change opening the Version view beside it.
fn version_row(
    value: String,
    change: Element<'static, Message>,
    palette: Palette,
) -> Element<'static, Message> {
    crate::ends::ends(
        row![
            text(tr!("panel-version")).color(palette.muted),
            Space::new().width(Fill),
            text(value)
                .color(palette.foreground)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        ]
        .spacing(8)
        .align_y(Center)
        .width(Fill),
        change,
        8.0,
        160.0,
    )
}

fn detail_row(label: &str, value: &str, palette: Palette) -> Element<'static, Message> {
    row![
        text(label.to_owned()).color(palette.muted),
        Space::new().width(Fill),
        text(value.to_owned()).color(palette.foreground)
    ]
    .spacing(8)
    .width(Fill)
    .into()
}

pub(crate) fn error_box<'a>(error: &'a Saying, palette: Palette) -> Element<'a, Message> {
    container(text(error).size(14).color(palette.danger))
        .width(Fill)
        .padding(8)
        .style(move |_| {
            container::Style::default()
                .background(palette.danger.scale_alpha(0.15))
                .border(border::rounded(6))
        })
        .into()
}

pub(crate) fn action_button(
    label: impl iced::widget::text::IntoFragment<'static>,
    color: Color,
    enabled: bool,
    message: Message,
) -> Element<'static, Message> {
    ui::accent_button(label, color, enabled, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_action_labels_fit_on_one_line() {
        let one_line =
            crate::tile_title::wrapped_size("Play", f32::INFINITY, 14.0, iced::Font::DEFAULT)
                .height;
        for label in [
            "Play",
            "Launch",
            "Install",
            "Finish update",
            "Finish install",
            "Force stop",
        ] {
            let mut button =
                panel_action_button(label, Color::BLACK, true, Message::Play, PANEL_PLAY_ID);
            let node = crate::layout_probe::layout(&mut button, iced::Size::new(420.0, 100.0));
            // The room the label gets inside the laid out button's padding.
            let room = node.bounds().width - 2.0 * 16.0;
            let text = crate::tile_title::wrapped_size(label, room, 14.0, iced::Font::DEFAULT);
            assert!(
                text.height <= one_line + 0.5,
                "{label} wraps in {room} px: {text:?}"
            );
        }
        // Play keeps its look.
        assert_eq!(panel_action_width("Play"), PANEL_ACTION_WIDTH);
        assert!(panel_action_width("Finish update") > PANEL_ACTION_WIDTH);
    }
    use std::collections::HashMap;
    use wineo_core::operation::Operation;
    use wineo_core::winetricks::Step;

    fn card(state: State) -> Card {
        Card {
            name: "game".into(),
            kind: None,
            display_title: "game".into(),
            steam: None,
            store_id: None,
            app_id: None,
            genres: Vec::new(),
            state,
            lost: false,
            prefix: None,
            busy: false,
            busy_holder: None,
            unresolved: false,
            error: None,
            seconds: 0,
            playtime_unknown: false,
            last_played_at: None,
            sessions: Some(0),
            last_played_unknown: false,
            playtime_text: None,
            id: None,
            added: None,
            favorite: false,
            hidden: false,
            progress: None,
            notes: None,
            source: wineo_core::source::Source::new(Default::default()),
            tags: Vec::new(),
            targets: vec!["game".into()],
            runs: std::sync::Arc::default(),
            default_target: Some("game".into()),
            art: None,
            panel_art: HashMap::new(),
            gog: None,
            epic: None,
            refused: None,
        }
    }

    #[test]
    fn button_rules_cover_running_busy_error_and_operations() {
        let idle = card(State::Inactive);
        assert!(play_enabled(&idle, false, Some("game")));
        assert!(!stop_enabled(&idle, false));
        assert!(!play_enabled(&idle, false, None));
        assert!(!play_enabled(&idle, true, Some("game")));
        let running = card(State::Running);
        assert!(!play_enabled(&running, false, Some("game")));
        assert!(stop_enabled(&running, false));
        assert!(!stop_enabled(&running, true));
        let mut busy = card(State::Running);
        busy.busy = true;
        assert!(!play_enabled(&busy, false, Some("game")));
        assert!(!stop_enabled(&busy, false));
        let mut broken = card(State::Inactive);
        broken.error = Some("broken".into());
        assert!(!play_enabled(&broken, false, Some("game")));
    }

    #[test]
    fn steam_starting_and_client_runs_can_stop_and_cannot_play() {
        for state in [State::Starting, State::Running, State::SteamRunning] {
            let mut card = card(state);
            card.kind = Some(crate::library::CardKind::Proxied);
            assert!(!play_enabled(&card, false, Some("steam")));
            assert!(stop_enabled(&card, false));
            assert!(!stop_enabled(&card, true));
        }
    }

    #[test]
    fn steam_play_requires_an_installed_or_updating_game() {
        for (state, enabled) in [
            ("installed", true),
            ("updating", true),
            ("not_installed", false),
            ("unavailable", false),
            ("unknown", false),
        ] {
            let mut card = card(State::Inactive);
            card.kind = Some(crate::library::CardKind::Proxied);
            card.steam = Some(crate::library::SteamDetails {
                app_id: "1".into(),
                install: wineo_core::report::InstallReport {
                    state,
                    problem: None,
                    progress: None,
                },
                proton: None,
                size: None,
            });
            assert_eq!(
                play_enabled(&card, false, Some("steam")),
                enabled,
                "{state}"
            );
        }
    }

    #[test]
    fn unresolved_installer_has_cleanup_and_busy_lock_does_not() {
        let mut unresolved = card(State::Inactive);
        unresolved.busy = true;
        unresolved.unresolved = true;
        assert_eq!(
            busy_notice(&unresolved, false),
            Some(("an installer did not finish cleanly".to_owned(), true))
        );
        assert_eq!(
            busy_notice(&unresolved, true),
            Some(("an installer did not finish cleanly".to_owned(), false))
        );
        let mut busy = card(State::Inactive);
        busy.busy = true;
        busy.busy_holder = Some(Operation::Create);
        assert_eq!(
            busy_notice(&busy, false),
            Some(("Busy with create".into(), false))
        );
    }

    #[test]
    fn launch_events_map_to_short_status() {
        assert_eq!(
            event_status(&LaunchEvent::Starting),
            Some("Starting...".into())
        );
        assert_eq!(
            event_status(&LaunchEvent::Winetricks(WinetricksEvent::Installing(vec![
                "corefonts".into()
            ]))),
            Some("Installing corefonts...".into())
        );
        assert_eq!(event_status(&LaunchEvent::NoWaylandSession), None);
    }

    #[test]
    fn asking_epic_shows_while_legendary_answers() {
        assert_eq!(
            event_status(&LaunchEvent::AskingEpic),
            Some("Asking Epic...".into())
        );
    }

    fn progress(verb: &str, position: usize, total: usize) -> LaunchEvent {
        LaunchEvent::Winetricks(WinetricksEvent::Progress(Step {
            verb: verb.into(),
            position,
            total,
        }))
    }

    #[test]
    fn install_progress_names_the_verb_and_count() {
        assert_eq!(
            event_status(&progress("gdiplus", 2, 3)),
            Some("Installing gdiplus (2 of 3)...".into())
        );
        assert_eq!(
            event_status(&progress("corefonts", 1, 1)),
            Some("Installing corefonts...".into())
        );
    }

    #[test]
    fn typed_errors_map_to_cleanup_and_busy_text() {
        let lost = anyhow::Error::new(Error::LostRun("game".into()));
        assert!(PanelError::from_error(&lost).cleanup);
        let busy = anyhow::Error::new(Error::Busy {
            subject: wineo_core::error::Subject::Environment("game".into()),
            holder: Some(Operation::Create),
            holder_label: wineo_core::text::Text::plain("create"),
        });
        let mapped = PanelError::from_error(&busy);
        assert_eq!(mapped.text, "Environment is busy with create");
        assert!(!mapped.cleanup);
        let pirate = wineo_l10n::with_language("en-x-pirate", || mapped.text.whole());
        assert_eq!(pirate, "The environment be busy with create");
        let hook = anyhow::Error::new(Error::Busy {
            subject: wineo_core::error::Subject::Environment("game".into()),
            holder: Some(Operation::Hook(Phase::After)),
            holder_label: wineo_core::text::Text::plain("running its after hook"),
        });
        let mapped = PanelError::from_error(&hook);
        let pirate = wineo_l10n::with_language("en-x-pirate", || mapped.text.whole());
        assert_eq!(pirate, "The environment be busy firin' its after hook");
    }

    #[test]
    fn hooks_are_readable_busy_states_with_stop_available() {
        for (phase, label) in [
            (Phase::Before, "Running its before hook"),
            (Phase::After, "Running its after hook"),
        ] {
            let mut busy = card(State::Inactive);
            busy.busy = true;
            busy.busy_holder = Some(Operation::Hook(phase));
            assert_eq!(busy.state_word(), "busy");
            assert_eq!(busy_notice(&busy, false), Some((label.into(), false)));
            assert!(!play_enabled(&busy, false, Some("game")));
            assert!(stop_enabled(&busy, false));
            assert!(!stop_enabled(&busy, true));
            let error = anyhow::Error::new(Error::Busy {
                subject: wineo_core::error::Subject::Environment("game".into()),
                holder: Some(Operation::Hook(phase)),
                holder_label: Operation::Hook(phase).describe(),
            })
            .context("launch preparation failed");
            let mapped = PanelError::from_error(&error);
            assert_eq!(
                mapped.text,
                format!("Environment is busy {}", Operation::Hook(phase).describe())
            );
            assert!(!mapped.cleanup);
            assert!(mapped.output.is_none());
        }
        assert_eq!(
            event_status(&LaunchEvent::AfterHook(Token::new())),
            Some("Running its after hook".into())
        );
    }

    #[test]
    fn buffer_keeps_last_lines_and_partial_line() {
        let mut buffer = LogBuffer::default();
        for index in 0..2100 {
            let _ = buffer.push(&format!("{index}\n"));
        }
        let _ = buffer.push("tail");
        assert_eq!(buffer.lines.len(), 2000);
        assert_eq!(buffer.lines.front().unwrap(), "100");
        assert!(buffer.display().ends_with("2099\ntail"));
    }

    #[test]
    fn view_matches_the_capped_buffer() {
        let mut buffer = LogBuffer::default();
        for index in 0..2100 {
            let _ = buffer.push(&format!("{index}\r\n"));
        }
        let _ = buffer.push("tail");
        assert_eq!(buffer.view().content().text(), buffer.display());
        assert_eq!(buffer.view().content().line_count(), 2001);
    }

    #[test]
    fn copy_returns_the_whole_log_even_while_paused() {
        let mut buffer = LogBuffer::default();
        let _ = buffer.push("one\ntwo\n");
        let _ = buffer.act(text_editor::Action::SelectAll);
        let _ = buffer.push("three\nfour");
        assert!(buffer.view().paused());
        assert_eq!(buffer.view().content().text(), "one\ntwo\n");
        assert_eq!(buffer.copy(), "one\ntwo\nthree\nfour");
        assert!(buffer.view().copied());
        let _ = buffer.push("\n");
        assert!(!buffer.view().copied());
    }

    #[test]
    fn blank_lines_are_kept() {
        let mut buffer = LogBuffer::default();
        let _ = buffer.push("\n\n");
        assert_eq!(buffer.display(), "\n\n");
        assert_eq!(buffer.view().content().text(), buffer.display());
    }

    #[test]
    fn oversized_partial_line_resyncs_the_view() {
        let mut buffer = LogBuffer::default();
        let _ = buffer.push("head\n");
        let _ = buffer.push(&"x".repeat(PENDING_CAP + 10));
        assert_eq!(buffer.view().content().text(), buffer.display());
    }

    #[test]
    fn pirate_action_labels_fit_on_one_line_too() {
        wineo_l10n::with_language("en-x-pirate", || {
            let one_line =
                crate::tile_title::wrapped_size("Play", f32::INFINITY, 14.0, iced::Font::DEFAULT)
                    .height;
            for label in [
                tr!("panel-play"),
                tr!("panel-launch"),
                tr!("panel-install"),
                tr!("panel-finish-update"),
                tr!("panel-finish-install"),
                tr!("panel-force-stop"),
            ] {
                let mut button = panel_action_button(
                    label.clone(),
                    Color::BLACK,
                    true,
                    Message::Play,
                    PANEL_PLAY_ID,
                );
                let node = crate::layout_probe::layout(&mut button, iced::Size::new(420.0, 100.0));
                let room = node.bounds().width - 2.0 * 16.0;
                let text = crate::tile_title::wrapped_size(&label, room, 14.0, iced::Font::DEFAULT);
                assert!(
                    text.height <= one_line + 0.5,
                    "{label} wraps in {room} px: {text:?}"
                );
            }
        });
    }

    /// The panel's own words follow the language; what the person named,
    /// and the core words it shows, follow theirs.
    #[test]
    fn the_panel_speaks_pirate_english_and_keeps_names() {
        let mut app = crate::tests::app();
        let mut game = crate::tests::card("treasure-map", State::Stopped, 3600);
        game.tags = vec!["game".to_owned(), "co-op".to_owned()];
        app.cards = vec![game];
        let shown = |app: &crate::App| {
            crate::layout_probe::texts(app.panel(&app.cards[0]), iced::Size::new(420.0, 900.0))
        };
        let english = shown(&app);
        for word in ["State", "stopped", "Last played", "Settings", "Play"] {
            assert!(english.contains(&word.to_owned()), "{word}: {english:?}");
        }
        let pirate = wineo_l10n::with_language("en-x-pirate", || shown(&app));
        // State words are names, so they stay. Settings is the one page
        // named in pirate.
        for word in ["State", "stopped", "Settin's", "Last sailed", "Set sail"] {
            assert!(pirate.contains(&word.to_owned()), "{word}: {pirate:?}");
        }
        for word in ["Last played", "Play"] {
            assert!(!pirate.contains(&word.to_owned()), "{word}: {pirate:?}");
        }
        assert!(pirate.contains(&"treasure-map".to_owned()), "{pirate:?}");
        assert!(pirate.contains(&"game, co-op".to_owned()), "{pirate:?}");
    }

    /// A lost run says so beside Clean up, which stops it as it always did,
    /// and blocks Play and removal. An installer's record beside it is what
    /// the panel names, with one Clean up for both.
    #[test]
    fn a_lost_run_offers_clean_up_without_blaming_an_installer() {
        use wineo_core::runtime::{RunMode, RunState, Runtime};

        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths = wineo_core::paths::Paths::from_lookup(move |key| {
            (key == "HOME").then(|| home.as_os_str().to_owned())
        })
        .unwrap();
        std::fs::create_dir_all(paths.environments_dir()).unwrap();
        std::fs::write(
            paths.environment_config("game"),
            "kind = 'native'\n[targets.game]\nexe = '/bin/true'\ndefault = true\n",
        )
        .unwrap();
        let runtime = Runtime::new(&paths, "game");
        let mut run = RunState::running(
            RunMode::Detached,
            "game".to_owned(),
            1,
            None,
            &Default::default(),
        );
        run.native = true;
        runtime.write_state(&run).unwrap();

        let size = iced::Size::new(420.0, 900.0);
        let (lost, installer) = (tr!("panel-lost-run"), tr!("panel-unresolved"));
        let clean_up = tr!("panel-clean-up");
        for (record, shown, hidden) in [(false, &lost, &installer), (true, &installer, &lost)] {
            if record {
                std::fs::write(runtime.operation_path(), "not toml [").unwrap();
            }
            let mut app = crate::tests::app();
            app.paths = paths.clone();
            app.cards = crate::library::load_library(&paths).unwrap();
            app.selected = Some("game".into());
            let card = &app.cards[0];
            assert_eq!((card.lost, card.unresolved), (true, record));
            assert!(card.busy);
            assert!(!play_enabled(card, false, Some("game")));
            assert_eq!(
                app.remove_reason("game"),
                Some(tr!("reason-stop-first-clean-up"))
            );
            // A start refused for the lost run offers no second Clean up.
            app.panel_error = Some(PanelError::from_error(&anyhow::Error::new(Error::LostRun(
                "game".into(),
            ))));
            let texts = crate::layout_probe::texts(app.panel(&app.cards[0]), size);
            assert!(texts.contains(shown), "{texts:?}");
            assert!(!texts.contains(hidden), "{texts:?}");
            let buttons = texts.iter().filter(|text| **text == clean_up).count();
            assert_eq!(buttons, 1, "{texts:?}");
            let pressed =
                crate::layout_probe::click_text(app.panel(&app.cards[0]), size, &clean_up);
            assert_eq!(pressed, ["CleanUp"]);

            app.panel_error = None;
            let _ = app.update(Message::CleanUp);
            let operation = app.operation.as_ref().expect("Clean up stops the run");
            assert_eq!(operation.kind, OperationKind::Stop);
            assert_eq!(operation.name, "game");
        }
    }

    #[test]
    fn oversized_multibyte_partial_line_trims_on_a_char_boundary() {
        let mut buffer = LogBuffer::default();
        // Three-byte characters make the byte cut land mid-character.
        let _ = buffer.push(&"\u{3042}".repeat(PENDING_CAP / 3 + 7));
        assert!(buffer.display().len() <= PENDING_CAP);
        assert_eq!(buffer.view().content().text(), buffer.display());
    }

    /// The label shares its button's line exactly when both fit side by
    /// side, in English and in the pseudo-locale's longer words, at the
    /// panel's 388 px content width too.
    #[test]
    fn the_update_label_shares_its_buttons_line_exactly_when_both_fit() {
        use crate::layout_probe::text_and_box;
        for language in ["en-US", "en-x-pseudo"] {
            wineo_l10n::with_language(language, || {
                let value = tr!("update-available");
                let place = |room: f32| {
                    let size = iced::Size::new(room, 100.0);
                    let offered = || Some(Message::GogUpdate("rimworld".to_owned()));
                    let row =
                        || update_row(&value, offered(), true, Palette::DARK, |button| button);
                    let (label, _) =
                        text_and_box(row(), size, &tr!("panel-update")).expect("the label");
                    let (_, button) = text_and_box(row(), size, &value).expect("the button");
                    (label, button)
                };
                let (label, button) = place(1000.0);
                let both = label.width + 8.0 + button.width;
                for room in [both, 388.0] {
                    let (label, button) = place(room);
                    assert!(
                        button.y < label.y + label.height,
                        "{language} at {room}: {label:?} and {button:?} share a line"
                    );
                    assert!(
                        label.x + label.width + 8.0 <= button.x + 0.5,
                        "{language} at {room}: {label:?} and {button:?} need 8 px between"
                    );
                    assert!(
                        (button.x + button.width - room).abs() < 0.5,
                        "{language} at {room}: {button:?} isn't at the row's right edge"
                    );
                }
                let (label, button) = place(both - 2.0);
                assert!(
                    button.y >= label.y + label.height,
                    "{language} at {}: {label:?} and {button:?} stack",
                    both - 2.0
                );
            });
        }
    }
}
