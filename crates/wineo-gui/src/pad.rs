//! Game controllers: what the reader thread reports, and the pure rules
//! that turn it into presses and moves. Nothing here knows gilrs, so tests
//! drive it with made-up events and never touch `/dev/input`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use wineo_core::library::{self, PadButton, PadType};

use crate::keys::Direction;
use crate::language::Saying;

pub(crate) mod adapter;
pub(crate) mod badge;
pub(crate) mod glyph;
pub(crate) mod hint_fit;
pub(crate) mod reader;

/// A pad's id, stable while it stays connected. gilrs and the GameCube
/// adapter both number from zero, so each has its own kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PadId {
    /// gilrs's index.
    Gilrs(usize),
    /// A port on the GameCube adapter, from zero.
    Adapter(u8),
}

/// A button by where it sits, the way the SDL mapping database names it:
/// `South` is the bottom face button on every pad, whatever is printed on
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Raw {
    South,
    East,
    North,
    West,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    Select,
    Start,
    LeftStick,
    RightStick,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl Raw {
    fn direction(self) -> Option<Direction> {
        match self {
            Self::DPadUp => Some(Direction::Up),
            Self::DPadDown => Some(Direction::Down),
            Self::DPadLeft => Some(Direction::Left),
            Self::DPadRight => Some(Direction::Right),
            _ => None,
        }
    }
}

/// A stick's axes. Up and right are positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PadInfo {
    pub(crate) name: Saying,
    pub(crate) vendor: Option<u16>,
    pub(crate) product: Option<u16>,
}

impl PadInfo {
    /// Whose labels a gilrs pad carries. Adapter pads are GameCube by their
    /// id instead (`style_of`), since their vendor is Nintendo's.
    fn style(&self) -> Style {
        match self.vendor {
            Some(NINTENDO) => Style::Nintendo,
            Some(SONY) => Style::PlayStation,
            _ => Style::Xbox,
        }
    }

    fn steam_virtual(&self) -> bool {
        self.vendor == Some(VALVE) && self.product == Some(STEAM_VIRTUAL)
    }
}

/// What the reader thread saw.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PadEvent {
    Connected(PadId, PadInfo),
    Disconnected(PadId),
    Pressed(PadId, Raw),
    Released(PadId, Raw),
    /// The left stick moved, from -1 to 1.
    Stick(PadId, Axis, f32),
    /// The right stick, or a GameCube pad's C-stick up and down.
    RightStick(PadId, Axis, f32),
}

const NINTENDO: u16 = 0x057e;
const SONY: u16 = 0x054c;
const VALVE: u16 = 0x28de;
/// The Xbox pad Steam Input adds beside the real one.
const STEAM_VIRTUAL: u16 = 0x11ff;

/// Whose labels a pad's buttons carry, for the hint bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Style {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
    /// A pad on the GameCube adapter. Its buttons carry their own labels,
    /// so there's no swap.
    GameCube,
}

impl Style {
    /// Whether a pad of this style has `button`. A GameCube pad has no
    /// stick clicks; its C-stick stands in for the triggers.
    pub(crate) fn has(self, button: PadButton) -> bool {
        !(self == Self::GameCube && matches!(button, PadButton::Ls | PadButton::Rs))
    }
}

/// Whose labels the pad `id` carries: GameCube for an adapter port, never
/// Nintendo's swap, else by its vendor.
fn style_of(id: PadId, info: &PadInfo) -> Style {
    match id {
        PadId::Adapter(_) => Style::GameCube,
        PadId::Gilrs(_) => info.style(),
    }
}

/// The printed label of a raw button. A Nintendo pad prints A on the east
/// button and X on the north one, so those swap with B and Y there; the
/// SDL database maps by position, so this is the only swap.
pub(crate) fn label(style: Style, raw: Raw) -> Option<PadButton> {
    let nintendo = style == Style::Nintendo;
    Some(match raw {
        Raw::South if nintendo => PadButton::B,
        Raw::East if nintendo => PadButton::A,
        Raw::North if nintendo => PadButton::X,
        Raw::West if nintendo => PadButton::Y,
        Raw::South => PadButton::A,
        Raw::East => PadButton::B,
        Raw::North => PadButton::Y,
        Raw::West => PadButton::X,
        Raw::LeftBumper => PadButton::Lb,
        Raw::RightBumper => PadButton::Rb,
        Raw::LeftTrigger => PadButton::Lt,
        Raw::RightTrigger => PadButton::Rt,
        Raw::Select => PadButton::View,
        Raw::Start => PadButton::Start,
        Raw::LeftStick => PadButton::Ls,
        Raw::RightStick => PadButton::Rs,
        Raw::DPadUp | Raw::DPadDown | Raw::DPadLeft | Raw::DPadRight => return None,
    })
}

