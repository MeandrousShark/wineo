//! The Steam number field on a game's page.

use std::os::unix::fs::PermissionsExt as _;

use iced::widget::Id;
use serde_json::json;
use wineo_core::details::TEST_ADDRESS;
use wineo_core::library::{self, AppId};

use super::choice::{Window, environment_window};
use super::custom_themes::texts;
use super::*;
use crate::game_lookup::tests::server::{Reply, Server};
use crate::settings::steam_number::{
    Answer, CHECK_ID, CLEAR_ID, Event as Number, FIELD_ID, USE_ID, Unchecked,
};

const UNCHECKED: &str = "Looking up game details is off, so this number wasn't checked.";
const NOTE: &str = "The number in the address of the game's page on Steam.";

/// A game's page, after `lookup` was the answer.
fn opened(lookup: Option<bool>) -> (tempfile::TempDir, Paths, App) {
    let (root, paths) = setup();
    write(&paths, GAME);
    if let Some(lookup) = lookup {
        library::set_details_lookup(&paths, lookup).unwrap();
    }
    let app = open_app(&paths);
    (root, paths, app)
}

fn send(event: Number) -> Message {
    Message::Settings(Event::Number(event))
}

/// Applies `message` and the work it starts for the number.
fn follow(app: &mut App, message: Message) {
    let task = app.update(message);
    follow_task(app, task);
}

fn follow_task(app: &mut App, task: Task<Message>) {
    let mut next = Vec::new();
    crate::test_tasks::each_action(task, |action| {
        if let iced_runtime::Action::Output(
            message @ (Message::Settings(Event::Number(_))
            | Message::LibrarySaved(..)
            | Message::LibraryScanned(..)),
        ) = action
        {
            next.push(message);
        }
    });
    for message in next {
        follow(app, message);
    }
}

fn type_in(app: &mut App, number: &str) {
    follow(app, send(Number::Text(number.into())));
}

fn saved(paths: &Paths) -> Option<String> {
    let entry = library::load(paths).environments.remove("game")?;
    entry.app_id.map(|app_id| app_id.to_string())
}

fn give(paths: &Paths, number: &str) {
    library::set_app_id_for(paths, "game", None, AppId::parse(number)).unwrap();
}

fn says(app: &App, paths: &Paths, words: &str) -> bool {
    texts(app, paths).iter().any(|text| text == words)
}

/// What a check that's on its way comes to.
fn answered(app: &mut App, answer: Answer) {
    let page = app.settings.as_ref().unwrap();
    let event = Number::Checked(page.generation, page.number.sequence(), Box::new(answer));
    let _ = app.update(send(event));
}

/// Checks what was typed, and lands `answer` and all it leads to.
fn follow_answer(app: &mut App, answer: Answer) {
    drop(app.update(send(Number::Check)));
    let page = app.settings.as_ref().unwrap();
    let (generation, sequence) = (page.generation, page.number.sequence());
    let checked = Number::Checked(generation, sequence, Box::new(answer));
    follow(app, send(checked));
}

/// Checks `number` and lands `answer` for what Steam said.
fn check_for(app: &mut App, number: &str, answer: Answer) {
    type_in(app, number);
    drop(app.update(send(Number::Check)));
    answered(app, answer);
}

fn title(number: &str, title: Option<&str>) -> Answer {
    Answer::Offer(AppId::parse(number).unwrap(), title.map(str::to_owned))
}

#[test]
fn a_number_is_checked_shown_and_saved_only_when_used() {
    let (_root, paths, mut app) = opened(Some(true));
    assert!(says(&app, &paths, NOTE) && says(&app, &paths, "Check"));
    assert!(!says(&app, &paths, "Use this"));
    type_in(&mut app, "620");
    drop(app.update(send(Number::Check)));
    assert!(says(&app, &paths, "Asking Steam..."));
    answered(&mut app, title("620", Some("Portal 2")));
    assert!(says(&app, &paths, "Portal 2"));
    assert_eq!(saved(&paths), None);
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths).as_deref(), Some("620"));
    assert!(says(&app, &paths, "For 620 on Steam, set by you"));
    assert!(!says(&app, &paths, "Portal 2") && !says(&app, &paths, "Use this"));
    assert!(!app.settings.as_ref().unwrap().is_dirty());

    follow(&mut app, send(Number::Clear));
    assert_eq!(saved(&paths), None);
    assert!(!says(&app, &paths, "For 620 on Steam, set by you"));
    assert!(!says(&app, &paths, "Clear"));
}

