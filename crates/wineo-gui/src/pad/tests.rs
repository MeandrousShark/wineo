use std::time::{Duration, Instant};

use wineo_core::library::PadButton;

use super::reader::Read;
use super::*;

fn info(name: &str, vendor: u16, product: u16) -> PadInfo {
    PadInfo {
        name: name.into(),
        vendor: Some(vendor),
        product: Some(product),
    }
}

fn xbox() -> PadInfo {
    info("Xbox Wireless Controller", 0x045e, 0x0b13)
}

fn switch_pro() -> PadInfo {
    info("Nintendo Switch Pro Controller", 0x057e, 0x2009)
}

fn steam_virtual() -> PadInfo {
    info("Steam Virtual Gamepad", 0x28de, 0x11ff)
}

fn pads(connected: &[(usize, PadInfo)]) -> Pads {
    let mut pads = Pads::default();
    for (id, info) in connected {
        pads.event(
            PadEvent::Connected(PadId::Gilrs(*id), info.clone()),
            Instant::now(),
        );
    }
    pads
}

fn press(pads: &mut Pads, id: usize, raw: Raw) -> Option<Input> {
    pads.event(PadEvent::Pressed(PadId::Gilrs(id), raw), Instant::now())
}

#[test]
fn each_pad_takes_the_labels_of_its_own_vendor() {
    let mut pads = pads(&[(0, xbox()), (1, switch_pro())]);
    // The bottom button is A on an Xbox pad and B on a Nintendo one.
    assert_eq!(
        press(&mut pads, 0, Raw::South),
        Some(Input::Button(PadButton::A, Style::Xbox))
    );
    assert_eq!(
        press(&mut pads, 1, Raw::South),
        Some(Input::Button(PadButton::B, Style::Nintendo))
    );
    assert_eq!(
        press(&mut pads, 1, Raw::East),
        Some(Input::Button(PadButton::A, Style::Nintendo))
    );
    assert_eq!(
        press(&mut pads, 0, Raw::East),
        Some(Input::Button(PadButton::B, Style::Xbox))
    );
    // X sits north on a Nintendo pad and west on an Xbox one.
    assert_eq!(
        press(&mut pads, 1, Raw::North),
        Some(Input::Button(PadButton::X, Style::Nintendo))
    );
    assert_eq!(
        press(&mut pads, 1, Raw::West),
        Some(Input::Button(PadButton::Y, Style::Nintendo))
    );
    assert_eq!(
        press(&mut pads, 0, Raw::North),
        Some(Input::Button(PadButton::Y, Style::Xbox))
    );
    assert_eq!(
        press(&mut pads, 0, Raw::West),
        Some(Input::Button(PadButton::X, Style::Xbox))
    );
}

#[test]
fn only_the_face_buttons_swap_on_a_nintendo_pad() {
    for raw in [
        Raw::LeftBumper,
        Raw::RightBumper,
        Raw::LeftTrigger,
        Raw::RightTrigger,
        Raw::Select,
        Raw::Start,
        Raw::LeftStick,
        Raw::RightStick,
    ] {
        assert_eq!(
            label(Style::Nintendo, raw),
            label(Style::Xbox, raw),
            "{raw:?}"
        );
    }
    assert_eq!(label(Style::Xbox, Raw::LeftTrigger), Some(PadButton::Lt));
    assert_eq!(label(Style::Xbox, Raw::LeftBumper), Some(PadButton::Lb));
    assert_eq!(label(Style::PlayStation, Raw::South), Some(PadButton::A));
    assert_eq!(label(Style::Xbox, Raw::DPadUp), None);
}

#[test]
fn vendors_pick_the_label_style() {
    assert_eq!(xbox().style(), Style::Xbox);
    assert_eq!(switch_pro().style(), Style::Nintendo);
    assert_eq!(
        info("DualSense Wireless Controller", 0x054c, 0x0ce6).style(),
        Style::PlayStation
    );
    let unknown = PadInfo {
        name: "Generic".into(),
        vendor: None,
        product: None,
    };
    assert_eq!(unknown.style(), Style::Xbox);
}

