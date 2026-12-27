use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use wineo_core::capabilities::Capabilities;
use wineo_core::paths::Paths;
use wineo_core::runtime::State;

use super::*;
use crate::panel::PanelError;

/// Which child scenario to run, and the fake app folder it uses.
const CHILD: &str = "WINEO_GUI_SWITCH_CHILD";

fn moved(from: &str, to: &str) -> Option<Offer> {
    Some(Offer {
        name: "game".into(),
        from: from.into(),
        to: to.into(),
    })
}

#[test]
fn the_offer_names_the_other_crossover_only_when_it_alone_is_usable() {
    let only = |usable: &'static str| move |name: &str| name == usable;
    let mac = Capabilities::MACOS;
    assert_eq!(
        offer(mac, "game", "crossover-preview", only("crossover")),
        moved("crossover-preview", "crossover")
    );
    assert_eq!(
        offer(mac, "game", "crossover", only("crossover-preview")),
        moved("crossover", "crossover-preview")
    );
    // Its own app works, so the error is something else.
    assert_eq!(offer(mac, "game", "crossover", |_| true), None);
    // Neither is there to move to.
    assert_eq!(offer(mac, "game", "crossover", |_| false), None);
    assert_eq!(offer(mac, "game", "GE-Proton10-1", only("crossover")), None);
    // Nothing new shows off the macOS list.
    assert_eq!(
        offer(
            Capabilities::LINUX,
            "game",
            "crossover-preview",
            only("crossover")
        ),
        None
    );
}

fn booted(capabilities: Capabilities) -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    let mut app = App::boot_on(paths, capabilities).0;
    app.merge(vec![crate::tests::card("game", State::Inactive, 0)]);
    let _ = app.update(Message::OpenCard("game".into()));
    // A panel still sliding in draws nothing yet.
    app.panel_motion.snap(true);
    (root, app)
}

fn not_found() -> PanelError {
    PanelError {
        text: "runner `crossover-preview`: CrossOver Preview.app isn't installed".into(),
        cleanup: false,
        output: None,
    }
}

fn texts(app: &App) -> Vec<String> {
    crate::layout_probe::texts(app.view(), app.window_size)
}

fn found(name: &str) -> Option<Found> {
    Some(Found {
        offer: Offer {
            name: name.into(),
            from: "crossover-preview".into(),
            to: "crossover".into(),
        },
        config: "runner = 'crossover-preview'".into(),
    })
}

fn button() -> String {
    tr!("panel-switch-runner", runner = "crossover")
}

/// Answers the lookup that's out now.
fn answer(app: &mut App, found: Option<Found>) {
    let generation = app.runner_switch.generation;
    let _ = app.update(Message::SwitchOffered(generation, found));
}

/// A panel showing the error with its button.
fn offered() -> (tempfile::TempDir, App) {
    let (root, mut app) = booted(Capabilities::MACOS);
    let _ = app.update(Message::StartNeedsSwitch("game".into(), not_found()));
    answer(&mut app, found("game"));
    assert!(texts(&app).contains(&button()), "{:?}", texts(&app));
    (root, app)
}

fn error(text: &str) -> PanelError {
    PanelError {
        text: text.into(),
        ..not_found()
    }
}

/// `game` and `other`, `game` with its button.
fn offered_with_other() -> (tempfile::TempDir, App) {
    let (root, mut app) = offered();
    app.merge(vec![
        crate::tests::card("game", State::Inactive, 0),
        crate::tests::card("other", State::Inactive, 0),
    ]);
    (root, app)
}

#[test]
fn only_a_start_that_needs_the_switch_looks_for_it() {
    let is_offer = |message: &Message| matches!(message, Message::SwitchOffered(..));
    let (_root, mut app) = booted(Capabilities::MACOS);
    let task = app.update(Message::StartNeedsSwitch("game".into(), not_found()));
    assert_eq!(app.panel_error, Some(not_found()));
    let ran = crate::sort_control::tests::run_counting(task, false, 1, is_offer);
    assert!(ran.messages.iter().any(is_offer));

    // Any other failure asks nothing, now or when the library reloads.
    let (_root, mut app) = booted(Capabilities::MACOS);
    let _ = app.update(Message::StartFinished("game".into(), Err(not_found())));
    assert_eq!(app.recheck_switch().units(), 0);
    answer(&mut app, None);
    assert!(app.switch_shown().is_none());

    let (_root, mut linux) = booted(Capabilities::LINUX);
    let _ = linux.update(Message::StartNeedsSwitch("game".into(), not_found()));
    assert_eq!(linux.recheck_switch().units(), 0);
}

