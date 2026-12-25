use super::*;
use crate::test_script::write_script;
use std::fs;

fn fixture() -> (tempfile::TempDir, Paths, Page) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    let config = paths.environment_config("game");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        config,
        "schema_version = 1\nkind = 'native'\n[targets.alt]\nexe = 'game.exe'\n",
    )
    .unwrap();
    // Stamped as creating it would, so the page holds an id.
    wineo_core::library::fresh(&paths, "game").unwrap();
    let identity = EnvironmentIdentity::peek(&paths, "game").unwrap();
    (root, paths, Page::new("game".into(), 1, identity))
}

/// The page's identity and cache, as its writes are handed them.
fn page_identity(page: &Page) -> (EnvironmentIdentity, &Mutex<library::Cache>) {
    (page.identity, &page.identity_cache)
}

fn replace_environment(paths: &Paths) {
    wineo_core::test_support::replace_environment(paths, "game").unwrap();
}

/// Gives the environment a native target with a desktop entry. Its program
/// is one the test writes, since a desktop entry needs one that exists and
/// the host may not have any given program on PATH.
fn desktop_target(root: &tempfile::TempDir, paths: &Paths) {
    write_script(root.path().join("notepad"), "#!/bin/sh\nexit 0\n");
    fs::write(
        paths.environment_config("game"),
        "schema_version = 1\nkind = 'native'\n[targets.alt]\nexe = '~/notepad'\ndesktop = true\n",
    )
    .unwrap();
}

fn decodes() -> Arc<tokio::sync::Semaphore> {
    Arc::new(tokio::sync::Semaphore::new(2))
}

fn snapshot(page: &mut Page, paths: &Paths) {
    page.load_sequence = page.load_sequence.wrapping_add(1);
    let state = load_snapshot(paths, &page.name).unwrap();
    let _ = page.update(
        paths,
        Event::Loaded(page.load_sequence, Ok(state)),
        decodes(),
    );
}

fn png(root: &Path) -> PathBuf {
    let path = root.join("image.png");
    ::image::RgbaImage::from_pixel(8, 12, ::image::Rgba([255, 0, 0, 255]))
        .save_with_format(&path, ::image::ImageFormat::Png)
        .unwrap();
    path
}

#[test]
fn game_label_uses_name_or_saved_id_and_handles_no_pick() {
    let (_root, _paths, mut page) = fixture();
    assert_eq!(page.game_label(false), "Not picked");
    page.game_id = Some(123);
    assert_eq!(page.game_label(false), "123");
    page.game = Some(Game {
        id: 123,
        name: "Hades".into(),
        year: Some(2020),
    });
    assert_eq!(page.game_label(false), "123");
    assert_eq!(page.game_label(true), "Hades (2020)");
    page.game_id = Some(456);
    assert_eq!(page.game_label(true), "456");
}

#[test]
fn change_action_uses_app_key_availability() {
    let (_root, paths, mut page) = fixture();
    let _ = page.update(&paths, Event::Change, decodes());
    assert!(page.change.is_none());
    let _ = page.update_with_key_availability(&paths, Event::Change, decodes(), true);
    assert!(page.change.is_some());
}

#[test]
fn failed_lookup_keeps_id_and_can_retry_on_next_load() {
    let (_root, paths, mut page) = fixture();
    page.game_id = Some(123);
    let _ = page.lookup_game(&paths, true);
    let first = page.lookup_sequence;
    assert_eq!(page.looked_up, Some(123));
    let _ = page.update_with_key_availability(
        &paths,
        Event::GameLoaded(first, 123, Err(LookupError::Other)),
        decodes(),
        true,
    );
    assert_eq!(page.game_label(true), "123");
    assert_eq!(page.looked_up, None);
    let _ = page.lookup_game(&paths, true);
    assert!(page.lookup_sequence > first);
}

#[test]
fn stale_game_lookup_cannot_replace_a_saved_match() {
    let (_root, paths, mut page) = fixture();
    page.game_id = Some(123);
    let _ = page.lookup_game(&paths, true);
    let old = page.lookup_sequence;
    page.lookup_sequence += 1;
    page.game = Some(Game {
        id: 123,
        name: "Picked".into(),
        year: None,
    });
    let _ = page.update_with_key_availability(
        &paths,
        Event::GameLoaded(
            old,
            123,
            Ok(Some(Game {
                id: 123,
                name: "Stale".into(),
                year: None,
            })),
        ),
        decodes(),
        true,
    );
    assert_eq!(page.game_label(true), "Picked");
}

/// GOG's art names its game, like `wineo art` does, instead of reading as
/// set by hand.
#[test]
fn gog_art_is_labeled_with_its_game() {
    let row = |source| RowData {
        resolved: Some(Resolved {
            origin: Origin::Environment,
            found: art::Found {
                path: PathBuf::from("art.png"),
                format: art::Format::Png,
                duplicates: Vec::new(),
            },
            source: Some(source),
        }),
        preview: None,
        dimensions: Some((342, 482)),
        preview_error: None,
        stamp: None,
    };
    assert_eq!(
        source_label(&row(Source::Gog(1207658924))),
        "GOG, game 1207658924, 342x482"
    );
    assert_eq!(
        source_label(&row(Source::Epic("Dlc Game".into()))),
        "Epic, game Dlc Game, 342x482"
    );
    assert_eq!(
        source_label(&row(Source::Manual("cover.png".into()))),
        "Manual, 342x482"
    );
}

#[test]
fn manual_art_sets_environment_and_target_then_inherits_again() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    let env_spot = (None, Kind::Grid);
    let target_spot = (Some("alt".into()), Kind::Grid);
    let wrote = write_art(&paths, "game", &env_spot, Some(&source));
    assert!(wrote.changed && wrote.error.is_none());
    snapshot(&mut page, &paths);
    assert!(page.has_override(Kind::Grid));
    let label = source_label(page.rows.get(&env_spot).unwrap());
    assert_eq!(label, "Manual");
    let _ = page.update(
        &paths,
        Event::Showing(Showing(Some("alt".into()))),
        decodes(),
    );
    assert!(page.inherited(Kind::Grid));
    assert!(!page.has_override(Kind::Grid));
    let wrote = write_art(&paths, "game", &target_spot, Some(&source));
    assert!(wrote.changed && wrote.error.is_none());
    snapshot(&mut page, &paths);
    assert!(!page.inherited(Kind::Grid));
    assert!(page.has_override(Kind::Grid));
    let wrote = write_art(&paths, "game", &target_spot, None);
    assert!(wrote.changed && wrote.error.is_none());
    snapshot(&mut page, &paths);
    assert!(page.inherited(Kind::Grid));
    let wrote = write_art(&paths, "game", &env_spot, None);
    assert!(wrote.changed && wrote.error.is_none());
    snapshot(&mut page, &paths);
    assert!(!page.has_override(Kind::Grid));
}

#[test]
fn browse_and_remove_events_update_target_override_and_environment() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    let env_spot = (None, Kind::Grid);
    let target_spot = (Some("alt".into()), Kind::Grid);
    snapshot(&mut page, &paths);

    let _ = page.update(&paths, Event::Browse(Kind::Grid), decodes());
    let chooser = page.chooser_sequence;
    let _ = page.update(
        &paths,
        Event::Picked(chooser, env_spot.clone(), Ok(Some(source.clone()))),
        decodes(),
    );
    assert!(page.busy());
    let outcome = write_art(&paths, "game", &env_spot, Some(&source));
    let step = page.update(
        &paths,
        Event::Wrote(page.write_sequence, env_spot.clone(), outcome),
        decodes(),
    );
    assert!(step.changed);
    assert!(!page.busy());
    snapshot(&mut page, &paths);
    assert!(page.has_override(Kind::Grid));

    let _ = page.update(
        &paths,
        Event::Showing(Showing(Some("alt".into()))),
        decodes(),
    );
    assert!(page.inherited(Kind::Grid));
    let _ = page.update(&paths, Event::Browse(Kind::Grid), decodes());
    let chooser = page.chooser_sequence;
    let _ = page.update(
        &paths,
        Event::Picked(chooser, target_spot.clone(), Ok(Some(source.clone()))),
        decodes(),
    );
    assert!(page.busy());
    let outcome = write_art(&paths, "game", &target_spot, Some(&source));
    let step = page.update(
        &paths,
        Event::Wrote(page.write_sequence, target_spot.clone(), outcome),
        decodes(),
    );
    assert!(step.changed);
    snapshot(&mut page, &paths);
    assert!(!page.inherited(Kind::Grid));
    assert!(page.has_override(Kind::Grid));

    let _ = page.update(&paths, Event::Remove(Kind::Grid), decodes());
    assert!(page.busy());
    let outcome = write_art(&paths, "game", &target_spot, None);
    let step = page.update(
        &paths,
        Event::Wrote(page.write_sequence, target_spot, outcome),
        decodes(),
    );
    assert!(step.changed);
    snapshot(&mut page, &paths);
    assert!(page.inherited(Kind::Grid));
    assert!(!page.has_override(Kind::Grid));

    let _ = page.update(&paths, Event::Showing(Showing(None)), decodes());
    let _ = page.update(&paths, Event::Remove(Kind::Grid), decodes());
    assert!(page.busy());
    let outcome = write_art(&paths, "game", &env_spot, None);
    let step = page.update(
        &paths,
        Event::Wrote(page.write_sequence, env_spot, outcome),
        decodes(),
    );
    assert!(step.changed);
    snapshot(&mut page, &paths);
    assert!(!page.has_override(Kind::Grid));
    assert!(
        art::list(&paths, "game")
            .unwrap()
            .kinds
            .iter()
            .all(|(kind, resolved)| *kind != Kind::Grid || resolved.is_none())
    );
}

#[test]
fn invalid_content_is_an_error_on_its_kind_row() {
    let (root, paths, mut page) = fixture();
    let text_file = root.path().join("wrong.png");
    fs::write(&text_file, b"not a png").unwrap();
    page.chooser_sequence = 1;
    page.chooser_active = true;
    let _ = page.update(
        &paths,
        Event::Picked(1, (None, Kind::Grid), Ok(Some(text_file.clone()))),
        decodes(),
    );
    assert!(page.busy());
    let outcome = write_art(&paths, "game", &(None, Kind::Grid), Some(&text_file));
    assert!(!outcome.changed);
    let _ = page.update(
        &paths,
        Event::Wrote(page.write_sequence, (None, Kind::Grid), outcome),
        decodes(),
    );
    assert!(!page.busy());
    assert!(page.row_errors.contains_key(&(None, Kind::Grid)));
}

#[test]
fn chooser_result_after_leaving_cannot_start_a_write() {
    let (_root, paths, mut page) = fixture();
    let _ = page.update(&paths, Event::Browse(Kind::Hero), decodes());
    let sequence = page.chooser_sequence;
    page.leave();
    let _ = page.update(
        &paths,
        Event::Picked(
            sequence,
            (None, Kind::Hero),
            Ok(Some(PathBuf::from("/tmp/a.png"))),
        ),
        decodes(),
    );
    assert!(!page.busy());
    assert!(page.change.is_none());
}

