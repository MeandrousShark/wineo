use super::*;
use std::time::Duration;

#[test]
fn finished_after_hook_reports_a_panel_note() {
    let messages = after_stop_messages(launch::StopOutcome::NotRunning {
        messages: Vec::new(),
    });
    assert_eq!(messages, vec!["The after hook already ended."]);
}

#[test]
fn capture_is_only_created_for_the_selected_before_hook() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let config = paths.environment_config("app");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        "schema_version = 1\nkind = 'native'\n[targets.app]\nexe = '/missing'\n",
    )
    .unwrap();
    assert!(hook_capture(&paths, "app", "app").unwrap().is_none());
    std::fs::write(&config, "schema_version = 1\nkind = 'native'\n[hooks]\nbefore = 'echo output; echo error >&2; exit 3'\n[targets.app]\nexe = '/missing'\n[targets.disabled]\nexe = '/missing'\nhooks = false\n").unwrap();
    assert!(hook_capture(&paths, "app", "disabled").unwrap().is_none());
    let capture = hook_capture(&paths, "app", "app").unwrap().unwrap();
    let error = launch::prepare(
        &paths,
        "app",
        &Overrides {
            target: Some("app".into()),
            ..Overrides::default()
        },
        &Token::new(),
        wineo_core::hooks::Output::File(capture.try_clone().unwrap()),
        |_| {},
    )
    .err()
    .expect("before hook should fail");
    let mut capture = capture.finish().unwrap();
    let mapped = launch_error(&error, Some(&mut capture), None);
    assert_eq!(
        mapped.text,
        "Launch canceled: the before hook exited with code 3."
    );
    assert_eq!(mapped.output.as_deref(), Some("output\nerror"));
}

#[test]
fn failed_before_shows_only_last_twenty_output_lines() {
    let mut capture = tempfile::tempfile().unwrap();
    for index in 0..30 {
        writeln!(capture, "line {index}\r").unwrap();
    }
    write!(capture, "partial").unwrap();
    let error = anyhow::Error::new(wineo_core::Error::BeforeHookFailed(7));
    let mapped = launch_error(&error, Some(&mut capture), None);
    assert_eq!(
        mapped.text,
        "Launch canceled: the before hook exited with code 7."
    );
    let output = mapped.output.unwrap();
    assert_eq!(output.lines().count(), 20);
    assert!(output.starts_with("line 11\n"));
    assert!(output.ends_with("line 29\npartial"));
    assert!(!output.contains('\r'));
}

#[test]
fn failed_launch_shows_cleanup_output_after_before_and_keeps_twenty_lines() {
    for before in [None, Some("echo before")] {
        for lines in [1, 25] {
            let root = tempfile::tempdir().unwrap();
            let paths = Paths::from_lookup(|key| {
                (key == "HOME").then(|| root.path().as_os_str().to_owned())
            })
            .unwrap();
            let config = paths.environment_config("app");
            std::fs::create_dir_all(config.parent().unwrap()).unwrap();
            let before_config = before
                .map(|command| format!("before = '{command}'\n"))
                .unwrap_or_default();
            std::fs::write(
                config,
                format!(
                    "kind = 'native'\n[hooks]\n{before_config}after = 'i=0; while [ $i -lt {lines} ]; do echo cleanup-$i >&2; i=$((i+1)); done'\n[targets.app]\nexe = '{}'\n",
                    root.path().join("missing").display()
                ),
            )
            .unwrap();
            let capture = hook_capture(&paths, "app", "app").unwrap().unwrap();
            let mut after_output_start = None;
            let error = launch::start(
                &paths,
                "app",
                Overrides::default(),
                &root.path().join("unused-supervisor"),
                &Token::new(),
                wineo_core::hooks::Output::File(capture.try_clone().unwrap()),
                Output::Inherit,
                |event| {
                    if matches!(event, launch::LaunchEvent::AfterHook(_)) {
                        after_output_start = Some(capture.position().unwrap());
                    }
                },
            )
            .unwrap_err();
            let mut capture = capture.finish().unwrap();
            let mapped = launch_error(&error, Some(&mut capture), after_output_start);
            assert_eq!(mapped.text, PanelError::from_error(&error).text);
            let mut expected = Vec::new();
            if before.is_some() {
                expected.push("before".to_owned());
            }
            expected.extend((0..lines).map(|index| format!("cleanup-{index}")));
            let expected = expected[expected.len().saturating_sub(20)..].join("\n");
            assert_eq!(mapped.output.as_deref(), Some(expected.as_str()));
        }
    }
}

