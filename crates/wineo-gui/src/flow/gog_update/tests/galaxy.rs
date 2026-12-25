//! The update page on the Galaxy track, against a fake GOG with a content
//! system.

use std::fs;

use wineo_core::gog::account::Session;
use wineo_core::gog::update::galaxy::{self as core_galaxy, update as galaxy_update};

use super::super::*;
use crate::galaxy_fake::{Galaxy, NAME};

fn plan(world: &Galaxy, options: Options) -> Result<Planned, Saying> {
    plan_with_options(
        &world.paths,
        &world.keyring,
        world.server.client(),
        NAME,
        Options {
            refresh: true,
            ..options
        },
        &Token::new(),
    )
}

/// The game installed at 1.2.76 with 1.4.11 listed ahead of it, which
/// brings another runtime.
fn world() -> Galaxy {
    let world = Galaxy::new();
    world.install();
    world.newer("200", "1.4.11");
    world.runtime(b"vc 2", "0");
    world
}

fn planned_by(world: &Galaxy) -> Box<galaxy_update::Plan> {
    let Ok(Planned::Galaxy(plan)) = plan(world, Options::default()) else {
        panic!("expected a Galaxy update");
    };
    plan
}

fn planned() -> (Galaxy, Box<galaxy_update::Plan>) {
    let world = world();
    let plan = planned_by(&world);
    (world, plan)
}

fn apply(
    world: &Galaxy,
    plan: &galaxy_update::Plan,
    token: &Token,
    say: impl FnMut(Saying),
) -> Result<Updated, Failure> {
    apply_galaxy_with(
        &world.paths,
        &world.keyring,
        world.server.client(),
        plan,
        token,
        say,
    )
}

fn fits(page: &Page) {
    for (width, height) in [(280.0, 240.0), (900.0, 720.0)] {
        let inset = iced::Rectangle::new(
            iced::Point::new(24.0, 24.0),
            iced::Size::new(width - 48.0, height - 48.0),
        );
        let mut view = page.view(Palette::DARK);
        let probe = crate::layout_probe::probe(&mut view, iced::Size::new(width, height));
        assert!(probe.outside(inset).is_empty(), "{width}x{height}");
    }
}

#[test]
fn a_galaxy_update_reviews_its_build_files_and_notes() {
    let (world, plan) = planned();
    assert_eq!(plan.heading().to_string(), format!("Update {NAME}"));
    let rows = galaxy_review_rows(&world.paths, &plan);
    assert_eq!(rows[0].0, "Folder");
    assert!(rows[0].1.ends_with("Games/Papers"), "{}", rows[0].1);
    assert_eq!(rows[1], ("Track".to_owned(), "Galaxy".to_owned()));
    assert_eq!(
        rows[2],
        ("Papers, Please".to_owned(), "1.2.76 -> 1.4.11".to_owned())
    );
    let last = rows.last().unwrap();
    assert_eq!(last.0, "Download");
    assert!(last.1.ends_with("B"), "{}", last.1);
    assert_eq!(
        rows[rows.len() - 2],
        ("Setup".to_owned(), "MSVC2017".to_owned())
    );
    assert_eq!(
        plan.note_lines()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        ["Setup's own writes in the prefix aren't counted in the space check."]
    );

    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(generation, Ok(Planned::Galaxy(plan))));
    assert_eq!(page.step, Step::Review);
    fits(&page);
}

#[test]
fn a_galaxy_update_reports_progress_changes_and_files_moved_aside() {
    let (world, plan) = planned();
    // A file the player changed that the new build replaces is moved aside.
    fs::write(world.file("data/levels.dat"), "my own levels").unwrap();
    let mut said = Vec::new();
    let updated = apply(&world, &plan, &Token::new(), |line| said.push(line)).unwrap();
    assert!(
        said.iter().any(|line| line.starts_with("Downloading: ")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|line| line.starts_with("Running setup 1 of")),
        "{said:?}"
    );
    assert_eq!(
        fs::read_to_string(world.file("Papers.exe")).unwrap(),
        "MZ 1.4.11"
    );

    let lines = galaxy_result_lines(&plan, &updated);
    assert_eq!(
        lines,
        [
            format!("Updated {NAME}."),
            "Papers, Please: 1.2.76 -> 1.4.11".to_owned()
        ]
    );
    let lists = ready_lists(&Ready::Galaxy(plan.clone()), &updated);
    assert_eq!(
        lists[0].0,
        "Moved your files aside where the new version has files:"
    );
    assert_eq!(lists[0].1.len(), 1, "{lists:?}");
    assert!(
        lists[0].1[0].starts_with("data/levels.dat -> "),
        "{lists:?}"
    );

    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(generation, Ok(Planned::Galaxy(plan))));
    let _ = page.update(Event::Update);
    let generation = page.generation;
    let _ = page.update(Event::Finished(generation, Ok(Box::new(updated))));
    assert_eq!(page.step, Step::Finished);
    assert_eq!(page.take_updated().as_deref(), Some(NAME));
    fits(&page);
}

