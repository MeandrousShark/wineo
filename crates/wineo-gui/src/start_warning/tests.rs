use std::fs;

use iced::keyboard::Modifiers;
use iced::{Rectangle, Size};
use serde_json::json;
use wineo_core::capabilities::Capabilities;
use wineo_core::library;
use wineo_core::paths::Paths;

use super::*;
use crate::OperationKind;
use crate::layout_probe::{probe, texts};
use crate::pad::{PadEvent, PadId, Raw};
use crate::panel_buttons::tests::{Window, window};
use crate::panel_details::tests::{anticheat_list, lay_down, news};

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
            let sent = window.app.start_warning.dispatched.as_ref().unwrap();
            let want = ("alpha".to_owned(), "editor".to_owned());
            assert_eq!(*sent, want, "{way}, {warned}");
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
    assert_eq!(notice(&window), Some(CHANGED));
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
    let question = window.app.start_warning.open.as_mut().unwrap();
    question.start.title =
        "An Exceedingly Long Title: Unbreakablesubtitlethatgoesonandonandonforever".into();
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
    let question = window.app.start_warning.open.as_mut().unwrap();
    question.start.title = "balatro".into();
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

fn tray(name: &str) -> Message {
    Message::Tray(crate::tray::Event::Play(name.into()))
}

#[test]
fn one_start_is_asked_about_at_a_time() {
    for name in ["alpha", "beta"] {
        for saving in [false, true] {
            let case = format!("{name}, {saving}");
            let mut window = listed();
            crate::tray::tests::with_tray(&mut window.app);
            window.app.desktop.on_start = library::OnStart::Hide;
            follow(&mut window, Message::Play);
            window.key(Named::Tab);
            let save = saving.then(|| window.app.update(Message::StartWarning(Event::Start)));
            let question = window.app.start_warning.questions;
            // Its yes may be on disk already, which would start it at once.
            if name == "alpha" && saving {
                let about = &window
                    .app
                    .start_warning
                    .open
                    .as_ref()
                    .unwrap()
                    .warning
                    .about;
                details::accept_warning(&window.app.paths, about).unwrap();
            }
            follow(&mut window, tray(name));
            assert!(is_open(&window), "{case}");
            assert_eq!(window.app.start_warning.questions, question, "{case}");
            assert_eq!(started(&window), None, "{case}");
            assert!(window.app.main_window.is_some(), "{case}");
            assert!(saving || focused(&mut window, START_ID), "{case}");
            let save =
                save.unwrap_or_else(|| window.app.update(Message::StartWarning(Event::Start)));
            follow_task(&mut window, save);
            assert_eq!(started(&window), Some("alpha"), "{case}");
        }
    }
}

#[test]
fn a_game_that_cant_start_leaves_the_open_question_alone_too() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    for card in &mut window.app.cards {
        card.busy |= card.name == "beta";
    }
    follow(&mut window, tray("beta"));
    assert!(is_open(&window));
    assert_eq!(notice(&window), None);
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
}

#[test]
fn a_warned_game_that_isnt_what_was_pressed_never_starts() {
    use crate::pressed::Runs;
    type Change = fn(&mut Card);
    let id = |digit: &str| library::Id::parse(&digit.repeat(32));
    let changes: [(&str, bool, Change); 4] = [
        ("another game", false, |card| {
            card.id = library::Id::parse(&"b".repeat(32));
        }),
        ("a game without an id", false, |card| card.id = None),
        ("another program", false, |card| {
            let other = Runs::Steam("570".into());
            card.runs = std::sync::Arc::new([("game".to_owned(), other)].into());
        }),
        ("its first tag", true, |card| card.tags = vec!["a".into()]),
    ];
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum When {
        Looking,
        Asking,
        Saving,
    }
    for (case, starts, change) in changes {
        for when in [When::Looking, When::Asking, When::Saving] {
            let case = format!("{case}, {when:?}");
            let mut window = listed();
            let entry = library::Entry {
                id: id("a"),
                ..library::Entry::default()
            };
            library::put(&window.app.paths, "alpha", Some(&entry)).unwrap();
            window.edit(|card| card.id = library::Id::parse(&"a".repeat(32)));
            let mut task = window.app.update(Message::Play);
            if matches!(when, When::Asking | When::Saving) {
                follow_task(&mut window, task);
                task = Task::none();
            }
            if when == When::Saving {
                task = window.app.update(Message::StartWarning(Event::Start));
            }
            window.edit(|card| {
                change(card);
                // The list knows it by its title.
                if !starts {
                    card.display_title = "Another".into();
                }
            });
            if when == When::Asking {
                task = window.app.recheck_start_warning();
            }
            follow_task(&mut window, task);
            if starts {
                let asks = matches!(when, When::Looking | When::Asking);
                assert_eq!(is_open(&window), asks, "{case}");
                assert_eq!(started(&window).is_some(), !asks, "{case}");
                continue;
            }
            assert!(!is_open(&window), "{case}");
            assert_eq!(started(&window), None, "{case}");
            assert_eq!(notice(&window), Some(CHANGED), "{case}");
        }
    }
}