#[test]
fn silent_cleanup_keeps_successful_before_output_hidden() {
    let mut capture = tempfile::tempfile().unwrap();
    writeln!(capture, "successful before output").unwrap();
    let after_output_start = Some(capture.metadata().unwrap().len());
    let error = anyhow::anyhow!("missing executable");
    assert!(
        launch_error(&error, Some(&mut capture), after_output_start)
            .output
            .is_none()
    );
}

#[test]
fn empty_capture_and_other_errors_have_no_hook_output() {
    let mut capture = tempfile::tempfile().unwrap();
    let failure = anyhow::Error::new(wineo_core::Error::BeforeHookFailed(1));
    assert!(
        launch_error(&failure, Some(&mut capture), None)
            .output
            .is_none()
    );
    writeln!(capture, "successful before output").unwrap();
    let error = anyhow::anyhow!("missing executable");
    assert!(
        launch_error(&error, Some(&mut capture), None)
            .output
            .is_none()
    );
}

#[test]
fn capture_bounds_long_and_invalid_utf8_output() {
    let mut capture = tempfile::tempfile().unwrap();
    capture.write_all(&vec![0xff; 100_000]).unwrap();
    writeln!(capture, "\nlast line").unwrap();
    let output = captured_tail(&mut capture).unwrap();
    assert!(output.ends_with("last line"));
    assert!(output.chars().count() <= 64 * 1024);
}

#[test]
fn hook_capture_stays_bounded_while_a_chatty_hook_runs() {
    use std::os::unix::fs::FileTypeExt;

    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let config = paths.environment_config("app");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        "kind = 'native'\n[hooks]\nbefore = 'yes x | head -c 4194304; echo last line; exit 8'\n[targets.app]\nexe = '/missing'\n",
    )
    .unwrap();
    let capture = hook_capture(&paths, "app", "app").unwrap().unwrap();
    assert!(
        capture
            .writer
            .as_ref()
            .unwrap()
            .metadata()
            .unwrap()
            .file_type()
            .is_socket()
    );
    let error = launch::prepare(
        &paths,
        "app",
        &Overrides {
            target: Some("app".into()),
            ..Overrides::default()
        },
        &Token::new(),
        wineo_core::hooks::Output::File(capture.try_clone().unwrap()),
        |_| {},
    )
    .err()
    .expect("before hook should fail");
    capture.position().unwrap();
    let state = capture.state.lock().unwrap();
    assert!(state.bytes.len() <= HOOK_CAPTURE_LIMIT);
    assert!(state.bytes.capacity() <= HOOK_CAPTURE_LIMIT);
    assert!(state.total > 4 * 1024 * 1024);
    drop(state);
    let mut snapshot = capture.finish().unwrap();
    assert_eq!(snapshot.bytes.len(), HOOK_CAPTURE_LIMIT);
    assert!(snapshot.tail().unwrap().ends_with("last line"));
    assert!(
        launch_error(&error, Some(&mut snapshot), None)
            .output
            .unwrap()
            .ends_with("last line")
    );
}

