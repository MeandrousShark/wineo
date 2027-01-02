use std::sync::{Arc, Mutex};

use iced::advanced::widget::tree::Tree;
use iced::{Point, Rectangle, Size, mouse};
use wineo_core::epic::update as epic_update_state;
use wineo_core::gog::update as gog_update_state;
use wineo_core::hooks::Phase;
use wineo_core::library::PadButton;
use wineo_core::operation::Operation as CoreOperation;
use wineo_core::runtime::State;
use wineo_core::steam::AppState;

use super::*;
use crate::OperationKind;
use crate::app_pad::tests::{drive_in, focus, focus_shut, ready};
use crate::epic_library::EpicCard;
use crate::gog_library::GogCard;
use crate::layout_probe::{Laid, lay_out, relay_out};
use crate::library::CardKind;
use crate::pad::{Axis, PadEvent, PadId, Raw};
use crate::panel::PanelError;

mod asking;
mod over;
mod returns;
mod sections;
mod seen;
mod walk;

const PAD: PadId = PadId::Gilrs(0);

/// The window as it runs: the app and its widgets, which keep their focus
/// and scrolling between updates.
pub(crate) struct Window {
    _home: tempfile::TempDir,
    pub(crate) app: App,
    tree: Option<Tree>,
    /// Answers to what the app asked the widgets, held back for a test that
    /// says when they come.
    waiting: Option<std::collections::VecDeque<Message>>,
}

/// Alpha's panel open and still, with the pad on the library.
pub(crate) fn window() -> Window {
    let (home, mut app) = ready();
    let _ = app.update(Message::OpenCard("alpha".into()));
    app.panel_motion.snap(true);
    // Laying out takes long enough for a press to time out.
    app.pad_clock = Some(Instant::now());
    Window {
        _home: home,
        app,
        tree: None,
        waiting: None,
    }
}

impl Window {
    pub(crate) fn laid<R>(&mut self, look: impl FnOnce(&mut Laid<'_, Message>) -> R) -> R {
        let size = self.app.window_size;
        let mut laid = match self.tree.take() {
            Some(tree) => relay_out(self.app.view(), tree, size),
            None => lay_out(self.app.view(), size),
        };
        let seen = look(&mut laid);
        self.tree = Some(laid.into_tree());
        seen
    }

    /// Runs what a task asks of the widgets, and the answers to what the
    /// app asked them. What other threads send is dropped, a game's details
    /// too: a test sends those itself, or whether they're in time would be
    /// up to the machine.
    pub(crate) fn run(&mut self, task: Task<Message>) {
        // Laying the window out is slow, and most updates ask it nothing.
        if task.units() == 0 && self.app.highlighted().is_none() {
            return;
        }
        let ringed = self.app.highlighted();
        let answers = self.laid(|laid| {
            let answers = drive_in(laid, task);
            if let Some(spot) = ringed {
                assert_eq!(all_focused(laid), [], "beside {spot:?}");
            }
            answers
        });
        for message in answers {
            if matches!(
                message,
                Message::PadKey(..)
                    | Message::PadTextFocus(..)
                    | Message::PadPanel(..)
                    | Message::PanelPlace(..)
                    | Message::PanelPress(..)
                    | Message::LogStepped(_)
                    | Message::KeyWithFocus(..)
                    | Message::SpaceFocus(_)
                    | Message::ActionsUnder(..)
                    | Message::PadChose(..)
                    | Message::StartWarning(crate::start_warning::Event::Chose(_))
                    | Message::GameDetails(crate::panel_details::Event::Placed(..))
            ) {
                match &mut self.waiting {
                    Some(waiting) => waiting.push_back(message),
                    None => self.send(message),
                }
            }
        }
    }

    /// Only the highlight has a ring while there is one, which `run` checks.
    pub(crate) fn send(&mut self, message: Message) {
        let task = self.app.update(message);
        self.run(task);
    }

    /// What has iced's keyboard focus.
    pub(crate) fn focused(&mut self) -> Vec<Id> {
        self.laid(all_focused)
    }

    fn pad(&mut self, event: PadEvent) {
        self.send(Message::Pad(event));
    }

    pub(crate) fn tap(&mut self, raw: Raw) {
        self.pad(PadEvent::Pressed(PAD, raw));
        self.pad(PadEvent::Released(PAD, raw));
    }

    fn right_stick(&mut self, axis: Axis, value: f32) {
        self.pad(PadEvent::RightStick(PAD, axis, value));
        self.pad(PadEvent::RightStick(PAD, axis, 0.0));
    }

    /// Onto the panel, or down on it.
    pub(crate) fn push(&mut self) {
        self.right_stick(Axis::Y, -1.0);
    }

    pub(crate) fn confirm(&mut self) {
        self.tap(Raw::South);
    }

    /// A key as the window hears it: the widgets first, the menus over them
    /// before the rest, then the app with whether one took it.
    pub(crate) fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        for message in self.key_messages(&key, modifiers) {
            self.send(message);
        }
    }

