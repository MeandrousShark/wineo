//! What a start says when Epic can't be asked, pinned before plan 0084 (see
//! `crate::english_text`).

use super::*;

#[test]
fn each_reason_has_a_notice_and_a_refusal() {
    for (why, notice, refusal) in [
        (
            Why::NoAnswer(Text::plain("exit code 1: {no}").into()),
            "Epic didn't answer, so game starts offline. Online features may not work.",
            "game isn't marked to run offline, and Epic didn't answer: exit code 1: {no}",
        ),
        (
            Why::LoggedOut,
            "Not logged in to Epic, so game starts offline. Online features may not work.",
            "game isn't marked to run offline, so it needs an Epic login. Log in with wineo import epic --login.",
        ),
        (
            Why::NoLegendary,
            "Legendary isn't installed, so game starts offline. Online features may not work.",
            "game isn't marked to run offline, so it needs Legendary to start. Get it with wineo import epic --login.",
        ),
        (
            Why::NoPython,
            "Legendary needs Python 3.10 or newer, so game starts offline. Online features may not work.",
            "game isn't marked to run offline, and Epic needs Python 3.10 or newer to run Legendary.",
        ),
        (
            Why::Unusable(Text::plain("why").into()),
            "Legendary can't be used, so game starts offline. Online features may not work.",
            "game isn't marked to run offline, and Legendary can't be used: why",
        ),
    ] {
        assert_eq!(why.notice("game").to_string(), notice);
        assert_eq!(why.refusal("game").to_string(), refusal);
    }
}
