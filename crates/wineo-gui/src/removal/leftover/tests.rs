//! Core looks through the real `/proc` for programs, so these are for Linux,
//! the only place there are leftovers.
#![cfg(target_os = "linux")]

use std::fs;

use iced::Size;
use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::trash;

use super::*;
use crate::checkup::{Event, Scope};
use crate::checkup_work::check_report;
use crate::focus_button::{focusables, press, run_task};
use crate::layout_probe::{lay_out, probe, texts};
use crate::sidebar::Section;
use crate::test_script::{KillOnDrop, TempRoot, tempdir, write_script};

const SMALLEST: Size = Size::new(500.0, 300.0);
/// Where core keeps them, in the prefix folder.
const SNAPSHOTS: &str = ".wineo-snapshots";
const LANGUAGES: [&str; 4] = ["en-US", "en-x-pirate", "en-x-bard", "en-x-engwish"];

/// An app with one native game and a fake default runner, so nothing here
/// reaches a real Wine.
pub(crate) fn fixture() -> (TempRoot, App) {
    let root = tempdir();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    let bin = paths.default_runner_root().join("fake/bin");
    fs::create_dir_all(&bin).unwrap();
    for program in ["wine", "wineserver"] {
        write_script(bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.global_config(), "[defaults]\nrunner = 'fake'\n").unwrap();
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    let mut app = App::boot(paths).0;
    app.cards = crate::library::load_library(&app.paths).unwrap();
    app.refreshing = false;
    app.trash_refreshing = false;
    (root, app)
}

pub(crate) fn at(app: &App, name: &str) -> PathBuf {
    app.paths.default_prefix_root().join(name)
}

/// A prefix nothing uses, with a save in it.
pub(crate) fn make(paths: &Paths, name: &str) -> PathBuf {
    let dir = paths.default_prefix_root().join(name);
    fs::create_dir_all(dir.join("drive_c/Saves")).unwrap();
    fs::write(dir.join("drive_c/Saves/one.sav"), [0; 2048]).unwrap();
    fs::write(
        dir.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    dir
}

fn snapshot(paths: &Paths, name: &str, label: &str, prefix: &Path) {
    let dir = paths
        .default_prefix_root()
        .join(SNAPSHOTS)
        .join(name)
        .join(label);
    fs::create_dir_all(dir.join("prefix")).unwrap();
    fs::write(dir.join("config.toml"), "").unwrap();
    let manifest = format!(
        r#"{{"version":1,"environment":"{name}","label":"{label}","prefix":"{}","layout":"Wine","created_at":"2026-01-01T00:00:00Z"}}"#,
        prefix.display()
    );
    fs::write(dir.join("manifest.json"), manifest).unwrap();
}

/// Answers the page's check with what core finds now.
pub(crate) fn checked(app: &mut App) {
    let report = check_report(&app.paths, &Scope::Global).unwrap();
    let generation = app.checkup_generation(&Scope::Global);
    let _ = app.update(Message::Checkup(Event::Checked(
        Scope::Global,
        generation,
        Ok(report),
    )));
}

/// Opens Checkup on what core finds.
pub(crate) fn page(app: &mut App) {
    let _ = app.update(Message::Section(Section::Checkup));
    checked(app);
}

pub(crate) fn listed(app: &App) -> Vec<String> {
    check_report(&app.paths, &Scope::Global)
        .unwrap()
        .problems
        .iter()
        .flat_map(|problem| &problem.unowned)
        .map(|leftover| leftover.name.clone())
        .collect()
}

fn ask(app: &mut App, name: &str) -> Task<Message> {
    app.update(Message::Checkup(Event::MoveLeftover(at(app, name))))
}

fn question(app: &App) -> &Question {
    let dialog = app.removal.as_ref().expect("the question is open");
    dialog.leftover.as_ref().unwrap()
}

/// Answers the question's look with core's.
pub(crate) fn measured(app: &mut App) {
    let name = app.removal.as_ref().unwrap().name.clone();
    let result = look(&app.paths, &name, &Token::new());
    let _ = app.update(Message::LeftoverReviewed(app.remove_generation, result));
}

fn asked(app: &mut App, name: &str) {
    page(app);
    let _ = ask(app, name);
    measured(app);
    assert!(question(app).review.is_some());
}

/// The running move's token.
fn running(app: &App) -> Token {
    let Some(Change::Remove { token, .. }) = &app.change else {
        panic!("nothing is being moved");
    };
    token.clone()
}

/// Does what the pressed button started, and hands back what it said.
fn moved(app: &mut App, mut events: impl FnMut(RemoveEvent, &Token)) -> Result<Entry, RemoveError> {
    let review = question(app).review.clone().unwrap();
    let token = running(app);
    move_it(&app.paths, &review, &token, |event| events(event, &token))
}

fn finish(app: &mut App, result: Result<Entry, RemoveError>) {
    let task = app.update(Message::RemoveFinished(app.change_generation, result));
    // Without its answer the page would say it's checking for good.
    if app.checkups.contains_key(&Scope::Global) && app.checkups[&Scope::Global].checking {
        let generation = app.checkup_generation(&Scope::Global);
        assert!(
            said(task).iter().any(|message| matches!(
                message,
                Message::Checkup(Event::Checked(Scope::Global, of, _)) if *of == generation
            )),
            "nothing checks the page"
        );
    }
}

/// Does everything `task` started, and whatever that starts.
pub(crate) fn drive(app: &mut App, task: Task<Message>) {
    let mut left = said(task);
    while !left.is_empty() {
        let message = left.remove(0);
        let task = app.update(message);
        left.extend(said(task));
    }
}

/// Every message `task` ends in.
fn said(task: Task<Message>) -> Vec<Message> {
    use iced::futures::StreamExt;
    let Some(stream) = iced_runtime::task::into_stream(task) else {
        return Vec::new();
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(
        stream
            .filter_map(|action| async {
                match action {
                    iced_runtime::Action::Output(message) => Some(message),
                    _ => None,
                }
            })
            .collect(),
    )
}

pub(crate) fn confirm_and_finish(app: &mut App) {
    let _ = app.update(Message::ConfirmRemove);
    let result = moved(app, |_, _| {});
    finish(app, result);
}

fn error(app: &App) -> String {
    let dialog = app.removal.as_ref().expect("the question is open");
    dialog.error.as_ref().expect("an error").shown(&dialog.name)
}

fn shown(app: &App) -> Vec<String> {
    texts(app.remove_view(), Size::new(600.0, 900.0))
}

#[track_caller]
fn says(app: &App, wanted: &str) {
    let shown = shown(app);
    assert!(
        shown.iter().any(|text| text == wanted),
        "{wanted}: {shown:?}"
    );
}

fn bounds(laid: &mut crate::layout_probe::Laid<'_, Message>, id: &'static str) -> iced::Rectangle {
    let found = Arc::new(std::sync::Mutex::new(None));
    let sink = found.clone();
    laid.run(Box::new(iced::advanced::widget::operation::map(
        crate::library_menu::bounds_of(id),
        move |bounds| *sink.lock().unwrap() = bounds,
    )));
    found.lock().unwrap().expect(id)
}

#[test]
fn the_question_says_what_core_found() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    snapshot(&app.paths, "witcher", "before", &old);
    let changed = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86400);
    let registry = fs::File::options()
        .write(true)
        .open(old.join("system.reg"))
        .unwrap();
    registry.set_modified(changed).unwrap();
    asked(&mut app, "old-game");
    let shown_old = app.paths.contract(&old).unwrap();
    assert!(shown_old.starts_with("~/"));
    let snapshots = app
        .paths
        .default_prefix_root()
        .join(".wineo-snapshots/witcher");
    let snapshots = app.paths.contract(&snapshots).unwrap();
    let review = question(&app).review.clone().unwrap();
    for line in [
        "Move old-game to the trash?",
        shown_old.as_str(),
        &format!("Size: {}", crate::size::format_bytes(review.size)),
        "Last changed by Windows: 3 days ago",
        "In it that isn't Windows' own:",
        "C:\\Saves  2 KiB",
        "Name in the trash: witcher",
        &format!("Snapshots that go along: before in {snapshots}"),
        "wineo can't check whether other programs, other wineo folders, or your hooks and scripts use it.",
    ] {
        says(&app, line);
    }
}

#[test]
fn snapshots_that_stay_are_said_to() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    // Two folders of them, so neither goes along.
    snapshot(&app.paths, "a", "one", &old);
    snapshot(&app.paths, "b", "two", &old);
    asked(&mut app, "old-game");
    for name in ["a", "b"] {
        let dir = app.paths.default_prefix_root().join(SNAPSHOTS).join(name);
        let dir = app.paths.contract(&dir).unwrap();
        says(&app, &format!("Snapshots that stay: {dir}"));
    }
    says(&app, "Name in the trash: old-game");
}

