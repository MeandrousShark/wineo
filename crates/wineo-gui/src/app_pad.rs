//! What a controller press does in the app: the pad gate, the filter that
//! keeps pad presses to the Library, and the key each press stands for.
//!
//! Pad presses arrive as ignored keys, which skip the `captured` guards a
//! real key meets in an open overlay. So the filter is an allow-list: only
//! the Library with nothing over it takes them, and an overlay added later
//! is closed to the pad until `library_overlay_open` names it.

use std::time::{Duration, Instant};

use iced::advanced::widget::operation::{Focusable, Outcome, TextInput};
use iced::advanced::widget::{Id, Operation};
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Rectangle, Task, Vector};
use wineo_core::library::{PadAction, PadButton};

use crate::keys::Direction;
use crate::language::tr;
use crate::pad::{self, Input};
use crate::{App, Message, sidebar};

/// The key a pad action stands for, so the pad never does something a key
/// can't. Back and Fullscreen aren't here: they skip the filter. Panel has no
/// key, since Tab is the keyboard's way into the panel.
pub(crate) fn twin(action: PadAction) -> Option<(Key, Modifiers)> {
    let none = Modifiers::empty();
    Some(match action {
        PadAction::Confirm => (Key::Named(Named::Enter), none),
        PadAction::Favorite => (Key::Character("f".into()), none),
        PadAction::Mark => (Key::Named(Named::Space), none),
        PadAction::PageLeft => (Key::Named(Named::PageUp), none),
        PadAction::PageRight => (Key::Named(Named::PageDown), none),
        PadAction::First => (Key::Named(Named::Home), none),
        PadAction::Last => (Key::Named(Named::End), none),
        PadAction::Layout => (Key::Character("l".into()), crate::modifiers::primary_key()),
        PadAction::Random => (Key::Character("r".into()), none),
        PadAction::Back | PadAction::Fullscreen | PadAction::Panel => return None,
    })
}

fn arrow(direction: Direction) -> Key {
    Key::Named(match direction {
        Direction::Left => Named::ArrowLeft,
        Direction::Right => Named::ArrowRight,
        Direction::Up => Named::ArrowUp,
        Direction::Down => Named::ArrowDown,
    })
}

/// Confirm's key and the arrows, which mean something else on the panel's
/// buttons.
fn library_only(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            Named::Enter | Named::ArrowLeft | Named::ArrowRight | Named::ArrowUp | Named::ArrowDown
        )
    )
}

/// Back is exactly the mouse Back button (`update_message`), so it backs out
/// of whatever Esc closes and no further.
pub(crate) fn back_message() -> Message {
    Message::Key(
        Key::Named(Named::Escape),
        Modifiers::empty(),
        iced::event::Status::Ignored,
    )
}

/// What Start sends: F11, past the filter. It lands on F11's global arm in
/// `update` (`toggle_fullscreen`), after the close prompt, which takes it.
pub(crate) fn start_message() -> Message {
    Message::Key(
        Key::Named(Named::F11),
        Modifiers::empty(),
        iced::event::Status::Ignored,
    )
}

/// A press in the window that follows any close by less than this is taken
/// as the trailing press of the input that closed it, such as the double
/// click or Enter that launched a game: iced hands a widget's message to
/// `update` before the press reaches the subscription that reports it. It
/// applies after losing focus or hiding too, where no press follows.
pub(crate) const PRESS_GRACE: Duration = Duration::from_millis(300);

/// How long a click on a waiting row may take from press to release and
/// still read as stopping the wait it just ended.
pub(crate) const CLICK_STOP: Duration = Duration::from_millis(500);

/// Whether pad presses count. It opens on a real focus at once, or on a
/// press in the window, and shuts when the window loses focus, hides, or
/// launches something.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gate {
    open: bool,
    closed_at: Option<Instant>,
}

impl Gate {
    pub(crate) fn is_open(self) -> bool {
        self.open
    }

    pub(crate) fn close(&mut self, now: Instant) {
        self.open = false;
        self.closed_at = Some(now);
    }

    pub(crate) fn focus(&mut self) {
        self.open = true;
    }

