use crate::flow::import_grid::measure;
use crate::test_script::write_script;
use iced::keyboard::key::Named;
use std::ffi::OsString;
use std::fs;
use wineo_core::environment::EnvironmentIdentity;

use tempfile::tempdir;

use super::view::{hook_marker, shared_prefix_note, skip_reason};
#[cfg(target_os = "linux")]
use super::work::runner_line;
use super::work::{Hook, PROGRESS_INTERVAL, grouped};
use super::*;
use crate::flow::import_grid::import_label;
use std::time::Duration;
use wineo_core::gamescope::Filter;
use wineo_core::heroic::{HeroicSharedPrefix, SettingsReview};
use wineo_core::heroic_import::{Entry, SkipReason, Warning};
use wineo_core::import;
#[cfg(target_os = "linux")]
use wineo_core::runners::Runners;

fn paths(root: &std::path::Path) -> Paths {
    let home = root.to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
        .unwrap()
}

fn native_fixture(root: &std::path::Path) -> (HeroicSource, PathBuf) {
    let heroic = root.join("heroic");
    fs::create_dir_all(heroic.join("sideload_apps")).unwrap();
    fs::create_dir_all(heroic.join("GamesConfig")).unwrap();
    fs::create_dir_all(heroic.join("store")).unwrap();
    let exe = root.join("games/original");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    write_script(&exe, "#!/bin/sh\n");
    fs::write(
        heroic.join("sideload_apps/library.json"),
        format!(
            r#"{{"games":[{{"app_name":"dusk","title":"Dusklight","runner":"sideload","install":{{"platform":"linux","executable":"{}"}}}}]}}"#,
            exe.display()
        ),
    )
    .unwrap();
    fs::write(
        heroic.join("GamesConfig/dusk.json"),
        r#"{"dusk":{"launcherArgs":"--old"}}"#,
    )
    .unwrap();
    (
        HeroicSource::from_config_dir_with_home(heroic, root.to_owned()),
        exe,
    )
}

#[test]
fn native_review_edits_are_read_only_until_import() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    let (source, _) = native_fixture(root.path());
    let global = GlobalConfig::load(&paths).unwrap();
    let listing = heroic_import::listing(&paths, &global, &source).unwrap();
    let new_exe = root.path().join("games/changed");
    write_script(&new_exe, "#!/bin/sh\n");
    let before = fs::read(source.config_dir().join("GamesConfig/dusk.json")).unwrap();
    let review = plan_review(
        &paths,
        &listing,
        Some(0),
        &Draft {
            name: "changed".to_owned(),
            executable: new_exe.display().to_string(),
            arguments: vec!["--name".to_owned(), "two words".to_owned()],
            working_directory: root.path().join("games").display().to_string(),
            ..Draft::default()
        },
    )
    .unwrap();
    let Review::Single { game, .. } = review else {
        panic!("expected native plan")
    };
    let Game::Native(plan) = game.as_ref() else {
        panic!("expected native game")
    };
    let target = &plan.settings().targets["game"];
    assert_eq!(target.exe, new_exe.display().to_string());
    assert_eq!(target.args, ["--name", "two words"]);
    assert_eq!(target.cwd.as_deref(), root.path().join("games").to_str());
    assert_eq!(
        fs::read(source.config_dir().join("GamesConfig/dusk.json")).unwrap(),
        before
    );
    assert!(!paths.environment_config("changed").exists());
}

#[test]
fn native_launch_controls_map_to_the_reviewed_plan() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    let (source, exe) = native_fixture(root.path());
    let global = GlobalConfig::load(&paths).unwrap();
    let listing = heroic_import::listing(&paths, &global, &source).unwrap();
    let before = fs::read(source.config_dir().join("GamesConfig/dusk.json")).unwrap();
    let mut draft = Draft {
        name: "changed".to_owned(),
        executable: exe.display().to_string(),
        arguments: vec!["--old".to_owned()],
        environment: vec!["NEW=value".to_owned()],
        environment_dirty: true,
        gamemode: true,
        gamemode_dirty: true,
        mangohud: true,
        mangohud_dirty: true,
        gamescope: ScopeDraft::from_setting(Some(GamescopeSetting::On(Gamescope::default()))),
        ..Draft::default()
    };
    draft.gamescope.numbers[0] = "1280".to_owned();
    draft.gamescope.dirty = true;
    let Review::Single { game, .. } = plan_review(&paths, &listing, Some(0), &draft).unwrap()
    else {
        panic!("expected single review");
    };
    let Game::Native(plan) = game.as_ref() else {
        panic!("expected native plan");
    };
    let settings = plan.settings();
    assert_eq!(settings.env["NEW"], "value");
    assert_eq!(settings.gamemode, Some(true));
    assert_eq!(settings.mangohud, Some(true));
    assert_eq!(
        settings
            .gamescope
            .and_then(|setting| setting.on().cloned())
            .unwrap()
            .width,
        Some(1280)
    );
    assert_eq!(
        fs::read(source.config_dir().join("GamesConfig/dusk.json")).unwrap(),
        before
    );
}

#[test]
fn gamescope_toggle_preserves_edited_options() {
    let root = tempdir().unwrap();
    let (mut page, _) = Page::new(paths(root.path()));
    page.draft.gamescope = ScopeDraft::from_setting(Some(GamescopeSetting::On(Gamescope {
        filter: Some(Filter::Fsr),
        grab_cursor: true,
        ..Gamescope::default()
    })));
    let _ = page.update(Event::GamescopeEnabled(false));
    let _ = page.update(Event::GamescopeEnabled(true));
    let scope = page.draft.gamescope.resolved().unwrap().unwrap();
    let scope = scope.on().unwrap();
    assert_eq!(scope.filter, Some(Filter::Fsr));
    assert!(scope.grab_cursor);
}

/// Each gamescope picker sets its field from the token picked, whatever
/// language the picker's words are in, and the standard choice clears it.
#[test]
fn each_gamescope_pick_sets_its_token_and_the_standard_choice_clears_it() {
    use wineo_core::gamescope::{Scaler, Window};
    let root = tempdir().unwrap();
    let (mut page, _) = Page::new(paths(root.path()));
    page.draft.gamescope =
        ScopeDraft::from_setting(Some(GamescopeSetting::On(Gamescope::default())));
    let picked = |page: &Page| {
        let scope = page.draft.gamescope.resolved().unwrap().unwrap();
        let scope = scope.on().unwrap();
        [
            scope.filter.map(Filter::as_str),
            scope.scaler.map(Scaler::as_str),
            scope.window.map(Window::as_str),
        ]
    };
    let tokens: [Vec<&'static str>; 3] = [
        Filter::ALL.iter().map(|value| value.as_str()).collect(),
        Scaler::ALL.iter().map(|value| value.as_str()).collect(),
        Window::ALL.iter().map(|value| value.as_str()).collect(),
    ];
    for (index, tokens) in tokens.iter().enumerate() {
        for token in tokens {
            let _ = page.update(Event::GamescopeChoice(index, ScopePick::Token(token)));
            assert_eq!(picked(&page)[index], Some(*token), "picker {index}");
            assert!(page.draft.gamescope.dirty);
        }
        let _ = page.update(Event::GamescopeChoice(index, ScopePick::Default));
        assert_eq!(picked(&page)[index], None, "picker {index}");
    }
    assert_eq!(picked(&page), [None, None, None]);
    // A token reads as itself in any language; the standard choice is words.
    assert_eq!(ScopePick::Default.to_string(), "Default");
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(ScopePick::Default.to_string(), "Standard");
        assert_eq!(ScopePick::Token("fsr").to_string(), "fsr");
    });
}

#[test]
fn stale_discovery_reply_does_not_replace_selected_source() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    let (mut page, _) = Page::new(paths);
    let stale = page.generation;
    page.next_generation();
    page.sources
        .push(HeroicSource::from_config_dir(root.path().join("chosen")));
    let _ = page.update(Event::SourcesLoaded(stale, Ok(Vec::new())));
    assert_eq!(page.sources.len(), 1);
}

#[test]
fn cancel_and_back_preserve_review_draft() {
    let root = tempdir().unwrap();
    let (mut page, _) = Page::new(paths(root.path()));
    page.step = Step::Review;
    page.draft.name = "my-game".to_owned();
    let _ = page.back();
    assert_eq!(page.step, Step::Details);
    assert_eq!(page.draft.name, "my-game");
    page.step = Step::Working;
    let token = Token::new();
    page.token = Some(token.clone());
    let _ = page.update(Event::Cancel);
    assert!(token.is_canceled());
    assert!(page.busy());
    let _ = page.update(Event::Force);
    assert!(token.is_forced());
}

#[test]
fn stale_picker_replies_cannot_change_source_or_executable() {
    let root = tempdir().unwrap();
    let (mut page, _) = Page::new(paths(root.path()));
    page.picker_sequence = 4;
    let _ = page.update(Event::PickedSource(3, Ok(Some(root.path().join("stale")))));
    assert!(page.sources.is_empty());
    page.step = Step::Details;
    page.draft.executable = "chosen.exe".to_owned();
    let _ = page.update(Event::PickedExecutable(
        3,
        Ok(Some(root.path().join("stale.exe"))),
    ));
    assert_eq!(page.draft.executable, "chosen.exe");
    let _ = page.update(Event::PickedWorkingDirectory(
        3,
        Ok(Some(root.path().join("stale-dir"))),
    ));
    assert!(page.draft.working_directory.is_empty());
}

#[test]
fn argument_chips_preserve_spaces_quotes_and_empty_values() {
    let arguments = vec![
        "two words".to_owned(),
        "it's ready".to_owned(),
        String::new(),
    ];
    assert_eq!(
        wineo_core::heroic::parse_launcher_args(&quote_args(&arguments)).unwrap(),
        arguments
    );
}

#[test]
fn changed_heroic_settings_refuse_registration() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    let (source, exe) = native_fixture(root.path());
    let global = GlobalConfig::load(&paths).unwrap();
    let listing = heroic_import::listing(&paths, &global, &source).unwrap();
    let review = plan_review(
        &paths,
        &listing,
        Some(0),
        &Draft {
            name: "changed".to_owned(),
            executable: exe.display().to_string(),
            arguments: vec!["--old".to_owned()],
            ..Draft::default()
        },
    )
    .unwrap();
    let Review::Single { game, .. } = review else {
        panic!("expected single plan")
    };
    let settings = source.config_dir().join("GamesConfig/dusk.json");
    fs::write(&settings, r#"{"dusk":{"launcherArgs":"--new"}}"#).unwrap();
    let error = apply_game(&paths, &global, &source, &game, &Token::new(), |_| {}).unwrap_err();
    assert!(error.is::<heroic_import::ApplyError>());
    assert!(!paths.environment_config("changed").exists());
    assert_eq!(
        fs::read_to_string(settings).unwrap(),
        r#"{"dusk":{"launcherArgs":"--new"}}"#
    );
}

// -- the poster grid --

const DUSK: usize = 0;
const DAWN: usize = 1;
const NOON: usize = 2;
const OLD: usize = 3;
const STORE: usize = 4;

