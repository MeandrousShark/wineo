//! The panel's button hints. Each rule's test asks both whether the hint is
//! there and what the press then does, so the two can't drift apart.

use wineo_core::library::{PadAction, PadButton};
use wineo_core::steam::AppState;

use super::*;
use crate::epic_library::EpicCard;
use crate::gog_library::GogCard;
use crate::library::Card;
use crate::pad::Style;
use crate::slot::SectionKey;
use crate::tools_page::{Event, Kind};

/// On no action in `open_panel`'s app.
const UNBOUND: Raw = Raw::RightTrigger;

pub(super) const ACTIONS: [PadAction; 3] =
    [PadAction::Confirm, PadAction::Favorite, PadAction::Back];

/// `outputs` in a tree where the text field `field` has focus.
fn outputs_in(app: &App, task: Task<Message>, field: Option<&'static str>) -> Vec<Message> {
    let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
    if let Some(field) = field {
        let focus = iced::widget::operation::focus::<Message>(iced::widget::Id::new(field));
        assert!(drive_in(&mut laid, focus).is_empty());
    }
    drive_in(&mut laid, task)
}

/// `settle`, with `field` keeping focus throughout.
fn settle_in(app: &mut App, task: Task<Message>, field: Option<&'static str>) {
    for message in outputs_in(app, task, field) {
        if matches!(
            message,
            Message::PadKey(..) | Message::PadTextFocus(..) | Message::KeyWithFocus(..)
        ) {
            let next = app.update(message);
            settle_in(app, next, field);
        }
    }
}

fn press(app: &mut App, raw: Raw) -> Task<Message> {
    let task = app.update(Message::Pad(PadEvent::Pressed(PadId::Gilrs(0), raw)));
    let _ = app.update(Message::Pad(PadEvent::Released(PadId::Gilrs(0), raw)));
    task
}

/// Alpha's panel open and still, with no controller used yet.
pub(super) fn open_panel() -> (tempfile::TempDir, App) {
    let (home, mut app) = ready();
    // Leaves Panel unbound and RT on nothing.
    app.input.buttons.insert(PadAction::Last, PadButton::Rs);
    let _ = app.update(Message::OpenCard("alpha".into()));
    app.panel_motion.snap(true);
    assert!(app.panel_open);
    (home, app)
}

fn edit(app: &mut App, change: impl Fn(&mut Card)) {
    let mut cards = app.cards.clone();
    for card in &mut cards {
        change(card);
    }
    app.merge(cards);
}

fn edit_alpha(app: &mut App, change: impl Fn(&mut Card)) {
    edit(app, |card| {
        if card.name == "alpha" {
            change(card);
        }
    });
}

fn hint(app: &App, action: PadAction) -> bool {
    app.panel_hint(action).is_some()
}

/// Whether pressing `raw` presses the panel's button for `action`.
fn press_works(app: &mut App, action: PadAction, raw: Raw, field: Option<&'static str>) -> bool {
    const HELD: &str = "held by the test";
    if let Some(operation) = &mut app.operation {
        operation.status = HELD.into();
    }
    let name = app.selected.clone().expect("a game is selected");
    let starred = favorite(app, &name);
    let open = app.panel_open;
    let task = press(app, raw);
    settle_in(app, task, field);
    match action {
        PadAction::Confirm => app
            .operation
            .as_ref()
            .is_some_and(|operation| operation.name == name && operation.status != HELD),
        PadAction::Favorite => favorite(app, &name) != starred,
        _ => open && !app.panel_open,
    }
}

/// Builds the case once for each button, presses an unbound one to bring the
/// hints up, and checks the button's hint, the bar's, and its own press
/// against `works`, in the order of `ACTIONS`.
fn check(
    name: &str,
    field: Option<&'static str>,
    works: [bool; 3],
    build: impl Fn() -> (tempfile::TempDir, App),
) {
    for ((action, works), raw) in
        ACTIONS
            .into_iter()
            .zip(works)
            .zip([Raw::South, Raw::North, Raw::East])
    {
        let (_home, mut app) = build();
        focus(&mut app);
        let task = press(&mut app, UNBOUND);
        settle_in(&mut app, task, field);
        assert_eq!(app.pad_hint, Some(Style::Xbox), "{name}");
        assert_eq!(hint(&app, action), works, "{name}: {action:?}'s hint");
        if app.panel_open && !app.panel_hidden_by_card() {
            let bar = words(&app.pad_hints());
            match action {
                PadAction::Confirm => assert_eq!(bar.contains(&"Play"), works, "{name}"),
                PadAction::Favorite => assert_eq!(bar.contains(&"Favorite"), works, "{name}"),
                _ => assert!(bar.contains(&"Back"), "{name}"),
            }
        }
        assert_eq!(
            press_works(&mut app, action, raw, field),
            works,
            "{name}: {action:?}'s press"
        );
    }
}

