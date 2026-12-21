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

#[test]
fn a_failed_start_looks_for_the_other_crossover_only_on_macos() {
    let (_root, mut mac) = booted(Capabilities::MACOS);
    assert!(mac.look_for_switch("game").units() > 0);
    let (_root, mut linux) = booted(Capabilities::LINUX);
    assert_eq!(linux.look_for_switch("game").units(), 0);
}

#[test]
fn a_start_that_fails_asks_for_an_offer() {
    let is_offer = |message: &Message| matches!(message, Message::SwitchOffered(_));
    let (_root, mut app) = booted(Capabilities::MACOS);
    let task = app.update(Message::StartFinished("game".into(), Err(not_found())));
    let ran = crate::sort_control::tests::run_counting(task, false, 1, is_offer);
    assert!(ran.messages.iter().any(is_offer));
}

#[test]
fn the_error_offers_the_button_and_shows_what_it_did() {
    let (_root, mut app) = booted(Capabilities::MACOS);
    let button = tr!("panel-switch-runner", runner = "crossover");
    let _ = app.update(Message::StartFinished("game".into(), Err(not_found())));
    let _ = app.update(Message::SwitchOffered(moved(
        "crossover-preview",
        "crossover",
    )));
    assert!(texts(&app).contains(&button), "{:?}", texts(&app));
    // Only beside the error it answers.
    let error = app.panel_error.take();
    assert!(app.switch_shown().is_none());
    app.panel_error = error;

    // No offer, or another card's, shows nothing.
    let _ = app.update(Message::SwitchOffered(None));
    assert!(!texts(&app).contains(&button));
    let _ = app.update(Message::SwitchOffered(Some(Offer {
        name: "other".into(),
        ..moved("crossover-preview", "crossover").unwrap()
    })));
    assert!(!texts(&app).contains(&button));
    assert_eq!(app.update(Message::SwitchRunner).units(), 0);

    let _ = app.update(Message::SwitchOffered(moved(
        "crossover-preview",
        "crossover",
    )));
    assert!(app.update(Message::SwitchRunner).units() > 0);
    // Once is enough while it runs.
    assert!(!texts(&app).contains(&button));
    assert_eq!(app.update(Message::SwitchRunner).units(), 0);
    let note = "Moved 1 environment to crossover.".to_owned();
    let _ = app.update(Message::RunnerSwitched(Ok(note.clone())));
    assert!(app.panel_error.is_none());
    assert_eq!(app.panel_note.as_ref(), Some(&note));
    assert!(texts(&app).contains(&note));
}

#[test]
fn a_switch_that_fails_says_why_in_the_error() {
    let (_root, mut app) = booted(Capabilities::MACOS);
    let _ = app.update(Message::StartFinished("game".into(), Err(not_found())));
    let _ = app.update(Message::SwitchOffered(moved(
        "crossover-preview",
        "crossover",
    )));
    let _ = app.update(Message::SwitchRunner);
    let _ = app.update(Message::RunnerSwitched(Err("no runner".into())));
    assert_eq!(app.panel_error.as_ref().unwrap().text, "no runner");
    assert!(app.switch_shown().is_none());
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
    assert_eq!(
        run(&paths, "crossover-preview", "crossover").unwrap(),
        "Moved 2 environments to crossover."
    );
    for name in ["alpha", "beta"] {
        let config = fs::read_to_string(paths.environment_config(name)).unwrap();
        assert!(config.contains("runner = \"crossover\""), "{config}");
    }
    assert_eq!(
        run(&paths, "crossover-preview", "crossover").unwrap(),
        "No environments use crossover-preview."
    );
    // A runner to move to that doesn't resolve moves nothing.
    assert!(run(&paths, "crossover", "nowhere").is_err());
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