    /// A press opens it too, since some compositors never send focus,
    /// unless it comes within the grace of any close.
    pub(crate) fn press(&mut self, now: Instant) {
        if self
            .closed_at
            .is_none_or(|at| now.saturating_duration_since(at) >= PRESS_GRACE)
        {
            self.open = true;
        }
    }
}

impl App {
    /// The time the pad gate goes by, and with it what a controller's press
    /// can turn into: "Sure?" and Force stop.
    pub(crate) fn pad_now(&self) -> Instant {
        #[cfg(test)]
        if let Some(now) = self.pad_clock {
            return now;
        }
        Instant::now()
    }

    /// A confirm, the close prompt, the notes dialog, an open summary, or a
    /// flow takes every key.
    pub(crate) fn dialog_open(&self) -> bool {
        self.close_prompt
            || self.panel_view_open()
            || self.flow.is_some()
            || self.removal.is_some()
            || self.trash_confirm_open()
            || self.downloads_confirm_open()
            || self.question_open()
    }

    /// The panel or its menu takes the library's letter keys and Enter: the
    /// context menu, the version picker, or checkup results not under the
    /// log.
    pub(crate) fn panel_takes_keys(&self) -> bool {
        self.action_menu.is_some()
            || self.version_visible()
            || (self.checkup_visible() && !self.panel_log_visible())
    }

    /// Anything over the Library: a dialog or flow, a page, a menu, or a
    /// view that takes the panel's place. Each part is a guard `handle_key`
    /// uses too.
    pub(crate) fn library_overlay_open(&self) -> bool {
        self.dialog_open()
            || self.settings.is_some()
            || self.art_page.is_some()
            || self.feature_page_open()
            || self.library_menu_shown()
            || self.panel_takes_keys()
            || self.panel_log_visible()
            || self.checkup_visible()
    }

    /// The library isn't what's in front: something is over it, or another
    /// section is there, whichever it is.
    pub(crate) fn library_covered(&self) -> bool {
        self.section != sidebar::Section::Library || self.library_overlay_open()
    }

    /// The gate is open and nothing is closing.
    pub(crate) fn pad_gate_open(&self) -> bool {
        self.pad_gate.is_open() && !self.closing && !self.exiting && self.main_window.is_some()
    }

    /// Whether a pad press other than Back and Start acts: the Library,
    /// with the window really focused and nothing over it.
    pub(crate) fn pad_drives_library(&self) -> bool {
        self.pad_gate_open() && !self.library_covered()
    }

    /// Closes the gate until the next real focus, since gilrs reads the pad
    /// whichever window has focus.
    pub(crate) fn close_pad_gate(&mut self) {
        self.pad_gate.close(self.pad_now());
        self.pads.release_all();
        // A hint says what a press does, and from here none does anything.
        self.pad_hint = None;
        self.leave_panel_buttons();
    }

    pub(crate) fn pad_event(&mut self, event: pad::PadEvent) -> Task<Message> {
        let connection = matches!(
            event,
            pad::PadEvent::Connected(..) | pad::PadEvent::Disconnected(_)
        );
        // One for a pad that isn't connected, like a port let go of, takes
        // nothing a remap row could be waiting on.
        let disconnect = matches!(
            event,
            pad::PadEvent::Disconnected(id) if self.pads.is_connected(id)
        );
        let input = self.pads.event(event, self.pad_now());
        if connection {
            self.follow_pads();
        }
        if let Some(page) = &mut self.settings {
            if disconnect {
                page.capture = None;
            }
            page.pad_style = self.pads.recent_style();
        }
        // A remap row waiting takes the next button before anything else,
        // whichever action it's bound to now and whatever the saved switch
        // says, since the page's own switch may be on in its draft. The row
        // goes by the draft's type and swap for the same reason.
        if let Some(Input::Button(button, detected)) = input
            && self.pad_gate_open()
            && let Some(page) = self.settings.as_mut()
        {
            // Off, the tab's rows are locked, and the last button with them.
            if page.draft_controller() == Some(true)
                && let Some(pad) = self.pads.last()
            {
                page.last_press = Some((pad, button, detected));
            }
            let bound = page
                .draft_input()
                .map_or(button, |draft| pad::bound(draft, button, detected));
            if page.take_capture(bound) {
                return Task::none();
            }
        }
        if !self.input.controller {
            self.pads.release_all();
            return Task::none();
        }
        match input {
            Some(input) => self.pad_input(input),
            None => Task::none(),
        }
    }