#[test]
fn gilrs_bumpers_and_triggers_keep_their_places() {
    // gilrs calls the bumper `LeftTrigger` and the trigger `LeftTrigger2`.
    assert_eq!(
        reader::raw(gilrs::Button::LeftTrigger),
        Some(Raw::LeftBumper)
    );
    assert_eq!(
        reader::raw(gilrs::Button::LeftTrigger2),
        Some(Raw::LeftTrigger)
    );
    assert_eq!(
        reader::raw(gilrs::Button::RightTrigger),
        Some(Raw::RightBumper)
    );
    assert_eq!(
        reader::raw(gilrs::Button::RightTrigger2),
        Some(Raw::RightTrigger)
    );
    assert_eq!(reader::raw(gilrs::Button::South), Some(Raw::South));
    assert_eq!(reader::raw(gilrs::Button::Mode), None);
}

#[test]
fn steams_virtual_pad_is_read_only_without_a_real_one() {
    let mut pads = pads(&[(0, steam_virtual())]);
    assert_eq!(
        press(&mut pads, 0, Raw::South),
        Some(Input::Button(PadButton::A, Style::Xbox))
    );
    assert_eq!(pads.names(), ["Steam Virtual Gamepad"]);

    pads.event(PadEvent::Connected(PadId::Gilrs(1), xbox()), Instant::now());
    assert_eq!(press(&mut pads, 0, Raw::South), None);
    assert_eq!(press(&mut pads, 0, Raw::DPadLeft), None);
    assert_eq!(
        pads.event(
            PadEvent::Stick(PadId::Gilrs(0), Axis::X, 1.0),
            Instant::now()
        ),
        None
    );
    assert_eq!(
        press(&mut pads, 1, Raw::South),
        Some(Input::Button(PadButton::A, Style::Xbox))
    );
    assert_eq!(pads.names(), ["Xbox Wireless Controller"]);

    pads.event(PadEvent::Disconnected(PadId::Gilrs(1)), Instant::now());
    assert!(press(&mut pads, 0, Raw::South).is_some());
}

#[test]
fn a_real_pad_arriving_stops_the_virtual_pads_repeat() {
    let mut pads = pads(&[(0, steam_virtual())]);
    assert!(press(&mut pads, 0, Raw::DPadRight).is_some());
    assert!(pads.repeat_due().is_some());
    pads.event(PadEvent::Connected(PadId::Gilrs(1), xbox()), Instant::now());
    assert_eq!(pads.repeat_due(), None);
}

#[test]
fn a_held_direction_repeats_after_a_pause_then_steadily() {
    let mut pads = pads(&[(0, xbox())]);
    let start = Instant::now();
    assert_eq!(
        pads.event(PadEvent::Pressed(PadId::Gilrs(0), Raw::DPadDown), start),
        Some(Input::Move(Direction::Down, Style::Xbox))
    );
    assert_eq!(pads.repeat_due(), Some(start + REPEAT_AFTER));
    assert_eq!(
        pads.repeat(start + REPEAT_AFTER - Duration::from_millis(1)),
        None
    );
    let first = start + REPEAT_AFTER;
    assert_eq!(
        pads.repeat(first),
        Some(Input::Move(Direction::Down, Style::Xbox))
    );
    assert_eq!(pads.repeat_due(), Some(first + REPEAT_EVERY));
    // A late wakeup repeats once, from when it came.
    let late = first + 3 * REPEAT_EVERY;
    assert!(pads.repeat(late).is_some());
    assert_eq!(pads.repeat_due(), Some(late + REPEAT_EVERY));
    pads.event(PadEvent::Released(PadId::Gilrs(0), Raw::DPadDown), late);
    assert_eq!(pads.repeat_due(), None);
    assert_eq!(pads.repeat(late + Duration::from_secs(1)), None);
}