#[test]
fn the_error_offers_the_button_and_shows_what_it_did() {
    let (_root, mut app) = offered();
    assert!(app.update(Message::SwitchRunner).units() > 0);
    // Once is enough while it runs.
    assert!(!texts(&app).contains(&button()));
    assert_eq!(app.update(Message::SwitchRunner).units(), 0);
    let note = Saying::from("Moved 1 environment to crossover.");
    let _ = app.update(Message::RunnerSwitched(Ok(Done::Moved(note.clone()))));
    assert!(app.panel_error.is_none());
    assert_eq!(app.panel_note.as_ref(), Some(&note));
    assert!(texts(&app).contains(&note.whole()));
    assert!(app.switch_shown().is_none());
}

#[test]
fn a_late_lookup_drops() {
    let (_root, mut app) = booted(Capabilities::MACOS);
    let _ = app.update(Message::StartNeedsSwitch("game".into(), not_found()));
    let late = app.runner_switch.generation;
    // A reload looks again, so the first answer is out of date.
    app.merge(vec![crate::tests::card("game", State::Inactive, 0)]);
    let _ = app.update(Message::SwitchOffered(late, found("game")));
    assert!(app.switch_shown().is_none());
    answer(&mut app, found("game"));
    assert!(app.switch_shown().is_some());

    // One still out when the error goes finds nothing to answer.
    app.merge(vec![crate::tests::card("game", State::Inactive, 0)]);
    let late = app.runner_switch.generation;
    app.panel_error = Some(error("it would not stop"));
    let _ = app.update(Message::SwitchOffered(late, found("game")));
    let _ = app.update(Message::SwitchOffered(late, found("game")));
    assert!(app.switch_shown().is_none());
}

#[test]
fn the_offer_goes_with_the_error_it_answers() {
    // Another error on the same card.
    let (_root, mut app) = offered();
    let _ = app.update(Message::StopFinished(
        "game".into(),
        Err(error("it would not stop")),
    ));
    assert!(!texts(&app).contains(&button()));
    assert_eq!(app.update(Message::SwitchRunner).units(), 0);
    // And it doesn't come back with the same words.
    app.panel_error = Some(not_found());
    assert!(app.switch_shown().is_none());

    // The panel closing, or another card.
    let (_root, mut app) = offered_with_other();
    let _ = app.update(Message::ClosePanel);
    assert!(app.switch_shown().is_none());
    let (_root, mut app) = offered_with_other();
    let _ = app.update(Message::OpenCard("other".into()));
    assert!(app.switch_shown().is_none());
}

#[test]
fn the_offer_goes_when_the_config_changes() {
    let (_root, mut app) = offered();
    // A reload that finds the same config keeps it.
    app.merge(vec![crate::tests::card("game", State::Inactive, 0)]);
    answer(&mut app, found("game"));
    assert!(app.switch_shown().is_some());
    app.merge(vec![crate::tests::card("game", State::Inactive, 0)]);
    let mut changed = found("game").unwrap();
    changed.config.push_str("\ngamemode = true");
    answer(&mut app, Some(changed.clone()));
    assert!(app.switch_shown().is_none());
    // The next reload doesn't bring it back.
    assert_eq!(app.recheck_switch().units(), 0);

    // A runner that changed or works again finds nothing.
    let (_root, mut app) = offered();
    app.merge(vec![crate::tests::card("game", State::Inactive, 0)]);
    answer(&mut app, None);
    assert!(app.switch_shown().is_none());
    assert_eq!(app.panel_error, Some(not_found()));
    assert_eq!(app.recheck_switch().units(), 0);
}

#[test]
fn a_switch_that_fails_says_why_in_the_error() {
    let (_root, mut app) = offered();
    let _ = app.update(Message::SwitchRunner);
    let _ = app.update(Message::RunnerSwitched(Err("no runner".into())));
    assert_eq!(app.panel_error, Some(error("no runner")));
    assert!(app.switch_shown().is_none());
}

#[test]
fn a_stale_click_says_nothing_moved_and_keeps_the_error() {
    let (_root, mut app) = offered();
    let _ = app.update(Message::SwitchRunner);
    let _ = app.update(Message::RunnerSwitched(Ok(Done::Stale)));
    assert_eq!(app.panel_error, Some(not_found()));
    assert_eq!(app.panel_note, Some(tr!("runner-switch-stale").into()));
    assert!(app.switch_shown().is_none());
}

