use std::fs;
use std::io;

use serde_json::json;

use super::*;
use crate::epic::fake::Setup;
use crate::steamgriddb::fake::FakeApi;
use crate::steamgriddb::{self, Filters};

const APP: &str = "AppOffline";
const POSTER: &str = "https://cdn.example.invalid/tall.png";
const TITLE: &str = "Fowl Game";
const HERO: &str = "https://cdn.example.invalid/wide.png";

fn png() -> Vec<u8> {
    let mut bytes = io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 6, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn images() -> Vec<Image> {
    [
        ("DieselGameBoxTall", POSTER),
        ("DieselGameBox", HERO),
        ("Thumbnail", "https://cdn.example.invalid/thumb.png"),
    ]
    .map(|(kind, url)| Image {
        kind: kind.to_owned(),
        url: url.to_owned(),
    })
    .to_vec()
}

fn environment(setup: &Setup, name: &str, epic_id: &str) {
    let config = setup.paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        format!(
            "prefix = \"/tmp/{name}\"\nrunner = \"system\"\narch = \"win64\"\nepic_id = \"{epic_id}\"\n"
        ),
    )
    .unwrap();
}

fn request<'a>(name: &'a str, images: &'a [Image], transport: &'a FakeApi) -> Request<'a> {
    Request {
        name,
        app_name: APP,
        images,
        kinds: &Kind::ALL,
        transport,
        title: TITLE,
        steamgriddb_key: None,
        language: "english",
    }
}

fn with_key<'a>(mut request: Request<'a>) -> Request<'a> {
    request.steamgriddb_key = Some("sgdb-key");
    request
}

/// SteamGridDB's only page of `kind` for game 7.
fn serve(api: &FakeApi, kind: Kind, id: u64) {
    let url = format!("https://cdn.example/{id}");
    api.json(
        steamgriddb::Api::images_url(7, kind, 0, Filters::Ranked),
        json!([{ "id": id, "url": url, "score": 1 }]),
    );
    api.json(
        steamgriddb::Api::images_url(7, kind, 1, Filters::Ranked),
        json!([]),
    );
    api.bytes(url, &png());
}

fn search_url() -> String {
    format!("{}/search/autocomplete/Fowl%20Game", steamgriddb::API)
}

fn steamgriddb_urls(api: &FakeApi) -> Vec<String> {
    api.urls()
        .into_iter()
        .filter(|url| url.contains("steamgriddb"))
        .collect()
}

#[test]
fn each_kind_takes_its_own_epic_image() {
    let images = images();
    assert_eq!(link(&images, Kind::Grid), Some(POSTER));
    assert_eq!(link(&images, Kind::Hero), Some(HERO));
    assert_eq!(link(&images, Kind::Logo), None);
    assert_eq!(link(&images, Kind::Icon), None, "Epic has no icon");
}

#[test]
fn epic_art_fills_what_is_missing_and_is_recorded_as_epic() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    let images = images();
    let request = request("fowl", &images, &transport);
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.art, [Kind::Grid, Kind::Hero]);
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    assert_eq!(
        report.line().as_deref(),
        Some("Added Epic art: poster, hero.")
    );
    let text = fs::read_to_string(setup.paths.art_dir("fowl").join("art.toml")).unwrap();
    assert!(text.contains("epic = \"AppOffline\""), "{text}");
    let config = art::ArtConfig::load(&setup.paths.art_dir("fowl")).unwrap();
    assert_eq!(
        config.kinds[&Kind::Grid].source,
        Source::Epic(APP.to_owned())
    );

    // Art it has is kept, and nothing is fetched again.
    let again = import(&setup.paths, &request, &Token::new()).unwrap();
    assert!(again.art.is_empty());
    assert_eq!(again.line(), None);
    assert_eq!(transport.urls(), [POSTER, HERO]);
}

#[test]
fn only_the_environment_running_the_game_gets_its_art() {
    let setup = Setup::new();
    environment(&setup, "other", "AppElse");
    let transport = FakeApi::default();
    let images = images();
    let error = import(
        &setup.paths,
        &request("other", &images, &transport),
        &Token::new(),
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "other doesn't run Epic game AppOffline.");
    assert!(transport.urls().is_empty());
}

#[test]
fn a_failed_image_is_a_note() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.bytes(POSTER, b"not an image");
    transport.bytes(HERO, &png());
    let images = images();
    let report = import(
        &setup.paths,
        &request("fowl", &images, &transport),
        &Token::new(),
    )
    .unwrap();
    assert_eq!(report.art, [Kind::Hero]);
    assert_eq!(report.notes.len(), 1, "{:?}", report.notes);
    assert!(
        report.notes[0].starts_with("Couldn't fetch Epic grid artwork:"),
        "{:?}",
        report.notes
    );
}