/// The stick presses a direction at half its travel and lets go below
/// this, so resting near the threshold doesn't flicker.
pub(crate) const STICK_PRESS: f32 = 0.5;
pub(crate) const STICK_RELEASE: f32 = 0.35;
/// A held direction repeats after this, then every `REPEAT_EVERY`.
pub(crate) const REPEAT_AFTER: Duration = Duration::from_millis(250);
pub(crate) const REPEAT_EVERY: Duration = Duration::from_millis(100);

// What's stored from a press is only what wineo makes of the pad by itself.
// The chosen type and the swap are applied by these, when something is drawn
// or a press is looked up, so a change to either shows at once. The app goes
// by the saved settings and the Controller tab by its draft.

/// Whose labels a pad taken for `detected` carries, once the chosen type
/// counts. An adapter port is always known.
pub(crate) fn kind(input: &library::Input, detected: Style) -> Style {
    match input.pad_type {
        _ if detected == Style::GameCube => detected,
        Some(PadType::Xbox) => Style::Xbox,
        Some(PadType::PlayStation) => Style::PlayStation,
        Some(PadType::Nintendo) => Style::Nintendo,
        None => detected,
    }
}

/// What's printed on the button that was read as `button` on a pad taken for
/// `detected`. Nintendo prints A and B, and X and Y, the other way round
/// from the rest.
pub(crate) fn printed(input: &library::Input, button: PadButton, detected: Style) -> PadButton {
    if (detected == Style::Nintendo) == (kind(input, detected) == Style::Nintendo) {
        return button;
    }
    match button {
        PadButton::A => PadButton::B,
        PadButton::B => PadButton::A,
        PadButton::X => PadButton::Y,
        PadButton::Y => PadButton::X,
        other => other,
    }
}

/// Trades A and B where the swap applies. It undoes itself, so it turns the
/// button pressed into the one the bindings hold, and that one back into the
/// one to press.
fn trade(input: &library::Input, kind: Style, button: PadButton) -> PadButton {
    match button {
        PadButton::A if input.nintendo_swap_ab && kind == Style::Nintendo => PadButton::B,
        PadButton::B if input.nintendo_swap_ab && kind == Style::Nintendo => PadButton::A,
        other => other,
    }
}

/// The button the bindings know a press by.
pub(crate) fn bound(input: &library::Input, button: PadButton, detected: Style) -> PadButton {
    trade(
        input,
        kind(input, detected),
        printed(input, button, detected),
    )
}

/// What to draw for the button the bindings call `button`: whose look, and
/// which button to press.
pub(crate) fn drawn(
    input: &library::Input,
    button: PadButton,
    detected: Style,
) -> (Style, PadButton) {
    let kind = kind(input, detected);
    (kind, trade(input, kind, button))
}

/// What a pad event comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Input {
    /// A button and what wineo takes the pad it's on for, the label being
    /// the one that pad would have. `bound` says what the press means.
    Button(PadButton, Style),
    /// The D-pad or left stick, once on the press and again on each repeat.
    Move(Direction, Style),
    /// The right stick, the same way.
    Right(Direction, Style),
}