#[test]
fn a_number_steam_doesnt_show_is_a_second_question() {
    let (_root, paths, mut app) = opened(Some(true));
    check_for(&mut app, "621", title("621", None));
    let question = "Steam doesn't show a game with number 621. Use it anyway?";
    assert!(says(&app, &paths, question));
    assert_eq!(saved(&paths), None);
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths).as_deref(), Some("621"));
}

#[test]
fn a_number_steam_couldnt_be_asked_about_is_saved_only_when_used_anyway() {
    let line = "Steam couldn't be asked, so this number wasn't checked.";
    let unasked = || Answer::Unchecked(AppId::parse("620").unwrap(), Unchecked::Unreachable);
    let (_root, paths, mut app) = opened(Some(true));
    type_in(&mut app, "620");
    follow_answer(&mut app, unasked());
    assert_eq!(saved(&paths), None);
    assert!(says(&app, &paths, line) && says(&app, &paths, "Use it anyway"));
    assert!(!says(&app, &paths, "Use this"));

    // Typing drops the offer.
    type_in(&mut app, "6");
    assert!(!says(&app, &paths, line) && !says(&app, &paths, "Use it anyway"));
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths), None);

    type_in(&mut app, "620");
    follow_answer(&mut app, unasked());
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths).as_deref(), Some("620"));
    assert!(says(&app, &paths, line), "it still wasn't checked");
    assert!(says(&app, &paths, "For 620 on Steam, set by you"));
    assert!(!says(&app, &paths, "Use it anyway"));
}

#[test]
fn a_press_on_check_never_saves_even_once_lookup_is_off() {
    let (_root, paths, mut app) = opened(Some(true));
    type_in(&mut app, "620");
    assert!(says(&app, &paths, "Check"));
    library::set_details_lookup(&paths, false).unwrap();
    follow(&mut app, send(Number::Check));
    assert_eq!(saved(&paths), None);
    assert!(says(&app, &paths, UNCHECKED));
    assert!(says(&app, &paths, "Use it anyway"));
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths).as_deref(), Some("620"));
    assert!(says(&app, &paths, UNCHECKED), "it still wasn't checked");
}

#[test]
fn what_the_button_says_is_what_a_press_or_enter_sends() {
    for (lookup, sends) in [(true, "Number(Check)"), (false, "Number(UseTyped)")] {
        let (_root, paths, window) = environment_window(GAME, iced::Size::new(900.0, 2000.0));
        library::set_details_lookup(&paths, lookup).unwrap();
        let size = window.app.window_size;
        for id in [FIELD_ID, CHECK_ID] {
            let mut window = Window::new(open_app(&paths), size);
            window.focus(FIELD_ID);
            window.letter("6", Modifiers::empty());
            window.focus(id);
            window.key(Named::Enter);
            let sent = window.sent.iter().any(|sent| sent.contains(sends));
            assert!(sent, "{id}: {:?}", window.sent);
        }
    }
}