/// Alpha's card as the library has it, and a confirmed start of it.
fn handoff(window: &mut Window) -> Handoff {
    let entry = library::Entry {
        id: library::Id::parse(&"a".repeat(32)),
        ..library::Entry::default()
    };
    library::put(&window.app.paths, "alpha", Some(&entry)).unwrap();
    window.app.cards = crate::library::load_library(&window.app.paths).unwrap();
    follow(window, Message::Play);
    let question = window.app.start_warning.open.as_ref().unwrap();
    window.app.confirmed(question).unwrap()
}

#[test]
fn the_launch_checks_what_was_pressed_and_confirmed() {
    type Change = fn(&Paths);
    fn entry(paths: &Paths, change: impl FnOnce(&mut library::Entry)) {
        let mut entry = library::load(paths).environments.remove("alpha").unwrap();
        change(&mut entry);
        library::put(paths, "alpha", Some(&entry)).unwrap();
    }
    fn config(paths: &Paths, from: &str, to: &str) {
        let path = paths.environment_config("alpha");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from));
        fs::write(path, text.replace(from, to)).unwrap();
    }
    // Whether it starts.
    let changes: [(&str, bool, Change); 12] = [
        ("nothing", true, |_| {}),
        ("another id", false, |paths| {
            entry(paths, |entry| {
                entry.id = library::Id::parse(&"b".repeat(32))
            });
        }),
        ("no id", false, |paths| {
            entry(paths, |entry| entry.id = None);
        }),
        ("another program", false, |paths| {
            config(paths, "game.exe", "other.exe");
        }),
        ("another argument", false, |paths| {
            config(paths, "default = true", "default = true\nargs = ['-x']");
        }),
        ("another prefix", false, |paths| {
            config(paths, "games/alpha", "games/other");
        }),
        ("no such target", false, |paths| {
            config(paths, "targets.game", "targets.editor");
        }),
        ("a setting", true, |paths| {
            config(paths, "default = true", "default = true\ngamemode = true");
        }),
        ("the same program, spelled out", true, |paths| {
            let home = paths.expand("~/games");
            config(paths, "~/games", home.to_str().unwrap());
        }),
        ("another number", false, |paths| {
            entry(paths, |entry| entry.app_id = library::AppId::parse("570"));
        }),
        ("off the list", false, |paths| {
            anticheat_list(paths, json!([]))
        }),
        ("turned off", false, |paths| answer(paths, false)),
    ];
    for (case, starts, change) in changes {
        let mut window = listed();
        config(&window.app.paths, "/games/alpha", "~/games/alpha");
        let handoff = handoff(&mut window);
        assert!(handoff.start.runs.is_some());
        let paths = window.app.paths.clone();
        change(&paths);
        let environment = Environment::load(&paths, "alpha").unwrap();
        assert_eq!(
            handoff.check(&paths, &environment).is_ok(),
            starts,
            "{case}"
        );
    }
}

#[test]
fn a_launch_that_finds_it_changed_runs_nothing_and_says_so() {
    for (gone, canceled) in [(false, false), (true, false), (false, true)] {
        let mut window = listed();
        let hook = window.app.paths.library_file().with_file_name("hook");
        lay_down(
            &window.app.paths,
            "alpha",
            &format!("[hooks]\nbefore = 'touch \"{}\"'", hook.display()),
        );
        let handoff = handoff(&mut window);
        window.app.start_warning.close();
        let start = handoff.start.clone();
        drop(window.app.begin_confirmed(handoff.clone()));
        let paths = window.app.paths.clone();
        if gone {
            fs::remove_file(paths.environment_config("alpha")).unwrap();
        } else {
            answer(&paths, false);
        }
        if canceled {
            let _ = window.app.update(Message::CancelStart);
        }
        let token = wineo_core::cancel::Token::new();
        let result = crate::worker::start_now(
            &paths,
            "alpha",
            "game",
            Some(&handoff),
            &token,
            &token,
            |message| panic!("{message:?}"),
        );
        drop(window.app.update(crate::worker::start_message(
            "alpha".into(),
            Some(start),
            result,
        )));
        assert!(window.app.operation.is_none());
        assert!(window.app.panel_error.is_none());
        assert_eq!(notice(&window), (!canceled).then_some(CHANGED));
        assert!(!hook.exists());
    }
}

