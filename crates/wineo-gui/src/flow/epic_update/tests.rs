use std::fs;

use wineo_core::epic::install;

use super::*;
use crate::epic_fake::Epic;
use crate::epic_legendary::Event as OfferEvent;
use crate::flow::epic_install::tests::{install_review, offline, world};

/// A logged-in host with the offline game installed at 1.0, while Epic
/// lists 0.24, so an update waits.
pub(crate) fn installed() -> Epic {
    let epic = world();
    let plan = install_review(&epic, &offline());
    crate::flow::epic_install::install_with(
        &epic.paths,
        &plan,
        install::STALL,
        &Token::new(),
        |_| {},
        |_, _, _, _| (Vec::new(), Vec::new()),
    )
    .unwrap();
    // The next run of the fake records the listed version.
    fs::write(epic.file("version-AppOffline"), "0.24").unwrap();
    // So waiting for the next run to start waits for that run.
    fs::remove_file(epic.file("installing-AppOffline")).unwrap();
    epic
}

fn ready(epic: &Epic) -> Plan {
    match plan_with(&epic.paths, "offline-game", &Token::new()).unwrap() {
        Planning::Ready(plan) => *plan,
        other => panic!("{other:?}"),
    }
}

fn texts(page: &Page) -> Vec<String> {
    crate::layout_probe::texts(page.view(Palette::DARK), iced::Size::new(800.0, 1000.0))
}

fn page_with(epic: &Epic, planning: Planning) -> Page {
    let (mut page, _) = Page::new(epic.paths.clone(), "offline-game".to_owned());
    let generation = page.generation;
    let _ = page.update(Event::Planned(generation, Ok(planning)));
    page
}

#[test]
fn an_update_reads_in_pirate_english() {
    let epic = installed();
    let plan = ready(&epic);
    let page = page_with(&epic, Planning::Ready(Box::new(plan.clone())));
    wineo_l10n::with_language("en-x-pirate", || {
        let shown = texts(&page);
        for line in ["Look over the Epic update", "Offline Game", "Refit"] {
            assert!(shown.contains(&line.to_owned()), "{line}: {shown:?}");
        }
        assert_eq!(working(&plan), "Refittin' offline-game...");
        assert_eq!(
            interrupted("offline-game", Work::Update),
            "The update were interrupted. Use Finish refittin' on offline-game to finish the job."
        );
    });
}

#[test]
fn an_update_is_reviewed_applied_and_reported_like_the_terminal() {
    let epic = installed();
    let plan = ready(&epic);
    assert_eq!(button_label(&plan), "Update");
    let rows = review_rows(&epic.paths, &plan);
    assert_eq!(
        rows[1],
        ("Offline Game".to_owned(), "1.0 -> 0.24".to_owned())
    );
    let page = page_with(&epic, Planning::Ready(Box::new(plan.clone())));
    let shown = texts(&page);
    for line in [
        "Review Epic update",
        "Offline Game",
        "1.0 -> 0.24",
        "Update",
        "Back",
    ] {
        assert!(shown.contains(&line.to_owned()), "{line}: {shown:?}");
    }
    let mut said = Vec::new();
    let done = update_with(&epic.paths, &plan, install::STALL, &Token::new(), |line| {
        said.push(format!("{line:?}"))
    })
    .unwrap();
    assert_eq!(done.lines[0], "Updated offline-game.");
    assert!(
        done.lines.contains(&"Offline Game: 1.0 -> 0.24".into()),
        "{done:?}"
    );
    assert!(
        said.iter()
            .any(|line| line.contains("Downloading: Offline Game")),
        "{said:?}"
    );
    assert!(matches!(
        plan_with(&epic.paths, "offline-game", &Token::new()).unwrap(),
        Planning::UpToDate
    ));
    assert!(epic.sweep().is_empty());
}

#[test]
fn an_interrupted_update_says_which_button_finishes_it_and_finish_does() {
    let epic = installed();
    let plan = ready(&epic);
    epic.set_mode("AppOffline", "hang");
    let token = Token::new();
    let (paths, worker_token, worker_plan) = (epic.paths.clone(), token.clone(), plan.clone());
    let worker = std::thread::spawn(move || {
        update_with(&paths, &worker_plan, install::STALL, &worker_token, |_| {})
    });
    epic.wait_started("AppOffline");
    token.cancel();
    assert_eq!(
        worker.join().unwrap().unwrap_err(),
        "Update interrupted. Use Finish update on offline-game to finish it."
    );
    let canceled = Token::new();
    canceled.cancel();
    assert_eq!(
        update_with(&epic.paths, &plan, install::STALL, &canceled, |_| {}).unwrap_err(),
        "Update canceled."
    );
    fs::remove_file(epic.file("mode-AppOffline")).unwrap();
    let plan = ready(&epic);
    assert!(plan.resumes());
    assert_eq!(button_label(&plan), "Finish");
    let done = update_with(&epic.paths, &plan, install::STALL, &Token::new(), |_| {}).unwrap();
    assert_eq!(
        done.lines[0],
        "Finished the interrupted update of offline-game."
    );
    assert!(epic.sweep().is_empty());
}