/// Voluntary context switches of the capture reader thread called `name`.
#[cfg(target_os = "linux")]
fn reader_wakeups(name: &str) -> u64 {
    let mut total = 0;
    for task in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        let path = task.path();
        if std::fs::read_to_string(path.join("comm")).is_ok_and(|comm| comm.trim() == name)
            && let Ok(status) = std::fs::read_to_string(path.join("status"))
        {
            total += status
                .lines()
                .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
                .and_then(|count| count.trim().parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    total
}

// Only Linux counts a thread's switches, in /proc.
#[cfg(target_os = "linux")]
#[test]
fn an_idle_capture_reader_does_not_wake() {
    let capture = HookCapture::named("idle-capture").unwrap();
    thread::sleep(Duration::from_millis(100));
    let before = reader_wakeups("idle-capture");
    thread::sleep(Duration::from_secs(1));
    let woke = reader_wakeups("idle-capture") - before;
    eprintln!("reader wakeups in 1 s idle: {woke}");
    drop(capture);
    assert!(woke < 5, "reader woke {woke} times while idle");
}

#[test]
fn the_readers_loop_stays_put_until_there_is_output() {
    let capture = HookCapture::new().unwrap();
    let mut writer = capture.try_clone().unwrap();
    // Looks at the shared state only, so position() cannot do the read.
    let wait_for = |what: &str, done: &dyn Fn(&CaptureState) -> bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !done(&capture.state.lock().unwrap()) {
            assert!(std::time::Instant::now() < deadline, "{what}");
            thread::sleep(Duration::from_millis(5));
        }
    };
    wait_for("the reader never started", &|state| state.rounds > 0);
    thread::sleep(Duration::from_secs(1));
    let rounds = capture.state.lock().unwrap().rounds;
    assert!(rounds < 3, "{rounds} rounds with nothing to read");

    writer.write_all(b"hello\n").unwrap();
    wait_for("the reader missed the output", &|state| state.total == 6);
    assert!(capture.state.lock().unwrap().rounds > rounds);
}

#[test]
fn the_reader_picks_up_output_without_being_asked() {
    let capture = HookCapture::new().unwrap();
    let mut writer = capture.try_clone().unwrap();
    writer.write_all(b"hello\n").unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    // Looks at the shared state only, so position() cannot do the read.
    while capture.state.lock().unwrap().total < 6 {
        assert!(std::time::Instant::now() < deadline, "reader never woke");
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(capture.state.lock().unwrap().bytes, b"hello\n");
}

#[test]
fn position_counts_everything_written_before_the_call() {
    let capture = HookCapture::new().unwrap();
    let mut writer = capture.try_clone().unwrap();
    let mut written = 0;
    for round in 0..200 {
        let line = format!("line {round}\n");
        writer.write_all(line.as_bytes()).unwrap();
        written += line.len() as u64;
        assert_eq!(capture.position().unwrap(), written);
    }
    let snapshot = capture.finish().unwrap();
    assert_eq!(snapshot.total, written);
}

/// Runs `end` on another thread and fails instead of hanging.
fn finishes_promptly(end: impl FnOnce() + Send + 'static) {
    let (sender, receiver) = std::sync::mpsc::channel();
    thread::spawn(move || {
        end();
        let _ = sender.send(());
    });
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the reader stayed blocked");
}

#[test]
fn finish_ends_the_reader_while_a_grandchild_holds_the_write_end() {
    let capture = HookCapture::new().unwrap();
    let mut held = capture.try_clone().unwrap();
    held.write_all(b"before\n").unwrap();
    // Let the reader block in its wait first.
    thread::sleep(Duration::from_millis(50));
    held.write_all(b"last\n").unwrap();
    finishes_promptly(move || {
        let mut snapshot = capture.finish().unwrap();
        assert_eq!(snapshot.size().unwrap(), 12);
        assert_eq!(snapshot.tail().unwrap(), "before\nlast");
    });
    drop(held);
}

#[test]
fn dropping_the_capture_ends_the_reader_while_a_grandchild_holds_the_write_end() {
    let capture = HookCapture::new().unwrap();
    let held = capture.try_clone().unwrap();
    thread::sleep(Duration::from_millis(50));
    finishes_promptly(move || drop(capture));
    drop(held);
}

#[test]
fn capture_finish_drains_pending_output() {
    for _ in 0..32 {
        let capture = HookCapture::new().unwrap();
        let mut writer = capture.try_clone().unwrap();
        writer.write_all(b"before\n").unwrap();
        drop(writer);
        let mut snapshot = capture.finish().unwrap();
        assert_eq!(snapshot.size().unwrap(), 7);
        assert_eq!(snapshot.tail().unwrap(), "before");
    }
}

/// macOS drops what a socket holds when its read side is shut while the
/// other end is still open, so it has to be read first.
#[test]
fn finish_keeps_output_the_reader_had_not_reached() {
    let capture = HookCapture::new().unwrap();
    let mut held = capture.try_clone().unwrap();
    let (state, done) = (capture.state.clone(), capture.done.clone());
    // Keeps the reader from the output until the capture is ending.
    let busy = state.lock().unwrap();
    held.write_all(b"last\n").unwrap();
    let ending = thread::spawn(move || capture.finish().unwrap().total);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !done.load(Ordering::Acquire) {
        assert!(
            std::time::Instant::now() < deadline,
            "it never began ending"
        );
        thread::yield_now();
    }
    thread::sleep(Duration::from_millis(50));
    drop(busy);
    assert_eq!(ending.join().unwrap(), 5);
    drop(held);
}

#[test]
fn finish_ends_while_something_never_stops_writing() {
    let capture = HookCapture::new().unwrap();
    let mut held = capture.try_clone().unwrap();
    held.write_all(b"x").unwrap();
    // Ends when the capture closes the socket.
    let chatty = thread::spawn(move || while held.write_all(&[b'x'; 4096]).is_ok() {});
    thread::sleep(Duration::from_millis(50));
    finishes_promptly(move || assert!(capture.finish().unwrap().total > 0));
    chatty.join().unwrap();
}

#[test]
fn silent_cleanup_after_chatty_before_hides_before_output() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let config = paths.environment_config("app");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        format!(
            "kind = 'native'\n[hooks]\nbefore = 'yes x | head -c 4194304; echo before-final'\nafter = 'true'\n[targets.app]\nexe = '{}'\n",
            root.path().join("missing").display()
        ),
    )
    .unwrap();
    let capture = hook_capture(&paths, "app", "app").unwrap().unwrap();
    let mut after_output_start = None;
    let error = launch::start(
        &paths,
        "app",
        Overrides::default(),
        &root.path().join("unused-supervisor"),
        &Token::new(),
        wineo_core::hooks::Output::File(capture.try_clone().unwrap()),
        Output::Inherit,
        |event| {
            if matches!(event, launch::LaunchEvent::AfterHook(_)) {
                after_output_start = Some(capture.position().unwrap());
            }
        },
    )
    .unwrap_err();
    let mut snapshot = capture.finish().unwrap();
    let before_end = after_output_start.expect("cleanup should run");
    assert!(before_end > 4 * 1024 * 1024);
    assert_eq!(snapshot.total, before_end);
    assert!(snapshot.tail().unwrap().ends_with("before-final"));
    assert!(
        launch_error(&error, Some(&mut snapshot), after_output_start)
            .output
            .is_none()
    );
}