#[test]
fn missing_key_disables_change_and_find() {
    let (_root, paths, mut page) = fixture();
    let _ = page.update(&paths, Event::Change, decodes());
    assert!(page.change.is_none());
    let _ = page.update(&paths, Event::SaveGame, decodes());
    assert!(!page.busy());
}

#[test]
fn changed_game_saves_and_uses_its_name_immediately() {
    let (_root, paths, mut page) = fixture();
    let game = Game {
        id: 77,
        name: "Celeste".into(),
        year: Some(2018),
    };
    let _ = page.update_with_key_availability(&paths, Event::Change, decodes(), true);
    page.change.as_mut().unwrap().selected = Some(Match(game.clone()));
    let _ = page.update_with_key_availability(&paths, Event::SaveGame, decodes(), true);
    assert!(page.busy());
    art::save_game(&paths, "game", game.id).unwrap();
    let step = page.update(
        &paths,
        Event::GameSaved(page.write_sequence, game, Ok(()), None),
        decodes(),
    );
    assert!(step.changed);
    assert!(!page.busy());
    assert_eq!(page.game_label(true), "Celeste (2018)");
    assert_eq!(art::saved_game(&paths, "game").unwrap(), Some(77));
}

#[test]
fn a_game_is_saved_only_in_the_environment_it_was_picked_for() {
    for case in ["unchanged", "replaced", "removed"] {
        let (_root, paths, page) = fixture();
        let config = paths.environment_config("game");
        match case {
            "replaced" => replace_environment(&paths),
            "removed" => fs::remove_file(&config).unwrap(),
            _ => {}
        }
        let (result, _) = save_game(&paths, "game", 77, page.identity);
        if case == "unchanged" {
            result.unwrap();
            assert_eq!(art::saved_game(&paths, "game").unwrap(), Some(77));
        } else {
            // The message the page already showed for a changed environment.
            assert_eq!(
                result.unwrap_err(),
                "environment changed before its game could be saved"
            );
            assert_eq!(art::saved_game(&paths, "game").unwrap_or(None), None);
        }
    }
}

#[test]
fn preview_reports_original_pixel_size() {
    let (root, _paths, _page) = fixture();
    let path = png(root.path());
    let (_, dimensions) = decode(&path, Kind::Grid, root.path()).unwrap();
    assert_eq!(dimensions, Some((8, 12)));
}

#[test]
fn preview_reports_svg_pixel_size() {
    let (root, _paths, _page) = fixture();
    let path = root.path().join("hero.svg");
    fs::write(
        &path,
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="620"><rect width="1920" height="620" fill="red"/></svg>"#,
    )
    .unwrap();
    let (_, dimensions) = decode(&path, Kind::Hero, root.path()).unwrap();
    assert_eq!(dimensions, Some((1920, 620)));
}

#[test]
fn reload_picks_up_art_changed_outside_the_page() {
    let (root, paths, mut page) = fixture();
    snapshot(&mut page, &paths);
    assert!(!page.has_override(Kind::Grid));

    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    snapshot(&mut page, &paths);

    assert!(page.has_override(Kind::Grid));
}

#[test]
fn late_lookup_and_preview_results_are_discarded_after_leaving() {
    let (root, paths, mut page) = fixture();
    page.game_id = Some(123);
    let _ = page.lookup_game(&paths, true);
    let lookup_sequence = page.lookup_sequence;
    page.leave();
    let _ = page.update(
        &paths,
        Event::GameLoaded(
            lookup_sequence,
            123,
            Ok(Some(Game {
                id: 123,
                name: "Stale".into(),
                year: None,
            })),
        ),
        decodes(),
    );
    assert_eq!(page.game_label(true), "123");

    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    snapshot(&mut page, &paths);
    let sequence = page.load_sequence;
    let spot = (None, Kind::Grid);
    page.leave();
    let _ = page.update(
        &paths,
        Event::Previewed(
            sequence,
            spot.clone(),
            Ok((image::Handle::from_rgba(1, 1, vec![0; 4]), Some((8, 12)))),
        ),
        decodes(),
    );
    assert!(page.rows.get(&spot).unwrap().preview.is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn changing_icon_art_reconciles_the_desktop_entry() {
    let (root, paths, _page) = fixture();
    desktop_target(&root, &paths);
    let source = root.path().join("icon.png");
    ::image::RgbaImage::new(64, 64)
        .save_with_format(&source, ::image::ImageFormat::Png)
        .unwrap();

    let outcome = write_art(&paths, "game", &(None, Kind::Icon), Some(&source));

    assert!(outcome.changed, "{outcome:?}");
    assert!(outcome.error.is_none(), "{outcome:?}");
    let entry = paths.applications_dir().join("wineo-game-alt.desktop");
    assert!(entry.is_file());
    let contents = fs::read_to_string(entry).unwrap();
    assert!(contents.contains("Icon=wineo-game-alt\n"));
}

#[test]
fn a_queued_write_refuses_a_same_name_environment_replacement() {
    let (root, paths, page) = fixture();
    replace_environment(&paths);
    let source = png(root.path());

    let outcome = write_art_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        Some(&source),
    );

    assert!(!outcome.changed());
    assert!(outcome.error.is_some());
    assert!(
        art::resolve(
            &paths.art_dir("game"),
            &wineo_core::art::ArtConfig::load(&paths.art_dir("game")).unwrap(),
            None,
            Kind::Grid,
        )
        .unwrap()
        .is_none()
    );
}

struct ImageApi {
    bytes: Vec<u8>,
    urls: std::cell::RefCell<Vec<String>>,
}

impl wineo_core::download::Transport for ImageApi {
    fn get(&self, _url: &str) -> anyhow::Result<Box<dyn std::io::Read>> {
        anyhow::bail!("unexpected plain request")
    }

    fn request(
        &self,
        url: &str,
        bearer: Option<&str>,
    ) -> anyhow::Result<wineo_core::download::Response> {
        assert!(bearer.is_none());
        self.urls.borrow_mut().push(url.into());
        Ok(wineo_core::download::Response {
            status: 200,
            body: Box::new(std::io::Cursor::new(self.bytes.clone())),
        })
    }
}

fn chosen_image() -> steamgriddb::Image {
    steamgriddb::Image {
        id: 914,
        url: "https://cdn.example/chosen.png".into(),
        thumb: Some("https://cdn.example/thumbnail.png".into()),
        ..Default::default()
    }
}

#[test]
fn picker_use_publishes_exact_image_and_refreshes_the_kind() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    let transport = ImageApi {
        bytes: fs::read(&source).unwrap(),
        urls: Default::default(),
    };
    let image = chosen_image();
    let spot = (Some("alt".into()), Kind::Grid);
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &spot,
        &Api::new(&transport, "key"),
        &image,
        |_, _| {},
        &Token::new(),
    );
    assert!(outcome.changed(), "{outcome:?}");
    assert_eq!(*transport.urls.borrow(), vec![image.url]);
    page.writing = true;
    page.write_sequence = 4;
    let step = page.update(
        &paths,
        Event::Used(4, page.picker_sequence, spot.clone(), outcome),
        decodes(),
    );
    assert!(step.changed);
    assert!(!page.busy());
    snapshot(&mut page, &paths);
    assert_eq!(
        page.rows[&spot].resolved.as_ref().unwrap().source,
        Some(Source::SteamGridDb(914))
    );
}

#[test]
fn picker_cancel_keeps_prior_art_and_refused_format_keeps_cores_message() {
    let (root, paths, page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    let before = fs::read(paths.art_dir("game").join("grid.png")).unwrap();
    let image = chosen_image();
    let transport = ImageApi {
        bytes: before.clone(),
        urls: Default::default(),
    };
    let token = Token::new();
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &image,
        |_, _| token.cancel(),
        &token,
    );
    assert!(!outcome.changed());
    assert!(outcome.error.unwrap().contains("cancel"));
    assert_eq!(
        fs::read(paths.art_dir("game").join("grid.png")).unwrap(),
        before
    );
    let transport = ImageApi {
        bytes: b"not an image".to_vec(),
        urls: Default::default(),
    };
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &image,
        |_, _| {},
        &Token::new(),
    );
    assert!(!outcome.changed());
    assert!(outcome.error.unwrap().starts_with("asset 914 is not a "));
    assert_eq!(
        fs::read(paths.art_dir("game").join("grid.png")).unwrap(),
        before
    );
}

#[cfg(target_os = "linux")]
#[test]
fn picker_use_icon_reconciles_desktop_entries() {
    let (root, paths, page) = fixture();
    desktop_target(&root, &paths);
    assert!(page.identity.is_current(&paths, "game").is_current());
    let source = png(root.path());
    let transport = ImageApi {
        bytes: fs::read(&source).unwrap(),
        urls: Default::default(),
    };
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Icon),
        &Api::new(&transport, "key"),
        &chosen_image(),
        |_, _| {},
        &Token::new(),
    );
    assert!(outcome.changed(), "{outcome:?}");
    assert!(outcome.error.is_none(), "{outcome:?}");
    assert!(
        paths
            .applications_dir()
            .join("wineo-game-alt.desktop")
            .exists()
    );
}

#[test]
fn find_without_a_game_routes_through_change_then_opens_picker() {
    let (_root, paths, mut page) = fixture();
    let _ = page.update_with_key_availability(&paths, Event::Find(Kind::Hero), decodes(), true);
    assert!(page.picker.is_none());
    assert!(page.change.is_some());
    assert_eq!(page.pending_find, Some(Kind::Hero));
    let game = Game {
        id: 9,
        name: "Hades".into(),
        year: None,
    };
    page.change.as_mut().unwrap().selected = Some(Match(game.clone()));
    let _ = page.update_with_key_availability(&paths, Event::SaveGame, decodes(), true);
    art::save_game(&paths, "game", game.id).unwrap();
    let _ = page.update_with_key_availability(
        &paths,
        Event::GameSaved(page.write_sequence, game, Ok(()), None),
        decodes(),
        true,
    );
    assert!(page.change.is_none());
    assert_eq!(page.picker.as_ref().unwrap().kind, Kind::Hero);
    assert_eq!(page.pending_find, None);
}