#[test]
fn the_dpad_and_stick_share_one_repeat_clock() {
    let mut pads = pads(&[(0, xbox())]);
    let start = Instant::now();
    pads.event(PadEvent::Pressed(PadId::Gilrs(0), Raw::DPadRight), start);
    let later = start + Duration::from_millis(200);
    assert_eq!(
        pads.event(PadEvent::Stick(PadId::Gilrs(0), Axis::Y, 0.9), later),
        Some(Input::Move(Direction::Up, Style::Xbox))
    );
    // The stick took over, and its clock starts from its own press.
    assert_eq!(pads.repeat_due(), Some(later + REPEAT_AFTER));
    // Letting go of the D-pad leaves the stick's repeat.
    pads.event(PadEvent::Released(PadId::Gilrs(0), Raw::DPadRight), later);
    assert_eq!(pads.repeat_due(), Some(later + REPEAT_AFTER));
    assert_eq!(
        pads.repeat(later + REPEAT_AFTER),
        Some(Input::Move(Direction::Up, Style::Xbox))
    );
    pads.event(PadEvent::Stick(PadId::Gilrs(0), Axis::Y, 0.0), later);
    assert_eq!(pads.repeat_due(), None);

    // The same direction from both: letting go of the D-pad's leaves the
    // stick's.
    pads.event(PadEvent::Pressed(PadId::Gilrs(0), Raw::DPadRight), later);
    pads.event(PadEvent::Stick(PadId::Gilrs(0), Axis::X, 0.9), later);
    pads.event(PadEvent::Released(PadId::Gilrs(0), Raw::DPadRight), later);
    assert_eq!(pads.repeat_due(), Some(later + REPEAT_AFTER));
}

#[test]
fn the_stick_presses_at_half_and_lets_go_below_35_percent() {
    let mut pads = pads(&[(0, xbox())]);
    let now = Instant::now();
    let mut stick = |axis, value| pads.event(PadEvent::Stick(PadId::Gilrs(0), axis, value), now);
    assert_eq!(stick(Axis::X, 0.49), None);
    assert_eq!(
        stick(Axis::X, 0.5),
        Some(Input::Move(Direction::Right, Style::Xbox))
    );
    // Holding between the two thresholds keeps it pressed, with no new
    // move.
    assert_eq!(stick(Axis::X, 0.4), None);
    assert_eq!(stick(Axis::X, 0.36), None);
    assert!(pads.repeat_due().is_some());
    let mut stick = |axis, value| pads.event(PadEvent::Stick(PadId::Gilrs(0), axis, value), now);
    assert_eq!(stick(Axis::X, 0.34), None);
    assert_eq!(pads.repeat_due(), None);
    let mut stick = |axis, value| pads.event(PadEvent::Stick(PadId::Gilrs(0), axis, value), now);
    // Back above the release line but under the press line is nothing.
    assert_eq!(stick(Axis::X, 0.45), None);
    assert_eq!(
        stick(Axis::X, -0.8),
        Some(Input::Move(Direction::Left, Style::Xbox))
    );
}

#[test]
fn a_sloppy_diagonal_moves_only_along_its_dominant_axis() {
    let mut pads = pads(&[(0, xbox())]);
    let now = Instant::now();
    let mut stick = |axis, value| pads.event(PadEvent::Stick(PadId::Gilrs(0), axis, value), now);
    assert_eq!(
        stick(Axis::X, 0.7),
        Some(Input::Move(Direction::Right, Style::Xbox))
    );
    // Up past the press line, but still less than right: no section jump.
    assert_eq!(stick(Axis::Y, 0.6), None);
    assert_eq!(stick(Axis::Y, -0.65), None);
    // Down taking over counts once it's the stronger.
    assert_eq!(
        stick(Axis::Y, -0.8),
        Some(Input::Move(Direction::Down, Style::Xbox))
    );
    // Starting from rest on a diagonal picks one direction.
    let mut pads = pads_with_xbox();
    let mut stick = |axis, value| pads.event(PadEvent::Stick(PadId::Gilrs(0), axis, value), now);
    assert_eq!(
        stick(Axis::Y, 0.55),
        Some(Input::Move(Direction::Up, Style::Xbox))
    );
    assert_eq!(stick(Axis::X, 0.5), None);
}

fn pads_with_xbox() -> Pads {
    pads(&[(0, xbox())])
}

#[test]
fn a_disconnect_or_release_all_stops_the_repeat() {
    let mut pads = pads(&[(0, xbox())]);
    press(&mut pads, 0, Raw::DPadUp);
    pads.event(PadEvent::Disconnected(PadId::Gilrs(0)), Instant::now());
    assert_eq!(pads.repeat_due(), None);
    assert!(pads.names().is_empty());

    let mut pads = pads_with_xbox();
    pads.event(
        PadEvent::Stick(PadId::Gilrs(0), Axis::X, 1.0),
        Instant::now(),
    );
    pads.release_all();
    assert_eq!(pads.repeat_due(), None);
    // The stick still held counts as a new press once it moves again.
    assert_eq!(
        pads.event(
            PadEvent::Stick(PadId::Gilrs(0), Axis::X, 0.95),
            Instant::now()
        ),
        Some(Input::Move(Direction::Right, Style::Xbox))
    );
}