#[test]
fn capture_load_failure_defers_to_launch() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let config = paths.environment_config("app");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(config, "not valid toml = [").unwrap();
    assert!(hook_capture(&paths, "app", "app").unwrap().is_none());
    assert!(
        launch::prepare(
            &paths,
            "app",
            &Overrides::default(),
            &Token::new(),
            wineo_core::hooks::Output::Inherit,
            |_| {},
        )
        .is_err()
    );
}

#[test]
fn a_launch_warning_and_a_missing_wayland_session_become_panel_notes() {
    assert_eq!(
        launch_note(&launch::LaunchEvent::Warning(
            wineo_core::text::Text::plain("Can't write RetroArch's quit file: denied.".to_owned())
                .into()
        ))
        .as_deref(),
        Some("Warning: Can't write RetroArch's quit file: denied.")
    );
    assert_eq!(
        launch_note(&launch::LaunchEvent::NoWaylandSession).as_deref(),
        Some("No Wayland session is available")
    );
    assert_eq!(launch_note(&launch::LaunchEvent::Starting), None);
}

/// Only the after hook's, which the log had before the panel said it too, and
/// in English, whatever game is picked by then.
#[test]
fn an_after_hook_that_fails_is_in_the_log_too() {
    use launch::LaunchEvent;
    let warning = || {
        let error = wineo_core::Error::ExeNotFound("game.exe".into());
        LaunchEvent::Warning(wineo_core::text::Message::of_error(&error))
    };
    let mut undoing = false;
    let mut line = |event: &LaunchEvent| after_hook_warning(event, &mut undoing);
    wineo_l10n::with_language("en-x-pseudo", || {
        assert_eq!(line(&warning()), None);
        assert_eq!(line(&LaunchEvent::AfterHook(Token::new())), None);
        assert_eq!(
            line(&warning()).unwrap(),
            format!(
                "warning: {}",
                wineo_core::Error::ExeNotFound("game.exe".into())
            )
        );
        assert_eq!(line(&LaunchEvent::Starting), None);
    });
}

#[test]
fn an_epic_game_starting_offline_says_so_in_the_panel() {
    let notice = "Epic didn't answer, so fowl starts offline. Online features may not work.";
    assert_eq!(
        launch_note(&launch::LaunchEvent::Notice(
            wineo_core::text::Text::plain(notice.to_owned()).into()
        ))
        .as_deref(),
        Some(notice)
    );
}

#[test]
fn a_retroarch_quit_file_that_cant_be_written_reaches_the_panel_as_a_note() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let config = paths.environment_config("snes");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        "schema_version = 1\nkind = 'native'\n[emulation]\nemulator = 'retroarch'\nrom = '/roms/a.sfc'\n[targets.snes]\nexe = '/bin/sh'\n",
    )
    .unwrap();
    // A folder where the file goes can't be replaced by it.
    std::fs::create_dir_all(wineo_core::emulator::quit_file(&paths)).unwrap();
    let mut notes = Vec::new();
    launch::prepare(
        &paths,
        "snes",
        &Overrides {
            target: Some("snes".into()),
            ..Overrides::default()
        },
        &Token::new(),
        wineo_core::hooks::Output::Inherit,
        |event| notes.extend(launch_note(&event)),
    )
    .unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("Warning: Can't write RetroArch's quit file:"),
        "{notes:?}"
    );
}

