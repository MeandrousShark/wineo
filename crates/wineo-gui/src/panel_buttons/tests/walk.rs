//! Random sequences of what can happen while the controller is on the
//! panel, checked against the one rule: a press does what was highlighted
//! when it was pressed, or nothing.

use std::collections::VecDeque;
use std::time::Duration;

use super::*;
use crate::app_pad::tests::focus;

/// Xorshift, so a failing walk can be run again by its seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % sides
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len())]
    }
}

/// What pressed, and what it could have meant when it did.
#[derive(Debug, Clone)]
struct Press {
    by: By,
    on_panel: bool,
    covered: bool,
    at: Option<Spot>,
    sure: bool,
    /// What a Stop or Cancel there would have done.
    asks: Option<Asks>,
    focused: Vec<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Pad,
    Key,
    /// On that button of the panel, or on what's over it.
    Click(Option<Spot>),
    /// On something of the library's.
    Library,
}

/// What presses start, stop, and cancel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct World {
    operation: Option<(String, bool)>,
    canceled: bool,
    forced: bool,
    steam: bool,
    fix_canceled: bool,
    fix_forced: bool,
    flow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    Start,
    Stop,
    Cancel,
    /// Stop or Cancel once more.
    Force,
    CancelFix,
    ForceFix,
    Install,
    Open,
}

impl World {
    fn of(app: &App) -> Self {
        Self {
            operation: app
                .operation
                .as_ref()
                .map(|op| (op.name.clone(), op.kind == OperationKind::Start)),
            canceled: app.operation.as_ref().is_some_and(|op| op.cancelled),
            forced: app
                .operation
                .as_ref()
                .is_some_and(|op| op.status == "Force stopping..."),
            steam: app.steam_request.is_some(),
            fix_canceled: app
                .checkup_change()
                .is_some_and(|change| change.token.is_canceled()),
            fix_forced: app
                .checkup_change()
                .is_some_and(|change| change.token.is_forced()),
            flow: app.flow.is_some(),
        }
    }

    fn effects(&self, after: &Self) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.operation != after.operation
            && let Some((_, start)) = &after.operation
        {
            effects.push(if *start { Effect::Start } else { Effect::Stop });
        }
        if after.forced && !self.forced {
            effects.push(Effect::Force);
        } else if after.canceled && !self.canceled {
            effects.push(Effect::Cancel);
        }
        if after.fix_forced && !self.fix_forced {
            effects.push(Effect::ForceFix);
        } else if after.fix_canceled && !self.fix_canceled {
            effects.push(Effect::CancelFix);
        }
        if after.steam && !self.steam {
            effects.push(Effect::Install);
        }
        if after.flow && !self.flow {
            effects.push(Effect::Open);
        }
        effects
    }
}

/// The buttons that do `effect`.
fn does(spot: Spot, effect: Effect) -> bool {
    match effect {
        Effect::Start => spot == Spot::Play,
        Effect::Stop => spot == Spot::Stop,
        Effect::Cancel => matches!(spot, Spot::Stop | Spot::Cancel),
        Effect::Force => matches!(spot, Spot::Stop | Spot::ForceCancel),
        Effect::CancelFix | Effect::ForceFix => spot == Spot::CheckCancel,
        Effect::Install => spot == Spot::Install,
        Effect::Open => matches!(
            spot,
            Spot::GogUpdate | Spot::EpicUpdate | Spot::GogFinish | Spot::EpicFinish
        ),
    }
}

