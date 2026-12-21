//! The Dock on macOS (plan 0078, Q18 and Q20): closing the window keeps the
//! app running, a Dock click reopens it, the Dock icon's menu has the tray's
//! recent Play rows and Add, and every quit AppKit asks about, logout and
//! shutdown included, goes through the app's own quit path, which answers it.
//!
//! What the Dock does is decided here on every OS, so the Linux suite covers
//! it; only the AppKit calls, through `wineo-macos`, are macOS-only.

// Off macOS nothing installs the Dock, so only tests reach most of this.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use crate::language::tr;
use crate::tray;

/// The Dock menu's Add row.
const ADD: &str = "add";
/// A Play row's id is this and the environment's name.
const PLAY: &str = "play:";

/// What the Dock asks of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// The Dock icon was clicked with no window showing.
    Reopen,
    /// A Dock menu row, by its id.
    Row(String),
    /// Cmd+Q, the app menu's or the Dock's Quit, a logout, or a shutdown.
    /// AppKit waits for the app's answer.
    Quit,
}

/// A row of the Dock menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) id: String,
    pub(crate) title: String,
}

/// AppKit's side of a quit, which tests swap for their own.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AppKit {
    /// Answers the quit AppKit waits on; false when the answer doesn't
    /// reach AppKit.
    pub(crate) reply: fn(bool) -> bool,
    /// AppKit waits on an answer nobody has given yet.
    pub(crate) waiting: fn() -> bool,
}

impl Default for AppKit {
    fn default() -> Self {
        Self {
            reply,
            waiting: quit_waiting,
        }
    }
}

/// The app's side of the Dock.
#[derive(Debug, Default)]
pub(crate) struct Dock {
    /// The Dock's methods are on AppKit's delegate. Only a successful
    /// install sets it, so tests and Linux never have it unless they say so.
    pub(crate) installed: bool,
    /// AppKit waits for the app's answer to a quit.
    pub(crate) quit_asked: bool,
    /// The rows last handed to the Dock.
    pub(crate) items: Vec<Item>,
    /// Times the window was opened or raised, so one message's handling
    /// doesn't raise it twice.
    pub(crate) shows: u64,
    pub(crate) appkit: AppKit,
    /// Every answer given, for tests on any OS.
    #[cfg(test)]
    pub(crate) answers: Vec<bool>,
}

impl Dock {
    /// Answers the quit AppKit waits on. False when the answer doesn't
    /// reach AppKit, so a yes has to exit by itself.
    pub(crate) fn answer(&mut self, quit: bool) -> bool {
        self.quit_asked = false;
        #[cfg(test)]
        self.answers.push(quit);
        (self.appkit.reply)(quit)
    }
}

/// The Dock menu from the tray's: its Play rows in order, then Add. No Stop
/// rows (Q18). AppKit's menus take `_` as it is, so titles aren't escaped
/// as the tray's are.
pub(crate) fn items(menu: &tray::Menu) -> Vec<Item> {
    let mut items: Vec<Item> = menu
        .play
        .iter()
        .map(|row| Item {
            id: format!("{PLAY}{}", row.name),
            title: tr!("tray-play", title = tray::cut_name(&row.title)),
        })
        .collect();
    items.push(Item {
        id: ADD.to_owned(),
        title: tray::add(),
    });
    items
}

/// The tray event that does what the Dock asks: a Dock click is the tray's
/// Open, a row the tray's row, and Quit the tray's Quit. None for a row id
/// the menu never had.
pub(crate) fn tray_event(event: &Event) -> Option<tray::Event> {
    match event {
        Event::Reopen => Some(tray::Event::Open),
        Event::Row(id) if id == ADD => Some(tray::Event::Add),
        Event::Row(id) => id
            .strip_prefix(PLAY)
            .map(|name| tray::Event::Play(name.to_owned())),
        Event::Quit => Some(tray::Event::Quit),
    }
}