#[test]
fn canceling_a_galaxy_download_leaves_an_update_to_finish() {
    let (world, plan) = planned();
    let token = Token::new();
    let failure = apply(&world, &plan, &token, |line| {
        if line.starts_with("Downloading: ") {
            token.cancel();
        }
    })
    .unwrap_err();
    assert_eq!(failure, Failure::Canceled { journal: true });
    assert_eq!(
        failure.message(NAME),
        format!("Update interrupted. Use Finish update on {NAME} to finish it.")
    );
    assert!(update::journal_of(&world.paths, NAME).is_some());

    // The page plans the rest as an interrupted update and finishes it.
    let Ok(Planned::Galaxy(again)) = plan_with_options(
        &world.paths,
        &world.keyring,
        world.server.client(),
        NAME,
        Options::default(),
        &Token::new(),
    ) else {
        panic!("expected the update to finish");
    };
    assert_eq!(
        again.heading().to_string(),
        format!("Finish the interrupted update of {NAME}")
    );
    let updated = apply(&world, &again, &Token::new(), |_| {}).unwrap();
    assert_eq!(
        galaxy_result_lines(&again, &updated)[0],
        format!("Finished the interrupted update of {NAME}.")
    );
    assert!(update::journal_of(&world.paths, NAME).is_none());
}

#[test]
fn a_failed_setup_step_says_how_to_finish_once() {
    let world = world();
    world.runtime(b"vc 2", "1");
    let plan = planned_by(&world);
    let failure = apply(&world, &plan, &Token::new(), |_| {}).unwrap_err();
    let hint = format!("Use Finish update on {NAME} to finish it.");
    let Failure::Failed(text) = &failure else {
        panic!("{failure:?}");
    };
    assert!(
        text.starts_with("Setting up Papers, Please stopped: MSVC2017 failed"),
        "{text}"
    );
    assert!(text.ends_with(&hint), "{text}");
    assert_eq!(text.matches(&hint).count(), 1, "{text}");
    assert!(update::journal_of(&world.paths, NAME).is_some());
}

#[test]
fn logged_out_a_galaxy_update_asks_for_the_login() {
    let world = world();
    let keyring = crate::settings::steam_key::tests::TestKeyring(std::cell::RefCell::new(None));
    let error = plan_with_options(
        &world.paths,
        &keyring,
        world.server.client(),
        NAME,
        Options::default(),
        &Token::new(),
    )
    .unwrap_err();
    assert_eq!(error, logged_out());
}

#[test]
fn a_repair_the_cli_left_is_finished_here_like_any_update() {
    let world = Galaxy::new();
    world.install();
    fs::write(world.file("Papers.exe"), "damaged").unwrap();
    // `wineo update --repair`, stopped by Ctrl+C once it starts fetching.
    let mut session = Session::open(&world.paths, &world.keyring, world.server.client())
        .unwrap()
        .unwrap();
    let Ok(galaxy_update::Planned::Update(repair)) = galaxy_update::plan(
        &world.paths,
        &mut session,
        NAME,
        Options {
            repair: true,
            refresh: true,
            ..Options::default()
        },
        &Token::new(),
    ) else {
        panic!("expected a repair");
    };
    assert_eq!(repair.heading().to_string(), format!("Repair {NAME}"));
    let token = Token::new();
    let error = galaxy_update::apply(&world.paths, &mut session, &repair, &token, |step| {
        if matches!(step, core_galaxy::Progress::Download { .. }) {
            token.cancel();
        }
    })
    .unwrap_err();
    assert!(
        matches!(
            error.downcast_ref::<UpdateError>(),
            Some(UpdateError::Canceled { journal: true })
        ),
        "{error:#}"
    );
    drop(session);

    let Ok(Planned::Galaxy(plan)) = plan(&world, Options::default()) else {
        panic!("expected the repair to finish");
    };
    assert_eq!(plan.kind(), JournalKind::Repair);
    assert_eq!(
        plan.heading().to_string(),
        format!("Finish the interrupted repair of {NAME}")
    );
    let updated = apply(&world, &plan, &Token::new(), |_| {}).unwrap();
    assert_eq!(
        fs::read_to_string(world.file("Papers.exe")).unwrap(),
        "MZ 1.2.76"
    );
    assert_eq!(
        galaxy_result_lines(&plan, &updated)[0],
        format!("Finished the interrupted repair of {NAME}.")
    );
    assert!(update::journal_of(&world.paths, NAME).is_none());
}

