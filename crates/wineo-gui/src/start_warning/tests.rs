use std::fs;

use iced::keyboard::Modifiers;
use iced::{Rectangle, Size};
use serde_json::json;

use super::*;
use crate::OperationKind;
use crate::layout_probe::{probe, texts};
use crate::pad::{PadEvent, PadId, Raw};
use crate::panel_buttons::tests::{Window, window};
use crate::panel_details::tests::{anticheat_list, lay_down};

const NOTE: &str = "Its anti-cheat (BattlEye) doesn't work on Linux, according to \
     AreWeAntiCheatYet. Parts without it, like a story mode, may still run.";

const CHANGED: &str = "alpha changed, so it wasn't started.";

fn answer(paths: &Paths, lookup: bool) {
    library::set_details_lookup(paths, lookup).unwrap();
}

/// Alpha's panel, with alpha on disk and on the list, after a yes.
fn listed() -> Window {
    let mut window = window();
    let paths = window.app.paths.clone();
    lay_down(&paths, "alpha", "");
    lay_down(&paths, "beta", "");
    anticheat_list(
        &paths,
        json!([{"name": "alpha", "slug": "a", "status": "Broken",
        "anticheats": ["BattlEye"]}]),
    );
    answer(&paths, true);
    window.app.set_lookup(library::load(&paths).details);
    window
}

/// Applies `message` and all the app does about the question by itself. A
/// game that starts isn't run.
fn follow(window: &mut Window, message: Message) {
    let task = window.app.update(message);
    follow_task(window, task);
}

fn follow_task(window: &mut Window, task: Task<Message>) {
    if window.app.operation.is_some() {
        return;
    }
    let mut next = Vec::new();
    crate::test_tasks::each_action(task, |action| match action {
        iced_runtime::Action::Output(
            message @ (Message::StartWarning(_)
            | Message::PadKey(..)
            | Message::PadTextFocus(..)
            | Message::KeyWithFocus(..)
            | Message::SpaceFocus(_)),
        ) => next.push(message),
        iced_runtime::Action::Widget(operation) => {
            window.laid(|laid| laid.run_everywhere(operation));
        }
        _ => {}
    });
    for message in next {
        follow(window, message);
    }
}

/// A controller's press, and what it leads to.
fn press(window: &mut Window, raw: Raw) {
    let pad = PadId::Gilrs(0);
    follow(window, Message::Pad(PadEvent::Pressed(pad, raw)));
    follow(window, Message::Pad(PadEvent::Released(pad, raw)));
}

fn is_open(window: &Window) -> bool {
    window.app.start_warning.is_open()
}

fn started(window: &Window) -> Option<&str> {
    let operation = window.app.operation.as_ref()?;
    assert_eq!(operation.kind, OperationKind::Start);
    Some(&operation.name)
}

fn accepted(window: &Window) -> Vec<String> {
    let mut library = library::load(&window.app.paths);
    let entry = library.environments.remove("alpha").unwrap_or_default();
    entry.anticheat_accepted
}

fn notice(window: &Window) -> Option<&str> {
    let (text, _) = window.app.feature_notice.as_ref()?;
    Some(text.as_str())
}

fn focused(window: &mut Window, id: &'static str) -> bool {
    window.focused() == [Id::new(id)]
}

#[test]
fn every_way_to_start_a_game_asks_first() {
    type Press = fn(&mut App) -> Task<Message>;
    let ways: [(&str, Press); 5] = [
        ("Play", |app| app.update(Message::Play)),
        ("Enter", |app| {
            app.update(Message::Key(
                Key::Named(Named::Enter),
                Modifiers::empty(),
                iced::event::Status::Ignored,
            ))
        }),
        ("a double click", |app| {
            app.update(Message::DoubleClick("alpha".into()))
        }),
        ("the tray", |app| {
            app.update(Message::Tray(crate::tray::Event::Play("alpha".into())))
        }),
        ("a launch from the add flow", App::start_selected),
    ];
    for layout in library::ViewLayout::ALL {
        for (way, press) in ways {
            let mut window = listed();
            window.app.layout = layout;
            let task = press(&mut window.app);
            assert!(!is_open(&window), "{way}: the list is read elsewhere");
            follow_task(&mut window, task);
            assert!(is_open(&window), "{way} in {layout:?}");
            assert_eq!(started(&window), None, "{way}");
            assert!(focused(&mut window, CANCEL_ID), "{way}");
            let shown = texts(window.app.view(), window.app.window_size);
            for words in ["alpha may not work online", NOTE] {
                assert!(shown.iter().any(|text| text == words), "{way}: {shown:?}");
            }
        }
    }
}

