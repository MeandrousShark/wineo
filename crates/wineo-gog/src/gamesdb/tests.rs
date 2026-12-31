use reqwest::Url;
use serde_json::json;

use super::*;

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("../../tests/gamesdb-fixtures/", $name, ".json"))
    };
}

fn names_of(list: &[Named]) -> Vec<&str> {
    list.iter().map(|named| named.name.as_str()).collect()
}

#[test]
fn an_epic_game_has_everything() {
    let hades = parse(fixture!("epic-Min"), Platform::Epic, "Min").unwrap();
    assert_eq!(hades.title.as_deref(), Some("Hades"));
    assert_eq!(hades.game_title.as_deref(), Some("Hades"));
    assert!(hades.summary.unwrap().starts_with("A rogue-lite hack and"));
    assert_eq!(hades.developers, ["Supergiant Games"]);
    assert_eq!(hades.publishers, ["Supergiant Games", "Netflix"]);
    assert_eq!(
        hades.genres[0],
        Named {
            id: Some(51071842242881003),
            name: "Role-playing (RPG)".into()
        }
    );
    assert_eq!(
        names_of(&hades.genres),
        [
            "Role-playing (RPG)",
            "Adventure",
            "Indie",
            "Hack and slash/Beat 'em up"
        ]
    );
    assert_eq!(names_of(&hades.themes), ["Action", "Fantasy", "Drama"]);
    assert_eq!(hades.first_release.as_deref(), Some("2020-09-17"));
    assert_eq!(hades.steam_ids, ["1145360"]);
}

#[test]
fn several_developers_and_steam_numbers_with_mistakes_come_as_they_are() {
    let fc = parse(fixture!("steam-2195250"), Platform::Steam, "2195250").unwrap();
    assert_eq!(fc.developers, ["EA Romania", "EA Vancouver"]);
    let vegas = parse(
        fixture!("epic-new-vegas"),
        Platform::Epic,
        "5daeb974a22a435988892319b3a4f476",
    )
    .unwrap();
    assert_eq!(vegas.steam_ids, ["22380", "22490", "steam_22380"]);
}

#[test]
fn the_games_first_day_goes_before_the_stores_own() {
    let quake = parse(fixture!("gog-1441704920"), Platform::Gog, "1441704920").unwrap();
    assert_eq!(quake.first_release.as_deref(), Some("1999-12-02"));
    let witcher = parse(fixture!("gog-1207664663"), Platform::Gog, "1207664663").unwrap();
    assert_eq!(witcher.first_release.as_deref(), Some("2015-05-19"));
    assert!(witcher.developers.is_empty() && witcher.steam_ids.is_empty());
}

#[test]
fn the_text_is_the_english_one_and_the_releases_own() {
    let dota = parse(fixture!("steam-570"), Platform::Steam, "570").unwrap();
    assert!(dota.summary.unwrap().contains("With regular updates"));
    let answer = |own, game| {
        json!({
            "platform_id": "gog", "external_id": "1",
            "summary": own, "game": { "summary": game },
        })
        .to_string()
    };
    for (own, game, expected) in [
        (
            json!({"*": "a", "en-US": "b"}),
            json!({"*": "c"}),
            Some("b"),
        ),
        (json!({"*": "a", "en-US": ""}), json!({"*": "c"}), Some("a")),
        (json!({}), json!({"*": "c"}), Some("c")),
        (json!(null), json!(7), None),
    ] {
        let release = parse(answer(own, game).as_bytes(), Platform::Gog, "1").unwrap();
        assert_eq!(release.summary.as_deref(), expected);
    }
}

#[test]
fn another_games_answer_and_a_wrong_shape_are_refused() {
    let hades = fixture!("epic-Min");
    assert!(parse(hades, Platform::Epic, "min").is_none());
    assert!(parse(hades, Platform::Gog, "Min").is_none());
    for bad in [
        &b"<html>"[..],
        b"",
        b"[]",
        b"null",
        br#"{"platform_id":"epic","external_id":"Min"}"#,
        br#"{"platform_id":"epic","external_id":"Min","game":[]}"#,
        br#"{"platform_id":"epic","game":{}}"#,
    ] {
        assert!(parse(bad, Platform::Epic, "Min").is_none(), "{bad:?}");
    }
}

#[test]
fn only_a_day_in_the_calendar_is_one() {
    let first = |game: &str| {
        let answer = json!({
            "platform_id": "gog", "external_id": "1",
            "first_release_date": "2020-09-17T00:00:00+0000",
            "game": {"first_release_date": game},
        });
        let release = parse(answer.to_string().as_bytes(), Platform::Gog, "1").unwrap();
        release.first_release.unwrap()
    };
    for good in ["1999-12-31", "2000-02-29", "2024-02-29", "2023-04-30"] {
        assert_eq!(first(good), good);
        assert_eq!(first(&format!("{good}T00:00:00+0000")), good);
    }
    for bad in [
        "TBD",
        "T00:00:00",
        "2019",
        "2019-01",
        "2019-1-01",
        "2019-01-1",
        "19-01-01",
        "2019-01-01-01",
        "2019-01-01 ",
        "2019-+1-01",
        "2019-00-01",
        "2019-13-01",
        "2019-01-00",
        "2019-01-32",
        "2019-04-31",
        "2019-02-29",
        "1900-02-29",
    ] {
        assert_eq!(first(bad), "2020-09-17", "{bad}");
    }
}

#[test]
fn an_odd_entry_is_left_out_and_the_rest_stay() {
    let answer = json!({
        "platform_id": "gog", "external_id": "1",
        "game": {
            "developers": [{"name": "A"}, {"name": 7}, {}, null, {"name": ""}],
            "publishers": "B",
            "genres": [{"id": "x", "name": {"*": "Card"}}, {"id": "2"}],
            "first_release_date": 7,
            "releases": [{"platform_id": "steam"}, {"external_id": "9"}],
        },
    });
    let release = parse(answer.to_string().as_bytes(), Platform::Gog, "1").unwrap();
    assert_eq!(release.developers, ["A"]);
    assert!(release.publishers.is_empty() && release.steam_ids.is_empty());
    let card = Named {
        id: None,
        name: "Card".into(),
    };
    assert_eq!(release.genres, [card]);
    assert_eq!(release.first_release, None);
}

#[test]
fn an_id_stays_one_part_of_the_path() {
    const START: &str = "https://gamesdb.gog.com/platforms/epic/external_releases/";
    assert_eq!(url(Platform::Epic, "Min").unwrap(), format!("{START}Min"));
    for (id, encoded) in [
        ("../x", "..%2Fx"),
        ("a/b", "a%2Fb"),
        ("x?y=1", "x%3Fy%3D1"),
        ("a#b", "a%23b"),
        ("a\\b", "a%5Cb"),
        ("%2e%2e", "%252e%252e"),
        ("a\tb", "a%09b"),
        (" a ", "%20a%20"),
        ("é", "%C3%A9"),
        ("...", "..."),
    ] {
        let address = url(Platform::Epic, id).unwrap();
        assert_eq!(address, format!("{START}{encoded}"));
        // What's sent is what a parser makes of it.
        assert_eq!(Url::parse(&address).unwrap().as_str(), address);
    }
    for id in ["", ".", ".."] {
        assert_eq!(url(Platform::Epic, id), None, "{id:?}");
    }
    for (platform, name) in [(Platform::Gog, "/gog/"), (Platform::Steam, "/steam/")] {
        assert!(url(platform, "7").unwrap().contains(name));
    }
}
