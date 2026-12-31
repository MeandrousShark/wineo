mod page_tests;

use super::*;
use wineo_core::components::Component;
use wineo_core::validate::{Code, Problem};
use wineo_core::winetricks::Step;

fn fixture() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = wineo_core::paths::Paths::from_lookup(move |key| {
        (key == "HOME").then(|| home.as_os_str().to_owned())
    })
    .unwrap();
    let config = paths.environment_config("game");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(config, "kind = 'native'\n").unwrap();
    let mut app = App::boot(paths).0;
    app.cards = crate::library::load_library(&app.paths).unwrap();
    app.refreshing = false;
    app.trash_refreshing = false;
    (root, app)
}

fn scope() -> Scope {
    Scope::Environment("game".into())
}

fn download() -> Fix {
    Fix::Download {
        component: Component::Dxvk,
        version: Some("missing".into()),
    }
}

fn other_fix() -> Fix {
    Fix::RemoveStateDir {
        environment: "old".into(),
    }
}

fn problem(code: Code, fix: Option<Fix>) -> Problem {
    Problem {
        environment: Some("game".into()),
        template: None,
        unowned: Vec::new(),
        stray: None,
        area: code.area(),
        level: code.level(),
        code,
        message: wineo_core::text::Text::plain("the CLI's problem message").into(),
        fix,
    }
}

fn report() -> Report {
    Report {
        problems: vec![
            problem(Code::BuildMissing, Some(download())),
            problem(Code::BuildMissing, Some(download())),
            problem(Code::StateDirStray, Some(other_fix())),
        ],
        ..Report::default()
    }
}

fn send(app: &mut App, event: Event) {
    let _ = app.update(Message::Checkup(event));
}

fn loaded(app: &mut App, report: Report) {
    let generation = app.checkups[&scope()].generation;
    send(app, Event::Checked(scope(), generation, Ok(report)));
}

fn open(app: &mut App) {
    send(app, Event::Open(scope()));
}

fn start(app: &mut App) -> u64 {
    open(app);
    loaded(app, report());
    send(app, Event::Fix(scope()));
    app.change_generation
}

fn lines(app: &App) -> Vec<(String, Option<Level>)> {
    let results = &app.checkups[&scope()];
    results.outcome.as_ref().unwrap().lines(results.fixed)
}

fn key(app: &mut App, key: Named, focused: bool, captured: bool) -> Task<Message> {
    app.update(Message::KeyWithFocus(
        Key::Named(key),
        Modifiers::empty(),
        if captured {
            iced::event::Status::Captured
        } else {
            iced::event::Status::Ignored
        },
        focused,
    ))
}

fn add_playable_environment(app: &mut App, name: &str) {
    std::fs::write(app.paths.environment_config(name), "kind = 'native'\n").unwrap();
    app.cards = crate::library::load_library(&app.paths).unwrap();
    let card = app.cards.iter_mut().find(|card| card.name == name).unwrap();
    card.targets = vec!["game".into()];
    card.default_target = Some("game".into());
}

#[test]
fn snapshot_recovery_requires_separate_confirmation_and_cannot_be_canceled() {
    let (_root, mut app) = fixture();
    open(&mut app);
    let fix = Fix::RecoverSnapshot {
        environment: "game".into(),
    };
    loaded(
        &mut app,
        Report {
            problems: vec![problem(Code::SnapshotRestoreInterrupted, Some(fix.clone()))],
            ..Report::default()
        },
    );
    assert!(app.checkups[&scope()].selected().is_empty());
    send(&mut app, Event::Fix(scope()));
    assert!(app.change.is_none());
    send(&mut app, Event::ReviewRecovery(scope(), fix));
    assert!(app.checkups[&scope()].recovery_confirm.is_some());
    assert!(app.change.is_none());
    send(&mut app, Event::ConfirmRecovery(scope()));
    assert!(
        app.checkup_change()
            .is_some_and(|change| change.noncancellable)
    );
    send(&mut app, Event::Cancel);
    assert!(!app.checkup_change().unwrap().token.is_canceled());
    assert!(!app.checkup_force_available());
}