/// `check` on alpha's open panel once `change` is done to it.
fn check_panel(name: &str, works: [bool; 3], change: impl Fn(&mut App)) {
    check(name, None, works, || {
        let (home, mut app) = open_panel();
        change(&mut app);
        (home, app)
    });
}

#[test]
fn play_has_a_hint_only_when_a_would_start_the_game() {
    let no_play = [false, true, true];
    check_panel("playable", [true; 3], |_| ());
    check_panel("running", no_play, |app| {
        edit_alpha(app, |card| card.state = State::Running);
    });
    check_panel("starting", no_play, |app| {
        let _ = app.update(Message::Play);
        assert!(app.operation.is_some());
        edit_alpha(app, |card| card.state = State::Starting);
    });
    check_panel("busy", no_play, |app| {
        edit_alpha(app, |card| card.busy = true);
    });
    check_panel("not installed by Steam", no_play, |app| {
        edit_alpha(app, |card| {
            card.steam = crate::tests::steam_card("", AppState::NotInstalled).steam;
        });
    });
    check_panel("an unfinished GOG download", no_play, |app| {
        edit_alpha(app, |card| {
            card.gog = Some(GogCard {
                gog_id: Some("1".into()),
                unfinished: true,
                blocked_by: None,
                install: true,
                version: None,
            });
        });
    });
    check_panel("an unfinished Epic download", no_play, |app| {
        edit_alpha(app, |card| {
            card.epic = Some(EpicCard {
                app: "App".into(),
                unfinished: Some(wineo_core::epic::game::Work::Install),
                installed_version: None,
                dlc: Vec::new(),
            });
        });
    });
    check_panel("Linux only", no_play, |app| {
        edit_alpha(app, |card| {
            card.refused = Some(wineo_core::capabilities::Feature::Steam);
        });
    });
    check_panel("no target", no_play, |app| {
        edit_alpha(app, |card| {
            card.targets.clear();
            card.default_target = None;
        });
        app.target = None;
    });
    check_panel("another game starting", no_play, |app| {
        let _ = app.update(Message::Select("beta".into()));
        let _ = app.update(Message::Play);
        assert!(app.operation.is_some());
        let _ = app.update(Message::Select("alpha".into()));
        app.panel_motion.snap(true);
    });
}

/// Runs Winetricks in beta's prefix, back on alpha's panel.
fn winetricks_on_beta(app: &mut App) {
    let _ = app.update(Message::OpenTool("beta".into(), Kind::Winetricks));
    let _ = app.update(Message::Tool(
        "beta".into(),
        Kind::Winetricks,
        Event::OpenWinetricks,
    ));
    assert!(app.tool_pages[&("beta".to_owned(), Kind::Winetricks)].busy());
    app.tool_page = None;
    let _ = app.update(Message::OpenCard("alpha".into()));
    if !app.panel_open {
        let _ = app.update(Message::OpenCard("alpha".into()));
    }
    app.panel_motion.snap(true);
}

#[test]
fn winetricks_in_a_shared_prefix_takes_plays_hint() {
    for (shared, name) in [(true, "shared prefix"), (false, "own prefix")] {
        check_panel(name, [!shared, true, true], |app| {
            let root = std::path::Path::new("/no-such-folder/prefixes");
            edit(app, |card| {
                let own = if shared { "one" } else { &card.name };
                card.prefix = Some(root.join(own));
            });
            winetricks_on_beta(app);
        });
    }
}