#[test]
fn another_game_with_the_name_drops_what_was_offered_or_asked() {
    let id = |digit: &str| library::Id::parse(&digit.repeat(32));
    let put = |paths: &Paths, id, added: &str| {
        let entry = library::Entry {
            id,
            added: Some(added.parse().unwrap()),
            ..library::Entry::default()
        };
        library::put(paths, "game", Some(&entry)).unwrap();
    };
    let (old, new) = ("2026-11-01T00:00:00Z", "2026-12-01T00:00:00Z");
    // The same time is no proof once there's an id.
    for (was, now, added, is_other) in [
        (id("a"), id("b"), old, true),
        (id("a"), None, old, true),
        (None, id("b"), new, true),
        (None, id("b"), old, false),
        (id("a"), id("a"), new, false),
    ] {
        for asking in [false, true] {
            let case = format!("{was:?} {now:?} {asking}");
            let (_root, paths) = setup();
            write(&paths, GAME);
            put(&paths, was, old);
            let mut page = page(&paths);
            let number = |event| Event::Number(event);
            let _ = page.update(&paths, number(Number::Text("620".into())));
            let _ = page.update(&paths, number(Number::UseTyped));
            let answer = Number::Checked(1, page.number.sequence(), Box::new(title("620", None)));
            if !asking {
                let _ = page.update(&paths, number(answer.clone()));
            }
            put(&paths, now, added);
            check(&mut page, &paths);
            land(&mut page, &paths);
            if asking {
                let _ = page.update(&paths, number(answer));
            }
            assert_eq!(page.number.is_offering(), !is_other, "{case}");
            assert_eq!(
                page.number.input(),
                if is_other { "" } else { "620" },
                "{case}"
            );
        }
    }
}

#[test]
fn what_isnt_a_game_or_a_number_is_refused() {
    let (_root, paths, mut app) = opened(Some(true));
    check_for(
        &mut app,
        "622",
        Answer::NotAGame(AppId::parse("622").unwrap()),
    );
    assert!(says(&app, &paths, "622 on Steam isn't a game."));
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths), None);

    // Core refuses these before it asks anyone.
    let (_root, paths, mut app) = opened(Some(false));
    for number in ["0620", "portal", "4294967296"] {
        type_in(&mut app, number);
        follow(&mut app, send(Number::UseTyped));
        let shown = texts(&app, &paths);
        let refusal = format!("`{number}`: use only digits");
        assert!(
            shown.iter().any(|text| text.contains(&refusal)),
            "{shown:?}"
        );
        assert_eq!(saved(&paths), None);
    }
}

#[test]
fn with_lookup_off_a_number_is_saved_and_said_to_be_unchecked() {
    for lookup in [None, Some(false)] {
        let (_root, paths, mut app) = opened(lookup);
        assert!(says(&app, &paths, "Use this") && !says(&app, &paths, "Check"));
        type_in(&mut app, " 620 ");
        follow(&mut app, send(Number::UseTyped));
        assert_eq!(saved(&paths).as_deref(), Some("620"), "{lookup:?}");
        assert!(says(&app, &paths, UNCHECKED), "{lookup:?}");
        // Until something else is typed.
        type_in(&mut app, "6");
        assert!(!says(&app, &paths, UNCHECKED));
        assert_eq!(saved(&paths).as_deref(), Some("620"));
    }
}

#[test]
fn an_answer_about_what_was_typed_over_or_a_closed_page_saves_nothing() {
    let (_root, paths, mut app) = opened(Some(false));
    type_in(&mut app, "620");
    let late = app.update(send(Number::UseTyped));
    type_in(&mut app, "6200");
    follow_task(&mut app, late);
    assert_eq!(saved(&paths), None);

    let late = app.update(send(Number::UseTyped));
    app.settings = None;
    follow_task(&mut app, late);
    assert_eq!(saved(&paths), None);
}

#[test]
fn a_saved_number_has_the_library_and_the_lookup_look_again() {
    let (_root, paths, mut app) = opened(Some(false));
    let cards = crate::library::load_library(&paths).unwrap();
    let _ = app.update(Message::Loaded(Ok(cards)));
    type_in(&mut app, "620");
    follow(&mut app, send(Number::UseTyped));
    assert_eq!(app.cards[0].app_id, AppId::parse("620"));
    assert!(!app.library_writes_pending());

    // One that's still being written holds up the exit, page or no page.
    let writing = app.update(send(Number::Clear));
    assert!(app.library_writes_pending());
    assert_eq!(app.abandoned_work(), ["a library write"]);
    app.settings = None;
    follow_task(&mut app, writing);
    assert!(!app.library_writes_pending());
    assert_eq!(app.cards[0].app_id, None);
}