#[test]
fn deleting_an_unreadable_trash_entry_needs_its_own_confirmation() {
    let (_root, mut app) = fixture();
    let entry = wineo_core::trash::remove(&app.paths, "game", false).unwrap();
    let file = app.paths.trash_dir().join(&entry.id).join("manifest.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replacen("version = 1", "version = 2", 1)).unwrap();
    std::fs::write(app.paths.environment_config("game"), "kind = 'native'\n").unwrap();
    open(&mut app);
    let report = checkup_work::check_report(&app.paths, &scope()).unwrap();
    let fix = Fix::DeleteTrashEntry {
        id: entry.id.clone(),
    };
    assert!(report.problems.iter().any(|p| p.fix.as_ref() == Some(&fix)));
    loaded(&mut app, report);
    assert!(app.checkups[&scope()].selected().is_empty());
    send(&mut app, Event::Fix(scope()));
    assert!(app.change.is_none());

    send(&mut app, Event::ReviewRecovery(scope(), fix.clone()));
    assert!(app.checkup_recovery_open());
    send(&mut app, Event::DismissRecovery(scope()));
    assert!(!app.checkup_recovery_open());
    assert!(file.exists());

    send(&mut app, Event::ReviewRecovery(scope(), fix.clone()));
    send(&mut app, Event::ConfirmRecovery(scope()));
    let change = app.checkup_change().unwrap();
    assert!(change.noncancellable);
    assert_eq!(change.status, "Deleting trash entry...");
    assert_eq!(change.problem_fixes, std::slice::from_ref(&fix));
    wineo_core::validate::apply_single(
        &app.paths,
        &fix,
        &Token::new(),
        wineo_core::winetricks::EnsureOutput::Stderr,
        |_| {},
        |_, _| unreachable!(),
    )
    .unwrap();
    assert!(!file.exists());
}

#[test]
fn cancellation_text_omits_zero_and_pluralizes_skipped_fixes() {
    for (skipped, expected) in [
        (0, "Canceled."),
        (1, "Canceled. 1 fix skipped."),
        (2, "Canceled. 2 fixes skipped."),
    ] {
        let outcome = Outcome {
            canceled: true,
            skipped,
            ..Outcome::default()
        };
        assert_eq!(outcome.lines(0).last().unwrap().0, expected);
    }
}

#[test]
fn results_count_problem_rows_for_shared_fixes_and_use_cli_zero_copy() {
    let (_root, mut app) = fixture();
    let generation = start(&mut app);
    send(
        &mut app,
        Event::Finished(
            generation,
            Ok(Outcome {
                applied: vec![download()],
                ..Outcome::default()
            }),
        ),
    );
    loaded(&mut app, Report::default());
    assert_eq!(lines(&app)[0].0, "Fixed 2 problems.");
    let generation = start(&mut app);
    send(
        &mut app,
        Event::Finished(
            generation,
            Ok(Outcome {
                failed: vec![(download(), wineo_core::text::Text::plain("busy").into())],
                ..Outcome::default()
            }),
        ),
    );
    loaded(&mut app, report());
    assert_eq!(lines(&app)[0].0, "Nothing was fixed.");
}

#[test]
fn menu_opens_panel_results_and_clean_check_has_one_line() {
    let (_root, mut app) = fixture();
    let _ = app.update(Message::Context("game".into()));
    open(&mut app);
    assert!(app.action_menu.is_none());
    assert_eq!(app.selected.as_deref(), Some("game"));
    assert!(app.panel_open && app.checkup_visible());
    assert!(app.checkups[&scope()].checking && app.spinning());
    loaded(&mut app, Report::default());
    assert_eq!(
        summary(app.checkups[&scope()].report.as_ref().unwrap()),
        "No problems found."
    );
    assert!(!app.checkup_can_fix(&app.checkups[&scope()]));
    assert!(!app.spinning());
}

#[test]
fn summary_uses_cli_counts_and_messages() {
    let mut report = Report::default();
    report.problems.push(problem(Code::BuildMissing, None));
    report.problems.push(problem(Code::StateDirStray, None));
    assert_eq!(summary(&report), "1 error, 1 warning");
    assert_eq!(report.problems[0].message, "the CLI's problem message");
    report.problems.pop();
    assert_eq!(summary(&report), "1 error");
    report.problems = vec![problem(Code::StateDirStray, None)];
    assert_eq!(summary(&report), "1 warning");
}

#[test]
fn shared_boxes_toggle_together_and_unchecked_fixes_are_not_applied() {
    let (_root, mut app) = fixture();
    open(&mut app);
    loaded(&mut app, report());
    let results = &app.checkups[&scope()];
    assert_eq!(results.selected(), [download(), other_fix()]);
    assert_eq!(
        results.report.as_ref().unwrap().problems[0].fix,
        results.report.as_ref().unwrap().problems[1].fix
    );
    assert_eq!(
        app.checkup_controls(&scope()),
        [
            "checkup-environment-game-fix-0",
            "checkup-environment-game-fix-1",
            "checkup-environment-game-fix-2",
            "checkup-environment-game-apply",
            "checkup-environment-game-check",
            "checkup-environment-game-back"
        ]
    );
    send(&mut app, Event::Toggle(scope(), download(), false));
    assert_eq!(app.checkups[&scope()].selected(), [other_fix()]);
    assert!(!app.checkups[&scope()].checked.contains(&download()));
    let mut applied = Vec::new();
    let outcome = checkup_work::run_fixes(
        &app.checkups[&scope()].selected(),
        &Token::new(),
        |fix, _| {
            applied.push(fix.clone());
            Ok(Vec::new())
        },
    );
    assert_eq!(applied, [other_fix()]);
    assert_eq!(outcome.applied.len(), 1);
    send(&mut app, Event::Toggle(scope(), download(), true));
    let outcome =
        checkup_work::run_fixes(&app.checkups[&scope()].selected(), &Token::new(), |_, _| {
            Ok(Vec::new())
        });
    assert_eq!(outcome.applied, [download(), other_fix()]);
    assert_eq!(outcome.lines(3)[0].0, "Fixed 3 problems.");
}

#[test]
fn failed_checks_show_error_and_check_again_recovers() {
    let (_root, mut app) = fixture();
    open(&mut app);
    let generation = app.checkups[&scope()].generation;
    send(
        &mut app,
        Event::Checked(scope(), generation, Err("storage is unavailable".into())),
    );
    assert_eq!(
        app.checkups[&scope()].error.as_deref(),
        Some("storage is unavailable")
    );
    assert!(app.checkups[&scope()].report.is_none());
    assert!(!app.checkup_can_fix(&app.checkups[&scope()]));
    send(&mut app, Event::Check(scope()));
    assert!(app.checkups[&scope()].checking);
    loaded(&mut app, Report::default());
    assert!(app.checkups[&scope()].error.is_none());
}

#[test]
fn completion_rechecks_and_reloads_both_with_persistent_partial_results() {
    let (_root, mut app) = fixture();
    let generation = start(&mut app);
    let (library, trash, check, downloads) = (
        app.library_generation,
        app.trash_generation,
        app.checkups[&scope()].generation,
        crate::downloads_page::tests::generation(&app),
    );
    let outcome = Outcome {
        applied: vec![download()],
        failed: vec![(other_fix(), wineo_core::text::Text::plain("busy").into())],
        notes: Vec::new(),
        warnings: vec![wineo_core::text::Text::plain("left something behind").into()],
        canceled: true,
        skipped: 1,
    };
    send(&mut app, Event::Finished(generation, Ok(outcome)));
    assert!(app.change.is_none());
    assert!(app.checkups[&scope()].checking);
    assert!(app.checkups[&scope()].generation > check);
    assert!(app.library_generation > library && app.trash_generation > trash);
    assert!(crate::downloads_page::tests::generation(&app) > downloads);
    loaded(&mut app, Report::default());
    let previous = lines(&app);
    assert_eq!(
        previous
            .iter()
            .map(|(line, _)| line.as_str())
            .collect::<Vec<_>>(),
        [
            "Fixed 2 problems.",
            "error: Remove old's leftover state failed: busy",
            "warning: left something behind",
            "Canceled. 1 fix skipped."
        ]
    );
    let _ = app.update(Message::Refresh);
    let _ = app.update(Message::Section(crate::sidebar::Section::Trash));
    let _ = app.update(Message::Section(crate::sidebar::Section::Library));
    assert_eq!(lines(&app), previous);
    send(&mut app, Event::Check(scope()));
    assert!(app.checkups[&scope()].checking);
    assert_eq!(lines(&app), previous);
    loaded(&mut app, Report::default());
    assert!(app.checkups[&scope()].outcome.is_none());
}

#[test]
fn unrelated_fix_does_not_reload_downloads_after_switching_pages() {
    let (_root, mut app) = fixture();
    open(&mut app);
    let fix = Fix::RemoveStatsLog {
        environment: "old".into(),
    };
    loaded(
        &mut app,
        Report {
            problems: vec![problem(Code::StatsStray, Some(fix.clone()))],
            ..Report::default()
        },
    );
    assert_eq!(
        app.checkups[&scope()].selected().as_slice(),
        std::slice::from_ref(&fix)
    );
    send(&mut app, Event::Fix(scope()));
    let _ = app.update(Message::Section(crate::sidebar::Section::Downloads));
    let generation = app.change_generation;
    let downloads = crate::downloads_page::tests::generation(&app);

    send(
        &mut app,
        Event::Finished(
            generation,
            Ok(Outcome {
                applied: vec![fix],
                ..Outcome::default()
            }),
        ),
    );

    assert_eq!(crate::downloads_page::tests::generation(&app), downloads);
}

#[test]
fn another_change_disables_fixes_but_checking_still_works() {
    let (_root, mut app) = fixture();
    app.change = Some(RunningChange::Restore {
        id: "entry".into(),
        name: "other".into(),
    });
    open(&mut app);
    assert!(app.checkups[&scope()].checking);
    loaded(&mut app, report());
    assert!(!app.checkup_can_fix(&app.checkups[&scope()]));
    assert!(
        !app.checkup_controls(&scope())
            .contains(&"checkup-environment-game-apply".into())
    );
    assert_eq!(
        app.change.as_ref().unwrap().reason(),
        "Busy: restoring other"
    );
    let generation = app.change_generation;
    send(&mut app, Event::Fix(scope()));
    assert_eq!(app.change_generation, generation);
    assert!(matches!(app.change, Some(RunningChange::Restore { .. })));
    send(&mut app, Event::Check(scope()));
    assert!(app.checkups[&scope()].checking);
}

#[test]
fn section_switch_and_panel_close_keep_the_batch_but_reopen_details() {
    let (_root, mut app) = fixture();
    let generation = start(&mut app);
    assert_eq!(app.change.as_ref().unwrap().reason(), "Busy: fixing game");
    let token = app.checkup_change().unwrap().token.clone();
    let _ = app.update(Message::Section(crate::sidebar::Section::Trash));
    let _ = app.update(Message::ClosePanel);
    assert!(!token.is_canceled());
    let _ = app.update(Message::Section(crate::sidebar::Section::Library));
    let _ = app.update(Message::Select("game".into()));
    assert!(app.panel_open && !app.checkup_visible());
    assert_eq!(app.checkup_change().unwrap().status, "Fixing...");
    let check = app.checkups[&scope()].generation;
    open(&mut app);
    assert!(app.checkup_visible() && app.checkups[&scope()].checking);
    assert!(app.checkups[&scope()].generation > check);
    assert!(!token.is_canceled());
    let _ = app.update(Message::ClosePanel);
    send(
        &mut app,
        Event::Finished(
            generation,
            Ok(Outcome {
                applied: vec![download()],
                ..Outcome::default()
            }),
        ),
    );
    loaded(&mut app, Report::default());
    let _ = app.update(Message::Section(crate::sidebar::Section::Library));
    let _ = app.update(Message::Select("game".into()));
    assert!(app.panel_open && !app.checkup_visible());
    assert_eq!(lines(&app)[0].0, "Fixed 2 problems.");
    open(&mut app);
    assert!(app.checkup_visible() && app.checkups[&scope()].checking);
    assert_eq!(lines(&app)[0].0, "Fixed 2 problems.");
    loaded(&mut app, Report::default());
    assert!(app.checkups[&scope()].outcome.is_none());
    let _ = key(&mut app, Named::Escape, false, false);
    assert!(app.panel_open && !app.checkup_visible());
}

#[test]
fn selection_changes_leave_results_for_mouse_and_keyboard() {
    for keyboard in [false, true] {
        let (_root, mut app) = fixture();
        add_playable_environment(&mut app, "other");
        open(&mut app);
        loaded(&mut app, report());
        if keyboard {
            let _ = key(&mut app, Named::ArrowRight, false, false);
        } else {
            let _ = app.update(Message::Select("other".into()));
        }
        assert_eq!(app.selected.as_deref(), Some("other"));
        assert!(!app.checkups[&scope()].showing);
        let _ = app.update(Message::Select("game".into()));
        assert!(app.panel_open && !app.checkup_visible());
        assert!(app.checkups[&scope()].report.is_some());
    }
}

#[test]
fn results_keys_respect_search_focus() {
    let (_root, mut app) = fixture();
    open(&mut app);
    loaded(&mut app, report());
    app.search_focused = false;
    assert_eq!(key(&mut app, Named::Tab, true, true).units(), 0);
    assert!(app.search_focused && app.checkup_visible());
    assert!(key(&mut app, Named::Tab, false, false).units() > 0);
    assert!(!app.search_focused && app.checkup_visible());
    let _ = key(&mut app, Named::Escape, false, false);
    assert!(app.panel_open && !app.checkup_visible());
    open(&mut app);
    // Search keeps the existing panel Escape behavior instead of results Back.
    let _ = key(&mut app, Named::Escape, true, false);
    assert!(!app.panel_open);
}

#[test]
fn unfocused_enter_does_not_play_from_results_and_log_keeps_its_behavior() {
    let (_root, mut app) = fixture();
    add_playable_environment(&mut app, "game");
    open(&mut app);
    loaded(&mut app, report());
    let _ = key(&mut app, Named::Enter, false, false);
    assert!(app.operation.is_none() && app.checkup_visible());
    app.log_view = true;
    let _ = key(&mut app, Named::Enter, false, false);
    assert!(app.operation.as_ref().is_some_and(|operation| {
        operation.name == "game" && operation.kind == crate::OperationKind::Start
    }));
}

#[test]
fn modal_guard_blocks_fix_and_check_events() {
    for removal in [false, true] {
        let (_root, mut app) = fixture();
        open(&mut app);
        loaded(&mut app, report());
        if removal {
            let _ = app.update(Message::Remove("game".into()));
            assert!(app.removal.is_some());
        } else {
            app.flow = Some(crate::flow::Page::choose(app.paths.clone()));
        }
        let generation = app.checkups[&scope()].generation;
        send(&mut app, Event::Check(scope()));
        send(&mut app, Event::Fix(scope()));
        assert_eq!(app.checkups[&scope()].generation, generation);
        assert!(!app.checkups[&scope()].checking);
        assert!(app.change.is_none());
    }
}

#[test]
fn removed_and_restored_environment_rejects_the_old_checks_reply() {
    let (_root, mut app) = fixture();
    open(&mut app);
    let old_check = app.checkups[&scope()].generation;
    let _ = app.update(Message::Remove("game".into()));
    let _ = app.update(Message::ConfirmRemove);
    let entry = wineo_core::trash::remove(&app.paths, "game", false).unwrap();
    let _ = app.update(Message::RemoveFinished(
        app.change_generation,
        Ok(entry.clone()),
    ));
    assert!(!app.checkups.contains_key(&scope()));
    let _ = app.update(Message::Undo);
    wineo_core::trash::restore(&app.paths, &entry.id).unwrap();
    let _ = app.update(Message::UndoFinished(app.change_generation, Ok(Vec::new())));
    let _ = app.update(Message::Loaded(Ok(crate::library::load_library(
        &app.paths,
    )
    .unwrap())));
    open(&mut app);
    assert!(app.checkups[&scope()].generation > old_check);
    send(&mut app, Event::Checked(scope(), old_check, Ok(report())));
    assert!(app.checkups[&scope()].checking);
    assert!(app.checkups[&scope()].report.is_none());
    loaded(&mut app, Report::default());
    assert!(!app.checkups[&scope()].checking);
    assert!(
        app.checkups[&scope()]
            .report
            .as_ref()
            .unwrap()
            .problems
            .is_empty()
    );
}

#[test]
fn play_on_another_environment_keeps_fix_status_and_log_sources_independent() {
    let (_root, mut app) = fixture();
    add_playable_environment(&mut app, "other");
    let generation = start(&mut app);
    let fix_done = Token::new();
    send(
        &mut app,
        Event::InstallStarted(generation, "game".into(), fix_done.clone()),
    );
    send(
        &mut app,
        Event::Progress(generation, "Fix installation".into()),
    );
    let _ = app.update(Message::Select("other".into()));
    let _ = app.update(Message::Play);
    let play_done = app
        .operation
        .as_ref()
        .unwrap()
        .install_done
        .clone()
        .unwrap();
    let _ = app.update(Message::InstallPhase("other".into(), true));
    let _ = app.update(Message::LaunchProgress(
        "other".into(),
        "Play installation".into(),
    ));
    assert_eq!(app.operation.as_ref().unwrap().status, "Play installation");
    assert_eq!(app.checkup_change().unwrap().status, "Fix installation");
    for (name, done) in [("game", &fix_done), ("other", &play_done)] {
        let card = app.cards.iter().find(|card| card.name == name).unwrap();
        let Some(crate::worker::LogSource::Install(source_done)) = app.log_source(card) else {
            panic!("missing {name} install log");
        };
        assert!(!source_done.is_canceled() && !done.is_canceled());
    }
    let _ = app.update(Message::OpenLog);
    assert!(app.log_view && app.log_install);
    let play_log = app.log_generation;
    let _ = app.update(Message::LogChunk(play_log, "play log\n".into()));
    send(
        &mut app,
        Event::Progress(generation, "Fix still running".into()),
    );
    assert_eq!(app.operation.as_ref().unwrap().status, "Play installation");
    assert_eq!(app.log_buffer.display(), "play log\n");
    let _ = app.update(Message::Select("game".into()));
    assert!(!app.log_view && app.log_generation > play_log);
    let _ = app.update(Message::OpenLog);
    assert!(app.log_view && app.log_install);
    let fix_log = app.log_generation;
    let _ = app.update(Message::LogChunk(play_log, "stale play log\n".into()));
    assert!(app.log_buffer.display().is_empty());
    let _ = app.update(Message::LogChunk(fix_log, "fix log\n".into()));
    assert_eq!(app.log_buffer.display(), "fix log\n");
    send(&mut app, Event::InstallEnded(generation));
    assert!(fix_done.is_canceled() && !play_done.is_canceled());
    let game = app.cards.iter().find(|card| card.name == "game").unwrap();
    assert!(app.log_source(game).is_none());
    let other = app.cards.iter().find(|card| card.name == "other").unwrap();
    assert!(matches!(
        app.log_source(other),
        Some(crate::worker::LogSource::Install(_))
    ));
    let _ = app.update(Message::Select("other".into()));
    let _ = app.update(Message::OpenLog);
    assert!(app.log_view && app.log_install);
    let _ = app.update(Message::LogChunk(fix_log, "stale fix log\n".into()));
    assert!(app.log_buffer.display().is_empty());
    assert_eq!(app.checkup_change().unwrap().status, "Fix still running");
    let _ = app.update(Message::LaunchProgress(
        "other".into(),
        "Play starting".into(),
    ));
    assert_eq!(app.checkup_change().unwrap().status, "Fix still running");
    assert_eq!(app.operation.as_ref().unwrap().status, "Play starting");
}

#[test]
fn winetricks_progress_and_log_started_use_existing_live_log_source() {
    let (_root, mut app) = fixture();
    let generation = start(&mut app);
    assert!(app.checkup_log_source("game").is_none());
    send(
        &mut app,
        Event::Winetricks(
            generation,
            Arc::new(WinetricksEvent::Progress(Step {
                verb: "gdiplus".into(),
                position: 2,
                total: 3,
            })),
        ),
    );
    assert_eq!(
        app.checkup_change().unwrap().status,
        "Installing gdiplus (2 of 3)..."
    );
    let done = Token::new();
    send(
        &mut app,
        Event::InstallStarted(generation, "game".into(), done.clone()),
    );
    assert!(matches!(
        app.log_source(&app.cards[0]),
        Some(crate::worker::LogSource::Install(_))
    ));
    assert!(
        app.checkup_controls(&scope())
            .contains(&"checkup-environment-game-log".into())
    );
    let _ = app.update(Message::OpenLog);
    assert!(app.log_view && app.log_install);
    let _ = app.update(Message::CloseLog);
    assert!(app.checkup_visible());
    send(&mut app, Event::InstallEnded(generation));
    assert!(done.is_canceled());
    assert!(app.checkup_log_source("game").is_none());
    assert!(
        !app.checkup_controls(&scope())
            .contains(&"checkup-environment-game-log".into())
    );
}

#[test]
fn cancel_and_close_cancels_and_waits_with_force_stop_for_winetricks() {
    let (_root, mut app) = fixture();
    let generation = start(&mut app);
    let token = app.checkup_change().unwrap().token.clone();
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt && !token.is_canceled());
    let _ = app.update(Message::KeepWorking);
    assert!(!app.close_prompt);
    send(
        &mut app,
        Event::InstallStarted(generation, "game".into(), Token::new()),
    );
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    let _ = app.update(Message::CancelAndClose);
    assert!(app.closing && app.foreground_busy() && token.is_canceled());
    assert!(app.checkup_force_available());
    let _ = app.update(Message::ForceCloseWork);
    assert!(token.is_forced());
    assert!(app.change.is_some());
    send(
        &mut app,
        Event::Finished(
            generation,
            Ok(Outcome {
                canceled: true,
                skipped: 1,
                ..Outcome::default()
            }),
        ),
    );
    assert!(!app.foreground_busy());
    assert!(app.checkups[&scope()].checking);
}