#[test]
fn an_update_during_another_only_says_its_in_use() {
    let epic = installed();
    let plan = ready(&epic);
    epic.set_mode("AppOffline", "hang");
    let token = Token::new();
    let (paths, worker_token) = (epic.paths.clone(), token.clone());
    let worker = std::thread::spawn(move || {
        update_with(&paths, &plan, install::STALL, &worker_token, |_| {})
    });
    epic.wait_started("AppOffline");
    let second = ready(&epic);
    let error = update_with(&epic.paths, &second, install::STALL, &Token::new(), |_| {});
    token.cancel();
    worker.join().unwrap().unwrap_err();
    assert_eq!(
        error.unwrap_err(),
        "Something else is using offline-game's game folder. Try again once it's done."
    );
    assert!(epic.sweep().is_empty());
}

#[test]
fn the_page_works_cancels_and_tells_the_library_to_check_again() {
    let epic = installed();
    let mut page = page_with(&epic, Planning::Ready(Box::new(ready(&epic))));
    let _ = page.update(Event::Update);
    assert_eq!(page.stage, Stage::Working);
    assert!(page.busy());
    let generation = page.generation;
    let _ = page.update(Event::Progress(generation, "Downloading: 37%".into()));
    let _ = page.update(Event::Stalled(generation, 5));
    let shown = texts(&page);
    assert!(shown.contains(&"Downloading: 37%".to_owned()), "{shown:?}");
    assert!(shown.contains(&crate::flow::epic_install::stalled_line(5)));
    // Progress clears the stall.
    let _ = page.update(Event::Progress(generation, "Downloading: 38%".into()));
    assert!(!texts(&page).contains(&crate::flow::epic_install::stalled_line(5)));
    // Back waits while it works.
    let _ = page.back();
    assert!(page.take_action().is_none());
    let _ = page.update(Event::Cancel);
    assert!(texts(&page).contains(&"Force stop".to_owned()));
    let _ = page.update(Event::Finished(
        generation,
        Err(
            "Update interrupted. Use Finish update on offline-game to finish it."
                .to_owned()
                .into(),
        ),
    ));
    assert_eq!(page.take_updated().as_deref(), Some("offline-game"));
    assert_eq!(page.take_updated(), None, "once");
    let shown = texts(&page);
    assert!(shown.contains(&"Epic update finished".to_owned()));
    assert!(shown.contains(&"Back to library".to_owned()));
    let _ = page.update(Event::BackToLibrary);
    assert!(matches!(
        page.take_action(),
        Some(Action::Library { name: Some(name), launch: false }) if name == "offline-game"
    ));
    assert!(epic.sweep().is_empty());
}

#[test]
fn up_to_date_says_so_and_no_legendary_asks_first() {
    let epic = world();
    let page = page_with(&epic, Planning::UpToDate);
    assert!(texts(&page).contains(&"Up to date.".to_owned()));
    let missing = Missing {
        older_on_path: None,
    };
    let mut page = page_with(&epic, Planning::Offer(missing));
    assert!(texts(&page).contains(
        &"Epic needs Legendary 0.21.1 (3 MB, from its GitHub releases). Download it?".to_owned()
    ));
    let _ = page.update(Event::Offer(OfferEvent::Decline));
    assert!(texts(&page).contains(&"Update canceled.".to_owned()));
}

#[test]
fn planning_is_work_back_waits_cancel_stops_it_and_closing_asks() {
    let epic = installed();
    // With no saved list, planning asks Legendary for it.
    fs::remove_file(epic.paths.epic_owned_cache()).unwrap();
    let hanging = epic.hang("list");
    let (mut page, task) = Page::new(epic.paths.clone(), "offline-game".to_owned());
    assert!(page.busy());
    let _ = page.back();
    assert!(page.take_action().is_none(), "Back waits for planning");
    assert!(texts(&page).contains(&"Cancel".to_owned()));
    let worker = crate::flow::epic_install::tests::run_in_background(task);
    epic.wait_for(&hanging);
    let canceled = std::time::Instant::now();
    let _ = page.update(Event::Cancel);
    let sent = worker.join().unwrap();
    assert!(
        canceled.elapsed() < std::time::Duration::from_secs(10),
        "Cancel stopped Legendary: {:?}",
        canceled.elapsed()
    );
    for event in sent {
        let _ = page.update(event);
    }
    assert!(!page.busy());
    assert_eq!(page.stage, Stage::Finished);
    assert!(texts(&page).contains(&"Update canceled.".to_owned()));
    assert!(epic.sweep().is_empty());

    // Closing the window while it plans asks first, then cancels.
    let (page, _) = Page::new(epic.paths.clone(), "offline-game".to_owned());
    let mut app = crate::App::boot(epic.paths.clone()).0;
    app.flow = Some(super::super::Page::EpicUpdate(Box::new(page)));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt);
    let _ = app.update(crate::Message::CancelAndClose);
    assert!(app.closing);
    let Some(super::super::Page::EpicUpdate(page)) = &app.flow else {
        panic!("the page stays until its work ends");
    };
    assert!(page.token.as_ref().unwrap().is_canceled());
}