#[test]
fn leaving_picker_retains_download_and_ignores_late_listing() {
    let (_root, paths, mut page) = fixture();
    page.game_id = Some(9);
    let _ = page.update_with_key_availability(&paths, Event::Find(Kind::Grid), decodes(), true);
    let visit = page.picker_sequence;
    page.writing = true;
    let token = Token::new();
    page.download = Some(Download {
        spot: (None, Kind::Grid),
        token: token.clone(),
        status: "Downloading...".into(),
    });
    let _ = page.update(
        &paths,
        Event::Picker(visit, art_picker::Event::Back),
        decodes(),
    );
    assert!(page.picker.is_none());
    assert!(page.busy());
    assert!(!token.is_canceled());
    page.leave();
    assert!(page.busy());
    assert!(!token.is_canceled());
    let _ = page.update(
        &paths,
        Event::Picker(
            visit,
            art_picker::Event::Listed(1, Ok(vec![chosen_image()])),
        ),
        decodes(),
    );
    assert!(page.picker.is_none());
    let _ = page.update(&paths, Event::CancelUse, decodes());
    assert!(token.is_canceled());
    assert!(page.busy());
}

fn load_picker(page: &mut Page, paths: &Paths) -> u64 {
    page.game_id = Some(9);
    let _ = page.update_with_key_availability(paths, Event::Find(Kind::Grid), decodes(), true);
    let visit = page.picker_sequence;
    let sequence = page.picker.as_ref().unwrap().list_sequence();
    let images = (1..=24)
        .map(|id| steamgriddb::Image {
            id,
            width: Some(600),
            height: Some(900),
            ..chosen_image()
        })
        .collect();
    let _ = page.update(
        paths,
        Event::Picker(visit, art_picker::Event::Listed(sequence, Ok(images))),
        decodes(),
    );
    visit
}

#[test]
fn picker_keyboard_moves_and_use_targets_the_selected_image() {
    let (_root, paths, mut page) = fixture();
    let visit = load_picker(&mut page, &paths);
    for (direction, id) in [
        (crate::keys::Direction::Right, 1),
        (crate::keys::Direction::Right, 2),
        (crate::keys::Direction::Down, 7),
        (crate::keys::Direction::Left, 6),
        (crate::keys::Direction::Up, 1),
    ] {
        let _ = page.update(
            &paths,
            Event::Picker(visit, art_picker::Event::Move(direction)),
            decodes(),
        );
        assert_eq!(page.picker.as_ref().unwrap().selected().unwrap().id, id);
    }
    let _ = page.update(
        &paths,
        Event::Picker(visit, art_picker::Event::UseSelected(7)),
        decodes(),
    );
    assert!(page.busy());
    assert_eq!(page.picker.as_ref().unwrap().selected().unwrap().id, 8);
    let outcome = WriteOutcome::failed("asset 8 is not a PNG or JPEG image".into());
    let _ = page.update(
        &paths,
        Event::Used(page.write_sequence, visit, (None, Kind::Grid), outcome),
        decodes(),
    );
    assert_eq!(
        page.picker.as_ref().unwrap().error.as_deref(),
        Some("asset 8 is not a PNG or JPEG image")
    );
    assert!(!page.busy());
}

#[test]
fn picker_session_cache_survives_back_and_next_visit_resets_filters() {
    let (_root, paths, mut page) = fixture();
    let visit = load_picker(&mut page, &paths);
    let url = "https://cdn.example/cached.png";
    page.thumbnails.lock().unwrap().insert(
        Kind::Grid,
        url.into(),
        image::Handle::from_rgba(1, 1, vec![0; 4]),
    );
    let _ = page.update(
        &paths,
        Event::Picker(
            visit,
            art_picker::Event::Filter(art_picker::Filter::Animated, true),
        ),
        decodes(),
    );
    let _ = page.update(&paths, Event::Back, decodes());
    let next_visit = load_picker(&mut page, &paths);
    assert_ne!(visit, next_visit);
    assert!(page.thumbnails.lock().unwrap().contains(Kind::Grid, url));
    assert_eq!(page.picker.as_ref().unwrap().list_sequence(), 1);
}

#[test]
fn reload_after_saved_game_changes_discards_the_old_picker() {
    let (_root, paths, mut page) = fixture();
    let visit = load_picker(&mut page, &paths);
    snapshot(&mut page, &paths);
    assert!(page.picker.is_none());
    let _ = page.update(
        &paths,
        Event::Picker(
            visit,
            art_picker::Event::Filter(art_picker::Filter::Animated, true),
        ),
        decodes(),
    );
    assert!(page.picker.is_none());
    assert!(!page.busy());
}

#[test]
fn picker_use_refuses_replacement_in_the_last_progress_callback() {
    let (root, paths, page) = fixture();
    let source = png(root.path());
    let bytes = fs::read(&source).unwrap();
    let transport = ImageApi {
        bytes: bytes.clone(),
        urls: Default::default(),
    };
    let replacement = root.path().join("replacement.png");
    ::image::RgbaImage::from_pixel(8, 12, ::image::Rgba([0, 0, 255, 255]))
        .save(&replacement)
        .unwrap();
    let mut replaced = false;
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &chosen_image(),
        |received, _| {
            if received == bytes.len() as u64 && !replaced {
                replace_environment(&paths);
                art::set_manual(
                    &paths,
                    "game",
                    None,
                    Kind::Grid,
                    &replacement,
                    wineo_core::test_support::identity(&paths, "game"),
                )
                .unwrap();
                replaced = true;
            }
        },
        &Token::new(),
    );
    assert!(replaced);
    assert!(!outcome.changed());
    assert_eq!(
        outcome.error.as_deref(),
        Some("`game` was replaced. Artwork wasn't stored.")
    );
    assert_eq!(
        fs::read(paths.art_dir("game").join("grid.png")).unwrap(),
        fs::read(replacement).unwrap()
    );
    assert_eq!(
        art::ArtConfig::load(&paths.art_dir("game"))
            .unwrap()
            .record(None, Kind::Grid)
            .unwrap()
            .source,
        Source::Manual("replacement.png".into())
    );
}