#[test]
fn the_background_check_offers_a_galaxy_update_like_any_other() {
    use wineo_core::gog::update::Check;

    let world = world();
    let mut session = Session::open(&world.paths, &world.keyring, world.server.client())
        .unwrap()
        .unwrap();
    let batch = update::check_all_with(
        &mut session,
        Check {
            refresh: true,
            read_only: false,
        },
    )
    .unwrap();
    let status = batch
        .statuses
        .iter()
        .find(|status| status.environment == NAME)
        .unwrap();
    assert!(crate::gog_library::updatable(status), "{status:?}");
    assert_eq!(
        crate::gog_library::badge(None, Some(status)),
        Some(crate::gog_library::Badge::UpdateAvailable)
    );
}

/// The update to 1.4.11 canceled once it is downloading, which leaves its
/// journal.
fn interrupted(world: &Galaxy) {
    let plan = planned_by(world);
    let token = Token::new();
    let failure = apply(world, &plan, &token, |line| {
        if line.starts_with("Downloading: ") {
            token.cancel();
        }
    })
    .unwrap_err();
    assert_eq!(failure, Failure::Canceled { journal: true });
}

fn replan(world: &Galaxy, token: &Token) -> Result<Planned, Saying> {
    plan_with_options(
        &world.paths,
        &world.keyring,
        world.server.client(),
        NAME,
        Options::default(),
        token,
    )
}

#[test]
fn a_planning_failure_ends_with_how_to_finish_once_only_with_a_journal() {
    let world = world();
    world.fail_builds(true);
    let error = plan(&world, Options::default()).unwrap_err();
    assert!(!error.contains("Finish update"), "no journal: {error}");
    world.fail_builds(false);

    interrupted(&world);
    world.lose_record();
    world.fail_builds(true);
    let hint = format!("Use Finish update on {NAME} to finish it.");
    let error = replan(&world, &Token::new()).unwrap_err();
    assert!(error.ends_with(&hint), "{error}");
    assert_eq!(error.matches(&hint).count(), 1, "{error}");
}

#[test]
fn canceling_while_planning_says_whether_an_update_is_left_to_finish() {
    let world = world();
    let canceled = Token::new();
    canceled.cancel();
    assert_eq!(replan(&world, &canceled).unwrap_err(), "Update canceled.");
    interrupted(&world);
    assert_eq!(
        replan(&world, &canceled).unwrap_err(),
        format!("Update interrupted. Use Finish update on {NAME} to finish it.")
    );
}

#[test]
fn a_galaxy_install_journal_reaching_the_update_page_points_to_the_library() {
    let world = Galaxy::new();
    let token = Token::new();
    wineo_core::gog::update::windows::set_graphical_session(Some(true));
    let mut session = Session::open(&world.paths, &world.keyring, world.server.client())
        .unwrap()
        .unwrap();
    let plan =
        core_galaxy::install::plan(&world.paths, &mut session, &world.request(), &token).unwrap();
    core_galaxy::install::apply(&world.paths, &mut session, &plan, &token, |step| {
        if matches!(step, core_galaxy::Progress::Download { .. }) {
            token.cancel();
        }
    })
    .unwrap_err();
    drop(session);
    assert_eq!(
        replan(&world, &Token::new()).unwrap_err(),
        format!("{NAME}'s install didn't finish. Use Finish install on {NAME} in the library.")
    );
}

