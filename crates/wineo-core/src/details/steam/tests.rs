use std::collections::BTreeMap;

use serde_json::json;

use super::*;

const ENGLISH: &[u8] = include_bytes!("../../../tests/steam-fixtures/english.json");
const GERMAN: &[u8] = include_bytes!("../../../tests/steam-fixtures/german.json");
const NO_COUNTRY: &[u8] = include_bytes!("../../../tests/steam-fixtures/no-country.json");

fn record_of(body: &[u8], id: u32) -> Record {
    match parse(body, &[id]).unwrap().remove(0) {
        (_, Said::Known(record)) => *record,
        other => panic!("{other:?}"),
    }
}

fn items(items: Value) -> Vec<u8> {
    json!({"response": {"store_items": items}})
        .to_string()
        .into_bytes()
}

#[test]
fn the_address_asks_for_all_of_it_and_always_from_the_same_country() {
    let url = Url::parse(&url(&[620, 70], Language::German)).unwrap();
    assert_eq!(url.host_str(), Some("api.steampowered.com"));
    assert_eq!(url.path(), "/IStoreBrowseService/GetItems/v1/");
    let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query.len(), 1);
    let input: Value = serde_json::from_str(&query["input_json"]).unwrap();
    assert_eq!(
        input,
        json!({
            "ids": [{"appid": 620}, {"appid": 70}],
            "context": {"language": "german", "country_code": "US"},
            "data_request": {
                "include_basic_info": true,
                "include_release": true,
                "include_tag_count": 20,
            },
        })
    );
}

#[test]
fn a_game_has_everything_in_the_language_asked_for() {
    let hades = record_of(ENGLISH, 1145360);
    assert_eq!(hades.titles, ["Hades"]);
    assert_eq!(hades.kind, Some(0));
    assert_eq!(hades.developers, ["Supergiant Games"]);
    assert_eq!(hades.publishers, ["Supergiant Games"]);
    assert_eq!(hades.tags.len(), 20);
    assert_eq!(hades.tags[..3], [42804, 3959, 1646]);
    assert_eq!(hades.released, None);
    // Early access, before the 2020 release.
    assert_eq!(hades.on_steam, Some("2019-12-10".parse().unwrap()));
    assert!(hades.summary.unwrap().starts_with("Defy the god"));
    let german = record_of(GERMAN, 1145360);
    assert!(german.summary.unwrap().starts_with("Trotze dem Totengott"));
    assert_eq!(record_of(ENGLISH, 378648).kind, Some(4));
    assert_eq!(record_of(ENGLISH, 70).summary, None);
}

#[test]
fn each_game_has_its_own_result_by_the_id_asked_for() {
    // 0 is the `appid` of the one that isn't shown.
    let said = parse(ENGLISH, &[999999999, 0, 6910, 753, 12]).unwrap();
    let ids: Vec<u32> = said.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [999999999, 0, 6910, 753, 12]);
    let left_out = Said::Failed(text!("core-details-left-out"));
    assert_eq!(said[0].1, Said::Unknown);
    assert_eq!(said[1].1, left_out);
    assert!(matches!(said[2].1, Said::Known(_)));
    // Found, and nothing in it.
    assert_eq!(said[3].1, Said::Unknown);
    assert_eq!(said[4].1, left_out);
}

#[test]
fn one_game_in_the_wrong_shape_leaves_the_others() {
    let good = json!({"id": 1, "success": 1, "tagids": [19]});
    for (bad, reason) in [
        (
            json!({"id": 2, "success": 2}),
            "the server answered with result 2 for this game",
        ),
        (
            json!({"id": 2, "success": 1, "tagids": "x"}),
            "the server's answer isn't in the form wineo expects",
        ),
        (
            json!({"id": 2, "success": 1, "basic_info": {"developers": [{}]}}),
            "the server's answer isn't in the form wineo expects",
        ),
        (
            json!({"id": 2}),
            "the server's answer isn't in the form wineo expects",
        ),
        (
            json!({"id": "2", "success": 1}),
            "the server's answer leaves this game out",
        ),
        (json!(null), "the server's answer leaves this game out"),
    ] {
        let said = parse(&items(json!([bad, good])), &[1, 2]).unwrap();
        assert!(matches!(said[0].1, Said::Known(_)));
        let Said::Failed(said) = &said[1].1 else {
            panic!("{said:?}");
        };
        assert_eq!(said.to_string(), reason);
    }
}

#[test]
fn an_item_that_names_another_game_has_failed() {
    for (success, appid, is_answer) in [
        (1, json!(1), true),
        (1, json!(null), true),
        (1, json!(2), false),
        (1, json!(0), false),
        (1, json!("1"), false),
        (15, json!(0), true),
        (15, json!(1), true),
        (15, json!(2), false),
    ] {
        let item = json!({"id": 1, "appid": appid, "success": success, "tagids": [19]});
        let said = parse(&items(json!([item])), &[1]).unwrap().remove(0).1;
        let malformed = Said::Failed(text!("core-details-malformed"));
        assert_eq!(said != malformed, is_answer, "{item}");
    }
}

