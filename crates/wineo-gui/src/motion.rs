//! Whether movement animates: the saved setting, and the desktop's own
//! animation switch for when it follows the system. Reduced motion snaps
//! what moves and keeps what only fades.

#[cfg(target_os = "linux")]
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::{Subscription, Task};
use wineo_core::library::Motion as Setting;

use crate::Message;
use crate::language::tr;

#[cfg(target_os = "linux")]
const NAMESPACE: &str = "org.gnome.desktop.interface";
#[cfg(target_os = "linux")]
const KEY: &str = "enable-animations";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Motion {
    /// The Appearance draft's while Settings shows it, the saved one
    /// otherwise.
    pub(crate) setting: Setting,
    /// The desktop turned animations off, as the portal last said.
    pub(crate) system_reduced: bool,
}

impl Motion {
    pub(crate) fn reduced(self) -> bool {
        match self.setting {
            Setting::System => self.system_reduced,
            Setting::Full => false,
            Setting::Reduced => true,
        }
    }
}

/// macOS's reduce-motion switch, read at start, whenever the window gains
/// focus, and when the setting comes to follow the system, since nothing
/// tells the app when it changes. Linux's portal pushes changes, so it reads
/// nothing here.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reads {
    read: Option<fn() -> bool>,
    /// The last read started. An older one can finish after it.
    newest: u64,
}

impl Default for Reads {
    fn default() -> Self {
        let read: fn() -> bool = read_system;
        Self {
            read: cfg!(target_os = "macos").then_some(read),
            newest: 0,
        }
    }
}

impl Reads {
    /// Reads the switch off the UI thread, as `defaults` is a process, unless
    /// `setting` ignores it.
    pub(crate) fn start(&mut self, setting: Setting) -> Task<Message> {
        let Some(read) = self.read.filter(|_| setting == Setting::System) else {
            return Task::none();
        };
        self.newest = self.newest.wrapping_add(1);
        let sequence = self.newest;
        crate::task::blocking_value(read, move |result| {
            Message::SystemMotionRead(sequence, result.unwrap_or(false))
        })
    }

    pub(crate) fn is_newest(self, sequence: u64) -> bool {
        sequence == self.newest
    }
}

/// The dropdown's label for a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Choice(pub(crate) Setting);

impl Choice {
    pub(crate) const ALL: [Self; 3] = [
        Self(Setting::System),
        Self(Setting::Full),
        Self(Setting::Reduced),
    ];
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self.0 {
            Setting::System => tr!("settings-motion-system"),
            Setting::Full => tr!("settings-motion-full"),
            Setting::Reduced => tr!("settings-motion-reduced"),
        })
    }
}

/// GNOME's switch as the portal gave it. Anything but a readable `false`
/// means full motion.
#[cfg(target_os = "linux")]
pub(crate) fn reduced_from<E>(enabled: Result<bool, E>) -> bool {
    matches!(enabled, Ok(false))
}

/// The desktop's switch now and whenever it changes. A subscription, not a
/// boot task, so tests that run `boot` and `update` never reach the bus.
#[cfg(target_os = "linux")]
pub(crate) fn subscription() -> Subscription<Message> {
    Subscription::run(portal).map(Message::SystemMotion)
}

/// macOS has no portal, so `Reads` asks for its switch instead.
#[cfg(target_os = "macos")]
pub(crate) fn subscription() -> Subscription<Message> {
    Subscription::none()
}

/// What `defaults read com.apple.universalaccess reduceMotion` gave: it prints
/// 1 when the switch is on and 0 when it's off. A key that was never set
/// fails with nothing on stdout, and anything else unexpected reads as full
/// motion too.
fn reduced_from_defaults(succeeded: bool, stdout: &[u8]) -> bool {
    succeeded && stdout.trim_ascii() == b"1"
}

fn read_system() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "com.apple.universalaccess", "reduceMotion"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .is_ok_and(|output| reduced_from_defaults(output.status.success(), &output.stdout))
}

#[cfg(target_os = "linux")]
fn portal() -> impl Stream<Item = bool> {
    iced::stream::channel(1, async |mut output| {
        let Ok(settings) = ashpd::desktop::settings::Settings::new().await else {
            return;
        };
        // Listening first, so a flip between the read and the match rule
        // isn't missed.
        let changes = settings
            .receive_setting_changed_with_args::<bool>(NAMESPACE, KEY)
            .await;
        let now = settings.read::<bool>(NAMESPACE, KEY).await;
        let _ = output.send(reduced_from(now)).await;
        let Ok(mut changes) = changes else {
            return;
        };
        while let Some(change) = changes.next().await {
            if output.send(reduced_from(change)).await.is_err() {
                return;
            }
        }
    })
}

#[cfg(test)]
pub(crate) mod tests;