impl Press {
    /// Whether it could mean `effect` when it was pressed.
    fn means(&self, effect: Effect) -> bool {
        let library = matches!(effect, Effect::Start | Effect::Install | Effect::Open);
        let asked_for = match effect {
            Effect::Stop => Some(Asks::Stop),
            Effect::Cancel | Effect::CancelFix => Some(Asks::Cancel),
            Effect::Force | Effect::ForceFix => Some(Asks::Force),
            _ => None,
        };
        match self.by {
            By::Click(spot) => return spot.is_none_or(|spot| does(spot, effect)),
            By::Library => return effect == Effect::Open,
            By::Pad | By::Key => {}
        }
        if self.covered {
            let on = |id: &str| self.focused.contains(&Id::from(id.to_owned()));
            return match effect {
                Effect::Stop | Effect::Cancel | Effect::Force => on(panel::HOOK_CONFIRM_ID),
                Effect::Open => on("action-menu-update") || on("action-menu-clone"),
                _ => false,
            };
        }
        if self.on_panel {
            let asked = self.by == By::Key || self.sure;
            return self.at.is_some_and(|spot| {
                let asks = matches!(
                    spot,
                    Spot::Stop | Spot::Cancel | Spot::ForceCancel | Spot::CheckCancel
                );
                does(spot, effect)
                    && (asked || !asks)
                    && (asked_for.is_none() || asked_for == self.asks)
            });
        }
        // A key presses the button Tab got to, and the controller never
        // does.
        let tabbed = self.by == By::Key
            && ALL
                .into_iter()
                .any(|spot| does(spot, effect) && self.focused.contains(&spot.id("alpha")));
        let add = effect == Effect::Open && self.focused.contains(&Id::new(crate::grid::ADD_ID));
        library || tabbed || self.by == By::Key && add
    }
}

const ALL: [Spot; 10] = [
    Spot::Play,
    Spot::Stop,
    Spot::Cancel,
    Spot::ForceCancel,
    Spot::CheckCancel,
    Spot::Install,
    Spot::GogUpdate,
    Spot::EpicUpdate,
    Spot::GogFinish,
    Spot::EpicFinish,
];

struct Walk {
    window: Window,
    dice: Dice,
    /// The presses whose answers may still be on their way.
    presses: Vec<Press>,
    /// What happened, for the message when it fails.
    log: Vec<String>,
    /// The mouse is what's in use.
    clicking: bool,
    seen: Seen,
}

/// How often a walk got to what it's there to check.
#[derive(Debug, Default)]
struct Seen {
    /// A press did something.
    effects: usize,
    /// A page or menu closed with the highlight back.
    returns: usize,
}

impl Walk {
    fn new(seed: u64) -> Self {
        let mut window = window();
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        // A Wine game's Actions menu has Snapshots, a section of its own.
        let prefix = window._home.path().join("alpha-prefix");
        edit(&mut window.app, |card| {
            card.kind = Some(CardKind::Wine);
            card.prefix = Some(prefix.clone());
        });
        // Short enough that the panel scrolls.
        window.app.window_size = Size::new(1100.0, 460.0);
        let starts = [
            Spot::Notes,
            Spot::Settings,
            Spot::Actions,
            Spot::Play,
            Spot::Stop,
        ];
        let start = dice.pick(&starts);
        if start == Spot::Stop {
            running(&mut window.app);
        }
        window.go(start);
        window.waiting = Some(VecDeque::new());
        Self {
            window,
            dice,
            presses: Vec::new(),
            log: vec![format!("seed {seed}")],
            clicking: false,
            seen: Seen::default(),
        }
    }

    /// Sends one message and checks what it did.
    fn hear(&mut self, message: Message) {
        let before = World::of(&self.window.app);
        let on = self
            .window
            .app
            .on_panel
            .as_ref()
            .map(|state| state.name.clone());
        let was_covered = self.window.app.library_covered();
        // With no panel to move on, a push is the library's.
        let pushed = matches!(
            message,
            Message::Pad(PadEvent::Pressed(..) | PadEvent::Stick(..) | PadEvent::RightStick(..))
        );
        let ends = self.clicking
            || Self::ends(&message, was_covered)
            || pushed && self.window.app.panel_card().is_none();
        let said = format!("{message:?}");
        self.window.send(message);
        let after = World::of(&self.window.app);
        for effect in before.effects(&after) {
            self.seen.effects += 1;
            assert!(
                self.presses.iter().any(|press| press.means(effect)),
                "{effect:?} came from {:#?}\n{:#?}",
                self.presses,
                self.log
            );
        }
        let app = &self.window.app;
        self.seen.returns += usize::from(was_covered && app.highlighted().is_some());
        let here = app.pad_gate_open();
        assert!(
            ends || on.is_none() || !here || app.on_panel.is_some(),
            "{said} ended it: {:#?}",
            self.log
        );
        if on.is_some() != self.window.app.on_panel.is_some() {
            assert_eq!(
                self.window.app.pads.repeat_due(),
                None,
                "still held: {:#?}",
                self.log
            );
        }
    }