#[test]
fn cancel_then_force_stop_use_one_batch_token() {
    let (_root, mut app) = fixture();
    start(&mut app);
    let token = app.checkup_change().unwrap().token.clone();
    send(&mut app, Event::Cancel);
    assert!(token.is_canceled() && !token.is_forced());
    send(&mut app, Event::Cancel);
    assert!(token.is_forced());
}

#[test]
fn stale_check_and_fix_results_never_win() {
    let (_root, mut app) = fixture();
    open(&mut app);
    let old_check = app.checkups[&scope()].generation;
    send(&mut app, Event::Check(scope()));
    send(&mut app, Event::Checked(scope(), old_check, Ok(report())));
    assert!(app.checkups[&scope()].checking && app.checkups[&scope()].report.is_none());
    loaded(&mut app, report());
    send(&mut app, Event::Fix(scope()));
    let generation = app.change_generation;
    send(
        &mut app,
        Event::Progress(generation.wrapping_sub(1), "stale".into()),
    );
    send(
        &mut app,
        Event::Finished(generation.wrapping_sub(1), Ok(Outcome::default())),
    );
    assert!(app.change.is_some());
    assert_ne!(app.checkup_change().unwrap().status, "stale");
    send(&mut app, Event::Check(scope()));
    let concurrent_check = app.checkups[&scope()].generation;
    send(
        &mut app,
        Event::Finished(
            generation,
            Ok(Outcome {
                applied: vec![download()],
                ..Outcome::default()
            }),
        ),
    );
    send(
        &mut app,
        Event::Checked(scope(), concurrent_check, Ok(report())),
    );
    assert!(app.checkups[&scope()].checking);
    loaded(&mut app, Report::default());
    send(
        &mut app,
        Event::Finished(generation, Ok(Outcome::default())),
    );
    send(
        &mut app,
        Event::InstallStarted(generation, "game".into(), Token::new()),
    );
    assert!(app.checkup_change().is_none());
    assert_eq!(
        app.checkups[&scope()].outcome.as_ref().unwrap().applied,
        [download()]
    );
    assert!(
        app.checkups[&scope()]
            .report
            .as_ref()
            .unwrap()
            .problems
            .is_empty()
    );
}

