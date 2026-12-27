//! What an installer update's review and result say, pinned before plan
//! 0084 (see `crate::english_text`).

use super::*;

/// The review with a fixed folder. The packages are stored uncompressed, so
/// every size is the same on any machine.
fn rows(pending: &Pending) -> Vec<String> {
    pending
        .review_rows(|_| "/ROOT/RimWorld".into())
        .into_iter()
        .map(|(label, value)| match label {
            crate::gog::update::ReviewLabel::Product(name) => {
                format!("Product({:?}): {value}", name.to_string())
            }
            label => format!("{label:?}: {value}"),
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
    assert_eq!(pending.heading().to_string(), "Update rimworld");
    assert_eq!(pending.finished().to_string(), "Updated rimworld");
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"RimWorld\"): 1.0 -> 2.0",
            "Product(\"Royalty (1233017772)\"): 1.0 -> 2.0",
            "Download: 2 MiB",
            "Unpacked: about 2 MiB (an estimate)",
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
    assert_eq!(pending.heading().to_string(), "Reinstall rimworld");
    assert_eq!(pending.finished().to_string(), "Reinstalled rimworld");
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"RimWorld\"): 1.0 (rebuilt)",
            "Product(\"Royalty (1233017772)\"): unknown -> 1.0",
            "Owner: none yet, rimworld takes this folder",
            "Download: 2 MiB",
            "Unpacked: about 2 MiB (an estimate)",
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
        pending.heading().to_string(),
        "Finish the interrupted update of rimworld"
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
            "Unpacked: about 2.9 KiB (an estimate)",
        ]
    );

    let fx = installed_v1();
    ready_for_v2(&fx);
    set_failpoint_nth("update.publish.after", 4);
    let error = fx.try_update(reinstall()).unwrap_err();
    assert!(format!("{error:#}").contains("injected"), "{error:#}");
    let pending = fx.pending(false, Options::default());
    assert_eq!(
        pending.heading().to_string(),
        "Finish the interrupted reinstall of rimworld"
    );
    assert_eq!(
        pending.finished().to_string(),
        "Finished the interrupted reinstall of rimworld"
    );
}

#[test]
fn a_stopped_install_is_finished_by_name() {
    let fx = super::install::offered();
    set_failpoint_nth("update.publish.before", 2);
    fx.install_err();
    let pending = fx.pending(false, Options::default());
    assert_eq!(
        pending.heading().to_string(),
        "Finish the interrupted install of rimworld"
    );
    assert_eq!(
        pending.finished().to_string(),
        "Finished the interrupted install of rimworld"
    );
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"rimworld\"): unknown -> 1.0",
            "Product(\"DLC (1233017772)\"): unknown -> 1.0",
            "Product(\"DLC (1827857764)\"): unknown -> 1.0",
            "Download: none, uses the packages already downloaded",
            "Unpacked: about 4.3 KiB (an estimate)"
        ]
    );
}

#[test]
fn a_product_gog_no_longer_offers_is_left_as_it_is() {
    let fx = Fixture::new();
    fx.offer(RIMWORLD, "RimWorld", "2", &[file("start.sh", "s")]);
    fx.offer(ROYALTY, "Royalty", "2", &[file("r", "r")]);
    fx.migrated(&[(RIMWORLD, Some("1")), (ROYALTY, None)]);
    let mut state = fx.state();
    state.committed.as_mut().unwrap().products[1].status = ProductStatus::Failed;
    fx.save(&state);
    fx.withdraw(ROYALTY);
    let pending = fx.pending(true, Options::default());
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"RimWorld\"): 1 -> 2",
            "Product(\"Royalty (1233017772)\"): left as it is",
            "Download: 1 MiB",
            "Unpacked: about 1 MiB (an estimate)"
        ]
    );
    let updated = fx
        .apply_with(true, &pending, &Token::new(), |_| {})
        .unwrap();
    assert_eq!(changes(&pending, &updated), ["RimWorld: 1 -> 2"]);
}

/// Its Galaxy build says nothing about an installer's version, so only the
/// new one shows.
#[test]
fn a_move_off_galaxy_shows_the_installers_version_alone() {
    use super::windows::{as_galaxy_game, installed_windows, move_options, move_plan};
    let fx = installed_windows();
    as_galaxy_game(&fx);
    let pending = move_plan(&fx, move_options());
    assert_eq!(pending.heading().to_string(), "Reinstall rimworld");
    assert_eq!(
        rows(&pending),
        [
            "Folder: /ROOT/RimWorld",
            "Product(\"RimWorld\"): 1.0",
            "Product(\"Royalty (1233017772)\"): 1.0",
            "Download: 4 MiB",
            "Unpacked: about 8 MiB (an estimate)"
        ]
    );
    let updated = fx
        .apply_with(true, &pending, &Token::new(), |_| {})
        .unwrap();
    assert_eq!(
        changes(&pending, &updated),
        ["RimWorld: 1.0", "Royalty (1233017772): 1.0"]
    );
}
