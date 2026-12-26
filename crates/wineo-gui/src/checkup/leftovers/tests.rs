#![cfg(target_os = "linux")]

use std::fs;
use std::path::PathBuf;

use iced::Size;
use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::validate::{Code, Level};

use super::*;
use crate::focus_button::{focusables, run_task};
use crate::layout_probe::{lay_out, probe, texts};
use crate::removal::leftover::tests::{at, checked, drive, fixture, make, page};
use crate::sidebar::Section;

const WIDE: Size = Size::new(900.0, 1200.0);

fn send(app: &mut App, event: Event) -> Task<Message> {
    app.update(Message::Checkup(event))
}

/// Sends the event of the button for the one called `name`.
fn press(app: &mut App, event: fn(PathBuf) -> Event, name: &str) -> Task<Message> {
    let event = event(at(app, name));
    send(app, event)
}

fn shown(app: &App) -> Vec<String> {
    texts(app.checkup_page(), WIDE)
}

/// The leftovers' own controls, without the page's.
fn controls(app: &App) -> Vec<String> {
    app.checkup_controls(&Scope::Global)
        .into_iter()
        .filter(|id| id.contains("-again-") || id.contains("-move-"))
        .map(|id| id.trim_start_matches("checkup-global-").to_owned())
        .collect()
}

/// Leaves what `wineo rm` would have cleared, as if the config went missing.
fn lose_config(app: &App, name: &str) {
    fs::create_dir_all(app.paths.art_dir(name)).unwrap();
}

#[test]
fn each_one_has_its_own_two_buttons_and_no_commands() {
    let (_root, mut app) = fixture();
    make(&app.paths, "a");
    make(&app.paths, "b");
    page(&mut app);
    assert_eq!(
        controls(&app),
        ["again-0-0", "move-0-0", "again-0-1", "move-0-1"]
    );
    let shown = shown(&app);
    let count = |label: &str| shown.iter().filter(|text| *text == label).count();
    assert_eq!((count("Use again"), count("Move to trash")), (2, 2));
    assert_eq!(count("no environment here uses these 2 prefixes:"), 1);
    for name in ["a", "b"] {
        let path = app.paths.default_prefix_root().join(name);
        assert_eq!(count(&app.paths.contract(&path).unwrap()), 1, "{shown:?}");
    }
    assert!(
        !shown
            .iter()
            .any(|text| text.contains("wineo import") || text.contains("wineo rm")),
        "{shown:?}"
    );
}

/// It has no fix, so the batch has nothing of it to apply.
#[test]
fn it_counts_as_a_warning_and_fixing_the_rest_leaves_it() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    let stray = app.paths.runtime_dir("gone");
    fs::create_dir_all(&stray).unwrap();
    page(&mut app);
    let results = &app.checkups[&Scope::Global];
    let report = results.report.as_ref().unwrap();
    assert_eq!((report.errors(), report.warnings()), (0, 2));
    assert!(
        report
            .problems
            .iter()
            .all(|problem| problem.level == Level::Warning)
    );
    assert_eq!(results.selected().len(), 1);
    assert!(shown(&app).contains(&"2 warnings".to_owned()));
    let task = send(&mut app, Event::Fix(Scope::Global));
    drive(&mut app, task);
    assert!(app.change.is_none() && !stray.exists());
    assert!(old.join("system.reg").exists());
    let results = &app.checkups[&Scope::Global];
    assert!(!results.checking && !app.checkup_can_fix(results));
    assert!(shown(&app).contains(&"1 warning".to_owned()));
    assert_eq!(controls(&app), ["again-0-0", "move-0-0"]);
}