fn right_stick(pads: &mut Pads, axis: Axis, value: f32, now: Instant) -> Option<Input> {
    pads.event(PadEvent::RightStick(PadId::Gilrs(0), axis, value), now)
}

#[test]
fn the_right_stick_is_its_own_input_with_its_own_repeats() {
    let mut pads = pads(&[(0, switch_pro())]);
    let start = Instant::now();
    assert_eq!(right_stick(&mut pads, Axis::Y, -0.49, start), None);
    let down = Some(Input::Right(Direction::Down, Style::Nintendo));
    assert_eq!(right_stick(&mut pads, Axis::Y, -0.5, start), down);
    assert_eq!(pads.recent_style(), Style::Nintendo);
    assert_eq!(right_stick(&mut pads, Axis::Y, -0.9, start), None);
    assert_eq!(pads.repeat(start + REPEAT_AFTER), down);
    assert_eq!(right_stick(&mut pads, Axis::Y, -0.34, start), None);
    assert_eq!(pads.repeat_due(), None);
}

#[test]
fn the_two_sticks_hold_the_same_way_apart() {
    let mut pads = pads_with_xbox();
    let now = Instant::now();
    let left = |value| PadEvent::Stick(PadId::Gilrs(0), Axis::X, value);
    pads.event(left(1.0), now);
    let right = Some(Input::Right(Direction::Right, Style::Xbox));
    assert_eq!(right_stick(&mut pads, Axis::X, 1.0, now), right);
    // The left one letting go leaves the right one's repeat.
    pads.event(left(0.0), now);
    assert_eq!(pads.repeat(now + REPEAT_AFTER), right);
    // And the other way round.
    pads.event(left(1.0), now);
    assert_eq!(right_stick(&mut pads, Axis::X, 0.0, now), None);
    assert_eq!(
        pads.repeat(now + REPEAT_AFTER),
        Some(Input::Move(Direction::Right, Style::Xbox))
    );
}

#[test]
fn a_disconnect_or_release_all_lets_go_of_the_right_stick() {
    let mut pads = pads_with_xbox();
    let now = Instant::now();
    let up = Some(Input::Right(Direction::Up, Style::Xbox));
    assert_eq!(right_stick(&mut pads, Axis::Y, 1.0, now), up);
    pads.release_all();
    assert_eq!(pads.repeat_due(), None);
    // Still held, it counts as a new press once it moves again.
    assert_eq!(right_stick(&mut pads, Axis::Y, 0.95, now), up);
    pads.event(PadEvent::Disconnected(PadId::Gilrs(0)), now);
    assert_eq!(pads.repeat_due(), None);
    // Back again, nothing of the old push is left.
    pads.event(PadEvent::Connected(PadId::Gilrs(0), xbox()), now);
    assert_eq!(right_stick(&mut pads, Axis::Y, 0.9, now), up);
}

/// Made-up time for the pump: it moves only when a read says it took a
/// while or the pump sleeps, so nothing here really waits.
#[derive(Clone)]
struct FakeClock(std::rc::Rc<std::cell::Cell<Instant>>);

impl FakeClock {
    fn new() -> Self {
        Self(std::rc::Rc::new(std::cell::Cell::new(Instant::now())))
    }

    fn advance(&self, duration: Duration) {
        self.0.set(self.0.get() + duration);
    }
}

impl reader::Clock for FakeClock {
    fn now(&self) -> Instant {
        self.0.get()
    }

    fn sleep(&self, duration: Duration) {
        self.advance(duration);
    }
}

/// A made-up source: each read takes its next entry, and the reads are
/// counted.
struct Fake {
    reads: std::rc::Rc<std::cell::Cell<usize>>,
    next: Box<dyn FnMut(usize) -> reader::Read>,
}

impl reader::Source for Fake {
    fn next(&mut self) -> reader::Read {
        let read = self.reads.get();
        self.reads.set(read + 1);
        (self.next)(read)
    }
}