#[test]
fn a_retargeted_update_shows_the_warning_and_updates_when_asked() {
    let world = world();
    interrupted(&world);
    // The build it was updating to is gone from GOG's lists, with another
    // ahead of it.
    world.lose_record();
    world.hide("200");
    world.newer("300", "1.5.0");
    let Ok(Planned::Galaxy(plan)) = replan(&world, &Token::new()) else {
        panic!("expected the update to finish");
    };
    assert!(plan.retarget().is_some(), "{:?}", plan.warnings());
    assert!(
        plan.warnings()
            .iter()
            .any(|warning| warning.to_string().contains("300")),
        "{:?}",
        plan.warnings()
    );
    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(
        generation,
        Ok(Planned::Galaxy(plan.clone())),
    ));
    assert_eq!(page.step, Step::Review);
    fits(&page);
    // The review's Update button is the acceptance.
    let _ = page.update(Event::Update);
    assert_eq!(page.step, Step::Working);
    let updated = apply(&world, &plan, &Token::new(), |_| {}).unwrap();
    assert_eq!(
        fs::read_to_string(world.file("Papers.exe")).unwrap(),
        "MZ 1.5.0"
    );
    assert_eq!(
        galaxy_result_lines(&plan, &updated)[0],
        format!("Finished the interrupted update of {NAME}.")
    );
}

#[test]
fn a_pinned_game_is_told_it_is_pinned_instead_of_failing() {
    let world = world();
    // `wineo update --build 100`: the build it has, so only the pin changes.
    let mut session = Session::open(&world.paths, &world.keyring, world.server.client())
        .unwrap()
        .unwrap();
    let Ok(core_galaxy::PlannedUpdate::Galaxy(galaxy_update::Planned::Follow(pin))) =
        core_galaxy::plan_update(
            &world.paths,
            Some(&mut session),
            NAME,
            Options {
                choice: core_galaxy::Choice::Build("100".to_owned()),
                refresh: true,
                ..Options::default()
            },
            &Token::new(),
        )
    else {
        panic!("expected a change of pin");
    };
    core_galaxy::switch::apply(&world.paths, &pin, &Token::new()).unwrap();

    let planned = plan(&world, Options::default()).unwrap();
    let Planned::Pinned(message) = planned else {
        panic!("expected the pinned message");
    };
    assert_eq!(
        message,
        format!(
            "{NAME} is pinned to build 100 (1.2.76). Run wineo update {NAME} --latest to follow its branch again."
        )
    );
    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(
        generation,
        Ok(Planned::Pinned(message.clone())),
    ));
    assert_eq!(page.step, Step::Finished);
    assert_eq!(
        page.note.as_deref(),
        Some(language::message(&message).whole().as_str())
    );
    assert_eq!(page.error, None);
    fits(&page);
}

const BRANCH_PASSWORD: &str = "hunter2-private";

/// The game following a private branch at its first build, with the
/// branch's password saved and a newer build of the branch listed.
fn following_private_branch() -> Galaxy {
    let world = Galaxy::new();
    world.install();
    world.private("beta", BRANCH_PASSWORD, "300", "1.3.0-beta");
    let mut session = Session::open(&world.paths, &world.keyring, world.server.client())
        .unwrap()
        .unwrap();
    let Ok(core_galaxy::PlannedUpdate::Galaxy(galaxy_update::Planned::Update(follow))) =
        core_galaxy::plan_update(
            &world.paths,
            Some(&mut session),
            NAME,
            Options {
                choice: core_galaxy::Choice::Branch("beta".to_owned()),
                password: Some(wineo_core::gog::api::Secret::new(BRANCH_PASSWORD)),
                refresh: true,
                ..Options::default()
            },
            &Token::new(),
        )
    else {
        panic!("expected a move to the branch");
    };
    galaxy_update::apply(&world.paths, &mut session, &follow, &Token::new(), |_| {}).unwrap();
    world.private("beta", BRANCH_PASSWORD, "400", "1.3.1-beta");
    world
}

/// Where the password is kept when there is no keyring, which is all the
/// test keyring offers.
fn password_file(world: &Galaxy) -> std::path::PathBuf {
    world.paths.host_data().join("gog-branches.key")
}