/// Unticking one says to leave it, until the user asks for a new check.
#[test]
fn a_check_nobody_asked_for_keeps_what_was_unticked() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    for name in ["gone", "lost"] {
        fs::create_dir_all(app.paths.runtime_dir(name)).unwrap();
    }
    page(&mut app);
    let selected = |app: &App| app.checkups[&Scope::Global].selected();
    let [first, second] = selected(&app).try_into().unwrap();
    let _ = send(&mut app, Event::Toggle(Scope::Global, first.clone(), false));

    let task = app.recheck_page();
    drive(&mut app, task);
    assert_eq!(selected(&app), std::slice::from_ref(&second));
    // Not lost when a check in between fails either.
    let _ = app.recheck_page();
    let generation = app.checkup_generation(&Scope::Global);
    let failed = Err(crate::language::Saying::Own("no".into()));
    let _ = send(&mut app, Event::Checked(Scope::Global, generation, failed));
    let task = app.recheck_page();
    drive(&mut app, task);
    assert_eq!(selected(&app), std::slice::from_ref(&second));
    // Ticked again, it stays that way.
    let _ = send(&mut app, Event::Toggle(Scope::Global, first.clone(), true));
    let task = app.recheck_page();
    drive(&mut app, task);
    assert_eq!(selected(&app), [first.clone(), second.clone()]);

    let _ = send(&mut app, Event::Toggle(Scope::Global, first.clone(), false));
    let task = send(&mut app, Event::Check(Scope::Global));
    drive(&mut app, task);
    assert_eq!(selected(&app), [first, second]);
}

#[test]
fn a_lost_config_leaves_only_use_again() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    lose_config(&app, "old-game");
    page(&mut app);
    let index = app.checkups[&Scope::Global]
        .report
        .as_ref()
        .unwrap()
        .problems
        .iter()
        .position(|problem| problem.code == Code::PrefixUnowned)
        .unwrap();
    assert_eq!(controls(&app), [format!("again-{index}-0")]);
    let shown = shown(&app);
    assert!(
        shown.contains(&"Its config is missing, so it can't go to the trash from here.".into())
    );
    assert!(!shown.contains(&"Move to trash".to_owned()));
    // Nor by an event from before.
    let _ = press(&mut app, Event::MoveLeftover, "old-game");
    assert!(app.removal.is_none());
}

#[test]
fn one_that_cant_be_used_again_says_why() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    fs::rename(old.join("drive_c"), old.join("c")).unwrap();
    page(&mut app);
    let path = app.paths.contract(&old).unwrap();
    assert_eq!(controls(&app), ["move-0-0"]);
    let why = format!("It can't be used again: prefix {path} is missing drive_c");
    assert!(shown(&app).contains(&why), "{:?}", shown(&app));
    let _ = press(&mut app, Event::UseAgain, "old-game");
    assert!(app.flow.is_none());

    // With another prefix inside, neither way works.
    fs::rename(old.join("c"), old.join("drive_c")).unwrap();
    fs::create_dir_all(old.join("inner")).unwrap();
    fs::write(old.join("inner/system.reg"), "").unwrap();
    checked_again(&mut app);
    assert!(controls(&app).is_empty());
    let shown = shown(&app);
    assert!(
        shown
            .iter()
            .any(|text| text.starts_with("It can't be used again: ")),
        "{shown:?}"
    );
    assert!(!shown.contains(&"Use again".to_owned()) && !shown.contains(&"Move to trash".into()));
}

fn checked_again(app: &mut App) {
    let _ = send(app, Event::Check(Scope::Global));
    checked(app);
}

#[test]
fn a_look_that_was_skipped_stays_a_plain_warning() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    fs::write(app.paths.environments_dir().join("bad.toml"), "[").unwrap();
    page(&mut app);
    assert!(controls(&app).is_empty());
    let report = app.checkups[&Scope::Global].report.as_ref().unwrap();
    let skipped = report
        .problems
        .iter()
        .find(|problem| problem.code == Code::PrefixScanSkipped)
        .unwrap();
    assert!(skipped.unowned.is_empty());
    assert!(shown(&app).contains(&skipped.message.to_string()));
}

#[test]
fn use_again_opens_the_import_on_it_where_it_is() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    page(&mut app);
    let _ = press(&mut app, Event::UseAgain, "old-game");
    let Some(flow::Page::Prefix(import)) = &app.flow else {
        panic!("the prefix import is open");
    };
    assert_eq!(import.asked(), (old.to_str().unwrap(), "old-game", true));
    // Back is to Checkup, not to Add.
    let _ = app.update(Message::Flow(app.flow_generation, flow::Event::Back));
    assert!(app.flow.is_none());
    assert_eq!(app.section, Section::Checkup);
}

