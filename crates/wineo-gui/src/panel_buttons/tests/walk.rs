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
    focused: Vec<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Pad,
    Key,
    /// On that button of the panel, or on what's over it.
    Click(Option<Spot>),
}

/// What presses start, stop, and cancel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct World {
    operation: Option<(String, bool)>,
    canceled: bool,
    steam: bool,
    fix_canceled: bool,
    flow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    Start,
    Stop,
    Cancel,
    CancelFix,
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
            steam: app.steam_request.is_some(),
            fix_canceled: app
                .checkup_change()
                .is_some_and(|change| change.token.is_canceled()),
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
        if after.canceled && !self.canceled {
            effects.push(Effect::Cancel);
        }
        if after.fix_canceled && !self.fix_canceled {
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
        Effect::Cancel => matches!(spot, Spot::Stop | Spot::Cancel | Spot::ForceCancel),
        Effect::CancelFix => spot == Spot::CheckCancel,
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
        if let By::Click(spot) = self.by {
            return spot.is_none_or(|spot| does(spot, effect));
        }
        if self.covered {
            let on = |id: &str| self.focused.contains(&Id::from(id.to_owned()));
            return match effect {
                Effect::Stop | Effect::Cancel => on(panel::HOOK_CONFIRM_ID),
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
                does(spot, effect) && (asked || !asks)
            });
        }
        // A key presses the button Tab got to, and the controller never
        // does.
        let tabbed = self.by == By::Key
            && ALL
                .into_iter()
                .any(|spot| does(spot, effect) && self.focused.contains(&spot.id("alpha")));
        library || tabbed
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
        // Short enough that the panel scrolls.
        window.app.window_size = Size::new(1100.0, 460.0);
        window.go(dice.pick(&[Spot::Notes, Spot::Settings, Spot::Actions, Spot::Play]));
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
        let was_covered = self.window.app.library_overlay_open();
        let ends = self.clicking || Self::ends(&message);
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
        let here =
            app.pad_gate_open() && app.panel_card().map(|card| card.name.as_str()) == on.as_deref();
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
    /// there. A press never does.
    fn ends(message: &Message) -> bool {
        match message {
            Message::Pad(PadEvent::Pressed(_, raw)) => {
                matches!(raw, Raw::East | Raw::RightStick)
            }
            Message::Key(key, ..) => !presses(key),
            Message::PointerMoved | Message::OpenCard(_) => true,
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
        self.presses.push(Press {
            by,
            on_panel: app.on_panel.is_some(),
            covered: app.library_overlay_open(),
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
        const SAFE: [&str; 15] = [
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
            "action-menu-remove",
            "action-menu-close",
            "panel-progress-row:none",
            "checkup-environment-alpha-back",
        ];
        let safe = SAFE.map(Id::new);
        let mut controls = self.window.laid(seen::controls);
        controls.retain(|(id, _)| safe.contains(id));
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
        self.pressed(By::Click(spot));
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

    fn click(&mut self) {
        let shown = self
            .window
            .app
            .panel_card()
            .map(|card| self.window.app.panel_buttons(card))
            .unwrap_or_default();
        if shown.is_empty() || self.window.app.library_overlay_open() {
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
        let what = self.dice.roll(12);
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
            10 => {
                app.steam_request = None;
                edit(app, |card| {
                    card.steam = crate::tests::steam_card("", AppState::NotInstalled).steam;
                });
            }
            _ => edit(app, |card| card.steam = None),
        }
        self.hear(Message::ForceStopDue);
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
        if app.operation.is_some() && self.dice.roll(4) == 0 {
            app.operation = None;
        }
        // Its plan never comes back here, and Back waits for that.
        if app.flow.is_some() && self.dice.roll(2) == 0 {
            app.flow = None;
        }
        let away = app.on_panel.is_none() && !app.library_overlay_open();
        let here = app.panel_card().is_some_and(|card| card.name == "alpha");
        let what = if away && self.dice.roll(3) > 0 {
            if here { 0 } else { 33 }
        } else {
            self.dice.roll(33)
        };
        let owed = self.window.waiting.as_ref().unwrap().len();
        self.log.push(format!(
            "{what}: at {:?}, {owed} owed",
            self.window.app.highlighted()
        ));
        match what {
            _ if self.window.app.library_overlay_open() && self.dice.roll(3) > 0 => {
                self.use_over();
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
                self.hear(Message::OpenCard(name.into()));
                self.window.app.panel_motion.snap(true);
            }
            32 => {
                focus_shut(&mut self.window.app);
                if self.dice.roll(3) > 0 {
                    focus(&mut self.window.app);
                }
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

/// Each walk starts on alpha's panel. `WALKS` and `STEPS` are what a test
/// run can spare, and more of either looks further.
#[test]
fn no_press_ever_does_what_wasnt_highlighted() {
    const WALKS: u64 = 8;
    const STEPS: usize = 30;
    let seen: Vec<Seen> = std::thread::scope(|scope| {
        let walks: Vec<_> = (1..=WALKS)
            .map(|seed| {
                scope.spawn(move || {
                    let mut walk = Walk::new(seed);
                    for _ in 0..STEPS {
                        walk.step();
                    }
                    walk.seen
                })
            })
            .collect();
        walks
            .into_iter()
            .map(|walk| walk.join().expect("a walk failed"))
            .collect()
    });
    // They really pressed things and closed pages.
    let total = |count: fn(&Seen) -> usize| seen.iter().map(count).sum::<usize>();
    assert!(total(|seen| seen.effects) > 3, "{seen:?}");
    assert!(total(|seen| seen.returns) > 3, "{seen:?}");
}
