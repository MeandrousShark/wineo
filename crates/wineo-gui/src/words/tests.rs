use std::path::PathBuf;

use wineo_core::steam::AppState;

use super::*;

const STATES: [State; 7] = [
    State::Running,
    State::Starting,
    State::SteamRunning,
    State::Exited,
    State::Failed,
    State::Stopped,
    State::Inactive,
];

fn installs() -> Vec<InstallReport> {
    [
        AppState::Installed,
        AppState::Updating,
        AppState::NotInstalled,
        AppState::Installing(None),
        AppState::Installing(Some(42)),
        AppState::InstallQueued,
        AppState::Uninstalling,
        AppState::Unavailable(PathBuf::from("/mnt/games")),
        AppState::Unknown(wineo_core::text::Text::plain("unreadable".to_owned())),
    ]
    .into_iter()
    .map(InstallReport::from)
    .collect()
}

/// English says what core's own words say, so the app reads as it did
/// before it had catalogs.
#[test]
fn english_matches_cores_words() {
    for state in STATES {
        assert_eq!(super::state(state), state.as_str());
    }
    for report in installs() {
        assert_eq!(install(&report), report.display());
        assert_eq!(install_progress(&report), report.label());
    }
    for platform in Platform::ALL {
        assert_eq!(super::platform(platform), platform.label());
    }
    for store in Store::ALL {
        assert_eq!(super::store(store), store.label());
    }
}

#[test]
fn every_word_comes_from_the_catalogs_and_pirate_english_keeps_names() {
    // Pseudo English changes every message, so a word that skipped the
    // catalogs still reads like en-US there.
    wineo_l10n::with_language("en-x-pseudo", || {
        for state in STATES {
            assert_ne!(super::state(state), state.as_str());
        }
        for report in installs() {
            assert_ne!(install(&report), report.display());
        }
        assert_ne!(
            super::platform(Platform::Emulated(Emulator::Other)),
            Emulator::Other.name()
        );
        assert_eq!(
            super::platform(Platform::Emulated(Emulator::Dolphin)),
            "Dolphin"
        );
    });
    wineo_l10n::with_language("en-x-pirate", || {
        // State words are names, so they stay.
        for state in STATES {
            assert_eq!(super::state(state), state.as_str());
        }
        let installing = InstallReport::from(AppState::Installing(Some(42)));
        assert_eq!(install_progress(&installing), "installing 42%");
        assert_eq!(store(Store::Gog), "GOG");
        assert_eq!(
            super::platform(Platform::Emulated(Emulator::Dolphin)),
            "Dolphin"
        );
    });
}

#[test]
fn an_install_state_with_no_message_shows_as_core_names_it() {
    let report = InstallReport {
        state: "verifying",
        problem: None,
        progress: Some(10),
    };
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(install(&report), "verifying");
        assert_eq!(install_progress(&report), "verifying");
    });
}

#[test]
fn only_cores_empty_path_refusal_gets_the_apps_words() {
    assert_eq!(
        target_path_error(&ExeProblem::Empty),
        "Enter the path to the program."
    );
    assert_eq!(target_path_empty(), "Enter the path to the program.");
    assert_eq!(
        target_path_error(&ExeProblem::Missing("game.exe".into())),
        "`game.exe` does not exist"
    );
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(target_path_error(&ExeProblem::Empty), target_path_empty());
        assert_ne!(target_path_empty(), "Enter the path to the program.");
    });
}

/// The column's words are the ones the lists mark as shown, so flipping a
/// mark or dropping a state shows here (and a variant added to an enum
/// without a line fails to compile in `column_states!`).
#[test]
fn the_state_columns_words_come_from_every_state_and_install_state() {
    assert_eq!(run_states().len(), STATES.len());
    assert!(run_states().iter().all(|state| STATES.contains(state)));
    assert_eq!(install_states().len(), installs().len());
    assert_eq!(state_column_words().len(), 15);
    let words = state_column_words();
    assert!(!words.contains(&"running (started from Steam)".to_owned()));
    assert!(!words.contains(&"installed".to_owned()));
    assert!(!words.contains(&"installing 0%".to_owned()));
}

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