#[test]
fn it_cant_be_confirmed_before_its_measured() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    page(&mut app);
    let _ = ask(&mut app, "old-game");
    says(&app, "Measuring it...");
    assert_eq!(app.remove_controls(), [CANCEL_ID]);
    let _ = app.update(Message::ConfirmRemove);
    assert!(app.change.is_none());
    measured(&mut app);
    assert_eq!(app.remove_controls(), [CANCEL_ID, REMOVE_ID]);
    assert!(!shown(&app).contains(&"Measuring it...".to_owned()));
}

#[test]
fn cancel_has_focus_and_tab_goes_round_the_two_buttons() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    page(&mut app);
    let task = ask(&mut app, "old-game");
    measured(&mut app);
    let _ = crate::focus_button::take_cycles();
    let mut tab = || {
        app.update(Message::Key(
            Key::Named(Named::Tab),
            Modifiers::empty(),
            iced::event::Status::Ignored,
        ))
    };
    let tabs = [tab(), tab()];
    let mut laid = lay_out(app.view(), app.window_size);
    // The look is part of the task as well, and starts when it's polled.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _runtime = runtime.enter();
    run_task(&mut laid, task);
    let id = iced::widget::Id::new;
    assert_eq!(laid.focused(), [id(CANCEL_ID)]);
    for (tab, on) in tabs.into_iter().zip([REMOVE_ID, CANCEL_ID]) {
        run_task(&mut laid, tab);
        assert_eq!(laid.focused(), [id(on)]);
    }
    let (messages, _) = press(&mut laid, Named::Enter, Modifiers::empty());
    assert!(
        matches!(messages[..], [Message::CancelRemove]),
        "{messages:?}"
    );
}

