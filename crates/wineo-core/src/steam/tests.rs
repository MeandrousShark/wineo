use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::*;

const FLATPAK: &str = ".var/app/com.valvesoftware.Steam/.local/share/Steam";
const BASE: u64 = 76_561_197_960_265_728;
const UPDATING_BITS: [u32; 9] = [
    256, 512, 1024, 131_072, 262_144, 524_288, 1_048_576, 2_097_152, 4_194_304,
];

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A native install at `home` with its `steamapps` folder, and no other
/// libraries until `libraryfolders` is written.
fn native(home: &Path) -> PathBuf {
    let root = home.join(".local/share/Steam");
    fs::create_dir_all(root.join("steamapps")).unwrap();
    root
}

/// A `libraryfolders.vdf` listing `paths` as numbered libraries, each with a
/// stale `apps` list naming app 500000, which has no manifest anywhere.
fn libraryfolders(paths: &[&Path]) -> String {
    let mut text = String::from("\"libraryfolders\"\n{\n");
    for (index, path) in paths.iter().enumerate() {
        text.push_str(&format!(
            "\t\"{index}\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"label\"\t\t\"\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"500000\"\t\t\"1\"\n\t\t}}\n\t}}\n",
            path.display()
        ));
    }
    text.push_str("}\n");
    text
}

fn acf(app_id: &str, name: &str, flags: u32) -> String {
    format!(
        "\"AppState\"\n{{\n\t\"appid\"\t\t\"{app_id}\"\n\t\"Universe\"\t\t\"1\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n\t\"SizeOnDisk\"\t\t\"1024\"\n\t\"LastPlayed\"\t\t\"1700000000\"\n\t\"BytesToDownload\"\t\t\"0\"\n\t\"BytesDownloaded\"\t\t\"0\"\n\t\"BytesToStage\"\t\t\"0\"\n\t\"BytesStaged\"\t\t\"0\"\n}}\n"
    )
}

fn game(library: &Path, app_id: &str, name: &str, flags: u32) {
    write(
        &library
            .join("steamapps")
            .join(format!("appmanifest_{app_id}.acf")),
        &acf(app_id, name, flags),
    );
}

fn only(home: &Path) -> Install {
    let mut found = installs(home);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn loginusers(root: &Path, accounts: &[(u64, bool)]) {
    let mut text = String::from("\"users\"\n{\n");
    for (steam_id, recent) in accounts {
        text.push_str(&format!(
            "\t\"{steam_id}\"\n\t{{\n\t\t\"AccountName\"\t\t\"someone\"\n\t\t\"MostRecent\"\t\t\"{}\"\n\t}}\n",
            u8::from(*recent)
        ));
    }
    text.push_str("}\n");
    write(&root.join("config/loginusers.vdf"), &text);
}

fn localconfig(root: &Path, account: u64, apps: &str) {
    let text = format!(
        "\"UserLocalConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"apps\"\n\t\t\t\t{{\n{apps}\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"
    );
    write(
        &root
            .join("userdata")
            .join((account - BASE).to_string())
            .join("config/localconfig.vdf"),
        &text,
    );
}

fn app_entry(app_id: &str, playtime: &str, last_played: &str) -> String {
    format!(
        "\t\t\t\t\t\"{app_id}\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"Playtime\"\t\t\"{playtime}\"\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"{last_played}\"\n\t\t\t\t\t}}\n"
    )
}

#[test]
fn native_and_flatpak_are_both_found_and_tagged() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    native(home);
    fs::create_dir_all(home.join(FLATPAK).join("steamapps")).unwrap();

    let found = installs(home);
    let listed: Vec<(InstallKind, PathBuf)> = found
        .iter()
        .map(|install| (install.kind(), install.root().to_owned()))
        .collect();
    assert_eq!(
        listed,
        [
            (InstallKind::Native, home.join(".local/share/Steam")),
            (InstallKind::Flatpak, home.join(FLATPAK)),
        ]
    );
    let active = |preference| active_install(&found, preference).unwrap().kind();
    assert_eq!(active(None), InstallKind::Native);
    assert_eq!(active(Some(InstallKind::Native)), InstallKind::Native);
    assert_eq!(active(Some(InstallKind::Flatpak)), InstallKind::Flatpak);
}

#[test]
fn a_lone_install_is_active_whatever_the_preference() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    fs::create_dir_all(home.join(FLATPAK)).unwrap();
    let found = installs(home);
    assert_eq!(found.len(), 1);
    for preference in [None, Some(InstallKind::Native), Some(InstallKind::Flatpak)] {
        let active = active_install(&found, preference).unwrap();
        assert_eq!(active.kind(), InstallKind::Flatpak, "{preference:?}");
    }

    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    native(home);
    let found = installs(home);
    let active = active_install(&found, Some(InstallKind::Flatpak)).unwrap();
    assert_eq!(active.kind(), InstallKind::Native);

    let empty = tempfile::tempdir().unwrap();
    assert!(installs(empty.path()).is_empty());
    assert!(active_install(&[], None).is_none());
}

