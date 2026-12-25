use super::*;

/// The heading says the same operation `action` does, whatever it is.
#[test]
fn a_heading_names_every_operation() {
    for kind in [
        JournalKind::Install,
        JournalKind::Update,
        JournalKind::Reinstall,
        JournalKind::Repair,
    ] {
        for recovery in [false, true] {
            assert_eq!(
                heading_of(kind, recovery, "game").to_string(),
                format!("{} game", action_of(kind, recovery))
            );
        }
    }
}

#[test]
fn a_finished_operation_says_which() {
    for (kind, recovery, said) in [
        (JournalKind::Install, false, "Updated game"),
        (
            JournalKind::Install,
            true,
            "Finished the interrupted install of game",
        ),
        (JournalKind::Update, false, "Updated game"),
        (
            JournalKind::Update,
            true,
            "Finished the interrupted update of game",
        ),
        (JournalKind::Reinstall, false, "Reinstalled game"),
        (
            JournalKind::Reinstall,
            true,
            "Finished the interrupted reinstall of game",
        ),
        (JournalKind::Repair, false, "Repaired game"),
        (
            JournalKind::Repair,
            true,
            "Finished the interrupted repair of game",
        ),
    ] {
        assert_eq!(finished_of(kind, recovery, "game").to_string(), said);
    }
}
