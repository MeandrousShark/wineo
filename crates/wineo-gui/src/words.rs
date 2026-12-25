//! Words core has for its own values, in the language showing. Core's
//! functions (`State::as_str`, `InstallReport::display`, `Platform::label`)
//! stay for core's text and its JSON; the app words the same values here.
//! Sizes, times, days, and durations come from `wineo_l10n::shared`.

use wineo_core::emulator::Emulator;
use wineo_core::hooks::Phase;
use wineo_core::import::ImportLayout;
use wineo_core::operation::Operation;
use wineo_core::report::InstallReport;
use wineo_core::runtime::State;
use wineo_core::source::{Platform, Store};
use wineo_core::steam::AppState;
use wineo_core::target_path::ExeProblem;

use crate::language::{Saying, tr};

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

/// Lists every variant of an enum once, with whether the State column shows
/// its word on its own, and makes the list and an exhaustive `match` from
/// that one place. A variant added to the enum fails to compile here until it
/// is listed, so `state_column_words` can't miss one.
macro_rules! column_states {
    ($list:ident, $shown:ident, $type:ty { $($pattern:pat => $value:expr, $in_column:expr;)+ }) => {
        fn $list() -> Vec<$type> {
            vec![$($value),+]
        }

        fn $shown(state: &$type) -> bool {
            match state {
                $($pattern => $in_column,)+
            }
        }
    };
}

// The Steam one is a composed line that elides by design.
column_states!(run_states, run_shown, State {
    State::Running => State::Running, true;
    State::Starting => State::Starting, true;
    State::SteamRunning => State::SteamRunning, false;
    State::Exited => State::Exited, true;
    State::Failed => State::Failed, true;
    State::Stopped => State::Stopped, true;
    State::Inactive => State::Inactive, true;
});

// A game Steam has installed shows its run state, and a percent is a
// composed line.
column_states!(install_states, install_shown, AppState {
    AppState::Installed => AppState::Installed, false;
    AppState::Updating => AppState::Updating, true;
    AppState::NotInstalled => AppState::NotInstalled, true;
    AppState::Installing(None) => AppState::Installing(None), true;
    AppState::Installing(Some(_)) => AppState::Installing(Some(0)), false;
    AppState::InstallQueued => AppState::InstallQueued, true;
    AppState::Uninstalling => AppState::Uninstalling, true;
    AppState::Unavailable(_) => AppState::Unavailable(std::path::PathBuf::new()), true;
    AppState::Unknown(_) => AppState::Unknown(wineo_core::text::Text::plain("")), true;
});

/// Every word the list's State column can show on its own: the run states
/// but the Steam one, error, busy, and the installs a row shows.
pub(crate) fn state_column_words() -> Vec<String> {
    let mut words = vec![tr!("card-state-error"), tr!("card-state-busy")];
    words.extend(run_states().into_iter().filter(run_shown).map(state));
    words.extend(
        install_states()
            .into_iter()
            .filter(install_shown)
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

/// How a prefix is laid out, named after what makes it that way.
pub(crate) fn prefix_layout(layout: ImportLayout) -> String {
    match layout {
        ImportLayout::Wine => tr!("prefix-layout-wine"),
        ImportLayout::Proton => tr!("prefix-layout-proton"),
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
/// was typed gets the app's words; the rest, naming what's wrong, are core's.
pub(crate) fn target_path_error(problem: &ExeProblem) -> Saying {
    match problem {
        // The app checks for an empty path first, but core cleans the path
        // again, so a quoted blank like `" "` still gets here.
        ExeProblem::Empty => Saying::said(|| tr!("target-path-empty")),
        _ => problem.message().into(),
    }
}

/// The same refusal, for the app's own check before core's.
pub(crate) fn target_path_empty() -> String {
    tr!("target-path-empty")
}

#[cfg(test)]
mod tests;