#[test]
fn a_game_following_a_private_branch_updates_with_the_saved_password() {
    let world = following_private_branch();
    assert!(password_file(&world).exists());
    let Ok(Planned::Galaxy(plan)) = plan(&world, Options::default()) else {
        panic!("expected a Galaxy update");
    };
    let rows = galaxy_review_rows(&world.paths, &plan);
    assert!(
        rows.contains(&(
            "Papers, Please".to_owned(),
            "1.3.0-beta -> 1.3.1-beta".to_owned()
        )),
        "{rows:?}"
    );
}

#[test]
fn a_game_following_a_private_branch_without_its_password_asks_for_it() {
    let world = following_private_branch();
    fs::remove_file(password_file(&world)).unwrap();
    let Ok(Planned::NeedsPassword { title, branch }) = plan(&world, Options::default()) else {
        panic!("expected the password question");
    };
    assert_eq!(
        (title.as_str(), branch.as_str()),
        ("Papers, Please", "beta")
    );

    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(
        generation,
        Ok(Planned::NeedsPassword { title, branch }),
    ));
    assert_eq!(page.step, Step::Password);
    assert_eq!(page.error, None);
    fits(&page);
    // Nothing to send yet.
    let _ = page.update(Event::Continue);
    assert_eq!(page.step, Step::Password);
    let _ = page.update(Event::Password(Secret::new(BRANCH_PASSWORD)));
    // What Continue sends, run here against the fake GOG.
    let job = page.continue_job().unwrap();
    assert_eq!(page.step, Step::Planning);
    // The field is cleared once the password is on its way.
    assert_eq!(page.password.expose(), "");
    let generation = job.generation;
    let planned = job.run(&world.keyring, world.server.client());
    let Ok(Planned::Galaxy(plan)) = &planned else {
        panic!("expected a Galaxy update");
    };
    assert!(galaxy_review_rows(&world.paths, plan).contains(&(
        "Papers, Please".to_owned(),
        "1.3.0-beta -> 1.3.1-beta".to_owned()
    )));
    let _ = page.update(Event::Planned(generation, planned));
    assert_eq!(page.step, Step::Review);
    assert_eq!(page.asked, None);
    assert!(password_file(&world).exists());
}

#[test]
fn a_wrong_password_typed_on_the_page_asks_again_and_saves_nothing() {
    let world = following_private_branch();
    fs::remove_file(password_file(&world)).unwrap();
    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(
        generation,
        Ok(Planned::NeedsPassword {
            title: "Papers, Please".to_owned(),
            branch: "beta".to_owned(),
        }),
    ));
    let _ = page.update(Event::Password(Secret::new("wrong")));
    let job = page.continue_job().unwrap();
    let generation = job.generation;
    let planned = job.run(&world.keyring, world.server.client());
    let refused = "GOG lists no branch beta for Papers, Please, or refused its password.";
    assert!(
        matches!(&planned, Ok(Planned::Refused { message, .. }) if message == refused),
        "{planned:?}"
    );
    let _ = page.update(Event::Planned(generation, planned));
    // The question stays up with why, and the refused password is gone.
    assert_eq!(page.step, Step::Password);
    assert_eq!(page.error.as_deref(), Some(refused));
    assert_eq!(page.password.expose(), "");
    assert!(page.asked.is_some());
    fits(&page);
    assert!(!password_file(&world).exists());

    // The right one then gets through.
    let _ = page.update(Event::Password(Secret::new(BRANCH_PASSWORD)));
    let job = page.continue_job().unwrap();
    assert_eq!(page.error, None);
    let generation = job.generation;
    let planned = job.run(&world.keyring, world.server.client());
    let _ = page.update(Event::Planned(generation, planned));
    assert_eq!(page.step, Step::Review);
    assert!(password_file(&world).exists());
}

/// Plans `options` from a page opened with them, as the Version picker
/// opens it.
fn plan_from_page(world: &Galaxy, options: Options) -> Result<Planned, Saying> {
    let page = Page::with_options(world.paths.clone(), NAME.to_owned(), options).0;
    plan(world, page.planning_options(None))
}