#[test]
fn a_tray_start_that_changed_brings_the_window_to_say_so() {
    for from_tray in [true, false] {
        let mut window = listed();
        let start = Start::new(&window.app.cards[0], "game".into(), from_tray);
        window.app.main_window = None;
        drop(
            window
                .app
                .update(Message::StartRefused(Box::new(start), Refused::Changed)),
        );
        assert_eq!(window.app.main_window.is_some(), from_tray);
        assert_eq!(notice(&window), Some(CHANGED));
    }
}

#[test]
fn what_was_confirmed_has_to_be_so_once_its_saved() {
    // Turned off on disk by another program, or here.
    for here in [false, true] {
        let mut window = listed();
        follow(&mut window, Message::Play);
        if !here {
            answer(&window.app.paths, false);
        }
        let save = window.app.update(Message::StartWarning(Event::Start));
        if here {
            window.app.set_lookup(library::Details::default());
        }
        follow_task(&mut window, save);
        assert!(!is_open(&window));
        assert_eq!(started(&window), None, "{here}");
        assert_eq!(notice(&window), Some(CHANGED), "{here}");
        assert_eq!(accepted(&window).is_empty(), !here);
    }

    // And what goes to the launch has it all to check again.
    let mut window = listed();
    follow(&mut window, Message::Play);
    let question = window.app.start_warning.open.as_ref().unwrap();
    let confirmed = window.app.confirmed(question).unwrap();
    assert_eq!(confirmed.about, question.warning.about);
}

#[test]
fn a_game_that_turned_busy_says_so_after_start_anyway() {
    let mut window = listed();
    follow(&mut window, Message::Play);
    let save = window.app.update(Message::StartWarning(Event::Start));
    window.edit(|card| card.busy = true);
    follow_task(&mut window, save);
    assert!(!is_open(&window));
    assert_eq!(started(&window), None);
    let busy = "alpha is busy, so it wasn't started.";
    assert_eq!(notice(&window), Some(busy));
}

#[test]
fn nothing_behind_the_question_gets_any_input() {
    use crate::checkup::{Event as Checkup, Scope};
    use crate::snapshots_page::Event as Snapshots;
    use crate::{downloads_page, trash_page};
    let mut window = listed();
    let input = || {
        let fix = wineo_core::validate::Fix::RecoverSnapshot {
            environment: "alpha".into(),
        };
        [
            Message::Checkup(Checkup::ReviewRecovery(Scope::Global, fix)),
            Message::Checkup(Checkup::ConfirmRecovery(Scope::Global)),
            Message::Checkup(Checkup::DismissRecovery(Scope::Global)),
            Message::Snapshots(Snapshots::Confirm),
            Message::Snapshots(Snapshots::Dismiss),
            Message::Trash(trash_page::Event::CheckAgain),
            Message::Downloads(downloads_page::Event::Refresh),
            Message::SectionClicked(Section::Trash),
            Message::Undo,
            Message::Remove("alpha".into()),
            Message::SnapshotsEnvironment("alpha".into()),
            Message::CopyPortable("alpha".into()),
        ]
    };
    for message in input() {
        assert!(!window.app.message_blocked(&message), "{message:?}");
    }
    follow(&mut window, Message::Play);
    for message in input() {
        assert!(window.app.message_blocked(&message), "{message:?}");
    }
    let news = [
        Message::Snapshots(Snapshots::Finishing(0)),
        Message::Trash(trash_page::Event::Restored(0, Ok(Vec::new()))),
        Message::Downloads(downloads_page::Event::Measured(0, Ok(1))),
        Message::StartWarning(Event::Cancel),
    ];
    for message in news {
        assert!(!window.app.message_blocked(&message), "{message:?}");
    }
}