    fn key_messages(&mut self, key: &Key, modifiers: Modifiers) -> Vec<Message> {
        use iced::event::Status;
        use iced::keyboard::key::{NativeCode, Physical};
        let event = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: Physical::Unidentified(NativeCode::Unidentified),
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        });
        let nowhere = mouse::Cursor::Unavailable;
        let (mut messages, status) = self.laid(|laid| {
            let (mut messages, status) = laid.overlay_event_with_status(&event, nowhere);
            if status == Status::Captured {
                return (messages, status);
            }
            let (rest, status) = laid.event_with_status(&event, nowhere);
            messages.extend(rest);
            (messages, status)
        });
        messages.extend([
            Message::Pressed,
            Message::Key(key.clone(), modifiers, status),
        ]);
        messages
    }

    pub(crate) fn key(&mut self, key: Named) {
        self.key_with(Key::Named(key), Modifiers::empty());
    }

    /// A click on the control `id`.
    pub(crate) fn click(&mut self, id: Id) {
        let found = self.laid(|laid| found(laid, id)).expect("on screen");
        self.click_at(found.bounds.center());
    }

    /// A click as the window hears it: the pointer gets there, then the
    /// button goes down and up.
    fn click_at(&mut self, at: Point) {
        for event in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in self.pointer_messages(&iced::Event::Mouse(event), at) {
                self.send(message);
            }
        }
    }

    /// What the pointer's `event` at `at` sends: the widgets first, the
    /// menus over them before the rest, then the app's own listeners.
    fn pointer_messages(&mut self, event: &iced::Event, at: Point) -> Vec<Message> {
        let cursor = mouse::Cursor::Available(at);
        let mut messages = self.laid(|laid| {
            let (mut messages, status) = laid.overlay_event_with_status(event, cursor);
            if status == iced::event::Status::Ignored {
                messages.extend(laid.event_at(event, cursor));
            }
            messages
        });
        messages.retain(|message| !matches!(message, Message::MenuAnchor(_)));
        if self.app.pointer_listened() {
            messages.extend(crate::pointer_used(event));
        }
        if self.app.on_panel.is_some() {
            messages.extend(crate::pointer_clicked(event));
        }
        messages
    }

    pub(crate) fn at(&self) -> Option<Spot> {
        self.app.highlighted()
    }

    /// Moves the highlight to `spot`.
    pub(crate) fn go(&mut self, spot: Spot) {
        if self.app.on_panel.is_none() {
            self.push();
        }
        let task = self.app.highlight(Some(spot));
        self.run(task);
        let task = self.app.sync_panel_buttons();
        self.run(task);
        assert_eq!(self.at(), Some(spot), "{spot:?} isn't there");
    }

    pub(crate) fn edit(&mut self, change: impl Fn(&mut Card)) {
        edit(&mut self.app, change);
        let task = self.app.sync_panel_buttons();
        self.run(task);
    }

    /// Nothing is started, stopping, or asked.
    fn idle(&self) -> bool {
        self.app.operation.is_none()
            && self.app.hook_stop_confirm.is_none()
            && self.app.steam_request.is_none()
    }

    fn words(&self) -> Vec<String> {
        self.app
            .pad_hints()
            .into_iter()
            .map(|hint| hint.word)
            .collect()
    }
}

/// What has iced's keyboard focus, in the menus too.
fn all_focused(laid: &mut Laid<'_, Message>) -> Vec<Id> {
    struct Focused(Arc<Mutex<Vec<Id>>>);

    impl iced::advanced::widget::Operation for Focused {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn focusable(
            &mut self,
            id: Option<&Id>,
            _bounds: Rectangle,
            state: &mut dyn focusable::Focusable,
        ) {
            if state.is_focused() {
                self.0.lock().unwrap().extend(id.cloned());
            }
        }
    }

    let found = Arc::new(Mutex::new(Vec::new()));
    laid.run_everywhere(Box::new(Focused(found.clone())));
    std::mem::take(&mut *found.lock().unwrap())
}

fn click(laid: &mut Laid<'_, Message>, bounds: Rectangle) -> Vec<Message> {
    let cursor = mouse::Cursor::Available(Point::new(bounds.center_x(), bounds.center_y()));
    let left = mouse::Button::Left;
    let mut messages = laid.event_at(
        &iced::Event::Mouse(mouse::Event::ButtonPressed(left)),
        cursor,
    );
    messages.extend(laid.event_at(
        &iced::Event::Mouse(mouse::Event::ButtonReleased(left)),
        cursor,
    ));
    messages
        .into_iter()
        .filter(|message| !matches!(message, Message::MenuAnchor(_)))
        .collect()
}

pub(crate) fn bounds(laid: &mut Laid<'_, Message>, id: Id) -> Option<Rectangle> {
    let found = Arc::new(Mutex::new(None));
    let sink = found.clone();
    laid.run(Box::new(iced::advanced::widget::operation::map(
        crate::library_menu::bounds_of(id),
        move |bounds| *sink.lock().unwrap() = bounds,
    )));
    *found.lock().unwrap()
}

/// The control `id`, where scrolling has it.
fn found(laid: &mut Laid<'_, Message>, id: Id) -> Option<crate::library_menu::Found> {
    let found = Arc::new(Mutex::new(None));
    let sink = found.clone();
    laid.run(Box::new(iced::advanced::widget::operation::map(
        crate::library_menu::seek(id, Some),
        move |place| *sink.lock().unwrap() = place,
    )));
    *found.lock().unwrap()
}

/// Changes alpha.
fn edit(app: &mut App, change: impl Fn(&mut Card)) {
    let mut cards = app.cards.clone();
    for card in &mut cards {
        if card.name == "alpha" {
            change(card);
        }
    }
    app.merge(cards);
}

fn running(app: &mut App) {
    edit(app, |card| card.state = State::Running);
}

fn operation(app: &mut App, kind: OperationKind, cancelled: bool) {
    app.operation = Some(crate::Operation {
        name: "alpha".into(),
        kind,
        token: None,
        cancelled,
        status: "".into(),
        install_done: None,
        installing: false,
        after_hook: false,
    });
}

pub(crate) fn gog(unfinished: bool) -> Option<GogCard> {
    Some(GogCard {
        gog_id: Some("1".into()),
        unfinished,
        blocked_by: None,
        install: false,
        version: None,
    })
}

fn epic(unfinished: Option<wineo_core::epic::game::Work>) -> Option<EpicCard> {
    Some(EpicCard {
        app: "App".into(),
        unfinished,
        installed_version: Some("1.0".into()),
        dlc: Vec::new(),
    })
}