#[test]
fn a_change_that_moves_no_files_reviews_and_switches() {
    let world = world();
    let Ok(Planned::Follow(follow)) = plan_from_page(
        &world,
        Options {
            choice: core_galaxy::Choice::Build("100".to_owned()),
            ..Options::default()
        },
    ) else {
        panic!("expected a change of pin");
    };
    let ready = Ready::Follow(follow.clone());
    assert_eq!(ready.action("foo"), "Pin foo");
    assert_eq!(ready.button(), "Switch");
    let rows = ready_rows(&world.paths, &ready);
    assert!(
        rows.contains(&("Pin".to_owned(), "build 100".to_owned())),
        "{rows:?}"
    );

    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(generation, Ok(Planned::Follow(follow))));
    assert_eq!(page.step, Step::Review);
    fits(&page);

    let updated = apply_ready(
        &world.paths,
        &world.keyring,
        world.server.client(),
        &ready,
        &Token::new(),
        |_| {},
    )
    .unwrap();
    assert_eq!(
        ready_lines(&ready, &updated),
        [format!("Pinned {NAME} to build 100.")]
    );
    assert_eq!(
        core_galaxy::follow_of(&world.paths, &world.folder())
            .pinned
            .as_deref(),
        Some("100")
    );
    // Nothing moved.
    assert_eq!(
        fs::read_to_string(world.file("Papers.exe")).unwrap(),
        "MZ 1.2.76"
    );
}

#[test]
fn a_repair_from_the_picker_reviews_as_a_repair() {
    let world = world();
    let Ok(Planned::Galaxy(plan)) = plan_from_page(
        &world,
        Options {
            repair: true,
            ..Options::default()
        },
    ) else {
        panic!("expected a repair");
    };
    assert_eq!(plan.kind(), JournalKind::Repair);
    let ready = Ready::Galaxy(plan);
    assert!(ready_rows(&world.paths, &ready).contains(&(
        "Download".to_owned(),
        "only what's missing or damaged".to_owned()
    )));
    assert_eq!(ready.action("foo"), "Repair foo");
    assert_eq!(ready.button(), "Repair");
}

#[test]
fn a_move_to_offline_installers_reviews_the_track_change() {
    let world = world();
    world.offer_installer("1.5");
    let Ok(Planned::Update(pending)) = plan_from_page(
        &world,
        Options {
            reinstall: true,
            track: Some(Track::Installer),
            ..Options::default()
        },
    ) else {
        panic!("expected a move to offline installers");
    };
    let ready = Ready::Installer(pending);
    assert_eq!(ready.action("foo"), "Reinstall foo");
    let rows = ready_rows(&world.paths, &ready);
    assert_eq!(rows[0].0, "Folder");
    assert_eq!(
        rows[1],
        ("Track".to_owned(), "Galaxy -> Offline installer".to_owned())
    );
    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let Ready::Installer(pending) = ready else {
        unreachable!()
    };
    let _ = page.update(Event::Planned(generation, Ok(Planned::Update(pending))));
    assert_eq!(page.step, Step::Review);
    fits(&page);
}

#[test]
fn a_move_to_offline_installers_plans_on_the_installer_track() {
    let world = world();
    let error = plan_from_page(
        &world,
        Options {
            reinstall: true,
            track: Some(Track::Installer),
            ..Options::default()
        },
    )
    .unwrap_err();
    // The fake GOG offers no installers, which only the installers' planner
    // asks for.
    assert!(error.contains("has no Windows installer"), "{error}");
}

#[test]
fn a_move_to_galaxy_reviews_the_track_change() {
    let world = world();
    world.on_installer_track();
    let Ok(Planned::Galaxy(plan)) = plan_from_page(
        &world,
        Options {
            reinstall: true,
            track: Some(Track::Galaxy),
            ..Options::default()
        },
    ) else {
        panic!("expected a move onto Galaxy");
    };
    let ready = Ready::Galaxy(plan);
    assert_eq!(ready.button(), "Reinstall");
    assert!(
        ready_rows(&world.paths, &ready)
            .contains(&("Track".to_owned(), "Offline installer -> Galaxy".to_owned()))
    );
}

#[test]
fn a_refused_password_on_a_followed_private_branch_fails_and_is_removed() {
    let world = following_private_branch();
    world
        .content
        .set_branch_password("beta", "changed-by-owner");
    let error = plan(&world, Options::default()).unwrap_err();
    assert_eq!(
        error,
        "GOG lists no branch beta for Papers, Please, or refused its password."
    );
    assert!(!password_file(&world).exists());
}

