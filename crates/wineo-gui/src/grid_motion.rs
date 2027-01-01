use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::advanced::Renderer as _;
use iced::advanced::image::Renderer as _;
use iced::advanced::layout;
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget};
use iced::widget::image;
use iced::{
    Element, Event, Fill, Length, Point, Radians, Rectangle, Renderer, Size, Task, Theme, Vector,
};

use crate::collapse::{Collapse, Look};
use crate::slot::{SectionKey, SlotId};
use crate::{CARD_WIDTH, GAP, SCROLL_ID};
pub(crate) use wineo_core::library::ViewLayout;
use wineo_core::library::{ZOOM_DEFAULT, ZOOM_MAX, ZOOM_MIN};

pub(crate) const DURATION: Duration = Duration::from_millis(300);
/// Cards that arrive or leave fade over this long.
pub(crate) const FADE: Duration = Duration::from_millis(150);
const FREQUENCY: f32 = 28.0;
const DAMPING: f32 = 0.62;
const SETTLE: Duration = Duration::from_millis(70);
const MAX_OVERSHOOT: f32 = 8.0;
const STAGGER: Duration = Duration::from_millis(5);
const MAX_STAGGER: Duration = Duration::from_millis(35);
pub(crate) const PANEL_WIDTH: f32 = 420.0;
pub(crate) const RAIL_WIDTH: f32 = 10.0;
pub(crate) const DOCK_WIDTH: f32 = PANEL_WIDTH + RAIL_WIDTH;
pub(crate) const PADDING: f32 = 16.0;
/// The poster's height at 100%, a 2:3 cover under the base `CARD_WIDTH`.
const BASE_POSTER_HEIGHT: f32 = 240.0;
/// The selection border and the gap inside it, on each side of the art.
const FRAME_INSET: f32 = 4.0;
const TILE_TITLE_SIZE: f32 = 14.0;
const TILE_TITLE_MIN: f32 = 12.0;
const TILE_TITLE_MAX: f32 = 18.0;
/// The gap between list rows, which keeps one row's selection border off
/// the next.
pub(crate) const ROW_GAP: f32 = 4.0;
/// A section header's row, in the grid and the list alike.
pub(crate) const HEADER_HEIGHT: f32 = 32.0;
/// Below this zoom, cards with titles shown keep only the title under the
/// poster.
pub(crate) const COMPACT_BELOW: u16 = 90;

/// What a card shows besides its poster, which sets its height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CardText {
    /// The title, the identifier when it differs, and the state row.
    #[default]
    Full,
    /// The title alone, with the state on the poster.
    Title,
    /// Nothing under the poster: the title shows over it on hover or
    /// selection.
    PosterOnly,
}

impl CardText {
    /// The text for a grid heading to `zoom`. A tween's frames don't
    /// change it, so cards switch once, as the zoom sets out.
    pub(crate) fn of(poster_only: bool, zoom: u16) -> Self {
        if poster_only {
            Self::PosterOnly
        } else if zoom < COMPACT_BELOW {
            Self::Title
        } else {
            Self::Full
        }
    }

    /// The state shows as a chip on the poster rather than in a row
    /// under it.
    pub(crate) fn chip(self) -> bool {
        self != Self::Full
    }
}

/// The library grid's card geometry at one zoom. The gap between cards and
/// the grid's padding (`GAP`, `PADDING`) stay fixed at every zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GridLayout {
    zoom: f32,
    card_width: f32,
    poster_height: f32,
    text: CardText,
}

impl Default for GridLayout {
    fn default() -> Self {
        Self::new(ZOOM_DEFAULT)
    }
}

impl GridLayout {
    /// The geometry at `zoom` percent, clamped to the saved range. The card
    /// width rounds to whole pixels first, and the poster is then 1.5 times
    /// that rounded width, rounded, so every zoom keeps whole-pixel cards
    /// and the same width always gets the same poster.
    pub(crate) fn new(zoom: u16) -> Self {
        Self::at(f32::from(zoom))
    }

    /// The geometry at a zoom between whole percents, for a tween's frames.
    /// A whole `zoom` gives exactly what `new` does.
    pub(crate) fn at(zoom: f32) -> Self {
        let zoom = zoom.clamp(f32::from(ZOOM_MIN), f32::from(ZOOM_MAX));
        let card_width = (CARD_WIDTH * zoom / 100.0).round();
        let poster_height = (card_width * BASE_POSTER_HEIGHT / CARD_WIDTH).round();
        Self {
            zoom,
            card_width,
            poster_height,
            text: CardText::Full,
        }
    }

    pub(crate) fn with_text(self, text: CardText) -> Self {
        Self { text, ..self }
    }

    pub(crate) fn text(self) -> CardText {
        self.text
    }

    pub(crate) fn card_width(self) -> f32 {
        self.card_width
    }

    /// The poster's frame, selection border included.
    pub(crate) fn poster_height(self) -> f32 {
        self.poster_height
    }

    /// The art's size inside the poster's selection frame.
    pub(crate) fn art_frame(self) -> Size {
        Size::new(
            self.card_width - FRAME_INSET,
            self.poster_height - FRAME_INSET,
        )
    }

    /// The title on an art-less card's tile follows the poster's size, but
    /// stays readable when small and modest when large.
    pub(crate) fn tile_title_size(self) -> f32 {
        (TILE_TITLE_SIZE * self.zoom / 100.0).clamp(TILE_TITLE_MIN, TILE_TITLE_MAX)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Spring {
    position: f32,
    velocity: f32,
    raw_position: f32,
    raw_velocity: f32,
    delay_until: Instant,
}

impl Spring {
    pub(crate) fn at(position: f32, velocity: f32, delay_until: Instant) -> Self {
        Self {
            position,
            velocity,
            raw_position: position,
            raw_velocity: velocity,
            delay_until,
        }
    }

    fn advance(&mut self, target: f32, seconds: f32) {
        let decay = (-DAMPING * FREQUENCY * seconds).exp();
        let wave = FREQUENCY * (1.0 - DAMPING * DAMPING).sqrt();
        let error = self.raw_position - target;
        let a = error;
        let b = (self.raw_velocity + DAMPING * FREQUENCY * error) / wave;
        let angle = wave * seconds;
        let oscillation = a * angle.cos() + b * angle.sin();
        self.raw_position = target + decay * oscillation;
        self.raw_velocity = decay
            * (-DAMPING * FREQUENCY * oscillation + wave * (-a * angle.sin() + b * angle.cos()));
    }

    fn present(&mut self, target: f32, deadline: Instant, now: Instant) {
        let remaining = deadline.saturating_duration_since(now);
        let x = (remaining.as_secs_f32() / SETTLE.as_secs_f32()).clamp(0.0, 1.0);
        let envelope = x * x * (3.0 - 2.0 * x);
        let derivative = -6.0 * x * (1.0 - x) / SETTLE.as_secs_f32();
        let error = self.raw_position - target;
        self.position = target + error * envelope;
        self.velocity = self.raw_velocity * envelope + error * derivative;
    }

    pub(crate) fn position(&self) -> f32 {
        self.position
    }

    /// One frame toward `target`, starting no earlier than its delay.
    pub(crate) fn step(&mut self, target: f32, previous: Instant, deadline: Instant, now: Instant) {
        let start = previous.max(self.delay_until);
        if now > start {
            self.advance(target, now.duration_since(start).as_secs_f32());
        }
        self.present(target, deadline, now);
    }

    /// Goes on as it was, `by` further along.
    pub(crate) fn shift(&mut self, by: f32) {
        self.position += by;
        self.raw_position += by;
    }

    pub(crate) fn rest(&mut self, target: f32) {
        self.position = target;
        self.velocity = 0.0;
        self.raw_position = target;
        self.raw_velocity = 0.0;
    }
}

fn stagger(index: usize) -> Duration {
    (STAGGER * (index % 8) as u32).min(MAX_STAGGER)
}

/// A staggered spring per card from 0 to 1 or back, for motion that only
/// goes between two fixed sets of places.
#[derive(Debug, Default)]
pub(crate) struct Sweep {
    springs: Vec<Spring>,
    target: f32,
    last_tick: Option<Instant>,
    deadline: Option<Instant>,
    generation: u64,
}

impl Sweep {
    pub(crate) fn snap(&mut self, open: bool, count: usize) {
        self.target = if open { 1.0 } else { 0.0 };
        self.springs = vec![Spring::at(self.target, 0.0, Instant::now()); count];
        self.last_tick = None;
        self.deadline = None;
        self.generation = self.generation.wrapping_add(1);
    }

    pub(crate) fn retarget(&mut self, open: bool, count: usize, now: Instant) {
        let target = if open { 1.0 } else { 0.0 };
        if self.springs.len() != count {
            self.snap(!open, count);
        }
        if self.target == target {
            return;
        }
        let was_active = self.active();
        self.target = target;
        self.last_tick = Some(now);
        self.deadline = Some(now + DURATION);
        self.generation = self.generation.wrapping_add(1);
        for (index, spring) in self.springs.iter_mut().enumerate() {
            spring.raw_position = spring.position;
            spring.raw_velocity = spring.velocity;
            spring.delay_until = if was_active {
                now
            } else {
                now + stagger(index)
            };
        }
    }

    pub(crate) fn tick(&mut self, generation: u64, now: Instant) {
        if generation != self.generation || !self.active() {
            return;
        }
        let previous = self.last_tick.unwrap_or(now);
        self.last_tick = Some(now);
        let deadline = self.deadline.expect("an active sweep has a deadline");
        for spring in &mut self.springs {
            spring.step(self.target, previous, deadline, now);
        }
        if now >= deadline {
            for spring in &mut self.springs {
                spring.rest(self.target);
            }
            self.deadline = None;
            self.last_tick = None;
        }
    }

    pub(crate) fn progress(&self, index: usize) -> f32 {
        self.springs
            .get(index)
            .map_or(self.target, |spring| spring.position)
    }

    pub(crate) fn active(&self) -> bool {
        self.deadline.is_some()
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }
}

/// Where the grid's cards belong, in shown order, measured the way the
/// grid lays them out.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Places {
    /// Each card slot's card, in shown order. A game can have more than
    /// one. Headers are kept apart in `headers`, so a card index never
    /// lands on one.
    pub(crate) ids: Vec<SlotId>,
    /// Each slot's index into the app's cards, set by `App::grid_places`.
    pub(crate) cards: Vec<usize>,
    pub(crate) slots: Vec<Rectangle>,
    /// The section headers, in shown order, laid out with the cards.
    pub(crate) headers: Vec<HeaderPlace>,
    pub(crate) columns: usize,
    /// The grid's content height with every card in its slot.
    pub(crate) height: f32,
    pub(crate) layout: GridLayout,
    pub(crate) mode: ViewLayout,
    /// Coverflow's stops in shown order: every card and every collapsed
    /// section. Empty in the grid and the list.
    pub(crate) strip: Vec<Stop>,
    indices: HashMap<SlotId, usize>,
    /// Each game's first slot in shown order.
    first: HashMap<String, usize>,
}

/// A place in coverflow's strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// A card's slot, by its index in `Places::ids`.
    Card(usize),
    /// A collapsed section's card, by its index in `Places::headers`, and
    /// the app's card index of the section's first game, whose poster it
    /// shows.
    Collapsed { header: usize, first: Option<usize> },
}

/// A section header to lay out: what it shows and the card slot it sits
/// before. A collapsed section's header sits before the next section's.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Header {
    pub(crate) key: SectionKey,
    /// How many games the section holds, collapsed or not.
    pub(crate) count: usize,
    pub(crate) collapsed: bool,
    pub(crate) at: usize,
}

/// A header and the full-width row it sits in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeaderPlace {
    pub(crate) header: Header,
    pub(crate) slot: Rectangle,
}