fn failed(cleanup: bool) -> Option<PanelError> {
    Some(PanelError {
        text: "It broke.".into(),
        cleanup,
        output: None,
    })
}

fn epic_update(app: &mut App) {
    edit(app, |card| card.epic = epic(None));
    app.epic_updates.insert(
        "alpha",
        crate::epic_library::tests::status("alpha", epic_update_state::UpdateState::Available),
    );
}

type Change = fn(&mut App);

/// Alpha's panel in each state, and the buttons that work there besides the
/// four every panel has: the star, Settings, Art, and Actions.
fn states() -> Vec<(&'static str, Change, Vec<Spot>)> {
    use Spot::*;
    vec![
        ("idle", |_| (), vec![Notes, Play]),
        ("running", running, vec![Notes, Stop, Log]),
        (
            "a game with progress and tags",
            |app| {
                edit(app, |card| {
                    card.progress = Some(wineo_core::library::Progress::Playing);
                    card.tags = vec!["rpg".into()];
                    card.notes = Some("Where I was".into());
                });
            },
            vec![Progress, Notes, Play],
        ),
        (
            "busy",
            |app| edit(app, |card| card.busy = true),
            vec![Notes],
        ),
        (
            "its before hook running",
            |app| {
                edit(app, |card| {
                    card.busy = true;
                    card.busy_holder = Some(CoreOperation::Hook(Phase::Before));
                });
                operation(app, OperationKind::Start, false);
            },
            vec![Notes, Stop, Cancel],
        ),
        (
            "a start already canceled",
            |app| operation(app, OperationKind::Start, true),
            vec![Notes, ForceCancel],
        ),
        (
            "its after hook running",
            |app| {
                edit(app, |card| {
                    card.busy = true;
                    card.busy_holder = Some(CoreOperation::Hook(Phase::After));
                });
            },
            vec![Notes, Stop],
        ),
        (
            "stopping for a while",
            |app| {
                running(app);
                operation(app, OperationKind::Stop, false);
                app.force_stop_at = Some(("alpha".into(), app.pad_now()));
            },
            vec![Notes, Stop, Log],
        ),
        (
            "a GOG update",
            |app| {
                edit(app, |card| {
                    card.kind = Some(CardKind::Wine);
                    card.gog = gog(false);
                });
                app.gog_updates.insert(
                    "alpha".into(),
                    crate::gog_library::tests::status(
                        "alpha",
                        gog_update_state::UpdateState::Available,
                        true,
                    ),
                );
            },
            vec![Version, GogUpdate, Notes, Play],
        ),
        ("an Epic update", epic_update, vec![EpicUpdate, Notes, Play]),
        (
            "an update while something else runs",
            |app| {
                epic_update(app);
                operation(app, OperationKind::Stop, false);
                app.operation.as_mut().unwrap().name = "beta".into();
            },
            vec![Notes],
        ),
        (
            "an unfinished GOG download",
            |app| edit(app, |card| card.gog = gog(true)),
            vec![Notes, GogFinish],
        ),
        (
            "an unfinished Epic download",
            |app| {
                edit(app, |card| {
                    card.epic = epic(Some(wineo_core::epic::game::Work::Install));
                });
            },
            vec![Notes, EpicFinish],
        ),
        (
            "can't be read",
            |app| edit(app, |card| card.error = Some("Broken.".into())),
            vec![],
        ),
        (
            "Linux only",
            |app| {
                edit(app, |card| {
                    card.refused = Some(wineo_core::capabilities::Feature::Steam);
                });
            },
            vec![Notes],
        ),
        (
            "not installed",
            |app| {
                edit(app, |card| {
                    card.steam = crate::tests::steam_card("", AppState::NotInstalled).steam;
                });
            },
            vec![Notes, Install],
        ),
        (
            "a checkup fix running",
            |app| {
                let scope = Scope::Environment("alpha".into());
                app.change = Some(checkup::Change::for_test(scope, true));
            },
            vec![Notes, Play, CheckCancel, CheckLog],
        ),
        (
            "lost track of its run",
            |app| edit(app, |card| card.lost = true),
            vec![Notes, Play, CleanUp],
        ),
        (
            "a failed start that left things behind",
            |app| app.panel_error = failed(true),
            vec![Notes, Play, CleanUp],
        ),
        (
            "a runner that isn't there",
            |app| {
                let error = failed(false).unwrap();
                let _ = app.update(Message::StartNeedsSwitch("alpha".into(), error));
                app.runner_switch.offer_for_test("alpha");
            },
            vec![Notes, Play, SwitchRunner],
        ),
    ]
}

/// `work` and the four every panel has, in the panel's order. PCGamingWiki's
/// link is there whenever the notes are.
fn whole(work: &[Spot]) -> Vec<Spot> {
    let mut spots = work.to_vec();
    spots.extend([Spot::Star, Spot::Settings, Spot::Art, Spot::Actions]);
    if work.contains(&Spot::Notes) {
        spots.push(Spot::Wiki);
    }
    spots.sort_by_key(|spot| spot.place());
    spots
}