    /// Whether `message` may end the highlight with the same panel still
    /// open. A press never does, nor does anything while `covered`.
    fn ends(message: &Message, covered: bool) -> bool {
        match message {
            _ if covered => false,
            Message::Pad(PadEvent::Pressed(_, raw)) => {
                matches!(raw, Raw::East | Raw::RightStick)
            }
            Message::Key(key, _, status) => {
                !presses(key) && *status == iced::event::Status::Ignored
            }
            Message::PointerMoved | Message::Select(_) | Message::Section(_) => true,
            // One pressed before moving onto the panel, which moves the
            // library once its answer is here.
            Message::KeyWithFocus(key, ..) => !presses(key),
            // A text field had the focus.
            Message::PadPanel(_, focused) => *focused,
            _ => false,
        }
    }

    /// Some of what the window owes the app, in order.
    fn answers(&mut self, most: usize) {
        for _ in 0..most {
            let Some(message) = self.window.waiting.as_mut().unwrap().pop_front() else {
                self.presses.clear();
                return;
            };
            self.hear(message);
        }
    }

    fn pressed(&mut self, by: By) {
        let focused = self.window.focused();
        let app = &self.window.app;
        let at = app.highlighted();
        // The first press may still be on its way.
        let first = |press: &Press| press.by == By::Pad && press.at == at;
        let sure = at.is_some_and(|spot| app.asks_sure(spot)) || self.presses.iter().any(first);
        let asks = at.and_then(|at| app.asks(at));
        self.presses.push(Press {
            by,
            asks,
            on_panel: app.on_panel.is_some(),
            covered: app.library_covered(),
            at,
            sure,
            focused,
        });
    }

    fn tap(&mut self, raw: Raw) {
        self.hear(Message::Pad(PadEvent::Pressed(PAD, raw)));
        self.hear(Message::Pad(PadEvent::Released(PAD, raw)));
    }

    fn key(&mut self, key: Named, modifiers: Modifiers) {
        for message in self.window.key_messages(&Key::Named(key), modifiers) {
            self.hear(message);
        }
    }

    /// A control of the page or menu over the panel that closes it or goes
    /// on to another, without starting anything outside this test.
    fn over(&mut self) -> Option<(Id, Rectangle)> {
        const SAFE: [&str; 16] = [
            "settings-back",
            "notes-cancel",
            "notes-save",
            "notes-keep",
            "notes-discard",
            "remove-cancel",
            "hook-stop-cancel",
            "hook-stop-confirm",
            "action-menu-favorite",
            "action-menu-settings",
            "action-menu-check",
            "action-menu-snapshots",
            "action-menu-remove",
            "action-menu-close",
            "panel-progress-row:none",
            "checkup-environment-alpha-back",
        ];
        let safe = SAFE.map(Id::new);
        let mut controls = self.window.laid(seen::controls);
        controls.retain(|(id, _)| safe.contains(id));
        let snapshots = Id::new("action-menu-snapshots");
        if let Some(at) = controls.iter().position(|(id, _)| *id == snapshots)
            && self.dice.roll(3) == 0
        {
            return Some(controls.swap_remove(at));
        }
        (!controls.is_empty()).then(|| controls.swap_remove(self.dice.roll(controls.len())))
    }

    /// Enter, Space, or a click on what's over the panel.
    fn use_over(&mut self) {
        let Some((id, place)) = self.over() else {
            return;
        };
        self.log.push(format!("over: {id:?}"));
        if self.dice.roll(3) == 0 {
            self.click_at(None, place.center());
            return;
        }
        self.window.run(iced::widget::operation::focus(id));
        self.pressed(By::Key);
        let key = self.dice.pick(&[Named::Enter, Named::Space]);
        self.key(key, Modifiers::empty());
    }

    fn click_at(&mut self, spot: Option<Spot>, at: Point) {
        self.click_by(By::Click(spot), at);
    }