#[test]
fn a_name_that_wont_do_is_left_empty() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old game");
    make(&app.paths, "game");
    page(&mut app);
    for name in ["old game", "game"] {
        let _ = press(&mut app, Event::UseAgain, name);
        let Some(flow::Page::Prefix(import)) = &app.flow else {
            panic!("the prefix import is open");
        };
        assert_eq!(import.asked().1, "", "{name}");
        app.flow = None;
    }
}

#[test]
fn what_was_used_again_is_shown_in_the_library() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    page(&mut app);
    let config = format!(
        "prefix = '{}'\nrunner = 'fake'\narch = 'win64'\n",
        app.paths.default_prefix_root().join("old-game").display()
    );
    fs::write(app.paths.environment_config("old-game"), config).unwrap();
    let cards = crate::library::load_library(&app.paths).unwrap();
    let action = flow::Action::Library {
        name: Some("old-game".into()),
        launch: false,
    };
    let _ = app.flow_returned(action, Ok(cards));
    assert_eq!(app.section, Section::Library);
    assert_eq!(app.selected.as_deref(), Some("old-game"));
    assert!(app.panel_open);
}

#[test]
fn other_work_turns_the_buttons_off_as_it_does_remove() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    page(&mut app);
    app.change = Some(crate::removal::Change::Trash(
        crate::trash_page::Change::Prune {
            ids: vec!["1".into()],
        },
    ));
    assert!(app.remove_reason("game").is_some());
    assert!(controls(&app).is_empty());
    let shown = shown(&app);
    let reason = "Busy: deleting trash entries";
    assert_eq!(shown.iter().filter(|text| *text == reason).count(), 1);
    assert!(shown.contains(&"Move to trash".to_owned()));
    for event in [
        Event::UseAgain(at(&app, "old-game")),
        Event::MoveLeftover(at(&app, "old-game")),
    ] {
        let _ = send(&mut app, event);
        assert!(app.flow.is_none() && app.removal.is_none());
    }
    app.change = None;
    assert_eq!(controls(&app), ["again-0-0", "move-0-0"]);

    // Another game starting doesn't stop Remove, but it does Add.
    app.operation = Some(crate::Operation {
        name: "game".into(),
        kind: crate::OperationKind::Start,
        token: None,
        cancelled: false,
        status: Default::default(),
        install_done: None,
        installing: false,
        after_hook: false,
    });
    assert_eq!(controls(&app), ["move-0-0"]);
    let _ = press(&mut app, Event::UseAgain, "old-game");
    assert!(app.flow.is_none());
}

#[test]
fn nothing_opens_from_a_list_thats_being_checked_or_isnt_there() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    page(&mut app);
    let _ = press(&mut app, Event::MoveLeftover, "other");
    assert!(app.removal.is_none());
    let _ = send(&mut app, Event::Check(Scope::Global));
    let _ = press(&mut app, Event::MoveLeftover, "old-game");
    let _ = press(&mut app, Event::UseAgain, "old-game");
    assert!(app.removal.is_none() && app.flow.is_none());
}

#[test]
fn tab_reaches_each_button_in_order_with_one_ring() {
    let (_root, mut app) = fixture();
    make(&app.paths, "a");
    make(&app.paths, "b");
    page(&mut app);
    let order = app.checkup_controls(&Scope::Global);
    let tabs: Vec<_> = order
        .iter()
        .map(|_| {
            app.update(Message::KeyWithFocus(
                Key::Named(Named::Tab),
                Modifiers::empty(),
                iced::event::Status::Ignored,
                true,
            ))
        })
        .collect();
    let mut laid = lay_out(app.checkup_page(), WIDE);
    let there = focusables(&mut laid);
    assert_eq!(there.len(), order.len(), "{there:?}");
    for (tab, id) in tabs.into_iter().zip(&order) {
        run_task(&mut laid, tab);
        assert_eq!(laid.focused(), [iced::widget::Id::from(id.clone())]);
    }
    assert_eq!(order.last().unwrap(), "checkup-global-check");
}