#[test]
fn every_state_has_the_buttons_the_panel_draws_in_order() {
    let size = Size::new(420.0, 1600.0);
    for (name, change, work) in states() {
        let mut window = window();
        change(&mut window.app);
        let app = &window.app;
        assert_eq!(app.working_buttons(), whole(&work), "{name}");
        let card = app.panel_card().unwrap();
        let buttons = app.panel_buttons(card);
        let mut laid = lay_out(app.panel(card), size);
        let ids: Vec<_> = buttons
            .iter()
            .filter(|button| button.enabled)
            .map(|button| Some(format!("{:?}", button.spot.id("alpha"))))
            .collect();
        // The close button and the target picker take no focus, so neither
        // is in either list.
        assert_eq!(crate::focus_button::focusables(&mut laid), ids, "{name}");
        let mut above: Option<(Spot, Rectangle)> = None;
        for button in &buttons {
            let id = button.spot.id("alpha");
            let Some(place) = bounds(&mut laid, id) else {
                assert!(!button.enabled, "{name}: {:?}", button.spot);
                continue;
            };
            // Rows and columns are where they're drawn.
            if let Some((spot, bounds)) = above {
                if spot.place().0 == button.spot.place().0 {
                    assert!(
                        bounds.x < place.x && bounds.y == place.y,
                        "{name}: {spot:?}"
                    );
                } else {
                    assert!(bounds.y < place.y, "{name}: {spot:?}");
                }
            }
            above = Some((button.spot, place));
            let sent = click(&mut laid, place);
            assert_eq!(
                format!("{sent:?}"),
                format!("[{:?}]", button.message),
                "{name}: {:?}",
                button.spot
            );
        }
    }
}

#[test]
fn moving_reaches_every_working_button_and_stops_at_the_ends() {
    for (name, change, work) in states() {
        let mut window = window();
        change(&mut window.app);
        let spots = whole(&work);
        window.push();
        let mut go = |direction| {
            let _ = window.app.move_highlight(direction);
            window.app.highlighted()
        };
        for _ in 0..12 {
            go(Direction::Up);
        }
        assert_eq!(go(Direction::Up), Some(Spot::Star), "{name}: the top");
        let mut seen = Vec::new();
        let mut last = None;
        loop {
            for _ in 0..4 {
                go(Direction::Left);
            }
            let mut at = go(Direction::Left);
            loop {
                seen.extend(at);
                let next = go(Direction::Right);
                if next == at {
                    break;
                }
                at = next;
            }
            let next = go(Direction::Down);
            if next == at || next == last {
                break;
            }
            last = next;
        }
        assert_eq!(seen, spots, "{name}");
        assert_eq!(window.app.selected.as_deref(), Some("alpha"), "{name}");
    }
}

#[test]
fn the_first_push_lands_on_stop_then_the_main_button_then_any() {
    let cases: [(Change, Spot); 5] = [
        (running, Spot::Stop),
        (|_| (), Spot::Play),
        (
            |app| edit(app, |card| card.gog = gog(true)),
            Spot::GogFinish,
        ),
        // Play is there and can't work.
        (|app| edit(app, |card| card.busy = true), Spot::Star),
        (
            |app| edit(app, |card| card.error = Some("Broken.".into())),
            Spot::Star,
        ),
    ];
    for (change, spot) in cases {
        for axis in [Axis::X, Axis::Y] {
            for value in [-1.0, 1.0] {
                let mut window = window();
                change(&mut window.app);
                window.right_stick(axis, value);
                assert_eq!(window.at(), Some(spot));
                assert_eq!(window.app.selected.as_deref(), Some("alpha"));
            }
        }
        let mut window = window();
        change(&mut window.app);
        window.tap(Raw::RightStick);
        assert_eq!(window.at(), Some(spot), "the Panel action");
        window.tap(Raw::RightStick);
        assert!(window.app.on_panel.is_none(), "the Panel action again");
        assert!(window.app.panel_open);
    }
}

#[test]
fn every_direction_moves_and_none_reaches_the_library() {
    let mut window = window();
    window.push();
    assert_eq!(window.at(), Some(Spot::Play));
    window.pad(PadEvent::Stick(PAD, Axis::Y, -1.0));
    window.pad(PadEvent::Stick(PAD, Axis::Y, 0.0));
    assert_eq!(window.at(), Some(Spot::Settings));
    window.tap(Raw::DPadRight);
    window.right_stick(Axis::X, 1.0);
    assert_eq!(window.at(), Some(Spot::Actions));
    window.tap(Raw::DPadUp);
    // Stop is nearest above, and it's off.
    assert_eq!(window.at(), Some(Spot::Play));
    window.right_stick(Axis::Y, 1.0);
    assert_eq!(window.at(), Some(Spot::Notes));
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    // Back in the library the same press moves there.
    window.tap(Raw::East);
    assert!(window.app.on_panel.is_none() && window.app.panel_open);
    window.tap(Raw::DPadRight);
    assert_eq!(window.app.selected.as_deref(), Some("beta"));
}

#[test]
fn a_held_stick_goes_on_through_the_buttons_only_from_a_new_push() {
    let mut window = window();
    let start = std::time::Instant::now();
    window.app.pad_clock = Some(start);
    let down = |value| PadEvent::RightStick(PAD, Axis::Y, value);
    window.pad(down(-1.0));
    assert_eq!(window.at(), Some(Spot::Play));
    assert_eq!(window.app.pads.repeat_due(), None, "still on the first");
    window.pad(down(0.0));
    window.pad(down(1.0));
    assert_eq!(window.at(), Some(Spot::Notes));
    let due = window.app.pads.repeat_due().expect("held, it goes on");
    let input = window.app.pads.repeat(due).unwrap();
    let task = window.app.pad_input(input);
    window.run(task);
    assert_eq!(window.at(), Some(Spot::Wiki));
    // Its button gone, a held stick doesn't pick another.
    window.pad(down(0.0));
    window.go(Spot::Play);
    window.pad(down(-1.0));
    window.go(Spot::Play);
    window.edit(|card| card.busy = true);
    assert_eq!(window.at(), None);
    assert_eq!(window.app.pads.repeat_due(), None);
}