#[test]
fn a_library_repair_shows_its_report_under_the_fixed_line() {
    let (_root, mut app) = fixture();
    let broken = "[environments.game]\nfavorite = true\n[environments.game]\n";
    std::fs::write(app.paths.library_file(), broken).unwrap();
    open(&mut app);
    let report = crate::checkup_work::check_report(&app.paths, &scope()).unwrap();
    let fixes = report.fixes();
    assert_eq!(fixes, [Fix::RepairLibrary]);
    loaded(&mut app, report);
    send(&mut app, Event::Fix(scope()));
    let generation = app.change_generation;

    let paths = app.paths.clone();
    let outcome = crate::checkup_work::run_fixes(&fixes, &Token::new(), |fix, token| {
        wineo_core::validate::apply(
            &paths,
            fix,
            token,
            wineo_core::winetricks::EnsureOutput::Stderr,
            |_| {},
            |_, _| unreachable!("a repair downloads nothing"),
        )
    });
    send(&mut app, Event::Finished(generation, Ok(outcome)));
    let after = crate::checkup_work::check_report(&app.paths, &scope()).unwrap();
    loaded(&mut app, after);

    let lines = lines(&app);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], ("Fixed 1 problem.".to_owned(), None));
    assert_eq!(
        lines[1],
        ("Recovered the one recognized entry.".to_owned(), None)
    );
    assert!(
        lines[2]
            .0
            .starts_with("Original saved as library.toml.broken-"),
        "{lines:?}"
    );
    assert_eq!(lines[2].1, None);
    let backup = lines[2]
        .0
        .strip_prefix("Original saved as ")
        .and_then(|name| name.strip_suffix('.'))
        .unwrap();
    let backup = app.paths.library_file().with_file_name(backup);
    assert_eq!(std::fs::read_to_string(backup).unwrap(), broken);
}

