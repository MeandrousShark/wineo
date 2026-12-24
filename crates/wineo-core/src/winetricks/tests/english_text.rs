//! What a failed verb says, by how many are left to install, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

const CHILD: &str = "winetricks::tests::english_text::failed_verbs_child";

/// The fake logs what it's told to as installed, then fails.
#[test]
fn a_failed_install_names_the_verbs_still_missing() {
    with_fake_winetricks(
        "#!/bin/sh\ncat \"$WINEPREFIX/works\" >> \"$WINEPREFIX/winetricks.log\"\nexit 1\n",
        CHILD,
    );
}

#[test]
fn failed_verbs_child() {
    let Some(root) = std::env::var_os("WINEO_WINETRICKS_PROGRESS_ROOT") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let failed = |name: &str, works: &str, wanted: &[&str]| {
        let prefix = root.join(name);
        fs::create_dir(&prefix).unwrap();
        fs::write(prefix.join("works"), works).unwrap();
        let error = install_missing(
            "game",
            &Runner::fake("test"),
            &prefix,
            &BTreeMap::new(),
            &verbs(wanted),
            1,
            &Token::new(),
            Output::Log(&prefix.join("install.log")),
            |_| {},
        )
        .unwrap_err();
        format!("{error:#}")
    };
    assert_eq!(
        failed("one", "", &["corefonts"]),
        "winetricks failed installing corefonts for game"
    );
    assert_eq!(
        failed("none", "", &["corefonts", "gdiplus", "dxvk"]),
        "winetricks failed installing corefonts and gdiplus and dxvk for game"
    );
    assert_eq!(
        failed("some", "corefonts\n", &["corefonts", "gdiplus", "dxvk"]),
        "winetricks failed installing gdiplus and dxvk for game"
    );
    // All of them made it into the log, so all are named.
    assert_eq!(
        failed("all", "corefonts\ngdiplus\n", &["corefonts", "gdiplus"]),
        "winetricks failed installing corefonts and gdiplus for game"
    );
}