#[test]
fn escape_and_cancel_stop_the_measuring_and_move_nothing() {
    for escape in [false, true] {
        let (_root, mut app) = fixture();
        let old = make(&app.paths, "old-game");
        page(&mut app);
        let _ = ask(&mut app, "old-game");
        let token = app.removal.as_ref().unwrap().measure.clone();
        let generation = app.remove_generation;
        let _ = app.update(if escape {
            Message::Key(
                Key::Named(Named::Escape),
                Modifiers::empty(),
                iced::event::Status::Ignored,
            )
        } else {
            Message::CancelRemove
        });
        assert!(app.removal.is_none() && app.change.is_none() && token.is_canceled());
        // Its answer comes too late, also for the question asked after it.
        let late = look(&app.paths, "old-game", &token);
        assert_eq!(late.as_ref().unwrap_err(), &RemoveError::Canceled);
        let _ = ask(&mut app, "old-game");
        let _ = app.update(Message::LeftoverReviewed(generation, late));
        assert!(app.removal.as_ref().unwrap().error.is_none());
        assert!(question(&app).review.is_none());
        assert!(old.exists());
    }
}

#[test]
fn it_moves_says_so_with_undo_and_checks_again() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let (check, library) = (
        app.checkup_generation(&Scope::Global),
        app.library_generation,
    );
    let _ = app.update(Message::ConfirmRemove);
    assert_eq!(
        app.change.as_ref().unwrap().reason(),
        "Busy: removing old-game"
    );
    let mut said = Vec::new();
    let result = moved(&mut app, |event, _| said.push(event));
    assert_eq!(said, [RemoveEvent::Reading, RemoveEvent::Moving]);
    finish(&mut app, result);
    assert!(app.removal.is_none() && app.change.is_none() && !old.exists());
    let toast = app.toast.as_ref().unwrap();
    assert_eq!(toast.text, "Moved the prefix old-game to the trash.");
    assert!(app.checkup_generation(&Scope::Global) > check);
    assert!(app.library_generation > library && app.trash_refreshing);
    checked(&mut app);
    assert!(listed(&app).is_empty());

    let _ = app.update(Message::Undo);
    let id = trash::list(&app.paths).unwrap()[0].id.clone();
    assert!(matches!(&app.change, Some(Change::Restore { id: undone, .. }) if *undone == id));
    trash::restore(&app.paths, &id).unwrap();
    assert!(old.join("drive_c/Saves/one.sav").exists());
}