/// What `Places` is measured from, besides the zoom and dock it names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlacesKey {
    pub(crate) order: u64,
    /// With the card text, so the poster-only view and the compact text
    /// below 90% are measured again too.
    pub(crate) layout: GridLayout,
    pub(crate) columns: usize,
    /// A width change that keeps the column count still moves every slot
    /// when it changes the shift.
    pub(crate) shift: f32,
    pub(crate) mode: ViewLayout,
    /// Each slot's width, which a list row takes from the window.
    pub(crate) width: f32,
    /// `fonts::generation`, since card heights come from measured text.
    pub(crate) font: u64,
    /// `language::key`, since that text is in the language showing. A
    /// belt-and-braces guard: a switch already changes the order revision,
    /// since `Inputs::fit` checks the language too, so this never decides
    /// alone today.
    pub(crate) language: &'static str,
}

impl Places {
    /// Cards with no sections, as the flat library lays them out.
    #[cfg(test)]
    pub(crate) fn new(
        ids: Vec<SlotId>,
        heights: &[f32],
        width: f32,
        columns: usize,
        shift: f32,
        layout: GridLayout,
        mode: ViewLayout,
    ) -> Self {
        Self::sectioned(
            ids,
            heights,
            Vec::new(),
            width,
            columns,
            shift,
            layout,
            mode,
        )
    }

    /// Cards with `headers` among them, each slot `width` wide.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sectioned(
        ids: Vec<SlotId>,
        heights: &[f32],
        headers: Vec<Header>,
        width: f32,
        columns: usize,
        shift: f32,
        layout: GridLayout,
        mode: ViewLayout,
    ) -> Self {
        let columns = columns.max(1);
        let sizes: Vec<Size> = heights
            .iter()
            .map(|height| Size::new(width, *height))
            .collect();
        let breaks: Vec<usize> = headers.iter().map(|header| header.at).collect();
        let arranged = arrange(&sizes, &breaks, columns, shift, row_gap(mode));
        let span = span(width, columns);
        let headers = headers
            .into_iter()
            .zip(&arranged.headers)
            .map(|(header, point)| HeaderPlace {
                header,
                slot: Rectangle::new(*point, Size::new(span, HEADER_HEIGHT)),
            })
            .collect();
        let (points, height) = (arranged.cards, arranged.height);
        let slots = points
            .into_iter()
            .zip(sizes)
            .map(|(point, size)| Rectangle::new(point, size))
            .collect();
        Self::indexed(ids, slots, headers, columns, height, layout, mode)
    }

    /// Coverflow's places: one row in shown order, a stop for each card
    /// and each collapsed section. A slot sits at its stop's index along x,
    /// one unit wide, since the strip is drawn from stops rather than
    /// pixels; an open section's header sits at its first card's stop.
    /// `firsts` holds each header's first game, as `Stop::Collapsed` does.
    pub(crate) fn strip(
        ids: Vec<SlotId>,
        headers: Vec<Header>,
        firsts: &[Option<usize>],
        layout: GridLayout,
    ) -> Self {
        let unit = |stop: usize| Rectangle::new(Point::new(stop as f32, 0.0), Size::new(1.0, 1.0));
        let mut strip = Vec::with_capacity(ids.len() + headers.len());
        let mut header_slots = Vec::with_capacity(headers.len());
        let mut next = headers.iter().enumerate().peekable();
        for card in 0..=ids.len() {
            while let Some((index, header)) = next.next_if(|(_, header)| header.at <= card) {
                header_slots.push(unit(strip.len()));
                if header.collapsed {
                    strip.push(Stop::Collapsed {
                        header: index,
                        first: firsts.get(index).copied().flatten(),
                    });
                }
            }
            if card < ids.len() {
                strip.push(Stop::Card(card));
            }
        }
        let slots = strip
            .iter()
            .enumerate()
            .filter(|(_, stop)| matches!(stop, Stop::Card(_)))
            .map(|(at, _)| unit(at))
            .collect();
        let headers = headers
            .into_iter()
            .zip(header_slots)
            .map(|(header, slot)| HeaderPlace { header, slot })
            .collect();
        let mut places = Self::indexed(ids, slots, headers, 1, 1.0, layout, ViewLayout::Coverflow);
        places.strip = strip;
        places
    }

    fn indexed(
        ids: Vec<SlotId>,
        slots: Vec<Rectangle>,
        headers: Vec<HeaderPlace>,
        columns: usize,
        height: f32,
        layout: GridLayout,
        mode: ViewLayout,
    ) -> Self {
        let mut first = HashMap::new();
        for (index, id) in ids.iter().enumerate() {
            first.entry(id.name().to_owned()).or_insert(index);
        }
        Self {
            indices: ids
                .iter()
                .enumerate()
                .map(|(index, id)| (id.clone(), index))
                .collect(),
            first,
            ids,
            cards: Vec::new(),
            slots,
            headers,
            columns,
            height,
            layout,
            mode,
            strip: Vec::new(),
        }
    }

    /// The card slots in rows that reach into `top..bottom`, each row as
    /// tall as its tallest card, the way the flat grid's rows always were.
    pub(crate) fn between(&self, top: f32, bottom: f32) -> std::ops::Range<usize> {
        let (mut first, mut last) = (None, 0);
        let mut start = 0;
        while start < self.slots.len() {
            let y = self.slots[start].y;
            let end = (start..self.slots.len())
                .find(|&index| self.slots[index].y != y)
                .unwrap_or(self.slots.len());
            if y > bottom {
                break;
            }
            let height = self.slots[start..end]
                .iter()
                .map(|slot| slot.height)
                .fold(0.0, f32::max);
            if y + height >= top {
                first.get_or_insert(start);
                last = end;
            }
            start = end;
        }
        first.map_or(0..0, |first| first..last)
    }

    pub(crate) fn index(&self, id: &SlotId) -> Option<usize> {
        self.indices.get(id).copied()
    }

    /// The game `name`'s first slot in shown order.
    pub(crate) fn first(&self, name: &str) -> Option<usize> {
        self.first.get(name).copied()
    }
}

/// A card on the grid: the slot it was last given, and how far from it and
/// how faded it's drawn.
#[derive(Debug, Clone, Copy)]
struct Body {
    slot: Rectangle,
    x: Spring,
    y: Spring,
    /// The offset each axis set out from, which bounds its overshoot.
    from: Vector,
    opacity: f32,
}

impl Body {
    fn offset(&self) -> Vector {
        Vector::new(
            bounded(self.x.position, self.from.x),
            bounded(self.y.position, self.from.y),
        )
    }

    fn moving(&self) -> bool {
        self.x.position != 0.0 || self.y.position != 0.0
    }
}

/// An offset springing back to zero from `from`, with any overshoot past
/// either end held to a few pixels, the way `bounded_axis` holds progress.
fn bounded(offset: f32, from: f32) -> f32 {
    if offset * from < 0.0 || (from == 0.0 && offset != 0.0) {
        MAX_OVERSHOOT * (offset / MAX_OVERSHOOT).tanh()
    } else if offset.abs() > from.abs() {
        from + MAX_OVERSHOOT * ((offset - from) / MAX_OVERSHOOT).tanh()
    } else {
        offset
    }
}

/// A card that left the grid, drawn where it was while it fades out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Leaving {
    pub(crate) id: SlotId,
    pub(crate) bounds: Rectangle,
    /// The geometry and text it left with, which a zoom or the poster-only
    /// toggle during the fade keeps.
    pub(crate) layout: GridLayout,
    pub(crate) opacity: f32,
}

/// A header that left the grid, drawn where it was while it fades out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LeavingHeader {
    pub(crate) header: Header,
    pub(crate) bounds: Rectangle,
    pub(crate) opacity: f32,
}

/// Where a body sets out from: where it's drawn, how fast, and how faded.
type Start = (Point, Vector, f32);

/// A body for `slot` springing from `start`, or fading in there.
fn body_from(start: Option<Start>, slot: Rectangle, delay: Instant) -> Body {
    let (drawn, velocity, opacity) = start.unwrap_or((slot.position(), Vector::ZERO, 0.0));
    let offset = drawn - slot.position();
    Body {
        slot,
        x: Spring::at(offset.x, velocity.x, delay),
        y: Spring::at(offset.y, velocity.y, delay),
        from: offset,
        opacity,
    }
}

fn start_of(body: &Body) -> Start {
    (
        body.slot.position() + body.offset(),
        Vector::new(body.x.velocity, body.y.velocity),
        body.opacity,
    )
}

fn resting(slot: Rectangle, now: Instant) -> Body {
    Body {
        slot,
        x: Spring::at(0.0, 0.0, now),
        y: Spring::at(0.0, 0.0, now),
        from: Vector::ZERO,
        opacity: 1.0,
    }
}

/// The one thing that moves the grid's cards. Each card, by slot, is drawn
/// at an offset from its slot that springs back to zero, so any change of
/// slots carries every card on from where it's drawn now. Cards that arrive
/// fade in at their slot, and cards that leave fade out where they were.
#[derive(Debug, Default)]
pub(crate) struct GridMotion {
    bodies: HashMap<SlotId, Body>,
    leaving: Vec<Leaving>,
    /// Section headers move with the cards, by section.
    headers: HashMap<SectionKey, Body>,
    leaving_headers: Vec<LeavingHeader>,
    /// The headers last given, for what one shows as it leaves.
    shown_headers: Vec<Header>,
    columns: usize,
    height: f32,
    layout: GridLayout,
    /// The content height kept while cards fade out, so the scroll range
    /// doesn't jump under them.
    hold: Option<f32>,
    /// A zoom's anchor, kept in place until the cards it set moving stop.
    pub(crate) anchor: Option<(SlotId, f32)>,
    last_tick: Option<Instant>,
    deadline: Option<Instant>,
    generation: u64,
    /// Springs land on their first tick. They still start and tick, so what
    /// waits for the grid to settle, like the anchor and a scroll, runs once.
    reduced: bool,
}

impl GridMotion {
    pub(crate) fn set_reduced(&mut self, reduced: bool) {
        self.reduced = reduced;
    }

    /// Puts every card in its slot at once, ending any motion.
    pub(crate) fn snap_to(&mut self, places: &Places) {
        let now = Instant::now();
        self.bodies = places
            .ids
            .iter()
            .zip(&places.slots)
            .map(|(id, slot)| (id.clone(), resting(*slot, now)))
            .collect();
        self.headers = places
            .headers
            .iter()
            .map(|place| (place.header.key.clone(), resting(place.slot, now)))
            .collect();
        self.shown_headers = places
            .headers
            .iter()
            .map(|place| place.header.clone())
            .collect();
        self.leaving.clear();
        self.leaving_headers.clear();
        self.columns = places.columns;
        self.height = places.height;
        self.layout = places.layout;
        self.hold = None;
        self.anchor = None;
        self.last_tick = None;
        self.deadline = None;
        self.generation = self.generation.wrapping_add(1);
    }