#[test]
fn a_controllers_play_asks_and_the_controller_answers() {
    for (towards, starts) in [(None, false), (Some(Raw::DPadRight), true)] {
        let mut window = listed();
        press(&mut window, Raw::South);
        assert!(is_open(&window));
        assert_eq!(started(&window), None);
        if let Some(raw) = towards {
            press(&mut window, raw);
            assert!(focused(&mut window, START_ID));
        }
        press(&mut window, Raw::South);
        assert_eq!(started(&window), starts.then_some("alpha"));
        assert!(!is_open(&window));
    }

    let mut window = listed();
    follow(&mut window, Message::Play);
    window.tap(Raw::DPadRight);
    window.tap(Raw::DPadLeft);
    assert!(focused(&mut window, CANCEL_ID));
    // Up and down go nowhere, and not to the library behind.
    window.tap(Raw::DPadDown);
    assert!(focused(&mut window, CANCEL_ID));
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    window.tap(Raw::South);
    assert!(!is_open(&window));
    follow(&mut window, Message::Play);
    window.tap(Raw::East);
    assert!(!is_open(&window));
    assert!(window.app.panel_open, "back closes only the question");
    assert_eq!(started(&window), None);
}

#[test]
fn a_start_is_remembered_over_a_restart_and_asks_no_more() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    follow(&mut window, Message::StartWarning(Event::Start));
    assert_eq!(started(&window), Some("alpha"));
    assert!(!is_open(&window));
    assert_eq!(accepted(&window), ["a"]);

    window.app.operation = None;
    follow(&mut window, Message::Play);
    assert_eq!(started(&window), Some("alpha"));
    assert!(!is_open(&window));

    // Nothing in the app remembers it: another one reads it.
    let again = listed();
    fs::copy(
        window.app.paths.library_file(),
        again.app.paths.library_file(),
    )
    .unwrap();
    let mut again = again;
    follow(&mut again, Message::Play);
    assert_eq!(started(&again), Some("alpha"));

    // Another entry for the same game is another warning.
    window.app.operation = None;
    anticheat_list(
        &window.app.paths,
        json!([
            {"name": "alpha", "slug": "a", "status": "Broken"},
            {"name": "alpha", "slug": "b", "status": "Broken"},
        ]),
    );
    follow(&mut window, Message::Play);
    assert!(is_open(&window));
}

#[test]
fn a_game_that_left_the_list_is_asked_about_when_its_back() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    follow(&mut window, Message::StartWarning(Event::Start));
    assert_eq!(accepted(&window), ["a"]);
    window.app.operation = None;
    // Core forgets the yes once a list without the game comes.
    let cleared = library::Entry::default();
    library::put(&window.app.paths, "alpha", Some(&cleared)).unwrap();
    follow(&mut window, Message::Play);
    assert!(is_open(&window));
    assert_eq!(started(&window), None);
}

#[test]
fn cancel_saves_and_starts_nothing() {
    type Press = fn(&mut Window);
    let ways: [(&str, Press); 3] = [
        ("Cancel", |window| window.click(Id::new(CANCEL_ID))),
        ("Escape", |window| window.key(Named::Escape)),
        ("Enter on it", |window| window.key(Named::Enter)),
    ];
    for (way, press) in ways {
        let mut window = listed();
        let before = fs::read(window.app.paths.library_file()).unwrap();
        follow(&mut window, Message::Play);
        press(&mut window);
        assert!(!is_open(&window), "{way}");
        assert_eq!(started(&window), None, "{way}");
        let after = fs::read(window.app.paths.library_file()).unwrap();
        assert_eq!(before, after, "{way}");
        assert!(window.app.panel_open, "{way}");
        // And it asks again.
        follow(&mut window, Message::Play);
        assert!(is_open(&window), "{way}");
    }
}

#[test]
fn only_the_question_takes_keys_and_presses_while_its_open() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    window.key(Named::Tab);
    assert!(focused(&mut window, START_ID));
    window.key(Named::Tab);
    assert!(focused(&mut window, CANCEL_ID));
    window.key_with(Key::Named(Named::Tab), Modifiers::SHIFT);
    assert!(focused(&mut window, START_ID));
    window.key(Named::ArrowRight);
    for message in [
        Message::Select("beta".into()),
        Message::ClosePanel,
        Message::Play,
        Message::Section(crate::sidebar::Section::Downloads),
    ] {
        let _ = window.app.update(message);
    }
    assert!(is_open(&window));
    assert!(window.app.panel_open);
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    assert_eq!(window.app.section, crate::sidebar::Section::Library);
    assert_eq!(started(&window), None);
}