#[test]
fn symlinked_roots_are_one_install_under_the_first_path() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    fs::create_dir_all(home.join(".steam")).unwrap();
    symlink(&root, home.join(".steam/steam")).unwrap();
    symlink(&root, home.join(".steam/root")).unwrap();
    symlink(&root, home.join(".steam/steam-again")).unwrap();
    fs::create_dir_all(home.join(FLATPAK)).unwrap();

    let found = installs(home);
    let listed: Vec<(InstallKind, PathBuf)> = found
        .iter()
        .map(|install| (install.kind(), install.root().to_owned()))
        .collect();
    assert_eq!(
        listed,
        [
            (InstallKind::Native, home.join(".steam/root")),
            (InstallKind::Flatpak, home.join(FLATPAK)),
        ]
    );
}

#[test]
fn a_dangling_symlink_is_not_an_install() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    fs::create_dir_all(home.join(".steam")).unwrap();
    symlink(home.join("nowhere"), home.join(".steam/root")).unwrap();
    symlink(&root, home.join(".steam/steam")).unwrap();

    let install = only(home);
    assert_eq!(install.kind(), InstallKind::Native);
    assert_eq!(install.root(), home.join(".steam/steam"));
}

#[test]
fn the_root_is_always_a_library_and_unavailable_ones_are_marked() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let ok = home.join("games/ok");
    fs::create_dir_all(ok.join("steamapps")).unwrap();
    let gone = home.join("mnt/gone");
    let broken = home.join("games/broken");
    fs::create_dir_all(&broken).unwrap();
    write(&broken.join("steamapps"), "not a folder");
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root, &ok, &gone, &broken]),
    );

    let listing = libraries(&only(home));
    assert_eq!(listing.problem, None);
    let listed: Vec<(PathBuf, bool)> = listing
        .entries
        .iter()
        .map(|library| (library.path.clone(), library.available))
        .collect();
    assert_eq!(
        listed,
        [
            (root.clone(), true),
            (ok.clone(), true),
            (gone.clone(), false),
            (broken.clone(), false),
        ]
    );
}

#[test]
fn a_missing_libraryfolders_file_leaves_just_the_root() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let listing = libraries(&only(home));
    assert_eq!(listing.problem, None);
    assert_eq!(listing.entries.len(), 1);
    assert_eq!(listing.entries[0].path, root);
    assert!(listing.entries[0].available);
}

#[test]
fn an_unparsable_libraryfolders_file_is_a_problem_not_a_crash() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        "\"libraryfolders\" { \"0\" { \"path\" \"/x\"",
    );
    let install = only(home);
    let listing = libraries(&install);
    assert!(
        listing
            .problem
            .unwrap()
            .to_string()
            .contains("can't be parsed")
    );
    assert_eq!(listing.entries.len(), 1);

    // Without the list, a game that isn't in the root can't be ruled out.
    assert!(matches!(
        app_state(Some(&install), "1086940"),
        AppState::Unknown(_)
    ));
    game(&root, "1086940", "Baldur's Gate 3", 4);
    assert_eq!(app_state(Some(&install), "1086940"), AppState::Installed);
}

#[test]
fn a_stale_apps_list_is_not_trusted_either_way() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    // Listed under `apps` in libraryfolders.vdf, but with no manifest.
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root]),
    );
    // Has a manifest, but the `apps` list doesn't name it.
    game(&root, "1086940", "Baldur's Gate 3", 4);
    let install = only(home);

    let ids: Vec<String> = manifests(&install)
        .into_iter()
        .map(|entry| entry.app_id)
        .collect();
    assert_eq!(ids, ["1086940"]);
    assert_eq!(app_state(Some(&install), "500000"), AppState::NotInstalled);
    assert_eq!(app_state(Some(&install), "1086940"), AppState::Installed);
}

#[test]
fn a_malformed_manifest_only_costs_its_own_app() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    game(&root, "1070560", "Steam Linux Runtime 3.0 (sniper)", 4);
    game(&root, "1086940", "Baldur's Gate 3", 4);
    write(
        &root.join("steamapps/appmanifest_1245620.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"1245620\"\n\t\"name\" \"Broken",
    );
    game(&root, "228980", "Steamworks Common Redistributables", 4);
    write(&root.join("steamapps/appmanifest_abc.acf"), "ignored");
    write(&root.join("steamapps/notes.txt"), "ignored");
    let install = only(home);

    let entries = manifests(&install);
    let ids: Vec<&str> = entries.iter().map(|entry| entry.app_id.as_str()).collect();
    assert_eq!(ids, ["1070560", "1086940", "1245620", "228980"]);
    assert!(entries.iter().all(|entry| entry.library == root));

    let error = entries[2].manifest.as_ref().unwrap_err();
    assert!(
        error.to_string().contains("appmanifest_1245620.acf"),
        "{error}"
    );
    assert!(error.to_string().contains("line 4"), "{error}");

    let healthy: Vec<(&str, bool)> = entries
        .iter()
        .filter_map(|entry| entry.manifest.as_ref().ok())
        .map(|manifest| (manifest.name.as_str(), manifest.is_tool()))
        .collect();
    assert_eq!(
        healthy,
        [
            ("Steam Linux Runtime 3.0 (sniper)", true),
            ("Baldur's Gate 3", false),
            ("Steamworks Common Redistributables", true),
        ]
    );
    assert_eq!(
        app_state(Some(&install), "1245620"),
        AppState::Unknown(error.clone())
    );
    assert_eq!(app_state(Some(&install), "1086940"), AppState::Installed);
}