#[test]
fn focus_never_stays_behind_the_question() {
    let behind = crate::panel::PANEL_PLAY_ID;
    let mut window = listed();
    follow(&mut window, Message::Play);
    for id in [CANCEL_ID, START_ID] {
        follow_task(&mut window, iced::widget::operation::focus(Id::new(id)));
        follow(&mut window, Message::StartWarning(Event::Recheck));
        assert!(focused(&mut window, id), "one that's in it stays");
    }
    follow_task(&mut window, iced::widget::operation::focus(Id::new(behind)));
    assert!(!focused(&mut window, CANCEL_ID) && !focused(&mut window, START_ID));
    follow(&mut window, Message::StartWarning(Event::Recheck));
    assert!(focused(&mut window, CANCEL_ID));
}

#[test]
fn a_page_that_asks_to_confirm_covers_the_trays_play() {
    use crate::checkup::Scope;
    let fix = || wineo_core::validate::Fix::RecoverSnapshot {
        environment: "alpha".into(),
    };
    for page in ["Checkup", "a game's Checkup", "Snapshots"] {
        let mut window = listed();
        match page {
            "Checkup" => {
                drop(window.app.update(Message::Section(Section::Checkup)));
                window.app.ask_recovery(Scope::Global, fix());
            }
            "Snapshots" => {
                drop(window.app.update(Message::Section(Section::Snapshots)));
                window.app.snapshots_page.as_mut().unwrap().ask_recovery();
            }
            _ => window
                .app
                .ask_recovery(Scope::Environment("alpha".into()), fix()),
        }
        let section = window.app.section;
        follow(&mut window, tray("alpha"));
        assert!(!is_open(&window), "{page}");
        assert_eq!(started(&window), None, "{page}");
        assert_eq!(notice(&window), Some("Close this page to play."), "{page}");
        assert_eq!(window.app.section, section, "{page}");
        let confirming = window.app.checkup_recovery_open()
            || window
                .app
                .snapshots_page
                .as_ref()
                .is_some_and(|it| it.reviewing());
        assert!(confirming, "{page}: it's still there");
    }
}

#[test]
fn another_programs_list_reaches_the_open_question() {
    let mut window = listed();
    assert_eq!(window.app.start_warning_watch().units(), 0);
    follow(&mut window, Message::Play);
    assert_eq!(window.app.start_warning_watch().units(), 1);
    let open = window.app.subscription().units();
    anticheat_list(&window.app.paths, json!([]));
    follow(&mut window, Message::StartWarning(Event::Recheck));
    assert!(!is_open(&window));
    assert_eq!(notice(&window), Some(CHANGED));
    assert_eq!(window.app.subscription().units() + 1, open);
}

#[test]
fn a_play_with_nothing_to_ask_compares_nothing() {
    use crate::pressed::Runs;
    // The list doesn't have the game, or its warning was accepted before.
    for accepted in [false, true] {
        let mut window = listed();
        if accepted {
            follow(&mut window, Message::Play);
            follow(&mut window, Message::StartWarning(Event::Start));
            window.app.operation = None;
        } else {
            anticheat_list(&window.app.paths, json!([]));
        }
        let look = window.app.update(Message::Play);
        window.edit(|card| {
            let other = Runs::Steam("570".into());
            card.runs = std::sync::Arc::new([("game".to_owned(), other)].into());
            card.id = library::Id::parse(&"b".repeat(32));
        });
        follow_task(&mut window, look);
        assert_eq!(started(&window), Some("alpha"), "{accepted}");
        assert_eq!(notice(&window), None, "{accepted}");
    }
}

#[test]
fn a_confirmed_start_of_a_game_that_runs_by_then_says_its_busy() {
    use crate::panel::PanelError;
    use crate::worker::{NotStarted, start_message};
    use wineo_core::launch::StartOutcome;
    type Result = std::result::Result<StartOutcome, NotStarted>;
    let results: [fn() -> Result; 3] = [
        || Ok(StartOutcome::AlreadyRunning),
        || Ok(StartOutcome::SteamAlreadyRunning),
        || {
            let error = anyhow::Error::from(wineo_core::Error::DifferentTargetRunning {
                name: "alpha".into(),
                running: "editor".into(),
                requested: "game".into(),
            });
            let panel = PanelError::from_error(&error);
            Err(crate::worker::not_started(&error, panel))
        },
    ];
    for (at, result) in results.into_iter().enumerate() {
        for asked in [true, false] {
            let mut window = listed();
            let handoff = handoff(&mut window);
            window.app.start_warning.close();
            let start = asked.then(|| handoff.start.clone());
            drop(window.app.begin_confirmed(handoff));
            drop(
                window
                    .app
                    .update(start_message("alpha".into(), start, result())),
            );
            assert!(window.app.operation.is_none());
            let busy = "alpha is busy, so it wasn't started.";
            assert_eq!(notice(&window), asked.then_some(busy), "{at}");
            // Nothing was asked, so it's as it always was.
            assert_eq!(window.app.panel_error.is_some(), at == 2 && !asked, "{at}");
        }
    }
}