/// Each way a button can go from under the highlight.
#[test]
fn a_press_right_after_the_highlighted_button_goes_does_nothing() {
    let cases: Vec<(&str, Change, Spot, Change)> = vec![
        ("the game quits", running, Spot::Stop, |app| {
            edit(app, |card| card.state = State::Inactive);
        }),
        ("its log goes with it", running, Spot::Log, |app| {
            edit(app, |card| card.state = State::Inactive);
        }),
        ("it starts elsewhere", |_| (), Spot::Play, running),
        (
            "something else starts",
            |_| (),
            Spot::Play,
            |app| {
                operation(app, OperationKind::Start, false);
                app.operation.as_mut().unwrap().name = "beta".into();
            },
        ),
        (
            "Steam removes it",
            |_| (),
            Spot::Play,
            |app| {
                edit(app, |card| {
                    card.steam = crate::tests::steam_card("", AppState::NotInstalled).steam;
                });
            },
        ),
        (
            "Steam installs it",
            |app| {
                edit(app, |card| {
                    card.steam = crate::tests::steam_card("", AppState::NotInstalled).steam;
                });
            },
            Spot::Install,
            |app| {
                edit(app, |card| {
                    card.steam = crate::tests::steam_card("", AppState::Installed).steam;
                });
            },
        ),
        (
            "its download finishes",
            |app| edit(app, |card| card.gog = gog(true)),
            Spot::GogFinish,
            |app| edit(app, |card| card.gog = gog(false)),
        ),
        (
            "an update turns up unfinished",
            |app| edit(app, |card| card.gog = gog(false)),
            Spot::Play,
            |app| edit(app, |card| card.gog = gog(true)),
        ),
        ("the update is gone", epic_update, Spot::EpicUpdate, |app| {
            app.epic_updates.insert(
                "alpha",
                crate::epic_library::tests::status(
                    "alpha",
                    epic_update_state::UpdateState::UpToDate,
                ),
            );
        }),
        (
            "the start ends",
            |app| operation(app, OperationKind::Start, false),
            Spot::Cancel,
            |app| app.operation = None,
        ),
        (
            "the start is canceled some other way",
            |app| operation(app, OperationKind::Start, false),
            Spot::Cancel,
            |app| app.operation.as_mut().unwrap().cancelled = true,
        ),
        (
            "the fix ends",
            |app| {
                let scope = Scope::Environment("alpha".into());
                app.change = Some(checkup::Change::for_test(scope, false));
            },
            Spot::CheckCancel,
            |app| app.change = None,
        ),
        (
            "the lost run is cleaned up elsewhere",
            |app| edit(app, |card| card.lost = true),
            Spot::CleanUp,
            |app| edit(app, |card| card.lost = false),
        ),
        (
            "the game can't be read any more",
            |_| (),
            Spot::Notes,
            |app| edit(app, |card| card.error = Some("Broken.".into())),
        ),
    ];
    for (name, before, spot, after) in cases {
        let mut window = window();
        before(&mut window.app);
        window.go(spot);
        after(&mut window.app);
        let was = window.app.operation.as_ref().map(|op| op.cancelled);
        // The update that brought the change is what a press comes after.
        window.send(Message::ForceStopDue);
        assert_eq!(window.at(), None, "{name}");
        for _ in 0..2 {
            window.confirm();
            for key in [Named::Enter, Named::Space] {
                window.send(Message::Key(
                    Key::Named(key),
                    Modifiers::empty(),
                    iced::event::Status::Ignored,
                ));
            }
        }
        assert_eq!(window.at(), None, "{name}");
        let now = window.app.operation.as_ref().map(|op| op.cancelled);
        assert_eq!(now, was, "{name}");
        assert!(window.app.steam_request.is_none(), "{name}");
        assert!(window.app.flow.is_none(), "{name}");
        assert!(!window.app.library_overlay_open(), "{name}");
        assert!(window.app.marked.is_empty(), "{name}");
        assert!(window.app.on_panel.is_some(), "{name}: still on the panel");
        // The next push goes to what's nearest.
        window.push();
        let near = window.at().expect("something works");
        let rows = |other: Spot| other.place().0.abs_diff(spot.place().0);
        let nearest = window.app.working_buttons().into_iter().map(rows).min();
        assert_eq!(Some(rows(near)), nearest, "{name}: {near:?}");
    }
}

/// The app hears of the change only with the press itself in flight, so the
/// press asks what's there now.
#[test]
fn a_button_gone_since_the_last_update_isnt_pressed() {
    let mut window = window();
    window.go(Spot::Play);
    for card in &mut window.app.cards {
        card.busy = true;
    }
    assert!(window.app.pressable().is_none());
    window.confirm();
    assert!(window.idle());
}

#[test]
fn leaving_ends_on_another_game_a_closed_panel_and_a_lost_window() {
    type End = fn(&mut Window);
    let ends: Vec<(&str, End)> = vec![
        ("another game", |window| {
            window.send(Message::Select("beta".into()));
        }),
        ("the next game by a controller's button", |window| {
            window.tap(Raw::RightTrigger);
        }),
        ("a random game by a controller's button", |window| {
            window.tap(Raw::LeftStick);
            assert_ne!(window.app.selected.as_deref(), Some("alpha"));
        }),
        ("the panel closed", |window| {
            window.send(Message::ClosePanel);
        }),
        ("its own card closing the panel", |window| {
            window.send(Message::Select("alpha".into()));
        }),
        ("another section", |window| {
            window.send(Message::Section(sidebar::Section::Downloads));
        }),
        ("the window losing focus", |window| {
            focus_shut(&mut window.app);
        }),
    ];
    for (name, end) in ends {
        let mut window = window();
        window.push();
        assert_eq!(window.at(), Some(Spot::Play), "{name}");
        end(&mut window);
        assert!(window.app.on_panel.is_none(), "{name}");
    }
}