/// Whether the app's quit path has decided against quitting: the close
/// prompt was cancelled, or a notes save failed and called the quit off.
/// That is a no to a quit AppKit waits on. The yes comes from the exit's
/// last step instead, after everything the exit waits on.
pub(crate) fn decided_against(close_prompt: bool, closing: bool, exiting: bool) -> bool {
    !close_prompt && !closing && !exiting
}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::{Mutex, PoisonError};

    use iced::futures::channel::mpsc;
    use iced::futures::{StreamExt, stream};

    use super::{Event, Item};
    use crate::Message;

    // The subscription's stream starts on iced's executor, so it takes the
    // receiver from here.
    static EVENTS: Mutex<Option<mpsc::UnboundedReceiver<Event>>> = Mutex::new(None);

    impl From<wineo_macos::Event> for Event {
        fn from(event: wineo_macos::Event) -> Self {
            match event {
                wineo_macos::Event::Reopen => Event::Reopen,
                wineo_macos::Event::MenuItem(id) => Event::Row(id),
                wineo_macos::Event::QuitRequested => Event::Quit,
            }
        }
    }

    /// Adds the Dock's methods to AppKit's delegate. Runs from `update`, on
    /// the main thread once winit has set its delegate. A failure is logged
    /// and the app goes on without the Dock.
    pub(crate) fn install() -> bool {
        let (sender, receiver) = mpsc::unbounded();
        // AppKit's callbacks only queue the event. A send fails once the
        // receiver is gone, and AppKit then doesn't wait on a quit nobody
        // hears: it's cancelled, which is safer than a yes for a logout
        // with work running.
        let installed =
            wineo_macos::install(move |event| sender.unbounded_send(Event::from(event)).is_ok());
        match installed {
            Ok(()) => {
                *EVENTS.lock().unwrap_or_else(PoisonError::into_inner) = Some(receiver);
                true
            }
            Err(error) => {
                eprintln!("wineo-gui: no Dock menu: {error}");
                false
            }
        }
    }

    /// The Dock's events, from the one install.
    pub(crate) fn events() -> stream::BoxStream<'static, Message> {
        let receiver = EVENTS.lock().unwrap_or_else(PoisonError::into_inner).take();
        match receiver {
            Some(receiver) => receiver.map(Message::Dock).boxed(),
            None => stream::empty().boxed(),
        }
    }

    pub(crate) fn set_menu(items: &[Item]) {
        wineo_macos::set_dock_menu(
            items
                .iter()
                .map(|item| wineo_macos::DockItem {
                    id: item.id.clone(),
                    title: item.title.clone(),
                })
                .collect(),
        );
    }

    pub(crate) fn reply(quit: bool) -> bool {
        wineo_macos::reply_to_quit(quit)
    }

    pub(crate) fn quit_waiting() -> bool {
        wineo_macos::quit_waiting()
    }
}

#[cfg(target_os = "macos")]
pub(crate) use mac::{events, install, quit_waiting, reply, set_menu};

#[cfg(not(target_os = "macos"))]
pub(crate) fn set_menu(_items: &[Item]) {}

#[cfg(not(target_os = "macos"))]
pub(crate) fn reply(_quit: bool) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn quit_waiting() -> bool {
    false
}

/// Off macOS nothing installs the Dock, so this is never subscribed to.
#[cfg(not(target_os = "macos"))]
fn events() -> iced::futures::stream::Empty<crate::Message> {
    iced::futures::stream::empty()
}

/// Subscribed for as long as the Dock is installed, so it starts once.
pub(crate) fn subscription() -> iced::Subscription<crate::Message> {
    iced::Subscription::run(events)
}

/// The message that installs the Dock once the app has launched, which
/// `update` is the first to run after.
pub(crate) fn boot() -> iced::Task<crate::Message> {
    #[cfg(target_os = "macos")]
    return iced::Task::done(crate::Message::DockInstall);
    #[cfg(not(target_os = "macos"))]
    iced::Task::none()
}

#[cfg(test)]
pub(crate) mod tests;