#[test]
fn a_library_repairs_report_follows_the_language() {
    const OWN: &str = r#"
core-library-repair = { $sentences }|{ $backup }
core-library-repair-one = ONE
core-library-repair-incomplete = NOT ALL
core-list-sentences = { "/" }
"#;
    let (_root, app) = fixture();
    std::fs::write(
        app.paths.library_file(),
        "[environments.game]\nfavorite = true\nfavorite true\n",
    )
    .unwrap();
    let outcome =
        crate::checkup_work::run_fixes(&[Fix::RepairLibrary], &Token::new(), |fix, token| {
            wineo_core::validate::apply(
                &app.paths,
                fix,
                token,
                wineo_core::winetricks::EnsureOutput::Stderr,
                |_| {},
                |_, _| unreachable!("a repair downloads nothing"),
            )
        });
    let [note] = outcome.notes.as_slice() else {
        panic!("{:?}", outcome.notes);
    };
    let said = wineo_l10n::with_catalog("en-x-pseudo", OWN, || note.whole());
    assert!(
        said.starts_with("ONE/NOT ALL|library.toml.broken-"),
        "{said}"
    );
}

fn grouped(app: &App) -> Vec<(String, Vec<Code>)> {
    let report = crate::checkup_work::check_report(&app.paths, &Scope::Global).unwrap();
    groups(&report, &Scope::Global)
        .into_iter()
        .map(|(group, problems)| {
            (
                group.heading(&app.paths),
                problems.iter().map(|(_, problem)| problem.code).collect(),
            )
        })
        .collect()
}

