//! What choosing a system for a game says, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

#[test]
fn a_system_an_emulator_doesnt_play_is_refused_two_ways() {
    let (_root, _, home) = home();
    let refused = |emulating: &Emulating| check_system(emulating, "nes").unwrap_err().to_string();
    assert_eq!(
        refused(&picked(&home, Emulator::Dolphin)),
        "`nes` isn't a system Dolphin plays: gamecube, wii."
    );
    assert_eq!(
        refused(&picked(&home, Emulator::Cemu)),
        "`nes` isn't a system Cemu plays: wiiu."
    );
    assert_eq!(
        refused(&Emulating::Custom {
            exe: "emu".to_owned(),
            args: "{rom}".to_owned(),
        }),
        "A custom emulator has no system to choose."
    );
}
