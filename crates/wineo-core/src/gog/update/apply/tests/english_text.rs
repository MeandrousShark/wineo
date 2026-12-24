//! What an installer update's review and result say, pinned before plan
//! 0084 (see `crate::english_text`).

use super::*;

/// The review with a fixed folder, and with the counted sizes under fixed
/// names, since how well a package compresses isn't wineo's text.
fn rows(pending: &Pending) -> Vec<String> {
    let sized = |bytes: u64, name: &str, text: String| {
        text.replace(&crate::units::size(bytes).to_string(), name)
    };
    pending
        .review_rows(|_| "/ROOT/RimWorld".into())
        .into_iter()
        .map(|(label, value)| {
            let value = match label {
                crate::gog::update::ReviewLabel::Download => {
                    sized(pending.download_size(), "SIZE", value.to_string())
                }
                crate::gog::update::ReviewLabel::Unpacked => {
                    sized(pending.unpacked_estimate(), "SIZE", value.to_string())
                }
                _ => value.to_string(),
            };
            format!("{label:?}: {value}")
        })
        .collect()
}

fn changes(pending: &Pending, updated: &Updated) -> Vec<String> {
    pending
        .changes(updated)
        .into_iter()
        .map(|(label, change)| format!("{label}: {change}"))
        .collect()
}

fn reinstall() -> Options {
    Options {
        reinstall: true,
        ..Options::default()
    }
}

#[test]
fn an_update_shows_each_products_change() {
    let fx = installed_v1();
    ready_for_v2(&fx);
    let pending = fx.pending(true, Options::default());
    assert_eq!(pending.action().to_string(), "Update");
    assert_eq!(pending.finished().to_string(), "Updated rimworld");
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"RimWorld\"): 1.0 -> 2.0",
            "Product(\"Royalty (1233017772)\"): 1.0 -> 2.0",
            "Download: SIZE",
            "Unpacked: about SIZE (an estimate)",
        ]
    );
    let updated = fx
        .apply_with(true, &pending, &Token::new(), |_| {})
        .unwrap();
    assert_eq!(
        changes(&pending, &updated),
        ["RimWorld: 1.0 -> 2.0", "Royalty (1233017772): 1.0 -> 2.0"]
    );
}

#[test]
fn a_reinstall_says_rebuilt_unknown_or_whose_folder_it_takes() {
    let fx = Fixture::new();
    fx.offer(RIMWORLD, "RimWorld", "1.0", &base_v1());
    fx.offer(ROYALTY, "Royalty", "1.0", &royalty_v1());
    fx.migrated(&[(RIMWORLD, Some("1.0")), (ROYALTY, None)]);
    let mut state = fx.state();
    state.owner = None;
    fx.save(&state);
    let pending = fx.pending(true, reinstall());
    assert_eq!(pending.action().to_string(), "Reinstall");
    assert_eq!(pending.finished().to_string(), "Reinstalled rimworld");
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"RimWorld\"): 1.0 (rebuilt)",
            "Product(\"Royalty (1233017772)\"): unknown -> 1.0",
            "Owner: none yet, rimworld takes this folder",
            "Download: SIZE",
            "Unpacked: about SIZE (an estimate)",
        ]
    );
}

#[test]
fn a_recovery_names_the_environment_and_the_work_it_finishes() {
    let fx = installed_v1();
    ready_for_v2(&fx);
    set_failpoint_nth("update.publish.after", 4);
    fx.update_err();
    let pending = fx.pending(false, Options::default());
    assert_eq!(
        pending.action().to_string(),
        "Finish the interrupted update of"
    );
    assert_eq!(
        pending.finished().to_string(),
        "Finished the interrupted update of rimworld"
    );
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"rimworld\"): 1.0 -> 2.0",
            "Product(\"DLC (1233017772)\"): 1.0 -> 2.0",
            "Download: none, uses the packages already downloaded",
            "Unpacked: about SIZE (an estimate)",
        ]
    );

    let fx = installed_v1();
    ready_for_v2(&fx);
    set_failpoint_nth("update.publish.after", 4);
    let error = fx.try_update(reinstall()).unwrap_err();
    assert!(format!("{error:#}").contains("injected"), "{error:#}");
    let pending = fx.pending(false, Options::default());
    assert_eq!(
        pending.action().to_string(),
        "Finish the interrupted reinstall of"
    );
    assert_eq!(
        pending.finished().to_string(),
        "Finished the interrupted reinstall of rimworld"
    );
}
