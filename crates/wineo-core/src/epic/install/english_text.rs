//! What an Epic review warns about, pinned before plan 0084 (see
//! `crate::english_text`).

use super::*;

fn game(can_run_offline: bool, ownership_token: bool) -> owned::Game {
    owned::Game {
        app_name: "App".to_owned(),
        title: "Game {1}".to_owned(),
        version: Some("1".to_owned()),
        dlc: Vec::new(),
        can_run_offline,
        third_party: None,
        partner_link: None,
        ownership_token,
        images: Vec::new(),
    }
}

fn shown(game: &owned::Game, info: &Info) -> Vec<String> {
    warnings(game, info)
        .iter()
        .map(|warning| warning.to_string())
        .collect()
}

fn ships(ids: &[&str], name: Option<&str>, path: Option<&str>) -> Info {
    Info {
        prerequisite: Some(Prerequisite {
            ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            name: name.map(str::to_owned),
            path: path.map(str::to_owned),
        }),
        ..Info::default()
    }
}

#[test]
fn a_review_warns_in_a_fixed_order() {
    let plain = game(true, false);
    assert!(shown(&plain, &Info::default()).is_empty());
    assert_eq!(
        shown(
            &game(false, true),
            &ships(&["EAC_Service"], Some("Setup"), Some("Redist/setup.exe"))
        ),
        [
            "Game {1} uses Easy Anti-Cheat, which may keep it from running under Wine or Proton.",
            "Game {1} checks an Epic ownership token, which usually means Denuvo.",
            "Game {1} ships a prerequisite installer that wineo doesn't run: Redist/setup.exe.",
            "Game {1} isn't marked to run offline, so it starts only while Epic answers.",
        ]
    );
}

#[test]
fn a_prerequisite_is_named_by_its_path_its_name_or_its_ids() {
    let plain = game(true, false);
    assert_eq!(
        shown(&plain, &ships(&["a"], Some("Setup"), None)),
        ["Game {1} ships a prerequisite installer that wineo doesn't run: Setup."]
    );
    assert_eq!(
        shown(&plain, &ships(&["b", "a"], None, None)),
        ["Game {1} ships a prerequisite installer that wineo doesn't run: b, a."]
    );
}