#[test]
fn an_overlay_takes_all_three_hints() {
    let opens: [(&str, Open); 7] = [
        ("Actions menu", |app| {
            app.action_menu = Some("alpha".into());
        }),
        ("toolbar menu", |app| app.sort_menu = true),
        ("dialog", |app| {
            let _ = app.update(Message::Remove("alpha".into()));
            assert!(app.dialog_open());
        }),
        ("log", |app| app.log_view = true),
        ("version picker", |app| {
            app.version = Some(crate::version_picker::Picker::for_test("alpha".into()));
        }),
        ("Checkup", |app| app.show_checkup_results("alpha")),
        ("settings", |app| {
            let _ = app.update(Message::OpenSettings);
        }),
    ];
    for (name, open) in opens {
        check_panel(name, [false; 3], |app| {
            open(app);
            assert!(app.library_overlay_open(), "{name}");
        });
    }
}

#[test]
fn marks_take_only_closes_hint() {
    check_panel("marked", [true, true, false], |app| {
        app.marked.insert("beta".into());
    });
}

#[test]
fn a_game_the_library_doesnt_show_keeps_only_closes_hint() {
    let only_close = [false, false, true];
    check_panel("filtered out", only_close, |app| {
        let _ = app.update(Message::SearchChanged("gamma".into()));
        assert!(app.panel_open && !app.selected_shown());
    });
    check_panel("in a collapsed section", only_close, |app| {
        group(app, &["a"]);
        let _ = app.update(Message::ToggleSection(SectionKey::Tag("a".into())));
        assert!(app.panel_open && !app.selected_shown());
    });
}

/// Groups by Tag, with alpha in `tags` and the others in b.
fn group(app: &mut App, tags: &[&str]) {
    app.group = wineo_core::library::GroupBy::Tag;
    edit(app, |card| {
        card.tags = if card.name == "alpha" {
            tags.iter().map(|tag| (*tag).to_owned()).collect()
        } else {
            vec!["b".into()]
        };
    });
}

#[test]
fn a_second_copy_in_view_keeps_the_hints_and_the_bars_favorite() {
    let collapse_one = |app: &mut App| {
        group(app, &["a", "b"]);
        let _ = app.update(Message::ToggleSection(SectionKey::Tag("a".into())));
        assert!(app.header_cursor().is_some(), "the cursor is on a's header");
        assert!(app.selected_shown());
    };
    check_panel("one copy collapsed", [true; 3], collapse_one);
    // Mark keeps its own rule there, and so does Favorite with no panel.
    let (_home, mut app) = open_panel();
    collapse_one(&mut app);
    tap(&mut app, UNBOUND);
    assert_eq!(
        words(&app.pad_hints()),
        ["Play", "Back", "Favorite", "Random", "Page"]
    );
    app.close_panel();
    assert!(app.header_cursor().is_some());
    assert!(!words(&app.pad_hints()).contains(&"Favorite"));
}

#[test]
fn a_panel_a_coverflow_card_hides_has_no_hints() {
    check("hidden by a card", None, [false; 3], || {
        let (home, mut app) = coverflow_ready();
        app.input.buttons.insert(PadAction::Last, PadButton::Rs);
        tap(&mut app, Raw::DPadRight);
        tap(&mut app, Raw::South);
        app.panel_motion.snap(true);
        assert!(hint(&app, PadAction::Confirm), "on the game before it");
        tap(&mut app, Raw::DPadRight);
        assert!(app.panel_open && app.panel_hidden_by_card());
        (home, app)
    });
}

#[test]
fn a_panel_sliding_open_has_its_hints_and_one_sliding_shut_has_none() {
    let (_home, mut app) = ready();
    tap(&mut app, UNBOUND);
    let closed = words(&app.pad_hints());
    assert!(closed.contains(&"Open"));
    // Sliding open, the buttons already work.
    for (action, raw) in ACTIONS.into_iter().zip([Raw::South, Raw::North, Raw::East]) {
        let (_home, mut app) = ready();
        tap(&mut app, Raw::South);
        assert!(app.panel_open && app.panel_motion.active());
        assert!(hint(&app, action), "{action:?}");
        assert_eq!(
            words(&app.pad_hints()),
            ["Play", "Back", "Favorite", "Mark", "Random", "Page"]
        );
        assert!(press_works(&mut app, action, raw, None), "{action:?}");
    }
    // Sliding shut, A opens the panel again rather than playing.
    tap(&mut app, Raw::South);
    app.panel_motion.snap(true);
    tap(&mut app, Raw::East);
    assert!(!app.panel_open && app.panel_motion.active());
    assert!(ACTIONS.into_iter().all(|action| !hint(&app, action)));
    assert_eq!(words(&app.pad_hints()), closed);
    assert!(!press_works(&mut app, PadAction::Confirm, Raw::South, None));
    assert!(app.panel_open);
}

