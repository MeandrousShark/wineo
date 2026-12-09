//! Words core has for its own values, in the language showing. Core's
//! functions (`State::as_str`, `InstallReport::display`, `Platform::label`)
//! stay for core's text and its JSON; the app words the same values here.
//! Sizes, times, days, and durations come from `wineo_l10n::shared`.

use wineo_core::report::InstallReport;
use wineo_core::runtime::State;
use wineo_core::source::{Platform, Store};

use crate::language::tr;

/// What an environment is doing, like `running` or `exited`.
pub(crate) fn state(state: State) -> String {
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

/// A Steam game's install, like `not installed`.
pub(crate) fn install(install: &InstallReport) -> String {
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
pub(crate) fn install_progress(report: &InstallReport) -> String {
    match (report.state, report.progress) {
        ("installing", Some(percent)) => tr!("install-installing-percent", percent = percent),
        _ => install(report),
    }
}

/// What something runs on. Emulators keep their own names.
pub(crate) fn platform(platform: Platform) -> String {
    match platform {
        Platform::Native => tr!("platform-native"),
        Platform::Windows => tr!("platform-windows"),
        Platform::Emulated(emulator) => emulator.name().to_owned(),
    }
}

/// A store, by its own name, which no language changes.
pub(crate) fn store(store: Store) -> String {
    store.label().to_owned()
}

/// Core's refusal of a path typed for a program. The one that means nothing
/// was typed gets the app's words; the rest, naming what's wrong, stay as
/// core wrote them, like its other errors.
pub(crate) fn target_path_error(error: String) -> String {
    if error == "Enter the path to the program" {
        tr!("target-path-empty")
    } else {
        error
    }
}

/// The same refusal, for the app's own check before core's.
pub(crate) fn target_path_empty() -> String {
    tr!("target-path-empty")
}

#[cfg(test)]
mod tests;