#[test]
fn without_a_yes_or_a_reason_a_game_starts_at_once() {
    type Change = fn(&mut Window);
    let cases: [(&str, bool, Change); 5] = [
        ("no answer", true, |window| {
            window.app.set_lookup(library::Details::default());
        }),
        ("a no", true, |window| {
            answer(&window.app.paths, false);
            let details = library::load(&window.app.paths).details;
            window.app.set_lookup(details);
        }),
        ("no list", false, |window| {
            fs::remove_file(window.app.paths.details_dir().join("anticheat.json")).unwrap();
        }),
        ("a game that works", false, |window| {
            anticheat_list(
                &window.app.paths,
                json!([{"name": "alpha", "slug": "a", "status": "Supported"}]),
            );
        }),
        ("a Mac", false, |window| {
            window.app.capabilities = Capabilities::MACOS;
        }),
    ];
    for (case, at_once, change) in cases {
        let mut window = listed();
        change(&mut window);
        let task = window.app.update(Message::Play);
        assert_eq!(started(&window).is_some(), at_once, "{case}");
        follow_task(&mut window, task);
        assert_eq!(started(&window), Some("alpha"), "{case}");
        assert!(!is_open(&window), "{case}");
    }
}

#[test]
fn a_question_that_isnt_so_any_more_closes_and_says_why_nothing_starts() {
    type Change = fn(&mut App);
    let changes: [(&str, Change); 4] = [
        ("another number", |app| {
            let number = library::AppId::parse("570");
            library::set_app_id_for(&app.paths, "alpha", None, number).unwrap();
        }),
        ("off the list", |app| anticheat_list(&app.paths, json!([]))),
        ("another entry", |app| {
            let now = json!([{"name": "alpha", "slug": "b", "status": "Broken"}]);
            anticheat_list(&app.paths, now);
        }),
        ("turned off", |app| {
            app.set_lookup(library::Details::default());
        }),
    ];
    for (case, change) in changes {
        // What's read while it's open closes it.
        let mut window = listed();
        follow(&mut window, Message::Play);
        change(&mut window.app);
        let task = window.app.recheck_start_warning();
        follow_task(&mut window, task);
        assert!(!is_open(&window), "{case}");
        assert_eq!(started(&window), None, "{case}");
        let says = (case != "turned off").then_some(CHANGED);
        assert_eq!(notice(&window), says, "{case}");
    }
    for (case, change) in &changes[..3] {
        // And Start anyway looks for itself.
        let mut window = listed();
        follow(&mut window, Message::Play);
        change(&mut window.app);
        follow(&mut window, Message::StartWarning(Event::Start));
        assert!(!is_open(&window), "{case}");
        assert_eq!(started(&window), None, "{case}");
        assert_eq!(accepted(&window), [""; 0], "{case}");
        assert_eq!(notice(&window), Some(CHANGED), "{case}");
    }

    // The target goes, before or after Start anyway.
    for saving in [false, true] {
        let mut window = listed();
        follow(&mut window, Message::Play);
        let task = saving.then(|| window.app.update(Message::StartWarning(Event::Start)));
        window.edit(|card| {
            card.targets = vec!["editor".into()];
            card.default_target = Some("editor".into());
        });
        let task = task.unwrap_or_else(|| window.app.recheck_start_warning());
        follow_task(&mut window, task);
        assert!(!is_open(&window));
        assert_eq!(started(&window), None);
        assert_eq!(notice(&window), Some(CHANGED), "{saving}");
    }

    // News of something else leaves it, with what the list says now.
    let mut window = listed();
    follow(&mut window, Message::Play);
    anticheat_list(
        &window.app.paths,
        json!([{"name": "alpha", "slug": "a",
        "status": "Denied", "anticheats": ["Ricochet"]}]),
    );
    let task = window.app.recheck_start_warning();
    follow_task(&mut window, task);
    let question = window.app.start_warning.open.as_ref().unwrap();
    assert_eq!(question.warning.anticheat.names, ["Ricochet"]);
    assert_eq!(notice(&window), None);
}