    /// Gives the cards new slots and springs each from where it's drawn.
    pub(crate) fn spring_to(&mut self, places: &Places, now: Instant) {
        let was_active = self.active();
        let previous_height = self.content_height_now();
        let mut old = std::mem::take(&mut self.bodies);
        let mut moving = false;
        // Plan 0062, question 17: a slot keeps its own body, and a copy
        // with none takes one its game left behind, first with first in
        // shown order, so a game moving between sections springs rather
        // than fading. Only what's left over fades.
        let kept: std::collections::HashSet<&SlotId> = places.ids.iter().collect();
        let mut spare: Vec<(&SlotId, Rectangle)> = old
            .iter()
            .filter(|(id, _)| !kept.contains(id))
            .map(|(id, body)| (id, body.slot))
            .collect();
        spare.sort_by(|(_, a), (_, b)| {
            (a.y, a.x)
                .partial_cmp(&(b.y, b.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut spares: HashMap<String, std::collections::VecDeque<SlotId>> = HashMap::new();
        for (id, _) in spare {
            spares
                .entry(id.name().to_owned())
                .or_default()
                .push_back(id.clone());
        }
        for (index, (id, slot)) in places.ids.iter().zip(&places.slots).enumerate() {
            let delay = if was_active {
                now
            } else {
                now + stagger(index)
            };
            let start = if let Some(body) = old.remove(id) {
                Some(start_of(&body))
            } else if let Some(at) = self.leaving.iter().position(|card| &card.id == id) {
                let card = self.leaving.remove(at);
                Some((card.bounds.position(), Vector::ZERO, card.opacity))
            } else {
                spares
                    .get_mut(id.name())
                    .and_then(std::collections::VecDeque::pop_front)
                    .and_then(|copy| old.remove(&copy))
                    .map(|body| start_of(&body))
            };
            let body = body_from(start, *slot, delay);
            moving |=
                body.moving() || start.is_some_and(|(_, velocity, _)| velocity != Vector::ZERO);
            self.bodies.insert(id.clone(), body);
        }
        let mut old_headers = std::mem::take(&mut self.headers);
        for place in &places.headers {
            let key = &place.header.key;
            let start = if let Some(body) = old_headers.remove(key) {
                Some(start_of(&body))
            } else if let Some(at) = self
                .leaving_headers
                .iter()
                .position(|leaving| &leaving.header.key == key)
            {
                let leaving = self.leaving_headers.remove(at);
                Some((leaving.bounds.position(), Vector::ZERO, leaving.opacity))
            } else {
                None
            };
            let delay = if was_active { now } else { now + stagger(0) };
            let body = body_from(start, place.slot, delay);
            moving |=
                body.moving() || start.is_some_and(|(_, velocity, _)| velocity != Vector::ZERO);
            self.headers.insert(key.clone(), body);
        }
        // The labels a header left with, for drawing it while it fades.
        let labels: HashMap<SectionKey, Header> = self
            .shown_headers
            .drain(..)
            .map(|header| (header.key.clone(), header))
            .collect();
        for (key, body) in old_headers {
            if let Some(header) = labels.get(&key) {
                self.leaving_headers.push(LeavingHeader {
                    header: header.clone(),
                    bounds: Rectangle::new(body.slot.position() + body.offset(), body.slot.size()),
                    opacity: body.opacity,
                });
            }
        }
        self.shown_headers = places
            .headers
            .iter()
            .map(|place| place.header.clone())
            .collect();
        let mut left: Vec<_> = old.into_iter().collect();
        // Shown order, so the oldest cards draw first, beneath the rest.
        left.sort_by(|(_, a), (_, b)| {
            (a.slot.y, a.slot.x)
                .partial_cmp(&(b.slot.y, b.slot.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        self.leaving
            .extend(left.into_iter().map(|(id, body)| Leaving {
                id,
                bounds: Rectangle::new(body.slot.position() + body.offset(), body.slot.size()),
                layout: self.layout,
                opacity: body.opacity,
            }));
        self.hold = (!self.leaving.is_empty() || !self.leaving_headers.is_empty())
            .then_some(previous_height);
        self.columns = places.columns;
        self.height = places.height;
        self.layout = places.layout;
        self.deadline = moving.then_some(now + DURATION);
        self.last_tick = Some(now);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Gives the cards new slots without moving them from those slots: a
    /// zoom within one column count only scales the grid, and a spring in
    /// flight carries on toward the scaled slot.
    pub(crate) fn scale_to(&mut self, places: &Places) {
        for (id, slot) in places.ids.iter().zip(&places.slots) {
            if let Some(body) = self.bodies.get_mut(id) {
                body.slot = *slot;
            }
        }
        for place in &places.headers {
            if let Some(body) = self.headers.get_mut(&place.header.key) {
                body.slot = place.slot;
            }
        }
        self.shown_headers = places
            .headers
            .iter()
            .map(|place| place.header.clone())
            .collect();
        self.columns = places.columns;
        self.height = places.height;
        self.layout = places.layout;
    }

    /// Moves to `places` the way a zoom does: springs when the column count,
    /// the cards, or their text changed, and only scales otherwise.
    pub(crate) fn zoom_to(&mut self, places: &Places, now: Instant) {
        let same = places.columns == self.columns
            && places.layout.text == self.layout.text
            && places.ids.len() == self.bodies.len()
            && places.ids.iter().all(|id| self.bodies.contains_key(id))
            && places.headers.len() == self.headers.len()
            && places
                .headers
                .iter()
                .all(|place| self.headers.contains_key(&place.header.key));
        if same {
            self.scale_to(places);
        } else {
            self.spring_to(places, now);
        }
    }

    pub(crate) fn tick(&mut self, generation: u64, now: Instant) {
        if generation != self.generation || !self.active() {
            return;
        }
        let previous = self.last_tick.unwrap_or(now);
        self.last_tick = Some(now);
        let fade = now.saturating_duration_since(previous).as_secs_f32() / FADE.as_secs_f32();
        let settled = self
            .deadline
            .is_some_and(|deadline| self.reduced || now >= deadline);
        for body in self.bodies.values_mut().chain(self.headers.values_mut()) {
            if let Some(deadline) = self.deadline {
                if settled {
                    body.x.rest(0.0);
                    body.y.rest(0.0);
                } else {
                    body.x.step(0.0, previous, deadline, now);
                    body.y.step(0.0, previous, deadline, now);
                }
            }
            body.opacity = (body.opacity + fade).min(1.0);
        }
        if settled {
            self.deadline = None;
        }
        for card in &mut self.leaving {
            card.opacity -= fade;
        }
        for header in &mut self.leaving_headers {
            header.opacity -= fade;
        }
        self.leaving.retain(|card| card.opacity > 0.0);
        self.leaving_headers.retain(|header| header.opacity > 0.0);
        if self.leaving.is_empty() && self.leaving_headers.is_empty() {
            self.hold = None;
        }
        if !self.active() {
            self.last_tick = None;
        }
    }

    /// Springs are in flight or cards are fading.
    pub(crate) fn active(&self) -> bool {
        self.deadline.is_some()
            || !self.leaving.is_empty()
            || !self.leaving_headers.is_empty()
            || self
                .bodies
                .values()
                .chain(self.headers.values())
                .any(|body| body.opacity < 1.0)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// Frames only while something moves, so an idle grid asks for none.
    pub(crate) fn subscription(&self) -> iced::Subscription<crate::Message> {
        if self.active() {
            iced::window::frames()
                .with(self.generation)
                .map(|(generation, now)| crate::Message::GridTick(generation, now))
        } else {
            iced::Subscription::none()
        }
    }

    /// How far from its slot the card `id` is drawn.
    pub(crate) fn offset(&self, id: &SlotId) -> Vector {
        self.bodies.get(id).map_or(Vector::ZERO, Body::offset)
    }

    pub(crate) fn opacity(&self, id: &SlotId) -> f32 {
        self.bodies.get(id).map_or(1.0, |body| body.opacity)
    }

    pub(crate) fn leaving(&self) -> &[Leaving] {
        &self.leaving
    }

    /// How far from its row the header of `key` is drawn.
    pub(crate) fn header_offset(&self, key: &SectionKey) -> Vector {
        self.headers.get(key).map_or(Vector::ZERO, Body::offset)
    }

    pub(crate) fn header_opacity(&self, key: &SectionKey) -> f32 {
        self.headers.get(key).map_or(1.0, |body| body.opacity)
    }

    pub(crate) fn leaving_headers(&self) -> &[LeavingHeader] {
        &self.leaving_headers
    }

    /// The content height kept for cards fading out.
    pub(crate) fn hold(&self) -> Option<f32> {
        self.hold
    }

    /// Where each card in `places` is drawn now.
    pub(crate) fn shown(&self, places: &Places) -> Vec<Rectangle> {
        places
            .ids
            .iter()
            .zip(&places.slots)
            .map(|(id, slot)| *slot + self.offset(id))
            .collect()
    }

    /// Where the card at `index` in `places` is drawn now.
    pub(crate) fn drawn(&self, places: &Places, index: usize) -> Rectangle {
        places.slots[index] + self.offset(&places.ids[index])
    }

    /// The grid's drawn content height: its slots', or more while cards
    /// overshoot, fade out, or hold the height for those that did.
    pub(crate) fn content_height(&self, places: &Places) -> f32 {
        let moving = (0..places.ids.len()).map(|index| self.drawn(places, index));
        let headers = places
            .headers
            .iter()
            .map(|place| place.slot + self.header_offset(&place.header.key));
        moving
            .chain(headers)
            .chain(self.leaving.iter().map(|card| card.bounds))
            .chain(self.leaving_headers.iter().map(|header| header.bounds))
            .map(|bounds| bounds.y + bounds.height + PADDING)
            .fold(places.height, f32::max)
            .max(self.hold.unwrap_or(0.0))
    }

    /// The drawn height from the slots last given, for holding it.
    fn content_height_now(&self) -> f32 {
        self.bodies
            .values()
            .chain(self.headers.values())
            .map(|body| body.slot.y + body.offset().y + body.slot.height + PADDING)
            .chain(
                self.leaving
                    .iter()
                    .map(|card| card.bounds)
                    .chain(self.leaving_headers.iter().map(|header| header.bounds))
                    .map(|bounds| bounds.y + bounds.height + PADDING),
            )
            .fold(self.height, f32::max)
            .max(self.hold.unwrap_or(0.0))
    }
}

fn columns(width: f32, layout: GridLayout, mode: ViewLayout) -> usize {
    match mode {
        // The strip is one row, which its own widget lays out.
        ViewLayout::List | ViewLayout::Coverflow => return 1,
        ViewLayout::Grid => {}
    }
    ((width - 2.0 * PADDING + GAP) / (layout.card_width + GAP))
        .floor()
        .max(1.0) as usize
}

/// How far right every slot moves so the width the columns leave over is
/// split evenly between the two sides. Whole pixels keep the cards sharp,
/// and a single column wider than `width` gets no shift rather than a
/// negative one.
fn shift(width: f32, layout: GridLayout, mode: ViewLayout) -> f32 {
    match mode {
        // The strip centers itself in the width beside the dock.
        ViewLayout::List | ViewLayout::Coverflow => return 0.0,
        ViewLayout::Grid => {}
    }
    let columns = columns(width, layout, mode) as f32;
    let used = 2.0 * PADDING + columns * layout.card_width + (columns - 1.0) * GAP;
    ((width - used) / 2.0).floor().max(0.0)
}

/// The width beside the docked panel, which both the columns and the shift
/// are measured in.
fn available(width: f32, open: bool) -> f32 {
    width - if open { DOCK_WIDTH } else { 0.0 }
}

pub(crate) fn columns_for_viewport(
    width: f32,
    open: bool,
    layout: GridLayout,
    mode: ViewLayout,
) -> usize {
    columns(available(width, open), layout, mode)
}

pub(crate) fn shift_for_viewport(
    width: f32,
    open: bool,
    layout: GridLayout,
    mode: ViewLayout,
) -> f32 {
    shift(available(width, open), layout, mode)
}

/// Every slot's width: the poster's in the grid, and in the list a row
/// across the width beside the docked panel, inside the padding.
pub(crate) fn width_for_viewport(
    width: f32,
    open: bool,
    layout: GridLayout,
    mode: ViewLayout,
) -> f32 {
    match mode {
        ViewLayout::Grid => layout.card_width,
        ViewLayout::List => (available(width, open) - 2.0 * PADDING).max(0.0),
        // A stop is one unit of the strip; see `Places::strip`.
        ViewLayout::Coverflow => 1.0,
    }
}

/// The gap between rows of slots.
pub(crate) fn row_gap(mode: ViewLayout) -> f32 {
    match mode {
        ViewLayout::Grid => GAP,
        ViewLayout::List => ROW_GAP,
        ViewLayout::Coverflow => 0.0,
    }
}

/// The cards whose rows overlap `top..bottom`, with rows stacked the way
/// `slots` stacks them: each as tall as its tallest card.
#[cfg(test)]
pub(crate) fn cards_between(
    heights: &[f32],
    columns: usize,
    top: f32,
    bottom: f32,
) -> std::ops::Range<usize> {
    let columns = columns.max(1);
    let (mut first, mut last) = (None, 0);
    let mut y = PADDING;
    for (row, cards) in heights.chunks(columns).enumerate() {
        let height = cards.iter().copied().fold(0.0, f32::max);
        if y > bottom {
            break;
        }
        if y + height >= top {
            first.get_or_insert(row * columns);
            last = row * columns + cards.len();
        }
        y += height + GAP;
    }
    first.map_or(0..0, |first| first..last)
}

/// Each card's top in the grid and the grid's height, with rows stacked the
/// way `slots` stacks them.
#[cfg(test)]
pub(crate) fn card_tops(heights: &[f32], columns: usize) -> (Vec<f32>, f32) {
    let mut tops = Vec::with_capacity(heights.len());
    let mut y = PADDING;
    for row in heights.chunks(columns.max(1)) {
        tops.extend(std::iter::repeat_n(y, row.len()));
        y += row.iter().copied().fold(0.0, f32::max) + GAP;
    }
    let height = if heights.is_empty() {
        2.0 * PADDING
    } else {
        y - GAP + PADDING
    };
    (tops, height)
}

/// Where `arrange` put the cards and headers.
#[derive(Debug, Clone, Default, PartialEq)]
struct Arranged {
    cards: Vec<Point>,
    headers: Vec<Point>,
    /// Each card's neighbor in the next row of its section, same column.
    below: Vec<Option<usize>>,
    height: f32,
}

/// The headers' span: every column, gaps included.
fn span(width: f32, columns: usize) -> f32 {
    let columns = columns.max(1) as f32;
    columns * width + (columns - 1.0) * GAP
}

/// Each card slot's and header's top left and the content height. Cards go
/// in rows of `columns`, each slot as wide as its own size says and each
/// row as tall as its tallest, `gap` apart. A header sits before the card
/// its `breaks` entry names, in a row of its own, and the cards after it
/// start a new row. With no headers this is the flat grid.
fn arrange(sizes: &[Size], breaks: &[usize], columns: usize, shift: f32, gap: f32) -> Arranged {
    let columns = columns.max(1);
    let count = sizes.len();
    let mut arranged = Arranged {
        cards: Vec::with_capacity(count),
        headers: Vec::with_capacity(breaks.len()),
        below: Vec::with_capacity(count),
        height: 2.0 * PADDING,
    };
    let left = PADDING + shift;
    let mut y = PADDING;
    let mut placed = false;
    let lead = breaks.first().copied().unwrap_or(count).min(count);
    let sections =
        std::iter::once((false, 0..lead)).chain(breaks.iter().enumerate().map(|(index, &at)| {
            let end = breaks.get(index + 1).copied().unwrap_or(count).min(count);
            (true, at.min(end)..end)
        }));
    for (header, cards) in sections {
        if header {
            arranged.headers.push(Point::new(left, y));
            y += HEADER_HEIGHT + gap;
            placed = true;
        }
        let end = cards.end;
        for row in cards.step_by(columns) {
            let row = row..(row + columns).min(end);
            let mut x = left;
            for index in row.clone() {
                arranged.cards.push(Point::new(x, y));
                arranged
                    .below
                    .push((index + columns < end).then_some(index + columns));
                x += sizes[index].width + GAP;
            }
            y += sizes[row]
                .iter()
                .map(|size| size.height)
                .fold(0.0, f32::max)
                + gap;
            placed = true;
        }
    }
    if placed {
        arranged.height = y - gap + PADDING;
    }
    arranged
}

pub(crate) fn bounded_axis(from: f32, to: f32, progress: f32) -> f32 {
    let travel = to - from;
    if progress < 0.0 {
        from + MAX_OVERSHOOT * (travel * progress / MAX_OVERSHOOT).tanh()
    } else if progress > 1.0 {
        to + MAX_OVERSHOOT * (travel * (progress - 1.0) / MAX_OVERSHOOT).tanh()
    } else {
        from + travel * progress
    }
}

/// What the grid needs while the cards are collapsed. Cards then ignore
/// their own input, and a click on one sends `on_press` instead.
pub(crate) struct Scene<'a, Message> {
    pub(crate) collapse: &'a Collapse,
    /// Each card's poster and its opacity, drawn on its own once loose.
    pub(crate) posters: Vec<Option<(image::Handle, f32)>>,
    pub(crate) on_press: Option<Message>,
}

/// A card leaving the grid: its element, built at the geometry it left
/// with, and where it's drawn at that size.
pub(crate) struct Outgoing<'a, Message> {
    pub(crate) id: SlotId,
    pub(crate) bounds: Rectangle,
    pub(crate) card: Element<'a, Message>,
    pub(crate) details: Option<CardDetails<'a, Message>>,
}

/// A shown card: its slot, its element, and the details the grid draws
/// apart from it.
pub(crate) struct GridCard<'a, Message> {
    pub(crate) id: SlotId,
    pub(crate) card: Element<'a, Message>,
    pub(crate) details: Option<CardDetails<'a, Message>>,
}

/// A card's details, drawn apart from it in a band, and their top inside
/// the card.
pub(crate) struct CardDetails<'a, Message> {
    pub(crate) element: Element<'a, Message>,
    pub(crate) top: f32,
}

/// A shown section header: its section and its element.
pub(crate) struct GridHeader<'a, Message> {
    pub(crate) key: SectionKey,
    pub(crate) element: Element<'a, Message>,
}

/// A header leaving the grid, drawn where it was as it fades.
pub(crate) struct OutgoingHeader<'a, Message> {
    pub(crate) key: SectionKey,
    pub(crate) bounds: Rectangle,
    pub(crate) element: Element<'a, Message>,
}

/// The section headers the grid lays out among its cards: the shown ones,
/// each before the card its `breaks` entry names, and the leaving ones.
pub(crate) struct Headers<'a, Message> {
    pub(crate) shown: Vec<GridHeader<'a, Message>>,
    pub(crate) breaks: Vec<usize>,
    pub(crate) leaving: Vec<OutgoingHeader<'a, Message>>,
}

impl<Message> Default for Headers<'_, Message> {
    fn default() -> Self {
        Self {
            shown: Vec::new(),
            breaks: Vec::new(),
            leaving: Vec::new(),
        }
    }
}

/// The grid of `cards` in shown order, then `leaving` drawn beneath them,
/// with every card's details `drift` below their place. `open` picks the
/// docked panel's column count.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn grid<'a, Message: Clone + 'a>(
    cards: Vec<GridCard<'a, Message>>,
    leaving: Vec<Outgoing<'a, Message>>,
    motion: &GridMotion,
    open: bool,
    scene: Option<Scene<'a, Message>>,
    layout: GridLayout,
    mode: ViewLayout,
    drift: f32,
) -> Element<'a, Message> {
    sectioned(
        cards,
        leaving,
        Headers::default(),
        motion,
        open,
        scene,
        layout,
        mode,
        drift,
    )
}