/// Native games Dusk (a PNG poster), Dawn (a poster with a JPEG signature
/// but a corrupt body),
/// Noon (no poster), and Ostrel, then Skarnhold, which Heroic's store owns.
fn grid_fixture(root: &std::path::Path) -> (Paths, HeroicListing) {
    let heroic = root.join("heroic");
    for dir in ["sideload_apps", "GamesConfig", "store", "images-cache"] {
        fs::create_dir_all(heroic.join(dir)).unwrap();
    }
    let source = HeroicSource::from_config_dir_with_home(heroic.clone(), root.to_owned());
    let mut games = Vec::new();
    for (id, title) in [
        ("dusk", "Dusk"),
        ("dawn", "Dawn"),
        ("noon", "Noon"),
        ("ostrel", "Ostrel"),
    ] {
        let exe = root.join("games").join(id);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        write_script(&exe, "#!/bin/sh\n");
        fs::write(
            heroic.join(format!("GamesConfig/{id}.json")),
            format!(r#"{{"{id}":{{}}}}"#),
        )
        .unwrap();
        let art = if id == "noon" {
            String::new()
        } else {
            format!(r#""art_square":"https://cdn.example.com/{id}.jpg","#)
        };
        games.push(format!(
            r#"{{"app_name":"{id}","title":"{title}","runner":"sideload",{art}"install":{{"platform":"linux","executable":"{}"}}}}"#,
            exe.display()
        ));
    }
    games.push(
        r#"{"app_name":"skarn","title":"Skarnhold","runner":"legendary","install":{"platform":"Windows","executable":"x.exe"}}"#
            .to_owned(),
    );
    fs::write(
        heroic.join("sideload_apps/library.json"),
        format!(r#"{{"games":[{}]}}"#, games.join(",")),
    )
    .unwrap();
    ::image::RgbImage::from_pixel(4, 6, ::image::Rgb([40, 100, 180]))
        .save_with_format(
            source.cached_image("https://cdn.example.com/dusk.jpg"),
            ::image::ImageFormat::Png,
        )
        .unwrap();
    fs::write(
        source.cached_image("https://cdn.example.com/dawn.jpg"),
        b"\xff\xd8\xff\xe0 corrupt body",
    )
    .unwrap();
    let paths = paths(root);
    let global = GlobalConfig::load(&paths).unwrap();
    let listing = heroic_import::listing(&paths, &global, &source).unwrap();
    (paths, listing)
}

fn grid_page(root: &std::path::Path) -> Page {
    let (paths, listing) = grid_fixture(root);
    let (mut page, _) = Page::new(paths);
    page.step = Step::Games;
    page.listing = Some(listing);
    // A finished listing reply clears the "Reading Heroic games" status.
    page.status.clear();
    page.already
        .insert("ostrel".to_owned(), "ostrel".to_owned());
    page
}

fn chosen(page: &Page) -> Vec<&str> {
    page.grid.chosen.iter().map(String::as_str).collect()
}

/// Every file under `dir` with its bytes, to show nothing there changed.
fn tree(dir: &std::path::Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut files = std::collections::BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(tree(&path));
        } else {
            files.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
    files
}

#[test]
fn only_keyboard_focus_draws_the_ring() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let none = keyboard::Modifiers::empty();
    let _ = page.update(Event::Toggle(DUSK));
    assert_eq!(page.grid.focus, Some(DUSK));
    assert!(!page.grid.focus_ring(DUSK));
    let _ = page.key(&Key::Named(Named::ArrowRight), none, 900.0);
    let focus = page.grid.focus.unwrap();
    assert!(page.grid.focus_ring(focus));
    let _ = page.update(Event::Toggle(focus));
    assert!(!page.grid.focus_ring(focus));
    // Space after a click is keyboard use, so the ring comes back.
    let _ = page.key(&Key::Named(Named::Space), none, 900.0);
    assert!(page.grid.focus_ring(focus));
}

/// A page at each step, filled in the way a real import fills it.
fn staged_pages(root: &std::path::Path) -> Vec<(&'static str, Page)> {
    const LONG: &str = "Grand Theft Auto IV: The Complete Edition and Episodes from Liberty City";
    let page = |name: &str| {
        let mut page = grid_page(&root.join(name));
        if let Some(listing) = &mut page.listing {
            listing.candidates[DUSK].title = LONG.to_owned();
        }
        page
    };
    let mut pages = Vec::new();
    let mut sources = page("sources");
    sources.step = Step::Sources;
    pages.push(("sources", sources));

    let mut games = page("games");
    let _ = games.update(Event::Toggle(DUSK));
    let _ = games.update(Event::Toggle(NOON));
    let _ = games.key(
        &Key::Named(Named::ArrowRight),
        keyboard::Modifiers::empty(),
        900.0,
    );
    pages.push(("games", games));

    let mut single = page("single");
    open_single(&mut single, DUSK);
    pages.push(("single details", single));
    let mut single = page("single-review");
    open_single(&mut single, DUSK);
    let listing = single.listing.clone().unwrap();
    let review = plan_review(&single.paths, &listing, single.selected, &single.draft).unwrap();
    let _ = single.update(Event::Planned(single.generation, Ok(Box::new(review))));
    assert_eq!(single.step, Step::Review);
    pages.push(("single review", single));

    let mut batch = page("batch");
    let _ = batch.update(Event::Toggle(DUSK));
    let _ = batch.update(Event::Toggle(NOON));
    let _ = batch.update(Event::ImportSelected);
    assert!(batch.draft.batch);
    pages.push(("batch details", batch));
    let mut batch = page("batch-review");
    let _ = batch.update(Event::Toggle(DUSK));
    let _ = batch.update(Event::Toggle(NOON));
    let _ = batch.update(Event::ImportSelected);
    let listing = batch.listing.clone().unwrap();
    let review = plan_review(&batch.paths, &listing, None, &batch.draft).unwrap();
    let _ = batch.update(Event::Planned(batch.generation, Ok(Box::new(review))));
    assert_eq!(batch.step, Step::Review);
    pages.push(("batch review", batch));

    let results = || {
        use crate::language::sweep::core_failure;
        vec![
            (
                "grand-theft-auto-iv-the-complete-edition".to_owned(),
                Ok(vec![core_failure().into()]),
            ),
            ("noon".to_owned(), Err(core_failure().into())),
        ]
    };
    let mut working = page("working");
    working.step = Step::Working;
    working.token = Some(Token::new());
    working.results = results();
    pages.push(("working", working));
    let mut finished = page("finished");
    finished.step = Step::Finished;
    finished.results = results();
    pages.push(("finished", finished));
    pages
}

#[test]
fn every_step_sits_inside_the_dialog_padding() {
    use crate::layout_probe::{bounds_at, probe, within};
    let root = tempdir().unwrap();
    let mut pages = staged_pages(root.path());
    // The smallest dialog the window allows, a small one, and the widest.
    for (width, height) in [(280.0, 240.0), (360.0, 280.0), (900.0, 720.0)] {
        let inset = iced::Rectangle::new(
            iced::Point::new(24.0, 24.0),
            iced::Size::new(width - 48.0, height - 48.0),
        );
        for (label, page) in &mut pages {
            // Back only asks to discard the draft from Sources.
            let prompts: &[bool] = if *label == "sources" {
                &[false, true]
            } else {
                &[false]
            };
            for &leave_prompt in prompts {
                page.leave_prompt = leave_prompt;
                let mut view = page.view_with_key_availability(Palette::DARK, width, false);
                let probe = probe(&mut view, iced::Size::new(width, height));
                let node = &probe.node;
                let spilled = probe.outside(inset);
                assert_eq!(probe.scrollables.len(), 1, "one scrolling region");
                assert!(
                    spilled.is_empty(),
                    "{label} at {width}x{height}, prompt {leave_prompt}: {spilled:?}"
                );
                let back = bounds_at(node, &[0, 0, if leave_prompt { 1 } else { 0 }, 0]);
                assert!(within(back, inset), "{label}: {back:?}");
            }
        }
    }
}

/// The discard prompt shares Back's slot ahead of the content, so showing and
/// dismissing it keeps the scroll offset, and it stays above Back in view.
#[test]
fn the_discard_prompt_keeps_the_scroll_offset_and_stays_in_view() {
    use crate::layout_probe::{bounds_at, lay_out, probe, relay_out, within};
    let root = tempdir().unwrap();
    let (_, mut page) = staged_pages(root.path())
        .into_iter()
        .find(|(label, _)| *label == "sources")
        .unwrap();
    let size = iced::Size::new(900.0, 200.0);
    let mut laid = lay_out(
        page.view_with_key_availability(Palette::DARK, size.width, false),
        size,
    );
    let over_body = iced::mouse::Cursor::Available(iced::Point::new(450.0, 100.0));
    let wheel = iced::Event::Mouse(iced::mouse::Event::WheelScrolled {
        delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
    });
    let _ = laid.event_at(&wheel, over_body);
    let scrolled = laid.offsets()[0];
    assert!(scrolled > 0.0, "the sources should scroll in {size:?}");
    for prompt in [true, false] {
        let tree = laid.into_tree();
        page.leave_prompt = prompt;
        laid = relay_out(
            page.view_with_key_availability(Palette::DARK, size.width, false),
            tree,
            size,
        );
        assert_eq!(
            laid.offsets(),
            [scrolled],
            "the offset should survive the prompt being {}",
            if prompt { "shown" } else { "dismissed" }
        );
    }
    drop(laid);

    page.leave_prompt = true;
    for (width, height) in [(280.0, 240.0), (900.0, 240.0), (900.0, 720.0)] {
        let inset = iced::Rectangle::new(
            iced::Point::new(24.0, 24.0),
            iced::Size::new(width - 48.0, height - 48.0),
        );
        let mut view = page.view_with_key_availability(Palette::DARK, width, false);
        let probe = probe(&mut view, iced::Size::new(width, height));
        let case = format!("{width}x{height}");
        let prompt = bounds_at(&probe.node, &[0, 0, 0]);
        let back = bounds_at(&probe.node, &[0, 0, 1]);
        assert!(within(prompt, inset), "{case}: {prompt:?}");
        assert!(within(back, inset), "{case}: {back:?}");
        assert!(
            prompt.y + prompt.height <= back.y + 0.01,
            "{case}: {prompt:?} should be above {back:?}"
        );
        for button in 0..2 {
            let bounds = bounds_at(&probe.node, &[0, 0, 0, 1, button]);
            assert!(within(bounds, inset), "{case}: {bounds:?}");
        }
        let (viewport, _) = probe.scrollables[0];
        assert!(
            viewport.y >= back.y + back.height - 0.01,
            "{case}: {viewport:?} should stay under {back:?}"
        );
    }
}

#[test]
fn a_short_dialog_keeps_the_actions_in_frame_and_the_grid_scrolling() {
    use crate::layout_probe::{bounds_at, probe, within};
    let root = tempdir().unwrap();
    let page = grid_page(root.path());
    for (width, height) in [(280.0, 240.0), (360.0, 200.0), (900.0, 240.0)] {
        let inset = iced::Rectangle::new(
            iced::Point::new(24.0, 24.0),
            iced::Size::new(width - 48.0, height - 48.0),
        );
        let mut view = page.view_with_key_availability(Palette::DARK, width, false);
        let probe = probe(&mut view, iced::Size::new(width, height));
        assert_eq!(probe.scrollables.len(), 1, "one scrolling region");
        let (viewport, content) = probe.scrollables[0];
        assert!(viewport.height > 0.0, "{width}x{height}: {viewport:?}");
        // The title and notes are the top of the scrolled content.
        assert!(
            (content.y - viewport.y).abs() < 0.01 && content.height > viewport.height,
            "{width}x{height}: {viewport:?} {content:?}"
        );
        let actions = bounds_at(&probe.node, &[0, 1, 1]);
        assert!(within(actions, inset), "{width}x{height}: {actions:?}");
        assert!(
            actions.y >= viewport.y + viewport.height - 0.01,
            "{width}x{height}: {actions:?} under {viewport:?}"
        );
    }
}

/// A registered environment, as an import leaves it before artwork. It
/// is made in a scratch root, so the page under test stays as staged.
fn registered() -> Arc<Registered> {
    let root = tempdir().unwrap();
    let mut source = grid_page(root.path());
    open_single(&mut source, DUSK);
    let listing = source.listing.clone().unwrap();
    let Review::Single { game, .. } =
        plan_review(&source.paths, &listing, Some(DUSK), &source.draft).unwrap()
    else {
        panic!("expected a single review");
    };
    let global = GlobalConfig::load(&source.paths).unwrap();
    Arc::new(
        apply_game(
            &source.paths,
            &global,
            &listing.source,
            &game,
            &Token::new(),
            |_| {},
        )
        .unwrap(),
    )
}

#[test]
fn short_dialogs_pin_every_steps_actions_below_the_scroll() {
    use crate::layout_probe::{bounds_at, probe, within};
    type Tweak = fn(&mut Page);
    const BUSY: &str = "Checking this game against the Heroic configuration...";
    // Each step in the states its footer can take: the plain pages from
    // `staged_pages`, then busy, retry, force stop, and registered ones.
    // The flag is whether the page has an action row to pin.
    let cases: [(&str, Tweak, bool); 12] = [
        ("single details", |_| {}, true),
        ("single review", |_| {}, true),
        ("batch details", |_| {}, true),
        ("batch review", |_| {}, true),
        ("working", |_| {}, true),
        ("finished", |_| {}, true),
        ("single details", |page| page.status = BUSY.into(), true),
        ("batch details", |page| page.status = BUSY.into(), true),
        ("single review", |page| page.status = BUSY.into(), true),
        ("batch review", |page| page.status = BUSY.into(), true),
        (
            "working",
            |page| {
                page.token.as_ref().unwrap().cancel();
                page.status = "Cancel requested...".into();
            },
            true,
        ),
        ("working", |page| page.token = None, false),
    ];
    let artwork_retry: Tweak = |page| {
        page.registered = Some(registered());
        page.error = Some("Artwork failed: the server said no.".to_owned().into());
        page.token = None;
    };
    let registered_done: Tweak = |page| page.registered = Some(registered());
    let extra: [(&str, Tweak, bool); 2] = [
        ("working", artwork_retry, true),
        ("finished", registered_done, true),
    ];
    let root = tempdir().unwrap();
    for (width, height) in [(280.0, 240.0), (360.0, 200.0), (900.0, 240.0)] {
        let inset = iced::Rectangle::new(
            iced::Point::new(24.0, 24.0),
            iced::Size::new(width - 48.0, height - 48.0),
        );
        for (case, (label, tweak, pinned)) in cases.iter().chain(&extra).enumerate() {
            let mut pages = staged_pages(&root.path().join(format!("{case}-{width}")));
            let (_, page) = pages
                .iter_mut()
                .find(|(name, _)| name == label)
                .expect("staged page");
            tweak(page);
            let mut view = page.view_with_key_availability(Palette::DARK, width, false);
            let probe = probe(&mut view, iced::Size::new(width, height));
            let what = format!("{label} #{case} at {width}x{height}");
            assert_eq!(probe.scrollables.len(), 1, "{what}: one scrolling region");
            let (viewport, _) = probe.scrollables[0];
            assert!(viewport.height > 0.0, "{what}: {viewport:?}");
            let spilled = probe.outside(inset);
            assert!(spilled.is_empty(), "{what}: {spilled:?}");
            if !pinned {
                continue;
            }
            let actions = bounds_at(&probe.node, &[0, 1, 1]);
            assert!(within(actions, inset), "{what}: {actions:?}");
            assert!(
                actions.y >= viewport.y + viewport.height - 0.01,
                "{what}: {actions:?} under {viewport:?}"
            );
        }
    }
}

#[test]
fn keyboard_focus_scrolls_a_row_into_view_below_the_header() {
    use crate::layout_probe::{bounds_at, lay_out};
    let root = tempdir().unwrap();
    let page = grid_page(root.path());
    let rows = page.listing.as_ref().unwrap().candidates.len();
    // One column, so each game is its own row.
    for height in [700.0, 300.0] {
        let view = page.view_with_key_availability(Palette::DARK, 280.0, false);
        let mut laid = lay_out(view, iced::Size::new(280.0, height));
        let viewport = bounds_at(&laid.node, &[0, 1, 0]);
        for row in [rows - 1, 2, 0, 3, 1] {
            laid.run(Box::new(measure(GRID_ID, row, rows)));
            let offset = laid.offsets()[0];
            let tile = bounds_at(&laid.node, &[0, 1, 0, 0, 0, 1, 0, row]);
            let top = tile.y - offset;
            let bottom = tile.y + tile.height - offset;
            if tile.height <= viewport.height {
                assert!(
                    top >= viewport.y - 0.5 && bottom <= viewport.y + viewport.height + 0.5,
                    "row {row} at {height}: {tile:?} offset {offset} in {viewport:?}"
                );
            } else {
                assert!(
                    (top - viewport.y).abs() < 0.5,
                    "row {row} at {height}: {tile:?} offset {offset} in {viewport:?}"
                );
            }
            if row == 0 && tile.y - viewport.y + tile.height <= viewport.height {
                assert_eq!(offset, 0.0, "the header shows with the first row");
            }
        }
    }
}

#[test]
fn choosing_a_source_dismisses_the_discard_prompt() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    page.step = Step::Sources;
    page.sources = vec![HeroicSource::from_config_dir_with_home(
        root.path().join("heroic"),
        root.path().to_owned(),
    )];
    page.source = Some(0);
    let _ = page.update(Event::Back);
    assert!(page.leave_prompt);
    let _ = page.update(Event::Source(0));
    assert_eq!(page.step, Step::Games);
    assert!(!page.leave_prompt);
}

#[test]
fn several_sources_sit_inside_the_dialog_padding() {
    use crate::layout_probe::probe;
    let root = tempdir().unwrap();
    let mut page = grid_page(&root.path().join("sources"));
    page.step = Step::Sources;
    let long = format!(
        "/home/someone/.var/app/com.heroicgameslauncher.hgl/{}/heroic",
        "a-very-long-directory-name/".repeat(8)
    );
    page.sources = vec![
        HeroicSource::from_config_dir_with_home(root.path().join("heroic"), root.path().to_owned()),
        HeroicSource::from_config_dir_with_home(PathBuf::from(long), root.path().to_owned()),
    ];
    for (width, height) in [(280.0, 240.0), (360.0, 280.0), (900.0, 720.0)] {
        let inset = iced::Rectangle::new(
            iced::Point::new(24.0, 24.0),
            iced::Size::new(width - 48.0, height - 48.0),
        );
        let mut view = page.view_with_key_availability(Palette::DARK, width, false);
        let probe = probe(&mut view, iced::Size::new(width, height));
        assert_eq!(probe.scrollables.len(), 1, "one scrolling region");
        let spilled = probe.outside(inset);
        assert!(spilled.is_empty(), "{width}x{height}: {spilled:?}");
    }
}

#[test]
fn mouse_back_and_reopening_show_no_ring_until_a_key() {
    let root = tempdir().unwrap();
    let none = keyboard::Modifiers::empty();
    let mut page = grid_page(root.path());
    let _ = page.key(&Key::Named(Named::ArrowRight), none, 900.0);
    let focus = page.grid.focus.unwrap();
    assert!(page.grid.focus_ring(focus));
    // Space chooses the focused game, and Import opens its details.
    let _ = page.key(&Key::Named(Named::Space), none, 900.0);
    open_details(&mut page, focus);
    let _ = page.update(Event::Back);
    assert_eq!(page.step, Step::Games);
    assert!(!page.grid.focus_ring(focus));
    let _ = page.key(&Key::Named(Named::ArrowRight), none, 900.0);
    assert!(page.grid.focus_ring(page.grid.focus.unwrap()));

    // Leaving from the grid closes the page, and Add opens a fresh one.
    let mut flow = super::super::Page::choose(page.paths.clone());
    let _ = flow.update(super::super::Event::Heroic, false);
    let super::super::Page::Heroic(reopened) = &mut flow else {
        panic!("expected the Heroic page");
    };
    reopened.step = Step::Games;
    reopened.listing = page.listing.clone();
    reopened.status.clear();
    let count = reopened.listing.as_ref().unwrap().candidates.len();
    assert!((0..count).all(|index| !reopened.grid.focus_ring(index)));
    let _ = flow.key(&Key::Named(Named::ArrowDown), none, 900.0);
    let super::super::Page::Heroic(reopened) = &flow else {
        unreachable!()
    };
    assert!(reopened.grid.focus_ring(reopened.grid.focus.unwrap()));
}

/// Prepares the chosen game the way the background task does.
fn open_details(page: &mut Page, index: usize) {
    let _ = page.update(Event::ImportSelected);
    let listing = page.listing.clone().unwrap();
    let prepared = prepare_game(
        &page.paths,
        &listing.source,
        listing.candidates[index].clone(),
    )
    .unwrap();
    let _ = page.update(Event::Prepared(page.generation, Ok(Box::new(prepared))));
    assert_eq!(page.step, Step::Details);
}

#[test]
fn toggling_and_select_all_skip_ineligible_games() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    assert!(
        page.ineligible(OLD)
            .unwrap()
            .contains("Already imported as ostrel")
    );
    let store = page.ineligible(STORE).unwrap();
    assert!(store.contains("sideloaded games"), "{store}");
    let shown = wineo_l10n::with_language("en-x-pseudo", || store.whole());
    assert!(!shown.contains("sideloaded"), "{shown}");
    let _ = page.update(Event::Toggle(OLD));
    let _ = page.update(Event::Toggle(STORE));
    assert!(page.grid.chosen.is_empty());
    let _ = page.update(Event::Toggle(DUSK));
    assert_eq!(chosen(&page), ["dusk"]);
    let _ = page.update(Event::Toggle(DUSK));
    assert!(page.grid.chosen.is_empty());
    let _ = page.update(Event::SelectAll);
    assert_eq!(chosen(&page), ["dawn", "dusk", "noon"]);
    let _ = page.update(Event::Toggle(DAWN));
    assert_eq!(chosen(&page), ["dusk", "noon"]);
    let _ = page.update(Event::SelectNone);
    assert!(page.grid.chosen.is_empty());
}