#[test]
fn the_result_waits_for_the_card_that_started_it() {
    for result in [
        Ok(Done::Moved("moved".into())),
        Err(Saying::from("no runner")),
    ] {
        let shows = |app: &App| match &result {
            Ok(_) => app.panel_note.as_deref() == Some("moved"),
            Err(text) => app.panel_error == Some(error(text)),
        };
        // Another card's panel, with an error of its own.
        let (_root, mut app) = offered_with_other();
        let _ = app.update(Message::SwitchRunner);
        let _ = app.update(Message::OpenCard("other".into()));
        app.panel_error = Some(error("other's"));
        let _ = app.update(Message::RunnerSwitched(result.clone()));
        assert_eq!(app.panel_error, Some(error("other's")));
        assert_eq!(app.panel_note, None);
        let _ = app.update(Message::OpenCard("game".into()));
        assert!(shows(&app), "{result:?}");
        // Once.
        assert!(app.runner_switch.held.is_empty());

        // The card's own panel, closed.
        let (_root, mut app) = offered_with_other();
        let _ = app.update(Message::SwitchRunner);
        let _ = app.update(Message::ClosePanel);
        let _ = app.update(Message::RunnerSwitched(result.clone()));
        assert!(app.panel_error.is_none() && app.panel_note.is_none());
        // Walking back onto it with the panel open shows it too.
        app.selected = Some("game".into());
        app.selection_changed();
        assert!(!shows(&app), "the panel is closed");
        app.panel_open = true;
        app.selection_changed();
        assert!(shows(&app), "{result:?}");
    }
}

#[test]
fn a_result_keeps_an_error_it_doesnt_answer() {
    let (_root, mut app) = offered();
    let _ = app.update(Message::SwitchRunner);
    app.panel_error = Some(error("it would not stop"));
    let _ = app.update(Message::RunnerSwitched(Err("no runner".into())));
    assert_eq!(app.panel_error, Some(error("it would not stop\nno runner")));

    let (_root, mut app) = offered();
    let _ = app.update(Message::SwitchRunner);
    app.panel_error = Some(error("it would not stop"));
    let _ = app.update(Message::RunnerSwitched(Ok(Done::Moved("moved".into()))));
    assert_eq!(app.panel_error, Some(error("it would not stop")));
    assert_eq!(app.panel_note.as_deref(), Some("moved"));
}

#[test]
fn a_held_result_goes_with_its_card() {
    let (_root, mut app) = offered_with_other();
    let _ = app.update(Message::SwitchRunner);
    let _ = app.update(Message::OpenCard("other".into()));
    let _ = app.update(Message::RunnerSwitched(Err("no runner".into())));
    assert_eq!(app.runner_switch.held.len(), 1);
    let _ = app.cards_loaded(vec![crate::tests::card("other", State::Inactive, 0)]);
    assert!(app.runner_switch.held.is_empty());
}

#[test]
fn a_running_switch_holds_a_close_and_other_management() {
    let (_root, mut app) = offered();
    // Other work holds the switch off as well.
    let _ = app.open_settings();
    app.settings.as_mut().unwrap().saving = true;
    assert_eq!(app.switch_runner().units(), 0);
    app.settings = None;
    assert!(!app.management_busy() && !app.exit_waits());

    let _ = app.update(Message::SwitchRunner);
    assert!(app.management_busy() && app.foreground_busy());
    assert_eq!(app.abandoned_work(), ["moving environments"]);
    let _ = app.update(Message::Add);
    assert!(app.flow.is_none(), "Add opened while environments move");
    // Closing asks, and then waits for the last file.
    let _ = app.close_requested();
    assert!(app.close_prompt && !app.close_quietly && !app.exiting);
    let _ = app.update(Message::CancelAndClose);
    assert!(app.closing && !app.exiting);
    let _ = app.update(Message::RunnerSwitched(Ok(Done::Moved("moved".into()))));
    assert!(app.exiting);
}

#[test]
fn every_result_line_is_worded() {
    let why = |text: &str| anyhow::Error::msg(text.to_owned());
    let switched = Switched {
        moved: vec!["alpha".into(), "beta".into()],
        running: vec!["hades".into(), "ori".into()],
        changed: vec!["celeste".into()],
        warned: vec![("beta".into(), why("no entry"))],
        refused: vec![("hob".into(), why("not a Preview bottle"))],
    };
    assert_eq!(
        words(&switched, "crossover", "crossover-preview"),
        "Moved 2 environments to crossover-preview. 2 are running and were skipped: hades, ori\n\
         celeste no longer uses crossover, so it was skipped.\n\
         beta moved to crossover-preview, but: no entry\n\
         hob stays on crossover: not a Preview bottle"
    );
    let moved = Switched {
        moved: vec!["alpha".into()],
        ..Switched::default()
    };
    assert_eq!(
        words(&moved, "crossover", "crossover-preview"),
        "Moved 1 environment to crossover-preview."
    );
}