fn fake(next: impl FnMut(usize) -> reader::Read + 'static) -> Fake {
    Fake {
        reads: std::rc::Rc::default(),
        next: Box::new(next),
    }
}

#[test]
fn a_none_between_events_reads_on_at_once_and_the_pump_stops_with_the_app() {
    // Quick empty reads between events never add up to a back-off, as long as
    // an event comes between: ten here, but never more than five in a row.
    let mut events = vec![Read::Event(PadEvent::Pressed(
        PadId::Gilrs(0),
        Raw::DPadRight,
    ))];
    events.extend([
        Read::Nothing,
        Read::Nothing,
        Read::Nothing,
        Read::Nothing,
        Read::Nothing,
    ]);
    events.push(Read::Event(PadEvent::Released(
        PadId::Gilrs(0),
        Raw::DPadRight,
    )));
    events.extend([
        Read::Nothing,
        Read::Nothing,
        Read::Nothing,
        Read::Nothing,
        Read::Nothing,
    ]);
    events.push(Read::Event(PadEvent::Disconnected(PadId::Gilrs(0))));
    events.push(Read::Event(PadEvent::Connected(PadId::Gilrs(1), xbox())));
    let clock = FakeClock::new();
    let start = reader::Clock::now(&clock);
    let sent = std::cell::RefCell::new(Vec::new());
    reader::pump(
        fake(move |read| events[read].clone()),
        reader::RETRY_AFTER,
        &clock,
        |event| {
            sent.borrow_mut().push((event, reader::Clock::now(&clock)));
            sent.borrow().len() < 3
        },
    );
    let sent = sent.into_inner();
    // The tap's release comes with no wait at all, as gilrs says nothing
    // after every drained batch, so no repeat can fire in between.
    assert_eq!(sent[1].1, sent[0].1);
    assert_eq!(reader::Clock::now(&clock), start);
    // It stops once the app is gone, leaving the rest unread.
    assert_eq!(
        sent.into_iter().map(|(event, _)| event).collect::<Vec<_>>(),
        [
            PadEvent::Pressed(PadId::Gilrs(0), Raw::DPadRight),
            PadEvent::Released(PadId::Gilrs(0), Raw::DPadRight),
            PadEvent::Disconnected(PadId::Gilrs(0)),
        ]
    );
}

#[test]
fn reads_that_keep_failing_back_off() {
    let retry = reader::RETRY_AFTER;
    let window = Duration::from_millis(300);
    let clock = FakeClock::new();
    let start = reader::Clock::now(&clock);
    let time = clock.clone();
    // Says nothing at once until the window has passed, or after so many reads
    // that it was spinning, so a broken back-off ends too.
    let source = fake(move |read| {
        let passed = reader::Clock::now(&time).saturating_duration_since(start);
        if passed >= window || read >= 10_000 {
            Read::Event(PadEvent::Disconnected(PadId::Gilrs(0)))
        } else {
            Read::Nothing
        }
    });
    let reads = source.reads.clone();
    reader::pump(source, retry, &clock, |_| false);
    // The quick ones, then one per retry until the window is over, and
    // the read that ends it.
    let expected = 8 + (window.as_millis() / retry.as_millis()) as usize + 1;
    assert_eq!(reads.get(), expected);
}

#[test]
fn a_press_after_dropped_axis_events_waits_at_most_one_short_retry() {
    // A thumb resting on the stick: gilrs's filters drop each axis event
    // and the read comes back empty, 1 ms apart, far more than the quick
    // count allows. The press read after them is sent within one retry.
    let clock = FakeClock::new();
    let start = reader::Clock::now(&clock);
    let ready = start + Duration::from_millis(40);
    let time = clock.clone();
    let read_at = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen = read_at.clone();
    let source = fake(move |_| {
        let now = reader::Clock::now(&time);
        if now >= ready {
            seen.set(Some(now));
            Read::Event(PadEvent::Pressed(PadId::Gilrs(0), Raw::South))
        } else {
            time.advance(Duration::from_millis(1));
            Read::Nothing
        }
    });
    let sent = std::cell::Cell::new(None);
    reader::pump(source, reader::RETRY_AFTER, &clock, |event| {
        assert_eq!(event, PadEvent::Pressed(PadId::Gilrs(0), Raw::South));
        sent.set(Some(reader::Clock::now(&clock)));
        false
    });
    // At most 10 ms late, a literal so a longer retry fails here.
    let bound = Duration::from_millis(10);
    let late = sent.get().unwrap() - ready;
    assert!(late <= bound, "{late:?}");
    assert!(read_at.get().unwrap() - ready <= bound);
}