#[test]
fn importing_nothing_does_nothing() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    assert_eq!(import_label(0), "Import 0 games");
    assert_eq!(import_label(1), "Import 1 game");
    assert_eq!(import_label(3), "Import 3 games");
    let generation = page.generation;
    let _ = page.update(Event::ImportSelected);
    let _ = page.submit();
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.generation, generation);
    assert_eq!(page.selected, None);
}

#[test]
fn one_chosen_game_opens_the_single_review() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    assert_eq!(page.selected, Some(NOON));
    let listing = page.listing.clone().unwrap();
    let prepared = prepare_game(
        &page.paths,
        &listing.source,
        listing.candidates[NOON].clone(),
    )
    .unwrap();
    let _ = page.update(Event::Prepared(page.generation, Ok(Box::new(prepared))));
    assert_eq!(page.step, Step::Details);
    assert!(!page.draft.batch);
    assert_eq!(page.draft.name, "noon");
    let _ = page.back();
    assert_eq!(page.step, Step::Games);
    assert_eq!(chosen(&page), ["noon"]);
}

#[test]
fn several_chosen_games_plan_a_batch_of_only_those() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let _ = page.update(Event::Toggle(DUSK));
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    assert_eq!(page.step, Step::Details);
    assert!(page.draft.batch);
    assert_eq!(
        page.draft.games,
        BTreeSet::from(["dusk".to_owned(), "noon".to_owned()])
    );
    let listing = page.listing.clone().unwrap();
    let Review::Batch(library) = plan_review(&page.paths, &listing, None, &page.draft).unwrap()
    else {
        panic!("expected a batch review");
    };
    let mut ready: Vec<&str> = library
        .entries()
        .iter()
        .map(|entry| match entry {
            Entry::Ready(game) => heroic_id(game),
            _ => panic!("expected only ready games"),
        })
        .collect();
    ready.sort();
    assert_eq!(ready, ["dusk", "noon"]);

    page.review = Some(Review::Batch(library));
    page.step = Step::Review;
    let _ = page.back();
    assert_eq!(page.step, Step::Details);
    let _ = page.back();
    assert_eq!(page.step, Step::Games);
    assert_eq!(chosen(&page), ["dusk", "noon"]);
}

#[test]
fn a_finished_plan_opens_review_with_a_scroll_to_the_top() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    open_single(&mut page, NOON);
    let task = page.plan();
    assert_eq!(page.step, Step::Details);
    drop(task);
    let listing = page.listing.clone().unwrap();
    let review = plan_review(&page.paths, &listing, page.selected, &page.draft).unwrap();
    let task = page.update(Event::Planned(page.generation, Ok(Box::new(review))));
    assert_eq!(page.step, Step::Review);
    assert!(page.status.is_empty());
    assert_eq!(task.units(), 1);

    let stale = page.update(Event::Planned(
        page.generation.wrapping_sub(1),
        Err("old".to_owned().into()),
    ));
    assert_eq!(stale.units(), 0);
}

#[test]
fn import_status_reads_as_a_sentence() {
    assert_eq!(
        import_status("Subverse", None, None),
        "Importing Subverse..."
    );
    assert_eq!(
        import_status(
            "Subverse",
            Some((2, 5)),
            Some("copying prefix (1,234 of 2,151 files)")
        ),
        "(2 of 5) Importing Subverse: copying prefix (1,234 of 2,151 files)"
    );
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1000), "1,000");
    assert_eq!(grouped(1234567), "1,234,567");
}

/// A count and a size in a language with other separators, side by side.
#[test]
fn copy_progress_and_sizes_are_written_as_the_language_writes_them() {
    let start = Instant::now();
    let mut copy = CopyProgress::default();
    let started = import::ImportProgress::Started { entries: 2839 };
    let said = copy.record(&started, start).unwrap();
    let side_by_side = || {
        let size = crate::size::format_bytes(3 * 1024 * 1024 * 1024 / 2);
        format!("{}, {size}", said.whole())
    };
    let english = "copying prefix (0 of 2,839 files), 1.5 GiB";
    assert_eq!(side_by_side(), english);
    wineo_l10n::with_language("qaa", || {
        assert_eq!(side_by_side(), "Kopieren: 0 von 2.839 Dateien, 1,5 GiB");
    });
    assert_eq!(said.english(), "copying prefix (0 of 2,839 files)");
}

#[test]
fn copy_progress_counts_files_and_throttles() {
    let start = Instant::now();
    let copied = || import::ImportProgress::Copied {
        path: PathBuf::from("drive_c"),
    };
    let mut copy = CopyProgress::default();
    assert_eq!(
        copy.record(&import::ImportProgress::Checking { entries: 12000 }, start)
            .as_deref(),
        Some("checking prefix (12,000 files)")
    );
    assert_eq!(
        copy.record(&import::ImportProgress::Started { entries: 2151 }, start)
            .as_deref(),
        Some("copying prefix (0 of 2,151 files)")
    );
    assert_eq!(copy.record(&copied(), start), None);
    for _ in 0..1232 {
        copy.record(&copied(), start + Duration::from_millis(50));
    }
    assert_eq!(
        copy.record(&copied(), start + PROGRESS_INTERVAL).as_deref(),
        Some("copying prefix (1,234 of 2,151 files)")
    );
    for _ in 0..916 {
        copy.record(&copied(), start + PROGRESS_INTERVAL);
    }
    // The last file shows even inside the interval.
    assert_eq!(
        copy.record(&copied(), start + PROGRESS_INTERVAL).as_deref(),
        Some("copying prefix (2,151 of 2,151 files)")
    );
    assert_eq!(
        copy.record(
            &import::ImportProgress::Finished { entries: 2151 },
            start + PROGRESS_INTERVAL
        )
        .as_deref(),
        Some("finishing")
    );
}

#[test]
fn shared_prefix_shows_only_when_used_in_place() {
    let shared = [
        HeroicSharedPrefix {
            id: "a".to_owned(),
            title: "Alpha".to_owned(),
        },
        HeroicSharedPrefix {
            id: "b".to_owned(),
            title: "Bravo".to_owned(),
        },
    ];
    assert_eq!(shared_prefix_note(false, &shared), None);
    assert_eq!(shared_prefix_note(true, &[]), None);
    assert_eq!(
        shared_prefix_note(true, &shared).as_deref(),
        Some("Shares prefix with: Alpha, Bravo")
    );
}

#[test]
fn skip_reasons_read_as_sentences() {
    assert_eq!(
        skip_reason(&SkipReason::NameTaken("dusk".to_owned())),
        "the name dusk is taken"
    );
    assert_eq!(
        skip_reason(&SkipReason::NeedsRunner { proton: true }),
        "needs a Proton runner"
    );
    assert_eq!(
        skip_reason(&SkipReason::Blocked(
            wineo_core::text::Text::plain("its prefix doesn't exist".to_owned()).into()
        )),
        "its prefix doesn't exist"
    );
}

#[test]
fn review_warnings_show_anti_cheat_once_and_nothing_else() {
    assert!(review_warnings(&[Warning::Omitted(3), Warning::Dropped(1)]).is_empty());
    assert_eq!(
        review_warnings(&[
            Warning::Omitted(2),
            Warning::AntiCheatNotImported,
            Warning::NeedsAttention(Vec::new()),
        ]),
        ["Heroic-managed anti-cheat runtime is not imported"]
    );
}

#[test]
fn hook_review_labels_marker_and_display_paths_are_safe() {
    let review = SettingsReview {
        carried: vec![
            wineo_core::heroic::ReviewItem {
                field: "before hook".to_owned(),
                detail: wineo_core::text::Text::plain("/scripts/before\nreview 'game'.sh").into(),
            },
            wineo_core::heroic::ReviewItem {
                field: "after hook".to_owned(),
                detail: wineo_core::text::Text::plain("/scripts/after $game.sh").into(),
            },
        ],
        ..SettingsReview::default()
    };
    assert_eq!(
        hook_paths(&review),
        [
            (
                Hook::Before,
                "/scripts/before\\nreview 'game'.sh".to_owned()
            ),
            (Hook::After, "/scripts/after $game.sh".to_owned()),
        ]
    );
    assert_eq!(Hook::Before.line("/a"), "Before hook: /a");
    assert_eq!(Hook::After.line("/b"), "After hook: /b");
    assert_eq!(hook_marker(&review).as_deref(), Some("runs launch scripts"));
    assert_eq!(
        wineo_core::heroic::display_control_escaped("/scripts/a\r\u{1b} b.sh"),
        "/scripts/a\\r\\u{1b} b.sh"
    );
}

#[test]
fn art_progress_counts_the_current_listings_posters_after_the_delay() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    let ids: Vec<_> = listing
        .candidates
        .iter()
        .filter(|candidate| candidate.poster.is_some())
        .map(|candidate| candidate.id.clone())
        .collect();
    assert!(ids.len() >= 2);
    let total = ids.len();
    assert_eq!(
        page.grid.progress.pending_wakeup(),
        None,
        "idle owns no timer"
    );

    let _ = page.load_posters(&listing);
    let generation = page.grid.poster_generation;
    assert_eq!(page.grid.progress.shown(), None, "not before the delay");
    assert!(page.grid.progress.pending_wakeup().is_some());
    let _ = page.update(Event::ProgressDue(page.grid.progress.wakeup_generation()));
    assert_eq!(page.grid.progress.shown(), Some((0, total)));
    for width in [900.0, 360.0] {
        crate::layout_probe::layout(
            &mut page.view_with_key_availability(Palette::DARK, width, false),
            iced::Size::new(width, 600.0),
        );
    }

    // A failure counts like a success; a reply for an older listing counts
    // for nothing.
    let _ = page.update(Event::Poster(
        generation.wrapping_sub(1),
        ids[0].clone(),
        Err("late".into()),
    ));
    assert_eq!(page.grid.progress.shown(), Some((0, total)));
    let _ = page.update(Event::Poster(generation, ids[0].clone(), Err("bad".into())));
    assert_eq!(page.grid.progress.shown(), Some((1, total)));
    for id in &ids[1..] {
        let _ = page.update(Event::Poster(
            generation,
            id.clone(),
            Ok((
                image::Handle::from_rgba(1, 1, vec![1, 2, 3, 255]),
                Format::Png,
            )),
        ));
    }
    assert_eq!(page.grid.progress.shown(), None, "hidden at completion");
    assert_eq!(page.grid.progress.pending_wakeup(), None);
}