/// The one press that works with no hint: Checkup leaves Back alone while
/// the search has focus.
#[test]
fn back_closes_the_panel_from_checkup_in_the_search_with_no_hint() {
    let search = Some(crate::SEARCH_ID);
    let (_home, mut app) = open_panel();
    app.show_checkup_results("alpha");
    let task = press(&mut app, UNBOUND);
    settle_in(&mut app, task, search);
    assert!(app.checkup_visible() && app.pad_hint.is_some());
    assert!(ACTIONS.into_iter().all(|action| !hint(&app, action)));
    assert!(press_works(&mut app, PadAction::Back, Raw::East, search));
}

#[test]
fn a_focused_search_keeps_only_closes_hint_even_after_an_unbound_button() {
    check(
        "search focused",
        Some(crate::SEARCH_ID),
        [false, false, true],
        open_panel,
    );
}

/// The check's messages among what `task` sends, and everything else.
fn split(app: &App, task: Task<Message>, field: Option<&'static str>) -> [Vec<Message>; 2] {
    let (asked, others) = outputs_in(app, task, field)
        .into_iter()
        .partition(|message| matches!(message, Message::PadTextFocus(..)));
    [asked, others]
}

#[test]
fn every_press_that_shows_the_hints_asks_about_focus_and_none_waits_for_it() {
    type Acted = fn(&App) -> bool;
    let presses: [(&str, Raw, Acted); 5] = [
        ("unbound", UNBOUND, |app| app.panel_open),
        ("Back", Raw::East, |app| !app.panel_open),
        ("Fullscreen", Raw::Start, |app| {
            app.fullscreen == crate::fullscreen::Owner::User
        }),
        ("Favorite", Raw::North, |app| favorite(app, "alpha")),
        ("a move", Raw::DPadRight, |app| {
            app.selected.as_deref() == Some("beta")
        }),
    ];
    for (name, raw, acted) in presses {
        let (_home, mut app) = open_panel();
        let task = press(&mut app, raw);
        let sent = outputs_in(&app, task, None);
        let (asked, others): (Vec<_>, Vec<_>) = sent
            .iter()
            .cloned()
            .partition(|message| matches!(message, Message::PadTextFocus(..)));
        assert_eq!(asked.len(), 1, "{name}");
        // The check goes out beside the press's own messages, not first.
        assert!(
            others.is_empty() || !matches!(sent[0], Message::PadTextFocus(..)),
            "{name}: {sent:?}"
        );
        // The press is done with the check still out.
        for message in others {
            let next = app.update(message);
            let [_, more] = split(&app, next, None);
            for message in more {
                let _ = app.update(message);
            }
        }
        assert!(acted(&app), "{name}");
        assert_eq!(app.pad_text_focused, None, "{name}");
    }
    // The stick, and presses an overlay takes: one and then Back.
    let (_home, mut app) = open_panel();
    let stick = app.update(Message::Pad(PadEvent::Stick(PadId::Gilrs(0), Axis::X, 0.9)));
    assert_eq!(split(&app, stick, None)[0].len(), 1);
    app.sort_menu = true;
    for raw in [Raw::South, Raw::East] {
        let task = press(&mut app, raw);
        assert_eq!(split(&app, task, None)[0].len(), 1, "{raw:?}");
    }
    assert!(!app.sort_menu);
    // A press that shows no hints has nothing to ask for.
    app.input.hint_bar = false;
    let task = press(&mut app, UNBOUND);
    assert!(split(&app, task, None)[0].is_empty());
}

/// Presses the unbound button and holds back the answer to its check.
fn ask(app: &mut App, field: Option<&'static str>) -> Message {
    let task = press(app, UNBOUND);
    let [mut asked, _] = split(app, task, field);
    asked.pop().expect("the check's answer")
}