/// `grid` with section headers among the cards.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sectioned<'a, Message: Clone + 'a>(
    cards: Vec<GridCard<'a, Message>>,
    leaving: Vec<Outgoing<'a, Message>>,
    headers: Headers<'a, Message>,
    motion: &GridMotion,
    open: bool,
    scene: Option<Scene<'a, Message>>,
    layout: GridLayout,
    mode: ViewLayout,
    drift: f32,
) -> Element<'a, Message> {
    let shown = cards.len();
    let offsets = cards.iter().map(|card| motion.offset(&card.id)).collect();
    let mut keys = Vec::with_capacity(shown + leaving.len());
    let mut elements = Vec::with_capacity(shown + leaving.len());
    let mut details = Vec::new();
    for card in cards {
        if let Some(element) = card.details {
            details.push((keys.len(), Child::Details(card.id.clone()), element));
        }
        keys.push(Child::Card(card.id));
        elements.push(card.card);
    }
    let mut outgoing = Vec::with_capacity(leaving.len());
    for card in leaving {
        if let Some(element) = card.details {
            details.push((keys.len(), Child::Details(card.id.clone()), element));
        }
        keys.push(Child::Card(card.id));
        outgoing.push(card.bounds);
        elements.push(card.card);
    }
    // Details are only ever a card's, so they index the cards alone.
    let mut details_of = vec![None; elements.len()];
    let Headers {
        shown: shown_headers,
        breaks,
        leaving: leaving_headers,
    } = headers;
    let header_offsets = shown_headers
        .iter()
        .map(|header| motion.header_offset(&header.key))
        .collect();
    let header_count = shown_headers.len();
    for header in shown_headers {
        keys.push(Child::Header(header.key));
        elements.push(header.element);
    }
    let mut outgoing_headers = Vec::with_capacity(leaving_headers.len());
    for header in leaving_headers {
        keys.push(Child::Header(header.key));
        outgoing_headers.push(header.bounds);
        elements.push(header.element);
    }
    for (index, key, details) in details {
        details_of[index] = Some((elements.len(), details.top));
        keys.push(key);
        elements.push(details.element);
    }
    Element::new(Grid {
        cards: elements,
        keys,
        shown,
        details_of,
        offsets,
        outgoing,
        headers: header_count,
        breaks,
        header_offsets,
        outgoing_headers,
        hold: motion.hold().unwrap_or(0.0),
        open,
        layout,
        mode,
        scene,
        drift,
    })
}

/// What a grid child belongs to, which its widget state follows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Child {
    Card(SlotId),
    Details(SlotId),
    Header(SectionKey),
}

struct Grid<'a, Message> {
    /// The shown cards, then the leaving ones, then the shown headers and
    /// the leaving ones, then the cards' details.
    cards: Vec<Element<'a, Message>>,
    keys: Vec<Child>,
    shown: usize,
    /// Each shown or leaving card's details child, if it has one, and
    /// their top inside the card.
    details_of: Vec<Option<(usize, f32)>>,
    offsets: Vec<Vector>,
    outgoing: Vec<Rectangle>,
    /// How many shown headers follow the leaving cards.
    headers: usize,
    /// The card each shown header sits before.
    breaks: Vec<usize>,
    header_offsets: Vec<Vector>,
    outgoing_headers: Vec<Rectangle>,
    hold: f32,
    open: bool,
    layout: GridLayout,
    mode: ViewLayout,
    scene: Option<Scene<'a, Message>>,
    drift: f32,
}

impl<Message> Grid<'_, Message> {
    /// The first header child.
    fn first_header(&self) -> usize {
        self.shown + self.outgoing.len()
    }

    /// The first details child, after every card and header.
    fn first_details(&self) -> usize {
        self.first_header() + self.headers + self.outgoing_headers.len()
    }

    /// The shown headers' children.
    fn header_range(&self) -> std::ops::Range<usize> {
        self.first_header()..self.first_header() + self.headers
    }
}

/// The card drawn below the one at `index` in a flat grid: the next row's,
/// in the same column.
#[cfg(test)]
fn below(index: usize, columns: usize, shown: usize) -> Option<usize> {
    let sizes = vec![Size::new(1.0, 1.0); shown];
    arrange(&sizes, &[], columns, 0.0, GAP)
        .below
        .get(index)
        .copied()
        .flatten()
}

/// Each slot's top left and the content height in a flat grid.
#[cfg(test)]
fn slots(sizes: &[Size], columns: usize, shift: f32, gap: f32) -> (Vec<Point>, f32) {
    let arranged = arrange(sizes, &[], columns, shift, gap);
    (arranged.cards, arranged.height)
}

/// Where a card's details may draw: across the card, from its top down to
/// the drawn top of the card below, and never past the details' own room
/// and the gap under it. They then never draw over another card while the
/// rows spring.
fn band_clip(card: Rectangle, details: Rectangle, below: Option<Rectangle>) -> Option<Rectangle> {
    let own = details.y + details.height + GAP;
    let bottom = below.map_or(own, |below| below.y.min(own));
    (bottom > card.y)
        .then(|| Rectangle::new(card.position(), Size::new(card.width, bottom - card.y)))
}