#[test]
fn art_progress_never_shows_when_the_posters_finish_before_the_delay() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    let _ = page.load_posters(&listing);
    let generation = page.grid.poster_generation;
    let late = page.grid.progress.wakeup_generation();
    for candidate in &listing.candidates {
        if candidate.poster.is_some() {
            let _ = page.update(Event::Poster(
                generation,
                candidate.id.clone(),
                Err("x".into()),
            ));
        }
    }
    assert_eq!(page.grid.progress.pending_wakeup(), None);
    let _ = page.update(Event::ProgressDue(late));
    assert_eq!(page.grid.progress.shown(), None);
}

#[test]
fn a_new_listing_drops_the_old_listings_progress() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    let _ = page.load_posters(&listing);
    let _ = page.update(Event::ProgressDue(page.grid.progress.wakeup_generation()));
    assert!(page.grid.progress.shown().is_some());
    let _ = page.list(listing.source.clone());
    assert_eq!(page.grid.progress.shown(), None);
    assert_eq!(page.grid.progress.pending_wakeup(), None);
}

/// Feeds the page each listed poster's decode, as the grid's workers would.
fn decode_posters(page: &mut Page) {
    let listing = page.listing.clone().unwrap();
    for candidate in &listing.candidates {
        if let Some(path) = &candidate.poster {
            let _ = page.update(Event::Poster(
                page.grid.poster_generation,
                candidate.id.clone(),
                artwork::preview_with_format(path, Kind::Grid),
            ));
        }
    }
}

/// Chooses only the game at `index` and opens its details.
fn open_single(page: &mut Page, index: usize) {
    let _ = page.update(Event::Toggle(index));
    let _ = page.update(Event::ImportSelected);
    let listing = page.listing.clone().unwrap();
    let prepared = prepare_game(
        &page.paths,
        &listing.source,
        listing.candidates[index].clone(),
    )
    .unwrap();
    let _ = page.update(Event::Prepared(page.generation, Ok(Box::new(prepared))));
    assert_eq!(page.step, Step::Details);
}

#[test]
fn missing_and_unreadable_posters_fall_back_to_the_title() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    assert!(listing.candidates[NOON].poster.is_none());
    decode_posters(&mut page);
    assert!(page.poster("dusk").is_some());
    assert!(page.poster("dawn").is_none());
    assert!(page.poster("noon").is_none());
    let posters = page.batch_posters();
    assert_eq!(posters.keys().collect::<Vec<_>>(), ["dusk"]);
    assert!(posters["dusk"].decoded);
    // A reply for an earlier listing is dropped.
    let dusk = listing.candidates[DUSK].poster.clone().unwrap();
    let _ = page.update(Event::Poster(
        page.grid.poster_generation.wrapping_sub(1),
        "noon".to_owned(),
        artwork::preview_with_format(&dusk, Kind::Grid),
    ));
    assert!(page.poster("noon").is_none());
}

#[test]
fn inspecting_a_game_waits_by_the_import_button_until_its_reply() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    let reply = Ok(Box::new(
        prepare_game(
            &page.paths,
            &listing.source,
            listing.candidates[NOON].clone(),
        )
        .unwrap(),
    ));
    assert!(!page.waiting());
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    assert!(page.waiting());
    assert!(page.status_by_action());
    let flow = crate::flow::Page::Heroic(Box::new(page));
    assert!(flow.spinning());
    let crate::flow::Page::Heroic(page) = flow else {
        unreachable!()
    };
    let mut page = *page;
    let _ = page.update(Event::Prepared(page.generation, reply));
    assert!(!page.waiting());
}

#[test]
fn a_late_inspection_cannot_open_details_for_an_old_selection() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    let paths = page.paths.clone();
    let prepared = || {
        Ok(Box::new(
            prepare_game(&paths, &listing.source, listing.candidates[NOON].clone()).unwrap(),
        ))
    };
    let reply = prepared();
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    let pending = page.generation;
    let _ = page.update(Event::Toggle(DUSK));
    let _ = page.update(Event::Prepared(pending, reply));
    assert_eq!(page.step, Step::Games);
    assert!(page.prepared.is_none());
    assert!(page.status.is_empty());

    let reply = prepared();
    let _ = page.update(Event::SelectNone);
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    let pending = page.generation;
    let _ = page.back();
    assert_eq!(page.step, Step::Sources);
    let _ = page.update(Event::Prepared(pending, reply));
    assert_eq!(page.step, Step::Sources);
    assert!(page.prepared.is_none());
}

#[test]
fn grid_keys_toggle_select_all_and_import() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let none = keyboard::Modifiers::empty();
    let key = |page: &mut Page, key: Key, modifiers| page.key(&key, modifiers, 900.0);
    assert!(key(&mut page, Key::Named(Named::ArrowRight), none).is_some());
    assert_eq!(page.grid.focus, Some(DUSK));
    assert!(key(&mut page, Key::Named(Named::Space), none).is_some());
    assert_eq!(chosen(&page), ["dusk"]);
    let _ = key(&mut page, Key::Named(Named::ArrowRight), none);
    let _ = key(&mut page, Key::Named(Named::ArrowRight), none);
    let _ = key(&mut page, Key::Named(Named::ArrowRight), none);
    assert_eq!(page.grid.focus, Some(OLD));
    let _ = key(&mut page, Key::Named(Named::Space), none);
    assert_eq!(chosen(&page), ["dusk"]);
    let _ = key(
        &mut page,
        Key::Character("a".into()),
        keyboard::Modifiers::COMMAND,
    );
    assert_eq!(chosen(&page), ["dawn", "dusk", "noon"]);
    // Other keys, like Escape for Back, are left to the flow.
    assert!(key(&mut page, Key::Named(Named::Escape), none).is_none());
    assert!(key(&mut page, Key::Named(Named::Enter), none).is_some());
    assert_eq!(page.step, Step::Details);
    assert!(page.draft.batch);
    assert!(key(&mut page, Key::Named(Named::Space), none).is_none());
}

#[test]
fn the_primary_key_with_enter_is_left_to_the_flows_submit_on_the_grid() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let step = page.step;
    assert!(
        page.key(
            &Key::Named(Named::Enter),
            keyboard::Modifiers::COMMAND,
            900.0
        )
        .is_none()
    );
    assert_eq!(page.step, step);
}

#[test]
fn a_heroic_poster_is_prefilled_and_stored_as_grid_art() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let heroic = root.path().join("heroic");
    let before = tree(&heroic);
    decode_posters(&mut page);
    open_single(&mut page, DUSK);
    assert_eq!(page.art.prefilled(Kind::Grid), Some("heroic-dusk.png"));
    let listing = page.listing.clone().unwrap();
    let Review::Single { game, .. } =
        plan_review(&page.paths, &listing, Some(DUSK), &page.draft).unwrap()
    else {
        panic!("expected a single review");
    };
    let paths = page.paths.clone();
    let global = GlobalConfig::load(&paths).unwrap();
    let registered = apply_game(
        &paths,
        &global,
        &listing.source,
        &game,
        &Token::new(),
        |_| {},
    )
    .unwrap();
    let name = registered.environment.name.as_str();
    page.art
        .apply(&paths, name, registered.identity)
        .art
        .unwrap();
    let config = wineo_core::art::ArtConfig::load(&paths.art_dir(name)).unwrap();
    assert_eq!(
        config.kinds[&Kind::Grid].source,
        wineo_core::art::Source::Manual("heroic-dusk.png".to_owned())
    );
    assert_eq!(
        fs::read(paths.art_dir(name).join("grid.png")).unwrap(),
        fs::read(listing.candidates[DUSK].poster.as_ref().unwrap()).unwrap()
    );
    assert_eq!(tree(&heroic), before);
}

#[test]
fn a_corrupt_poster_is_neither_prefilled_nor_stored() {
    const FETCHED: &[u8] = b"\xff\xd8\xff\xe0 fetched";
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    decode_posters(&mut page);
    open_single(&mut page, DAWN);
    assert_eq!(page.art.prefilled(Kind::Grid), None);
    // A batch skips posters that failed to decode.
    assert!(!page.batch_posters().contains_key("dawn"));
    let paths = page.paths.clone();
    wineo_core::environment::Environment::create_native(
        &paths,
        &GlobalConfig::default(),
        "dawn",
        None,
        false,
        |_| {},
    )
    .unwrap();
    assert_eq!(
        store_heroic_poster(&paths, "dawn", "dawn", None, None),
        None
    );
    let art = artwork::Draft::with_fetched(
        Kind::Grid,
        7,
        wineo_core::art::Downloaded {
            asset: 42,
            bytes: FETCHED.to_vec(),
            format: wineo_core::art::Format::Jpeg,
        },
    );
    art.apply(&paths, "dawn", None).art.unwrap();
    let config = wineo_core::art::ArtConfig::load(&paths.art_dir("dawn")).unwrap();
    assert_eq!(
        config.kinds[&Kind::Grid].source,
        wineo_core::art::Source::SteamGridDb(42)
    );
}

#[test]
fn a_poster_that_decodes_after_details_open_is_prefilled_then() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    open_single(&mut page, DUSK);
    assert_eq!(page.art.prefilled(Kind::Grid), None);
    decode_posters(&mut page);
    assert_eq!(page.art.prefilled(Kind::Grid), Some("heroic-dusk.png"));
}

#[test]
fn a_removed_poster_is_not_prefilled_again() {
    let clear = |page: &mut Page| {
        let _ = page.update(Event::Art(
            page.art_generation,
            artwork::Event::Clear(Kind::Grid),
        ));
    };
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    decode_posters(&mut page);
    open_single(&mut page, DUSK);
    assert_eq!(page.art.prefilled(Kind::Grid), Some("heroic-dusk.png"));
    clear(&mut page);
    decode_posters(&mut page);
    assert_eq!(page.art.prefilled(Kind::Grid), None);

    // Removing it before the poster decodes counts too.
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    open_single(&mut page, DUSK);
    clear(&mut page);
    decode_posters(&mut page);
    assert_eq!(page.art.prefilled(Kind::Grid), None);
}

#[test]
fn a_batch_decodes_posters_the_grid_had_not_yet() {
    let root = tempdir().unwrap();
    let page = grid_page(root.path());
    let posters = page.batch_posters();
    assert!(!posters["dusk"].decoded);
    assert!(!posters["dawn"].decoded);
    let paths = page.paths.clone();
    for name in ["dusk", "dawn"] {
        wineo_core::environment::Environment::create_native(
            &paths,
            &GlobalConfig::default(),
            name,
            None,
            false,
            |_| {},
        )
        .unwrap();
        assert_eq!(
            store_heroic_poster(&paths, name, name, posters.get(name), None),
            None
        );
    }
    let config = wineo_core::art::ArtConfig::load(&paths.art_dir("dusk")).unwrap();
    assert_eq!(
        config.kinds[&Kind::Grid].source,
        wineo_core::art::Source::Manual("heroic-dusk.png".to_owned())
    );
    assert!(
        !paths
            .art_dir("dawn")
            .join(wineo_core::art::ART_FILE)
            .exists()
    );
}

fn replace_environment(paths: &Paths, name: &str) {
    wineo_core::test_support::replace_environment(paths, name).unwrap();
}

#[test]
fn a_batch_poster_is_stored_only_in_the_environment_it_was_registered_as() {
    for replaced in [false, true] {
        let root = tempdir().unwrap();
        let page = grid_page(root.path());
        let posters = page.batch_posters();
        let paths = page.paths.clone();
        let name = "dusk";
        wineo_core::environment::Environment::create_native(
            &paths,
            &GlobalConfig::default(),
            name,
            None,
            false,
            |_| {},
        )
        .unwrap();
        let identity = EnvironmentIdentity::acquire_existing(&paths, name).unwrap();
        if replaced {
            replace_environment(&paths, name);
        }
        let note =
            super::work::store_heroic_poster_for(&paths, name, name, posters.get(name), identity);
        let grid = paths.art_dir(name).join("grid.png");
        if replaced {
            assert_eq!(
                note.as_deref(),
                Some("`dusk` was replaced. Artwork wasn't stored.")
            );
            assert!(!grid.exists());
        } else {
            assert_eq!(note, None);
            assert!(grid.exists());
        }
    }
}

#[test]
fn a_batch_import_only_gives_an_old_environment_an_id_when_it_has_a_poster() {
    let root = tempdir().unwrap();
    let page = grid_page(root.path());
    let posters = page.batch_posters();
    let paths = page.paths.clone();
    let name = "dusk";
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "schema_version = 1\nkind = 'native'\n").unwrap();
    assert_eq!(
        super::work::store_heroic_poster(&paths, name, name, None, None),
        None
    );
    assert!(!paths.library_file().exists());
    assert_eq!(
        super::work::store_heroic_poster(&paths, name, name, posters.get(name), None),
        None
    );
    assert!(paths.art_dir(name).join("grid.png").exists());
    assert!(
        wineo_core::library::load(&paths).environments[name]
            .id
            .is_some()
    );
}

fn fake_proton(dir: &std::path::Path) {
    for program in ["proton", "files/bin/wine", "files/bin/wineserver"] {
        let file = dir.join(program);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        write_script(&file, "#!/bin/sh\nexit 0\n");
    }
}

