//! Whether movement animates: the saved setting, and the desktop's own
//! animation switch for when it follows the system. Reduced motion snaps
//! what moves and keeps what only fades.

use iced::Subscription;
#[cfg(target_os = "linux")]
use iced::futures::{SinkExt, Stream, StreamExt};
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

/// macOS has no portal, so the system switch reads as full motion until
/// step 11 of plan 0078 reads macOS's own.
#[cfg(target_os = "macos")]
pub(crate) fn subscription() -> Subscription<Message> {
    Subscription::none()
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
mod tests;