    fn click_by(&mut self, by: By, at: Point) {
        self.pressed(by);
        self.clicking = true;
        for event in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in self.window.pointer_messages(&iced::Event::Mouse(event), at) {
                self.hear(message);
            }
        }
        self.clicking = false;
    }

    /// Add, on the library's toolbar.
    fn click_add(&mut self) {
        let add = Id::new(crate::grid::ADD_ID);
        if self.window.app.library_covered() {
            return;
        }
        let Some(found) = self.window.laid(|laid| found(laid, add)) else {
            return;
        };
        self.log.push("click Add".into());
        self.click_by(By::Library, found.bounds.center());
    }

    fn click(&mut self) {
        let shown = self
            .window
            .app
            .panel_card()
            .map(|card| self.window.app.panel_buttons(card))
            .unwrap_or_default();
        if shown.is_empty() || self.window.app.library_covered() {
            return;
        }
        let spot = shown[self.dice.roll(shown.len())].spot;
        let Some(found) = self.window.laid(|laid| found(laid, spot.id("alpha"))) else {
            return;
        };
        if !found.in_view() {
            return;
        }
        self.log.push(format!("click {spot:?}"));
        self.click_at(Some(spot), found.bounds.center());
    }

    /// Something changes that no press here did.
    fn world(&mut self) {
        let what = self.dice.roll(16);
        self.change(what);
    }

    fn change(&mut self, what: usize) {
        self.log.push(format!("world {what}"));
        let app = &mut self.window.app;
        match what {
            0 => running(app),
            1 | 2 => {
                edit(app, |card| {
                    card.state = State::Inactive;
                    card.busy = false;
                    card.busy_holder = None;
                });
                app.operation = None;
            }
            3 => {
                app.operation = None;
                running(app);
            }
            4 => app.operation = None,
            5 => over::after_hook(app),
            6 => {
                let scope = Scope::Environment("alpha".into());
                app.change = Some(checkup::Change::for_test(scope, true));
            }
            7 => app.change = None,
            8 => edit(app, |card| card.gog = gog(true)),
            9 => edit(app, |card| card.gog = None),
            10 => asking::starting(app),
            11 => asking::hooking(app),
            12 => asking::stuck(app),
            13 => {
                app.steam_request = None;
                edit(app, |card| {
                    card.steam = crate::tests::steam_card("", AppState::NotInstalled).steam;
                });
            }
            // A page closed a while ago asked for this game.
            14 => {
                let action = crate::flow::Action::Library {
                    name: Some("beta".into()),
                    launch: false,
                };
                let cards = Ok(app.cards.clone());
                let returned = Message::FlowReturned(app.flow_generation, action, cards);
                self.hear(returned);
                self.window.app.panel_motion.snap(true);
            }
            _ => edit(app, |card| card.steam = None),
        }
        let app = &mut self.window.app;
        // Without one, forcing a start looks like canceling it.
        if let Some(op) = &mut app.operation {
            op.token.get_or_insert_with(wineo_core::cancel::Token::new);
        }
        self.hear(Message::ForceStopDue);
    }

    /// Ctrl and the number of a section, which works on every page.
    fn section(&mut self, number: &str) {
        let key = Key::Character(number.into());
        for message in self
            .window
            .key_messages(&key, crate::modifiers::primary_key())
        {
            self.hear(message);
        }
    }

    fn step(&mut self) {
        const PUSHES: [(Axis, f32); 4] = [
            (Axis::X, -1.0),
            (Axis::X, 1.0),
            (Axis::Y, -1.0),
            (Axis::Y, 1.0),
        ];
        // Left alone it would wander off the panel for good.
        let app = &mut self.window.app;
        if !app.pad_gate_open() && self.dice.roll(2) == 0 {
            focus(app);
        }
        let mut cleared = false;
        if app.operation.is_some() && self.dice.roll(4) == 0 {
            app.operation = None;
            cleared = true;
        }
        // Its plan never comes back here, and Back waits for that.
        if app.flow.is_some() && self.dice.roll(2) == 0 {
            app.flow = None;
            cleared = true;
        }
        // The app only changes in an update, so a press comes after one.
        if cleared {
            self.hear(Message::ForceStopDue);
        }
        let app = &self.window.app;
        let away = app.on_panel.is_none() && !app.library_covered();
        let here = app.panel_card().is_some_and(|card| card.name == "alpha");
        let what = if away && self.dice.roll(3) > 0 {
            if here { 0 } else { 35 }
        } else {
            self.dice.roll(35)
        };
        let owed = self.window.waiting.as_ref().unwrap().len();
        self.log.push(format!(
            "{what}: at {:?}, {owed} owed",
            self.window.app.highlighted()
        ));
        // Most of what's worth checking starts with one of these pressed.
        let opens = matches!(
            self.window.app.highlighted(),
            Some(Spot::Notes | Spot::Settings | Spot::Actions | Spot::Log)
        );
        match what {
            _ if opens && self.dice.roll(3) == 0 => {
                self.pressed(By::Pad);
                self.tap(Raw::South);
            }
            // What Stop means changes while a press on it is on its way.
            _ if self.window.app.highlighted() == Some(Spot::Stop) && self.dice.roll(3) == 0 => {
                if self.dice.roll(2) == 0 {
                    self.pressed(By::Pad);
                    self.tap(Raw::South);
                } else {
                    self.pressed(By::Key);
                    self.key(Named::Enter, Modifiers::empty());
                }
                let what = self.dice.pick(&[0, 3, 5, 11, 12]);
                self.change(what);
            }
            _ if self.window.app.library_covered() && self.dice.roll(4) == 0 => {
                self.tap(Raw::East);
            }
            _ if self.window.app.library_covered() && self.dice.roll(3) > 0 => {
                // Back leaves Snapshots, and only this leaves the rest.
                if self.window.app.section != crate::sidebar::Section::Library
                    && self.dice.roll(2) == 0
                {
                    let number = self.dice.pick(&["1", "1", "2", "5"]);
                    self.section(number);
                } else {
                    self.use_over();
                }
            }
            0..=6 => {
                let (axis, value) = self.dice.pick(&PUSHES);
                // It may still be held from before.
                for axis in [Axis::X, Axis::Y] {
                    self.hear(Message::Pad(PadEvent::RightStick(PAD, axis, 0.0)));
                }
                self.hear(Message::Pad(PadEvent::RightStick(PAD, axis, value)));
                if self.dice.roll(3) > 0 {
                    self.hear(Message::Pad(PadEvent::RightStick(PAD, axis, 0.0)));
                }
            }
            7 | 8 => {
                let (axis, value) = self.dice.pick(&PUSHES);
                self.hear(Message::Pad(PadEvent::Stick(PAD, axis, value)));
                if self.dice.roll(2) > 0 {
                    self.hear(Message::Pad(PadEvent::Stick(PAD, axis, 0.0)));
                }
            }
            9 => {
                let pads = [Raw::DPadUp, Raw::DPadDown, Raw::DPadLeft, Raw::DPadRight];
                let raw = self.dice.pick(&pads);
                self.tap(raw);
            }
            10..=16 => {
                self.pressed(By::Pad);
                self.tap(Raw::South);
            }
            17 | 18 => self.tap(Raw::East),
            19 => self.tap(Raw::RightStick),
            20 | 21 => {
                self.pressed(By::Key);
                let key = self.dice.pick(&[Named::Enter, Named::Space]);
                self.key(key, Modifiers::empty());
            }
            22 => {
                let shift = self.dice.pick(&[Modifiers::empty(), Modifiers::SHIFT]);
                self.key(Named::Tab, shift);
            }
            23 => {
                let keys = [Named::Escape, Named::ArrowDown, Named::ArrowRight];
                let key = self.dice.pick(&keys);
                self.key(key, Modifiers::empty());
            }
            24 => {
                let at = Point::new(500.0, 300.0);
                let moved = iced::Event::Mouse(mouse::Event::CursorMoved { position: at });
                for message in self.window.pointer_messages(&moved, at) {
                    self.hear(message);
                }
            }
            25 => self.click(),
            26 => {
                let y = self.dice.pick(&[-200.0, 200.0]);
                seen::wheel(&mut self.window, y);
            }
            27..=29 => self.world(),
            30 => {
                let now = self.window.app.pad_now();
                self.window.app.pad_clock = Some(now + Duration::from_millis(700));
                if let Some(input) = self.window.app.pads.repeat(self.window.app.pad_now()) {
                    let task = self.window.app.pad_input(input);
                    self.window.run(task);
                }
            }
            31 => {
                let name = self.dice.pick(&["alpha", "alpha", "beta"]);
                // No card can be clicked under a page.
                if !self.window.app.library_covered() {
                    self.hear(Message::Select(name.into()));
                    self.window.app.panel_motion.snap(true);
                }
            }
            32 => {
                focus_shut(&mut self.window.app);
                if self.dice.roll(3) > 0 {
                    focus(&mut self.window.app);
                }
            }
            33 => self.click_add(),
            34 => {
                let number = self.dice.pick(&["1", "2", "5"]);
                self.section(number);
            }
            _ => {
                focus(&mut self.window.app);
                self.hear(Message::Select("alpha".into()));
                self.hear(Message::OpenCard("alpha".into()));
                self.window.app.panel_motion.snap(true);
            }
        }
        let most = self.dice.pick(&[0, 1, 2, 50, 50, 50]);
        self.answers(most);
    }
}