#[test]
fn a_new_list_checks_the_open_question() {
    use crate::game_lookup::Event as Lookup;
    use wineo_core::details::{Store, StoreId};
    // A turn's news of another game can come with a new list too.
    let other = StoreId::new(Store::Gog, "1").unwrap();
    for news in [Lookup::Turned, Lookup::Found(vec![other])] {
        let mut window = listed();
        follow(&mut window, Message::Play);
        anticheat_list(&window.app.paths, json!([]));
        follow(&mut window, Message::Lookup(news.clone()));
        assert!(!is_open(&window), "{news:?}");
    }
}

#[test]
fn a_library_read_again_checks_the_open_question() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    let cards = window.app.cards.clone();
    follow(&mut window, Message::Loaded(Ok(cards.clone())));
    assert!(is_open(&window), "nothing changed");
    let number = library::AppId::parse("570");
    library::set_app_id_for(&window.app.paths, "alpha", None, number).unwrap();
    follow(&mut window, Message::Loaded(Ok(cards)));
    assert!(!is_open(&window));
    assert_eq!(started(&window), None);
}

#[test]
fn what_was_pressed_starts_whatever_is_picked_meanwhile() {
    type Leave = fn(&mut App) -> Task<Message>;
    let ways: [(&str, Leave); 3] = [
        ("the panel closes", |app| app.update(Message::ClosePanel)),
        ("another game", |app| {
            app.update(Message::OpenCard("beta".into()))
        }),
        ("another target", |app| {
            app.update(Message::TargetPicked("game".into()))
        }),
    ];
    for (way, leave) in ways {
        for warned in [true, false] {
            let mut window = listed();
            window.edit(|card| {
                card.targets = vec!["game".into(), "editor".into()];
                card.default_target = Some("game".into());
            });
            if !warned {
                anticheat_list(&window.app.paths, json!([]));
            }
            let _ = window.app.update(Message::TargetPicked("editor".into()));
            let look = window.app.update(Message::Play);
            drop(leave(&mut window.app));
            follow_task(&mut window, look);
            if warned {
                let question = window.app.start_warning.open.as_ref().expect(way);
                assert_eq!(question.start.target, "editor", "{way}");
                follow(&mut window, Message::StartWarning(Event::Start));
            }
            assert_eq!(started(&window), Some("alpha"), "{way}, {warned}");
        }
    }

    // A target that's gone by then starts nothing.
    let mut window = listed();
    let look = window.app.update(Message::Play);
    window.edit(|card| {
        card.targets = vec!["editor".into()];
        card.default_target = Some("editor".into());
    });
    follow_task(&mut window, look);
    assert!(!is_open(&window));
    assert_eq!(started(&window), None);
}

#[test]
fn an_answer_for_an_earlier_question_or_look_counts_for_nothing() {
    let mut window = listed();
    let first = window.app.update(Message::Play);
    let second = window.app.update(Message::Play);
    follow_task(&mut window, first);
    assert!(!is_open(&window), "an older press");
    follow_task(&mut window, second);
    assert!(is_open(&window));
    let question = window.app.start_warning.questions;
    follow(
        &mut window,
        Message::StartWarning(Event::Accepted(question.wrapping_sub(1), true)),
    );
    assert!(is_open(&window));
    assert_eq!(started(&window), None);

    // A game that can't start by the time the look is back.
    let mut window = listed();
    let look = window.app.update(Message::Play);
    window.edit(|card| card.busy = true);
    follow_task(&mut window, look);
    assert!(!is_open(&window));
    assert_eq!(started(&window), None);
}

#[test]
fn nothing_closes_it_while_start_anyway_is_saved() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    let saving = window.app.update(Message::StartWarning(Event::Start));
    assert!(window.app.start_warning.saving());
    assert!(window.app.library_writes_pending());
    assert_eq!(window.app.abandoned_work(), ["a library write"]);
    follow(&mut window, Message::StartWarning(Event::Cancel));
    let _ = window.app.update(Message::StartWarning(Event::Start));
    assert!(is_open(&window));
    follow_task(&mut window, saving);
    assert_eq!(started(&window), Some("alpha"));
}

#[test]
fn a_start_that_cant_be_saved_goes_ahead_and_asks_next_time() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut window = listed();
    follow(&mut window, Message::Play);
    let folder = window.app.paths.library_file().parent().unwrap().to_owned();
    let set = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    set(0o500);
    follow(&mut window, Message::StartWarning(Event::Start));
    set(0o700);
    assert_eq!(started(&window), Some("alpha"));
    window.app.operation = None;
    follow(&mut window, Message::Play);
    assert!(is_open(&window));
}