#[test]
fn a_start_waits_for_the_let_go_before_it_launches() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let let_go = Arc::new(AtomicBool::new(false));
    let flag = let_go.clone();
    // An environment that doesn't exist, so the launch errors out at once
    // and nothing real starts.
    let card = crate::tests::card("qa-no-such-environment", State::Inactive, 0);
    let task = start(
        paths,
        Handoff {
            start: Start::new(&card, "none".to_owned(), false),
            confirmed: None,
        },
        Token::new(),
        Token::new(),
        async move { flag.store(true, Ordering::SeqCst) },
    );
    crate::test_tasks::each_action(task, |_| {});
    assert!(let_go.load(Ordering::SeqCst));
}

#[test]
fn launch_notes_wrap_core_warnings_in_pirate_english() {
    let warning = launch::LaunchEvent::Warning(
        wineo_core::text::Text::plain("gamemode missing".to_owned()).into(),
    );
    let (pirate, wayland) = wineo_l10n::with_language("en-x-pirate", || {
        (
            launch_note(&warning).map(|note| note.whole()),
            launch_note(&launch::LaunchEvent::NoWaylandSession).map(|note| note.whole()),
        )
    });
    assert_eq!(pirate.as_deref(), Some("Avast: gamemode missing"));
    assert_eq!(
        wayland.as_deref(),
        Some("There be no Wayland session to sail on")
    );
    assert_eq!(
        launch_note(&warning).as_deref(),
        Some("Warning: gamemode missing")
    );
}

/// The switch button's own error is told by its type: the same words on
/// another error, or any other failure, don't offer it.
#[test]
fn only_the_other_crossover_error_needs_the_switch() {
    use wineo_core::Error;
    let needs = |error: anyhow::Error| start_failed(&error, PanelError::from_error(&error));
    let words = "use the other one";
    let typed = anyhow::Error::from(Error::OtherCrossOver(wineo_core::text::Text::plain(words)));
    assert_eq!(
        needs(typed),
        (PanelError::from_error(&anyhow::anyhow!(words)), true)
    );
    let wrapped = anyhow::Error::from(Error::OtherCrossOver(wineo_core::text::Text::plain(words)))
        .context("starting");
    assert!(needs(wrapped).1);
    assert!(!needs(Error::CrossOver(wineo_core::text::Text::plain(words)).into()).1);
    assert!(!needs(Error::AlreadyRunning("game".into()).into()).1);
    assert!(!needs(anyhow::anyhow!(words)).1);
}

/// Notes are made on a worker and kept by the panel, through a language
/// switch.
#[test]
fn the_panels_notes_follow_the_language() {
    use wineo_core::text::Message as CoreMessage;
    let warning = || CoreMessage::of_error(&wineo_core::Error::ExeNotFound("game.exe".into()));
    let mut app = crate::tests::app();
    app.selected = Some("fowl".into());
    for event in [
        launch::LaunchEvent::Warning(warning()),
        launch::LaunchEvent::Notice(warning()),
        launch::LaunchEvent::NoWaylandSession,
    ] {
        let note = launch_note(&event).unwrap();
        let _ = app.update(Message::LaunchNote("fowl".into(), note));
    }
    let english = app.panel_note.as_ref().unwrap().whole();
    assert!(english.starts_with("Warning: "), "{english}");
    const CATALOG: &str = "core-error-exe-not-found = NO { $path }";
    let shown = wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
        app.panel_note.as_ref().unwrap().whole()
    });
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines.len(), 3, "{shown}");
    assert!(lines[0].contains("NO game.exe") && !lines[0].contains("Warning"));
    assert_eq!(lines[1], "NO game.exe");
    assert!(!lines[2].contains("Wayland session"), "{shown}");

    // A Steam request's answer and a stop's go to the same place.
    let _ = app.update(Message::SteamRequested("fowl".into(), Ok(warning().into())));
    let _ = app.update(Message::LaunchNote("fowl".into(), after_hook_ended_note()));
    let shown = wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
        app.panel_note.as_ref().unwrap().whole()
    });
    assert!(shown.starts_with("NO game.exe\n"), "{shown}");
    assert!(!shown.contains("already ended"), "{shown}");
}