/// Puts a file's mode back when dropped, so the temporary folder can be removed
/// even when a test fails part way through.
struct Restore(PathBuf);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o644));
    }
}

#[test]
fn an_unreadable_manifest_only_costs_its_own_app() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    game(&root, "1086940", "Baldur's Gate 3", 4);
    let locked = root.join("steamapps/appmanifest_1245620.acf");
    write(&locked, &acf("1245620", "Locked", 4));
    let _restore = Restore(locked.clone());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_to_string(&locked).is_ok() {
        // Running as root, or on a filesystem that ignores modes, still reads it,
        // so there's no unreadable file to test.
        return;
    }
    let install = only(home);

    let entries = manifests(&install);
    let ids: Vec<&str> = entries.iter().map(|entry| entry.app_id.as_str()).collect();
    assert_eq!(ids, ["1086940", "1245620"]);
    assert_eq!(
        entries[0].manifest.as_ref().unwrap().state(),
        InstallState::Installed
    );
    let error = entries[1].manifest.as_ref().unwrap_err();
    assert!(
        error.to_string().contains("appmanifest_1245620.acf"),
        "{error}"
    );
    assert!(error.to_string().contains("can't be read"), "{error}");
    match app_state(Some(&install), "1245620") {
        AppState::Unknown(reason) => {
            assert!(reason.to_string().contains("can't be read"), "{reason}")
        }
        other => panic!("expected unknown, got {other:?}"),
    }
    assert_eq!(app_state(Some(&install), "1086940"), AppState::Installed);
}

#[test]
fn a_manifest_stating_another_app_id_is_an_error() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    write(
        &root.join("steamapps/appmanifest_1086940.acf"),
        &acf("999", "Other", 4),
    );
    let entries = manifests(&only(home));
    let error = entries[0].manifest.as_ref().unwrap_err();
    assert!(error.to_string().contains("says appid 999"), "{error}");
}

#[test]
fn missing_numbers_default_to_zero_and_bad_ones_fail() {
    let sparse = "\"AppState\" { \"appid\" \"1\" \"name\" \"Sparse\" \"StateFlags\" \"4\" }";
    let manifest = parse_manifest(sparse, "1").unwrap();
    assert_eq!(manifest.name, "Sparse");
    assert_eq!(manifest.install_dir, "");
    assert_eq!(manifest.size_on_disk, 0);
    assert_eq!(manifest.last_played, 0);
    assert_eq!(manifest.bytes_staged, 0);
    assert_eq!(manifest.state(), InstallState::Installed);

    let no_flags = "\"AppState\" { \"appid\" \"1\" \"name\" \"NoFlags\" }";
    assert_eq!(
        parse_manifest(no_flags, "1").unwrap_err().to_string(),
        "has no StateFlags"
    );
    let bad_size = "\"AppState\" { \"StateFlags\" \"4\" \"SizeOnDisk\" \"lots\" }";
    assert_eq!(
        parse_manifest(bad_size, "1").unwrap_err().to_string(),
        "SizeOnDisk isn't a number"
    );
    assert_eq!(
        parse_manifest("\"Other\" { }", "1")
            .unwrap_err()
            .to_string(),
        "has no AppState section"
    );
}

#[test]
fn state_flags_table() {
    let cases = [
        (0, InstallState::NotInstalled),
        (1, InstallState::NotInstalled),
        (2, InstallState::NotInstalled),
        (64, InstallState::NotInstalled),
        (2 | 64, InstallState::NotInstalled),
        (4, InstallState::Installed),
        (6, InstallState::Installed),
        (4 | 2, InstallState::Installed),
        (4 | 32, InstallState::Installed),
        (4 | 128, InstallState::Installed),
        (4 | 64, InstallState::Installed),
        (4 | 8 | 16, InstallState::Installed),
        (4 | 2 | 32 | 128, InstallState::Installed),
        (2048, InstallState::NotInstalled),
        (4 | 2048, InstallState::NotInstalled),
        (2048 | 1_048_576, InstallState::NotInstalled),
    ];
    for (flags, expected) in cases {
        assert_eq!(state_from_flags(flags), expected, "flags {flags}");
    }
    for bit in UPDATING_BITS {
        assert_eq!(state_from_flags(bit), InstallState::Updating, "bit {bit}");
        assert_eq!(
            state_from_flags(bit | 4),
            InstallState::Updating,
            "bit {bit} with FullyInstalled"
        );
        assert_eq!(
            state_from_flags(bit | 2),
            InstallState::Updating,
            "bit {bit} with UpdateRequired"
        );
    }
    assert_eq!(
        state_from_flags(4 | 256 | 1_048_576 | 4_194_304),
        InstallState::Updating
    );
}