#[test]
fn zero_is_never_a_game() {
    for item in [
        json!({"id": 0, "appid": 0, "success": 1, "tagids": [19]}),
        json!({"id": 0, "success": 1, "tagids": [19]}),
        json!({"id": 0, "appid": 0, "success": 15}),
    ] {
        let said = parse(&items(json!([item])), &[0]).unwrap();
        let malformed = Said::Failed(text!("core-details-malformed"));
        assert_eq!(said, [(0, malformed)], "{item}");
    }
}

#[test]
fn a_game_in_an_answer_twice_has_failed() {
    let good = json!({"id": 1, "success": 1, "tagids": [19]});
    let hidden = json!({"id": 1, "success": 15});
    let other = json!({"id": 2, "success": 15});
    for pair in [[&good, &hidden], [&hidden, &good], [&good, &good]] {
        let body = items(json!([pair[0], other, pair[1]]));
        let said = parse(&body, &[1, 2]).unwrap();
        let malformed = Said::Failed(text!("core-details-malformed"));
        assert_eq!(said, [(1, malformed), (2, Said::Unknown)]);
    }
}

#[test]
fn a_name_with_nothing_to_show_is_no_name() {
    let blank = json!([{"name": " \t"}, {"name": "\u{202e}"}, {"name": ""}]);
    let game = json!({
        "id": 1, "success": 1, "name": " ",
        "basic_info": {
            "short_description": "<p> </p>", "developers": blank, "publishers": blank,
        },
    });
    assert_eq!(
        parse(&items(json!([game])), &[1]).unwrap()[0].1,
        Said::Unknown
    );
    let mut named = game;
    named["basic_info"]["developers"][1] = json!({"name": " A\u{202e} "});
    // As it came, for whoever compares it.
    let record = record_of(&items(json!([named])), 1);
    assert_eq!(record.developers, [" A\u{202e} "]);
    assert!(record.titles.is_empty() && record.publishers.is_empty());
}

#[test]
fn an_answer_about_no_game_is_a_failure_of_the_request() {
    for body in [NO_COUNTRY, b"", b"<html>", b"[]", &items(json!([]))] {
        assert!(parse(body, &[620]).is_err());
    }
}

#[test]
fn few_tags_or_none_is_a_good_answer() {
    let info = json!({"short_description": "A game."});
    for tags in [json!(null), json!([]), json!([19, 21])] {
        let count = tags.as_array().map_or(0, Vec::len);
        let body = items(json!([
            {"id": 1, "success": 1, "tagids": tags, "basic_info": info},
        ]));
        assert_eq!(record_of(&body, 1).tags.len(), count);
    }
}

#[test]
fn dates_are_utc_days_and_the_first_on_steam_counts() {
    let released = |release: Value| {
        let body = items(json!([
            {"id": 1, "success": 1, "tagids": [19], "release": release},
        ]));
        let record = record_of(&body, 1);
        (
            record.released.map(|day| day.to_string()),
            record.on_steam.map(|day| day.to_string()),
        )
    };
    let day = |day: &str| Some(day.to_owned());
    for (release, expected) in [
        (json!({}), (None, None)),
        (json!(null), (None, None)),
        (
            json!({"steam_release_date": 0, "original_release_date": 0}),
            (None, None),
        ),
        // A second before and at midnight.
        (
            json!({"steam_release_date": 1600387199}),
            (None, day("2020-09-17")),
        ),
        (
            json!({"steam_release_date": 1600387200}),
            (None, day("2020-09-18")),
        ),
        (
            json!({"steam_release_date": 1600353507, "original_steam_release_date": 1575997560}),
            (None, day("2019-12-10")),
        ),
        (
            json!({"steam_release_date": 1186183800, "original_release_date": 835426800}),
            (day("1996-06-22"), day("2007-08-03")),
        ),
        (json!({"steam_release_date": i64::MAX}), (None, None)),
        (json!({"steam_release_date": -5}), (None, None)),
    ] {
        assert_eq!(released(release.clone()), expected, "{release}");
    }
}

/// A control character written as an entity is still taken out.
#[test]
fn a_description_is_cleaned_after_its_entities_are_decoded() {
    let body = items(json!([
        {"id": 1, "success": 1, "basic_info": {"short_description": "a&#27;[31m&#x202e;b"}},
    ]));
    assert_eq!(record_of(&body, 1).summary.as_deref(), Some("a[31mb"));
}

#[test]
fn names_are_bounded() {
    let long = "x".repeat(201);
    let many: Vec<Value> = (0..30).map(|_| json!({"name": long})).collect();
    let game = json!({
        "id": 1, "success": 1, "name": long,
        "basic_info": {"developers": many, "publishers": many},
    });
    let body = items(json!([game]));
    let record = record_of(&body, 1);
    let cut = &long[..200];
    assert_eq!(record.titles, [cut]);
    assert_eq!(record.developers, [cut; 20]);
    assert_eq!(record.publishers, [cut; 20]);
    assert_eq!(labels(&body, &[1])[&1].title.as_deref(), Some(cut));
}
