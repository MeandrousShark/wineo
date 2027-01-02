use std::path::Path;

use super::super::saved::{Record, Said, keep};
use super::*;

const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";

fn config(text: &str) -> EnvironmentConfig {
    let text = format!("schema_version = 1\n{text}");
    EnvironmentConfig::parse(Path::new("/x/game.toml"), &text).unwrap()
}

fn setup() -> (tempfile::TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    (root, paths)
}

#[test]
fn a_number_gives_details_only_to_a_game_without_a_stores_id() {
    let (_root, paths) = setup();
    let gog = format!("{WINE}gog_id = \"1\"\n");
    let steam = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"7\"\n";
    let native = "kind = \"native\"\n";
    let native_gog = "kind = \"native\"\ngog_id = \"1\"\n";
    let gog_id = StoreId::new(Store::Gog, "1");
    let you = Some((8, NumberFrom::You));
    for (text, id, number) in [
        (WINE, Some(StoreId::steam(8)), you),
        (&gog, gog_id.clone(), you),
        (steam, Some(StoreId::steam(7)), Some((7, NumberFrom::Steam))),
        (native, None, None),
        (native_gog, gog_id, None),
    ] {
        let config = config(text);
        let game = Game::new(&config, AppId::parse("8"));
        assert_eq!(game.store_id(), id, "{text}");
        let found = game.lookup().and_then(|lookup| lookup.number(&paths));
        assert_eq!(found, number, "{text}");
        assert_eq!(Game::new(&config, None).store_id(), StoreId::of(&config));
    }
}

#[test]
fn the_title_is_the_one_steam_gave_in_the_language_or_in_english() {
    let (_root, paths) = setup();
    let number = AppId::parse("8").unwrap();
    let title = |language| steam_title(&paths, number, language);
    assert_eq!(title(Language::German), None);
    let save = |language, name: &str| {
        let record = Record {
            titles: vec![name.to_owned()],
            tags: vec![19],
            ..Record::default()
        };
        let said = Said::Known(Box::new(record));
        keep(&paths, &StoreId::steam(8), language, said, Timestamp::now());
    };
    save(Language::English, "The\u{7} Witcher");
    assert_eq!(title(Language::German).as_deref(), Some("The Witcher"));
    save(Language::German, "Der Hexer");
    assert_eq!(title(Language::German).as_deref(), Some("Der Hexer"));
    assert_eq!(title(Language::English).as_deref(), Some("The Witcher"));
}

/// The fill asks for no other once there's one.
#[test]
fn a_title_in_only_another_language_is_better_than_none() {
    let (_root, paths) = setup();
    let record = Record {
        titles: vec!["Der Hexer".into()],
        tags: vec![19],
        ..Record::default()
    };
    let said = Said::about(record);
    let id = StoreId::steam(8);
    keep(&paths, &id, Language::German, said, Timestamp::now());
    let title = steam_title(&paths, AppId::parse("8").unwrap(), Language::English);
    assert_eq!(title.as_deref(), Some("Der Hexer"));
}
