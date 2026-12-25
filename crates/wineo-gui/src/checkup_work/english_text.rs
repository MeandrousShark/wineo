//! What Checkup says of fixes that failed or left something to tell, pinned
//! before plan 0084 (see `crate::english_text`).

use iced_runtime::Action;
use wineo_core::operation::{Locks, Operation};
use wineo_core::text::Text;

use super::*;
use crate::english_text::Home;

/// The outcome `task` ends with.
fn outcome(task: Task<Message>) -> Outcome {
    let mut found = None;
    crate::test_tasks::each_action(task, |action| {
        if let Action::Output(Message::Checkup(Event::Finished(_, result))) = action {
            found = Some(result.unwrap());
        }
    });
    found.unwrap()
}

fn state_dir(home: &Home, name: &str) -> Fix {
    std::fs::create_dir_all(home.paths.runtime_dir(name)).unwrap();
    Fix::RemoveStateDir {
        environment: name.to_owned(),
    }
}

fn failed(home: &Home, outcome: &Outcome) -> Vec<String> {
    outcome
        .failed
        .iter()
        .map(|(fix, message)| format!("{fix}: {}", home.fixed(message)))
        .collect()
}

#[test]
fn failed_fixes_keep_their_whole_reason_and_a_repair_says_what_it_did() {
    let home = Home::new();
    let library = home.paths.library_file();
    std::fs::write(
        &library,
        "[environments.game]\nfavorite = true\nfavorite true\n",
    )
    .unwrap();
    let fixes = vec![
        state_dir(&home, "busy"),
        state_dir(&home, "gone"),
        Fix::RepairLibrary,
        Fix::RecoverTrash {
            id: "20260101-000000-00000000".to_owned(),
        },
    ];
    let _busy = Locks::new(&home.paths)
        .acquire(Operation::Snapshot, "busy", &[])
        .unwrap();
    let outcome = outcome(apply(1, home.paths.clone(), fixes, Token::new()));
    assert_eq!(outcome.applied.len(), 2);
    assert_eq!(
        failed(&home, &outcome),
        [
            "Remove busy's leftover state: environment `busy` is busy: a snapshot operation is running",
            "Recover interrupted trash entry 20260101-000000-00000000: trash storage unavailable"
        ]
    );
    // The copy is named after the time.
    let stamp = std::fs::read_dir(library.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .find_map(|name| Some(name.strip_prefix("library.toml.broken-")?.to_owned()))
        .unwrap();
    let notes: Vec<String> = outcome
        .notes
        .iter()
        .map(|note| note.to_string().replace(&stamp, "TIME"))
        .collect();
    assert_eq!(
        notes,
        [
            "Recovered the one recognized entry. Some data could not be recovered.\nOriginal saved as library.toml.broken-TIME."
        ]
    );
}

#[test]
fn a_fixs_warnings_and_reasons_pass_through_unchanged() {
    let home = Home::new();
    // A folder where the file should be, which reading refuses.
    std::fs::create_dir(home.paths.global_config()).unwrap();
    let fixes = ["a", "b"].map(|name| Fix::CleanUpLostRun {
        environment: name.to_owned(),
    });
    let outcome = run_fixes(&fixes, &Token::new(), |fix, _| match fix {
        Fix::CleanUpLostRun { environment } if environment == "a" => {
            Ok(vec![Note::Warning(Text::plain("one\ntwo {three}").into())])
        }
        _ => {
            let error = wineo_core::config::GlobalConfig::load(&home.paths).unwrap_err();
            Err(anyhow::Error::from(error).context("couldn't look"))
        }
    });
    let warnings: Vec<String> = outcome
        .warnings
        .iter()
        .map(|text| text.to_string())
        .collect();
    assert_eq!(warnings, ["one\ntwo {three}"]);
    assert_eq!(
        failed(&home, &outcome),
        [
            "Clean up b's lost run: couldn't look: failed to read /CONFIG/config.toml: Is a directory (os error 21)"
        ]
    );
}

#[test]
fn a_confirmed_fix_that_fails_shows_its_whole_reason() {
    let home = Home::new();
    let fix = Fix::DeleteTrashEntry {
        id: "20260101-000000-00000000".to_owned(),
    };
    let outcome = outcome(apply_confirmed(1, home.paths.clone(), fix));
    assert_eq!(
        failed(&home, &outcome),
        ["Delete unreadable trash entry 20260101-000000-00000000: trash storage unavailable"]
    );
}

#[test]
fn a_checkup_that_cant_run_shows_its_whole_reason() {
    let home = Home::new();
    std::fs::remove_dir(home.paths.environments_dir()).unwrap();
    std::fs::write(home.paths.environments_dir(), "").unwrap();
    let mut shown = None;
    crate::test_tasks::each_action(
        check(
            Scope::Environment("missing".to_owned()),
            1,
            home.paths.clone(),
        ),
        |action| {
            if let Action::Output(Message::Checkup(Event::Checked(_, _, result))) = action {
                shown = Some(result.map(|_| ()));
            }
        },
    );
    assert_eq!(
        home.fixed(shown.unwrap().unwrap_err()),
        "environment `missing` does not exist"
    );
}