#[test]
fn a_slow_none_is_a_read_that_waited_and_never_backs_off() {
    // Each empty read comes after a wait, as after a hotplug that isn't a pad:
    // none of them count toward backing off, so the pump never sleeps.
    let clock = FakeClock::new();
    let start = reader::Clock::now(&clock);
    let time = clock.clone();
    let source = fake(move |read| {
        if read < 12 {
            time.advance(Duration::from_millis(60));
            Read::Nothing
        } else {
            Read::Event(PadEvent::Disconnected(PadId::Gilrs(0)))
        }
    });
    reader::pump(source, Duration::from_secs(5), &clock, |_| false);
    assert_eq!(
        reader::Clock::now(&clock).saturating_duration_since(start),
        Duration::from_millis(12 * 60)
    );
}

#[test]
fn events_nothing_reads_show_the_device_works() {
    // A right-stick sweep: each event nothing reads is followed by gilrs's
    // drain read, ten times over, then the tap's release. That's more
    // empty reads than the back-off allows in a row, but each has an event
    // before it, so no fake time passes.
    let mut reads = vec![Read::Event(PadEvent::Pressed(PadId::Gilrs(0), Raw::South))];
    for _ in 0..10 {
        reads.extend([Read::Ignored, Read::Nothing]);
    }
    reads.push(Read::Event(PadEvent::Released(PadId::Gilrs(0), Raw::South)));
    let clock = FakeClock::new();
    let start = reader::Clock::now(&clock);
    let sent = std::cell::RefCell::new(Vec::new());
    reader::pump(
        fake(move |read| reads[read].clone()),
        reader::RETRY_AFTER,
        &clock,
        |event| {
            sent.borrow_mut().push(event);
            sent.borrow().len() < 2
        },
    );
    assert_eq!(
        sent.into_inner(),
        [
            PadEvent::Pressed(PadId::Gilrs(0), Raw::South),
            PadEvent::Released(PadId::Gilrs(0), Raw::South)
        ]
    );
    assert_eq!(reader::Clock::now(&clock), start);
}

const PORT1: PadId = PadId::Adapter(0);

fn connect_port(pads: &mut Pads, port: u8) {
    pads.event(
        PadEvent::Connected(PadId::Adapter(port), adapter::port_info(usize::from(port))),
        Instant::now(),
    );
}

#[test]
fn a_gamecube_pad_and_a_gamepad_each_keep_their_own_labels() {
    let mut pads = pads(&[(0, xbox())]);
    connect_port(&mut pads, 0);
    assert_eq!(
        pads.names(),
        ["Xbox Wireless Controller", "GameCube controller (port 1)"]
    );
    // Both sides number from zero, and neither shadows the other.
    assert_eq!(
        pads.event(PadEvent::Pressed(PORT1, Raw::South), Instant::now()),
        Some(Input::Button(PadButton::A, Style::GameCube))
    );
    assert_eq!(
        press(&mut pads, 0, Raw::South),
        Some(Input::Button(PadButton::A, Style::Xbox))
    );
    pads.event(PadEvent::Disconnected(PORT1), Instant::now());
    assert_eq!(pads.names(), ["Xbox Wireless Controller"]);
}

#[test]
fn an_adapter_pad_is_gamecube_by_its_id_never_by_its_nintendo_vendor() {
    let info = adapter::port_info(0);
    assert_eq!(info.vendor, Some(NINTENDO));
    let mut pads = Pads::default();
    pads.event(PadEvent::Connected(PORT1, info), Instant::now());
    assert_eq!(pads.recent_style(), Style::GameCube);
    // East is B, not the Nintendo swap's A, which would make A go back.
    assert_eq!(
        pads.event(PadEvent::Pressed(PORT1, Raw::East), Instant::now()),
        Some(Input::Button(PadButton::B, Style::GameCube))
    );
    assert_eq!(
        pads.event(PadEvent::Pressed(PORT1, Raw::South), Instant::now()),
        Some(Input::Button(PadButton::A, Style::GameCube))
    );
}