#[test]
fn reopening_another_kind_abandons_queued_thumbnails() {
    let (root, paths, mut page) = fixture();
    let visit = load_picker(&mut page, &paths);
    let old_token = page.picker.as_ref().unwrap().thumbnail_token();
    let bytes = fs::read(png(root.path())).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let decodes = Arc::new(tokio::sync::Semaphore::new(1));
        let held = decodes.clone().acquire_owned().await.unwrap();
        let mut old_tasks = Vec::new();
        for _ in 0..3 {
            let (sent, fetched) = tokio::sync::oneshot::channel();
            let bytes = bytes.clone();
            old_tasks.push(tokio::spawn(art_picker::thumbnail_work(
                move || {
                    sent.send(()).unwrap();
                    Ok(bytes)
                },
                Kind::Grid,
                decodes.clone(),
                old_token.clone(),
            )));
            fetched.await.unwrap();
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        assert!(old_tasks.iter().all(|task| !task.is_finished()));

        let _ = page.update_with_key_availability(
            &paths,
            Event::Find(Kind::Hero),
            decodes.clone(),
            true,
        );
        assert!(old_token.is_canceled());
        assert_eq!(page.picker.as_ref().unwrap().kind, Kind::Hero);
        let new_token = page.picker.as_ref().unwrap().thumbnail_token();
        let (sent, fetched) = tokio::sync::oneshot::channel();
        let current = tokio::spawn(art_picker::thumbnail_work(
            move || {
                sent.send(()).unwrap();
                Ok(bytes)
            },
            Kind::Hero,
            decodes.clone(),
            new_token,
        ));
        tokio::time::timeout(std::time::Duration::from_secs(2), fetched)
            .await
            .unwrap()
            .unwrap();
        for task in old_tasks {
            assert!(
                tokio::time::timeout(std::time::Duration::from_secs(2), task)
                    .await
                    .unwrap()
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(decodes.available_permits(), 0);
        assert!(!current.is_finished());
        drop(held);
        let handle = tokio::time::timeout(std::time::Duration::from_secs(2), current)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(decodes.available_permits(), 1);

        let _ = page.update(
            &paths,
            Event::Picker(
                visit,
                art_picker::Event::Thumbnail(1, "old".into(), Some(Ok(handle))),
            ),
            decodes,
        );
        assert!(!page.thumbnails.lock().unwrap().contains(Kind::Hero, "old"));
        assert!(!page.thumbnails.lock().unwrap().contains(Kind::Grid, "old"));
    });
    let token = page.picker.as_ref().unwrap().thumbnail_token();
    page.leave();
    assert!(token.is_canceled());
}

#[test]
fn browse_write_rechecks_identity_after_art_lock_contention() {
    let (root, paths, page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    let art_dir = paths.art_dir("game");
    let held = wineo_core::operation::Locks::new(&paths)
        .config(&art_dir.join(art::ART_FILE))
        .unwrap();
    let worker = waiting_for_the_art_lock(&paths, {
        let paths = paths.clone();
        move || {
            write_art_for(
                &paths,
                "game",
                page_identity(&page),
                &(None, Kind::Grid),
                Some(&source),
            )
        }
    });
    assert!(!worker.is_finished());
    replace_environment(&paths);
    ::image::RgbaImage::from_pixel(8, 12, ::image::Rgba([0, 0, 255, 255]))
        .save(art_dir.join("grid.png"))
        .unwrap();
    let saved_art = fs::read(art_dir.join("grid.png")).unwrap();
    let saved_record = fs::read(art_dir.join(art::ART_FILE)).unwrap();
    let mut saved_files: Vec<_> = fs::read_dir(&art_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    saved_files.sort();
    drop(held);

    let outcome = worker.join().unwrap();
    assert!(!outcome.changed());
    assert_eq!(
        outcome.error.as_deref(),
        Some("`game` was replaced. Artwork wasn't stored.")
    );
    assert_eq!(fs::read(art_dir.join("grid.png")).unwrap(), saved_art);
    assert_eq!(fs::read(art_dir.join(art::ART_FILE)).unwrap(), saved_record);
    let mut files: Vec<_> = fs::read_dir(&art_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    files.sort();
    assert_eq!(files, saved_files);
}

/// Runs `write` on another thread and returns once it finds the art lock
/// held. It tries for the lock only after every check it makes before it has
/// passed, and can't get past it while it's held, so whatever changes from
/// here on is seen only by the check under the lock.
fn waiting_for_the_art_lock<R: Send + 'static>(
    paths: &Paths,
    write: impl FnOnce() -> R + Send + 'static,
) -> std::thread::JoinHandle<R> {
    let (waiting, waits) = std::sync::mpsc::channel();
    let paths = paths.clone();
    let worker = std::thread::spawn(move || {
        let record = paths.art_dir("game").join(art::ART_FILE);
        wineo_core::test_support::on_lock_wait(&paths, &record, move || waiting.send(()).unwrap());
        write()
    });
    waits
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the writer never reached the art lock");
    worker
}

/// Runs `write` while the art lock is held elsewhere, replaces the
/// environment once it is waiting for the lock, and returns what it did after
/// the lock is let go. A check made before the lock would already have passed.
fn replaced_while_waiting_for_the_art_lock<R: Send + 'static>(
    paths: &Paths,
    write: impl FnOnce() -> R + Send + 'static,
) -> R {
    let art_dir = paths.art_dir("game");
    fs::create_dir_all(&art_dir).unwrap();
    let held = wineo_core::operation::Locks::new(paths)
        .config(&art_dir.join(art::ART_FILE))
        .unwrap();
    let worker = waiting_for_the_art_lock(paths, write);
    assert!(!worker.is_finished());
    replace_environment(paths);
    drop(held);
    worker.join().unwrap()
}

#[test]
fn remove_checks_identity_under_the_art_lock() {
    let (root, paths, page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    let grid = paths.art_dir("game").join("grid.png");
    let outcome = replaced_while_waiting_for_the_art_lock(&paths, {
        let paths = paths.clone();
        move || {
            write_art_for(
                &paths,
                "game",
                page_identity(&page),
                &(None, Kind::Grid),
                None,
            )
        }
    });
    assert!(!outcome.changed());
    // The page's own words for a changed environment.
    assert_eq!(
        outcome.error.as_deref(),
        Some("`game` was replaced. Artwork wasn't removed.")
    );
    assert!(grid.exists());
}

#[test]
fn saving_a_game_checks_identity_under_the_art_lock() {
    let (_root, paths, page) = fixture();
    let result = replaced_while_waiting_for_the_art_lock(&paths, {
        let paths = paths.clone();
        let identity = page.identity;
        move || save_game(&paths, "game", 77, identity).0
    });
    assert_eq!(
        result,
        Err("environment changed before its game could be saved"
            .to_owned()
            .into())
    );
    assert_eq!(art::saved_game(&paths, "game").unwrap(), None);
}

/// Environment plus three long target names is the most the toggle row
/// shows before it becomes a pick list.
#[test]
fn showing_choices_wrap_without_spilling_or_squeezing() {
    use crate::layout_probe::{layout, probe};
    let (_root, _paths, mut page) = fixture();
    page.targets = vec![
        "a-rather-long-target-name".to_owned(),
        "another-quite-long-target-name".to_owned(),
        "yet-another-long-target-name".to_owned(),
    ];
    let widths = |width: f32| -> Vec<f32> {
        let mut view = page.showing_view(Palette::DARK);
        let node = layout(&mut view, iced::Size::new(width, 400.0));
        node.children().iter().map(|c| c.size().width).collect()
    };
    let natural = widths(4000.0);
    assert_eq!(natural.len(), 5, "label plus four choices");
    // Content widths: the page's 24 px padding comes off the window width.
    for width in [360.0_f32 - 48.0, 860.0 - 48.0] {
        assert_eq!(widths(width), natural, "{width}: a choice lost its width");
        let mut view = page.showing_view(Palette::DARK);
        let frame = iced::Rectangle::with_size(iced::Size::new(width, 400.0));
        let spilled = probe(&mut view, frame.size()).outside(frame);
        assert!(spilled.is_empty(), "{width}: {spilled:?}");
    }
}

/// The size `element` takes with all the room it wants.
fn natural_size(element: Element<'_, Event>) -> iced::Size {
    let mut element = element;
    crate::layout_probe::layout(&mut element, iced::Size::new(4000.0, 400.0)).size()
}

fn has_node_of_size(layout: iced::advanced::Layout<'_>, size: iced::Size) -> bool {
    !nodes_of_size(layout, size).is_empty()
}

/// Every node with exactly `size`, so each instance of a button is checked.
fn nodes_of_size(layout: iced::advanced::Layout<'_>, size: iced::Size) -> Vec<iced::Rectangle> {
    let bounds = layout.bounds();
    let mut found: Vec<_> = layout
        .children()
        .flat_map(|child| nodes_of_size(child, size))
        .collect();
    if (bounds.width - size.width).abs() < 0.01 && (bounds.height - size.height).abs() < 0.01 {
        found.push(bounds);
    }
    found
}

/// Four rows with art: Icon and Grid override the environment's, Hero and
/// Logo inherit it, and Logo has an error.
fn rich_page(row_error: &str) -> (tempfile::TempDir, Page) {
    let (root, _paths, mut page) = fixture();
    page.showing = Some("alt".to_owned());
    page.targets = vec!["alt".to_owned()];
    for (kind, origin) in [
        (Kind::Icon, Origin::Target),
        (Kind::Grid, Origin::Target),
        (Kind::Hero, Origin::Environment),
        (Kind::Logo, Origin::Environment),
    ] {
        page.rows.insert(
            (page.showing.clone(), kind),
            RowData {
                resolved: Some(Resolved {
                    origin,
                    found: art::Found {
                        path: PathBuf::from("art.png"),
                        format: art::Format::Png,
                        duplicates: Vec::new(),
                    },
                    source: Some(Source::SteamGridDb(77)),
                }),
                preview: Some(image::Handle::from_rgba(2, 3, vec![255; 24])),
                dimensions: Some((600, 900)),
                preview_error: None,
                stamp: None,
            },
        );
    }
    page.row_errors.insert(
        (page.showing.clone(), Kind::Logo),
        row_error.to_owned().into(),
    );
    (root, page)
}

/// Text columns squeezed to a sliver, which wraps a letter to a line.
fn slivers(layout: iced::advanced::Layout<'_>) -> Vec<iced::Rectangle> {
    let bounds = layout.bounds();
    let mut found: Vec<_> = layout.children().flat_map(slivers).collect();
    if bounds.width > 0.0 && bounds.width < 40.0 && bounds.height > 40.0 {
        found.push(bounds);
    }
    found
}

/// A narrow window must not squeeze the header buttons, the key notice's
/// Settings button, or the rows' text and buttons, however long the
/// environment name and game label are.
#[test]
fn art_page_keeps_controls_whole_at_narrow_and_wide_widths() {
    use crate::layout_probe::probe;
    let (_root, mut page) = rich_page(
        "The file could not be read because it is not an image this app understands at all",
    );
    page.name = "an extremely long environment name that goes on and on".to_owned();
    page.game_id = Some(123);
    page.game = Some(Game {
        id: 123,
        name: "A SteamGridDB game with a title that is much longer than usual".to_owned(),
        year: Some(2020),
    });
    let palette = Palette::DARK;
    let natural = |label: &'static str| natural_size(secondary_button(label, palette).into());
    let (back, change, settings, cancel) = (
        natural("Back"),
        natural("Change"),
        natural("Settings"),
        natural("Cancel"),
    );
    // Icon and Grid override the environment, Hero and Logo inherit it.
    let row_buttons = [
        (natural("Find..."), 4),
        (natural("Browse..."), 4),
        (natural("Use environment art"), 2),
        (natural("Remove"), 2),
    ];
    for downloading in [false, true] {
        page.download = downloading.then(|| Download {
            spot: (Some("alt".to_owned()), Kind::Hero),
            token: Token::new(),
            status: "Downloading 123.4 MB of 456.7 MB, nearly there".into(),
        });
        for key_available in [true, false] {
            for (width, height) in [(360.0_f32, 300.0_f32), (900.0, 300.0), (900.0, 900.0)] {
                let size = iced::Size::new(width, height);
                let mut view = page.view_with_key_availability(palette, key_available);
                let frame = iced::Rectangle::with_size(size);
                let probe = probe(&mut view, size);
                let case = format!("download {downloading}, key {key_available}, {width}x{height}");
                let spilled = probe.outside(frame);
                assert!(spilled.is_empty(), "{case}: {spilled:?}");
                let layout = iced::advanced::Layout::new(&probe.node);
                assert!(has_node_of_size(layout, back), "{case}: Back was squeezed");
                assert!(
                    has_node_of_size(layout, change),
                    "{case}: Change was squeezed"
                );
                assert_eq!(
                    has_node_of_size(layout, settings),
                    !key_available,
                    "{case}: Settings"
                );
                // The path editor also has a Cancel, but it is closed here.
                assert_eq!(
                    has_node_of_size(layout, cancel),
                    downloading,
                    "{case}: Cancel"
                );
                for (button, count) in row_buttons {
                    assert_eq!(
                        nodes_of_size(layout, button).len(),
                        count,
                        "{case}: a row button was squeezed"
                    );
                }
                let squeezed = slivers(layout);
                assert!(squeezed.is_empty(), "{case}: {squeezed:?}");
            }
        }
    }
}

/// At a normal width the header keeps its old look: Back and the title on the
/// left, the game and Change on the right edge, all on one line.
#[test]
fn art_page_header_pins_game_and_change_right_at_normal_widths() {
    use crate::layout_probe::probe;
    let (_root, _paths, page) = fixture();
    let palette = Palette::DARK;
    let size = iced::Size::new(900.0, 600.0);
    let mut view = page.view_with_key_availability(palette, true);
    let probe = probe(&mut view, size);
    let change = natural_size(secondary_button("Change", palette).into());
    // The row cards below the header span the content width.
    fn rightmost(layout: iced::advanced::Layout<'_>, below: f32) -> f32 {
        let bounds = layout.bounds();
        let own = if bounds.y > below {
            bounds.x + bounds.width
        } else {
            0.0
        };
        layout
            .children()
            .map(|child| rightmost(child, below))
            .fold(own, f32::max)
    }
    let right_edge = rightmost(iced::advanced::Layout::new(&probe.node), 100.0);
    let mut found = None;
    fn find(
        layout: iced::advanced::Layout<'_>,
        size: iced::Size,
        found: &mut Option<iced::Rectangle>,
    ) {
        let bounds = layout.bounds();
        if found.is_none()
            && (bounds.width - size.width).abs() < 0.01
            && (bounds.height - size.height).abs() < 0.01
        {
            *found = Some(bounds);
        }
        for child in layout.children() {
            find(child, size, found);
        }
    }
    find(iced::advanced::Layout::new(&probe.node), change, &mut found);
    let change = found.expect("Change button");
    assert!(
        (change.x + change.width - right_edge).abs() < 0.5,
        "{change:?} should end at {right_edge}"
    );
    assert!(
        change.y < 24.0 + 40.0,
        "{change:?} should share Back's line"
    );
}

/// A long error beside a row's art must wrap within the room the actions
/// leave, not push the actions under the text, at a normal width.
#[test]
fn a_long_row_error_wraps_beside_the_actions_at_normal_widths() {
    use crate::layout_probe::probe;
    let (_root, page) = rich_page(&"The file could not be read. ".repeat(30));
    let palette = Palette::DARK;
    let size = iced::Size::new(900.0, 900.0);
    let mut view = page.view_with_key_availability(palette, true);
    let probe = probe(&mut view, size);
    let layout = iced::advanced::Layout::new(&probe.node);
    let find = natural_size(secondary_button("Find...", palette).into());
    let found = nodes_of_size(layout, find);
    assert_eq!(found.len(), 4);
    for button in found {
        assert!(button.x > 600.0, "{button:?} was pushed under the text");
    }
}

/// The picker's header and footer must keep their buttons whole too.
#[test]
fn art_picker_keeps_controls_whole_at_narrow_and_wide_widths() {
    use crate::layout_probe::probe;
    let (_root, paths, mut page) = fixture();
    page.name = "an extremely long environment name that goes on and on".to_owned();
    page.game_id = Some(9);
    let _ = page.update_with_key_availability(&paths, Event::Find(Kind::Grid), decodes(), true);
    let visit = page.picker_sequence;
    let _ = page.update(
        &paths,
        Event::Picker(visit, art_picker::Event::ToggleFilters),
        decodes(),
    );
    page.download = Some(Download {
        spot: (None, Kind::Grid),
        token: Token::new(),
        status: "Downloading 123.4 MB of 456.7 MB, nearly there".into(),
    });
    let palette = Palette::DARK;
    let natural = |label: &'static str| natural_size(secondary_button(label, palette).into());
    let (back, filters, cancel) = (natural("Back"), natural("Filters ^"), natural("Cancel"));
    for (width, height) in [(360.0_f32, 560.0_f32), (900.0, 400.0), (900.0, 900.0)] {
        let size = iced::Size::new(width, height);
        let mut view = page.view_with_key_availability(palette, true);
        let frame = iced::Rectangle::with_size(size);
        let probe = probe(&mut view, size);
        let case = format!("{width}x{height}");
        let spilled = probe.outside(frame);
        assert!(spilled.is_empty(), "{case}: {spilled:?}");
        let layout = iced::advanced::Layout::new(&probe.node);
        assert!(has_node_of_size(layout, back), "{case}: Back was squeezed");
        assert!(
            has_node_of_size(layout, filters),
            "{case}: Filters was squeezed"
        );
        assert!(
            has_node_of_size(layout, cancel),
            "{case}: Cancel was squeezed"
        );
    }
}

#[test]
fn leaving_drops_decoded_previews() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    snapshot(&mut page, &paths);
    let spot = (None, Kind::Grid);
    let _ = page.update(
        &paths,
        Event::Previewed(
            page.load_sequence,
            spot.clone(),
            Ok((image::Handle::from_rgba(1, 1, vec![0; 4]), Some((8, 12)))),
        ),
        decodes(),
    );
    assert!(page.has_preview(&spot));
    page.leave();
    assert!(!page.has_preview(&spot));
    assert!(page.rows.get(&spot).unwrap().resolved.is_some());
}

/// Loads a fresh snapshot and returns how many decodes the reload scheduled.
fn reload_units(page: &mut Page, paths: &Paths) -> usize {
    page.load_sequence = page.load_sequence.wrapping_add(1);
    let state = load_snapshot(paths, &page.name).unwrap();
    page.update(
        paths,
        Event::Loaded(page.load_sequence, Ok(state)),
        decodes(),
    )
    .task
    .units()
}

fn deliver_preview(page: &mut Page, paths: &Paths, spot: Spot) {
    let handle = image::Handle::from_rgba(1, 1, vec![0; 4]);
    let event = Event::Previewed(page.load_sequence, spot, Ok((handle, Some((8, 12)))));
    let _ = page.update(paths, event, decodes());
}

#[test]
fn reload_with_unchanged_files_keeps_previews_and_decodes_nothing() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    assert_eq!(reload_units(&mut page, &paths), 1);
    let spot = (None, Kind::Grid);
    deliver_preview(&mut page, &paths, spot.clone());
    assert!(page.has_preview(&spot));

    assert_eq!(reload_units(&mut page, &paths), 0);
    assert!(page.has_preview(&spot));
    assert_eq!(page.rows.get(&spot).unwrap().dimensions, Some((8, 12)));
}

#[test]
fn reload_keeps_a_failed_decode_without_retrying_it() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    reload_units(&mut page, &paths);
    let spot = (None, Kind::Grid);
    let _ = page.update(
        &paths,
        Event::Previewed(page.load_sequence, spot.clone(), Err("bad".into())),
        decodes(),
    );

    assert_eq!(reload_units(&mut page, &paths), 0);
    assert_eq!(
        page.rows.get(&spot).unwrap().preview_error.as_deref(),
        Some("bad")
    );
}