/// Windows games Heroic runs on its own builds, in the config folder
/// wineo's scan looks at: Dusk on GE-Proton-latest, with its details
/// open, and Dawn on GE-Proton11-1. Noon is a native game.
fn windows_details(root: &std::path::Path) -> Page {
    let heroic = root.join(".config/heroic");
    for dir in ["sideload_apps", "GamesConfig", "store"] {
        fs::create_dir_all(heroic.join(dir)).unwrap();
    }
    let proton = heroic.join("tools/proton/GE-Proton-latest");
    fake_proton(&proton);
    let dawn_proton = heroic.join("tools/proton/GE-Proton11-1");
    fake_proton(&dawn_proton);
    let native = root.join("games/noon");
    fs::create_dir_all(native.parent().unwrap()).unwrap();
    write_script(&native, "#!/bin/sh\n");
    let prefix = root.join("prefix");
    fs::create_dir_all(prefix.join("pfx/drive_c")).unwrap();
    fs::write(
        prefix.join("pfx/system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    fs::write(
        heroic.join("config.json"),
        format!(
            r#"{{"defaultSettings":{{"winePrefix":"{}","wineVersion":{{"type":"proton","name":"GE-Proton-latest","bin":"{}"}}}}}}"#,
            prefix.display(),
            proton.join("proton").display()
        ),
    )
    .unwrap();
    fs::write(
        heroic.join("sideload_apps/library.json"),
        format!(
            r#"{{"games":[{{"app_name":"dusk","title":"Dusk","runner":"sideload","install":{{"platform":"Windows","executable":"{exe}"}}}},{{"app_name":"dawn","title":"Dawn","runner":"sideload","install":{{"platform":"Windows","executable":"{exe}"}}}},{{"app_name":"noon","title":"Noon","runner":"sideload","install":{{"platform":"linux","executable":"{native}"}}}}]}}"#,
            exe = prefix.join("pfx/drive_c/game.exe").display(),
            native = native.display()
        ),
    )
    .unwrap();
    fs::write(heroic.join("GamesConfig/noon.json"), r#"{"noon":{}}"#).unwrap();
    fs::write(heroic.join("GamesConfig/dusk.json"), r#"{"dusk":{}}"#).unwrap();
    fs::write(
        heroic.join("GamesConfig/dawn.json"),
        format!(
            r#"{{"dawn":{{"wineVersion":{{"type":"proton","name":"GE-Proton11-1","bin":"{}"}}}}}}"#,
            dawn_proton.join("proton").display()
        ),
    )
    .unwrap();
    let paths = paths(root);
    let source = HeroicSource::from_config_dir_with_home(heroic, root.to_owned());
    let global = GlobalConfig::load(&paths).unwrap();
    let listing = heroic_import::listing(&paths, &global, &source).unwrap();
    assert_eq!(listing.candidates[0].kind, HeroicGameKind::Windows);
    let (mut page, _) = Page::new(paths);
    page.step = Step::Games;
    page.status.clear();
    page.listing = Some(listing);
    open_single(&mut page, 0);
    page
}

fn answer_single(page: &mut Page) {
    let _ = page.update(Event::Offer(true));
    assert!(page.answering);
    let listing = page.listing.clone().unwrap();
    let candidate = page.prepared.as_ref().unwrap().candidate.clone();
    let answered = runner_label::answer(&page.paths, true)
        .and_then(|()| refresh(&page.paths, Some((listing.source, candidate))));
    let _ = page.update(Event::Offered(
        page.offer_sequence,
        page.details_session,
        answered,
    ));
    assert!(!page.answering);
    assert!(!page.offer_shown());
}

// Core looks for other launchers' builds only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn an_answer_for_one_game_does_not_change_the_next_games_runner() {
    let root = tempdir().unwrap();
    let mut page = windows_details(root.path());
    let dusk = page.prepared.as_ref().unwrap().candidate.clone();
    let _ = page.update(Event::Offer(true));
    let sequence = page.offer_sequence;
    let session = page.details_session;

    // Back to the grid and on to Dawn before Dusk's answer comes back.
    let _ = page.back();
    assert_eq!(page.step, Step::Games);
    let _ = page.update(Event::Toggle(0));
    open_single(&mut page, 1);
    assert_eq!(page.prepared.as_ref().unwrap().candidate.id, "dawn");
    assert!(page.draft.runner.is_empty());

    let listing = page.listing.clone().unwrap();
    let answered = runner_label::answer(&page.paths, true)
        .and_then(|()| refresh(&page.paths, Some((listing.source.clone(), dusk))));
    let _ = page.update(Event::Offered(sequence, session, answered));
    assert!(!page.answering);
    assert!(page.draft.runner.is_empty());
    assert!(!matches!(
        page.prepared.as_ref().unwrap().suggested,
        Some(RunnerSuggestion::Use(_))
    ));
    // Dawn's own choices are read instead.
    assert_ne!(page.offer_sequence, sequence);
    let dawn = page.prepared.as_ref().unwrap().candidate.clone();
    let relisted = refresh(&page.paths, Some((listing.source, dawn)));
    let _ = page.update(Event::Offered(
        page.offer_sequence,
        page.details_session,
        relisted,
    ));
    assert_eq!(page.draft.runner, "GE-Proton11-1");
    assert!(!page.offer_shown());
    assert_eq!(
        GlobalConfig::load(&page.paths).unwrap().external_runners,
        Some(true)
    );
}

#[test]
fn an_answer_landing_on_a_native_game_reads_no_runner_choices() {
    let root = tempdir().unwrap();
    let mut page = windows_details(root.path());
    let dusk = page.prepared.as_ref().unwrap().candidate.clone();
    let _ = page.update(Event::Offer(true));
    let sequence = page.offer_sequence;
    let session = page.details_session;

    let _ = page.back();
    let _ = page.update(Event::Toggle(0));
    open_single(&mut page, 2);
    assert_eq!(
        page.prepared.as_ref().unwrap().candidate.kind,
        HeroicGameKind::Native
    );

    let listing = page.listing.clone().unwrap();
    let answered = runner_label::answer(&page.paths, true)
        .and_then(|()| refresh(&page.paths, Some((listing.source, dusk))));
    let _ = page.update(Event::Offered(sequence, session, answered));
    // No replacement read starts, so nothing inspects Wine settings.
    assert_eq!(page.offer_sequence, sequence);
    assert!(!page.answering);
    assert!(page.error.is_none());
    assert!(!page.prepared.as_ref().unwrap().offer);
    assert_eq!(page.step, Step::Details);
}

// Core looks for other launchers' builds only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn answering_yes_uses_heroics_build_in_place_for_a_single_game() {
    let root = tempdir().unwrap();
    let mut page = windows_details(root.path());
    assert!(page.offer_shown());
    assert!(matches!(
        page.prepared.as_ref().unwrap().suggested,
        Some(RunnerSuggestion::Copy(_))
    ));
    answer_single(&mut page);
    assert!(matches!(
        &page.prepared.as_ref().unwrap().suggested,
        Some(RunnerSuggestion::Use(name)) if name == "GE-Proton-latest"
    ));
    assert_eq!(page.draft.runner, "GE-Proton-latest");
    let listing = page.listing.clone().unwrap();
    let review = plan_review(&page.paths, &listing, page.selected, &page.draft).unwrap();
    let Review::Single { runner_line, .. } = review else {
        panic!("expected a single review");
    };
    assert_eq!(
        runner_line.as_deref(),
        Some("Runner: GE-Proton-latest (Heroic)")
    );
}

#[test]
fn answering_keeps_a_runner_the_person_chose_for_a_single_game() {
    let root = tempdir().unwrap();
    let mut page = windows_details(root.path());
    let _ = page.update(Event::Runner("my-proton".to_owned()));
    answer_single(&mut page);
    assert_eq!(page.draft.runner, "my-proton");
}

// Core looks for other launchers' builds only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn answering_keeps_a_picked_batch_runner_even_when_it_was_the_default() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    fake_proton(&page.paths.default_runner_root().join("GE-Proton9-1"));
    crate::runner_label::fake_steam_build(root.path(), "GE-Proton11-3");
    let _ = page.update(Event::Toggle(DUSK));
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    let _ = page.update(Event::BatchPrepared(
        page.generation,
        batch_options(&page.paths),
    ));
    assert_eq!(page.draft.runner, "GE-Proton9-1");
    let _ = page.update(Event::Runner("GE-Proton9-1".to_owned()));
    let _ = page.update(Event::Offer(true));
    let paths = page.paths.clone();
    let answered = runner_label::answer(&paths, true).and_then(|()| refresh(&paths, None));
    let Ok(Refreshed::Batch(options)) = &answered else {
        panic!("expected batch options");
    };
    assert_eq!(options.runner, "GE-Proton11-3");
    let _ = page.update(Event::Offered(
        page.offer_sequence,
        page.details_session,
        answered,
    ));
    assert_eq!(page.draft.runner, "GE-Proton9-1");
}

#[test]
fn a_late_answer_leaves_an_open_review_alone() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let _ = page.update(Event::Toggle(DUSK));
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    let _ = page.update(Event::BatchPrepared(
        page.generation,
        batch_options(&page.paths),
    ));
    let _ = page.update(Event::Offer(true));
    // The answer is still saving, so a second click does nothing.
    let sequence = page.offer_sequence;
    let _ = page.update(Event::Offer(false));
    assert_eq!(page.offer_sequence, sequence);

    let _ = page.update(Event::Plan);
    let listing = page.listing.clone().unwrap();
    let review = plan_review(&page.paths, &listing, None, &page.draft).map(Box::new);
    let _ = page.update(Event::Planned(page.generation, review));
    assert_eq!(page.step, Step::Review);
    let paths = page.paths.clone();
    let answered = runner_label::answer(&paths, true).and_then(|()| refresh(&paths, None));
    let _ = page.update(Event::Offered(sequence, page.details_session, answered));
    assert_eq!(page.step, Step::Review);
    assert!(page.review.is_some());
    assert!(!page.answering);
}

// Core looks for other launchers' builds only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn the_runner_step_asks_once_and_answering_relists_in_place() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    crate::runner_label::fake_steam_build(root.path(), "GE-Proton11-3");
    let _ = page.update(Event::Toggle(DUSK));
    let _ = page.update(Event::Toggle(NOON));
    let _ = page.update(Event::ImportSelected);
    let _ = page.update(Event::BatchPrepared(
        page.generation,
        batch_options(&page.paths),
    ));
    assert!(page.offer_shown());
    assert!(page.batch_options.as_ref().unwrap().runners.is_empty());
    assert!(page.draft.runner.is_empty());

    let _ = page.update(Event::Offer(true));
    let paths = page.paths.clone();
    let answered = runner_label::answer(&paths, true).and_then(|()| refresh(&paths, None));
    let _ = page.update(Event::Offered(
        page.offer_sequence,
        page.details_session,
        answered,
    ));
    assert_eq!(
        GlobalConfig::load(&paths).unwrap().external_runners,
        Some(true)
    );
    assert!(!page.offer_shown());
    assert_eq!(page.step, Step::Details);
    assert_eq!(
        page.batch_options
            .as_ref()
            .unwrap()
            .runners
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        ["GE-Proton11-3 (Steam)"]
    );
    assert_eq!(page.draft.runner, "GE-Proton11-3");
}

// Core looks for other launchers' builds only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn the_review_names_the_launcher_of_a_build_used_in_place() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    crate::runner_label::fake_steam_build(root.path(), "GE-Proton11-3");
    wineo_core::settings::set_external_runners(&paths, true).unwrap();
    let global = GlobalConfig::load(&paths).unwrap();
    let runner = Runners::new(&paths, &global)
        .unwrap()
        .resolve("GE-Proton11-3")
        .unwrap();
    assert_eq!(
        runner_line(&paths, &runner),
        "Runner: GE-Proton11-3 (Steam)"
    );
}

/// The app on the Heroic page before discovery answers, and the page's
/// generation for its reply.
fn discovering(root: &std::path::Path) -> (crate::App, u64) {
    let mut app = crate::tests::app();
    let (page, _) = Page::new(paths(root));
    let generation = page.generation;
    app.flow = Some(crate::flow::Page::Heroic(Box::new(page)));
    (app, generation)
}

fn found(root: &std::path::Path) -> Vec<HeroicSource> {
    ["heroic", "flatpak-heroic"]
        .iter()
        .map(|dir| HeroicSource::from_config_dir_with_home(root.join(dir), root.to_owned()))
        .collect()
}

fn sources_loaded(
    app: &mut crate::App,
    generation: u64,
    sources: Vec<HeroicSource>,
) -> iced::Task<crate::Message> {
    app.update(crate::Message::Flow(
        app.flow_generation,
        crate::flow::Event::HeroicMessage(Box::new(Event::SourcesLoaded(generation, Ok(sources)))),
    ))
}

#[test]
fn sources_that_arrive_with_nothing_focused_take_focus_and_the_arrows_walk_them() {
    let root = tempdir().unwrap();
    let (mut app, generation) = discovering(root.path());
    let sources = found(root.path());
    let ids: Vec<String> = sources.iter().map(source_id).collect();
    let task = sources_loaded(&mut app, generation, sources);
    let mut laid = crate::focus_button::landed(&app, task);
    assert_eq!(laid.focused(), [iced::widget::Id::from(ids[0].clone())]);
    crate::focus_button::walk_rows(&mut laid, &ids);
}

#[test]
fn no_sources_focus_no_row() {
    let root = tempdir().unwrap();
    let (mut app, generation) = discovering(root.path());
    let task = sources_loaded(&mut app, generation, Vec::new());
    let mut laid = crate::focus_button::landed(&app, task);
    assert!(laid.focused().is_empty());
}

type Tree = iced::advanced::widget::Tree;

/// The Sources page with `sources` loaded and its first row focused, as the
/// widget state that leaves.
fn sources_page(root: &std::path::Path, sources: Vec<HeroicSource>) -> (crate::App, Tree) {
    let (mut app, generation) = discovering(root);
    let task = sources_loaded(&mut app, generation, sources);
    let tree = crate::focus_button::landed(&app, task).into_tree();
    (app, tree)
}