#[test]
fn a_saved_number_wakes_the_lookup_at_once() {
    let (_root, _paths, mut app) = opened(Some(true));
    check_for(&mut app, "620", title("620", Some("Portal 2")));
    let writing = app.update(send(Number::Use));
    assert!(!app.lookup.desk.take_look_again(), "nothing is saved yet");
    let mut written = Vec::new();
    crate::test_tasks::each_action(writing, |action| {
        if let iced_runtime::Action::Output(message) = action {
            written.push(message);
        }
    });
    // Before the library is read again, which would wake it too.
    for message in written {
        drop(app.update(message));
    }
    assert!(app.lookup.desk.take_look_again());
}

#[test]
fn a_number_that_isnt_saved_says_so_once_its_page_is_closed() {
    type Spoil = fn(&Paths);
    let gone: Spoil = |paths| {
        let other = library::Entry {
            added: Some("2026-12-01T00:00:00Z".parse().unwrap()),
            ..library::Entry::default()
        };
        library::put(paths, "game", Some(&other)).unwrap();
    };
    let locked: Spoil = |paths| {
        let folder = paths.library_file().parent().unwrap().to_owned();
        fs::set_permissions(folder, fs::Permissions::from_mode(0o500)).unwrap();
    };
    for (spoil, words) in [
        (gone, "This game changed, so nothing was saved."),
        (locked, "Couldn't save the number: "),
    ] {
        for closed in [true, false] {
            let (_root, paths, mut app) = opened(Some(true));
            check_for(&mut app, "620", title("620", None));
            spoil(&paths);
            let writing = app.update(send(Number::Use));
            if closed {
                app.settings = None;
            }
            follow_task(&mut app, writing);
            let folder = paths.library_file().parent().unwrap().to_owned();
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
            let notice = app.feature_notice.as_ref().map(|(text, _)| text.as_str());
            // An open page says it itself.
            let says = notice.is_some_and(|text| text.starts_with(words));
            assert_eq!(says, closed, "{words} {notice:?}");
            assert_eq!(saved(&paths), None);
        }
    }

    let (_root, paths, mut app) = opened(Some(true));
    check_for(&mut app, "620", title("620", None));
    let writing = app.update(send(Number::Use));
    app.settings = None;
    follow_task(&mut app, writing);
    assert_eq!(saved(&paths).as_deref(), Some("620"));
    assert!(app.feature_notice.is_none());
}

#[test]
fn another_game_with_the_name_gets_no_number() {
    let (_root, paths, mut app) = opened(Some(false));
    let other = library::Entry {
        added: Some("2026-12-01T00:00:00Z".parse().unwrap()),
        ..library::Entry::default()
    };
    library::put(&paths, "game", Some(&other)).unwrap();
    type_in(&mut app, "620");
    follow(&mut app, send(Number::UseTyped));
    assert_eq!(saved(&paths), None);
    assert!(says(
        &app,
        &paths,
        "This game changed, so nothing was saved."
    ));
}

#[test]
fn a_replacement_added_at_the_same_time_gets_no_number() {
    let (_root, paths, _) = opened(Some(true));
    let put = |digit: &str| {
        let entry = library::Entry {
            id: library::Id::parse(&digit.repeat(32)),
            added: Some("2026-12-01T00:00:00Z".parse().unwrap()),
            ..library::Entry::default()
        };
        library::put(&paths, "game", Some(&entry)).unwrap();
    };
    for (now, saves) in [("b", false), ("a", true)] {
        put("a");
        let mut app = open_app(&paths);
        check_for(&mut app, "620", title("620", None));
        put(now);
        follow(&mut app, send(Number::Use));
        assert_eq!(saved(&paths).is_some(), saves);
        let gone = "This game changed, so nothing was saved.";
        assert_eq!(says(&app, &paths, gone), !saves);
    }
}

#[test]
fn a_number_that_cant_be_saved_says_why() {
    let (_root, paths, mut app) = opened(Some(false));
    let folder = paths.library_file().parent().unwrap().to_owned();
    let set = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    set(0o500);
    type_in(&mut app, "620");
    follow(&mut app, send(Number::UseTyped));
    set(0o700);
    let shown = texts(&app, &paths);
    let failed = |text: &String| text.starts_with("Couldn't save the number: ");
    assert!(shown.iter().any(failed), "{shown:?}");
    assert_eq!(saved(&paths), None);
}