#[test]
fn finishing_the_update_page_checks_the_game_again() {
    let mut app = crate::tests::app();
    let _ = app.open_gog_update(NAME.to_owned(), None);
    assert!(app.flow.is_some());
    let before = app.gog_updates.asked(NAME);
    let generation = match &app.flow {
        Some(crate::flow::Page::GogUpdate(page)) => page.generation,
        _ => panic!("expected the update page"),
    };
    let _ = app.update(crate::Message::Flow(
        app.flow_generation,
        crate::flow::Event::UpdateMessage(Box::new(Event::Planned(
            generation,
            Ok(Planned::UpToDate),
        ))),
    ));
    // Finishing changed the game, so only what is asked from now counts:
    // the check it scheduled.
    assert_ne!(app.gog_updates.asked(NAME), before);
}

#[test]
fn leaving_the_password_question_forgets_what_was_typed() {
    let world = following_private_branch();
    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    page.token = None;
    let _ = page.update(Event::Planned(
        generation,
        Ok(Planned::NeedsPassword {
            title: "Papers, Please".to_owned(),
            branch: "beta".to_owned(),
        }),
    ));
    let _ = page.update(Event::Password(Secret::new(BRANCH_PASSWORD)));
    let _ = page.update(Event::Back);
    assert_eq!(page.password.expose(), "");
    assert_eq!(page.asked, None);
}

#[test]
fn debug_output_never_shows_a_password() {
    let typed = [
        format!("{:?}", Event::Password(Secret::new(BRANCH_PASSWORD))),
        format!(
            "{:?}",
            crate::Message::Flow(
                1,
                crate::flow::Event::UpdateMessage(Box::new(Event::Password(Secret::new(
                    BRANCH_PASSWORD
                )))),
            )
        ),
        format!(
            "{:?}",
            crate::Message::Version(crate::version_picker::Event::PrivatePassword(Secret::new(
                BRANCH_PASSWORD
            )))
        ),
        format!(
            "{:?}",
            Options {
                password: Some(Secret::new(BRANCH_PASSWORD)),
                ..Options::default()
            }
        ),
    ];
    for line in typed {
        assert!(!line.contains(BRANCH_PASSWORD), "{line}");
    }
}