#[test]
fn the_pointer_ends_it_with_hints_on_or_off() {
    for hints in [true, false] {
        let mut window = window();
        window.app.input.hint_bar = hints;
        assert!(!window.app.pointer_listened());
        window.push();
        assert_eq!(window.app.pad_hint.is_some(), hints);
        assert!(window.app.pointer_listened(), "hints {hints}");
        window.send(Message::PointerMoved);
        assert!(window.app.on_panel.is_none());
        assert!(!window.app.pointer_listened());
        // From here a press is the library's again.
        window.confirm();
        assert!(window.app.operation.is_some());
    }
    for event in [
        iced::Event::Mouse(mouse::Event::CursorMoved {
            position: Point::ORIGIN,
        }),
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        iced::Event::Touch(iced::touch::Event::FingerPressed {
            id: iced::touch::Finger(0),
            position: Point::ORIGIN,
        }),
    ] {
        assert!(matches!(
            crate::pointer_used(&event),
            Some(Message::PointerMoved)
        ));
    }
    let released = iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert!(crate::pointer_used(&released).is_none());
}

#[test]
fn enter_and_space_press_the_highlighted_button_and_nothing_else() {
    for key in [Key::Named(Named::Enter), Key::Named(Named::Space)] {
        let mut window = window();
        window.go(Spot::Settings);
        window.key_with(key.clone(), Modifiers::empty());
        assert!(window.app.settings.is_some(), "{key:?}");
        assert!(window.app.operation.is_none() && window.app.marked.is_empty());
        // Held, its repeats don't go on into the page.
        assert_eq!(window.app.flow_held_key.as_ref(), Some(&key));
        // Held from before, it presses nothing.
        let mut window = self::window();
        window.go(Spot::Play);
        window.send(Message::KeyRepeat(
            key.clone(),
            Modifiers::empty(),
            iced::event::Status::Ignored,
        ));
        assert!(window.app.operation.is_none() && window.app.marked.is_empty());
        // On the way there nothing is highlighted yet.
        let mut window = self::window();
        let _ = window.app.enter_panel_buttons();
        window.key_with(key, Modifiers::empty());
        assert!(window.app.operation.is_none() && window.app.marked.is_empty());
    }
}

#[test]
fn tab_goes_on_from_the_highlighted_button_as_keyboard_focus() {
    let settings = Id::new(panel::PANEL_SETTINGS_ID);
    for (modifiers, next) in [
        (Modifiers::empty(), Id::new(panel::PANEL_ART_ID)),
        (Modifiers::SHIFT, Id::new(panel::PANEL_PLAY_ID)),
    ] {
        let mut window = window();
        window.go(Spot::Settings);
        // Shift comes down first.
        window.key_with(Key::Named(Named::Shift), modifiers);
        assert_eq!(window.at(), Some(Spot::Settings));
        window.key_with(Key::Named(Named::Tab), modifiers);
        assert!(window.app.on_panel.is_none());
        assert_eq!(window.focused(), [next]);
    }
    // With nothing highlighted it's the library's, unlike the other two.
    let mut window = window();
    window.go(Spot::Play);
    window.edit(|card| card.busy = true);
    window.key(Named::Tab);
    assert!(window.app.on_panel.is_none());
    assert_eq!(window.focused().len(), 1);
    // And moving onto the panel takes the focus Tab had left.
    window.edit(|card| card.busy = false);
    let focus = iced::widget::operation::focus::<Message>(settings.clone());
    window.run(focus);
    assert_eq!(window.focused(), [settings]);
    window.push();
    assert_eq!(window.focused(), []);
    assert_eq!(window.at(), Some(Spot::Play));
}

#[test]
fn any_other_key_ends_it_and_still_does_what_it_does() {
    let mut window = window();
    window.push();
    window.key(Named::ArrowRight);
    assert!(window.app.on_panel.is_none());
    assert_eq!(window.app.selected.as_deref(), Some("beta"));

    let mut window = self::window();
    window.push();
    window.key(Named::Escape);
    assert!(window.app.on_panel.is_none() && !window.app.panel_open);

    let mut window = self::window();
    window.go(Spot::Settings);
    window.key_with(Key::Character("f".into()), Modifiers::empty());
    assert!(window.app.on_panel.is_none());
    assert!(window.app.panel_card().unwrap().favorite);

    // The mouse's Back button is a click, not the controller's Back.
    let mut window = self::window();
    window.push();
    window.send(Message::MouseBack);
    assert!(window.app.on_panel.is_none() && !window.app.panel_open);
}

#[test]
fn a_button_clicked_or_reached_with_tab_leaves_confirm_playing() {
    let settings = Id::new(panel::PANEL_SETTINGS_ID);
    let mut window = window();
    window.run(iced::widget::operation::focus::<Message>(settings));
    window.confirm();
    assert!(window.app.settings.is_none());
    assert!(window.app.operation.is_some());

    // A click leaves the ring on what it pressed.
    let mut window = self::window();
    window.click(Id::new(crate::library_actions::PANEL_FAVORITE_ID));
    assert!(!window.focused().is_empty());
    window.confirm();
    assert!(window.app.operation.is_some());
}