fn counted(flags: u32, to_download: u64, downloaded: u64, to_stage: u64, staged: u64) -> Manifest {
    let text = format!(
        "\"AppState\" {{ \"appid\" \"1\" \"name\" \"Game\" \"StateFlags\" \"{flags}\" \"BytesToDownload\" \"{to_download}\" \"BytesDownloaded\" \"{downloaded}\" \"BytesToStage\" \"{to_stage}\" \"BytesStaged\" \"{staged}\" }}"
    );
    parse_manifest(&text, "1").unwrap()
}

#[test]
fn install_states_follow_the_flags() {
    let state = |flags| counted(flags, 0, 0, 0, 0).app_state();
    assert_eq!(state(0), AppState::NotInstalled);
    assert_eq!(state(1), AppState::NotInstalled);
    assert_eq!(state(64), AppState::NotInstalled);
    assert_eq!(state(2), AppState::InstallQueued);
    assert_eq!(state(2 | 64), AppState::InstallQueued);
    assert_eq!(state(4), AppState::Installed);
    assert_eq!(state(4 | 2), AppState::Installed);
    assert_eq!(state(4 | 32 | 128), AppState::Installed);
    assert_eq!(state(2048), AppState::Uninstalling);
    assert_eq!(state(4 | 2048), AppState::Uninstalling);
    assert_eq!(state(2048 | 1024), AppState::Uninstalling);
    for bit in UPDATING_BITS {
        // Not fully installed with any updating bit is an install under way.
        assert_eq!(state(bit), AppState::Installing(None), "bit {bit}");
        assert_eq!(state(bit | 2), AppState::Installing(None), "bit {bit} | 2");
        // Fully installed with one is an update of a game that's there.
        assert_eq!(state(bit | 4), AppState::Updating, "bit {bit} | 4");
        assert_eq!(state(bit | 4 | 2), AppState::Updating, "bit {bit} | 4 | 2");
    }
}

#[test]
fn a_real_install_goes_from_queued_to_installing_to_installed() {
    // Observed in step 1 of the plan: 2, then 1026 with no byte counts for a
    // few seconds, then counts, then 4. Pausing dropped the counts to 0/0.
    let steps = [
        (2, 0, 0, AppState::InstallQueued),
        (1026, 0, 0, AppState::Installing(None)),
        (1026, 306_000_000, 0, AppState::Installing(Some(0))),
        (
            1026,
            306_000_000,
            187_000_000,
            AppState::Installing(Some(61)),
        ),
        (1026, 0, 0, AppState::Installing(None)),
        (
            1026,
            306_000_000,
            306_000_000,
            AppState::Installing(Some(100)),
        ),
        (4, 0, 0, AppState::Installed),
    ];
    for (flags, to_download, downloaded, expected) in steps {
        let manifest = counted(flags, to_download, downloaded, 0, 0);
        assert_eq!(manifest.app_state(), expected, "{flags} {downloaded}");
    }
}

#[test]
fn install_percent_counts_downloading_then_staging() {
    assert_eq!(counted(1026, 0, 0, 0, 0).install_percent(), None);
    // Totals of zero never divide.
    assert_eq!(counted(1026, 0, 50, 0, 50).install_percent(), None);
    assert_eq!(counted(1026, 200, 0, 0, 0).install_percent(), Some(0));
    assert_eq!(counted(1026, 200, 50, 0, 0).install_percent(), Some(25));
    assert_eq!(counted(1026, 200, 199, 0, 0).install_percent(), Some(99));
    // Downloading is done, so staging is what is left.
    assert_eq!(
        counted(1026, 200, 200, 400, 100).install_percent(),
        Some(25)
    );
    assert_eq!(counted(1026, 200, 200, 0, 0).install_percent(), Some(100));
    // Only staging is left from the start.
    assert_eq!(counted(1026, 0, 0, 400, 300).install_percent(), Some(75));
    // A count past its total stops at 100.
    assert_eq!(
        counted(1026, 200, 900, 400, 900).install_percent(),
        Some(100)
    );
    assert_eq!(
        counted(1026, u64::MAX, u64::MAX - 1, 0, 0).install_percent(),
        Some(99)
    );
}