/// Runs `edit` on the laid out window, and returns the widget state after.
fn with_window(
    app: &crate::App,
    tree: Tree,
    edit: impl FnOnce(&mut crate::layout_probe::Laid<'_, crate::Message>),
) -> Tree {
    let mut laid = crate::layout_probe::relay_out(app.view(), tree, iced::Size::new(1200.0, 800.0));
    edit(&mut laid);
    laid.into_tree()
}

fn unfocus(app: &crate::App, tree: Tree) -> Tree {
    with_window(app, tree, |laid| {
        laid.run(Box::new(
            iced::advanced::widget::operation::focusable::unfocus::<()>(),
        ));
        assert!(laid.focused().is_empty());
    })
}

fn type_path(app: &mut crate::App, path: &std::path::Path) {
    let _ = app.update(crate::Message::Flow(
        app.flow_generation,
        crate::flow::Event::HeroicMessage(Box::new(Event::SourcePath(path.display().to_string()))),
    ));
}

/// Presses Ctrl+Enter on the window as the app's keys do, then runs what
/// that starts and hands the app what it sends.
fn ctrl_enter(app: &mut crate::App, tree: Tree) {
    use crate::focus_button::press_key;
    use iced::keyboard::{Key, Modifiers};
    let size = iced::Size::new(1200.0, 800.0);
    let key = Key::Named(Named::Enter);
    let mut laid = crate::layout_probe::relay_out(app.view(), tree, size);
    let (published, status) = press_key(&mut laid, key.clone(), Modifiers::COMMAND);
    let mut tree = laid.into_tree();
    for message in published {
        let _ = app.update(message);
    }
    let task = app.update(crate::Message::Key(key, Modifiers::COMMAND, status));
    // Opening a folder that isn't listed answers after a disk check, so what
    // the task sends can start a task of its own. Two rounds reach it.
    let mut task = task;
    for _ in 0..2 {
        let mut laid = crate::layout_probe::relay_out(app.view(), tree, size);
        let sent = crate::more_menu::tests::drive(&mut laid, task);
        tree = laid.into_tree();
        task = iced::Task::batch(sent.into_iter().map(|message| app.update(message)));
    }
}

fn heroic_page(app: &crate::App) -> &Page {
    match &app.flow {
        Some(crate::flow::Page::Heroic(page)) => page,
        _ => panic!("expected the Heroic page"),
    }
}

#[test]
fn ctrl_enter_opens_the_focused_source_of_several() {
    let root = tempdir().unwrap();
    let (mut app, tree) = sources_page(root.path(), found(root.path()));
    let second = source_id(&found(root.path())[1]);
    let tree = with_window(&app, tree, |laid| {
        crate::focus_button::press(laid, Named::ArrowDown, keyboard::Modifiers::empty());
        assert_eq!(laid.focused(), [iced::widget::Id::from(second)]);
    });
    ctrl_enter(&mut app, tree);
    let page = heroic_page(&app);
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(1));
}

#[test]
fn ctrl_enter_opens_the_focused_source_over_a_typed_path() {
    let root = tempdir().unwrap();
    let (mut app, tree) = sources_page(root.path(), found(root.path()));
    type_path(&mut app, &root.path().join("typed"));
    ctrl_enter(&mut app, tree);
    let page = heroic_page(&app);
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(0));
    assert_eq!(page.sources.len(), 2, "the typed path was not opened");
}

#[test]
fn ctrl_enter_with_no_row_focused_opens_the_typed_path() {
    let root = tempdir().unwrap();
    let (mut app, tree) = sources_page(root.path(), found(root.path()));
    let tree = unfocus(&app, tree);
    let typed = root.path().join("typed");
    type_path(&mut app, &typed);
    ctrl_enter(&mut app, tree);
    let page = heroic_page(&app);
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.sources.len(), 3);
    assert_eq!(page.source, Some(2));
    assert_eq!(page.sources[2].config_dir(), typed);
}

#[test]
fn ctrl_enter_with_no_row_focused_opens_the_only_source() {
    let root = tempdir().unwrap();
    let mut sources = found(root.path());
    sources.truncate(1);
    let (mut app, tree) = sources_page(root.path(), sources);
    let tree = unfocus(&app, tree);
    ctrl_enter(&mut app, tree);
    let page = heroic_page(&app);
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(0));
}

#[test]
fn ctrl_enter_with_no_row_focused_opens_none_of_several_sources() {
    let root = tempdir().unwrap();
    let (mut app, tree) = sources_page(root.path(), found(root.path()));
    let tree = unfocus(&app, tree);
    ctrl_enter(&mut app, tree);
    let page = heroic_page(&app);
    assert_eq!(page.step, Step::Sources);
    assert_eq!(page.source, None);
}

#[test]
fn ctrl_enter_with_the_discard_prompt_open_opens_nothing() {
    let root = tempdir().unwrap();
    let (mut app, tree) = sources_page(root.path(), found(root.path()));
    let Some(crate::flow::Page::Heroic(page)) = &mut app.flow else {
        unreachable!("sources_page opens the Heroic page");
    };
    // Back asks to discard only once a source has been chosen.
    page.source = Some(1);
    let _ = app.update(crate::Message::Flow(
        app.flow_generation,
        crate::flow::Event::Back,
    ));
    assert!(heroic_page(&app).leave_prompt);
    ctrl_enter(&mut app, tree);
    let page = heroic_page(&app);
    assert_eq!(page.step, Step::Sources);
    assert!(page.leave_prompt, "the prompt stays up");
    assert_eq!(page.source, Some(1));
}

#[test]
fn a_late_source_answer_after_leaving_sources_does_nothing() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    page.sources = found(root.path());
    let _ = page.update(Event::Source(1));
    let _ = page.update(Event::SourcePath(
        root.path().join("typed").display().to_string(),
    ));
    let _ = page.update(Event::OpenSourcePath);
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, None);
    assert_eq!(page.sources.len(), 2, "the typed path was not opened");
    assert!(page.listing.is_some(), "the games were not read again");
}

/// The Sources page with the discovered `found` sources listed.
fn listed_sources(root: &std::path::Path) -> Page {
    let (mut page, _) = Page::new(paths(root));
    page.step = Step::Sources;
    page.sources = found(root);
    page.status.clear();
    page
}

#[test]
fn a_typed_folder_that_is_already_listed_opens_its_row() {
    let root = tempdir().unwrap();
    for typed in [
        root.path().join("flatpak-heroic").display().to_string(),
        format!("{}/", root.path().join("flatpak-heroic").display()),
    ] {
        let mut page = listed_sources(root.path());
        let _ = page.update(Event::SourcePath(typed.clone()));
        let _ = page.update(Event::OpenSourcePath);
        assert_eq!(page.step, Step::Games, "{typed}");
        assert_eq!(page.source, Some(1), "{typed}");
        assert_eq!(page.sources.len(), 2, "{typed}");
    }
}

#[test]
fn a_picked_folder_that_is_already_listed_opens_its_row() {
    let root = tempdir().unwrap();
    let mut page = listed_sources(root.path());
    let _ = page.update(Event::PickedSource(
        page.picker_sequence,
        Ok(Some(root.path().join("heroic"))),
    ));
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(0));
    assert_eq!(page.sources.len(), 2);
}

/// Runs `task` to its end on the blocking pool as the runtime would, and
/// returns what it sent.
fn sent(task: iced::Task<Event>) -> Vec<Event> {
    use iced::futures::StreamExt;
    let Some(mut stream) = iced_runtime::task::into_stream(task) else {
        return Vec::new();
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut events = Vec::new();
    runtime.block_on(async {
        while let Ok(Some(action)) =
            tokio::time::timeout(Duration::from_secs(5), stream.next()).await
        {
            if let iced_runtime::Action::Output(event) = action {
                events.push(event);
            }
        }
    });
    events
}

/// Opens the typed `path` and hands the page what the task sends back.
fn open_typed(page: &mut Page, path: &std::path::Path) -> Vec<Event> {
    let _ = page.update(Event::SourcePath(path.display().to_string()));
    let events = sent(page.update(Event::OpenSourcePath));
    for event in events.clone() {
        let _ = page.update(event);
    }
    events
}

fn resolved(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::FolderResolved(..)))
}

#[test]
fn a_symlink_to_a_listed_folder_opens_its_row() {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("heroic")).unwrap();
    std::os::unix::fs::symlink(root.path().join("heroic"), root.path().join("link")).unwrap();
    let mut page = listed_sources(root.path());
    let _ = page.update(Event::SourcePath(
        root.path().join("link").display().to_string(),
    ));
    let task = page.update(Event::OpenSourcePath);
    assert_eq!(page.step, Step::Sources, "it waits for the disk check");
    for event in sent(task) {
        let _ = page.update(event);
    }
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(0));
    assert_eq!(page.sources.len(), 2);
}

#[test]
fn a_dotdot_path_to_a_listed_folder_opens_its_row() {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("heroic")).unwrap();
    fs::create_dir(root.path().join("flatpak-heroic")).unwrap();
    let mut page = listed_sources(root.path());
    open_typed(
        &mut page,
        &root.path().join("flatpak-heroic").join("..").join("heroic"),
    );
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(0));
    assert_eq!(page.sources.len(), 2);
}

#[test]
fn a_home_relative_path_to_a_listed_folder_opens_its_row() {
    let root = tempdir().unwrap();
    let mut page = listed_sources(root.path());
    let _ = page.update(Event::SourcePath("~/flatpak-heroic".to_owned()));
    let task = page.update(Event::OpenSourcePath);
    // The folders don't exist, so only a spelling match can open it.
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(1));
    assert_eq!(page.sources.len(), 2);
    assert!(!resolved(&sent(task)));
}

#[test]
fn a_matching_spelling_opens_without_the_disk_check() {
    let root = tempdir().unwrap();
    let mut page = listed_sources(root.path());
    let _ = page.update(Event::SourcePath(
        root.path().join("heroic").display().to_string(),
    ));
    let task = page.update(Event::OpenSourcePath);
    assert_eq!(page.step, Step::Games, "it opened at once");
    assert!(!resolved(&sent(task)));

    let mut page = listed_sources(root.path());
    let task = page.update(Event::PickedSource(
        page.picker_sequence,
        Ok(Some(root.path().join("flatpak-heroic"))),
    ));
    assert_eq!(page.step, Step::Games);
    assert!(!resolved(&sent(task)));

    // With nothing listed there is nothing to compare, so it adds at once.
    let (mut page, _) = Page::new(paths(root.path()));
    page.step = Step::Sources;
    let _ = page.update(Event::SourcePath(
        root.path().join("elsewhere").display().to_string(),
    ));
    let task = page.update(Event::OpenSourcePath);
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.sources.len(), 1);
    assert!(!resolved(&sent(task)));
}

#[test]
fn an_answer_that_is_stale_or_late_does_nothing() {
    let root = tempdir().unwrap();
    let new = root.path().join("elsewhere");
    let mut page = listed_sources(root.path());
    let _ = page.update(Event::SourcePath(new.display().to_string()));
    let events = sent(page.update(Event::OpenSourcePath));
    assert!(resolved(&events));
    // Typing again, like any other input, drops the pending answer.
    let _ = page.update(Event::SourcePath(String::new()));
    for event in events.clone() {
        let _ = page.update(event);
    }
    assert_eq!(page.step, Step::Sources);
    assert_eq!(page.sources.len(), 2);

    // An answer that is current but arrives after leaving Sources does
    // nothing either.
    let _ = page.update(Event::SourcePath(new.display().to_string()));
    let events = sent(page.update(Event::OpenSourcePath));
    page.step = Step::Games;
    for event in events {
        let _ = page.update(event);
    }
    assert_eq!(page.sources.len(), 2);
    assert_eq!(page.source, None);
}

#[test]
fn an_answer_matching_a_folder_no_longer_listed_adds_the_typed_one_once() {
    let root = tempdir().unwrap();
    let new = root.path().join("elsewhere");
    let mut page = listed_sources(root.path());
    // Discovery replaced the list after the check started, so the folder it
    // matched is gone.
    let _ = page.update(Event::FolderResolved(
        page.picker_sequence,
        new.clone(),
        Some(root.path().join("gone")),
    ));
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.sources.len(), 3);
    assert_eq!(page.source, Some(2));
    assert_eq!(page.sources[2].config_dir(), new);
}

#[test]
fn an_answer_with_no_match_opens_the_row_the_typed_folder_now_matches() {
    let root = tempdir().unwrap();
    let mut page = listed_sources(root.path());
    // The check found nothing, but the list now holds the typed spelling.
    let _ = page.update(Event::FolderResolved(
        page.picker_sequence,
        root.path().join("flatpak-heroic"),
        None,
    ));
    assert_eq!(page.step, Step::Games);
    assert_eq!(page.source, Some(1));
    assert_eq!(page.sources.len(), 2, "nothing was added");
}

fn heroic_mut(app: &mut crate::App) -> &mut Page {
    match &mut app.flow {
        Some(crate::flow::Page::Heroic(page)) => page,
        _ => panic!("expected the Heroic page"),
    }
}

/// The ids focused after Back from the games to the sources.
fn focused_after_back(app: &mut crate::App) -> Vec<iced::widget::Id> {
    assert_eq!(heroic_page(app).step, Step::Games);
    let task = app.update(crate::Message::Flow(
        app.flow_generation,
        crate::flow::Event::Back,
    ));
    assert_eq!(heroic_page(app).step, Step::Sources);
    crate::focus_button::landed(app, task).focused()
}

#[test]
fn back_lands_on_the_source_that_opened_the_games() {
    let root = tempdir().unwrap();
    let row = |dir: &str| iced::widget::Id::from(format!("heroic-source:{dir}"));
    let heroic = |name: &str| root.path().join(name).display().to_string();

    // First visit: the first row.
    let (app, tree) = sources_page(root.path(), found(root.path()));
    let mut laid = crate::layout_probe::relay_out(app.view(), tree, iced::Size::new(1200.0, 800.0));
    assert_eq!(laid.focused(), [row(&heroic("heroic"))]);

    // A click on the second row.
    let (mut app, _) = sources_page(root.path(), found(root.path()));
    let _ = heroic_mut(&mut app).update(Event::Source(1));
    assert_eq!(
        focused_after_back(&mut app),
        [row(&heroic("flatpak-heroic"))],
        "click"
    );

    // A typed path that is listed.
    let (mut app, _) = sources_page(root.path(), found(root.path()));
    open_typed(heroic_mut(&mut app), &root.path().join("flatpak-heroic"));
    assert_eq!(
        focused_after_back(&mut app),
        [row(&heroic("flatpak-heroic"))],
        "typed path"
    );

    // A folder added by typing it.
    let (mut app, _) = sources_page(root.path(), found(root.path()));
    open_typed(heroic_mut(&mut app), &root.path().join("elsewhere"));
    assert_eq!(
        focused_after_back(&mut app),
        [row(&heroic("elsewhere"))],
        "new folder"
    );
}