#[test]
fn the_bar_gives_the_other_name_it_has_in_the_trash() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    snapshot(&app.paths, "witcher", "before", &old);
    asked(&mut app, "old-game");
    confirm_and_finish(&mut app);
    assert_eq!(
        app.toast.as_ref().unwrap().text,
        "Moved the prefix old-game to the trash as witcher."
    );
}

#[test]
fn cancel_works_until_its_moving() {
    for (phase, open) in [
        (None, true),
        (Some(RemoveEvent::Waiting), true),
        (Some(RemoveEvent::Reading), true),
        (Some(RemoveEvent::Moving), false),
    ] {
        let (_root, mut app) = fixture();
        make(&app.paths, "old-game");
        asked(&mut app, "old-game");
        let _ = app.update(Message::ConfirmRemove);
        if let Some(phase) = phase {
            let _ = app.update(Message::RemoveProgress(app.change_generation, phase));
        }
        let expected: &[&str] = if open { &[CANCEL_ID] } else { &[] };
        assert_eq!(app.remove_controls(), expected);
        says(
            &app,
            match phase {
                None => "Checking it again...",
                Some(RemoveEvent::Waiting) => "Waiting for wine to exit",
                Some(RemoveEvent::Reading) => {
                    "Reading it before it moves. A large prefix takes a while."
                }
                Some(RemoveEvent::Moving) => "Moving it to the trash...",
            },
        );
        let _ = app.update(Message::CancelRemove);
        let Some(Change::Remove { token, .. }) = &app.change else {
            panic!("it goes on until core stops");
        };
        assert_eq!(token.is_canceled(), open);
        assert!(app.removal.is_some());
    }
}

#[test]
fn one_canceled_in_time_closes_without_a_word() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let _ = app.update(Message::ConfirmRemove);
    let _ = app.update(Message::CancelRemove);
    let result = moved(&mut app, |_, _| {});
    assert_eq!(result, Err(RemoveError::Canceled));
    finish(&mut app, result);
    assert!(app.removal.is_none() && app.toast.is_none() && app.change.is_none());
    assert!(old.exists());
    assert_eq!(listed(&app), ["old-game"]);
}

/// Stopped once it has a config, it's an ordinary environment.
#[test]
fn an_error_after_the_config_is_shown_whole_with_both_pages_fresh() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let (check, library) = (
        app.checkup_generation(&Scope::Global),
        app.library_generation,
    );
    let _ = app.update(Message::ConfirmRemove);
    // Cancel as it's read, by the button.
    let reading = Message::RemoveProgress(app.change_generation, RemoveEvent::Reading);
    let _ = app.update(reading);
    let result = {
        let app = std::cell::RefCell::new(&mut app);
        let review = question(&app.borrow()).review.clone().unwrap();
        let (paths, token) = (app.borrow().paths.clone(), running(&app.borrow()));
        move_it(&paths, &review, &token, |event| {
            assert_eq!(event, RemoveEvent::Reading);
            let _ = app.borrow_mut().update(Message::CancelRemove);
        })
    };
    finish(&mut app, result);
    let said = error(&app);
    assert!(
        said.starts_with("nothing is lost. old-game is an ordinary environment now"),
        "{said}"
    );
    assert!(
        said.ends_with(
            "This stopped it: removing environment canceled\n\
             It's in the Library now. Remove it there, with its prefix, to move it to the trash."
        ),
        "{said}"
    );
    says(&app, &said);
    assert!(app.paths.environment_config("old-game").exists() && old.exists());
    assert!(app.checkup_generation(&Scope::Global) > check);
    assert!(app.library_generation > library);

    // What it showed isn't so any more, so it can only be closed.
    assert_eq!(app.remove_controls(), [CANCEL_ID]);
    let _ = app.update(Message::ConfirmRemove);
    assert!(app.change.is_none());
    checked(&mut app);
    let _ = app.update(Message::CancelRemove);
    assert!(app.removal.is_none() && listed(&app).is_empty());
}

#[test]
fn one_that_changed_since_it_was_shown_stays() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    fs::rename(&old, old.with_file_name(".aside")).unwrap();
    make(&app.paths, "old-game");
    confirm_and_finish(&mut app);
    let path = app.paths.contract(&old).unwrap();
    assert_eq!(
        error(&app),
        format!("{path} isn't the folder that was shown any more. Nothing was moved.")
    );
    assert!(old.exists() && !app.paths.environment_config("old-game").exists());
}