#[test]
fn library_wide_problems_get_a_library_toml_heading_after_the_global_config() {
    let (_root, app) = fixture();
    std::fs::write(app.paths.global_config(), "bogus_key = 1\n").unwrap();
    std::fs::write(
        app.paths.library_file(),
        "[environments.game]\nfavorite true\n",
    )
    .unwrap();
    let shown = |path: std::path::PathBuf| app.paths.contract(&path).unwrap();

    let groups = grouped(&app);

    assert_eq!(
        groups[..2],
        [
            (
                shown(app.paths.global_config()),
                vec![Code::GlobalConfigInvalid]
            ),
            (shown(app.paths.library_file()), vec![Code::LibraryInvalid]),
        ],
        "{groups:#?}"
    );
    assert!(shown(app.paths.library_file()).starts_with("~/"));
}

#[test]
fn prefixes_nothing_uses_are_under_the_prefix_folder_with_nothing_to_pick() {
    let (_root, app) = fixture();
    let root = app.paths.default_prefix_root();
    let prefix = root.join("old-game");
    std::fs::create_dir_all(prefix.join("drive_c")).unwrap();
    std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let heading = app.paths.contract(&root).unwrap();
    let under = |app: &App| {
        grouped(app)
            .into_iter()
            .find(|(found, _)| *found == heading)
            .map(|(_, codes)| codes)
    };
    assert_eq!(under(&app), Some(vec![Code::PrefixUnowned]));
    let report = crate::checkup_work::check_report(&app.paths, &Scope::Global).unwrap();
    let problem = report
        .problems
        .iter()
        .find(|problem| problem.code == Code::PrefixUnowned)
        .unwrap();
    assert_eq!(problem.fix, None);

    std::fs::write(app.paths.environments_dir().join("bad.toml"), "[").unwrap();
    assert_eq!(under(&app), Some(vec![Code::PrefixScanSkipped]));
}