#[test]
fn closing_the_window_during_an_update_asks_then_cancels() {
    let epic = installed();
    let mut page = page_with(&epic, Planning::Ready(Box::new(ready(&epic))));
    let _ = page.update(Event::Update);
    let mut app = crate::App::boot(epic.paths.clone()).0;
    app.flow = Some(super::super::Page::EpicUpdate(Box::new(page)));
    let _ = app.update(app.window_event(iced::window::Event::CloseRequested));
    assert!(app.close_prompt);
    let _ = app.update(crate::Message::CancelAndClose);
    let Some(super::super::Page::EpicUpdate(page)) = &app.flow else {
        panic!("the page stays until its work ends");
    };
    assert!(page.token.as_ref().unwrap().is_canceled());
    assert!(epic.sweep().is_empty());
}

#[test]
fn up_to_date_tells_the_library_to_check_the_card_again() {
    let epic = world();
    let mut page = page_with(&epic, Planning::UpToDate);
    assert_eq!(page.take_updated().as_deref(), Some("offline-game"));
}

/// Under the pseudo-locale every stage of an Epic update shows only
/// catalog text, besides titles, names, paths, and versions.
#[test]
fn every_stage_of_an_epic_update_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let epic = installed();
        let plan = ready(&epic);
        let data = [
            "Offline Game",
            "offline-game",
            "~/Games/Offline Game",
            "1.0",
            "0.24",
            "0.21.1",
        ];
        let mut sweep = Sweep::default();
        let look = |sweep: &mut Sweep, place: &str, page: &Page| {
            sweep.look(
                place,
                page.view(Palette::DARK),
                iced::Size::new(900.0, 2000.0),
                &data,
            );
        };
        let (planning, _) = Page::new(epic.paths.clone(), "offline-game".to_owned());
        look(&mut sweep, "planning", &planning);
        look(
            &mut sweep,
            "up to date",
            &page_with(&epic, Planning::UpToDate),
        );
        let mut asking = page_with(
            &epic,
            Planning::Offer(Missing {
                older_on_path: None,
            }),
        );
        look(&mut sweep, "the Legendary offer", &asking);
        let _ = asking.update(Event::Offer(OfferEvent::Decline));
        look(&mut sweep, "declining Legendary", &asking);
        let mut page = page_with(&epic, Planning::Ready(Box::new(plan.clone())));
        look(&mut sweep, "the review", &page);
        let _ = page.update(Event::Update);
        look(&mut sweep, "updating", &page);
        let generation = page.generation;
        let _ = page.update(Event::Stalled(generation, 5));
        look(&mut sweep, "stalled", &page);
        let _ = page.update(Event::Cancel);
        look(&mut sweep, "canceling", &page);
        let _ = page.update(Event::Finished(
            generation,
            Err(interrupted("offline-game", Work::Update)),
        ));
        look(&mut sweep, "interrupted", &page);
        let done = update_with(&epic.paths, &plan, install::STALL, &Token::new(), |_| {}).unwrap();
        let mut finished = page_with(&epic, Planning::Ready(Box::new(plan)));
        let _ = finished.update(Event::Update);
        let generation = finished.generation;
        let _ = finished.update(Event::Finished(generation, Ok(done)));
        look(&mut sweep, "updated", &finished);
        sweep.done();
        assert!(epic.sweep().is_empty());
    });
}

/// How to finish an update is worded when it's drawn, and so is what's
/// around it.
#[test]
fn a_stopped_updates_hint_follows_a_change_of_language() {
    const PSEUDO: &str = "en-x-pseudo";
    let hint = || tr!("store-finish-update-hint", name = "game");
    let english = hint();
    let failed = Saying::from(wineo_core::text::Text::plain("It stopped"));
    for saying in [
        interrupted("game", Work::Repair),
        interrupted("game", Work::Update),
        failed.with_hint(finish_hint("game")),
    ] {
        assert!(saying.contains(&english), "{saying}");
        wineo_l10n::with_language(PSEUDO, || {
            let text = saying.whole();
            assert!(text.contains(&hint()), "{text}");
            assert!(!text.contains(&english), "{text}");
        });
    }
}
