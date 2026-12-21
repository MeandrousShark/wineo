use iced::keyboard::Modifiers;

use super::*;

const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;

#[test]
fn linux_takes_ctrl_and_rejects_super() {
    let keys = Keys::LINUX;
    assert!(keys.primary(Modifiers::CTRL));
    assert!(keys.primary(Modifiers::CTRL | Modifiers::LOGO));
    assert!(!keys.primary(Modifiers::LOGO));
    assert!(!keys.primary(Modifiers::empty()));
    assert!(keys.primary_only(Modifiers::CTRL));
    assert!(!keys.primary_only(Modifiers::CTRL | Modifiers::LOGO));
    assert!(!keys.primary_only(Modifiers::LOGO));
}

#[test]
fn macos_takes_cmd_and_rejects_ctrl() {
    let keys = Keys::MACOS;
    assert!(keys.primary(Modifiers::LOGO));
    assert!(keys.primary(Modifiers::LOGO | Modifiers::CTRL));
    assert!(!keys.primary(Modifiers::CTRL));
    assert!(!keys.primary(Modifiers::empty()));
    assert!(keys.primary_only(Modifiers::LOGO));
    assert!(!keys.primary_only(Modifiers::LOGO | Modifiers::CTRL));
    assert!(!keys.primary_only(Modifiers::CTRL));
}

#[test]
fn shift_and_alt_are_left_to_the_caller_on_both() {
    for keys in [Keys::LINUX, Keys::MACOS] {
        for extra in [SHIFT, ALT, SHIFT | ALT] {
            assert!(keys.primary(keys.primary | extra));
            assert!(keys.primary_only(keys.primary | extra));
            assert!(!keys.primary(extra));
        }
    }
}

#[test]
fn the_helpers_use_this_platforms_keys() {
    assert_eq!(PRIMARY, Modifiers::COMMAND);
    assert!(primary(PRIMARY));
    assert!(primary_only(PRIMARY));
    assert!(primary_only(PRIMARY | SHIFT));
    assert!(!primary_only(PRIMARY | OTHER));
    assert!(!primary(OTHER));
    assert!(!primary(Modifiers::empty()));
    // Cmd is the logo key on macOS and Ctrl is not primary there, so a raw
    // Ctrl check would pass the wrong key.
    assert_eq!(primary(Modifiers::CTRL), cfg!(not(target_os = "macos")));
    assert_eq!(primary(Modifiers::LOGO), cfg!(target_os = "macos"));
}