    /// Brings what was worked out from a pad along once pads have come or
    /// gone, without waiting for a press.
    fn follow_pads(&mut self) {
        // The bar never comes up by itself: it changes, or goes with the
        // last pad being read.
        if self.pad_hint.is_some() {
            self.pad_hint = self.pads.read_style();
        }
        if let Some(page) = &mut self.settings {
            page.pads = self.pads.names();
            page.pad_style = self.pads.recent_style();
            if page
                .last_press
                .is_some_and(|(pad, ..)| !self.pads.here(pad))
            {
                page.last_press = None;
            }
        }
    }

    pub(crate) fn pad_repeat(&mut self, generation: u64) -> Task<Message> {
        if !self.pad_wake.fired(generation) {
            return Task::none();
        }
        // The clock moves on either way, so a slow check skips a repeat
        // instead of piling them up.
        match self.pads.repeat(self.pad_now()) {
            Some(input) if self.input.controller && !self.pad_checking => self.pad_input(input),
            _ => Task::none(),
        }
    }

    pub(crate) fn pad_input(&mut self, input: Input) -> Task<Message> {
        if !self.pad_gate_open() {
            self.pads.release_all();
            return Task::none();
        }
        let (Input::Button(_, style) | Input::Move(_, style) | Input::Right(_, style)) = input;
        // Hints already up keep the last answer until this press's own, so
        // they don't blink. A click or a key may have moved focus since hints
        // that were cleared, so those start with none.
        if self.pad_hint.is_none() {
            self.pad_text_focused = None;
        }
        // Only the saved switch counts: an open Settings page hides the bar.
        self.pad_hint = self.input.hint_bar.then_some(style);
        let ask = self.ask_text_focus();
        Task::batch([self.pad_act(input), ask])
    }

    /// Asks whether a text field has focus, for the hints that depend on it.
    /// It runs beside the press, which never waits for it.
    fn ask_text_focus(&mut self) -> Task<Message> {
        if self.pad_hint.is_none() {
            return Task::none();
        }
        self.pad_text_asked = self.pad_text_asked.wrapping_add(1);
        let asked = self.pad_text_asked;
        iced::advanced::widget::operate(TextFocus::default())
            .map(move |focused| Message::PadTextFocus(asked, focused))
    }

    /// The answer to `ask_text_focus`, unless a newer press asked again. One
    /// that comes after the hints clear does nothing, since the press that
    /// brings them back asks again.
    pub(crate) fn text_focus_answered(&mut self, asked: u64, focused: bool) {
        if asked == self.pad_text_asked {
            self.pad_text_focused = Some(focused);
        }
    }

    fn pad_act(&mut self, input: Input) -> Task<Message> {
        if let Some(task) = self.pad_on_start_warning(input) {
            return task;
        }
        if let Some(task) = self.pad_on_summary(input) {
            return task;
        }
        if let Some(task) = self.pad_on_panel(input) {
            return task;
        }
        let (key, modifiers) = match input {
            Input::Move(direction, _) => (arrow(direction), Modifiers::empty()),
            Input::Right(..) => return self.enter_panel_buttons(),
            Input::Button(button, detected) => {
                match self
                    .input
                    .bindings()
                    .action(pad::bound(&self.input, button, detected))
                {
                    None => return Task::none(),
                    Some(PadAction::Panel) => return self.enter_panel_buttons(),
                    Some(PadAction::Back) => return self.update_from_pad(back_message()),
                    Some(PadAction::Fullscreen) => return self.update_from_pad(start_message()),
                    Some(action) => twin(action).expect("the rest have a key"),
                }
            }
        };
        if !self.pad_drives_library() {
            return Task::none();
        }
        self.pad_checking = true;
        iced::advanced::widget::operate(TextFocus::default())
            .map(move |focused| Message::PadKey(key.clone(), modifiers, focused))
    }