#[test]
fn a_staging_only_stretch_shows_progress() {
    let snapshot = |downloaded: u64, staged: u64, flags: u32| {
        let text = format!(
            "\"AppState\" {{ \"appid\" \"1086940\" \"StateFlags\" \"{flags}\" \"BytesDownloaded\" \"{downloaded}\" \"BytesStaged\" \"{staged}\" }}"
        );
        parse_manifest(&text, "1086940").unwrap().progress()
    };
    // Staging: the bytes are already downloaded, and only BytesStaged moves.
    let before = snapshot(5_000, 100, 2_097_152 | 4);
    let after = snapshot(5_000, 200, 2_097_152 | 4);
    assert!(after.progressed_since(&before));
    assert!(!before.progressed_since(&before));
    assert!(!snapshot(5_000, 50, 2_097_152 | 4).progressed_since(&before));
    assert!(snapshot(5_000, 50, 2_097_152).progressed_since(&before));

    assert!(snapshot(6_000, 100, 1_048_576).progressed_since(&before));
    assert!(snapshot(5_000, 100, 1_048_576 | 4).progressed_since(&before));
    assert!(!snapshot(4_000, 90, 2_097_152 | 4).progressed_since(&before));
}

#[test]
fn tools_are_known_ids_or_names() {
    for app_id in TOOL_APP_IDS {
        assert!(is_tool(app_id, "Anything"), "{app_id}");
    }
    for name in [
        "Proton Experimental",
        "Proton 9.0-4",
        "Steam Linux Runtime 2.0 (scout)",
        "Steamworks Shared",
    ] {
        assert!(is_tool("1", name), "{name}");
    }
    for name in [
        "Baldur's Gate 3",
        "Hades",
        "Half-Life",
        "Protonic Pulse",
        "Steamworld Dig",
    ] {
        assert!(!is_tool("1086940", name), "{name}");
    }
}

#[test]
fn app_state_covers_each_state() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let gone = home.join("mnt/gone");
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root, &gone]),
    );
    game(&root, "1", "Installed", 4);
    game(&root, "2", "Installing", 1_048_576);
    game(&root, "3", "Uninstalling", 2048 | 4);
    game(&root, "4", "Paused", 512 | 2);
    game(&root, "5", "Updating", 4 | 1_048_576);
    game(&root, "6", "Queued", 2);
    let install = only(home);
    let state = |app_id| app_state(Some(&install), app_id);

    assert_eq!(state("1"), AppState::Installed);
    assert_eq!(state("2"), AppState::Installing(None));
    assert_eq!(state("3"), AppState::Uninstalling);
    assert_eq!(state("4"), AppState::Installing(None));
    assert_eq!(state("5"), AppState::Updating);
    assert_eq!(state("6"), AppState::InstallQueued);
    assert_eq!(state("999"), AppState::Unavailable(gone.clone()));
    assert_eq!(state("500000"), AppState::Unavailable(gone));
    assert!(
        matches!(app_state(None, "1"), AppState::Unknown(text) if text.to_string().contains("isn't found"))
    );
    assert!(
        matches!(state("../1"), AppState::Unknown(text) if text.to_string().contains("isn't a Steam app id"))
    );
}

#[test]
fn an_unreadable_manifest_is_unknown_and_a_missing_one_is_not_installed() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root]),
    );
    write(
        &root.join("steamapps/appmanifest_77.acf"),
        "\"AppState\" { \"StateFlags\" \"4\"",
    );
    let install = only(home);
    match app_state(Some(&install), "77") {
        AppState::Unknown(reason) => {
            assert!(
                reason.to_string().contains("appmanifest_77.acf"),
                "{reason}"
            );
            assert!(reason.to_string().contains("never closed"), "{reason}");
        }
        other => panic!("expected unknown, got {other:?}"),
    }
    assert_eq!(app_state(Some(&install), "78"), AppState::NotInstalled);
}

#[test]
fn an_app_only_the_inactive_install_has_is_not_installed() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let native_root = native(home);
    let flatpak_root = home.join(FLATPAK);
    fs::create_dir_all(flatpak_root.join("steamapps")).unwrap();
    game(&flatpak_root, "1086940", "Baldur's Gate 3", 4);
    game(&native_root, "1245620", "Elden Ring", 4);

    let found = installs(home);
    let native_active = active_install(&found, None);
    assert_eq!(app_state(native_active, "1086940"), AppState::NotInstalled);
    assert_eq!(app_state(native_active, "1245620"), AppState::Installed);
    let flatpak_active = active_install(&found, Some(InstallKind::Flatpak));
    assert_eq!(app_state(flatpak_active, "1086940"), AppState::Installed);
    assert_eq!(app_state(flatpak_active, "1245620"), AppState::NotInstalled);
}

