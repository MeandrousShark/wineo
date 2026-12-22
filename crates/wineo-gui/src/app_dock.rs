//! Message handlers for the Dock on macOS: its events, its menu, and the
//! answer to a quit AppKit waits on.

use iced::Task;

use crate::{App, Message, dock};

impl App {
    /// Installs the Dock once the app has launched. Without it, closing the
    /// window quits, since nothing could bring it back.
    #[cfg(target_os = "macos")]
    pub(crate) fn install_dock(&mut self) -> Task<Message> {
        self.dock.installed = dock::install();
        Task::none()
    }

    /// A Dock click, row, or quit does what the tray's of the same name
    /// does. A quit also leaves AppKit waiting on the app's answer.
    pub(crate) fn dock_event(&mut self, event: dock::Event) -> Task<Message> {
        if event == dock::Event::Quit {
            // A quit whose request AppKit no longer waits on is stale.
            if !(self.dock.appkit.waiting)() {
                return Task::none();
            }
            self.dock.quit_asked = true;
            // The exit under way answers it at its last step; asking the
            // quit path again would cut its waits short.
            if self.closing || self.exiting {
                return Task::none();
            }
        } else if self.closing {
            // As the tray, whose subscription a close drops.
            return Task::none();
        }
        match dock::tray_event(&event) {
            Some(event) => self.tray_event(event),
            None => Task::none(),
        }
    }

    /// The Dock's events are heard. Never dropped once installed, since its
    /// events come from the one install, and the exit's last step still
    /// answers a quit.
    pub(crate) fn dock_listens(&self) -> bool {
        self.dock.installed
    }

    /// The light poll runs: the tray's Stop rows, the Dock's and tray's
    /// Play rows, and a hidden window's return need what runs and stopped
    /// while the rescan is paused.
    pub(crate) fn light_poll_runs(&self) -> bool {
        let tray_on = self.tray.service && self.desktop.tray;
        (tray_on || self.dock.installed) && !self.closing && !self.exiting && !self.focused
    }

    pub(crate) fn prompt_showing(&self) -> bool {
        self.close_prompt && !self.close_quietly
    }

    /// A close prompt that just came up shows a closed window, since the
    /// question needs it. With the Dock an open one is restored and focused
    /// too: it may be minimized, and AppKit waits on the answer. The tray's
    /// Quit and a passed deadline show the window themselves, which
    /// `handled` counts; this covers every other way, like a notes save
    /// finishing.
    pub(crate) fn show_raised_prompt(&mut self, handled: bool) -> Task<Message> {
        let hidden = self.main_window.is_none();
        if !handled && self.prompt_showing() && (hidden || self.dock.installed) {
            self.show_window()
        } else {
            Task::none()
        }
    }

    /// After every message: the Dock menu follows the tray's, and a quit
    /// the app's path has decided against gets its no.
    pub(crate) fn sync_dock(&mut self) {
        if !self.dock.installed {
            return;
        }
        let items = dock::items(&self.tray_menu());
        if items != self.dock.items {
            dock::set_menu(&items);
            self.dock.items = items;
        }
        if self.dock.quit_asked
            && dock::decided_against(self.close_prompt, self.closing, self.exiting)
        {
            self.dock.answer(false);
        }
    }

    /// The exit's last step. With the Dock it goes through `update`, the
    /// only place that can answer a quit AppKit waits on.
    pub(crate) fn exit_task(&self) -> Task<Message> {
        if self.dock.installed {
            Task::done(Message::Exit)
        } else {
            iced::exit()
        }
    }

    /// Answers yes to a quit AppKit waits on, which then ends the process
    /// itself; the exit watchdog, started with every exit, covers it not
    /// doing so. With nothing waiting, iced exits as usual.
    pub(crate) fn exit_answering(&mut self) -> Task<Message> {
        if self.dock.quit_asked && self.dock.answer(true) {
            Task::none()
        } else {
            iced::exit()
        }
    }
}
