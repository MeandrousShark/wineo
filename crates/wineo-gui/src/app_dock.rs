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
            self.dock.quit_asked = true;
        }
        match dock::tray_event(&event) {
            Some(event) => self.tray_event(event),
            None => Task::none(),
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