#[test]
fn a_mixed_fixture_lists_installs_libraries_and_manifests() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let native_root = native(home);
    let games = home.join("games/SteamLibrary");
    fs::create_dir_all(games.join("steamapps")).unwrap();
    let gone = home.join("mnt/gone");
    write(
        &native_root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&native_root, &games, &gone]),
    );
    game(&native_root, "1086940", "Baldur's Gate 3", 4);
    game(&games, "1245620", "Elden Ring", 1_048_576 | 4);
    game(&games, "1070560", "Steam Linux Runtime 3.0 (sniper)", 4);
    game(&games, "1245621", "Proton 9.0", 4);
    write(
        &games.join("steamapps/appmanifest_1300000.acf"),
        "\"AppState\" { \"StateFlags\" \"4\"",
    );
    fs::create_dir_all(home.join(".steam")).unwrap();
    symlink(&native_root, home.join(".steam/root")).unwrap();
    let flatpak_root = home.join(FLATPAK);
    fs::create_dir_all(flatpak_root.join("steamapps")).unwrap();

    let found = installs(home);
    assert_eq!(
        found.iter().map(Install::kind).collect::<Vec<_>>(),
        [InstallKind::Native, InstallKind::Flatpak]
    );
    let install = active_install(&found, None).unwrap();
    assert_eq!(install.root(), home.join(".steam/root"));

    let listing = libraries(install);
    assert_eq!(
        listing
            .entries
            .iter()
            .map(|library| (library.path.as_path(), library.available))
            .collect::<Vec<_>>(),
        [
            (install.root(), true),
            (games.as_path(), true),
            (gone.as_path(), false),
        ]
    );

    let entries = manifests(install);
    let summary: Vec<(&str, bool, bool)> = entries
        .iter()
        .map(|entry| match &entry.manifest {
            Ok(manifest) => (manifest.app_id.as_str(), true, manifest.is_tool()),
            Err(_) => (entry.app_id.as_str(), false, false),
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("1086940", true, false),
            ("1070560", true, true),
            ("1245620", true, false),
            ("1245621", true, true),
            ("1300000", false, false),
        ]
    );
    assert!(matches!(
        app_state(Some(install), "1300000"),
        AppState::Unknown(_)
    ));
    assert_eq!(app_state(Some(install), "1245620"), AppState::Updating);
    assert_eq!(app_state(Some(install), "1086940"), AppState::Installed);
    assert_eq!(
        app_state(Some(install), "9999999"),
        AppState::Unavailable(gone)
    );
}

#[test]
fn the_most_recent_account_is_the_one_read() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    loginusers(&root, &[(BASE + 1, false), (BASE + 2, true)]);
    let install = only(home);
    assert_eq!(active_account(&install).unwrap(), 2);
}

#[test]
fn a_single_account_is_used_without_a_flag() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    loginusers(&root, &[(BASE + 7, false)]);
    assert_eq!(active_account(&only(home)).unwrap(), 7);
}

#[test]
fn the_steam_id_comes_from_the_same_account_choice() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let install = only(home);
    loginusers(&root, &[(BASE + 1, false), (BASE + 2, true)]);
    assert_eq!(active_steam_id(&install).unwrap(), BASE + 2);

    loginusers(&root, &[(BASE + 1, false), (BASE + 2, false)]);
    assert_eq!(
        active_steam_id(&install).unwrap_err(),
        active_account(&install).unwrap_err()
    );
}

#[test]
fn accounts_that_cannot_be_told_apart_are_unknown() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let install = only(home);
    assert!(
        active_account(&install)
            .unwrap_err()
            .to_string()
            .contains("can't be read")
    );
    assert!(matches!(playtime(&install, "1"), Playtime::Unknown(_)));

    loginusers(&root, &[]);
    assert_eq!(
        active_account(&install).unwrap_err().to_string(),
        "Steam has no logged-in account"
    );

    loginusers(&root, &[(BASE + 1, false), (BASE + 2, false)]);
    assert_eq!(
        active_account(&install).unwrap_err().to_string(),
        "Steam doesn't say which account was used last"
    );
    assert!(matches!(playtime(&install, "1"), Playtime::Unknown(_)));
}