#[test]
fn only_the_newest_focus_answer_counts_and_none_after_the_hints_clear() {
    let shown = |app: &App| ACTIONS.map(|action| hint(app, action));
    let (_home, mut app) = open_panel();
    let free = ask(&mut app, None);
    assert_eq!(shown(&app), [false, false, true], "not answered yet");
    // An older answer changes nothing, before or after the newest.
    let field = ask(&mut app, Some(crate::SEARCH_ID));
    let _ = app.update(free.clone());
    assert_eq!(shown(&app), [false, false, true], "an older answer");
    let _ = app.update(field);
    let _ = app.update(free);
    assert_eq!(shown(&app), [false, false, true], "in a field");
    let free = ask(&mut app, None);
    assert_eq!(shown(&app), [false, false, true], "the last answer stays");
    let _ = app.update(free);
    assert_eq!(shown(&app), [true; 3]);

    // An answer from before the hints cleared says nothing about now: the
    // click that cleared them may have gone into the search.
    let late = ask(&mut app, None);
    let _ = app.update(Message::Pressed);
    let _ = app.update(late.clone());
    assert_eq!(shown(&app), [false; 3], "the hints are gone");
    let field = ask(&mut app, Some(crate::SEARCH_ID));
    assert_eq!(shown(&app), [false, false, true], "asked again");
    let _ = app.update(late);
    assert_eq!(shown(&app), [false, false, true], "a late answer");
    let _ = app.update(field);
    assert_eq!(shown(&app), [false, false, true]);
}

/// Every update can be followed by a frame, so each one is checked.
#[test]
fn a_press_while_the_hints_are_up_never_takes_play_or_favorite_away() {
    fn steady(app: &mut App, message: Message, name: &str) {
        let task = app.update(message);
        assert!(hint(app, PadAction::Confirm), "{name}");
        assert!(hint(app, PadAction::Favorite), "{name}");
        let bar = words(&app.pad_hints());
        assert!(bar.contains(&"Play") && bar.contains(&"Favorite"), "{name}");
        for message in outputs_in(app, task, None) {
            if matches!(
                message,
                Message::PadKey(..) | Message::PadTextFocus(..) | Message::KeyWithFocus(..)
            ) {
                steady(app, message, name);
            }
        }
    }
    let (_home, mut app) = open_panel();
    let start = std::time::Instant::now();
    app.pad_clock = Some(start);
    tap(&mut app, UNBOUND);
    let pad = PadId::Gilrs(0);
    for raw in [UNBOUND, Raw::North, Raw::DPadRight] {
        let name = format!("{raw:?}");
        steady(&mut app, Message::Pad(PadEvent::Pressed(pad, raw)), &name);
        if raw == Raw::DPadRight {
            assert_eq!(app.selected.as_deref(), Some("beta"));
            app.pad_clock = app.pads.repeat_due();
            let repeat = Message::PadRepeat(app.pad_wake.generation());
            steady(&mut app, repeat, "a repeat");
            assert_eq!(app.selected.as_deref(), Some("gamma"));
        }
        steady(&mut app, Message::Pad(PadEvent::Released(pad, raw)), &name);
    }
}

#[test]
fn the_hints_clear_when_the_controller_stops_counting() {
    let gone = |app: &mut App, name: &str| {
        assert!(!app.pad_gate_open(), "{name}");
        assert_eq!(app.pad_hint, None, "{name}");
        assert!(app.pad_hint_view().is_none(), "{name}");
        for action in ACTIONS {
            assert!(!hint(app, action), "{name}");
        }
        // Presses do nothing and don't bring them back.
        for (action, raw) in ACTIONS.into_iter().zip([Raw::South, Raw::North, Raw::East]) {
            assert!(!press_works(app, action, raw, None), "{name}: {action:?}");
        }
        assert_eq!(app.pad_hint, None, "{name}");
    };
    let shown = || {
        let (home, mut app) = open_panel();
        tap(&mut app, UNBOUND);
        assert!(ACTIONS.into_iter().all(|action| hint(&app, action)));
        (home, app)
    };
    let (_home, mut app) = shown();
    let id = app.main_window.unwrap();
    let _ = app.update(Message::Window(id, window::Event::Unfocused));
    gone(&mut app, "unfocused");
    // Focus alone doesn't bring them back, and the next press does.
    focus(&mut app);
    assert_eq!(app.pad_hint, None);
    tap(&mut app, UNBOUND);
    assert!(hint(&app, PadAction::Confirm));

    let (_home, mut app) = shown();
    assert!(press_works(&mut app, PadAction::Confirm, Raw::South, None));
    gone(&mut app, "launched");
}

