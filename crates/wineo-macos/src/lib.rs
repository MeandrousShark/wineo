//! The Dock for wineo's desktop app on macOS: the Dock icon's menu, reopening
//! on a Dock click, and Cmd+Q, logout, and shutdown going through the app's
//! own quit path.
//!
//! AppKit offers these only through the app delegate, and winit installs its
//! own delegate that implements just launch and terminate, so `install` adds
//! the missing methods to that delegate's class at runtime. On other targets
//! the crate is empty.

#[cfg(target_os = "macos")]
mod dock;

#[cfg(target_os = "macos")]
pub use dock::{
    DockItem, Event, InstallError, install, quit_waiting, reply_to_quit, set_dock_menu,
};