#[test]
fn reload_redecodes_only_the_row_whose_file_changed() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Hero,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    assert_eq!(reload_units(&mut page, &paths), 2);
    let grid = (None, Kind::Grid);
    let hero = (None, Kind::Hero);
    deliver_preview(&mut page, &paths, grid.clone());
    deliver_preview(&mut page, &paths, hero.clone());

    // A different size makes the identity differ even if the mtime ties.
    let path = page.rows[&grid]
        .resolved
        .as_ref()
        .unwrap()
        .found
        .path
        .clone();
    ::image::RgbaImage::from_pixel(16, 24, ::image::Rgba([0, 255, 0, 255]))
        .save_with_format(&path, ::image::ImageFormat::Png)
        .unwrap();

    assert_eq!(reload_units(&mut page, &paths), 1);
    assert!(!page.has_preview(&grid));
    assert!(page.has_preview(&hero));
}

#[test]
fn reload_drops_the_preview_of_a_removed_row() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    reload_units(&mut page, &paths);
    let spot = (None, Kind::Grid);
    deliver_preview(&mut page, &paths, spot.clone());
    let path = page.rows[&spot]
        .resolved
        .as_ref()
        .unwrap()
        .found
        .path
        .clone();
    fs::remove_file(path).unwrap();

    assert_eq!(reload_units(&mut page, &paths), 0);
    let row = &page.rows[&spot];
    assert!(row.preview.is_none() && row.resolved.is_none());
}

#[test]
fn a_decode_from_before_a_reload_cannot_land_on_the_new_row() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    reload_units(&mut page, &paths);
    let stale = page.load_sequence;
    reload_units(&mut page, &paths);
    let spot = (None, Kind::Grid);
    let _ = page.update(
        &paths,
        Event::Previewed(stale, spot.clone(), Err("old".into())),
        decodes(),
    );
    let row = &page.rows[&spot];
    assert!(row.preview.is_none() && row.preview_error.is_none());
}

#[test]
fn a_failed_decode_does_not_read_as_loading() {
    let (_root, page) = rich_page("");
    let mut row = page.rows[&(page.showing.clone(), Kind::Grid)].clone();
    assert_eq!(preview_placeholder(Some(&row)), "Loading...");
    row.preview_error = Some("bad".into());
    assert_eq!(preview_placeholder(Some(&row)), "Can't show this image");
    row.resolved = None;
    row.preview_error = None;
    assert_eq!(preview_placeholder(Some(&row)), "No art");
    assert_eq!(preview_placeholder(None), "No art");
}

#[test]
fn leaving_clears_a_failed_decode_so_reopening_retries() {
    let (root, paths, mut page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    reload_units(&mut page, &paths);
    let spot = (None, Kind::Grid);
    let _ = page.update(
        &paths,
        Event::Previewed(page.load_sequence, spot, Err("bad".into())),
        decodes(),
    );
    page.leave();
    assert_eq!(reload_units(&mut page, &paths), 1);
}

/// What a write says when `library.toml` can't confirm the identity.
fn library_unreadable(outcome: &str) -> String {
    format!("library.toml can't be read. Artwork for `game` wasn't {outcome}.")
}

#[test]
fn skipped_desktop_entries_say_the_library_couldnt_be_read() {
    assert_eq!(
        Guarded::Entries.unreadable("game"),
        "library.toml can't be read. The desktop entries for `game` weren't updated."
    );
}

fn break_library(paths: &Paths) {
    fs::write(paths.library_file(), "[broken\n").unwrap();
}

#[test]
fn a_write_says_the_library_couldnt_be_read_rather_than_that_it_changed() {
    let (root, paths, page) = fixture();
    assert!(page.identity.id().is_some());
    let source = png(root.path());
    // Something to remove, so the removal gets as far as the library.
    art::set_manual(&paths, "game", None, Kind::Grid, &source, page.identity).unwrap();
    break_library(&paths);
    for path in [Some(source.as_path()), None] {
        let outcome = write_art_for(
            &paths,
            "game",
            page_identity(&page),
            &(None, Kind::Grid),
            path,
        );
        assert!(!outcome.changed());
        let outcome_word = if path.is_some() { "stored" } else { "removed" };
        assert_eq!(
            outcome.error,
            Some(Into::into(library_unreadable(outcome_word)))
        );
    }
    let transport = ImageApi {
        bytes: fs::read(&source).unwrap(),
        urls: Default::default(),
    };
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &chosen_image(),
        |_, _| {},
        &Token::new(),
    );
    assert!(!outcome.changed());
    assert_eq!(
        outcome.error,
        Some(Into::into(library_unreadable("stored")))
    );
    assert!(transport.urls.borrow().is_empty(), "it downloaded anyway");
}

#[test]
fn a_library_breaking_mid_download_says_so() {
    let (root, paths, page) = fixture();
    // Over one read's worth, so the download reports progress twice.
    let mut bytes = fs::read(png(root.path())).unwrap();
    bytes.resize(100 * 1024, 0);
    let transport = ImageApi {
        bytes,
        urls: Default::default(),
    };
    let mut calls = 0;
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &chosen_image(),
        |_, _| {
            calls += 1;
            if calls == 1 {
                break_library(&paths);
            }
        },
        &Token::new(),
    );
    assert!(calls >= 2, "{calls}");
    assert!(!outcome.changed());
    assert_eq!(
        outcome.error,
        Some(Into::into(library_unreadable("stored")))
    );
    assert!(!paths.art_dir("game").join("grid.png").exists());
}

/// `fixture`, for an environment from before ids: its page holds the
/// config's fingerprint.
fn legacy_fixture() -> (tempfile::TempDir, Paths, Page) {
    let (root, paths, _) = fixture();
    fs::remove_file(paths.library_file()).unwrap();
    let identity = EnvironmentIdentity::peek(&paths, "game").unwrap();
    assert_eq!(identity.id(), None);
    (root, paths, Page::new("game".into(), 1, identity))
}

/// Rewrites the config through a new file, as an editor saving it would.
fn edit_config(paths: &Paths) {
    let config = paths.environment_config("game");
    let text = fs::read_to_string(&config).unwrap();
    let staged = config.with_extension("saving");
    fs::write(&staged, format!("# edited\n{text}")).unwrap();
    fs::rename(staged, config).unwrap();
}

fn library_id(paths: &Paths) -> Option<wineo_core::library::Id> {
    wineo_core::library::load(paths)
        .environments
        .get("game")
        .and_then(|entry| entry.id)
}