#[test]
fn one_that_got_used_since_it_was_shown_stays() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let config = format!(
        "prefix = '{}'\nrunner = 'fake'\narch = 'win64'\n",
        old.display()
    );
    fs::write(app.paths.environment_config("other"), config).unwrap();
    confirm_and_finish(&mut app);
    let path = app.paths.contract(&old).unwrap();
    assert_eq!(
        error(&app),
        format!("something still uses {path}, so it stays where it is")
    );
    assert!(old.exists() && app.toast.is_none());
}

#[test]
fn a_program_using_it_is_named_instead_of_the_question() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    let script = old.join("drive_c/game.sh");
    write_script(&script, "#!/bin/sh\nread line\n");
    let mut command = std::process::Command::new(&script);
    command
        .env("WINEPREFIX", &old)
        .stdin(std::process::Stdio::piped());
    let mut game = KillOnDrop::new(command.spawn().unwrap());
    page(&mut app);
    let _ = ask(&mut app, "old-game");
    measured(&mut app);
    let said = error(&app);
    assert!(said.contains("is using"), "{said}");
    assert_eq!(app.remove_controls(), [CANCEL_ID]);
    game.kill().unwrap();
    game.wait().unwrap();
    let _ = app.update(Message::CancelRemove);
    let _ = ask(&mut app, "old-game");
    measured(&mut app);
    assert_eq!(app.remove_controls(), [CANCEL_ID, REMOVE_ID]);
}

/// The dialog keeps the sidebar shut, but another way in, such as the tray,
/// can leave the page.
#[test]
fn the_page_can_be_left_while_its_moving() {
    let (_root, mut app) = fixture();
    make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let _ = app.update(Message::ConfirmRemove);
    let _ = app.update(Message::Section(Section::Library));
    assert_eq!(app.section, Section::Checkup);
    let result = moved(&mut app, |_, _| {});
    let _ = app.switch_section(Section::Library);
    let check = app.checkup_generation(&Scope::Global);
    finish(&mut app, result);
    assert!(app.toast.is_some() && app.removal.is_none());
    // What it had isn't so any more, so it's checked for the way back.
    assert!(app.checkup_generation(&Scope::Global) > check);
    page(&mut app);
    let shown = texts(app.checkup_page(), Size::new(900.0, 900.0));
    assert!(!shown.contains(&"Move to trash".to_owned()), "{shown:?}");
}

#[test]
fn closing_the_app_waits_for_a_move_and_stops_one_that_can_be() {
    for moving in [false, true] {
        let (_root, mut app) = fixture();
        make(&app.paths, "old-game");
        asked(&mut app, "old-game");
        let _ = app.update(Message::ConfirmRemove);
        if moving {
            let _ = app.update(Message::RemoveProgress(
                app.change_generation,
                RemoveEvent::Moving,
            ));
        }
        let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
        let _ = app.update(Message::CancelAndClose);
        assert!(app.closing && app.foreground_busy());
        let Some(Change::Remove { token, .. }) = &app.change else {
            unreachable!()
        };
        assert_eq!(token.is_canceled(), !moving);
    }
}

#[test]
fn a_long_list_stops_with_how_many_more() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    for index in 0..MOST + 2 {
        fs::write(old.join(format!("drive_c/{index}.txt")), "x").unwrap();
    }
    asked(&mut app, "old-game");
    let shown = shown(&app);
    let items = shown.iter().filter(|text| text.starts_with("C:\\")).count();
    assert_eq!(items, MOST);
    says(&app, "And 3 more");
}