#[test]
fn steams_virtual_pad_is_left_out_beside_adapter_pads() {
    let mut pads = pads(&[(0, steam_virtual())]);
    connect_port(&mut pads, 1);
    assert_eq!(pads.names(), ["GameCube controller (port 2)"]);
    assert_eq!(press(&mut pads, 0, Raw::South), None);
    // The adapter let go: the virtual pad is read again.
    pads.event(PadEvent::Disconnected(PadId::Adapter(1)), Instant::now());
    assert!(press(&mut pads, 0, Raw::South).is_some());
}

#[test]
fn a_stick_move_sets_the_last_style_like_a_press() {
    let mut pads = pads(&[(0, xbox())]);
    connect_port(&mut pads, 0);
    press(&mut pads, 0, Raw::South);
    assert_eq!(pads.recent_style(), Style::Xbox);
    // Jitter that moves nothing names no pad.
    pads.event(PadEvent::Stick(PORT1, Axis::X, 0.1), Instant::now());
    assert_eq!(pads.recent_style(), Style::Xbox);
    assert_eq!(
        pads.event(PadEvent::Stick(PORT1, Axis::X, 0.9), Instant::now()),
        Some(Input::Move(Direction::Right, Style::GameCube))
    );
    assert_eq!(pads.recent_style(), Style::GameCube);
}

#[test]
fn dropping_the_adapter_disconnects_only_its_pads() {
    let mut pads = pads(&[(0, xbox())]);
    connect_port(&mut pads, 0);
    connect_port(&mut pads, 3);
    pads.event(PadEvent::Pressed(PORT1, Raw::DPadUp), Instant::now());
    assert!(pads.repeat_due().is_some());
    assert!(pads.drop_adapter());
    assert_eq!(pads.names(), ["Xbox Wireless Controller"]);
    assert_eq!(pads.repeat_due(), None);
    assert!(!pads.drop_adapter());
}

#[test]
fn a_parked_port_keeps_its_look_without_being_read() {
    let mut pads = pads(&[]);
    connect_port(&mut pads, 0);
    pads.event(PadEvent::Pressed(PORT1, Raw::DPadUp), Instant::now());
    assert!(pads.repeat_due().is_some());
    assert!(pads.park(PORT1));
    assert_eq!(pads.repeat_due(), None);
    assert!(pads.names().is_empty());
    assert!(pads.here(PORT1));
    assert_eq!(pads.shown_style(), Some(Style::GameCube));
    // Parked already, it isn't connected to park.
    assert!(!pads.park(PORT1));

    // It outlasts another pad coming and going.
    pads.event(PadEvent::Connected(PadId::Gilrs(0), xbox()), Instant::now());
    press(&mut pads, 0, Raw::South);
    pads.event(PadEvent::Disconnected(PadId::Gilrs(0)), Instant::now());
    assert_eq!(pads.shown_style(), Some(Style::GameCube));

    // Its own disconnect says it left, and so does dropping the adapter.
    pads.event(PadEvent::Disconnected(PORT1), Instant::now());
    assert!(!pads.here(PORT1));
    assert_eq!(pads.shown_style(), None);
    connect_port(&mut pads, 0);
    assert!(pads.park(PORT1));
    assert!(pads.drop_adapter());
    assert_eq!(pads.shown_style(), None);

    // Reconnected, it's an ordinary pad again.
    connect_port(&mut pads, 0);
    assert!(pads.park(PORT1));
    connect_port(&mut pads, 0);
    assert!(pads.parked.is_empty());
}

#[test]
fn a_busy_adapter_puts_a_read_pad_before_a_parked_port() {
    let mut pads = pads(&[(0, xbox())]);
    connect_port(&mut pads, 0);
    pads.event(PadEvent::Pressed(PORT1, Raw::South), Instant::now());
    assert!(pads.park(PORT1));
    assert_eq!(pads.shown_style(), Some(Style::GameCube));
    // The bar's answer never names the port.
    assert_eq!(pads.read_style(), Some(Style::Xbox));
    assert!(pads.set_adapter_busy(true));
    assert!(!pads.set_adapter_busy(true));
    assert_eq!(pads.shown_style(), Some(Style::Xbox));
    // With nothing read, the port is what there is.
    pads.event(PadEvent::Disconnected(PadId::Gilrs(0)), Instant::now());
    assert_eq!(pads.shown_style(), Some(Style::GameCube));
    assert_eq!(pads.read_style(), None);
    assert!(pads.set_adapter_busy(false));
}

