use std::ffi::OsString;

use super::*;

#[test]
fn remove_entry_deletes_only_where_desktop_entries_exist() {
    let root = crate::test_script::tempdir();
    let home = root.path().to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap();
    let path = root.path().join("wineo-game-game.desktop");
    fs::write(
        &path,
        "[Desktop Entry]\nName=game\nX-Wineo-Environment=game\nX-Wineo-Target=game\n",
    )
    .unwrap();
    let entry = read_entry(&path).unwrap();

    remove_entry(&paths, &entry).unwrap();

    // macOS has no desktop entries, so a file that looks like one is left.
    assert_eq!(path.exists(), !cfg!(target_os = "linux"));
}
