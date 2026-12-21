use iced::keyboard::Modifiers;

use super::*;

thread_local! {
    static PRETENDED: std::cell::Cell<Option<Keys>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn pretended() -> Option<Keys> {
    PRETENDED.get()
}

/// Runs this thread's app on `keys` until dropped, so Linux tests cover the
/// macOS shortcuts. iced's own Cmd or Ctrl stays the real platform's.
#[must_use]
pub(crate) struct Pretend(());

pub(crate) fn pretend(keys: Keys) -> Pretend {
    PRETENDED.set(Some(keys));
    Pretend(())
}

impl Drop for Pretend {
    fn drop(&mut self) {
        PRETENDED.set(None);
    }
}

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

#[test]
fn find_takes_the_other_key_on_linux_but_not_on_macos() {
    let both = Modifiers::CTRL | Modifiers::LOGO;
    assert!(Keys::LINUX.find(Modifiers::CTRL));
    assert!(Keys::LINUX.find(both));
    assert!(!Keys::LINUX.find(Modifiers::LOGO));
    assert!(Keys::MACOS.find(Modifiers::LOGO));
    assert!(!Keys::MACOS.find(both), "macOS's full screen key");
    assert!(!Keys::MACOS.find(Modifiers::CTRL));
}