/// Walks once from each of `seeds`, a few at a time.
fn walk(seeds: &[u64], steps: usize) -> Vec<Seen> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (next, failed) = (&next, &Mutex::new(Vec::new()));
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let seen: Vec<Seen> = std::thread::scope(|scope| {
        let walks: Vec<_> = (0..workers.min(seeds.len()))
            .map(|_| {
                scope.spawn(move || {
                    let mut seen = Vec::new();
                    loop {
                        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(seed) = seeds.get(at) else {
                            return seen;
                        };
                        let walked = std::panic::catch_unwind(|| {
                            let mut walk = Walk::new(*seed);
                            for _ in 0..steps {
                                walk.step();
                            }
                            walk.seen
                        });
                        match walked {
                            Ok(walked) => seen.push(walked),
                            Err(_) => failed.lock().unwrap().push(*seed),
                        }
                    }
                })
            })
            .collect();
        walks
            .into_iter()
            .flat_map(|walk| walk.join().unwrap())
            .collect()
    });
    let failed = failed.lock().unwrap();
    assert!(failed.is_empty(), "these seeds failed: {failed:?}");
    seen
}

/// Between them these seeds find four things that were wrong once: the Enter
/// that closes a page ending the highlight, Snapshots ending it, a game the
/// app selected ending it, and a press doing what its button came to mean. A
/// change to how a walk goes needs new ones.
#[test]
fn no_press_ever_does_what_wasnt_highlighted() {
    let seen = walk(&[11, 15, 28], 18);
    // They really pressed things and closed pages.
    assert!(seen.iter().any(|seen| seen.effects > 0), "{seen:?}");
    assert!(seen.iter().any(|seen| seen.returns > 0), "{seen:?}");
}

/// The same from as many seeds as there's time for: `WINEO_TEST_WALK_SEEDS`
/// is one seed or a range like `1-100`, and `WINEO_TEST_WALK_STEPS` how far
/// each goes.
#[test]
#[ignore = "takes minutes; WINEO_TEST_WALK_SEEDS and WINEO_TEST_WALK_STEPS set how many"]
fn no_press_in_many_walks_does_what_wasnt_highlighted() {
    let set = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.to_owned());
    let seeds = set("WINEO_TEST_WALK_SEEDS", "1-100");
    let (from, to) = seeds.split_once('-').unwrap_or((&seeds, &seeds));
    let seeds: Vec<u64> = (from.parse().unwrap()..=to.parse().unwrap()).collect();
    let steps = set("WINEO_TEST_WALK_STEPS", "100").parse().unwrap();
    let seen = walk(&seeds, steps);
    let total = |count: fn(&Seen) -> usize| seen.iter().map(count).sum::<usize>();
    println!(
        "{} walks of {steps} steps: {} effects, {} returns",
        seen.len(),
        total(|seen| seen.effects),
        total(|seen| seen.returns)
    );
}