#[test]
fn it_leaves_the_pages_edits_and_follows_the_file() {
    let (_root, paths) = setup();
    write(&paths, GAME);
    let mut page = page(&paths);
    let _ = page.update(&paths, Event::Switch(Switch::Gamemode, true));
    let changes = page.changes();
    assert!(changes > 0);
    let reread = |page: &mut Page| {
        check(page, &paths);
        assert!(!page.changed_on_disk);
        land(page, &paths);
    };
    give(&paths, "620");
    reread(&mut page);
    assert_eq!(page.number.input(), "620");
    assert_eq!(page.changes(), changes);
    // What's being typed is kept.
    let _ = page.update(&paths, Event::Number(Number::Text("62".into())));
    give(&paths, "621");
    reread(&mut page);
    assert_eq!(page.number.input(), "62");
    assert_eq!(page.changes(), changes);
}

#[test]
fn only_a_wine_game_has_the_field() {
    let steam = "schema_version = 1\nkind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"570\"\n";
    let native = "schema_version = 1\nkind = \"native\"\n[targets.game]\nexe = \"/bin/game\"\n";
    let emulated = "schema_version = 1\nkind = \"native\"\n[emulation]\nemulator = \"dolphin\"\n\
         rom = \"/roms/game.iso\"\n[targets.game]\nexe = \"/bin/game\"\n";
    for (text, has) in [
        (GAME, true),
        (steam, false),
        (native, false),
        (emulated, false),
    ] {
        let (_root, paths) = setup();
        write(&paths, text);
        let app = open_app(&paths);
        assert_eq!(says(&app, &paths, "Steam number"), has, "{text}");
    }
    let (_root, paths) = setup();
    assert!(!says(&open_global_app(&paths), &paths, "Steam number"));
}

#[test]
fn the_keyboard_checks_uses_and_clears() {
    let (_root, paths, mut window) = environment_window(GAME, iced::Size::new(900.0, 2000.0));
    window.focus(FIELD_ID);
    for digit in ["6", "2", "0"] {
        window.letter(digit, Modifiers::empty());
    }
    window.key(Named::Enter);
    assert!(says(&window.app, &paths, "Asking Steam..."));
    answered(&mut window.app, title("620", Some("Portal 2")));
    window.key(Named::Tab);
    assert_eq!(
        window.focused(),
        Some(Id::new(USE_ID)),
        "Check has nothing to do"
    );
    window.key(Named::Enter);
    // The button goes, so the field has the focus.
    assert_eq!(window.focused(), Some(Id::new(FIELD_ID)));
    give(&paths, "620");
    let size = window.app.window_size;
    let mut window = Window::new(open_app(&paths), size);
    window.focus(CLEAR_ID);
    window.key(Named::Space);
    assert_eq!(window.focused(), Some(Id::new(FIELD_ID)));
    let sent = |sent: &String| sent.contains("Number(Clear)");
    assert!(window.sent.iter().any(sent), "{:?}", window.sent);
}

/// Each thing the field can show, on a page of its own.
fn each_state(mut look: impl FnMut(&App, &str)) {
    let long = "An Exceedingly Long Title: Unbreakablesubtitlethatgoesonandonandonforever";
    let states = [
        ("a title", title("4294967295", Some(long))),
        ("not shown", title("4294967295", None)),
        (
            "not a game",
            Answer::NotAGame(AppId::parse("4294967295").unwrap()),
        ),
        (
            "unreachable",
            Answer::Unchecked(AppId::parse("4294967295").unwrap(), Unchecked::Unreachable),
        ),
    ];
    for (state, answer) in states {
        let (_root, paths, mut app) = opened(Some(true));
        give(&paths, "4294967294");
        let mut reopened = open_app(&paths);
        std::mem::swap(&mut app, &mut reopened);
        type_in(&mut app, "4294967295");
        drop(app.update(send(Number::Check)));
        look(&app, "asking");
        let page = app.settings.as_ref().unwrap();
        let (generation, sequence) = (page.generation, page.number.sequence());
        follow(
            &mut app,
            send(Number::Checked(generation, sequence, Box::new(answer))),
        );
        look(&app, state);
        if state == "unreachable" {
            follow(&mut app, send(Number::Use));
            look(&app, "unreachable and saved");
        }
    }
    let (_root, _paths, mut app) = opened(Some(false));
    look(&app, "off");
    type_in(&mut app, "620");
    follow(&mut app, send(Number::UseTyped));
    look(&app, "off and saved");
}