#[test]
fn a_view_warning_is_under_library_toml_and_an_entry_warning_under_its_environment() {
    let (_root, app) = fixture();
    std::fs::write(
        app.paths.library_file(),
        "schema_version = 1\n[view]\nfuture_view = \"grid\"\n[environments.game]\nfavorite = \"yes\"\n",
    )
    .unwrap();

    let groups = grouped(&app);

    let library = app.paths.contract(&app.paths.library_file()).unwrap();
    assert_eq!(
        groups[0],
        (library, vec![Code::LibraryKeyUnknown]),
        "{groups:#?}"
    );
    let game = groups
        .iter()
        .find(|(heading, _)| heading == "game")
        .unwrap_or_else(|| panic!("{groups:#?}"));
    assert!(game.1.contains(&Code::LibraryFieldInvalid), "{groups:#?}");
    assert!(
        groups
            .iter()
            .filter(|(heading, _)| heading != "game")
            .all(|(_, codes)| !codes.contains(&Code::LibraryFieldInvalid))
    );
}

#[test]
fn every_fix_reads_as_core_says_it_in_english_and_follows_the_language() {
    use wineo_core::art::Kind as ArtKind;
    use wineo_core::deprecated::Config;
    let entry = |target: &str| wineo_core::desktop::Entry {
        environment: "game".into(),
        target: target.into(),
        name: "Game".into(),
        path: "/tmp/game.desktop".into(),
    };
    let environment = || "game".to_owned();
    let fixes = [
        Fix::Download {
            component: Component::Dxvk,
            version: Some("2.5".into()),
        },
        Fix::Download {
            component: Component::Vkd3d,
            version: None,
        },
        Fix::InstallWinetricks {
            environment: environment(),
        },
        Fix::CleanUpLostRun {
            environment: environment(),
        },
        Fix::CleanUpInstaller {
            environment: environment(),
        },
        Fix::RemoveStateDir {
            environment: environment(),
        },
        Fix::RemoveDesktopEntry(entry("game")),
        Fix::RemoveDesktopEntry(entry("tool")),
        Fix::RewriteDesktop {
            environment: environment(),
        },
        Fix::DropArtRecord {
            environment: environment(),
            target: Some("tool".into()),
            kind: ArtKind::Hero,
        },
        Fix::DropArtRecord {
            environment: environment(),
            target: None,
            kind: ArtKind::Logo,
        },
        Fix::DropArtTarget {
            environment: environment(),
            target: "tool".into(),
        },
        Fix::RemoveStatsLog {
            environment: environment(),
        },
        Fix::RecoverTrash { id: "id".into() },
        Fix::DeleteTrashEntry { id: "id".into() },
        Fix::RecoverSnapshot {
            environment: environment(),
        },
        Fix::ForgetGogFolder {
            folder: "/tmp/gog".into(),
        },
        Fix::ReleaseGogFolder {
            folder: "/tmp/gog".into(),
            owner: "game".into(),
        },
        Fix::RemoveGogFiles {
            key: "key".into(),
            path: "/tmp/gog.json".into(),
        },
        Fix::RenameDeprecatedKeys(Config::Global),
        Fix::RenameDeprecatedKeys(Config::Environment("game".into())),
        Fix::RenameDeprecatedKeys(Config::Template("base".into())),
        Fix::RenameDeprecatedKeys(Config::Art("game".into())),
        Fix::RepairLibrary,
        Fix::RemoveStrayLibraryEntries,
    ];
    for fix in &fixes {
        assert_eq!(fix_label(fix), fix.label().to_string());
    }
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(
            fix_label(&Fix::RemoveDesktopEntry(entry("tool"))),
            "Cast off game's desktop entry fer tool"
        );
        assert_eq!(
            fix_label(&Fix::DeleteTrashEntry { id: "id".into() }),
            "Scuttle unreadable trash entry id"
        );
        // The core label the JSON carries doesn't change with the language.
        assert_eq!(
            Fix::DeleteTrashEntry { id: "id".into() }
                .label()
                .to_string(),
            "Delete unreadable trash entry id"
        );
    });
}

#[test]
fn counts_take_their_singular_and_the_pirate_forms() {
    let outcome = |skipped| Outcome {
        canceled: true,
        skipped,
        ..Outcome::default()
    };
    assert_eq!(outcome(1).lines(1)[0].0, "Fixed 1 problem.");
    assert_eq!(outcome(1).lines(2)[0].0, "Fixed 2 problems.");
    assert_eq!(outcome(1).lines(0)[0].0, "Nothing was fixed.");
    assert_eq!(
        outcome(1).lines(0).last().unwrap().0,
        "Canceled. 1 fix skipped."
    );
    assert_eq!(
        outcome(2).lines(0).last().unwrap().0,
        "Canceled. 2 fixes skipped."
    );
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(outcome(0).lines(0)[0].0, "Nothin' got mended.");
        assert_eq!(outcome(0).lines(0).last().unwrap().0, "Belayed.");
        assert_eq!(
            outcome(2).lines(0).last().unwrap().0,
            "Belayed. 2 fixes skipped."
        );
    });
}