#[test]
fn the_buttons_fit_the_smallest_window_in_every_language() {
    let (_root, mut app) = fixture();
    make(
        &app.paths,
        "a-prefix-with-a-name-that-goes-on-for-quite-a-while-without-a-space",
    );
    make(&app.paths, "lost");
    lose_config(&app, "lost");
    page(&mut app);
    const BUTTONS: [&str; 3] = [
        "checkup-global-again-1-0",
        "checkup-global-move-1-0",
        "checkup-global-again-1-1",
    ];
    let order = app.checkup_controls(&Scope::Global);
    assert!(BUTTONS.iter().all(|id| order.contains(&(*id).to_owned())));
    let room = Size::new(500.0 - crate::sidebar::WIDTH - 32.0, 268.0);
    for tag in ["en-US", "en-x-pirate", "en-x-bard", "en-x-engwish"] {
        wineo_l10n::with_language(tag, || {
            let mut view = app.checkup_page();
            let laid = probe(&mut view, room);
            let spilled = laid.outside(iced::Rectangle::with_size(room));
            assert!(spilled.is_empty(), "{tag}: {spilled:?}");
            drop(view);
            // Squeezed, a label would take more lines.
            let size = |id, room| {
                let found = std::sync::Arc::new(std::sync::Mutex::new(None));
                let sink = found.clone();
                lay_out(app.checkup_page(), room).run(Box::new(
                    iced::advanced::widget::operation::map(
                        crate::library_menu::bounds_of(id),
                        move |bounds| *sink.lock().unwrap() = bounds,
                    ),
                ));
                found.lock().unwrap().expect(id).size()
            };
            for id in BUTTONS {
                assert_eq!(size(id, room), size(id, WIDE), "{tag}: {id}");
            }
        });
    }
}

#[test]
fn the_leftovers_are_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    let (_root, mut app) = fixture();
    let one = make(&app.paths, "vossk");
    let two = make(&app.paths, "krelt");
    lose_config(&app, "krelt");
    let three = make(&app.paths, "ystrad");
    fs::remove_dir_all(three.join("drive_c")).unwrap();
    page(&mut app);
    let shown = |path: &std::path::Path| app.paths.contract(path).unwrap();
    let root = shown(&app.paths.default_prefix_root());
    let (one, two, three) = (shown(&one), shown(&two), shown(&three));
    let data = [
        &one, &two, &three, &root, "vossk", "krelt", "ystrad", "drive_c",
    ];
    let problem = app.checkups[&Scope::Global]
        .report
        .as_ref()
        .unwrap()
        .problems
        .iter()
        .find(|problem| problem.code == Code::PrefixUnowned)
        .unwrap();
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let view = app.leftovers_view(&Scope::Global, 0, problem).into();
        sweep.look("the leftovers", view, WIDE, &data);
        sweep.done();
    });
}

/// Its path is what the buttons go by, and is only cleaned to be shown.
#[test]
fn one_whose_name_cant_be_printed_works_the_same() {
    let (_root, mut app) = fixture();
    let odd = make(&app.paths, "odd\u{1b}[2J\nname");
    let broken = make(&app.paths, "bro\nken");
    fs::remove_dir_all(broken.join("drive_c")).unwrap();
    page(&mut app);
    assert_eq!(controls(&app), ["move-0-0", "again-0-1", "move-0-1"]);
    let clean = |shown: Vec<String>, wanted: &str| {
        assert!(
            shown.iter().all(|text| !text.contains(char::is_control)),
            "{shown:?}"
        );
        assert!(shown.iter().any(|text| text.contains(wanted)), "{shown:?}");
    };
    clean(shown(&app), "prefixes/odd?[2J?name");
    clean(shown(&app), "bro?ken is missing drive_c");

    let _ = send(&mut app, Event::UseAgain(odd.clone()));
    let Some(flow::Page::Prefix(import)) = &app.flow else {
        panic!("the prefix import is open");
    };
    assert_eq!(import.asked(), (odd.to_str().unwrap(), "", true));
    app.flow = None;

    let _ = send(&mut app, Event::MoveLeftover(odd.clone()));
    crate::removal::leftover::tests::measured(&mut app);
    clean(
        texts(app.remove_view(), WIDE),
        "Move odd?[2J?name to the trash?",
    );
    crate::removal::leftover::tests::confirm_and_finish(&mut app);
    assert!(!odd.exists() && broken.exists());
    clean(
        vec![app.toast.as_ref().unwrap().text.to_string()],
        "odd?[2J?name",
    );
}