#[test]
fn every_state_fits_narrow_pages_in_every_language() {
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            each_state(|app, state| {
                let page = app.settings.as_ref().unwrap();
                for width in [300.0, 360.0, 700.0] {
                    let size = iced::Size::new(width, 2000.0);
                    let view = || {
                        page.number
                            .view(false, crate::theme::Palette::DARK)
                            .unwrap()
                    };
                    let case = format!("{}, {state}, {width}", language.tag);
                    let frame = iced::Rectangle::with_size(size);
                    let outside = crate::layout_probe::probe(&mut view(), size).outside(frame);
                    assert_eq!(outside, [], "{case}");
                    for text in crate::layout_probe::shown(view(), size) {
                        // The space a line ends with counts too.
                        assert!(text.line <= text.bounds.width + 4.0, "{case}: {text:?}");
                    }
                }
            });
        });
    }
}

#[test]
fn every_state_is_all_from_catalogs() {
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = crate::language::sweep::Sweep::default();
        let long = "An Exceedingly Long Title: Unbreakablesubtitlethatgoesonandonandonforever";
        let data = [long, "4294967295", "4294967294", "620"];
        each_state(|app, state| {
            let page = app.settings.as_ref().unwrap();
            let view = page
                .number
                .view(false, crate::theme::Palette::DARK)
                .unwrap();
            sweep.look(state, view, iced::Size::new(700.0, 900.0), &data);
        });
        sweep.done();
    });
}

/// Steam's answer about the one number in a request.
fn item(kind: u32, number: u32, name: &str) -> Reply {
    let item = json!({"id": number, "success": 1, "type": kind, "name": name, "tagids": [19]});
    let body = json!({"response": {"store_items": [item]}});
    Reply::new(200, &[], body.to_string().as_bytes())
}

#[test]
fn steam_says_what_a_number_is() {
    let name = "settings::tests::steam_number::steam_says_what_a_number_is";
    if !crate::test_child::is(name) {
        let gate = tempfile::tempdir().unwrap();
        let server = Server::start(|_, before| match before {
            0 => item(0, 620, "Portal 2"),
            1 => item(4, 621, "Portal 2 - Soundtrack"),
            _ => Reply::new(500, &[], b""),
        });
        crate::test_child::run_online(name, &server.base, gate.path());
        assert!(server.count() >= 3);
        return;
    }
    assert!(std::env::var_os(TEST_ADDRESS).is_some());
    let (_root, paths, mut app) = opened(Some(true));
    type_in(&mut app, "620");
    follow(&mut app, send(Number::Check));
    assert!(says(&app, &paths, "Portal 2"), "{:?}", texts(&app, &paths));
    assert_eq!(saved(&paths), None);
    follow(&mut app, send(Number::Use));
    assert!(says(&app, &paths, "For Portal 2 on Steam, set by you"));
    type_in(&mut app, "621");
    follow(&mut app, send(Number::Check));
    assert!(says(&app, &paths, "621 on Steam isn't a game."));
    assert_eq!(saved(&paths).as_deref(), Some("620"));
    type_in(&mut app, "622");
    follow(&mut app, send(Number::Check));
    let line = "Steam couldn't be asked, so this number wasn't checked.";
    assert!(says(&app, &paths, line), "{:?}", texts(&app, &paths));
    assert_eq!(saved(&paths).as_deref(), Some("620"));
    follow(&mut app, send(Number::Use));
    assert_eq!(saved(&paths).as_deref(), Some("622"));
}