#[test]
fn the_first_write_on_an_old_environment_upgrades_and_an_edit_during_its_download_lands() {
    let (root, paths, page) = legacy_fixture();
    let source = png(root.path());
    let transport = ImageApi {
        bytes: fs::read(&source).unwrap(),
        urls: Default::default(),
    };
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &chosen_image(),
        |_, _| edit_config(&paths),
        &Token::new(),
    );
    assert!(outcome.changed(), "{outcome:?}");
    assert!(outcome.error.is_none(), "{outcome:?}");
    assert!(paths.art_dir("game").join("grid.png").exists());
    let id = library_id(&paths);
    assert!(id.is_some(), "the write gave the environment an id");
    assert_eq!(outcome.identity().and_then(|identity| identity.id()), id);
    assert!(
        fs::read_to_string(paths.environment_config("game"))
            .unwrap()
            .starts_with("# edited")
    );
}

#[test]
fn every_kind_of_write_hands_back_the_id_it_upgraded_to() {
    let (root, paths, page) = legacy_fixture();
    let source = png(root.path());
    let outcome = write_art_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        Some(&source),
    );
    assert!(outcome.changed(), "{outcome:?}");
    let id = library_id(&paths);
    assert!(id.is_some());
    assert_eq!(outcome.identity().and_then(|identity| identity.id()), id);

    let (_root, paths, page) = legacy_fixture();
    let (saved, identity) = save_game(&paths, "game", 77, page.identity);
    saved.unwrap();
    assert!(library_id(&paths).is_some());
    assert_eq!(
        identity.and_then(|identity| identity.id()),
        library_id(&paths)
    );
}

#[test]
fn an_environment_replaced_inside_the_upgrade_gets_no_write_and_no_id_to_adopt() {
    let (root, paths, page) = legacy_fixture();
    let source = png(root.path());
    wineo_core::test_support::on_hook("library.mint", {
        let paths = paths.clone();
        move || replace_environment(&paths)
    });
    let replaced = library_id(&paths);
    assert_eq!(replaced, None);
    let outcome = write_art_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        Some(&source),
    );
    assert!(!outcome.changed());
    assert_eq!(
        outcome.error.as_deref(),
        Some("`game` changed. Artwork wasn't stored.")
    );
    assert_eq!(outcome.identity(), None);
    assert!(!paths.art_dir("game").join("grid.png").exists());
    // The replacement's own id, which the page must never take.
    assert!(library_id(&paths).is_some());
}

#[test]
fn a_page_whose_library_cant_take_an_id_keeps_its_fingerprint_and_still_writes() {
    let (root, paths, page) = legacy_fixture();
    fs::write(paths.library_file(), "schema_version = 99\n").unwrap();
    let before = fs::read(paths.library_file()).unwrap();
    let source = png(root.path());
    let outcome = write_art_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        Some(&source),
    );
    assert!(outcome.changed(), "{outcome:?}");
    assert_eq!(outcome.identity(), Some(page.identity));
    assert!(paths.art_dir("game").join("grid.png").exists());
    assert_eq!(fs::read(paths.library_file()).unwrap(), before);
}

#[cfg(target_os = "linux")]
#[test]
fn entries_left_for_an_unreadable_library_are_said_only_off_a_portable_root() {
    for portable in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let paths = Paths::select(
            move |key| (key == "HOME").then(|| home.clone().into_os_string()),
            portable.then(|| root.path().join("portable")).as_deref(),
        )
        .unwrap();
        let config = paths.environment_config("game");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        write_script(root.path().join("notepad"), "#!/bin/sh\nexit 0\n");
        fs::write(
            &config,
            format!(
                "schema_version = 1\nkind = 'native'\n[targets.alt]\nexe = '{}'\ndesktop = true\n",
                root.path().join("notepad").display()
            ),
        )
        .unwrap();
        wineo_core::library::fresh(&paths, "game").unwrap();
        let identity = EnvironmentIdentity::peek(&paths, "game").unwrap();
        break_library(&paths);
        let cache = Mutex::default();
        let said = entries_after_icon(&paths, "game", (identity, &cache), None);
        let expected = (!portable).then(|| {
            "library.toml can't be read. The desktop entries for `game` weren't updated.".to_owned()
        });
        assert_eq!(said, expected.map(Into::into), "portable {portable}");
        assert!(
            fs::read_dir(paths.applications_dir()).map_or(true, |mut dir| dir.next().is_none()),
            "portable {portable}"
        );
    }
}

#[test]
fn page_writes_that_cant_happen_give_an_old_environment_no_id() {
    let (root, paths, page) = legacy_fixture();
    fs::write(
        paths.library_file(),
        "schema_version = 1\n\n[environments.game]\nfavorite = true\n",
    )
    .unwrap();
    let before = fs::read(paths.library_file()).unwrap();
    let notes = root.path().join("notes.png");
    fs::write(&notes, b"just some notes\n").unwrap();
    // A file that won't decode, and a removal with nothing to remove.
    for path in [Some(notes.as_path()), None] {
        let outcome = write_art_for(
            &paths,
            "game",
            page_identity(&page),
            &(None, Kind::Grid),
            path,
        );
        assert!(!outcome.changed());
        assert_eq!(outcome.identity(), None);
    }
    // A use canceled before it starts.
    let token = Token::new();
    token.cancel();
    let transport = ImageApi {
        bytes: fs::read(png(root.path())).unwrap(),
        urls: Default::default(),
    };
    let outcome = use_image_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        &Api::new(&transport, "key"),
        &chosen_image(),
        |_, _| {},
        &token,
    );
    assert!(!outcome.changed());
    assert!(transport.urls.borrow().is_empty());
    // An art.toml that can't be read, for a removal.
    let art = paths.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join(art::ART_FILE), "[broken\n").unwrap();
    let outcome = write_art_for(
        &paths,
        "game",
        page_identity(&page),
        &(None, Kind::Grid),
        None,
    );
    assert!(!outcome.changed());
    assert_eq!(fs::read(paths.library_file()).unwrap(), before);
}

#[test]
fn a_row_without_art_names_its_source_in_the_language() {
    let row = RowData {
        resolved: None,
        preview: None,
        dimensions: Some((64, 32)),
        preview_error: None,
        stamp: None,
    };
    assert_eq!(source_label(&row), "None, 64x32");
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(source_label(&row), "Nothin', 64x32");
        assert_eq!(
            tr!("art-enter-path", kind = kind_key(Kind::Hero)),
            "Enter a path fer hero artwork"
        );
        assert_eq!(Showing(Some("alt".into())).to_string(), "Target: alt");
    });
}

/// Under the pseudo-locale the Art page shows only catalog text, besides
/// names, sizes, file names, and outside text: loaded, filled in with an
/// error, choosing a game, and the picker with images and an error.
#[test]
fn the_art_page_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let size = iced::Size::new(1200.0, 1600.0);
        let data = [
            "game",
            "alt",
            "art.png",
            "Pikkadu",
            "2004",
            "nettvekk",
            "ystrad",
            "the file isn't an image",
        ];
        let (_root, paths, mut page) = fixture();
        sweep.look(
            "loading",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );
        snapshot(&mut page, &paths);
        for key in [true, false] {
            sweep.look(
                &format!("loaded, key {key}"),
                page.view_with_key_availability(Palette::DARK, key),
                size,
                &data,
            );
        }
        page.game_id = Some(123);
        let _ = page.lookup_game(&paths, true);
        sweep.look(
            "looking up the game",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );
        let sequence = page.lookup_sequence;
        let _ = page.update_with_key_availability(
            &paths,
            Event::GameLoaded(sequence, 123, Err(LookupError::Other)),
            decodes(),
            true,
        );
        sweep.look(
            "a failed lookup",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );
        page.game = Some(Game {
            id: 123,
            name: "Pikkadu".into(),
            year: Some(2004),
        });
        sweep.look(
            "a picked game",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );

        let (_root, page) = rich_page("the file isn't an image");
        sweep.look(
            "every kind set",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );

        let (_root, paths, mut page) = fixture();
        let visit = load_picker(&mut page, &paths);
        sweep.look(
            "the picker",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );
        let _ = page.update(
            &paths,
            Event::Picker(visit, art_picker::Event::UseSelected(7)),
            decodes(),
        );
        sweep.look(
            "the picker using an image",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );
        let outcome = WriteOutcome::failed(crate::language::sweep::core_failure().into());
        let _ = page.update(
            &paths,
            Event::Used(page.write_sequence, visit, (None, Kind::Grid), outcome),
            decodes(),
        );
        sweep.look(
            "the picker after a refused image",
            page.view_with_key_availability(Palette::DARK, true),
            size,
            &data,
        );
        sweep.done();
    });
}

/// SteamGridDB's answers for game 7: an icon to take, a hero request that
/// fails, and no logo. A grid request has no answer, so asking for one
/// fails the kind, which is how the test sees a kind with art being fetched.
fn fill_answers() -> crate::flow::artwork::canned::Canned {
    use crate::flow::artwork::canned::{Canned, ONE_PIXEL_PNG};
    use wineo_core::steamgriddb::Filters;
    let json = |body: &str| (200, body.as_bytes().to_vec());
    let mut answers = std::collections::HashMap::new();
    for (kind, first) in [
        (
            Kind::Icon,
            r#"{"success":true,"data":[{"id":1,"url":"https://cdn.example/1"}]}"#,
        ),
        (Kind::Logo, r#"{"success":true,"data":[]}"#),
    ] {
        answers.insert(Api::images_url(7, kind, 0, Filters::Ranked), json(first));
        answers.insert(
            Api::images_url(7, kind, 1, Filters::Ranked),
            json(r#"{"success":true,"data":[]}"#),
        );
    }
    answers.insert(
        "https://cdn.example/1".to_owned(),
        (200, ONE_PIXEL_PNG.to_vec()),
    );
    Canned(Arc::new(answers), None)
}

fn fill(paths: &Paths, page: &Page, token: &Token) -> (WriteOutcome, Vec<(Kind, Saying)>) {
    fill_missing_for(
        paths,
        "game",
        page_identity(page),
        &Api::new(&fill_answers(), "key"),
        (7, "Hades"),
        token,
    )
}

#[test]
fn a_fill_stores_only_kinds_without_art_in_the_environment() {
    let (root, paths, page) = fixture();
    let source = png(root.path());
    art::set_manual(
        &paths,
        "game",
        None,
        Kind::Grid,
        &source,
        wineo_core::test_support::identity(&paths, "game"),
    )
    .unwrap();
    let grid = fs::read(paths.art_dir("game").join("grid.png")).unwrap();
    let (outcome, notes) = fill(&paths, &page, &Token::new());
    assert!(outcome.changed(), "{outcome:?}");
    assert!(outcome.error.is_none(), "{outcome:?}");
    assert_eq!(
        art::saved_game(&paths, "game").unwrap(),
        None,
        "the page's game is already recorded, so a fill records none"
    );
    assert!(paths.art_dir("game").join("icon.png").exists());
    assert_eq!(
        fs::read(paths.art_dir("game").join("grid.png")).unwrap(),
        grid,
        "art that was there stays"
    );
    // The grid has no answer, so it would have failed had it been asked for.
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert_eq!(notes[0].0, Kind::Hero, "{notes:?}");
    assert!(notes[0].1.contains("failed"), "{notes:?}");
    assert_eq!(
        notes[1],
        (Kind::Logo, "No logo artwork found for Hades".into())
    );
    assert!(
        !paths.art_dir("game").join("alt").exists(),
        "a fill never makes a target override"
    );
}

#[test]
fn a_canceled_fill_stores_nothing_and_a_replaced_environment_gets_nothing() {
    let (_root, paths, page) = fixture();
    let token = Token::new();
    token.cancel();
    let (outcome, notes) = fill(&paths, &page, &token);
    assert!(!outcome.changed() && notes.is_empty());
    assert_eq!(outcome.error.as_deref(), Some("download canceled"));
    assert!(!paths.art_dir("game").join("icon.png").exists());
    replace_environment(&paths);
    let (outcome, notes) = fill(&paths, &page, &Token::new());
    assert!(!outcome.changed() && notes.is_empty());
    let error = outcome.error.unwrap();
    assert!(error.contains("replaced"), "{error}");
    assert!(!paths.art_dir("game").join("icon.png").exists());
    assert_eq!(art::saved_game(&paths, "game").unwrap(), None);
}

#[test]
fn a_fill_canceled_after_a_kind_was_stored_still_reports_the_change() {
    let (_root, paths, page) = fixture();
    let token = Token::new();
    let stop = token.clone();
    let answers = fill_answers().on("heroes", move || stop.cancel());
    let (outcome, notes) = fill_missing_for(
        &paths,
        "game",
        page_identity(&page),
        &Api::new(&answers, "key"),
        (7, "Hades"),
        &token,
    );
    assert!(token.is_canceled());
    assert!(paths.art_dir("game").join("icon.png").exists());
    assert!(outcome.changed(), "{outcome:?}");
    assert_eq!(outcome.error.as_deref(), Some("download canceled"));
    // The kind before the cancel keeps its note, the canceled one has none.
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].0, Kind::Grid);
}