#[test]
fn playtime_is_known_zero_or_unknown() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    loginusers(&root, &[(BASE + 1, true), (BASE + 2, false)]);
    let install = only(home);

    let apps = format!(
        "{}{}",
        app_entry("1086940", "90", "1700000000"),
        app_entry("1245620", "0", "0")
    );
    localconfig(&root, BASE + 1, &apps);
    assert_eq!(
        playtime(&install, "1086940"),
        Playtime::Known {
            seconds: 5400,
            last_played: Some(1_700_000_000),
        }
    );
    assert_eq!(
        playtime(&install, "1245620"),
        Playtime::Known {
            seconds: 0,
            last_played: None,
        }
    );
    assert_eq!(
        playtime(&install, "1300000"),
        Playtime::Known {
            seconds: 0,
            last_played: None,
        }
    );

    // Only the most recent account's file counts, and it's missing for this one.
    localconfig(&root, BASE + 2, &app_entry("1086940", "600", "1"));
    fs::remove_file(root.join("userdata/1/config/localconfig.vdf")).unwrap();
    assert!(
        matches!(playtime(&install, "1086940"), Playtime::Unknown(text) if text.to_string().contains("can't be read"))
    );
    loginusers(&root, &[(BASE + 1, false), (BASE + 2, true)]);
    assert_eq!(
        playtime(&install, "1086940"),
        Playtime::Known {
            seconds: 36_000,
            last_played: Some(1),
        }
    );

    localconfig(
        &root,
        BASE + 2,
        "\t\t\t\t\t\"1086940\" { \"Playtime\" \"lots\" }\n",
    );
    assert!(
        matches!(playtime(&install, "1086940"), Playtime::Unknown(text) if text.to_string().contains("Playtime isn't a number"))
    );
    write(
        &root.join("userdata/2/config/localconfig.vdf"),
        "\"UserLocalConfigStore\" {",
    );
    assert!(
        matches!(playtime(&install, "1086940"), Playtime::Unknown(text) if text.to_string().contains("can't be parsed"))
    );
}

#[test]
fn playtime_keys_ignore_case() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    loginusers(&root, &[(BASE + 3, true)]);
    write(
        &root.join("userdata/3/config/localconfig.vdf"),
        "\"userlocalconfigstore\" { \"software\" { \"valve\" { \"steam\" { \"APPS\" { \"1086940\" { \"playtime\" \"2\" \"lastplayed\" \"5\" } } } } } }",
    );
    assert_eq!(
        playtime(&only(home), "1086940"),
        Playtime::Known {
            seconds: 120,
            last_played: Some(5),
        }
    );
}

#[test]
fn compatibility_tools_lists_mappings_and_keeps_empty_entries() {
    let home = tempfile::tempdir().unwrap();
    let root = native(home.path());
    let install = only(home.path());
    write(
        &root.join("config/config.vdf"),
        "\"InstallConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"CompatToolMapping\" { \"0\" { \"name\" \"proton_default\" } \"AbC\" { \"name\" \"GE-Proton\" } \"1245620\" { \"config\" \"\" } \"broken\" \"not a block\" } } } } }",
    );

    let tools = compat_tools(&install);
    assert_eq!(tools.len(), 4);
    assert_eq!(tools.get("0").map(String::as_str), Some("proton_default"));
    assert_eq!(tools.get("abc").map(String::as_str), Some("GE-Proton"));
    assert_eq!(tools.get("1245620").map(String::as_str), Some(""));
    assert_eq!(tools.get("broken").map(String::as_str), Some(""));
}

#[test]
fn compatibility_tools_keep_the_first_duplicate_entry() {
    let home = tempfile::tempdir().unwrap();
    let root = native(home.path());
    let install = only(home.path());
    write(
        &root.join("config/config.vdf"),
        "\"InstallConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"CompatToolMapping\" { \"42\" \"malformed\" \"42\" { \"name\" \"GE-Proton\" } } } } } }",
    );

    assert_eq!(
        compat_tools(&install).get("42").map(String::as_str),
        Some("")
    );
}

#[test]
fn an_unreadable_config_leaves_no_platform_and_no_error() {
    let home = tempfile::tempdir().unwrap();
    let root = native(home.path());
    let install = only(home.path());
    fs::create_dir_all(root.join("config/config.vdf")).unwrap();
    let tools = compat_tools(&install);
    assert!(tools.is_empty());
    let entry = ManifestEntry {
        app_id: "42".to_owned(),
        library: root,
        manifest: parse_manifest(
            "\"AppState\" { \"appid\" \"42\" \"StateFlags\" \"4\" }",
            "42",
        ),
    };
    assert_eq!(
        place(Some(&entry), &tools, "42", || None),
        Placement::default()
    );
}

#[test]
fn compatibility_tools_read_each_mapping_and_nothing_from_a_broken_file() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let install = only(home);
    assert!(compat_tools(&install).is_empty());

    write(
        &root.join("config/config.vdf"),
        "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"0\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"proton_experimental\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1086940\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton9-20\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1245620\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n",
    );
    let tools = compat_tools(&install);
    let tool = |app_id: &str| tools.get(app_id).map(String::as_str);
    assert_eq!(tool("0"), Some("proton_experimental"));
    assert_eq!(tool("1086940"), Some("GE-Proton9-20"));
    assert_eq!(tool("1245620"), Some(""));
    assert_eq!(tool("1300000"), None);

    write(&root.join("config/config.vdf"), "\"InstallConfigStore\" {");
    assert!(compat_tools(&install).is_empty());
}

