//! What SteamGridDB's own errors read as, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

#[test]
fn a_refusal_lists_every_error_it_gave() {
    let refused = |body: &str| {
        let error = Api::parse_answer(body.as_bytes()).unwrap_err();
        format!("{error:#}")
    };
    assert_eq!(
        refused(r#"{"success": false}"#),
        "SteamGridDB refused the request: "
    );
    assert_eq!(
        refused(r#"{"success": false, "errors": ["Game {1} not found"]}"#),
        "SteamGridDB refused the request: Game {1} not found"
    );
    assert_eq!(
        refused(r#"{"success": false, "errors": ["b", "a"]}"#),
        "SteamGridDB refused the request: b, a"
    );
}
