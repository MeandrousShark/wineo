//! The shortcut modifier on this platform: Ctrl on Linux, Cmd on macOS.
//! `Modifiers::command()` alone isn't enough. A guard that rejects "no other
//! modifier" has to reject Super on Linux but Ctrl on macOS, where the logo
//! key is the primary one and Ctrl+click is a right click.

use iced::keyboard::Modifiers;

/// One platform's pair: the main shortcut key, and the one that turns a
/// press with the main key into something else.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Keys {
    pub(crate) primary: Modifiers,
    pub(crate) other: Modifiers,
}

impl Keys {
    pub(crate) const LINUX: Self = Self {
        primary: Modifiers::CTRL,
        other: Modifiers::LOGO,
    };
    pub(crate) const MACOS: Self = Self {
        primary: Modifiers::LOGO,
        other: Modifiers::CTRL,
    };
    pub(crate) const HERE: Self = if cfg!(target_os = "macos") {
        Self::MACOS
    } else {
        Self::LINUX
    };

    pub(crate) fn primary(self, held: Modifiers) -> bool {
        held.contains(self.primary)
    }

    pub(crate) fn primary_only(self, held: Modifiers) -> bool {
        self.primary(held) && !held.contains(self.other)
    }
}

/// The primary key alone, for tests and for code that sends a key press
/// itself.
pub(crate) const PRIMARY: Modifiers = Keys::HERE.primary;

/// The key that spoils a primary shortcut, in tests.
#[cfg(test)]
pub(crate) const OTHER: Modifiers = Keys::HERE.other;

/// The primary key is held, whatever else is.
pub(crate) fn primary(held: Modifiers) -> bool {
    Keys::HERE.primary(held)
}

/// The primary key is held and not the other one (Super on Linux, Ctrl on
/// macOS). Alt and Shift are the caller's to check.
pub(crate) fn primary_only(held: Modifiers) -> bool {
    Keys::HERE.primary_only(held)
}

#[cfg(test)]
mod tests;