#[test]
fn a_new_folder_is_still_added() {
    let root = tempdir().unwrap();
    let new = root.path().join("elsewhere");
    let mut page = listed_sources(root.path());
    open_typed(&mut page, &new);
    assert_eq!(page.sources.len(), 3);
    assert_eq!(page.source, Some(2));
    assert_eq!(page.sources[2].config_dir(), new);
    assert_eq!(page.step, Step::Games);

    let mut page = listed_sources(root.path());
    let task = page.update(Event::PickedSource(
        page.picker_sequence,
        Ok(Some(new.clone())),
    ));
    for event in sent(task) {
        let _ = page.update(event);
    }
    assert_eq!(page.sources.len(), 3);
    assert_eq!(page.source, Some(2));
    assert_eq!(page.step, Step::Games);
}

#[test]
fn a_stuck_import_is_named_and_force_stop_closes_the_window() {
    use crate::exit_watchdog::tests::exits;
    let root = tempdir().unwrap();
    let (mut app, _) = discovering(root.path());
    let Some(crate::flow::Page::Heroic(page)) = &mut app.flow else {
        unreachable!("discovering opens the Heroic page");
    };
    let token = Token::new();
    page.token = Some(token.clone());
    assert!(!exits(
        app.update(app.window_event(iced::window::Event::CloseRequested))
    ));
    assert!(app.close_prompt);
    assert!(!exits(app.update(crate::Message::CancelAndClose)));
    assert!(token.is_canceled() && !token.is_forced());
    assert!(app.watchdog.started().is_none());

    assert!(exits(app.update(crate::Message::ForceCloseWork)));
    assert!(token.is_forced());
    assert!(app.foreground_busy(), "the import is still stuck");
    let line = app.watchdog.started().unwrap();
    assert!(line.ends_with("on a Heroic import."), "{line}");
}

#[test]
fn a_second_back_dismisses_the_discard_prompt_and_keeps_the_draft() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    page.step = Step::Sources;
    page.source = Some(0);
    let generation = page.generation;
    let _ = page.update(Event::Back);
    assert!(page.leave_prompt);
    // Esc sends Back again, which must answer the prompt like Keep editing.
    let _ = page.update(Event::Back);
    assert!(!page.leave_prompt);
    assert_eq!(page.source, Some(0));
    assert_eq!(page.step, Step::Sources);
    assert_eq!(page.generation, generation);
    assert!(page.take_action().is_none());
}

#[test]
fn a_canceled_batch_art_fetch_says_so_plainly() {
    let token = Token::new();
    let notes = vec![Saying::from("No logo artwork found for Hades")];
    assert_eq!(art_notes(Ok(notes.clone()), &token), notes);
    assert_eq!(
        art_notes(
            Err(artwork::FetchError::Other("offline".to_owned().into())),
            &token
        ),
        ["Artwork: offline"]
    );
    token.cancel();
    assert_eq!(
        art_notes(
            Err(artwork::FetchError::Other(
                "artwork canceled".to_owned().into()
            )),
            &token
        ),
        ["Artwork canceled"]
    );
}

/// A single Heroic import of Dusk, registered, with its poster prefilled,
/// and the page it came from.
fn registered_dusk(root: &std::path::Path) -> (Page, Arc<Registered>) {
    registered_dusk_with(root, false, |_| {})
}

/// `registered_dusk`, with its desktop entries on when `desktop`, and
/// `prepare` run before the import.
fn registered_dusk_with(
    root: &std::path::Path,
    desktop: bool,
    prepare: impl FnOnce(&Paths),
) -> (Page, Arc<Registered>) {
    let mut page = grid_page(root);
    decode_posters(&mut page);
    open_single(&mut page, DUSK);
    let listing = page.listing.clone().unwrap();
    let mut review = plan_review(&page.paths, &listing, Some(DUSK), &page.draft).unwrap();
    let Review::Single { game, .. } = &mut review else {
        panic!("expected a single review");
    };
    match &mut **game {
        Game::Windows(plan) => plan.set_desktop_enabled(desktop),
        Game::Native(plan) => plan.set_desktop_enabled(desktop),
    }
    let paths = page.paths.clone();
    prepare(&paths);
    let global = GlobalConfig::load(&paths).unwrap();
    let registered = apply_game(
        &paths,
        &global,
        &listing.source,
        game,
        &Token::new(),
        |_| {},
    )
    .unwrap();
    page.review = Some(review);
    page.step = Step::Working;
    page.token = Some(Token::new());
    (page, Arc::new(registered))
}

fn shown(page: &Page) -> Vec<String> {
    crate::layout_probe::texts(
        page.view_with_key_availability(crate::theme::Palette::DARK, 900.0, true),
        iced::Size::new(900.0, 1200.0),
    )
}

#[test]
fn a_replacement_before_the_art_offers_only_skip_and_leaves_the_entries_alone() {
    let root = tempdir().unwrap();
    let (mut page, registered) = registered_dusk(root.path());
    let name = registered.environment.name.clone();
    assert!(
        registered
            .identity
            .is_some_and(|identity| identity.id().is_some())
    );
    wineo_core::test_support::replace_environment(&page.paths, &name).unwrap();
    let generation = page.generation;
    let task = page.update(Event::SingleRegistered(generation, Ok(registered)));
    let mut finished = sent(task);
    assert_eq!(finished.len(), 1);
    let Event::ArtFinished(_, fetched) = &finished[0] else {
        panic!("expected the art result, got {finished:?}");
    };
    assert_eq!(
        fetched.art,
        Err(artwork::FetchError::Changed {
            env: name.clone(),
            id: true
        })
    );
    // No desktop entries are finished for the replacement.
    let task = page.update(finished.remove(0));
    assert!(sent(task).is_empty());
    assert!(!page.paths.art_dir(&name).join("grid.png").exists());
    assert_eq!(page.step, Step::Working);
    assert_eq!(
        page.error.as_deref(),
        Some(artwork::changed_message(&name, true, artwork::NOT_STORED).as_str())
    );
    let texts = shown(&page);
    assert!(!texts.contains(&"Retry artwork".to_owned()), "{texts:?}");
    assert!(texts.contains(&"Skip artwork".to_owned()), "{texts:?}");
    assert!(sent(page.update(Event::RetryArt)).is_empty());
    let _ = page.update(Event::SkipArt);
    assert_eq!(page.step, Step::Finished);
    assert!(page.error.is_none());
}