#[test]
fn a_play_right_after_the_games_settings_are_saved_starts() {
    use crate::settings::{Event as Settings, form::Edits, load};
    let mut window = listed();
    handoff(&mut window);
    window.app.start_warning.close();
    let paths = window.app.paths.clone();
    let edits = Edits {
        pairs: vec![("targets.game.exe".into(), "C:\\other.exe".into())],
        ..Edits::default()
    };
    let report = load::save(&paths, "alpha", &edits).unwrap();
    assert!(report.failed.is_none(), "{report:?}");
    // A read from before the save is on its way, and another one begins.
    let revisions = window.app.shown.revisions();
    drop(
        window
            .app
            .update(Message::Settings(Settings::Saved(1, Ok(report)))),
    );
    assert_ne!(window.app.shown.revisions(), revisions);
    follow(&mut window, Message::Play);
    let question = window.app.start_warning.open.as_ref().unwrap();
    let handoff = window.app.confirmed(question).unwrap();
    let environment = Environment::load(&paths, "alpha").unwrap();
    assert!(handoff.check(&paths, &environment).is_ok());
}

fn rescan(window: &mut Window) {
    let app = &mut window.app;
    let scan = rescan::read(&app.paths, &app.shown, false, None);
    if let Some(changes) = app.shown.changes(scan, jiff::Timestamp::now()) {
        drop(app.update(Message::Rescanned(Box::new(changes))));
    }
}

/// Whether the panel has the anti-cheat row, from what's on disk now.
fn shows_row(window: &mut Window) -> bool {
    let request = window.app.details_request().unwrap();
    let read = crate::panel_details::read(&window.app.paths, &request);
    window.send(news(&window.app, read));
    let card = &window.app.cards[0];
    assert_eq!(card.name, "alpha");
    window.app.anticheat_shown(card).is_some()
}

#[test]
fn a_game_starts_at_once_when_the_library_file_breaks_after_a_yes() {
    // Before the app has noticed, and after.
    for noticed in [false, true] {
        let mut window = listed();
        rescan(&mut window);
        assert!(shows_row(&mut window));
        fs::write(window.app.paths.library_file(), "[broken").unwrap();
        if noticed {
            rescan(&mut window);
            assert!(window.app.library_problem.is_some());
            assert!(!shows_row(&mut window));
        }
        assert_eq!(window.app.lookup.saved().lookup, Some(true));
        follow(&mut window, Message::Play);
        assert!(!is_open(&window), "{noticed}");
        assert_eq!(started(&window), Some("alpha"), "{noticed}");
        assert_eq!(notice(&window), None, "{noticed}");
    }

    // It breaks under the open question, which goes, and Play works again.
    let mut window = listed();
    follow(&mut window, Message::Play);
    assert!(is_open(&window));
    fs::write(window.app.paths.library_file(), "[broken").unwrap();
    rescan(&mut window);
    follow(&mut window, Message::StartWarning(Event::Recheck));
    assert!(!is_open(&window));
    assert_eq!(notice(&window), None);
    follow(&mut window, Message::Play);
    assert_eq!(started(&window), Some("alpha"));
}

#[test]
fn a_game_in_a_portable_folder_starts_at_once_whatever_its_library_file_says() {
    let mut window = listed();
    let home = window.app.paths.expand("~");
    let paths = Paths::select(
        |key| (key == "HOME").then(|| home.clone().into()),
        Some(&home.join("portable")),
    )
    .unwrap();
    lay_down(&paths, "alpha", "");
    answer(&paths, true);
    // The list is in the host's cache, which both have.
    assert_eq!(paths.details_dir(), window.app.paths.details_dir());
    window.app.paths = paths;
    rescan(&mut window);
    assert_eq!(window.app.lookup.saved().lookup, Some(true));
    assert!(!shows_row(&mut window));
    follow(&mut window, Message::Play);
    assert!(!is_open(&window));
    assert_eq!(started(&window), Some("alpha"));
    assert_eq!(notice(&window), None);
}