#[test]
fn a_gamecube_pad_lacks_only_the_stick_clicks() {
    for button in PadButton::ALL {
        let lacks = matches!(button, PadButton::Ls | PadButton::Rs);
        assert_eq!(Style::GameCube.has(button), !lacks, "{button:?}");
        for style in [Style::Xbox, Style::PlayStation, Style::Nintendo] {
            assert!(style.has(button), "{style:?} {button:?}");
        }
    }
}

#[test]
fn gamecube_glyphs_are_its_own_words() {
    use glyph::{Glyph, glyph};
    let word = |button| match glyph(Style::GameCube, button) {
        Glyph::Label { text, .. } => text,
        Glyph::Face { .. } => "face",
    };
    assert_eq!(word(PadButton::Lb), "L");
    assert_eq!(word(PadButton::Rb), "R");
    assert_eq!(word(PadButton::View), "Z");
    assert_eq!(word(PadButton::Start), "Start");
    assert_eq!(word(PadButton::Lt), "C left");
    assert_eq!(word(PadButton::Rt), "C right");
    // The stick clicks it lacks fall through to the generic words.
    assert_eq!(word(PadButton::Ls), "LS");
    assert_eq!(word(PadButton::Rs), "RS");
    // A, B, X, and Y are its own green, red, and grey buttons.
    for button in [PadButton::A, PadButton::B, PadButton::X, PadButton::Y] {
        assert_eq!(word(button), "face", "{button:?}");
        assert_ne!(
            glyph(Style::GameCube, button),
            glyph(Style::Xbox, button),
            "{button:?}"
        );
    }
}

#[test]
fn a_row_shows_the_button_pressed_under_every_type_and_swap() {
    use wineo_core::library::{Input as Settings, PadType};
    let styles = [
        Style::Xbox,
        Style::PlayStation,
        Style::Nintendo,
        Style::GameCube,
    ];
    for pad_type in std::iter::once(None).chain(PadType::ALL.map(Some)) {
        for nintendo_swap_ab in [false, true] {
            let settings = Settings {
                pad_type,
                nintendo_swap_ab,
                ..Settings::default()
            };
            for detected in styles {
                for button in PadButton::ALL {
                    let stored = bound(&settings, button, detected);
                    let shown = drawn(&settings, stored, detected);
                    let expected = (
                        kind(&settings, detected),
                        printed(&settings, button, detected),
                    );
                    assert_eq!(
                        shown, expected,
                        "{pad_type:?} {nintendo_swap_ab} {detected:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_chosen_type_reads_the_face_buttons_as_that_make_prints_them() {
    use wineo_core::library::{Input as Settings, PadType};
    let typed = |pad_type| Settings {
        pad_type: Some(pad_type),
        ..Settings::default()
    };
    let nintendo = typed(PadType::Nintendo);
    // An 8BitDo pad that says it's an Xbox one.
    for (read, printed_there) in [
        (PadButton::A, PadButton::B),
        (PadButton::B, PadButton::A),
        (PadButton::X, PadButton::Y),
        (PadButton::Y, PadButton::X),
        (PadButton::Lb, PadButton::Lb),
    ] {
        assert_eq!(printed(&nintendo, read, Style::Xbox), printed_there);
        assert_eq!(printed(&nintendo, read, Style::Nintendo), read);
        // And back for a Nintendo pad taken for an Xbox one.
        let xbox = typed(PadType::Xbox);
        assert_eq!(printed(&xbox, read, Style::Nintendo), printed_there);
        assert_eq!(printed(&xbox, read, Style::PlayStation), read);
        assert_eq!(printed(&nintendo, read, Style::GameCube), read);
    }
    assert_eq!(kind(&nintendo, Style::GameCube), Style::GameCube);
    assert_eq!(kind(&nintendo, Style::PlayStation), Style::Nintendo);
    assert_eq!(
        kind(&Settings::default(), Style::PlayStation),
        Style::PlayStation
    );
}