#[test]
fn art_toml_reads_and_rejects_epic_sources() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("art.toml");
    let parsed = art::ArtConfig::parse(
        &path,
        "schema_version = 1\n[grid]\nfile = \"grid.png\"\nepic = \"Dlc Game\"\n",
    )
    .unwrap();
    assert_eq!(
        parsed.kinds[&Kind::Grid].source,
        Source::Epic("Dlc Game".to_owned())
    );
    for broken in [
        "[grid]\nfile = \"grid.png\"\nepic = \"\"\n",
        "[grid]\nfile = \"grid.png\"\nepic = \"x\"\ngog = 1\n",
    ] {
        let error = format!("{:#}", art::ArtConfig::parse(&path, broken).unwrap_err());
        assert!(
            error.contains("needs exactly one of `steamgriddb`, `manual`, `gog`, and `epic`"),
            "{error}"
        );
    }
}

#[test]
fn kinds_epic_lacks_come_from_the_saved_steamgriddb_game() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    art::save_game(&setup.paths, "fowl", 7).unwrap();
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    serve(&transport, Kind::Logo, 41);
    serve(&transport, Kind::Icon, 42);
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.art, [Kind::Grid, Kind::Hero]);
    assert_eq!(report.steamgriddb, [Kind::Icon, Kind::Logo]);
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    assert_eq!(
        report.lines(),
        [
            "Added Epic art: poster, hero.",
            "Added SteamGridDB art: logo, icon."
        ]
    );
    let config = art::ArtConfig::load(&setup.paths.art_dir("fowl")).unwrap();
    assert_eq!(
        config.kinds[&Kind::Icon].source,
        Source::SteamGridDb(42),
        "{config:?}"
    );
    assert_eq!(
        config.kinds[&Kind::Grid].source,
        Source::Epic(APP.to_owned())
    );
}

#[test]
fn the_icon_from_steamgriddb_lands_in_the_desktop_entry() {
    let setup = Setup::new();
    let prefix = setup.root.path().join("prefix");
    fs::create_dir_all(prefix.join("dosdevices")).unwrap();
    fs::create_dir_all(prefix.join("drive_c/Game")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    std::os::unix::fs::symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    fs::write(prefix.join("drive_c/Game/Game.exe"), b"").unwrap();
    let config = setup.paths.environment_config("fowl");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        format!(
            "prefix = \"{}\"\nrunner = \"wine\"\narch = \"win64\"\nepic_id = \"{APP}\"\n\n\
             [targets.game]\nexe = 'C:\\Game\\Game.exe'\ndesktop = true\n",
            prefix.display()
        ),
    )
    .unwrap();
    art::save_game(&setup.paths, "fowl", 7).unwrap();
    let transport = FakeApi::default();
    serve(&transport, Kind::Icon, 42);
    let request = Request {
        kinds: &[Kind::Icon],
        ..with_key(request("fowl", &[], &transport))
    };
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.steamgriddb, [Kind::Icon]);

    let environment = Environment::load(&setup.paths, "fowl").unwrap();
    crate::desktop::reconcile(
        &setup.paths,
        &crate::config::GlobalConfig::default(),
        &environment,
        None,
        &prefix,
    )
    .unwrap();
    let entry = fs::read_to_string(
        setup
            .paths
            .applications_dir()
            .join("wineo-fowl-game.desktop"),
    )
    .unwrap();
    assert!(entry.contains("\nIcon=wineo-fowl-game\n"), "{entry}");
}

#[test]
fn without_a_saved_game_steamgriddb_is_searched_for_the_exact_title() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    transport.json(
        search_url(),
        json!([{"id": 9, "name": "Fowl Game Demo"}, {"id": 7, "name": "fowl game"}]),
    );
    serve(&transport, Kind::Logo, 41);
    serve(&transport, Kind::Icon, 42);
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.steamgriddb, [Kind::Icon, Kind::Logo]);
    assert_eq!(art::saved_game(&setup.paths, "fowl").unwrap(), Some(7));
}

#[test]
fn a_search_with_no_exact_title_fills_nothing_and_says_so() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    transport.json(search_url(), json!([{"id": 9, "name": "Fowl Game Demo"}]));
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.art, [Kind::Grid, Kind::Hero]);
    assert!(report.steamgriddb.is_empty());
    assert_eq!(report.notes, ["SteamGridDB has no game titled Fowl Game."]);
    assert_eq!(art::saved_game(&setup.paths, "fowl").unwrap(), None);
}