/// Runs in a child, whose `WINEO_TEST_CROSSOVER` points both CrossOver
/// names at a fake app, which the switch needs to resolve the runner it
/// moves to. The parent never sets it, since tests share one process.
#[test]
fn switch_child() {
    let Some(root) = std::env::var_os(CHILD) else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let home = root.clone();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for name in ["alpha", "beta"] {
        let bottle = root.join("bottles").join(name);
        fs::create_dir_all(bottle.join("drive_c/windows/system32")).unwrap();
        fs::write(
            bottle.join("system.reg"),
            "WINE REGISTRY Version 2\n\n#arch=win64\n",
        )
        .unwrap();
        fs::write(
            bottle.join("cxbottle.conf"),
            format!(
                "[Bottle]\n\"BottleID\" = \"test-{name}\"\n\"WineArch\" = \"arm64\"\n\
                 \"Preview\" = \"1\"\n\"MenuMode\" = \"ignore\"\n\"AssocMode\" = \"ignore\"\n"
            ),
        )
        .unwrap();
        fs::write(
            paths.environment_config(name),
            format!(
                "prefix = {:?}\nrunner = \"crossover-preview\"\narch = \"win64\"\n",
                bottle.display().to_string()
            ),
        )
        .unwrap();
    }
    let mac = Capabilities::MACOS;
    let offer = |from: &str, to: &str| Offer {
        name: "alpha".into(),
        from: from.into(),
        to: to.into(),
    };
    // The fake app answers to both names, so which are usable is said here.
    let only = |usable: &'static str| move |name: &str| name == usable;
    let there = offer("crossover-preview", "crossover");
    let config = |name: &str| fs::read_to_string(paths.environment_config(name)).unwrap();
    // The runner works again, neither works, or the environment moved on.
    let stale = Ok(Done::Stale);
    assert_eq!(run(&paths, mac, &there, |_| true), stale);
    assert_eq!(run(&paths, mac, &there, |_| false), stale);
    let back = offer("crossover", "crossover-preview");
    assert_eq!(run(&paths, mac, &back, only("crossover-preview")), stale);
    for name in ["alpha", "beta"] {
        assert!(config(name).contains("runner = \"crossover-preview\""));
    }

    assert_eq!(
        run(&paths, mac, &there, only("crossover")),
        Ok(Done::Moved("Moved 2 environments to crossover.".into()))
    );
    for name in ["alpha", "beta"] {
        assert!(
            config(name).contains("runner = \"crossover\""),
            "{}",
            config(name)
        );
    }

    // On the way back one runs, and one folder is no bottle any more.
    fs::remove_file(root.join("bottles/beta/cxbottle.conf")).unwrap();
    fs::write(
        paths.environment_config("hades"),
        config("alpha").replace("/alpha", "/hades"),
    )
    .unwrap();
    let locks = wineo_core::operation::Locks::new(&paths);
    let running = locks
        .acquire(wineo_core::operation::Operation::Launch, "hades", &[])
        .unwrap();
    let done = run(&paths, mac, &back, only("crossover-preview")).unwrap();
    drop(running);
    let Done::Moved(text) = done else {
        panic!("nothing moved");
    };
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(
        lines[0],
        "Moved 1 environment to crossover-preview. 1 is running and was skipped: hades"
    );
    assert!(lines[1].starts_with("beta stays on crossover: "), "{text}");
    assert_eq!(lines.len(), 2, "{text}");

    // A runner to move to that doesn't resolve moves nothing.
    assert!(wineo_core::runners::switch::switch(&paths, "crossover", "nowhere").is_err());
}

#[test]
fn the_switch_moves_every_environment_and_words_it_like_the_terminal() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("CrossOver.app");
    crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "runner_switch::tests::switch_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, root.path())
        .env(wineo_core::crossover::TEST_SWITCH, &app)
        .env_remove("WINEO_TEST_LINUX_RUNNERS")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = crate::test_script::KillOnDrop::new(child);
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the child never ended"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn what_a_switch_did_follows_the_language() {
    let switched = Switched {
        moved: vec!["game".into()],
        ..Switched::default()
    };
    let note = super::note(switched, "crossover-preview", "crossover");
    assert_eq!(note.whole(), "Moved 1 environment to crossover.");
    let shown = wineo_l10n::with_language("en-x-pseudo", || note.whole());
    assert!(!shown.contains("Moved"), "{shown}");
}