#[derive(Default)]
struct GridState {
    /// Each child's card, so a card keeps its state when the order changes.
    keys: Vec<Child>,
    width: f32,
    open: bool,
    layout: GridLayout,
    mode: ViewLayout,
    sizes: Vec<Size>,
    breaks: Vec<usize>,
    slots: Vec<Point>,
    header_slots: Vec<Point>,
    below: Vec<Option<usize>>,
    looks: Vec<Look>,
    /// The details' nodes, kept out of the grid's own so its children
    /// stay one per card.
    details: Vec<layout::Node>,
    /// Each shown or leaving card's details clip, from the last layout, in
    /// the grid's
    /// own coordinates like the nodes.
    bands: Vec<Option<Rectangle>>,
}

impl GridState {
    fn look(&self, index: usize) -> Look {
        self.looks
            .get(index)
            .copied()
            .unwrap_or(Look::Normal(Vector::ZERO))
    }
}

/// Whether `point` is over a card drawn with `look` at `bounds`. A loose
/// card only answers over its rotated poster.
fn hit(look: Look, bounds: Rectangle, point: Point, layout: GridLayout) -> bool {
    match look {
        Look::Hidden => false,
        Look::Normal(_) => bounds.contains(point),
        Look::Loose { rotation, .. } => {
            let poster = poster_bounds(bounds, layout);
            let offset = point - poster.center();
            let (sin, cos) = rotation.sin_cos();
            let x = offset.x * cos + offset.y * sin;
            let y = -offset.x * sin + offset.y * cos;
            x.abs() <= poster.width / 2.0 && y.abs() <= poster.height / 2.0
        }
    }
}

/// The poster's area inside a card's node, within its selection frame.
fn poster_bounds(card: Rectangle, layout: GridLayout) -> Rectangle {
    Rectangle::new(
        card.position() + Vector::new(FRAME_INSET / 2.0, FRAME_INSET / 2.0),
        layout.art_frame(),
    )
}