#[test]
fn a_steamgriddb_failure_is_a_note_and_keeps_epics_art() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    // The search isn't answered, so it fails.
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.art, [Kind::Grid, Kind::Hero]);
    assert!(report.steamgriddb.is_empty());
    assert_eq!(report.notes.len(), 1, "{:?}", report.notes);
    assert!(
        report.notes[0].starts_with("Couldn't search SteamGridDB:"),
        "{:?}",
        report.notes
    );
    assert!(art::saved_game(&setup.paths, "fowl").unwrap().is_none());
}

#[test]
fn steamgriddb_having_nothing_for_a_kind_is_a_note() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    art::save_game(&setup.paths, "fowl", 7).unwrap();
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    transport.json(
        steamgriddb::Api::images_url(7, Kind::Logo, 0, Filters::Ranked),
        json!([]),
    );
    serve(&transport, Kind::Icon, 42);
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.steamgriddb, [Kind::Icon]);
    assert_eq!(
        report.notes,
        ["SteamGridDB has no logo artwork for Fowl Game."]
    );
}

#[test]
fn without_a_steamgriddb_key_a_missing_kind_stays_empty() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    let images = images();
    let request = request("fowl", &images, &transport);
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.art, [Kind::Grid, Kind::Hero]);
    assert!(report.steamgriddb.is_empty());
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    assert_eq!(report.lines(), ["Added Epic art: poster, hero."]);
    assert_eq!(steamgriddb_urls(&transport), Vec::<String>::new());
}

#[test]
fn a_failed_epic_image_doesnt_fall_back_to_steamgriddb() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    art::save_game(&setup.paths, "fowl", 7).unwrap();
    let transport = FakeApi::default();
    transport.bytes(POSTER, b"not an image");
    transport.bytes(HERO, &png());
    serve(&transport, Kind::Logo, 41);
    serve(&transport, Kind::Icon, 42);
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert_eq!(report.art, [Kind::Hero]);
    assert_eq!(report.steamgriddb, [Kind::Icon, Kind::Logo]);
    assert!(
        !steamgriddb_urls(&transport)
            .iter()
            .any(|url| url == &steamgriddb::Api::images_url(7, Kind::Grid, 0, Filters::Ranked)),
        "{:?}",
        transport.urls()
    );
}

#[test]
fn art_the_environment_already_has_never_asks_steamgriddb() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let dir = setup.paths.art_dir("fowl");
    fs::create_dir_all(&dir).unwrap();
    for file in ["logo.png", "icon.png"] {
        fs::write(dir.join(file), png()).unwrap();
    }
    let transport = FakeApi::default();
    transport.bytes(POSTER, &png());
    transport.bytes(HERO, &png());
    let images = images();
    let request = with_key(request("fowl", &images, &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert!(report.steamgriddb.is_empty());
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    assert_eq!(steamgriddb_urls(&transport), Vec::<String>::new());
}

#[test]
fn a_game_with_no_epic_images_gets_everything_from_steamgriddb() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    art::save_game(&setup.paths, "fowl", 7).unwrap();
    let transport = FakeApi::default();
    for (kind, id) in [
        (Kind::Grid, 40),
        (Kind::Hero, 41),
        (Kind::Logo, 42),
        (Kind::Icon, 43),
    ] {
        serve(&transport, kind, id);
    }
    let request = with_key(request("fowl", &[], &transport));
    let report = import(&setup.paths, &request, &Token::new()).unwrap();
    assert!(report.art.is_empty());
    assert_eq!(
        report.steamgriddb,
        [Kind::Icon, Kind::Grid, Kind::Hero, Kind::Logo]
    );
}

#[test]
fn a_cancel_before_the_steamgriddb_search_saves_no_game() {
    let setup = Setup::new();
    environment(&setup, "fowl", APP);
    let transport = FakeApi::default();
    transport.json(search_url(), json!([{"id": 7, "name": "Fowl Game"}]));
    let token = Token::new();
    token.cancel();
    let request = with_key(request("fowl", &[], &transport));
    let report = import(&setup.paths, &request, &token).unwrap();
    assert!(report.steamgriddb.is_empty());
    assert!(
        report
            .notes
            .contains(&"Skipped icon artwork: canceled.".to_owned()),
        "{:?}",
        report.notes
    );
    assert_eq!(art::saved_game(&setup.paths, "fowl").unwrap(), None);
}