/// Under the pseudo-locale every step of a Galaxy update shows only
/// catalog text, besides names, paths, builds, and core's English.
#[test]
fn every_step_of_a_galaxy_update_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let world = world();
        let plan = planned_by(&world);
        let mut said = Vec::new();
        let failing = self::world();
        failing.runtime(b"vc 2", "1");
        let failed_plan = planned_by(&failing);
        let Err(Failure::Failed(failed_text)) =
            apply(&failing, &failed_plan, &Token::new(), |_| {})
        else {
            panic!("expected a failed setup step");
        };
        let repair = match plan_from_page(
            &world,
            Options {
                repair: true,
                ..Options::default()
            },
        ) {
            Ok(Planned::Galaxy(repair)) => repair,
            other => panic!("expected a repair: {other:?}"),
        };
        let follow = match plan_from_page(
            &world,
            Options {
                choice: core_galaxy::Choice::Build("100".to_owned()),
                ..Options::default()
            },
        ) {
            Ok(Planned::Follow(follow)) => follow,
            other => panic!("expected a change of pin: {other:?}"),
        };
        let updated = apply(&world, &plan, &Token::new(), |line| said.push(line)).unwrap();
        let root = world.root.path().display().to_string();
        let failing_root = failing.root.path().display().to_string();
        let mut sweep = Sweep::default();
        // Core-composed values: core's review value cells, each product's
        // change, the Reporter's progress lines, and the plan's notes.
        let show = |path: &std::path::Path| path.display().to_string();
        sweep.core_composed(
            [&plan, &repair, &failed_plan]
                .iter()
                .flat_map(|plan| {
                    let repair = plan.kind() == JournalKind::Repair;
                    // A repair's download row is the app's words.
                    plan.review_rows(&world.paths, show, Wording::App)
                        .into_iter()
                        .filter(move |(label, _)| !(repair && matches!(label, Label::Download)))
                })
                .chain(follow.review_rows(show, Wording::App))
                // The track is the app's word, not core's.
                .filter(|(label, _)| !matches!(label, Label::Track))
                .map(|(_, value)| value),
        );
        sweep.core_composed(plan.changes(&updated).into_iter().map(|(_, change)| change));
        sweep.core_composed(said.iter().cloned());
        sweep.core_composed(plan.note_lines());
        // Core's error from the failed step, which stays English.
        let data: Vec<&str> = vec![
            root.as_str(),
            failing_root.as_str(),
            NAME,
            "Papers, Please",
            failed_text.as_str(),
        ];
        let size = iced::Size::new(900.0, 2000.0);
        let reviewing = |planned: Planned| {
            let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
            let generation = page.generation;
            let _ = page.update(Event::Planned(generation, Ok(planned)));
            page
        };
        let look = |sweep: &mut Sweep, place: &str, page: &Page| {
            sweep.look(place, page.view(Palette::DARK), size, &data);
        };
        let mut page = reviewing(Planned::Galaxy(plan.clone()));
        look(&mut sweep, "the review", &page);
        look(&mut sweep, "a repair", &reviewing(Planned::Galaxy(repair)));
        look(
            &mut sweep,
            "a change of pin",
            &reviewing(Planned::Follow(follow)),
        );
        let _ = page.update(Event::Update);
        let generation = page.generation;
        for line in &said {
            let _ = page.update(Event::Progress(generation, line.clone()));
            look(&mut sweep, &format!("progress {line}"), &page);
        }
        let _ = page.update(Event::Finished(generation, Ok(Box::new(updated))));
        look(&mut sweep, "updated", &page);
        let mut stopped = reviewing(Planned::Galaxy(plan.clone()));
        let _ = stopped.update(Event::Update);
        let generation = stopped.generation;
        let _ = stopped.update(Event::Finished(
            generation,
            Err(Failure::Failed(failed_text.clone())),
        ));
        look(&mut sweep, "a failed setup step", &stopped);
        let mut asking = reviewing(Planned::NeedsPassword {
            title: "Papers, Please".to_owned(),
            branch: "beta".to_owned(),
        });
        sweep.look(
            "asking for a password",
            asking.view(Palette::DARK),
            size,
            &[&data[..], &["beta"]].concat(),
        );
        // Core's refusal, as a wrong password gets it.
        let refused = core_galaxy::GalaxyError::Refused {
            title: "Papers, Please".to_owned(),
            branch: "beta".to_owned(),
        }
        .to_string();
        asking.error = Some(refused.clone().into());
        sweep.look(
            "a wrong password",
            asking.view(Palette::DARK),
            size,
            &[&data[..], &[refused.as_str(), "beta"]].concat(),
        );
        sweep.done();
    });
}

/// What the worker sends is worded by each draw, so it follows a change of
/// language: the progress, and a failed step's label and reason.
#[test]
fn progress_and_a_failed_step_are_worded_when_theyre_drawn() {
    let world = world();
    world.runtime(b"vc 2", "1");
    let plan = planned_by(&world);
    let mut said = Vec::new();
    let failure = apply(&world, &plan, &Token::new(), |line| said.push(line)).unwrap_err();
    let line = said
        .iter()
        .find(|line| line.starts_with("Running setup"))
        .unwrap_or_else(|| panic!("{said:?}"))
        .clone();
    assert!(
        failure
            .message(NAME)
            .contains("MSVC2017 failed (exit code 1)")
    );

    let mut page = Page::new(world.paths.clone(), NAME.to_owned()).0;
    let generation = page.generation;
    let _ = page.update(Event::Planned(generation, Ok(Planned::Galaxy(plan))));
    let _ = page.update(Event::Update);
    let generation = page.generation;
    let _ = page.update(Event::Progress(generation, line));
    let shown = wineo_l10n::with_language("en-x-pseudo", || page.status.whole());
    assert!(
        shown.starts_with('[') && !shown.contains("Running"),
        "{shown}"
    );
    let _ = page.update(Event::Finished(generation, Err(failure)));
    let shown = wineo_l10n::with_language("en-x-pseudo", || page.error.as_ref().unwrap().whole());
    for english in ["Setting up", "failed", "exit code"] {
        assert!(!shown.contains(english), "{english:?} in {shown}");
    }
}