/// The poster's drawn size: its art fit inside the frame without cropping,
/// since a rotated image can't be clipped to an upright frame.
fn contain(handle: &image::Handle, frame: Rectangle) -> Rectangle {
    let size = match handle {
        image::Handle::Rgba { width, height, .. } if *width > 0 && *height > 0 => {
            let scale = (frame.width / *width as f32).min(frame.height / *height as f32);
            Size::new(*width as f32 * scale, *height as f32 * scale)
        }
        _ => frame.size(),
    };
    Rectangle::new(
        frame.center() - Vector::new(size.width / 2.0, size.height / 2.0),
        size,
    )
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Grid<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<GridState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(GridState {
            keys: self.keys.clone(),
            ..GridState::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.cards.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<GridState>();
        if state.keys != self.keys {
            // iced matches children by index; a card's hover and widget
            // state belong to its slot, wherever it moved.
            if state.keys.len() == tree.children.len() {
                let mut old: HashMap<Child, Tree> = std::mem::take(&mut state.keys)
                    .into_iter()
                    .zip(std::mem::take(&mut tree.children))
                    .collect();
                tree.children = self
                    .keys
                    .iter()
                    .zip(&self.cards)
                    .map(|(key, card)| old.remove(key).unwrap_or_else(|| Tree::new(card)))
                    .collect();
            }
            state.keys = self.keys.clone();
        }
        tree.diff_children(&self.cards);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let card_limits = limits.loose();
        let grid = self.layout;
        let mode = self.mode;
        let columns = columns_for_viewport(width, self.open, grid, mode);
        // Measured as `Places` measures them, whatever size a card's
        // element came out.
        let slot_width = width_for_viewport(width, self.open, grid, mode);
        let header_size = Size::new(span(slot_width, columns), HEADER_HEIGHT);
        let first_header = self.first_header();
        let first_leaving_header = first_header + self.headers;
        let first_details = self.first_details();
        let nodes: Vec<_> = self
            .cards
            .iter_mut()
            .zip(&mut tree.children)
            .enumerate()
            .map(|(index, (card, state))| {
                let limits = if index < self.shown || index >= first_details {
                    card_limits
                } else if index < first_header {
                    // A leaving card keeps the size it left with.
                    layout::Limits::new(Size::ZERO, self.outgoing[index - self.shown].size())
                } else if index < first_leaving_header {
                    layout::Limits::new(Size::ZERO, header_size)
                } else {
                    layout::Limits::new(
                        Size::ZERO,
                        self.outgoing_headers[index - first_leaving_header].size(),
                    )
                };
                card.as_widget_mut().layout(state, renderer, &limits)
            })
            .collect();
        let sizes: Vec<_> = nodes[..self.shown].iter().map(layout::Node::size).collect();
        let state = tree.state.downcast_mut::<GridState>();
        if state.width != width
            || state.open != self.open
            || state.layout != grid
            || state.mode != mode
            || state.sizes != sizes
            || state.breaks != self.breaks
        {
            state.width = width;
            state.open = self.open;
            state.layout = grid;
            state.mode = mode;
            state.sizes = sizes.clone();
            state.breaks = self.breaks.clone();
            let shift = shift_for_viewport(width, self.open, grid, mode);
            let measured: Vec<Size> = sizes
                .iter()
                .map(|size| Size::new(slot_width, size.height))
                .collect();
            let arranged = arrange(&measured, &self.breaks, columns, shift, row_gap(mode));
            state.slots = arranged.cards;
            state.header_slots = arranged.headers;
            state.below = arranged.below;
        }
        let mut height = (2.0 * PADDING).max(self.hold);
        let collapse = self.scene.as_ref().map(|scene| scene.collapse);
        state.looks.clear();
        let mut children: Vec<layout::Node> = nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| {
                // Details go under their cards once those are placed.
                if index >= first_details {
                    return node;
                }
                if index >= first_leaving_header {
                    let bounds = self.outgoing_headers[index - first_leaving_header];
                    height = height.max(bounds.y + bounds.height + PADDING);
                    return node.move_to(bounds.position());
                }
                if index >= first_header {
                    let header = index - first_header;
                    let Some(slot) = state.header_slots.get(header) else {
                        return node;
                    };
                    let offset = self
                        .header_offsets
                        .get(header)
                        .copied()
                        .unwrap_or(Vector::ZERO);
                    let position = *slot + offset;
                    height = height.max(position.y + HEADER_HEIGHT + PADDING);
                    return node.move_to(position);
                }
                let Some(slot) = state.slots.get(index).filter(|_| index < self.shown) else {
                    let bounds = self.outgoing[index - self.shown];
                    height = height.max(bounds.y + bounds.height + PADDING);
                    return node.move_to(bounds.position());
                };
                let offset = self.offsets.get(index).copied().unwrap_or(Vector::ZERO);
                let position = *slot + offset;
                // The content height follows the real slots only, so a
                // collapse never changes the scroll range.
                height = height.max(position.y + sizes[index].height + PADDING);
                let look = collapse.map_or(Look::Normal(Vector::ZERO), |collapse| {
                    collapse.look(index, position)
                });
                state.looks.push(look);
                node.move_to(match look {
                    Look::Normal(offset) => position + offset,
                    Look::Loose { position, .. } => position,
                    Look::Hidden => position,
                })
            })
            .collect();
        state.details = children.split_off(first_details.min(children.len()));
        state.bands = vec![None; self.details_of.len()];
        for (index, details) in self.details_of.iter().enumerate() {
            let Some((details, top)) = details.map(|(child, top)| (child - first_details, top))
            else {
                continue;
            };
            let card = children[index].bounds();
            let node = std::mem::take(&mut state.details[details]);
            state.details[details] = node.move_to(card.position() + Vector::new(0.0, top));
            // A leaving card has no card below it by index.
            if index >= self.shown {
                state.bands[index] = band_clip(card, state.details[details].bounds(), None);
                continue;
            }
            // The collapse scene's loose and hidden cards draw no details.
            if !matches!(state.look(index), Look::Normal(_)) {
                continue;
            }
            let below = state
                .below
                .get(index)
                .copied()
                .flatten()
                .filter(|below| matches!(state.look(*below), Look::Normal(_)))
                .map(|below| children[below].bounds());
            state.bands[index] = band_clip(card, state.details[details].bounds(), below);
        }
        layout::Node::with_children(Size::new(width, height), children)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        // The pseudo sweep reads the cards' details, which the grid draws
        // apart; nothing else operates on them.
        #[cfg(test)]
        let details = tree.state.downcast_ref::<GridState>().details.clone();
        operation.traverse(&mut |operation| {
            // Leaving cards are no target for focus or a scroll to them.
            self.cards[..self.shown]
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .enumerate()
                .for_each(|(index, ((card, state), layout))| {
                    if let Child::Card(slot) = &self.keys[index] {
                        operation.container(Some(&slot.widget_id()), layout.bounds());
                    }
                    card.as_widget_mut()
                        .operate(state, layout, renderer, operation);
                });
            // Headers take Tab focus, in shown order; leaving ones don't.
            let headers = self.header_range();
            self.cards[headers.clone()]
                .iter_mut()
                .zip(&mut tree.children[headers.clone()])
                .zip(layout.children().skip(headers.start))
                .for_each(|((header, state), layout)| {
                    header
                        .as_widget_mut()
                        .operate(state, layout, renderer, operation);
                });
            #[cfg(test)]
            {
                let origin = layout.position() - Point::ORIGIN;
                let first = self.first_details();
                for (index, node) in details.iter().enumerate() {
                    if let (Some(element), Some(state)) = (
                        self.cards.get_mut(first + index),
                        tree.children.get_mut(first + index),
                    ) {
                        element.as_widget_mut().operate(
                            state,
                            Layout::with_offset(origin, node),
                            renderer,
                            operation,
                        );
                    }
                }
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        mut cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(scene) = &self.scene {
            if let Event::Mouse(mouse::Event::ButtonPressed(button)) = event
                && let Some(point) = cursor.position()
                && viewport.contains(point)
            {
                let state = tree.state.downcast_ref::<GridState>();
                let over = layout
                    .children()
                    .take(self.shown)
                    .enumerate()
                    .any(|(index, layout)| {
                        hit(state.look(index), layout.bounds(), point, self.layout)
                    });
                if over {
                    if *button == mouse::Button::Left
                        && let Some(message) = &scene.on_press
                    {
                        shell.publish(message.clone());
                    }
                    shell.capture_event();
                }
            }
            return;
        }
        // Leaving cards and headers take no input. Events go topmost first,
        // as things are drawn: the cards over the headers, which a card
        // springing across one covers, so a press on it never reaches the
        // header beneath.
        for ((card, state), layout) in self.cards[..self.shown]
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .rev()
        {
            card.as_widget_mut().update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
            if shell.is_event_captured() {
                return;
            }
            if cursor.is_over(layout.bounds()) {
                cursor = cursor.levitate();
            }
        }
        let headers = self.header_range();
        for ((header, state), layout) in self.cards[headers.clone()]
            .iter_mut()
            .zip(&mut tree.children[headers.clone()])
            .zip(layout.children().skip(headers.start))
        {
            header.as_widget_mut().update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
            if shell.is_event_captured() {
                return;
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let grid = tree.state.downcast_ref::<GridState>();
        let children: Vec<_> = self
            .cards
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .collect();
        let (shown, leaving) = children.split_at(self.shown.min(children.len()));
        let first_details = self.first_details();
        let origin = layout.position() - Point::ORIGIN;
        let drift = Vector::new(0.0, self.drift);
        let draw_details = |renderer: &mut Renderer, index: usize| {
            let Some((details, _)) = self.details_of.get(index).copied().flatten() else {
                return;
            };
            let Some(clip) = grid
                .bands
                .get(index)
                .copied()
                .flatten()
                .and_then(|band| (band + origin).intersection(viewport))
            else {
                return;
            };
            let Some(node) = grid.details.get(details - first_details) else {
                return;
            };
            let element = &self.cards[details];
            let state = &tree.children[details];
            renderer.with_layer(clip, |renderer| {
                renderer.with_translation(drift, |renderer| {
                    element.as_widget().draw(
                        state,
                        renderer,
                        theme,
                        style,
                        Layout::with_offset(origin, node),
                        cursor,
                        &(clip - drift),
                    );
                });
            });
        };
        let leaving_cards = self.outgoing.len().min(leaving.len());
        for (index, ((card, state), layout)) in leaving[..leaving_cards].iter().enumerate() {
            if layout.bounds().intersects(viewport) {
                card.as_widget()
                    .draw(state, renderer, theme, style, *layout, cursor, viewport);
            }
            draw_details(renderer, self.shown + index);
        }
        // Headers draw beneath the cards, which spring across them.
        let headers = self.headers + self.outgoing_headers.len();
        for ((header, state), layout) in leaving[leaving_cards..].iter().take(headers).rev() {
            if layout.bounds().intersects(viewport) {
                header
                    .as_widget()
                    .draw(state, renderer, theme, style, *layout, cursor, viewport);
            }
        }
        for (index, ((card, state), layout)) in shown.iter().enumerate() {
            let layout = *layout;
            match grid.look(index) {
                Look::Hidden => {}
                Look::Normal(_) => {
                    if layout.bounds().intersects(viewport) {
                        card.as_widget()
                            .draw(state, renderer, theme, style, layout, cursor, viewport);
                    }
                    draw_details(renderer, index);
                }
                Look::Loose { rotation, .. } => {
                    let Some(scene) = &self.scene else { continue };
                    let Some((handle, opacity)) = scene.posters.get(index).cloned().flatten()
                    else {
                        continue;
                    };
                    let frame = poster_bounds(layout.bounds(), self.layout);
                    // Clipped only to the view, so the rotated corners show.
                    renderer.draw_image(
                        iced::advanced::image::Image::new(handle.clone())
                            .rotation(Radians(rotation))
                            .opacity(opacity),
                        contain(&handle, frame),
                        *viewport,
                    );
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.scene.is_some() {
            let state = tree.state.downcast_ref::<GridState>();
            let over = cursor.position().is_some_and(|point| {
                layout
                    .children()
                    .take(self.shown)
                    .enumerate()
                    .any(|(index, layout)| {
                        hit(state.look(index), layout.bounds(), point, self.layout)
                    })
            });
            return if over {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::default()
            };
        }
        // Topmost first, as drawn: the cards, then the headers under them. The
        // first one under the cursor answers, even with no interaction, as
        // `update` stops there too.
        let headers = self.header_range();
        self.cards[headers.clone()]
            .iter()
            .zip(&tree.children[headers.clone()])
            .zip(layout.children().skip(headers.start))
            .chain(
                self.cards[..self.shown]
                    .iter()
                    .zip(&tree.children)
                    .zip(layout.children()),
            )
            .rev()
            .find(|(_, layout)| cursor.is_over(layout.bounds()))
            .map(|((card, state), layout)| {
                card.as_widget()
                    .mouse_interaction(state, layout, cursor, viewport, renderer)
            })
            .unwrap_or_default()
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        if self.scene.is_some() {
            return None;
        }
        overlay::from_children(
            &mut self.cards[..self.shown],
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CardBounds {
    pub(crate) card: Rectangle,
    pub(crate) viewport: Rectangle,
    pub(crate) offset: Vector,
}

struct LocateCard {
    card_id: Id,
    scroll_id: Id,
    card: Option<Rectangle>,
    viewport: Option<Rectangle>,
    offset: Vector,
}

impl Operation<CardBounds> for LocateCard {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<CardBounds>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.card_id) {
            self.card = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.scroll_id) {
            self.viewport = Some(bounds);
            self.offset = translation;
        }
    }

    fn finish(&self) -> Outcome<CardBounds> {
        match (self.card, self.viewport) {
            (Some(card), Some(viewport)) => Outcome::Some(CardBounds {
                card,
                viewport,
                offset: self.offset,
            }),
            _ => Outcome::None,
        }
    }
}

pub(crate) fn locate_card(slot: &SlotId) -> Task<CardBounds> {
    locate(slot.widget_id(), Id::new(SCROLL_ID))
}

/// Finds a container and the scrollable it sits in, by their ids.
pub(crate) fn locate(card_id: Id, scroll_id: Id) -> Task<CardBounds> {
    iced::advanced::widget::operate(LocateCard {
        card_id,
        scroll_id,
        card: None,
        viewport: None,
        offset: Vector::ZERO,
    })
}

#[cfg(test)]
mod app_tests;

#[cfg(test)]
mod details_tests;

#[cfg(test)]
mod slot_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_below_is_the_next_rows_in_the_same_column() {
        assert_eq!(below(0, 5, 8), Some(5));
        assert_eq!(below(2, 5, 8), Some(7));
        assert_eq!(below(3, 5, 8), None);
        assert_eq!(below(7, 5, 8), None);
        assert_eq!(below(0, 0, 2), Some(1));
    }

    #[test]
    fn the_card_below_is_in_its_own_section_only() {
        let sizes = [Size::new(100.0, 100.0); 4];
        let flat = arrange(&sizes, &[], 3, 0.0, GAP);
        assert_eq!(flat.below, [Some(3), None, None, None]);
        let sectioned = arrange(&sizes, &[0, 1], 3, 0.0, GAP);
        assert_eq!(sectioned.below, [None, None, None, None]);
    }

    #[test]
    fn a_band_runs_from_the_card_to_the_card_below_or_its_own_room() {
        let card = Rectangle::new(Point::new(16.0, 16.0), Size::new(160.0, 280.0));
        let details = Rectangle::new(Point::new(16.0, 300.0), Size::new(160.0, 16.0));
        let own = Rectangle::new(card.position(), Size::new(160.0, 300.0 + 16.0 + GAP - 16.0));
        assert_eq!(band_clip(card, details, None), Some(own));
        // A card below springing up cuts it short, one further down doesn't.
        let rising = Rectangle::new(Point::new(30.0, 305.0), Size::new(160.0, 280.0));
        assert_eq!(
            band_clip(card, details, Some(rising)),
            Some(Rectangle::new(
                card.position(),
                Size::new(160.0, 305.0 - 16.0)
            ))
        );
        let lower = Rectangle::new(Point::new(16.0, 900.0), Size::new(160.0, 280.0));
        assert_eq!(band_clip(card, details, Some(lower)), Some(own));
        // One drawn above the card's top leaves no band at all.
        let above = Rectangle::new(Point::new(16.0, 10.0), Size::new(160.0, 280.0));
        assert_eq!(band_clip(card, details, Some(above)), None);
    }

    #[test]
    fn spring_reverses_continuously_and_settles() {
        let start = Instant::now();
        let mut motion = Sweep::default();
        motion.snap(false, 4);
        motion.retarget(true, 4, start);
        motion.tick(motion.generation(), start + Duration::from_millis(90));
        let position = motion.progress(0);
        let velocity = motion.springs[0].velocity;
        assert!(position > 0.0 && position < 1.0);
        motion.retarget(false, 4, start + Duration::from_millis(90));
        assert_eq!(motion.progress(0), position);
        assert_eq!(motion.springs[0].velocity, velocity);
        motion.tick(motion.generation(), start + Duration::from_millis(390));
        assert!(!motion.active());
        assert_eq!(motion.progress(0), 0.0);
    }

    #[test]
    fn long_slot_travel_has_small_overshoot_and_smooth_deadline() {
        let start = Instant::now();
        let mut motion = Sweep::default();
        motion.snap(false, 1);
        motion.retarget(true, 1, start);
        let generation = motion.generation();
        motion.tick(generation, start + Duration::from_millis(140));
        let point = bounded_axis(0.0, 3000.0, motion.progress(0));
        assert!((3000.0..=3008.0).contains(&point));
        motion.tick(generation, start + Duration::from_millis(299));
        let point = bounded_axis(0.0, 3000.0, motion.progress(0));
        assert!((point - 3000.0).abs() < 0.05);
        assert!(motion.springs[0].velocity.abs() < 0.1);
        motion.tick(generation, start + DURATION);
        assert_eq!(motion.progress(0), 1.0);
        assert_eq!(motion.springs[0].velocity, 0.0);
    }

    #[test]
    fn stale_ticks_cannot_move_a_retargeted_grid() {
        let start = Instant::now();
        let mut motion = Sweep::default();
        motion.snap(false, 8);
        motion.retarget(true, 8, start);
        let stale = motion.generation();
        motion.tick(stale, start + Duration::from_millis(120));
        motion.retarget(false, 8, start + Duration::from_millis(120));
        let position = motion.progress(7);
        let velocity = motion.springs[7].velocity;
        motion.tick(stale, start + Duration::from_millis(300));
        assert_eq!(motion.progress(7), position);
        assert_eq!(motion.springs[7].velocity, velocity);
        motion.tick(motion.generation(), start + Duration::from_millis(220));
        assert!(motion.progress(7) < position);
    }

    #[test]
    fn loose_cards_answer_clicks_only_over_their_rotated_poster() {
        let bounds = Rectangle::new(Point::new(100.0, 100.0), Size::new(160.0, 300.0));
        let grid = GridLayout::default();
        let poster = poster_bounds(bounds, grid);
        let corner = poster.position() + Vector::new(4.0, 4.0);
        let caption = Point::new(180.0, 380.0);
        let upright = Look::Loose {
            position: bounds.position(),
            rotation: 0.0,
        };
        let turned = Look::Loose {
            position: bounds.position(),
            rotation: std::f32::consts::FRAC_PI_4,
        };
        assert!(hit(upright, bounds, corner, grid));
        assert!(!hit(upright, bounds, caption, grid));
        assert!(!hit(turned, bounds, corner, grid));
        assert!(hit(turned, bounds, poster.center(), grid));
        assert!(hit(Look::Normal(Vector::ZERO), bounds, caption, grid));
        assert!(!hit(Look::Hidden, bounds, poster.center(), grid));
    }

    #[test]
    fn layout_scales_cards_and_posters_with_the_zoom() {
        for (zoom, width, poster, art) in [
            (60, 96.0, 144.0, Size::new(92.0, 140.0)),
            (100, 160.0, 240.0, Size::new(156.0, 236.0)),
            (200, 320.0, 480.0, Size::new(316.0, 476.0)),
        ] {
            let layout = GridLayout::new(zoom);
            assert_eq!(layout.card_width(), width, "{zoom}");
            assert_eq!(layout.poster_height(), poster, "{zoom}");
            assert_eq!(layout.art_frame(), art, "{zoom}");
        }
        assert_eq!(GridLayout::default(), GridLayout::new(100));
        // The widest art frame still fits the 320 x 480 grid decode.
        let art = GridLayout::new(ZOOM_MAX).art_frame();
        assert!(art.width <= 320.0 && art.height <= 480.0);
    }

    #[test]
    fn layout_rounds_the_width_before_the_poster() {
        // 116.8 rounds to 117, and the poster is 1.5 times that: 175.5.
        let layout = GridLayout::new(73);
        assert_eq!(layout.card_width(), 117.0);
        assert_eq!(layout.poster_height(), 176.0);
        // 219.2 rounds to 219, then 328.5 rounds up.
        let layout = GridLayout::new(137);
        assert_eq!(layout.card_width(), 219.0);
        assert_eq!(layout.poster_height(), 329.0);
        for zoom in ZOOM_MIN..=ZOOM_MAX {
            let layout = GridLayout::new(zoom);
            assert_eq!(layout.card_width().fract(), 0.0, "{zoom}");
            assert_eq!(layout.poster_height().fract(), 0.0, "{zoom}");
            assert_eq!(
                layout.poster_height(),
                (layout.card_width() * 1.5).round(),
                "{zoom}"
            );
        }
    }

    #[test]
    fn layout_clamps_zooms_outside_the_range() {
        assert_eq!(GridLayout::new(0), GridLayout::new(ZOOM_MIN));
        assert_eq!(GridLayout::new(59), GridLayout::new(ZOOM_MIN));
        assert_eq!(GridLayout::new(201), GridLayout::new(ZOOM_MAX));
        assert_eq!(GridLayout::new(u16::MAX), GridLayout::new(ZOOM_MAX));
        assert_eq!(GridLayout::new(0).card_width(), 96.0);
        assert_eq!(GridLayout::new(u16::MAX).card_width(), 320.0);
    }

    #[test]
    fn tile_titles_scale_with_the_poster_inside_their_limits() {
        assert_eq!(GridLayout::new(100).tile_title_size(), 14.0);
        assert_eq!(GridLayout::new(60).tile_title_size(), 12.0);
        assert_eq!(GridLayout::new(85).tile_title_size(), 12.0);
        assert_eq!(GridLayout::new(120).tile_title_size(), 16.8);
        assert_eq!(GridLayout::new(150).tile_title_size(), 18.0);
        assert_eq!(GridLayout::new(200).tile_title_size(), 18.0);
    }

    #[test]
    fn columns_follow_the_zoom_and_the_docked_panel() {
        let at = |zoom| GridLayout::new(zoom);
        // A column fits once the width reaches 2 * padding + n * card + (n - 1) * gap.
        for (zoom, width, closed) in [
            (100, 895.0, 4),
            (100, 896.0, 5),
            (100, 1000.0, 5),
            (60, 575.0, 4),
            (60, 576.0, 5),
            (60, 1000.0, 8),
            (200, 687.0, 1),
            (200, 688.0, 2),
            (200, 1000.0, 2),
            (200, 100.0, 1),
        ] {
            assert_eq!(
                columns_for_viewport(width, false, at(zoom), ViewLayout::Grid),
                closed,
                "{zoom}% at {width}"
            );
        }
        for (zoom, width, open) in [
            (100, 1325.0, 4),
            (100, 1326.0, 5),
            (60, 1006.0, 5),
            (200, 1118.0, 2),
            (200, 1117.0, 1),
            (100, 400.0, 1),
        ] {
            assert_eq!(
                columns_for_viewport(width, true, at(zoom), ViewLayout::Grid),
                open,
                "{zoom}% at {width} docked"
            );
        }
    }

    /// The margins left and right of a full row of `columns` cards placed
    /// with `shift` in `available`.
    fn margins(available: f32, columns: usize, shift: f32, layout: GridLayout) -> (f32, f32) {
        let sizes = vec![Size::new(layout.card_width(), 100.0); columns];
        let (points, _) = slots(&sizes, columns, shift, GAP);
        let left = points[0].x;
        let right = available - (points[columns - 1].x + layout.card_width());
        (left, right)
    }

    #[test]
    fn the_leftover_width_splits_evenly_on_both_sides() {
        // 1000 px leaves 104 at 100% (five columns), 88 at 60% (eight),
        // and 312 at 200% (two); docked, the panel's width comes off first.
        for (zoom, width, open, columns, shift) in [
            (100, 1000.0, false, 5, 52.0),
            (60, 1000.0, false, 8, 44.0),
            (200, 1000.0, false, 2, 156.0),
            (100, 1500.0, true, 5, 87.0),
            (60, 1500.0, true, 9, 23.0),
            (200, 1300.0, true, 2, 91.0),
        ] {
            let layout = GridLayout::new(zoom);
            assert_eq!(
                columns_for_viewport(width, open, layout, ViewLayout::Grid),
                columns
            );
            assert_eq!(
                shift_for_viewport(width, open, layout, ViewLayout::Grid),
                shift,
                "{zoom}% at {width}, open {open}"
            );
        }
        for zoom in [60, 100, 200] {
            let layout = GridLayout::new(zoom);
            for open in [false, true] {
                for width in (600..=2400).step_by(7).map(|width| width as f32 + 0.5) {
                    let available = width - if open { DOCK_WIDTH } else { 0.0 };
                    let columns = columns_for_viewport(width, open, layout, ViewLayout::Grid);
                    let shift = shift_for_viewport(width, open, layout, ViewLayout::Grid);
                    if available < 2.0 * PADDING + layout.card_width() {
                        assert_eq!(shift, 0.0, "{zoom}% at {width}, open {open}");
                        continue;
                    }
                    let (left, right) = margins(available, columns, shift, layout);
                    assert_eq!(shift.fract(), 0.0, "{zoom}% at {width}, open {open}");
                    assert!(left >= PADDING && right >= PADDING);
                    // Rounding down leaves the odd pixel, and any fraction,
                    // on the right.
                    assert!(
                        (0.0..2.0).contains(&(right - left)),
                        "{zoom}% at {width}, open {open}: {left} and {right}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_full_row_keeps_the_old_places() {
        // 896 px fits five 160 px cards exactly; 897 leaves one spare
        // pixel, which isn't worth moving the cards for.
        let layout = GridLayout::default();
        for width in [896.0, 897.0] {
            assert_eq!(
                shift_for_viewport(width, false, layout, ViewLayout::Grid),
                0.0,
                "{width}"
            );
            assert_eq!(
                shift_for_viewport(width + DOCK_WIDTH, true, layout, ViewLayout::Grid),
                0.0,
                "{width}"
            );
        }
        assert_eq!(
            shift_for_viewport(898.0, false, layout, ViewLayout::Grid),
            1.0
        );
        let full = Places::new(
            (0..7).map(|index| index.to_string().into()).collect(),
            &[300.0; 7],
            layout.card_width(),
            columns_for_viewport(896.0, false, layout, ViewLayout::Grid),
            shift_for_viewport(896.0, false, layout, ViewLayout::Grid),
            layout,
            ViewLayout::Grid,
        );
        let xs: Vec<f32> = full.slots.iter().map(|slot| slot.x).collect();
        assert_eq!(xs, [16.0, 192.0, 368.0, 544.0, 720.0, 16.0, 192.0]);
        // Every zoom with a whole number of columns filling the width.
        for zoom in [60, 100, 200] {
            let layout = GridLayout::new(zoom);
            for columns in 1..=6 {
                let count = columns as f32;
                let width = 2.0 * PADDING + count * layout.card_width() + (count - 1.0) * GAP;
                assert_eq!(
                    columns_for_viewport(width, false, layout, ViewLayout::Grid),
                    columns
                );
                assert_eq!(
                    shift_for_viewport(width, false, layout, ViewLayout::Grid),
                    0.0,
                    "{zoom}%"
                );
            }
        }
    }

    #[test]
    fn per_slot_widths_place_a_uniform_grid_as_before() {
        for zoom in [60, 73, 100, 137, 200] {
            let layout = GridLayout::new(zoom);
            for width in [600.0, 896.0, 1000.0, 1777.5, 2400.0] {
                for open in [false, true] {
                    let columns = columns_for_viewport(width, open, layout, ViewLayout::Grid);
                    let shift = shift_for_viewport(width, open, layout, ViewLayout::Grid);
                    let slot = width_for_viewport(width, open, layout, ViewLayout::Grid);
                    assert_eq!(slot, layout.card_width());
                    let heights: Vec<f32> = (0..13).map(|index| 200.0 + index as f32).collect();
                    let places = Places::new(
                        (0..13).map(|index| index.to_string().into()).collect(),
                        &heights,
                        slot,
                        columns,
                        shift,
                        layout,
                        ViewLayout::Grid,
                    );
                    let (tops, height) = card_tops(&heights, columns);
                    assert_eq!(places.height, height);
                    for (index, place) in places.slots.iter().enumerate() {
                        let column = (index % columns) as f32;
                        // The grid's old formula, from before widths per slot.
                        let x = PADDING + shift + column * (layout.card_width() + GAP);
                        assert_eq!(
                            (place.x, place.y, place.width, place.height),
                            (x, tops[index], layout.card_width(), heights[index]),
                            "{zoom}% at {width}, open {open}, card {index}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn slots_follow_each_slots_own_width() {
        let sizes = [
            Size::new(100.0, 40.0),
            Size::new(50.0, 60.0),
            Size::new(70.0, 40.0),
            Size::new(30.0, 10.0),
        ];
        let (points, height) = slots(&sizes, 3, 4.0, 2.0);
        let xs: Vec<f32> = points.iter().map(|point| point.x).collect();
        assert_eq!(
            xs,
            [
                PADDING + 4.0,
                PADDING + 4.0 + 100.0 + GAP,
                PADDING + 4.0 + 150.0 + 2.0 * GAP,
                PADDING + 4.0
            ]
        );
        assert_eq!(points[3].y, PADDING + 60.0 + 2.0);
        assert_eq!(height, PADDING + 60.0 + 2.0 + 10.0 + PADDING);
    }

    #[test]
    fn the_list_is_one_column_of_rows_across_the_free_width() {
        for zoom in [60, 100, 200] {
            let layout = GridLayout::new(zoom);
            for width in [0.0, 300.0, 1000.0, 2400.0] {
                for open in [false, true] {
                    let free = width - if open { DOCK_WIDTH } else { 0.0 };
                    assert_eq!(
                        columns_for_viewport(width, open, layout, ViewLayout::List),
                        1
                    );
                    assert_eq!(
                        shift_for_viewport(width, open, layout, ViewLayout::List),
                        0.0
                    );
                    assert_eq!(
                        width_for_viewport(width, open, layout, ViewLayout::List),
                        (free - 2.0 * PADDING).max(0.0),
                        "{zoom}% at {width}, open {open}"
                    );
                }
            }
        }
        assert_eq!(row_gap(ViewLayout::List), ROW_GAP);
        assert_eq!(row_gap(ViewLayout::Grid), GAP);
        let rows = Places::new(
            vec!["a".into(), "b".into(), "c".into()],
            &[56.0; 3],
            968.0,
            1,
            0.0,
            GridLayout::default(),
            ViewLayout::List,
        );
        let tops: Vec<f32> = rows.slots.iter().map(|slot| slot.y).collect();
        assert_eq!(
            tops,
            [
                PADDING,
                PADDING + 56.0 + ROW_GAP,
                PADDING + 2.0 * (56.0 + ROW_GAP)
            ]
        );
        assert!(
            rows.slots
                .iter()
                .all(|slot| slot.x == PADDING && slot.width == 968.0)
        );
        assert_eq!(rows.height, PADDING + 3.0 * 56.0 + 2.0 * ROW_GAP + PADDING);
    }

    #[test]
    fn a_narrow_or_empty_grid_never_shifts_left() {
        for zoom in [60, 100, 200] {
            let layout = GridLayout::new(zoom);
            for width in [0.0, 1.0, 50.0, 100.0, layout.card_width()] {
                for open in [false, true] {
                    assert_eq!(
                        columns_for_viewport(width, open, layout, ViewLayout::Grid),
                        1
                    );
                    assert_eq!(
                        shift_for_viewport(width, open, layout, ViewLayout::Grid),
                        0.0
                    );
                }
            }
        }
        let empty = Places::new(
            Vec::new(),
            &[],
            GridLayout::default().card_width,
            1,
            0.0,
            GridLayout::default(),
            ViewLayout::Grid,
        );
        assert!(empty.slots.is_empty());
        assert_eq!(empty.height, 2.0 * PADDING);
        // A lone column with room to spare sits in the middle.
        let layout = GridLayout::new(200);
        assert_eq!(
            columns_for_viewport(600.0, false, layout, ViewLayout::Grid),
            1
        );
        assert_eq!(
            shift_for_viewport(600.0, false, layout, ViewLayout::Grid),
            124.0
        );
        assert_eq!(margins(600.0, 1, 124.0, layout), (140.0, 140.0));
    }

    #[test]
    fn slots_and_poster_bounds_follow_the_zoom() {
        for (zoom, step) in [(60, 96.0 + GAP), (200, 320.0 + GAP)] {
            let layout = GridLayout::new(zoom);
            let card = Size::new(layout.card_width(), layout.poster_height() + 60.0);
            let (points, height) = slots(&[card; 5], 2, 0.0, GAP);
            let xs: Vec<f32> = points.iter().map(|point| point.x).collect();
            assert_eq!(
                xs,
                [PADDING, PADDING + step, PADDING, PADDING + step, PADDING]
            );
            assert_eq!(points[2].y, PADDING + card.height + GAP);
            assert_eq!(height, PADDING + 3.0 * card.height + 2.0 * GAP + PADDING);

            let bounds = Rectangle::new(points[1], card);
            let poster = poster_bounds(bounds, layout);
            assert_eq!(poster.position(), points[1] + Vector::new(2.0, 2.0));
            assert_eq!(poster.size(), layout.art_frame());
            let look = Look::Loose {
                position: bounds.position(),
                rotation: 0.0,
            };
            let inside = poster.position() + Vector::new(poster.width - 1.0, poster.height - 1.0);
            assert!(hit(look, bounds, inside, layout), "{zoom}");
            let below = Point::new(poster.center().x, poster.y + poster.height + 4.0);
            assert!(!hit(look, bounds, below, layout), "{zoom}");
        }
        // A point on a 200% poster's lower corner is outside the 60% one.
        let corner = Point::new(PADDING + 300.0, PADDING + 400.0);
        let card = Rectangle::new(Point::new(PADDING, PADDING), Size::new(320.0, 540.0));
        let look = Look::Loose {
            position: card.position(),
            rotation: 0.0,
        };
        assert!(hit(look, card, corner, GridLayout::new(200)));
        assert!(!hit(look, card, corner, GridLayout::new(60)));
    }

    #[test]
    fn fractional_zooms_round_like_whole_ones() {
        for zoom in ZOOM_MIN..=ZOOM_MAX {
            assert_eq!(GridLayout::at(f32::from(zoom)), GridLayout::new(zoom));
        }
        let between = GridLayout::at(100.4);
        assert_eq!(between.card_width(), 161.0);
        assert_eq!(between.poster_height(), 242.0);
        assert_eq!(GridLayout::at(10.0), GridLayout::new(ZOOM_MIN));
    }

    #[test]
    fn card_tops_match_the_slots() {
        let heights = [280.0, 315.0, 270.0, 300.0, 290.0];
        let sizes: Vec<Size> = heights
            .iter()
            .map(|height| Size::new(160.0, *height))
            .collect();
        let (points, height) = slots(&sizes, 2, 0.0, GAP);
        let (tops, total) = card_tops(&heights, 2);
        assert_eq!(tops, points.iter().map(|point| point.y).collect::<Vec<_>>());
        assert_eq!(total, height);
        assert_eq!(card_tops(&[], 3), (Vec::new(), 2.0 * PADDING));
    }

    #[test]
    fn slots_use_tallest_card_in_each_row() {
        let sizes = [
            Size::new(160.0, 280.0),
            Size::new(160.0, 315.0),
            Size::new(160.0, 270.0),
        ];
        let (points, height) = slots(&sizes, 2, 0.0, GAP);
        assert_eq!(points[2].y, PADDING + 315.0 + GAP);
        assert_eq!(height, PADDING + 315.0 + GAP + 270.0 + PADDING);
    }

    fn places(names: &[&str], columns: usize, layout: GridLayout) -> Places {
        let heights = vec![layout.poster_height() + 60.0; names.len()];
        Places::new(
            names.iter().map(|name| (*name).into()).collect(),
            &heights,
            layout.card_width(),
            columns,
            0.0,
            layout,
            ViewLayout::Grid,
        )
    }

    fn drawn(motion: &GridMotion, places: &Places, name: &str) -> Point {
        motion.shown(places)[places.index(&name.into()).unwrap()].position()
    }

    fn frames(motion: &GridMotion) -> usize {
        iced::advanced::subscription::into_recipes(motion.subscription()).len()
    }

    fn close(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01
    }

    #[test]
    fn a_new_order_settles_every_card_at_its_slot() {
        let layout = GridLayout::default();
        let start = Instant::now();
        let mut motion = GridMotion::default();
        let before = places(&["a", "b", "c", "d", "e"], 2, layout);
        motion.snap_to(&before);
        assert!(!motion.active());
        assert_eq!(frames(&motion), 0);
        let after = places(&["e", "d", "c", "b", "a"], 2, layout);
        motion.spring_to(&after, start);
        assert!(motion.active());
        assert_eq!(frames(&motion), 1);
        // Each card starts where it was drawn.
        for name in ["a", "b", "c", "d", "e"] {
            assert_eq!(
                drawn(&motion, &after, name),
                before.slots[before.index(&name.into()).unwrap()].position()
            );
        }
        let generation = motion.generation();
        motion.tick(generation, start + Duration::from_millis(140));
        assert!(motion.active());
        motion.tick(generation, start + DURATION);
        assert!(!motion.active());
        assert_eq!(frames(&motion), 0);
        for (id, slot) in after.ids.iter().zip(&after.slots) {
            assert_eq!(drawn(&motion, &after, id.name()), slot.position());
        }
    }

    #[test]
    fn a_retarget_mid_flight_starts_from_the_drawn_place() {
        let layout = GridLayout::default();
        let start = Instant::now();
        let mut motion = GridMotion::default();
        // The dock: three columns become two.
        motion.snap_to(&places(&["a", "b", "c", "d"], 3, layout));
        let docked = places(&["a", "b", "c", "d"], 2, layout);
        motion.spring_to(&docked, start);
        let mid = start + Duration::from_millis(90);
        motion.tick(motion.generation(), mid);
        let at = drawn(&motion, &docked, "c");
        let velocity = motion.bodies[&SlotId::from("c")].y.velocity;
        assert!(at != docked.slots[2].position());
        // A re-sort lands halfway through.
        let sorted = places(&["d", "c", "b", "a"], 2, layout);
        motion.spring_to(&sorted, mid);
        assert!(close(drawn(&motion, &sorted, "c"), at));
        assert_eq!(motion.bodies[&SlotId::from("c")].y.velocity, velocity);
        let generation = motion.generation();
        motion.tick(generation, mid + Duration::from_millis(16));
        // It carries on smoothly instead of jumping to either slot.
        let next = drawn(&motion, &sorted, "c");
        assert!((next.y - at.y).abs() < 40.0, "{at:?} to {next:?}");
        motion.tick(generation, mid + DURATION);
        assert!(!motion.active());
        assert_eq!(drawn(&motion, &sorted, "c"), sorted.slots[1].position());
    }

    #[test]
    fn a_zoom_scales_within_a_column_count_and_springs_across_one() {
        let start = Instant::now();
        let mut motion = GridMotion::default();
        let names = ["a", "b", "c", "d", "e"];
        motion.snap_to(&places(&names, 4, GridLayout::new(100)));
        let generation = motion.generation();
        // Same columns: the slots scale and nothing springs.
        let scaled = places(&names, 4, GridLayout::new(105));
        motion.zoom_to(&scaled, start);
        assert!(!motion.active());
        assert_eq!(motion.generation(), generation);
        assert_eq!(drawn(&motion, &scaled, "e"), scaled.slots[4].position());
        // Halfway through a tween the column count drops, and each card
        // springs from where the last frame drew it.
        let before = drawn(&motion, &scaled, "e");
        let fewer = places(&names, 3, GridLayout::new(110));
        motion.zoom_to(&fewer, start);
        assert!(motion.active());
        assert_ne!(motion.generation(), generation);
        assert!(close(drawn(&motion, &fewer, "e"), before));
        // Later frames scale the slots while the springs carry on.
        let later = places(&names, 3, GridLayout::new(115));
        let generation = motion.generation();
        motion.zoom_to(&later, start + Duration::from_millis(16));
        assert_eq!(motion.generation(), generation);
        assert!(motion.active());
        motion.tick(generation, start + DURATION);
        assert_eq!(drawn(&motion, &later, "e"), later.slots[4].position());
    }

    #[test]
    fn leaving_cards_fade_where_they_were_and_come_back_mid_fade() {
        let layout = GridLayout::default();
        let start = Instant::now();
        let mut motion = GridMotion::default();
        let all = places(&["a", "b", "c", "d", "e", "f"], 3, layout);
        motion.snap_to(&all);
        let b = all.slots[1];
        let fewer = places(&["a", "c"], 3, layout);
        motion.spring_to(&fewer, start);
        let leaving: Vec<_> = motion.leaving().iter().map(|card| card.id.name()).collect();
        assert_eq!(leaving, ["b", "d", "e", "f"]);
        assert_eq!(motion.leaving()[0].bounds, b);
        assert_eq!(motion.leaving()[0].opacity, 1.0);
        // The scroll height holds for the cards fading out.
        assert_eq!(motion.hold(), Some(all.height));
        assert_eq!(motion.content_height(&fewer), all.height);
        assert!(fewer.height < all.height);

        let mid = start + FADE / 2;
        motion.tick(motion.generation(), mid);
        let faded = motion.leaving()[0].opacity;
        assert!((faded - 0.5).abs() < 0.01, "{faded}");
        assert_eq!(motion.leaving()[0].bounds, b);
        // "b" comes back halfway out: it fades in from there, springing
        // from where it was drawn to its new slot.
        let back = places(&["a", "b", "c"], 3, layout);
        motion.spring_to(&back, mid);
        assert_eq!(motion.opacity(&"b".into()), faded);
        assert!(close(drawn(&motion, &back, "b"), b.position()));
        assert!(motion.leaving().iter().all(|card| card.id.name() != "b"));
        let generation = motion.generation();
        motion.tick(generation, mid + FADE / 4);
        assert!(motion.opacity(&"b".into()) > faded);
        // The other leaving cards fade on, and the height lets go with the
        // last of them.
        motion.tick(generation, mid + FADE);
        assert!(motion.leaving().is_empty());
        assert_eq!(motion.hold(), None);
        assert_eq!(motion.opacity(&"b".into()), 1.0);
        motion.tick(generation, mid + DURATION);
        assert!(!motion.active());
        assert_eq!(frames(&motion), 0);
    }

    #[test]
    fn arriving_cards_fade_in_where_they_land() {
        let layout = GridLayout::default();
        let start = Instant::now();
        let mut motion = GridMotion::default();
        motion.snap_to(&places(&["a", "c"], 3, layout));
        let more = places(&["a", "b", "c"], 3, layout);
        motion.spring_to(&more, start);
        assert_eq!(motion.opacity(&"b".into()), 0.0);
        assert_eq!(drawn(&motion, &more, "b"), more.slots[1].position());
        let generation = motion.generation();
        motion.tick(generation, start + FADE / 3);
        assert!(motion.opacity(&"b".into()) > 0.0 && motion.opacity(&"b".into()) < 1.0);
        assert_eq!(drawn(&motion, &more, "b"), more.slots[1].position());
        motion.tick(generation, start + DURATION);
        assert!(!motion.active());
        assert_eq!(motion.opacity(&"b".into()), 1.0);
    }

    #[test]
    fn a_snap_settles_everything_at_once() {
        let layout = GridLayout::default();
        let start = Instant::now();
        let mut motion = GridMotion::default();
        motion.snap_to(&places(&["a", "b", "c"], 3, layout));
        let fewer = places(&["c", "a"], 3, layout);
        motion.spring_to(&fewer, start);
        motion.anchor = Some(("a".into(), 10.0));
        let stale = motion.generation();
        motion.snap_to(&fewer);
        assert!(!motion.active());
        assert!(motion.leaving().is_empty());
        assert_eq!(motion.hold(), None);
        assert_eq!(motion.anchor, None);
        assert_eq!(motion.offset(&"c".into()), Vector::ZERO);
        motion.tick(stale, start + Duration::from_millis(50));
        assert!(!motion.active());
        assert_eq!(frames(&motion), 0);
    }

    #[test]
    fn overshoot_past_either_end_stays_within_a_few_pixels() {
        assert_eq!(bounded(-100.0, -300.0), -100.0);
        let past = bounded(50.0, -300.0);
        assert!(past > 0.0 && past <= MAX_OVERSHOOT);
        let behind = bounded(-400.0, -300.0);
        assert!((-300.0 - MAX_OVERSHOOT..-300.0).contains(&behind));
        assert!(bounded(30.0, 0.0) <= MAX_OVERSHOOT);
        // The same limits the dock's progress spring had.
        let (from, to) = (0.0, 3000.0);
        for progress in [-0.2, 0.3, 1.0, 1.1] {
            let offset = (from - to) * (1.0 - progress);
            assert!(
                (to + bounded(offset, from - to) - bounded_axis(from, to, progress)).abs() < 0.01,
                "{progress}"
            );
        }
    }
}