#[cfg(target_os = "linux")]
#[test]
fn a_fill_canceled_after_an_icon_was_stored_reconciles_the_desktop_entries() {
    let (root, paths, page) = fixture();
    desktop_target(&root, &paths);
    let token = Token::new();
    let stop = token.clone();
    let answers = fill_answers().on("grids", move || stop.cancel());
    let (outcome, _) = fill_missing_for(
        &paths,
        "game",
        page_identity(&page),
        &Api::new(&answers, "key"),
        (7, "Hades"),
        &token,
    );
    assert!(token.is_canceled());
    assert!(outcome.changed(), "{outcome:?}");
    assert_eq!(outcome.error.as_deref(), Some("download canceled"));
    assert!(
        paths
            .applications_dir()
            .join("wineo-game-alt.desktop")
            .exists()
    );
}

#[test]
fn a_cancel_during_the_last_kind_is_reported_without_a_note_for_it() {
    let (_root, paths, page) = fixture();
    let token = Token::new();
    let stop = token.clone();
    // The logo's empty answer comes after the cancel.
    let answers = fill_answers().on("logos", move || stop.cancel());
    let (outcome, notes) = fill_missing_for(
        &paths,
        "game",
        page_identity(&page),
        &Api::new(&answers, "key"),
        (7, "Hades"),
        &token,
    );
    assert!(token.is_canceled());
    assert_eq!(outcome.error.as_deref(), Some("download canceled"));
    assert!(outcome.changed(), "the icon was stored");
    assert!(
        notes.iter().all(|(kind, _)| *kind != Kind::Logo),
        "{notes:?}"
    );
}

#[test]
fn a_canceled_fill_still_says_its_desktop_entries_failed() {
    let (root, paths, page) = fixture();
    desktop_target(&root, &paths);
    let token = Token::new();
    let stop = token.clone();
    let library = paths.library_file();
    // The library breaks as the cancel lands, after the icon was stored.
    let answers = fill_answers().on("grids", move || {
        fs::write(&library, "[broken\n").unwrap();
        stop.cancel();
    });
    let (outcome, _) = fill_missing_for(
        &paths,
        "game",
        page_identity(&page),
        &Api::new(&answers, "key"),
        (7, "Hades"),
        &token,
    );
    assert!(paths.art_dir("game").join("icon.png").exists());
    assert_eq!(
        outcome.error,
        Some(format!(
            "download canceled\n{}",
            Guarded::Entries.unreadable("game")
        ))
        .map(Into::into)
    );
}

#[test]
fn a_fill_says_its_desktop_entries_failed_when_nothing_else_went_wrong() {
    let (root, paths, page) = fixture();
    desktop_target(&root, &paths);
    let library = paths.library_file();
    // The library breaks during the last kind, after the icon was stored.
    let answers = fill_answers().on("logos", move || fs::write(&library, "[broken\n").unwrap());
    let (outcome, _) = fill_missing_for(
        &paths,
        "game",
        page_identity(&page),
        &Api::new(&answers, "key"),
        (7, "Hades"),
        &Token::new(),
    );
    assert!(outcome.changed());
    assert_eq!(outcome.error, Some(Guarded::Entries.unreadable("game")));
}

#[test]
fn a_fill_that_finds_nothing_changes_nothing() {
    use crate::flow::artwork::canned::Canned;
    use wineo_core::steamgriddb::Filters;
    let (_root, paths, page) = fixture();
    let mut answers = std::collections::HashMap::new();
    for kind in Kind::ALL {
        for number in [0, 1] {
            answers.insert(
                Api::images_url(7, kind, number, Filters::Ranked),
                (200, br#"{"success":true,"data":[]}"#.to_vec()),
            );
        }
    }
    let answers = Canned(Arc::new(answers), None);
    let (outcome, notes) = fill_missing_for(
        &paths,
        "game",
        page_identity(&page),
        &Api::new(&answers, "key"),
        (7, "Hades"),
        &Token::new(),
    );
    assert!(!outcome.changed(), "{outcome:?}");
    assert!(outcome.error.is_none());
    assert_eq!(notes.len(), 4, "{notes:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_fill_that_stores_an_icon_reconciles_desktop_entries() {
    let (root, paths, page) = fixture();
    desktop_target(&root, &paths);
    let (outcome, _) = fill(&paths, &page, &Token::new());
    assert!(outcome.changed() && outcome.error.is_none(), "{outcome:?}");
    assert!(
        paths
            .applications_dir()
            .join("wineo-game-alt.desktop")
            .exists()
    );
}

fn fill_page() -> (tempfile::TempDir, Paths, Page) {
    let (root, paths, mut page) = fixture();
    page.game_id = Some(7);
    page.targets = vec!["alt".to_owned()];
    page.showing = Some("alt".to_owned());
    (root, paths, page)
}

#[test]
fn fetch_missing_starts_a_fill_with_a_game_even_while_showing_a_target() {
    let (_root, paths, mut page) = fill_page();
    let before = page.write_sequence;
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    assert!(page.writing && page.busy());
    assert_eq!(page.showing, None, "she shows the art being filled");
    assert_eq!(page.write_sequence, before + 1);
    assert!(page.filling.is_some());
    assert!(page.download.is_none(), "no row shows a download");
    assert!(page.change.is_none() && page.picker.is_none());
    assert!(!page.use_token().unwrap().is_canceled());
    // Nothing else starts while it runs, and a second press changes nothing.
    let sequence = page.write_sequence;
    for event in [
        Event::FetchMissing,
        Event::Find(Kind::Grid),
        Event::Change,
        Event::Remove(Kind::Grid),
        Event::Browse(Kind::Grid),
    ] {
        let _ = page.update_with_key_availability(&paths, event, decodes(), true);
    }
    assert_eq!(page.write_sequence, sequence);
    assert!(page.change.is_none() && !page.pending_fill);
}

#[test]
fn fetch_missing_needs_the_key() {
    let (_root, paths, mut page) = fill_page();
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), false);
    assert!(!page.writing && page.filling.is_none() && page.change.is_none());
    assert!(!page.pending_fill);
}

#[test]
fn cancel_stops_a_running_fill() {
    let (_root, paths, mut page) = fill_page();
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    let token = page.use_token().unwrap();
    let _ = page.update_with_key_availability(&paths, Event::CancelUse, decodes(), true);
    assert!(token.is_canceled());
}

#[test]
fn fetch_missing_without_a_game_routes_through_change_then_fills() {
    let (_root, paths, mut page) = fixture();
    page.targets = vec!["alt".to_owned()];
    page.showing = Some("alt".to_owned());
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    assert!(page.change.is_some() && page.pending_fill);
    assert!(!page.writing, "nothing runs before a game is picked");
    assert_eq!(page.showing.as_deref(), Some("alt"), "not until it starts");
    let game = Game {
        id: 9,
        name: "Hades".into(),
        year: None,
    };
    page.change.as_mut().unwrap().selected = Some(Match(game.clone()));
    let _ = page.update_with_key_availability(&paths, Event::SaveGame, decodes(), true);
    art::save_game(&paths, "game", game.id).unwrap();
    let saved = page.write_sequence;
    let _ = page.update_with_key_availability(
        &paths,
        Event::GameSaved(saved, game, Ok(()), None),
        decodes(),
        true,
    );
    assert!(page.change.is_none() && page.picker.is_none());
    assert!(!page.pending_fill);
    assert!(page.writing && page.filling.is_some());
    assert_eq!(page.showing, None);
    assert_eq!(page.write_sequence, saved + 1);
}

#[test]
fn canceling_change_or_leaving_drops_a_pending_fill() {
    for event in [Event::CancelChange, Event::Back] {
        let (_root, paths, mut page) = fixture();
        let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
        assert!(page.pending_fill);
        let _ = page.update_with_key_availability(&paths, event, decodes(), true);
        assert!(!page.pending_fill && !page.writing);
        // A game picked afterwards starts nothing.
        let game = Game {
            id: 9,
            name: "Hades".into(),
            year: None,
        };
        let _ = page.update_with_key_availability(&paths, Event::Change, decodes(), true);
        page.change.as_mut().unwrap().selected = Some(Match(game.clone()));
        let _ = page.update_with_key_availability(&paths, Event::SaveGame, decodes(), true);
        let saved = page.write_sequence;
        let _ = page.update_with_key_availability(
            &paths,
            Event::GameSaved(saved, game, Ok(()), None),
            decodes(),
            true,
        );
        assert!(!page.writing && page.filling.is_none());
    }
    let (_root, paths, mut page) = fixture();
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    page.leave();
    assert!(!page.pending_fill);
}