#[test]
fn the_hints_follow_a_remap_and_the_controllers_buttons() {
    // Play on X, and Close on Menu.
    let (_home, mut app) = open_panel();
    app.input.buttons.insert(PadAction::Confirm, PadButton::X);
    app.input.buttons.insert(PadAction::Back, PadButton::Start);
    tap(&mut app, UNBOUND);
    assert_eq!(
        app.panel_hint(PadAction::Confirm),
        Some((Style::Xbox, PadButton::X))
    );
    assert_eq!(
        app.panel_hint(PadAction::Back),
        Some((Style::Xbox, PadButton::Start))
    );
    assert!(!press_works(&mut app, PadAction::Confirm, Raw::South, None));
    assert!(press_works(&mut app, PadAction::Confirm, Raw::West, None));

    // Confirm takes the star's button, which leaves the star none.
    let (_home, mut app) = open_panel();
    app.input.buttons.insert(PadAction::Confirm, PadButton::Y);
    assert_eq!(app.input.bindings().button(PadAction::Favorite), None);
    tap(&mut app, UNBOUND);
    assert!(!hint(&app, PadAction::Favorite));
    assert!(!words(&app.pad_hints()).contains(&"Favorite"));
    assert_eq!(
        app.panel_hint(PadAction::Confirm),
        Some((Style::Xbox, PadButton::Y))
    );
    assert!(press_works(&mut app, PadAction::Confirm, Raw::North, None));
    assert!(!favorite(&app, "alpha"));

    // Actions without a button on the panel have none.
    assert_eq!(app.panel_hint(PadAction::Mark), None);
}

#[test]
fn a_gamecube_pad_has_no_hint_for_a_button_it_lacks() {
    let (_home, mut app) = adapter_ready();
    let port = PadId::Adapter(0);
    let _ = app.update(Message::OpenCard("alpha".into()));
    app.panel_motion.snap(true);
    let _ = adapter_pad(&mut app, PadEvent::Connected(port, adapter::port_info(0)));
    app.input.buttons.insert(PadAction::Confirm, PadButton::Rs);
    app.input.buttons.insert(PadAction::Mark, PadButton::A);
    // Up from the first row moves nowhere.
    let task = adapter_pad(&mut app, PadEvent::Pressed(port, Raw::DPadUp));
    settle(&mut app, task);
    assert_eq!(app.selected.as_deref(), Some("alpha"));
    assert_eq!(app.pad_hint, Some(Style::GameCube));
    assert!(!hint(&app, PadAction::Confirm));
    assert_eq!(
        app.panel_hint(PadAction::Favorite),
        Some((Style::GameCube, PadButton::Y))
    );
    assert!(hint(&app, PadAction::Back));
    // The pad's A, on another action here, doesn't play.
    let task = adapter_pad(&mut app, PadEvent::Pressed(port, Raw::South));
    settle(&mut app, task);
    assert!(app.operation.is_none());
}

#[test]
fn the_switches_take_the_hints_away() {
    let (_home, mut app) = open_panel();
    app.input.hint_bar = false;
    tap(&mut app, UNBOUND);
    assert!(ACTIONS.into_iter().all(|action| !hint(&app, action)));
    assert!(press_works(&mut app, PadAction::Favorite, Raw::North, None));

    let (_home, mut app) = open_panel();
    app.input.controller = false;
    tap(&mut app, UNBOUND);
    for (action, raw) in ACTIONS.into_iter().zip([Raw::South, Raw::North, Raw::East]) {
        assert!(!hint(&app, action));
        assert!(!press_works(&mut app, action, raw, None), "{action:?}");
    }
}

/// The view asks for the hints on every frame, so they go by the stored
/// facts, as the button does, while the launch looks again.
#[cfg(unix)]
#[test]
fn plays_hint_reads_the_stored_facts_and_the_launch_reads_the_disk() {
    let (home, mut app) = open_panel();
    let folder = |name: &str| {
        let path = home.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (one, two) = (folder("one"), folder("two"));
    let link = home.path().join("link");
    std::os::unix::fs::symlink(&two, &link).unwrap();
    edit(&mut app, |card| {
        card.prefix = Some(if card.name == "alpha" {
            link.clone()
        } else {
            one.clone()
        });
    });
    winetricks_on_beta(&mut app);
    focus(&mut app);
    // Alpha's prefix becomes beta's behind the app's back.
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&one, &link).unwrap();
    tap(&mut app, UNBOUND);
    assert!(hint(&app, PadAction::Confirm));
    assert!(!press_works(&mut app, PadAction::Confirm, Raw::South, None));
}