/// Every state in every language, in the smallest window: the buttons are in
/// view, and what doesn't fit scrolls.
#[test]
fn the_question_fits_the_smallest_window_in_every_language() {
    let (_root, mut app) = fixture();
    app.window_size = SMALLEST;
    let long = "a-prefix-with-a-name-that-goes-on-for-quite-a-while-without-a-space";
    let old = make(&app.paths, long);
    snapshot(&app.paths, long, "before-the-patch", &old);
    let fits = |app: &App, state: &str, buttons: &[&'static str]| {
        for tag in LANGUAGES {
            wineo_l10n::with_language(tag, || {
                let frame = iced::Rectangle::with_size(Size::new(460.0, 260.0));
                let mut view = app.remove_view();
                let laid = probe(&mut view, frame.size());
                assert_eq!(laid.scrollables.len(), 1, "{tag}, {state}");
                let spilled = laid.outside(frame);
                assert!(spilled.is_empty(), "{tag}, {state}: {spilled:?}");
                let (viewport, _) = laid.scrollables[0];
                assert!(viewport.height > 80.0, "{tag}, {state}: {viewport:?}");
                let mut laid = lay_out(app.remove_view(), frame.size());
                for id in buttons {
                    let bounds = bounds(&mut laid, id);
                    assert!(
                        bounds.height >= 32.0
                            && bounds.y >= viewport.y + viewport.height
                            && bounds.y + bounds.height <= frame.height,
                        "{tag}, {state}: {id} {bounds:?}"
                    );
                }
                let on = focusables(&mut laid).len();
                assert_eq!(on, app.remove_controls().len(), "{tag}, {state}");
            });
        }
    };
    page(&mut app);
    let _ = ask(&mut app, long);
    fits(&app, "measuring", &[CANCEL_ID]);
    measured(&mut app);
    fits(&app, "asking", &[CANCEL_ID, REMOVE_ID]);
    let _ = app.update(Message::ConfirmRemove);
    fits(&app, "checking", &[CANCEL_ID]);
    for phase in [
        RemoveEvent::Waiting,
        RemoveEvent::Reading,
        RemoveEvent::Moving,
    ] {
        let _ = app.update(Message::RemoveProgress(app.change_generation, phase));
        let on: &[&'static str] = if phase != RemoveEvent::Moving {
            &[CANCEL_ID]
        } else {
            &[]
        };
        fits(&app, &format!("{phase:?}"), on);
    }
    let result = moved(&mut app, |_, token| token.cancel());
    finish(&mut app, result);
    assert!(app.removal.as_ref().unwrap().error.is_some());
    fits(&app, "stopped", &[CANCEL_ID]);
}

/// In every state, only the folder's name, paths, and core's text aren't from
/// a catalog.
#[test]
fn the_question_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "vossk");
    snapshot(&app.paths, "krelt", "ystrad", &old);
    fs::rename(old.join("drive_c/Saves"), old.join("drive_c/qorvel")).unwrap();
    page(&mut app);
    let path = app.paths.contract(&old).unwrap();
    let snapshots = app
        .paths
        .default_prefix_root()
        .join(".wineo-snapshots/krelt");
    let snapshots = app.paths.contract(&snapshots).unwrap();
    let data = [
        path.as_str(),
        snapshots.as_str(),
        "C:\\qorvel",
        "vossk",
        "krelt",
        "ystrad",
        "real failure",
    ];
    let size = Size::new(600.0, 900.0);
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let _ = ask(&mut app, "vossk");
        sweep.look("measuring", app.remove_view(), size, &data);
        measured(&mut app);
        sweep.look("measured", app.remove_view(), size, &data);
        let _ = app.update(Message::ConfirmRemove);
        sweep.look("checking", app.remove_view(), size, &data);
        for phase in [
            RemoveEvent::Waiting,
            RemoveEvent::Reading,
            RemoveEvent::Moving,
        ] {
            let _ = app.update(Message::RemoveProgress(app.change_generation, phase));
            sweep.look(&format!("{phase:?}"), app.remove_view(), size, &data);
        }
        finish(&mut app, Err("real failure".into()));
        sweep.look("failed", app.remove_view(), size, &data);
        let dialog = app.removal.as_mut().unwrap();
        let error = wineo_core::text::Text::plain("real failure").into();
        dialog.error = Some(RemoveError::Registered(error));
        sweep.look("stopped", app.remove_view(), size, &data);
        sweep.done();
    });
}

/// Then the trash has it, not the Library.
#[test]
fn one_interrupted_while_moving_is_recovered_from_the_trash() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let _ = app.update(Message::ConfirmRemove);
    let away = old.with_file_name(".away");
    let result = moved(&mut app, |event, _| {
        if event == RemoveEvent::Moving {
            fs::rename(&old, &away).unwrap();
        }
    });
    finish(&mut app, result);
    let said = error(&app);
    let start = "Removing old-game didn't finish. Recover it from Trash.\n";
    assert!(said.starts_with(start), "{said}");
    assert!(!said.contains("It's in the Library now"), "{said}");
    assert!(away.exists());
}