#[test]
fn heroic_art_retry_reuses_the_imports_identity() {
    let root = tempdir().unwrap();
    let (mut page, registered) = registered_dusk(root.path());
    let name = registered.environment.name.clone();
    // The poster is gone, so storing it fails in a way Retry may fix.
    let poster = page.listing.as_ref().unwrap().candidates[DUSK]
        .poster
        .clone()
        .unwrap();
    let bytes = fs::read(&poster).unwrap();
    fs::remove_file(&poster).unwrap();
    let generation = page.generation;
    let mut pending = vec![page.update(Event::SingleRegistered(generation, Ok(registered)))];
    while let Some(task) = pending.pop() {
        for event in sent(task) {
            pending.push(page.update(event));
        }
    }
    assert!(
        page.error
            .as_deref()
            .is_some_and(|error| error.starts_with("Artwork failed")),
        "{:?}",
        page.error
    );
    assert!(shown(&page).contains(&"Retry artwork".to_owned()));
    // A Retry that read the environment again would take the
    // replacement's id and store the poster there.
    fs::write(&poster, bytes).unwrap();
    wineo_core::test_support::replace_environment(&page.paths, &name).unwrap();
    let retried = sent(page.update(Event::RetryArt));
    let [Event::ArtFinished(_, fetched)] = &retried[..] else {
        panic!("expected the art result, got {retried:?}");
    };
    assert_eq!(
        fetched.art,
        Err(artwork::FetchError::Changed {
            env: name.clone(),
            id: true
        })
    );
    assert!(!page.paths.art_dir(&name).join("grid.png").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn a_batch_leaves_a_replacements_desktop_entries_alone() {
    for replaced in [false, true] {
        let root = tempdir().unwrap();
        let mut page = grid_page(root.path());
        open_single(&mut page, DUSK);
        let listing = page.listing.clone().unwrap();
        let Review::Single { mut game, .. } =
            plan_review(&page.paths, &listing, Some(DUSK), &page.draft).unwrap()
        else {
            panic!("expected a single review");
        };
        match &mut *game {
            Game::Windows(plan) => plan.set_desktop_enabled(true),
            Game::Native(plan) => plan.set_desktop_enabled(true),
        }
        let paths = page.paths.clone();
        let global = GlobalConfig::load(&paths).unwrap();
        let registered = apply_game(
            &paths,
            &global,
            &listing.source,
            &game,
            &Token::new(),
            |_| {},
        )
        .unwrap();
        let name = registered.environment.name.clone();
        if replaced {
            wineo_core::test_support::replace_environment(&paths, &name).unwrap();
        }
        let entries = || {
            fs::read_dir(paths.applications_dir())
                .map(|dir| dir.count())
                .unwrap_or(0)
        };
        assert_eq!(entries(), 0, "replaced {replaced}");
        assert_eq!(
            super::work::finish_batch_game(
                &paths,
                &global,
                (&name, "dusk"),
                None,
                &registered,
                None,
                &Token::new(),
                |_| {}
            ),
            Vec::<String>::new()
        );
        assert_eq!(entries() > 0, !replaced, "replaced {replaced}");
    }
}

/// Feeds `task`'s events back into `page`, and theirs, until none are left.
fn drive_all(page: &mut Page, task: iced::Task<Event>) {
    let mut pending = vec![task];
    while let Some(task) = pending.pop() {
        for event in sent(task) {
            pending.push(page.update(event));
        }
    }
}

#[cfg(target_os = "linux")]
fn entry_count(paths: &Paths) -> usize {
    fs::read_dir(paths.applications_dir())
        .map(|dir| dir.count())
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
#[test]
fn a_replacement_right_after_the_art_leaves_its_entries_alone() {
    for replaced in [false, true] {
        let root = tempdir().unwrap();
        let (mut page, registered) = registered_dusk_with(root.path(), true, |_| {});
        let name = registered.environment.name.clone();
        let generation = page.generation;
        let art = sent(page.update(Event::SingleRegistered(generation, Ok(registered))));
        assert_eq!(art.len(), 1);
        if replaced {
            wineo_core::test_support::replace_environment(&page.paths, &name).unwrap();
        }
        for event in art {
            let task = page.update(event);
            drive_all(&mut page, task);
        }
        assert_eq!(page.step, Step::Finished, "replaced {replaced}");
        assert_eq!(
            entry_count(&page.paths) > 0,
            !replaced,
            "replaced {replaced}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn an_unreadable_library_before_the_entries_says_so_and_writes_none() {
    let root = tempdir().unwrap();
    let (mut page, registered) = registered_dusk_with(root.path(), true, |_| {});
    let name = registered.environment.name.clone();
    let generation = page.generation;
    let art = sent(page.update(Event::SingleRegistered(generation, Ok(registered))));
    fs::write(page.paths.library_file(), "[broken\n").unwrap();
    for event in art {
        let task = page.update(event);
        drive_all(&mut page, task);
    }
    assert_eq!(entry_count(&page.paths), 0);
    assert!(
        page.notes.contains(
            &format!(
                "library.toml can't be read. The desktop entries for `{name}` weren't updated."
            )
            .into()
        ),
        "{:?}",
        page.notes
    );
}

#[test]
fn an_unreadable_library_for_the_art_says_so_and_offers_retry() {
    let root = tempdir().unwrap();
    let (mut page, registered) = registered_dusk(root.path());
    let name = registered.environment.name.clone();
    fs::write(page.paths.library_file(), "[broken\n").unwrap();
    let generation = page.generation;
    let task = page.update(Event::SingleRegistered(generation, Ok(registered)));
    drive_all(&mut page, task);
    assert_eq!(
        page.error,
        Some(format!(
            "library.toml can't be read. Artwork for `{name}` wasn't stored. \
             The environment is registered. Retry or skip artwork."
        ))
        .map(Into::into)
    );
    assert!(shown(&page).contains(&"Retry artwork".to_owned()));
}

#[test]
fn a_change_on_the_fingerprint_fallback_offers_only_skip_in_heroic() {
    let root = tempdir().unwrap();
    let (mut page, registered) = registered_dusk_with(root.path(), false, |paths| {
        fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
        fs::write(paths.library_file(), "schema_version = 99\n").unwrap();
    });
    let name = registered.environment.name.clone();
    assert_eq!(registered.identity.and_then(|identity| identity.id()), None);
    wineo_core::test_support::replace_environment(&page.paths, &name).unwrap();
    let generation = page.generation;
    let task = page.update(Event::SingleRegistered(generation, Ok(registered)));
    drive_all(&mut page, task);
    assert_eq!(
        page.error,
        Some(format!("`{name}` changed. Artwork wasn't stored.")).map(Into::into)
    );
    assert!(!shown(&page).contains(&"Retry artwork".to_owned()));
}

#[test]
fn an_import_with_no_identity_keeps_its_first_art_steps_for_retry() {
    let root = tempdir().unwrap();
    let (mut page, mut registered) = registered_dusk(root.path());
    let name = registered.environment.name.clone();
    Arc::get_mut(&mut registered).unwrap().identity = None;
    // A second local file that's missing, so the poster lands, taking an
    // id, and the art step still fails in a way Retry may fix.
    let missing = root.path().join("missing.png");
    let _ = page.art.update(artwork::Event::Path(
        Kind::Hero,
        missing.display().to_string(),
    ));
    let generation = page.generation;
    let task = page.update(Event::SingleRegistered(generation, Ok(registered)));
    drive_all(&mut page, task);
    assert!(page.paths.art_dir(&name).join("grid.png").exists());
    let taken = page.art_identity;
    assert!(taken.is_some_and(|identity| identity.id().is_some()));
    // A Retry that acquired again would take the replacement's id.
    wineo_core::test_support::replace_environment(&page.paths, &name).unwrap();
    let retried = sent(page.update(Event::RetryArt));
    let [Event::ArtFinished(_, fetched)] = &retried[..] else {
        panic!("expected the art result, got {retried:?}");
    };
    assert_eq!(fetched.identity, taken);
    assert!(fetched.art.as_ref().is_err_and(|error| error.is_changed()));
}

/// A registered Dusk with desktop entries on, and its global config.
#[cfg(target_os = "linux")]
fn batch_dusk(root: &std::path::Path) -> (Paths, GlobalConfig, Arc<Registered>) {
    let (page, registered) = registered_dusk_with(root, true, |_| {});
    let global = GlobalConfig::load(&page.paths).unwrap();
    (page.paths.clone(), global, registered)
}

#[cfg(target_os = "linux")]
#[test]
fn a_batch_game_replaced_during_its_art_keeps_its_entries_alone() {
    for replaced in [false, true] {
        let root = tempdir().unwrap();
        let (paths, global, registered) = batch_dusk(root.path());
        let name = registered.environment.name.clone();
        let handed = std::cell::Cell::new(None);
        let fetch = |identity| {
            handed.set(Some(identity));
            if replaced {
                wineo_core::test_support::replace_environment(&paths, &name).unwrap();
            }
            artwork::Fetched::answer(Ok(Vec::new()), identity)
        };
        let notes = super::work::finish_batch_game(
            &paths,
            &global,
            (&name, "dusk"),
            None,
            &registered,
            Some(&fetch),
            &Token::new(),
            |_| {},
        );
        assert_eq!(handed.get(), Some(registered.identity));
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(entry_count(&paths) > 0, !replaced, "replaced {replaced}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_batch_game_whose_library_breaks_says_so_and_writes_no_entries() {
    let root = tempdir().unwrap();
    let (paths, global, registered) = batch_dusk(root.path());
    let name = registered.environment.name.clone();
    let fetch = |identity| {
        fs::write(paths.library_file(), "[broken\n").unwrap();
        artwork::Fetched::answer(Ok(Vec::new()), identity)
    };
    let notes = super::work::finish_batch_game(
        &paths,
        &global,
        (&name, "dusk"),
        None,
        &registered,
        Some(&fetch),
        &Token::new(),
        |_| {},
    );
    assert_eq!(
        notes,
        [format!(
            "library.toml can't be read. The desktop entries for `{name}` weren't updated."
        )]
    );
    assert_eq!(entry_count(&paths), 0);
}

#[test]
fn an_unreadable_library_with_other_failures_still_ends_each_sentence() {
    let root = tempdir().unwrap();
    let (mut page, registered) = registered_dusk(root.path());
    let name = registered.environment.name.clone();
    // A hero that's missing fails in its own words after the library's.
    let missing = root.path().join("missing.png");
    let _ = page.art.update(artwork::Event::Path(
        Kind::Hero,
        missing.display().to_string(),
    ));
    fs::write(page.paths.library_file(), "[broken\n").unwrap();
    let generation = page.generation;
    let task = page.update(Event::SingleRegistered(generation, Ok(registered)));
    drive_all(&mut page, task);
    let error = page.error.clone().unwrap();
    assert!(
        error.starts_with(&format!(
            "library.toml can't be read. Artwork for `{name}` wasn't stored.\nCould not store hero: "
        )),
        "{error}"
    );
    assert!(
        error.ends_with("missing.png. The environment is registered. Retry or skip artwork."),
        "{error}"
    );
}

#[test]
fn every_heroic_step_reads_in_pirate_english() {
    let root = tempdir().unwrap();
    let pages = staged_pages(root.path());
    let pirate = |name: &str| {
        let (_, page) = pages.iter().find(|(step, _)| *step == name).unwrap();
        wineo_l10n::with_language("en-x-pirate", || shown(page))
    };
    let has = |found: &[String], line: &str| {
        assert!(
            found.iter().any(|text| text == line),
            "{line:?} in {found:?}"
        );
    };
    has(&pirate("sources"), "Haul in from Heroic");
    has(
        &pirate("sources"),
        "Rummage fer the Heroic config folder...",
    );
    // Two games chosen: the plural button.
    has(&pirate("games"), "Haul in 2 games");
    has(&pirate("single details"), "Haul details");
    has(&pirate("single details"), "Nary an argument");
    has(&pirate("single review"), "Look over the Heroic haul");
    has(&pirate("single review"), "Desktop entry: nay");
    has(
        &pirate("single review"),
        "GameMode: Use the fleet-wide default, MangoHud: Use the fleet-wide default",
    );
    has(&pirate("batch details"), "Haul in 2 games");
    has(&pirate("batch review"), "2 ready, 0 already hauled in");
    has(&pirate("working"), "Haulin' in from Heroic");
    has(
        &pirate("working"),
        "Hauled in grand-theft-auto-iv-the-complete-edition (with notes)",
    );
    has(&pirate("finished"), "Heroic haul complete");
    has(&pirate("finished"), "Back to yer library");
    // Only the paths and names a page shows may be left as they were.
    assert!(
        pirate("working")
            .iter()
            .all(|text| !text.starts_with("Imported") && !text.starts_with("Failed"))
    );
}

#[test]
fn heroic_counts_and_progress_read_in_pirate_english() {
    wineo_l10n::with_language("en-x-pirate", || {
        let download = |count| {
            crate::language::tr!(
                "flow-heroic-download-for-games",
                name = "DXVK",
                count = count
            )
        };
        assert_eq!(download(1), "Haul down DXVK fer 1 game");
        assert_eq!(download(3), "Haul down DXVK fer 3 games");
        assert_eq!(
            import_status(
                "Subverse",
                Some((2, 5)),
                Some("copyin' prefix (1,234 o' 2,151 files)")
            ),
            "(2 o' 5) Haulin' in Subverse: copyin' prefix (1,234 o' 2,151 files)"
        );
        assert_eq!(
            import_status("Subverse", None, None),
            "Haulin' in Subverse..."
        );
        let start = Instant::now();
        let mut copy = CopyProgress::default();
        let checking = |entries| import::ImportProgress::Checking { entries };
        assert_eq!(
            copy.record(&checking(1), start).as_deref(),
            Some("havin' a look at the prefix (1 file)")
        );
        assert_eq!(
            copy.record(&checking(12000), start).as_deref(),
            Some("havin' a look at the prefix (12,000 files)")
        );
        assert_eq!(
            copy.record(&import::ImportProgress::Started { entries: 1 }, start)
                .as_deref(),
            Some("copyin' the prefix across (0 o' 1 file)")
        );
        assert_eq!(
            copy.record(&import::ImportProgress::Started { entries: 2151 }, start)
                .as_deref(),
            Some("copyin' the prefix across (0 o' 2,151 files)")
        );
        assert_eq!(
            skip_reason(&SkipReason::NeedsRunner { proton: true }),
            "wants a Proton runner"
        );
    });
}

#[test]
fn the_posters_bar_reads_in_pirate_english() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let listing = page.listing.clone().unwrap();
    let total = listing
        .candidates
        .iter()
        .filter(|candidate| candidate.poster.is_some())
        .count();
    let _ = page.load_posters(&listing);
    let _ = page.update(Event::ProgressDue(page.grid.progress.wakeup_generation()));
    assert_eq!(page.grid.progress.shown(), Some((0, total)));
    let found = wineo_l10n::with_language("en-x-pirate", || shown(&page));
    let line = format!("Preparin' art... 0 o' {total}");
    assert!(found.contains(&line), "{line:?} in {found:?}");
}

#[test]
fn inspecting_a_chosen_game_reads_in_pirate_english() {
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    let _ = page.update(Event::Toggle(DUSK));
    let _ = page.update(Event::ImportSelected);
    let title = page.listing.as_ref().unwrap().candidates[DUSK]
        .title
        .clone();
    assert_eq!(page.status, format!("Inspecting {title}..."));
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(page.status, format!("Pokin' around {title}..."));
    });
}

/// Under the pseudo-locale every step of Haul in from Heroic shows only
/// catalog text, besides titles, names, paths, and outside text.
#[test]
fn every_step_of_the_heroic_import_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let root = tempdir().unwrap();
        let shown = root.path().display().to_string();
        let data = [
            "Grand Theft Auto IV: The Complete Edition and Episodes from Liberty City",
            "grand-theft-auto-iv-the-complete-edition-and-episodes-from-liberty-city",
            "grand-theft-auto-iv-the-complete-edition",
            "Dusk",
            "Dawn",
            "Noon",
            "Ostrel",
            "Skarnhold",
            "dusk",
            "dawn",
            "noon",
            "ostrel",
            "skarn",
            shown.as_str(),
            "ystrad",
            // The variables field's example, in the form it takes.
            "KEY=VALUE",
        ];
        let mut sweep = Sweep::default();
        for (label, mut page) in staged_pages(root.path()) {
            for leave_prompt in [false, true] {
                page.leave_prompt = leave_prompt;
                sweep.look(
                    &format!("{label}, prompt {leave_prompt}"),
                    page.view_with_key_availability(Palette::DARK, 900.0, true),
                    iced::Size::new(900.0, 1600.0),
                    &data,
                );
            }
        }
        sweep.done();
    });
}

#[test]
fn the_gamescope_scope_labels_are_from_catalogs_under_pseudo() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let scopes = [ScopePick::Default, ScopePick::Token("fsr")].map(|scope| scope.to_string());
        sweep.labels("gamescope scopes", &scopes, &["fsr"]);
        sweep.done();
    });
}

#[test]
fn a_second_browse_leaves_the_first_one_open() {
    let root = tempdir().unwrap();
    let (mut page, _) = Page::new(paths(root.path()));
    for browse in [
        || Event::BrowseSource,
        || Event::BrowseExecutable,
        || Event::BrowseWorkingDirectory,
    ] {
        crate::picker::tests::browse_twice(
            &mut page,
            |page| page.update(browse()),
            |page| page.picker_sequence,
        );
    }
}

#[test]
fn ctrl_enter_on_a_chip_submits_once_and_removes_nothing() {
    use crate::focus_button::press_key;
    use iced::keyboard::{Key, Modifiers};
    let root = tempdir().unwrap();
    let mut page = grid_page(root.path());
    open_single(&mut page, DUSK);
    page.draft.arguments = vec!["-a".to_owned(), "-a".to_owned()];
    let mut app = crate::tests::app();
    app.flow = Some(crate::flow::Page::Heroic(Box::new(page)));
    let size = iced::Size::new(1200.0, 800.0);
    // Add is on only with something typed, which the submit then asks about.
    for (id, typed) in [
        ("heroic-arguments-add", "-b"),
        ("heroic-arguments-remove-0", ""),
    ] {
        let Some(crate::flow::Page::Heroic(page)) = &mut app.flow else {
            unreachable!()
        };
        page.draft.argument_input = typed.to_owned();
        page.error = None;
        let generation = page.generation;
        let mut laid = crate::layout_probe::lay_out(app.view(), size);
        laid.run(Box::new(
            iced::advanced::widget::operation::focusable::focus::<()>(id.into()),
        ));
        assert_eq!(laid.focused(), [id.into()]);
        let key = Key::Named(Named::Enter);
        let (published, status) = press_key(&mut laid, key.clone(), Modifiers::COMMAND);
        assert!(published.is_empty(), "{id}");
        drop(laid);
        // The submit's own work isn't run.
        let _ = app.update(crate::Message::Key(key, Modifiers::COMMAND, status));
        let page = heroic_page(&app);
        assert_eq!(page.error.is_some(), !typed.is_empty(), "{id}");
        let started = u64::from(typed.is_empty());
        assert_eq!(page.generation, generation + started, "{id}");
        assert_eq!(page.draft.arguments, ["-a", "-a"], "{id}");
    }
}

#[test]
fn progress_lines_follow_the_language_they_are_drawn_in() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    let tree = root.path().join("GE-Wine");
    fs::create_dir_all(tree.join("bin")).unwrap();
    for name in ["wine", "wineserver"] {
        write_script(tree.join("bin").join(name), "#!/bin/sh\n");
    }
    let operation = Prerequisite::CopyRunner(heroic_import::RunnerCopy {
        inspection: import::inspect_runner_copy(&tree).unwrap(),
        name: "GE-Wine".to_owned(),
        source: tree,
    });
    let lines = std::cell::RefCell::new(Vec::new());
    install_prerequisite(&paths, operation, &Token::new(), &|line| {
        lines.borrow_mut().push(line);
    })
    .unwrap();
    let mut lines = lines.into_inner();
    lines.push(import_line(
        "Hades",
        Some((1, 2)),
        CopyProgress::default().record(
            &import::ImportProgress::Checking { entries: 3 },
            Instant::now(),
        ),
    ));
    assert_eq!(
        *lines.last().unwrap(),
        "(1 of 2) Importing Hades: checking prefix (3 files)"
    );
    let english: Vec<String> = lines.iter().map(Saying::whole).collect();
    assert!(
        english.iter().any(|line| line.contains("GE-Wine")),
        "{english:?}"
    );
    let shown = wineo_l10n::with_language("en-x-pseudo", || {
        lines.iter().map(Saying::whole).collect::<Vec<_>>()
    });
    for (english, shown) in english.iter().zip(&shown) {
        assert_ne!(english, shown);
        for word in ["opying", "hecking", "mporting", "files"] {
            assert!(!shown.contains(word), "{shown}");
        }
    }
}

/// A review's error is made on a worker, and drawn after a language switch.
#[test]
fn a_bad_names_reason_follows_the_language() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    let (source, _) = native_fixture(root.path());
    let global = GlobalConfig::load(&paths).unwrap();
    let listing = heroic_import::listing(&paths, &global, &source).unwrap();
    let draft = Draft {
        name: "a/b".to_owned(),
        ..Draft::default()
    };
    let error = plan_review(&paths, &listing, Some(0), &draft).unwrap_err();
    assert_eq!(error.whole(), "Invalid environment name: `/` not allowed");
    const CATALOG: &str = "core-config-name-characters = NOT { $characters }";
    let shown = wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || error.whole());
    assert!(shown.contains("NOT `/`"), "{shown}");
    assert!(!shown.contains("Invalid"), "{shown}");
}

#[test]
fn a_batch_games_art_failure_follows_the_language() {
    let root = tempdir().unwrap();
    let paths = paths(root.path());
    fs::create_dir_all(paths.global_config().parent().unwrap()).unwrap();
    fs::write(paths.global_config(), "").unwrap();
    // Nothing named this exists, so the fetch ends before any search.
    let fetched = artwork::fetch_default_over(&paths, "game", "Game", None, &Token::new(), &|| {
        panic!("connected")
    });
    let notes = art_notes(fetched.art, &Token::new());
    assert_eq!(notes, ["Artwork: environment `game` does not exist"]);
    const CATALOG: &str = "core-error-environment-unknown = NO { $name }";
    let shown = wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || notes[0].whole());
    assert!(shown.contains("NO game"), "{shown}");
    assert!(!shown.contains("Artwork"), "{shown}");
}
