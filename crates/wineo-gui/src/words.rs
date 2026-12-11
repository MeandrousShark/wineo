//! Words core has for its own values, in the language showing. Core's
//! functions (`State::as_str`, `InstallReport::display`, `Platform::label`)
//! stay for core's text and its JSON; the app words the same values here.
//! Sizes, times, days, and durations come from `wineo_l10n::shared`.

use wineo_core::emulator::Emulator;
use wineo_core::hooks::Phase;
use wineo_core::operation::Operation;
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

/// Every word the list's State column can show on its own: the run states
/// but the Steam one, which is a composed line that elides by design, then
/// error, busy, and the installs a row shows (an installed game shows its
/// run state instead).
pub(crate) fn state_column_words() -> Vec<String> {
    use wineo_core::steam::AppState;
    let installs = [
        AppState::Updating,
        AppState::NotInstalled,
        AppState::Installing(None),
        AppState::InstallQueued,
        AppState::Uninstalling,
        AppState::Unavailable(std::path::PathBuf::new()),
        AppState::Unknown(String::new()),
    ];
    let mut words = vec![tr!("card-state-error"), tr!("card-state-busy")];
    words.extend(
        [
            State::Running,
            State::Starting,
            State::Exited,
            State::Failed,
            State::Stopped,
            State::Inactive,
        ]
        .map(state),
    );
    words.extend(
        installs
            .into_iter()
            .map(|app| install(&InstallReport::from(app))),
    );
    words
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
        // Core's word for an unnamed emulator is English, not a name.
        Platform::Emulated(Emulator::Other) => tr!("platform-emulated"),
        Platform::Emulated(emulator) => emulator.name().to_owned(),
    }
}

/// What holds an environment's lock, as the panel says it.
pub(crate) fn busy_with(operation: Operation) -> String {
    match operation {
        Operation::Create => tr!("busy-with-create"),
        Operation::Remove => tr!("busy-with-remove"),
        Operation::Winetricks => tr!("busy-with-winetricks"),
        Operation::Configure => tr!("busy-with-configure"),
        Operation::Launch => tr!("busy-with-launch"),
        Operation::Install => tr!("busy-with-install"),
        Operation::Cleanup => tr!("busy-with-cleanup"),
        Operation::Snapshot => tr!("busy-with-snapshot"),
        Operation::Copy => tr!("busy-with-copy"),
        Operation::Trash => tr!("busy-with-trash"),
        Operation::Migrate => tr!("busy-with-migrate"),
        Operation::Update => tr!("busy-with-update"),
        Operation::Hook(Phase::Before) => tr!("busy-before-hook"),
        Operation::Hook(Phase::After) => tr!("busy-after-hook"),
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
    // Compares core's English. The app checks for an empty path first, but
    // core cleans the path again, so a quoted blank like `" "` still gets
    // here.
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