#[test]
fn a_fill_result_reloads_and_puts_each_kinds_note_on_its_own_row() {
    let (_root, paths, mut page) = fill_page();
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    let sequence = page.write_sequence;
    // An older fill's result is not this one's.
    let stale = Event::Filled(sequence - 1, WriteOutcome::failed("old".into()), Vec::new());
    let _ = page.update_with_key_availability(&paths, stale, decodes(), true);
    assert!(page.writing);
    let outcome = WriteOutcome {
        changed: true,
        error: None,
        identity: None,
    };
    let notes = vec![
        (Kind::Hero, "boom".into()),
        (Kind::Logo, "No logo artwork found for Hades".into()),
    ];
    let loads = page.load_sequence;
    let step = page.update_with_key_availability(
        &paths,
        Event::Filled(sequence, outcome, notes),
        decodes(),
        true,
    );
    assert!(step.changed);
    assert!(!page.writing && page.filling.is_none() && !page.busy());
    assert!(page.loading, "the rows reload");
    assert_eq!(page.load_sequence, loads + 1);
    // On the environment's rows, since the fill never touches a target's.
    assert_eq!(page.row_errors[&(None, Kind::Hero)], "boom");
    assert_eq!(
        page.row_errors[&(None, Kind::Logo)],
        "No logo artwork found for Hades"
    );
    assert!(
        !page
            .row_errors
            .contains_key(&(Some("alt".into()), Kind::Hero))
    );
    assert!(page.fill_error.is_none());
}

#[test]
fn a_fill_that_stopped_says_why_and_a_new_fill_clears_old_notes() {
    let (_root, paths, mut page) = fill_page();
    page.row_errors.insert((None, Kind::Hero), "old".into());
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    assert!(!page.row_errors.contains_key(&(None, Kind::Hero)));
    let sequence = page.write_sequence;
    let step = page.update_with_key_availability(
        &paths,
        Event::Filled(sequence, canceled_use_outcome(), Vec::new()),
        decodes(),
        true,
    );
    assert!(!step.changed);
    assert_eq!(page.fill_error.as_deref(), Some("download canceled"));
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    assert!(page.fill_error.is_none());
}

#[test]
fn fetch_missing_sits_on_the_showing_row_below_change_and_wraps_when_narrow() {
    use crate::layout_probe::probe;
    let (_root, _paths, mut page) = fixture();
    let palette = Palette::DARK;
    let fetch = natural_size(secondary_button("Fetch missing", palette).into());
    let change = natural_size(secondary_button("Change", palette).into());
    let rect = |layout: iced::advanced::Layout<'_>, size| {
        let mut found = nodes_of_size(layout, size);
        // A wrapping row around one button has the button's own bounds.
        found.dedup();
        assert_eq!(found.len(), 1, "{found:?}");
        found[0]
    };
    // Normal width: right edge to right edge with Change, on the Showing row.
    let size = iced::Size::new(900.0, 600.0);
    let mut view = page.view_with_key_availability(palette, true);
    let probe_ = probe(&mut view, size);
    drop(view);
    let layout = iced::advanced::Layout::new(&probe_.node);
    let (fetch_at, change_at) = (rect(layout, fetch), rect(layout, change));
    assert!(
        (fetch_at.x + fetch_at.width - (change_at.x + change_at.width)).abs() < 0.5,
        "{fetch_at:?} under {change_at:?}"
    );
    assert!(fetch_at.y > change_at.y + change_at.height - 0.5);
    // Narrow, with long target names: the button keeps its size and wraps.
    page.targets = vec![
        "a-rather-long-target-name".to_owned(),
        "another-quite-long-target-name".to_owned(),
        "yet-another-long-target-name".to_owned(),
    ];
    for filling in [false, true] {
        page.filling = filling.then(|| Filling {
            token: Token::new(),
            status: "Fetching missing art...".into(),
        });
        let cancel = natural_size(secondary_button("Cancel", palette).into());
        for width in [360.0_f32, 480.0, 900.0] {
            let size = iced::Size::new(width, 900.0);
            let mut view = page.view_with_key_availability(palette, true);
            let probe_ = probe(&mut view, size);
            let frame = iced::Rectangle::with_size(size);
            let case = format!("filling {filling}, {width}");
            assert!(probe_.outside(frame).is_empty(), "{case}");
            let layout = iced::advanced::Layout::new(&probe_.node);
            assert!(has_node_of_size(layout, fetch), "{case}: squeezed");
            assert_eq!(has_node_of_size(layout, cancel), filling, "{case}: Cancel");
            assert!(slivers(layout).is_empty(), "{case}");
        }
    }
    // The status and Cancel take room beside the button, which stays put at
    // the right edge.
    let at = |filling: bool, page: &mut Page| {
        page.targets.clear();
        page.filling = filling.then(|| Filling {
            token: Token::new(),
            status: "Fetching missing art...".into(),
        });
        let size = iced::Size::new(900.0, 900.0);
        let mut view = page.view_with_key_availability(palette, true);
        let probe_ = probe(&mut view, size);
        let layout = iced::advanced::Layout::new(&probe_.node);
        rect(layout, fetch)
    };
    let (idle, busy) = (at(false, &mut page), at(true, &mut page));
    assert!((idle.x + idle.width - (busy.x + busy.width)).abs() < 0.5);
    assert_eq!(idle.y, busy.y, "the row doesn't grow while she runs");
    // The status and Cancel are on the same row as the button.
    let cancel = natural_size(secondary_button("Cancel", palette).into());
    let mut view = page.view_with_key_availability(palette, true);
    let probe_ = probe(&mut view, iced::Size::new(900.0, 900.0));
    drop(view);
    let layout = iced::advanced::Layout::new(&probe_.node);
    let cancel_at = rect(layout, cancel);
    assert!(
        cancel_at.x + cancel_at.width + 8.0 <= busy.x + 0.5 && cancel_at.y == busy.y,
        "{cancel_at:?} before {busy:?}"
    );
    let status = natural_size(text("Fetching missing art...").size(12).into());
    assert!(has_node_of_size(layout, status), "the status is shown");
}

#[test]
fn fetch_missing_waits_out_another_write_without_queueing_a_fill() {
    let (_root, paths, mut page) = fixture();
    page.writing = true;
    let _ = page.update_with_key_availability(&paths, Event::FetchMissing, decodes(), true);
    assert!(!page.pending_fill && page.change.is_none() && page.filling.is_none());
}

#[test]
fn a_fill_says_the_library_couldnt_be_read_and_stores_nothing() {
    let (_root, paths, page) = fixture();
    break_library(&paths);
    let (outcome, notes) = fill(&paths, &page, &Token::new());
    assert!(!outcome.changed() && notes.is_empty());
    assert_eq!(
        outcome.error,
        Some(Into::into(library_unreadable("stored")))
    );
    assert!(!paths.art_dir("game").join("icon.png").exists());
    assert_eq!(art::saved_game(&paths, "game").unwrap(), None);
}

#[test]
fn a_second_browse_leaves_the_first_one_open() {
    let (_root, paths, mut page) = fixture();
    snapshot(&mut page, &paths);
    crate::picker::tests::browse_twice(
        &mut page,
        |page| {
            page.update(&paths, Event::Browse(Kind::Grid), decodes())
                .task
        },
        |page| page.chooser_sequence,
    );
}

#[test]
fn a_lookup_without_a_usable_key_stays_apart_from_other_failures() {
    struct Answers(Result<Option<String>, steamgriddb::KeyringError>);

    impl Keyring for Answers {
        fn get(&self) -> Result<Option<String>, steamgriddb::KeyringError> {
            self.0.clone()
        }

        fn set(&self, _key: &str) -> Result<(), steamgriddb::KeyringError> {
            unreachable!()
        }

        fn delete(&self) -> Result<bool, steamgriddb::KeyringError> {
            unreachable!()
        }
    }

    let (_root, paths, _page) = fixture();
    for answer in [
        Err(steamgriddb::KeyringError::Failed(
            wineo_core::text::Text::plain("denied"),
        )),
        Err(steamgriddb::KeyringError::Unavailable),
        Ok(Some(" ".into())),
        Ok(None),
    ] {
        assert_eq!(
            lookup_game(&paths, 123, |_| None, &Answers(answer.clone())),
            Err(LookupError::NoKey),
            "{answer:?}"
        );
    }
    // A key file that can't be read.
    fs::create_dir_all(steamgriddb::key_file(&paths)).unwrap();
    assert_eq!(
        lookup_game(&paths, 123, |_| None, &steamgriddb::NoKeyring),
        Err(LookupError::Other)
    );
}

#[test]
fn only_a_result_the_page_applies_says_the_key_works() {
    let (_root, paths, mut page) = fixture();
    page.game_id = Some(123);
    let _ = page.update_with_key_availability(&paths, Event::Change, decodes(), true);
    let _ = page.open_picker(&paths, Kind::Grid);
    page.writing = true;
    let search = page.change.as_ref().unwrap().sequence;
    let visit = page.picker_sequence;
    let list = page.picker.as_ref().unwrap().list_sequence();
    let write = page.write_sequence;

    let searched = |sequence| Event::Searched(sequence, Ok(Vec::new()));
    let listed =
        |visit, sequence| Event::Picker(visit, art_picker::Event::Listed(sequence, Ok(Vec::new())));
    let outcome = |error: Option<&str>| WriteOutcome {
        changed: false,
        error: error.map(str::to_owned).map(Into::into),
        identity: None,
    };
    let used = |sequence, error| Event::Used(sequence, visit, (None, Kind::Grid), outcome(error));
    let filled = |sequence, error| Event::Filled(sequence, outcome(error), Vec::new());
    let current = [
        searched(search),
        listed(visit, list),
        used(write, None),
        filled(write, None),
    ];
    for event in &current {
        assert!(page.used_key(event), "{event:?}");
    }
    for event in [
        searched(search + 1),
        listed(visit + 1, list),
        listed(visit, list + 1),
        used(write + 1, None),
        filled(write + 1, None),
        Event::Searched(search, Err("denied".into())),
        Event::Picker(visit, art_picker::Event::Listed(list, Err("denied".into()))),
        used(write, Some("denied")),
        filled(write, Some("denied")),
        Event::Wrote(write, (None, Kind::Grid), outcome(None)),
        Event::Change,
    ] {
        assert!(!page.used_key(&event), "{event:?}");
    }
    page.change = None;
    page.picker = None;
    page.writing = false;
    for event in &current {
        assert!(!page.used_key(event), "closed: {event:?}");
    }
}

#[test]
fn a_replaced_environments_refusals_are_worded_when_theyre_drawn() {
    use crate::language::redraw_tests::redrawn;
    let (_root, paths, page) = fixture();
    let held = (page.identity, &Mutex::default());
    replace_environment(&paths);
    let (saved, _) = save_game(&paths, "game", 77, page.identity);
    redrawn(
        &saved.unwrap_err(),
        "environment changed before its game could be saved",
        &[],
    );
    redrawn(
        &refused(&paths, "game", held, Guarded::Entries).unwrap(),
        "environment changed before desktop entries could be reconciled",
        &[],
    );
}