/// Where a held direction comes from, so letting go of one source doesn't
/// stop a direction another started since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    DPad(PadId),
    Stick(PadId),
    RightStick(PadId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    direction: Direction,
    source: Source,
    style: Style,
    next: Instant,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Stick {
    x: f32,
    y: f32,
    pressed: Option<Direction>,
}

/// The connected pads and what's held on them.
#[derive(Debug, Default)]
pub(crate) struct Pads {
    connected: BTreeMap<PadId, PadInfo>,
    sticks: BTreeMap<PadId, Stick>,
    right_sticks: BTreeMap<PadId, Stick>,
    /// The one direction that repeats. A new press of any direction takes
    /// over, so the D-pad and sticks share one clock.
    held: Option<Held>,
    /// Adapter ports let go of. They aren't read, so they're out of
    /// `connected`, but their controllers haven't left.
    parked: BTreeSet<PadId>,
    /// Another program has the adapter.
    adapter_busy: bool,
    /// The pad pressed last. It's kept once that pad leaves, so it counts
    /// again if it comes back.
    last: Option<PadId>,
}

impl Pads {
    /// The connected pads' names, in the order they came, Steam's virtual
    /// pad left out while a real one is there.
    pub(crate) fn names(&self) -> Vec<Saying> {
        self.connected
            .iter()
            .filter(|(id, _)| self.read(**id))
            .map(|(_, info)| info.name.clone())
            .collect()
    }

    /// Whether events from `id` count. With Steam's virtual pad and a real
    /// one, only the real one is read.
    fn read(&self, id: PadId) -> bool {
        let Some(info) = self.connected.get(&id) else {
            // Events can come before Connected for a pad open at start.
            return true;
        };
        !info.steam_virtual() || self.connected.values().all(PadInfo::steam_virtual)
    }

    pub(crate) fn is_connected(&self, id: PadId) -> bool {
        self.connected.contains_key(&id)
    }

    /// Whether `id` is connected and its events count.
    fn reads(&self, id: PadId) -> bool {
        self.is_connected(id) && self.read(id)
    }

    /// Whether `id` is still here: read, or only let go of.
    pub(crate) fn here(&self, id: PadId) -> bool {
        self.parked.contains(&id) || self.reads(id)
    }

    /// Says whether another program has the adapter. True when that changed.
    pub(crate) fn set_adapter_busy(&mut self, busy: bool) -> bool {
        std::mem::replace(&mut self.adapter_busy, busy) != busy
    }

    /// The pad pressed last, if any.
    pub(crate) fn last(&self) -> Option<PadId> {
        self.last
    }

    /// The pad pressed last while it's read, else the first that is.
    fn read_id(&self) -> Option<PadId> {
        self.last
            .filter(|id| self.reads(*id))
            .or_else(|| self.connected.keys().copied().find(|id| self.read(*id)))
    }

    /// What the pad `read_id` names is taken for, for the hint bar, which
    /// never moves to a port let go of. None with no pad read.
    pub(crate) fn read_style(&self) -> Option<Style> {
        self.read_id().map(|id| self.style(id))
    }

    /// What the pad to show away from a press is taken for. A port let go of
    /// still counts, but while another program has the adapter a pad being
    /// read comes first. None with no pad.
    pub(crate) fn shown_style(&self) -> Option<Style> {
        self.last
            .filter(|id| !self.adapter_busy && self.parked.contains(id))
            .or_else(|| self.read_id())
            .or_else(|| self.parked.first().copied())
            .map(|id| self.style(id))
    }

    /// `shown_style`, or Xbox's labels with no pad.
    pub(crate) fn recent_style(&self) -> Style {
        self.shown_style().unwrap_or_default()
    }

    fn style(&self, id: PadId) -> Style {
        match self.connected.get(&id) {
            Some(info) => style_of(id, info),
            None if self.parked.contains(&id) => Style::GameCube,
            None => Style::default(),
        }
    }

    /// Takes one event and says what it comes to.
    pub(crate) fn event(&mut self, event: PadEvent, now: Instant) -> Option<Input> {
        match event {
            PadEvent::Connected(id, info) => {
                self.parked.remove(&id);
                self.connected.insert(id, info);
                // A real pad arriving silences a virtual one mid-hold.
                if self.held.is_some_and(|held| !self.read(held.source.pad())) {
                    self.held = None;
                }
                None
            }
            PadEvent::Disconnected(id) => {
                self.parked.remove(&id);
                self.connected.remove(&id);
                self.sticks.remove(&id);
                self.right_sticks.remove(&id);
                if self.held.is_some_and(|held| held.source.pad() == id) {
                    self.held = None;
                }
                None
            }
            _ if !self.read(event.pad()) => None,
            PadEvent::Pressed(id, raw) => {
                let style = self.style(id);
                self.last = Some(id);
                match raw.direction() {
                    Some(direction) => Some(self.hold(direction, Source::DPad(id), style, now)),
                    None => label(style, raw).map(|button| Input::Button(button, style)),
                }
            }
            PadEvent::Released(id, raw) => {
                if let Some(direction) = raw.direction() {
                    self.let_go(direction, Source::DPad(id));
                }
                None
            }
            PadEvent::Stick(id, axis, value) => {
                let stick = self.sticks.entry(id).or_default();
                let turned = stick.moved(axis, value)?;
                self.turn(turned, Source::Stick(id), now)
            }
            PadEvent::RightStick(id, axis, value) => {
                let stick = self.right_sticks.entry(id).or_default();
                let turned = stick.moved(axis, value)?;
                self.turn(turned, Source::RightStick(id), now)
            }
        }
    }

    /// A stick's direction changed, from the first to the second.
    fn turn(
        &mut self,
        (was, pressed): (Option<Direction>, Option<Direction>),
        source: Source,
        now: Instant,
    ) -> Option<Input> {
        if let Some(direction) = was {
            self.let_go(direction, source);
        }
        let direction = pressed?;
        // A move names the pad like a press, so someone who only used the
        // stick still sees its labels.
        self.last = Some(source.pad());
        let style = self.style(source.pad());
        Some(self.hold(direction, source, style, now))
    }

    fn hold(&mut self, direction: Direction, source: Source, style: Style, now: Instant) -> Input {
        self.held = Some(Held {
            direction,
            source,
            style,
            next: now + REPEAT_AFTER,
        });
        source.input(direction, style)
    }

    fn let_go(&mut self, direction: Direction, source: Source) {
        if self
            .held
            .is_some_and(|held| held.direction == direction && held.source == source)
        {
            self.held = None;
        }
    }

    /// When the held direction repeats next.
    pub(crate) fn repeat_due(&self) -> Option<Instant> {
        self.held.map(|held| held.next)
    }

    /// The held direction once its time comes. A late wakeup repeats once,
    /// from now, rather than catching up.
    pub(crate) fn repeat(&mut self, now: Instant) -> Option<Input> {
        let held = self.held.as_mut()?;
        if now < held.next {
            return None;
        }
        held.next = now + REPEAT_EVERY;
        Some(held.source.input(held.direction, held.style))
    }

    /// Takes the adapter port `id` out of use without its controller leaving,
    /// so it keeps its look until it reconnects or is found gone. False when
    /// it wasn't connected.
    pub(crate) fn park(&mut self, id: PadId) -> bool {
        if !self.is_connected(id) {
            return false;
        }
        self.event(PadEvent::Disconnected(id), Instant::now());
        self.parked.insert(id);
        true
    }

    /// Disconnects every adapter pad, for when the adapter is gone, or its
    /// reader goes away without a word, like its switch turning off.
    pub(crate) fn drop_adapter(&mut self) -> bool {
        let ports: Vec<PadId> = self
            .connected
            .keys()
            .chain(&self.parked)
            .copied()
            .filter(|id| matches!(id, PadId::Adapter(_)))
            .collect();
        for id in &ports {
            self.event(PadEvent::Disconnected(*id), Instant::now());
        }
        !ports.is_empty()
    }

    /// Stops a held direction from going on. It counts again from its next
    /// push.
    pub(crate) fn stop_repeat(&mut self) {
        self.held = None;
    }

    /// Stops any repeat, for when the pad gate closes or the switch goes
    /// off.
    pub(crate) fn release_all(&mut self) {
        self.held = None;
        for stick in self
            .sticks
            .values_mut()
            .chain(self.right_sticks.values_mut())
        {
            stick.pressed = None;
        }
    }
}

impl Source {
    fn pad(self) -> PadId {
        match self {
            Self::DPad(id) | Self::Stick(id) | Self::RightStick(id) => id,
        }
    }

    fn input(self, direction: Direction, style: Style) -> Input {
        match self {
            Self::DPad(_) | Self::Stick(_) => Input::Move(direction, style),
            Self::RightStick(_) => Input::Right(direction, style),
        }
    }
}

impl PadEvent {
    fn pad(&self) -> PadId {
        match self {
            Self::Connected(id, _)
            | Self::Disconnected(id)
            | Self::Pressed(id, _)
            | Self::Released(id, _)
            | Self::Stick(id, _, _)
            | Self::RightStick(id, _, _) => *id,
        }
    }
}

impl Stick {
    /// Takes one axis's new value, and returns the direction held before and
    /// after when it changed.
    fn moved(&mut self, axis: Axis, value: f32) -> Option<(Option<Direction>, Option<Direction>)> {
        match axis {
            Axis::X => self.x = value,
            Axis::Y => self.y = value,
        }
        let (was, now) = self.settle();
        (was != now).then_some((was, now))
    }

    fn along(&self, direction: Direction) -> f32 {
        match direction {
            Direction::Right => self.x,
            Direction::Left => -self.x,
            Direction::Up => self.y,
            Direction::Down => -self.y,
        }
    }

    /// Settles which direction the stick holds after a move, and returns it
    /// before and after. Only the dominant axis counts, so a sloppy
    /// diagonal stays one direction.
    fn settle(&mut self) -> (Option<Direction>, Option<Direction>) {
        let was = self.pressed;
        let dominant = if self.x.abs() >= self.y.abs() {
            if self.x >= 0.0 {
                Direction::Right
            } else {
                Direction::Left
            }
        } else if self.y >= 0.0 {
            Direction::Up
        } else {
            Direction::Down
        };
        let strong = self.along(dominant) >= STICK_PRESS;
        self.pressed = match was {
            // Turning to another axis or the other way counts once that
            // way is pressed in its own right.
            Some(held) if dominant != held && strong => Some(dominant),
            Some(held) if self.along(held) >= STICK_RELEASE => Some(held),
            _ if strong => Some(dominant),
            _ => None,
        };
        (was, self.pressed)
    }
}

#[cfg(test)]
mod tests;