    /// The key a pad press stands for, once whether a text field has focus
    /// is known. A focused field would take the key, but a pad key arrives
    /// ignored and would reach the library behind it. The gate and overlays
    /// are asked again, since either can change while the check runs.
    pub(crate) fn pad_key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        text_focused: bool,
    ) -> Task<Message> {
        self.pad_checking = false;
        if text_focused || !self.pad_drives_library() {
            return Task::none();
        }
        // Pressed for the library just before moving onto the panel.
        if self.on_panel_buttons() && library_only(&key) {
            return Task::none();
        }
        self.update_from_pad(Message::Key(key, modifiers, iced::event::Status::Ignored))
    }

    /// A remap row's click or Enter: waits for the next pad button, for at
    /// most `CAPTURE_FOR` on the pad clock.
    pub(crate) fn toggle_capture(&mut self, action: PadAction) -> Task<Message> {
        let now = self.pad_now();
        // A click on the waiting row: its press ended the wait just now, and
        // this, from the release, means stop rather than start again.
        if self
            .capture_pressed_off
            .take()
            .is_some_and(|(pressed, at)| {
                pressed == action && now.saturating_duration_since(at) < CLICK_STOP
            })
        {
            return Task::none();
        }
        if let Some(page) = &mut self.settings {
            page.toggle_capture(action, now + crate::settings::CAPTURE_FOR);
        }
        Task::none()
    }

    /// The capture's wakeup: it gives up once its time is up.
    pub(crate) fn capture_timeout(&mut self, generation: u64) -> Task<Message> {
        let now = self.pad_now();
        if self.capture_wake.fired(generation)
            && let Some(page) = &mut self.settings
            && page.capture.is_some_and(|capture| now >= capture.until)
        {
            page.capture = None;
        }
        Task::none()
    }

    /// A key or mouse press anywhere in the window ends a capture: a click
    /// on any control or none, a key, a text field. The two arrive in
    /// different orders. A row takes Enter or Space on the key's press, so
    /// that key's `Pressed` comes after the row's message, and one within
    /// the grace of the start is that key. A button takes a click on its
    /// release, so the click's `Pressed` comes first; a click on the
    /// waiting row ends the wait here, and `toggle_capture` then reads the
    /// row's message as a stop.
    pub(crate) fn press_ends_capture(&mut self) {
        let now = self.pad_now();
        // Only the release of the press that ended a wait reads as a stop,
        // so a fresh click on the row starts it again.
        self.capture_pressed_off = None;
        if let Some(page) = &mut self.settings
            && let Some(capture) = page
                .capture
                .filter(|capture| now.saturating_duration_since(capture.started) >= PRESS_GRACE)
        {
            page.capture = None;
            self.capture_pressed_off = Some((capture.action, now));
        }
    }

    /// When the waiting remap row gives up.
    pub(crate) fn capture_until(&self) -> Option<Instant> {
        self.settings
            .as_ref()
            .and_then(|page| page.capture)
            .map(|capture| capture.until)
    }

    /// The hints or the panel's highlight are there for the pointer to end,
    /// the highlight with hints off too.
    pub(crate) fn pointer_listened(&self) -> bool {
        (self.pad_hint.is_some() && self.input.hint_bar) || self.on_panel.is_some()
    }

    /// The hint bar's room under the grid's last row while it shows.
    pub(crate) fn pad_hint_shown(&self) -> bool {
        self.pad_hint.is_some()
            && self.input.controller
            && self.input.hint_bar
            && self.section == sidebar::Section::Library
            && !self.panel_hidden_for_pad()
    }

    fn panel_hidden_for_pad(&self) -> bool {
        self.settings.is_some()
            || self.art_page.is_some()
            || self.tool_page.is_some()
            || self.portable_page.is_some()
    }

    pub(crate) fn pad_hint_view(&self) -> Option<iced::Element<'_, Message>> {
        let detected = self.pad_hint.filter(|_| self.pad_hint_shown())?;
        Some(pad::glyph::bar(
            self.pad_hints(),
            pad::kind(&self.input, detected),
            self.palette,
            self.hint_room(),
        ))
    }

    /// The button to draw for `action` while the hint bar shows, and in whose
    /// look: the one that does it on the pad pressed last, by the saved
    /// settings. None when the action has no button or that pad lacks it.
    pub(crate) fn pad_button(&self, action: PadAction) -> Option<(pad::Style, PadButton)> {
        let detected = self.pad_hint.filter(|_| self.pad_hint_shown())?;
        let button = self.input.bindings().button(action)?;
        let (style, button) = pad::drawn(&self.input, button, detected);
        style.has(button).then_some((style, button))
    }

    /// The glyph on the game panel's button for `action`: Confirm's is Play,
    /// Favorite's the star, and Back's the close button. None when pressing
    /// it now wouldn't press that button, as far as what's drawn knows. A
    /// view calls this, so it reads the stored facts and never the disk. A
    /// press works while the panel slides open, so this doesn't ask about
    /// that; a badge drawn on the button also waits for the slide to end.
    pub(crate) fn panel_hint(&self, action: PadAction) -> Option<(pad::Style, PadButton)> {
        let (style, button) = self.pad_button(action)?;
        let card = self.panel_card()?;
        if !self.pad_drives_library() {
            return None;
        }
        // On the panel's buttons, Confirm presses the highlighted one and
        // Back only leaves them.
        if self.on_panel_buttons() && action != PadAction::Favorite {
            return None;
        }
        // Until the check answers, whether a field has focus isn't known.
        let reaches_game = || self.pad_text_focused == Some(false) && self.selected_shown();
        let presses = match action {
            // Whatever stands in Play's place, like Install or Finish, is
            // there because the game can't start.
            PadAction::Confirm => {
                crate::panel::play_enabled(
                    card,
                    self.drawn_operation_busy(card),
                    self.drawn_target(card),
                ) && reaches_game()
            }
            PadAction::Favorite => reaches_game(),
            // Back clears marks first.
            PadAction::Back => self.marked.is_empty(),
            _ => false,
        };
        presses.then_some((style, button))
    }

    /// The bar's hints. A panel a coverflow card hides isn't open to A,
    /// which opens the card's section instead. Beside an open panel, Play
    /// and Favorite show when the panel's own buttons have their hints. On
    /// those buttons, Press shows while one is highlighted. A
    /// button the last pad lacks is left out, since that pad can't press
    /// it, and a hint left with no button goes too.
    pub(crate) fn pad_hints(&self) -> Vec<pad::glyph::Hint> {
        let detected = self.pad_hint.unwrap_or_default();
        let style = pad::kind(&self.input, detected);
        let bindings = self.input.bindings();
        let panel_open = self.panel_open && !self.panel_hidden_by_card();
        let on_panel = self.on_panel_buttons();
        let mut hints = pad::glyph::hints(&bindings, panel_open, self.header_cursor().is_some());
        for hint in &mut hints {
            hint.buttons.retain(|button| {
                style.has(*button)
                    && match bindings.action(*button) {
                        Some(PadAction::Confirm) if on_panel => self.highlighted().is_some(),
                        Some(action @ (PadAction::Confirm | PadAction::Favorite)) if panel_open => {
                            self.panel_hint(action).is_some()
                        }
                        _ => true,
                    }
            });
        }
        hints.retain(|hint| !hint.buttons.is_empty());
        if on_panel {
            for hint in &mut hints {
                match bindings.action(hint.buttons[0]) {
                    Some(PadAction::Confirm) => hint.word = tr!("hint-press"),
                    Some(PadAction::Back) => hint.word = tr!("hint-library"),
                    _ => {}
                }
            }
        }
        // Everything above asks the bindings, so what's pressed comes last.
        for button in hints.iter_mut().flat_map(|hint| &mut hint.buttons) {
            *button = pad::drawn(&self.input, *button, detected).1;
        }
        hints
    }

    /// A tool run started, by its button, Enter, or any other route: its
    /// window takes the pad, like a game's. Every route goes through
    /// `update`, which asks after each message.
    pub(crate) fn sync_tool_starts(&mut self) {
        let mut started = false;
        for page in self.tool_pages.values_mut() {
            started |= page.take_started();
        }
        if started {
            self.close_pad_gate();
        }
    }

    /// Both the Controller and GameCube adapter switches are on, both saved
    /// or both in the Settings draft, the way `sync_input` counts the first,
    /// so a remap row hears a GameCube pad before Save. One switch's saved
    /// value never pairs with the other's draft: neither side asked for that.
    fn adapter_switches_on(&self) -> bool {
        // Hidden on macOS until someone tests it there, so a shared
        // `library.toml` that turns it on does nothing.
        if self.capabilities.is_macos() {
            return false;
        }
        let saved = self.input.controller && self.input.gamecube_adapter;
        let draft = self.settings.as_ref().is_some_and(|page| {
            page.draft_controller().unwrap_or(false)
                && page.draft_gamecube_adapter().unwrap_or(false)
        });
        saved || draft
    }

    /// The adapter's reader runs. Off, nothing opens or watches USB.
    pub(crate) fn adapter_subscribed(&self) -> bool {
        self.adapter_switches_on() && !self.closing && !self.exiting
    }

    /// wineo holds the adapter only while pad input would count. This asks
    /// the gate's level rather than following its opens and closes, since
    /// quitting and a closed window shut it without `close_pad_gate`.
    pub(crate) fn adapter_wanted(&self) -> bool {
        self.adapter_subscribed() && self.pad_gate_open()
    }

    /// Tells the reader whether it's wanted, only when that changed; a new
    /// reader starts from the last answer. With the reader gone, its pads
    /// go too, since it can't say so itself.
    pub(crate) fn sync_adapter(&mut self) {
        let wanted = self.adapter_wanted();
        self.adapter
            .wanted
            .send_if_modified(|told| std::mem::replace(told, wanted) != wanted);
        if self.adapter_subscribed() {
            return;
        }
        self.adapter
            .state
            .send_if_modified(|state| std::mem::take(state) != pad::adapter::State::Absent);
        self.adapter.shown = pad::adapter::State::Absent;
        let dropped = self.pads.drop_adapter();
        if let Some(page) = &mut self.settings {
            page.adapter = pad::adapter::State::Absent;
            if dropped {
                page.capture = None;
            }
        }
        if dropped {
            self.follow_pads();
        }
    }

    /// What the adapter's reader sent. One that comes after its
    /// subscription went away is stale.
    pub(crate) fn adapter_report(&mut self, report: pad::adapter::Report) -> Task<Message> {
        if !self.adapter_subscribed() {
            return Task::none();
        }
        match report {
            pad::adapter::Report::Pad(event) => {
                // Unwanted, a disconnect is the reader letting go. A second
                // one for the same port says its controller really left.
                if let pad::PadEvent::Disconnected(id) = event
                    && !self.adapter_wanted()
                    && self.pads.park(id)
                {
                    self.follow_pads();
                    return Task::none();
                }
                self.pad_event(event)
            }
            pad::adapter::Report::State(state) => {
                use pad::adapter::State;
                self.adapter.shown = state;
                if let Some(page) = &mut self.settings {
                    page.adapter = state;
                }
                // With no adapter for wineo to read, its ports are gone. Busy
                // means another program has it for now.
                let gone = matches!(state, State::Absent | State::NoAccess | State::Kernel);
                let dropped = gone && self.pads.drop_adapter();
                if self.pads.set_adapter_busy(state == State::Busy) || dropped {
                    self.follow_pads();
                }
                Task::none()
            }
        }
    }

    /// The saved `[input]`, from the global Settings page's base whenever it
    /// reads `library.toml`. The reader starts the first time it's on.
    pub(crate) fn sync_input(&mut self) {
        if let Some(input) = self.settings.as_ref().and_then(|page| page.input()) {
            self.input = input;
        }
        // Turning the switch on in Settings starts the reader before the
        // save, so the remap rows can hear a pad.
        let draft_on = self
            .settings
            .as_ref()
            .and_then(|page| page.draft_controller())
            .unwrap_or(false);
        if self.input.controller || draft_on {
            self.pad_reading = true;
        }
        if !self.input.controller {
            self.pads.release_all();
        }
        if !self.input.controller || !self.input.hint_bar {
            self.pad_hint = None;
        }
    }
}

/// Finds whether a text field has focus. A text input reports itself as a
/// text input and then as a focusable, so the pair names one widget.
#[derive(Default)]
pub(crate) struct TextFocus {
    text_input: bool,
    found: bool,
}

impl Operation<bool> for TextFocus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        operate(self);
    }

    fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {
        self.text_input = false;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        _translation: Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        self.text_input = false;
    }

    fn text_input(&mut self, _id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn TextInput) {
        self.text_input = true;
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.text_input && state.is_focused() {
            self.found = true;
        }
        self.text_input = false;
    }

    fn finish(&self) -> Outcome<bool> {
        Outcome::Some(self.found)
    }
}

#[cfg(test)]
pub(crate) mod tests;
