//! Words core has for its own values, in the language showing. Core's
//! functions (`State::as_str`, `InstallReport::label`, `Operation::describe`)
//! stay for core's text and its JSON; the terminal words the same values
//! here. Sizes, times, days, and durations come from `wineo_l10n::shared`.

use wineo_core::emulator::Emulator;
use wineo_core::hooks::Phase;
use wineo_core::import::ImportLayout;
use wineo_core::operation::Operation;
use wineo_core::report::InstallReport;
use wineo_core::runtime::State;
use wineo_core::source::{Platform, Source};
use wineo_core::time::Zone;

use crate::language::tr;

pub use wineo_l10n::shared::{duration_hm, relative, size};

/// Today, yesterday, or a date like `Sep 4`, in `tz`.
pub fn day_label(now: jiff::Timestamp, ts: jiff::Timestamp, tz: &dyn Zone) -> String {
    wineo_l10n::shared::day_label(now, ts, tz.zone())
}

/// `day_label`, with the year on a date from another year, like `Sep 4, 2024`.
pub fn day_label_with_year(now: jiff::Timestamp, ts: jiff::Timestamp, tz: &dyn Zone) -> String {
    wineo_l10n::shared::day_label_with_year(now, ts, tz.zone())
}

/// What an environment is doing, like `running` or `exited`.
pub fn state(state: State) -> String {
    match state {
        State::Running => tr!("state-running"),
        State::Starting => tr!("state-starting"),
        State::SteamRunning => tr!("state-steam-running"),
        State::Exited => tr!("state-exited"),
        State::Failed => tr!("state-failed"),
        State::Stopped => tr!("state-stopped"),
        State::Inactive => tr!("state-inactive"),
    }
}

/// How a prefix is laid out, named after what makes it that way.
pub(crate) fn prefix_layout(layout: ImportLayout) -> String {
    match layout {
        ImportLayout::Wine => tr!("prefix-layout-wine"),
        ImportLayout::Proton => tr!("prefix-layout-proton"),
    }
}

/// Where a game is from: its store, or what it runs on when it has none.
/// Stores and emulators keep their own names.
pub fn source(source: &Source) -> Option<String> {
    if let Some(store) = source.store {
        return Some(store.label().to_owned());
    }
    Some(match source.platform? {
        Platform::Native => tr!("platform-native"),
        Platform::Windows => tr!("platform-windows"),
        // Core's word for an unnamed emulator is English, not a name.
        Platform::Emulated(Emulator::Other) => tr!("platform-emulated"),
        Platform::Emulated(emulator) => emulator.name().to_owned(),
    })
}

/// A Steam game's install, like `not installed`.
pub fn install(install: &InstallReport) -> String {
    match install.state {
        "installed" => tr!("install-installed"),
        "updating" => tr!("install-updating"),
        "not_installed" => tr!("install-not-installed"),
        "installing" => tr!("install-installing"),
        "install_queued" => tr!("install-queued"),
        "uninstalling" => tr!("install-uninstalling"),
        "unavailable" => tr!("install-unavailable"),
        "unknown" => tr!("install-unknown"),
        // A state a newer core adds shows as core names it until it gets a
        // message here.
        _ => install.display().to_owned(),
    }
}

/// `install` with an install's percent, like `installing 42%`.
pub fn install_progress(report: &InstallReport) -> String {
    match (report.state, report.progress) {
        ("installing", Some(percent)) => tr!("install-installing-percent", percent = percent),
        _ => install(report),
    }
}

/// The operation holding an environment, by its one-word name, like
/// `create`.
pub fn operation(operation: Operation) -> String {
    match operation {
        Operation::Create => tr!("operation-create"),
        Operation::Remove => tr!("operation-remove"),
        Operation::Winetricks => tr!("operation-winetricks"),
        Operation::Configure => tr!("operation-configure"),
        Operation::Launch => tr!("operation-launch"),
        Operation::Install => tr!("operation-install"),
        Operation::Cleanup => tr!("operation-cleanup"),
        Operation::Snapshot => tr!("operation-snapshot"),
        Operation::Copy => tr!("operation-copy"),
        Operation::Trash => tr!("operation-trash"),
        Operation::Migrate => tr!("operation-migrate"),
        Operation::Update => tr!("operation-update"),
        Operation::Hook(phase) => hook(phase),
    }
}

/// A hook running, like `running its before hook`.
pub fn hook(phase: Phase) -> String {
    match phase {
        Phase::Before => tr!("operation-hook-before"),
        Phase::After => tr!("operation-hook-after"),
    }
}

/// Why an environment is busy, like `it is being created`.
pub fn busy(operation: Operation) -> String {
    match operation {
        Operation::Create => tr!("busy-create"),
        Operation::Remove => tr!("busy-remove"),
        Operation::Winetricks => tr!("busy-winetricks"),
        Operation::Configure => tr!("busy-configure"),
        Operation::Launch => tr!("busy-launch"),
        Operation::Install => tr!("busy-install"),
        Operation::Cleanup => tr!("busy-cleanup"),
        Operation::Snapshot => tr!("busy-snapshot"),
        Operation::Copy => tr!("busy-copy"),
        Operation::Trash => tr!("busy-trash"),
        Operation::Migrate => tr!("busy-migrate"),
        Operation::Update => tr!("busy-update"),
        Operation::Hook(phase) => hook(phase),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_layout_reads_from_the_catalog() {
        let named = || [ImportLayout::Wine, ImportLayout::Proton].map(prefix_layout);
        assert_eq!(named(), ["Wine", "Proton"]);
        wineo_l10n::with_language("en-x-pseudo", || {
            for shown in named() {
                assert!(shown.starts_with('['), "{shown}");
            }
        });
    }
}