#[test]
fn the_stick_does_nothing_unless_the_library_and_its_panel_have_the_controller() {
    type Set = fn(&mut Window);
    let cases: Vec<(&str, Set)> = vec![
        ("unfocused", |window| focus_shut(&mut window.app)),
        ("a dialog", |window| {
            window.send(Message::Remove("alpha".into()));
            assert!(window.app.dialog_open());
        }),
        ("a page", |window| window.send(Message::OpenSettings)),
        ("a toolbar menu", |window| window.app.sort_menu = true),
        ("the log opened by hand", |window| {
            window.app.log_view = true;
        }),
        ("the search in use", |window| {
            let search = Id::new(crate::SEARCH_ID);
            window.run(iced::widget::operation::focus::<Message>(search));
        }),
        ("the panel sliding open", |window| {
            window.app.close_panel();
            window.app.panel_motion.snap(false);
            window.send(Message::OpenCard("alpha".into()));
            assert!(window.app.panel_open && window.app.panel_motion.active());
        }),
        ("the panel shut", |window| {
            window.send(Message::ClosePanel);
            window.app.panel_motion.snap(false);
        }),
        ("the controller turned off", |window| {
            window.app.input.controller = false;
        }),
    ];
    for (name, set) in cases {
        for press in [PadEvent::RightStick(PAD, Axis::Y, 1.0), {
            PadEvent::Pressed(PAD, Raw::RightStick)
        }] {
            let mut window = window();
            set(&mut window);
            let selected = window.app.selected.clone();
            window.pad(press);
            assert!(window.app.on_panel.is_none(), "{name}");
            assert_eq!(window.app.selected, selected, "{name}");
            assert!(window.idle(), "{name}");
        }
    }
}

#[test]
fn a_press_before_the_text_field_answer_neither_plays_nor_presses() {
    let mut window = window();
    let entering = window
        .app
        .update(Message::Pad(PadEvent::RightStick(PAD, Axis::Y, 1.0)));
    window.confirm();
    window.tap(Raw::DPadRight);
    assert!(window.idle());
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    window.run(entering);
    assert_eq!(window.at(), Some(Spot::Play));

    // And a library press still on its way when the stick moves is dropped.
    let mut window = self::window();
    let pressed = window
        .app
        .update(Message::Pad(PadEvent::Pressed(PAD, Raw::South)));
    window.push();
    window.run(pressed);
    assert!(window.idle());

    // Left before the answer, it doesn't come back with it.
    let mut window = self::window();
    let entering = window
        .app
        .update(Message::Pad(PadEvent::RightStick(PAD, Axis::Y, 1.0)));
    window.tap(Raw::East);
    window.run(entering);
    assert!(window.app.on_panel.is_none());
}

#[test]
fn a_c_stick_pushed_up_or_down_moves_on_and_its_sides_still_jump() {
    let port = PadId::Adapter(0);
    let mut window = window();
    window.app.input.gamecube_adapter = true;
    let send = |window: &mut Window, event| {
        let report = crate::pad::adapter::Report::Pad(event);
        window.send(Message::Adapter(report));
    };
    let info = crate::pad::adapter::port_info(0);
    send(&mut window, PadEvent::Connected(port, info));
    for value in [1.0, 0.0] {
        send(&mut window, PadEvent::RightStick(port, Axis::Y, value));
    }
    assert_eq!(window.at(), Some(Spot::Play));
    // The main stick moves from there.
    for value in [-1.0, 0.0] {
        send(&mut window, PadEvent::Stick(port, Axis::Y, value));
    }
    assert_eq!(window.at(), Some(Spot::Settings));
    // Right, as the adapter sends it, is still the last game.
    send(&mut window, PadEvent::Pressed(port, Raw::RightTrigger));
    assert_eq!(window.app.selected.as_deref(), Some("gamma"));
    assert!(window.app.on_panel.is_none());
}

#[test]
fn other_buttons_keep_their_jobs_on_the_panel() {
    let mut window = window();
    window.go(Spot::Settings);
    window.tap(Raw::North);
    assert!(window.app.cards.iter().any(|card| card.favorite));
    assert_eq!(window.at(), Some(Spot::Settings));
    window.tap(Raw::West);
    assert!(window.app.marked.contains("alpha"), "Mark isn't Space here");
    assert_eq!(window.at(), Some(Spot::Settings));
    window.tap(Raw::Start);
    assert_eq!(window.app.fullscreen, crate::fullscreen::Owner::User);
    assert_eq!(window.at(), Some(Spot::Settings));
    // Back goes to the library first and leaves the marks.
    window.tap(Raw::East);
    assert!(window.app.on_panel.is_none());
    assert!(window.app.marked.contains("alpha"));
}

#[test]
fn a_page_a_button_opened_gives_the_highlight_back_when_it_closes() {
    type Open = fn(&App) -> bool;
    let pages: [(Spot, Open); 4] = [
        (Spot::Settings, |app| app.settings.is_some()),
        (Spot::Art, |app| app.art_page.is_some()),
        (Spot::Notes, |app| app.notes.is_some()),
        (Spot::Version, |app| app.version_visible()),
    ];
    for (spot, open) in pages {
        for by_key in [false, true] {
            let mut window = window();
            window.edit(|card| {
                card.kind = Some(CardKind::Wine);
                card.gog = gog(false);
            });
            // The art page reads it.
            let config = window.app.paths.environment_config("alpha");
            std::fs::create_dir_all(config.parent().unwrap()).unwrap();
            std::fs::write(config, "schema_version = 1\nkind = 'native'\n").unwrap();
            window.go(spot);
            window.confirm();
            assert!(open(&window.app), "{spot:?}");
            assert_eq!(window.at(), None, "{spot:?}: under the page");
            // Focus given back to the button would be a second ring.
            assert_eq!(window.app.refocus(panel::PANEL_ART_ID).units(), 0);
            // A mouse is needed there, and doesn't end it.
            window.send(Message::PointerMoved);
            window.confirm();
            window.push();
            assert!(open(&window.app), "{spot:?}");
            if by_key {
                window.key(Named::Escape);
            } else {
                window.tap(Raw::East);
            }
            assert!(!open(&window.app), "{spot:?}");
            assert!(window.app.panel_open, "{spot:?}");
            assert_eq!(window.at(), Some(spot), "by key {by_key}");
            assert!(window.idle());
        }
    }
}

