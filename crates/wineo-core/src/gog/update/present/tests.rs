use super::*;

#[test]
fn a_heading_names_every_operation() {
    for (kind, recovery, said) in [
        (JournalKind::Install, false, "Update game"),
        (
            JournalKind::Install,
            true,
            "Finish the interrupted install of game",
        ),
        (JournalKind::Update, false, "Update game"),
        (
            JournalKind::Update,
            true,
            "Finish the interrupted update of game",
        ),
        (JournalKind::Reinstall, false, "Reinstall game"),
        (
            JournalKind::Reinstall,
            true,
            "Finish the interrupted reinstall of game",
        ),
        (JournalKind::Repair, false, "Repair game"),
        (
            JournalKind::Repair,
            true,
            "Finish the interrupted repair of game",
        ),
    ] {
        assert_eq!(heading_of(kind, recovery, "game").to_string(), said);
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

#[test]
fn a_change_from_an_unknown_version_is_said_in_words() {
    let change = change(None, "1.1");
    assert_eq!(change.to_string(), "unknown -> 1.1");
    assert_eq!(
        crate::text::said_in(
            "core-gog-version-change-unknown = { $to } FROM NOWHERE",
            change
        ),
        "1.1 FROM NOWHERE"
    );
}