/// The interrupted entry has the name the question gave, not the folder's.
#[test]
fn an_interrupted_one_is_called_what_the_trash_calls_it() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    snapshot(&app.paths, "witcher", "before", &old);
    asked(&mut app, "old-game");
    let _ = app.update(Message::ConfirmRemove);
    let result = moved(&mut app, |event, _| {
        if event == RemoveEvent::Moving {
            fs::rename(&old, old.with_file_name(".away")).unwrap();
        }
    });
    finish(&mut app, result);
    let pending = trash::pending_entries(&app.paths).unwrap();
    assert_eq!(pending[0].name, "witcher");
    let shown = shown(&app).join("\n");
    assert!(shown.contains("Removing witcher didn't finish."), "{shown}");
}

/// Somebody else's entry or environment isn't what this move left.
#[test]
fn what_was_there_before_the_move_isnt_taken_for_its_own() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    asked(&mut app, "old-game");
    let review = question(&app).review.clone().unwrap();
    let config = format!(
        "prefix = '{}'\nrunner = 'fake'\narch = 'win64'\n",
        old.display()
    );
    let file = app.paths.environment_config("old-game");
    fs::write(&file, config).unwrap();
    let refused = move_it(&app.paths, &review, &Token::new(), |_| {});
    assert!(
        matches!(refused, Err(RemoveError::Failed(_))),
        "{refused:?}"
    );
    fs::remove_file(file).unwrap();

    let away = old.with_file_name(".away");
    let interrupted = move_it(&app.paths, &review, &Token::new(), |event| {
        if event == RemoveEvent::Moving {
            fs::rename(&old, &away).unwrap();
        }
    });
    assert!(
        matches!(interrupted, Err(RemoveError::Unfinished(_))),
        "{interrupted:?}"
    );
    fs::rename(&away, &old).unwrap();
    let refused = move_it(&app.paths, &review, &Token::new(), |_| {});
    assert!(
        matches!(refused, Err(RemoveError::Failed(_))),
        "{refused:?}"
    );
}

/// The tasks themselves, from the press to the bar and back.
#[test]
fn the_buttons_look_at_and_move_the_one_they_are_for() {
    let (_root, mut app) = fixture();
    let (other, old) = (make(&app.paths, "a"), make(&app.paths, "old-game"));
    page(&mut app);
    let task = ask(&mut app, "old-game");
    drive(&mut app, task);
    assert_eq!(question(&app).review.as_ref().unwrap().path, old);
    let task = app.update(Message::ConfirmRemove);
    drive(&mut app, task);
    assert!(app.change.is_none() && app.removal.is_none());
    assert!(!old.exists() && other.exists());
    assert!(app.toast.is_some());
    assert!(!app.checkups[&Scope::Global].checking);

    let task = app.update(Message::Undo);
    drive(&mut app, task);
    assert!(old.exists() && app.change.is_none());
    assert!(app.paths.environment_config("old-game").exists());
}

/// What's wrong with it is on the page again too.
#[test]
fn undoing_any_removal_checks_the_page_again() {
    let (_root, mut app) = fixture();
    let config = "kind = 'native'\n[targets.game]\nexe = '/nowhere/game'\n";
    fs::write(app.paths.environment_config("broken"), config).unwrap();
    let entry = trash::remove(&app.paths, "broken", false).unwrap();
    app.toast = Some(Toast::new(entry));
    page(&mut app);
    let names_it = |app: &App| {
        texts(app.checkup_page(), Size::new(900.0, 900.0))
            .iter()
            .any(|text| text.contains("/nowhere/game"))
    };
    assert!(!names_it(&app));
    let task = app.update(Message::Undo);
    drive(&mut app, task);
    assert!(!app.checkups[&Scope::Global].checking && names_it(&app));
}

#[test]
fn canceling_reaches_the_tasks() {
    let (_root, mut app) = fixture();
    let old = make(&app.paths, "old-game");
    page(&mut app);
    let task = ask(&mut app, "old-game");
    app.removal.as_ref().unwrap().measure.cancel();
    drive(&mut app, task);
    assert!(question(&app).review.is_none());
    let error = &app.removal.as_ref().unwrap().error;
    assert_eq!(error, &Some(RemoveError::Canceled));
    let _ = app.update(Message::CancelRemove);

    asked(&mut app, "old-game");
    let task = app.update(Message::ConfirmRemove);
    let _ = app.update(Message::CancelRemove);
    drive(&mut app, task);
    assert!(app.change.is_none() && app.removal.is_none() && app.toast.is_none());
    assert!(old.exists());
    assert!(!app.paths.environment_config("old-game").exists());
}