#[test]
fn a_row_appearing_above_leaves_the_highlight_on_its_button() {
    let mut window = window();
    window.go(Spot::Play);
    epic_update(&mut window.app);
    window.send(Message::ForceStopDue);
    assert_eq!(window.at(), Some(Spot::Play));
    window.confirm();
    assert!(window.app.operation.is_some(), "Play, not the row's button");
}

#[test]
fn the_highlight_brings_its_button_into_view() {
    let mut window = window();
    window.app.window_size = Size::new(1200.0, 420.0);
    window.send(Message::PointerMoved);
    let offset = |window: &mut Window| {
        window.laid(|laid| {
            let found = Arc::new(Mutex::new(0.0));
            laid.run(Box::new(Offset(found.clone(), panel::PANEL_SCROLL_ID)));
            *found.lock().unwrap()
        })
    };
    assert_eq!(offset(&mut window), 0.0);
    window.push();
    window.push();
    assert_eq!(window.at(), Some(Spot::Settings));
    assert!(offset(&mut window) > 0.0);
    window.right_stick(Axis::Y, 1.0);
    window.right_stick(Axis::Y, 1.0);
    window.right_stick(Axis::Y, 1.0);
    window.right_stick(Axis::Y, 1.0);
    assert_eq!(window.at(), Some(Spot::Star));
}

/// How far the scrollable of that id is scrolled.
struct Offset(Arc<Mutex<f32>>, &'static str);

impl iced::advanced::widget::Operation for Offset {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: iced::Vector,
        _state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        if id == Some(&Id::new(self.1)) {
            *self.0.lock().unwrap() = translation.y;
        }
    }
}

#[test]
fn the_bar_says_press_and_library_and_the_untrue_badges_hide() {
    let mut window = window();
    window.tap(Raw::Select);
    window.tap(Raw::Select);
    assert_eq!(window.words()[..2], ["Play", "Back"]);
    window.go(Spot::Settings);
    assert_eq!(window.words()[..2], ["Press", "Library"]);
    assert_eq!(window.app.panel_hint(PadAction::Confirm), None);
    assert_eq!(window.app.panel_hint(PadAction::Back), None);
    assert!(window.app.panel_hint(PadAction::Favorite).is_some());
    // Nothing to press.
    window.go(Spot::Play);
    window.edit(|card| card.busy = true);
    assert_eq!(window.words()[0], "Library");
    window.tap(Raw::East);
    assert!(window.words().contains(&"Back".to_owned()));
}

/// With the swap on, the badge drawn on the highlighted button is of the one
/// that presses it, and pressing that one does.
#[test]
fn the_badge_names_the_button_that_presses_with_the_swap_on() {
    let on_settings = |swap| {
        let mut window = window();
        window.app.input.nintendo_swap_ab = swap;
        let pro = crate::app_pad::tests::switch_pro();
        window.pad(PadEvent::Connected(PAD, pro));
        window.go(Spot::Settings);
        window
    };
    let drawn = |window: &Window| {
        let panel = window.app.panel(window.app.panel_card().unwrap());
        lay_out(panel, Size::new(420.0, 1200.0)).draw_at(mouse::Cursor::Unavailable)
    };
    // The same panel with that button bound to Confirm and nothing swapped.
    let badge_of = |button| {
        let mut window = on_settings(false);
        window.app.input.buttons.insert(PadAction::Confirm, button);
        drawn(&window)
    };
    assert!(badge_of(PadButton::A) != badge_of(PadButton::B));
    for (swap, printed, raw) in [
        (false, PadButton::A, Raw::East),
        (true, PadButton::B, Raw::South),
    ] {
        let mut window = on_settings(swap);
        assert!(drawn(&window) == badge_of(printed), "swap {swap}");
        window.tap(raw);
        assert!(window.app.settings.is_some(), "swap {swap}");
    }
}

/// Whether the panel's `id` shows a badge: a label or a face drawn over its
/// corner.
#[test]
fn only_the_highlighted_button_and_the_star_have_badges() {
    let mut window = window();
    // View has a word on it, so its badge is a text to find.
    window
        .app
        .input
        .buttons
        .insert(PadAction::Confirm, PadButton::Start);
    let badges = |window: &mut Window| {
        let card = window.app.panel_card().unwrap();
        crate::layout_probe::texts(window.app.panel(card), Size::new(420.0, 1200.0))
            .into_iter()
            .filter(|text| *text == "Menu")
            .count()
    };
    window.tap(Raw::DPadUp);
    assert_eq!(badges(&mut window), 1, "Play's");
    window.go(Spot::Art);
    assert_eq!(badges(&mut window), 1, "Art's alone");
    window.go(Spot::Star);
    assert_eq!(badges(&mut window), 1, "the star's");
    window.edit(|card| card.busy = true);
    window.go(Spot::Settings);
    window.app.on_panel.as_mut().unwrap().at = None;
    assert_eq!(badges(&mut window), 0);
}

#[test]
fn a_highlighted_button_has_the_focus_ring() {
    let mut window = window();
    window.app.input.hint_bar = false;
    let size = Size::new(420.0, 1200.0);
    let id = Id::new(panel::PANEL_SETTINGS_ID);
    let draw = |app: &App, focused: bool| {
        let mut laid = lay_out(app.panel(app.panel_card().unwrap()), size);
        if focused {
            laid.run(Box::new(focusable::focus::<()>(id.clone())));
        }
        laid.draw_at(mouse::Cursor::Unavailable)
    };
    let plain = draw(&window.app, false);
    let focused = draw(&window.app, true);
    assert_ne!(plain, focused);
    window.go(Spot::Settings);
    assert!(draw(&window.app, false) == focused, "the same ring");
    window.tap(Raw::East);
    assert!(draw(&window.app, false) == plain);
    focus(&mut window.app);
}