/// Under the pseudo-locale Checkup shows only catalog text, besides names,
/// paths, and outside text, on the page and in the panel: checking,
/// problems with their fixes, a fix running and done, a recovery to
/// confirm, a failed check, and nothing wrong.
#[test]
fn checkup_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    use std::time::{Duration, Instant};
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let look = |sweep: &mut Sweep, place: &str, app: &mut App, data: &[&str]| {
            let generation = app.panel_motion.generation();
            let _ = app.update(Message::PanelTick(
                generation,
                Instant::now() + Duration::from_secs(1),
            ));
            sweep.look(place, app.view(), app.window_size, data);
        };
        // The environment keeps the fixture's name; the rest are words no
        // catalog holds.
        let stray_fix = Fix::RemoveStateDir {
            environment: "ostrel".into(),
        };
        let fetch = Fix::Download {
            component: Component::Dxvk,
            version: Some("v9.9".into()),
        };
        let config = crate::wineo_dirs::home_config_dir(std::path::Path::new("~"));
        let global_file = config.join("config.toml").display().to_string();
        let template_file = config.join("templates/minnar.toml").display().to_string();
        let data = [
            "game",
            "ostrel",
            "minnar",
            "v9.9",
            "the CLI's problem message",
            "travar",
            "left something behind",
            "ystrad",
            global_file.as_str(),
            template_file.as_str(),
        ];
        let (_root, mut app) = fixture();
        let _ = app.update(Message::Section(crate::sidebar::Section::Checkup));
        look(&mut sweep, "the page, checking", &mut app, &data);
        let mut global = problem(Code::GlobalConfigInvalid, None);
        global.environment = None;
        let mut template = problem(Code::TemplateInvalid, None);
        template.environment = None;
        template.template = Some("minnar".into());
        let mut leftover = problem(Code::StateDirStray, Some(stray_fix.clone()));
        leftover.environment = None;
        leftover.stray = Some("ostrel".into());
        let report = Report {
            environments: vec!["game".into()],
            templates: vec!["minnar".into()],
            problems: vec![
                global,
                template,
                problem(Code::BuildMissing, Some(fetch.clone())),
                leftover,
            ],
        };
        let generation = app.checkups[&Scope::Global].generation;
        send(
            &mut app,
            Event::Checked(Scope::Global, generation, Ok(report)),
        );
        look(&mut sweep, "the page with problems", &mut app, &data);
        send(&mut app, Event::Fix(Scope::Global));
        look(&mut sweep, "the page fixing", &mut app, &data);
        let generation = app.change_generation;
        let outcome = Outcome {
            applied: vec![fetch.clone()],
            failed: vec![(
                stray_fix.clone(),
                wineo_core::text::Text::plain("travar").into(),
            )],
            notes: Vec::new(),
            warnings: vec![wineo_core::text::Text::plain("left something behind").into()],
            canceled: true,
            skipped: 1,
        };
        send(&mut app, Event::Finished(generation, Ok(outcome)));
        look(
            &mut sweep,
            "the page rechecking after fixes",
            &mut app,
            &data,
        );
        let generation = app.checkups[&Scope::Global].generation;
        send(
            &mut app,
            Event::Checked(Scope::Global, generation, Ok(Report::default())),
        );
        look(&mut sweep, "the page with nothing wrong", &mut app, &data);
        let generation = app.checkups[&Scope::Global].generation;
        send(&mut app, Event::Check(Scope::Global));
        let generation = generation.max(app.checkups[&Scope::Global].generation);
        send(
            &mut app,
            Event::Checked(
                Scope::Global,
                generation,
                Err(crate::language::sweep::core_failure().into()),
            ),
        );
        look(&mut sweep, "the page after a failed check", &mut app, &data);

        let (_root, mut app) = fixture();
        let _ = app.update(Message::OpenCard("game".into()));
        open(&mut app);
        look(&mut sweep, "the panel, checking", &mut app, &data);
        let fix = Fix::RecoverSnapshot {
            environment: "game".into(),
        };
        loaded(
            &mut app,
            Report {
                problems: vec![
                    problem(Code::SnapshotRestoreInterrupted, Some(fix.clone())),
                    problem(Code::BuildMissing, Some(fetch.clone())),
                ],
                ..Report::default()
            },
        );
        look(&mut sweep, "the panel with problems", &mut app, &data);
        send(&mut app, Event::ReviewRecovery(scope(), fix));
        look(
            &mut sweep,
            "the panel confirming a recovery",
            &mut app,
            &data,
        );
        send(&mut app, Event::ConfirmRecovery(scope()));
        look(&mut sweep, "the panel recovering", &mut app, &data);
        sweep.done();
    });
}

/// A fix's status comes from its worker as a sentence, and stays one through
/// the page's own events, so the page and the panel draw it in the language
/// showing.
#[test]
fn a_fixs_progress_follows_the_language_through_its_events() {
    use crate::language::redraw_tests::redrawn;
    use crate::language::{Saying, tr};
    let (_root, mut app) = fixture();
    let generation = start(&mut app);
    let status = |app: &App| app.checkup_change().unwrap().status.clone();
    send(
        &mut app,
        Event::Progress(
            generation,
            Saying::said(|| tr!("flows-copied", count = 250_u64)),
        ),
    );
    let sent = status(&app);
    assert_ne!(
        wineo_l10n::with_language("en-x-pirate", || sent.whole()),
        sent.whole()
    );
    for (event, english) in [
        (
            WinetricksEvent::Installing(vec!["corefonts".into()]),
            "Installing corefonts...",
        ),
        (WinetricksEvent::Stopping, "Canceling..."),
        (WinetricksEvent::Killing, "Force stopping..."),
    ] {
        send(&mut app, Event::Winetricks(generation, Arc::new(event)));
        redrawn(&status(&app), english, &["corefonts"]);
    }
}