#[test]
fn art_maps_to_wineo_kinds_and_lists_only_what_exists() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let root = native(home);
    let cache = root.join("appcache/librarycache");
    write(&cache.join("1086940/library_600x900.jpg"), "jpg");
    write(&cache.join("1086940/library_hero.jpg"), "jpg");
    write(&cache.join("1086940/logo.png"), "png");
    write(&cache.join("1086940/0123456789abcdef.ico"), "icon");
    write(&cache.join("1245620/logo.png"), "png");
    let install = only(home);

    assert_eq!(
        art_files(&install, "1086940"),
        [
            (art::Kind::Grid, cache.join("1086940/library_600x900.jpg")),
            (art::Kind::Hero, cache.join("1086940/library_hero.jpg")),
            (art::Kind::Logo, cache.join("1086940/logo.png")),
        ]
    );
    assert_eq!(
        art_files(&install, "1245620"),
        [(art::Kind::Logo, cache.join("1245620/logo.png"))]
    );
    assert!(art_files(&install, "1300000").is_empty());
    assert!(art_files(&install, "../1086940").is_empty());
}

#[test]
fn a_listing_that_fails_partway_says_so_and_keeps_what_it_read() {
    let name = |text: &str| std::ffi::OsString::from(text);
    let listing = vec![
        Ok((
            name("appmanifest_2.acf"),
            PathBuf::from("/s/appmanifest_2.acf"),
        )),
        Err(io::Error::other("the disk went away")),
        Ok((
            name("appmanifest_1.acf"),
            PathBuf::from("/s/appmanifest_1.acf"),
        )),
        Ok((
            name("libraryfolders.vdf"),
            PathBuf::from("/s/libraryfolders.vdf"),
        )),
    ];

    let (files, listed) = manifest_files(listing.into_iter());

    assert!(!listed);
    let ids: Vec<&str> = files.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["1", "2"]);

    let (_, listed) = manifest_files(std::iter::empty());
    assert!(listed);
}

#[test]
fn a_failed_listing_can_hide_the_copy_that_should_win() {
    let home = tempfile::tempdir().unwrap();
    let root = native(home.path());
    let extra = home.path().join("extra");
    game(&root, "7", "Seven", 1026);
    game(&extra, "7", "Seven", 4);
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root, &extra]),
    );
    let install = only(home.path());

    let mut found = scan(&install);
    let first = found.libraries[0].path.clone();
    found.libraries[0].state = LibraryState::ListingFailed;
    found.manifests.retain(|entry| entry.library != first);

    assert_eq!(
        found.app_state(Some(&install), "7"),
        AppState::Installing(None)
    );
    assert_eq!(
        found.app_state(Some(&install), "7"),
        app_state(Some(&install), "7")
    );
}

#[test]
fn a_scan_answers_for_a_game_like_a_look_at_the_disk() {
    let home = tempfile::tempdir().unwrap();
    let root = native(home.path());
    let extra = home.path().join("extra");
    game(&extra, "2", "Two", 4);
    game(&root, "3", "Three", 0);
    write(&root.join("steamapps/appmanifest_4.acf"), "not vdf {");
    let gone = home.path().join("gone");
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root, &extra, &gone]),
    );
    let install = only(home.path());

    let found = scan(&install);
    for app_id in ["2", "3", "4", "5", "nope"] {
        assert_eq!(
            found.app_state(Some(&install), app_id),
            app_state(Some(&install), app_id),
            "{app_id}"
        );
    }
    assert_eq!(found.app_state(None, "2"), app_state(None, "2"));

    // With every library readable, a game in none of them isn't installed.
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &libraryfolders(&[&root, &extra]),
    );
    let found = scan(&install);
    assert_eq!(found.app_state(Some(&install), "5"), AppState::NotInstalled);
    assert_eq!(app_state(Some(&install), "5"), AppState::NotInstalled);
}

#[test]
fn a_bad_file_is_worded_down_to_what_is_wrong_in_it() {
    const OWN: &str = "
core-steam-file-unparsed = { $path } MAKES NO SENSE: { $error }
core-steam-file-problem = IN { $path }: { $problem }
core-steam-vdf-at = { $problem } AT { $line }:{ $column }
core-steam-vdf-no-value = { $key } IS BARE
core-steam-number = { $key } IS NO NUMBER
";
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("a.vdf");
    let shown = path.display();
    let error = vdf::parse("\"a\" \"b\"\n\"c\"\n").unwrap_err();
    assert_eq!(
        crate::text::said_in(OWN, unparsed(&path, &error)),
        format!("{shown} MAKES NO SENSE: c IS BARE AT 3:1")
    );
    let bad_size = "\"AppState\" { \"StateFlags\" \"4\" \"SizeOnDisk\" \"lots\" }";
    let problem = parse_manifest(bad_size, "1").unwrap_err();
    assert_eq!(
        crate::text::said_in(OWN, in_file(&path, &problem)),
        format!("IN {shown}: SizeOnDisk IS NO NUMBER")
    );
}