#[test]
fn the_tray_asks_in_the_window_over_a_section_and_not_over_a_page() {
    use crate::sidebar::Section;
    let play = || Message::Tray(crate::tray::Event::Play("alpha".into()));
    let mut window = listed();
    crate::tray::tests::with_tray(&mut window.app);
    window.app.desktop.close = library::CloseWindow::Tray;
    let close = window.app.window_event(iced::window::Event::CloseRequested);
    let _ = window.app.update(close);
    assert_eq!(window.app.main_window, None);
    follow(&mut window, play());
    assert!(window.app.main_window.is_some(), "the question needs it");
    assert!(is_open(&window));
    // Once more only brings it up again.
    let question = window.app.start_warning.questions;
    follow(&mut window, play());
    assert!(is_open(&window));
    assert_eq!(window.app.start_warning.questions, question);
    assert!(window.app.feature_notice.is_none());

    for section in [
        Section::Checkup,
        Section::Downloads,
        Section::Snapshots,
        Section::Trash,
    ] {
        let mut window = listed();
        drop(window.app.update(Message::Section(section)));
        follow(&mut window, play());
        assert!(is_open(&window), "{section:?}");
        assert!(window.app.feature_notice.is_none(), "{section:?}");
        assert_eq!(window.app.section, section, "it stays where it was");
        let shown = texts(window.app.view(), window.app.window_size);
        assert!(shown.iter().any(|text| text == NOTE), "{section:?}");
        // The keys and the controller are the question's.
        assert!(focused(&mut window, CANCEL_ID), "{section:?}");
        window.key(Named::Tab);
        assert!(focused(&mut window, START_ID), "{section:?}");
        window.key(Named::Escape);
        assert!(!is_open(&window), "{section:?}");
        assert_eq!(window.app.section, section);
        assert_eq!(started(&window), None);
        follow(&mut window, play());
        press(&mut window, Raw::DPadRight);
        press(&mut window, Raw::South);
        assert_eq!(started(&window), Some("alpha"), "{section:?}");
    }

    type Cover = fn(&mut App);
    let covers: [(&str, Cover); 3] = [
        ("Settings", |app| {
            drop(app.update(Message::Section(Section::Settings)));
        }),
        ("a flow", |app| drop(app.update(Message::Add))),
        ("a dialog", |app| app.close_prompt = true),
    ];
    for (cover, open) in covers {
        let mut window = listed();
        open(&mut window.app);
        follow(&mut window, play());
        assert!(!is_open(&window), "{cover}");
        assert_eq!(started(&window), None, "{cover}");
        let notice = window.app.feature_notice.as_ref().map(|(text, _)| text);
        assert_eq!(
            notice.map(|text| text.as_str()),
            Some(crate::tray::play_blocked().as_str()),
            "{cover}"
        );
    }
}

#[test]
fn the_question_fits_small_windows_in_every_language() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    for card in &mut window.app.cards {
        card.display_title =
            "An Exceedingly Long Title: Unbreakablesubtitlethatgoesonandonandonforever".into();
    }
    let question = window.app.start_warning.open.as_mut().unwrap();
    question.warning.anticheat.names = vec!["Easy Anti-Cheat".into(), "BattlEye".into()];
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            for size in [Size::new(400.0, 600.0), Size::new(900.0, 600.0)] {
                window.app.window_size = size;
                let mut view = window.app.start_warning_view().unwrap();
                let frame = Rectangle::with_size(size);
                let laid = probe(&mut view, size);
                assert_eq!(laid.outside(frame), [], "{} {size:?}", language.tag);
                for text in crate::layout_probe::shown(view, size) {
                    let fits = text.line <= text.bounds.width + 1.0;
                    assert!(fits, "{} {size:?}: {text:?}", language.tag);
                }
            }
        });
    }
}

#[test]
fn the_question_is_all_from_catalogs() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    window.app.cards[0].display_title = "balatro".into();
    let question = window.app.start_warning.open.as_mut().unwrap();
    question.warning.anticheat.names = vec!["vossk".into()];
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = crate::language::sweep::Sweep::default();
        let size = Size::new(700.0, 500.0);
        let data = ["balatro", "vossk"];
        for names in [true, false] {
            if !names {
                let question = window.app.start_warning.open.as_mut().unwrap();
                question.warning.anticheat.names.clear();
            }
            let view = window.app.start_warning_view().unwrap();
            sweep.look("the question", view, size, &data);
        }
        sweep.done();
    });
}
