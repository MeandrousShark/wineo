//! What a prefix is said to have in it.

use super::super::contents::{last_change, measure};
use super::*;
use crate::cancel::Token;
use crate::error::Error;

fn put(dir: &Path, path: &str, size: usize) {
    let file = dir.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, vec![0; size]).unwrap();
}

fn items(dir: &Path) -> Vec<(String, u64)> {
    let contents = measure(dir, &Token::new()).unwrap();
    let mut items: Vec<_> = contents
        .items
        .into_iter()
        .map(|item| (item.path, item.size))
        .collect();
    items.sort();
    items
}

#[test]
fn what_windows_put_there_isnt_shown() {
    let f = Fixture::new();
    let dir = f.prefix("old-game");
    for path in [
        "user.reg",
        "userdef.reg",
        ".update-timestamp",
        "winetricks.log",
        "drive_c/windows/system32/ntdll.dll",
        "drive_c/Program Files/Common Files/System/a.dll",
        "drive_c/Program Files (x86)/Internet Explorer/iexplore.exe",
        "drive_c/Program Files/Windows NT/Accessories/wordpad.exe",
        "drive_c/Program Files/Windows Media Player/wmplayer.exe",
        "drive_c/ProgramData/Microsoft/Windows/x",
        "drive_c/users/me/Temp/x",
        "drive_c/users/me/AppData/Local/Temp/x",
        "drive_c/users/me/AppData/Roaming/Microsoft/Windows/x",
        "drive_c/users/me/AppData/LocalLow/Microsoft/CryptnetUrlCache/x",
        "drive_c/users/me/AppData/Local/Microsoft/Windows/x",
        "drive_c/users/me/Application Data/Microsoft/Protect/x",
        "drive_c/users/me/Local Settings/Temp/x",
        "drive_c/users/me/Local Settings/Application Data/Microsoft/Media Player/x",
    ] {
        put(&dir, path, 10);
    }
    fs::create_dir_all(dir.join("drive_c/users/me/Documents/empty")).unwrap();
    assert_eq!(items(&dir), []);
}

#[test]
fn games_saves_and_documents_are_shown_as_windows_writes_them() {
    let f = Fixture::new();
    let dir = f.prefix("old-game");
    for (path, size) in [
        ("drive_c/Games/One/one.exe", 3),
        ("drive_c/Games/Two/data/two.pak", 4),
        ("drive_c/loose.txt", 1),
        ("drive_c/Program Files/Studio/Game/game.exe", 5),
        ("drive_c/Program Files (x86)/Steam/steam.exe", 6),
        ("drive_c/ProgramData/Studio/x", 7),
        ("drive_c/users/me/Documents/My Games/a.sav", 8),
        ("drive_c/users/me/Saved Games/b.sav", 9),
        ("drive_c/users/Public/Documents/c.sav", 10),
        ("drive_c/users/me/AppData/LocalLow/Studio/Game/d.sav", 11),
        ("drive_c/users/me/Application Data/Studio/e.sav", 12),
        (
            "drive_c/users/me/Local Settings/Application Data/Studio/f",
            13,
        ),
        ("notes.txt", 14),
    ] {
        put(&dir, path, size);
    }
    let shown = [
        ("C:\\Games", 7),
        ("C:\\Program Files (x86)\\Steam", 6),
        ("C:\\Program Files\\Studio", 5),
        ("C:\\ProgramData\\Studio", 7),
        ("C:\\loose.txt", 1),
        ("C:\\users\\Public\\Documents", 10),
        ("C:\\users\\me\\AppData\\LocalLow\\Studio", 11),
        ("C:\\users\\me\\Application Data\\Studio", 12),
        ("C:\\users\\me\\Documents", 8),
        (
            "C:\\users\\me\\Local Settings\\Application Data\\Studio",
            13,
        ),
        ("C:\\users\\me\\Saved Games", 9),
        ("notes.txt", 14),
    ];
    let shown: Vec<_> = shown.map(|(path, size)| (path.to_owned(), size)).into();
    assert_eq!(items(&dir), shown);
    // The largest is first for whoever shows them.
    let first = &measure(&dir, &Token::new()).unwrap().items[0];
    assert_eq!(first.path, "notes.txt");
}

/// Some of Microsoft's games save right beside what Windows keeps there.
#[test]
fn a_microsoft_games_own_folder_is_shown() {
    let f = Fixture::new();
    let dir = f.prefix("old-game");
    let mut shown = Vec::new();
    for folder in [
        "ProgramData",
        "users\\me\\AppData\\Local",
        "users\\me\\AppData\\LocalLow",
        "users\\me\\AppData\\Roaming",
        "users\\me\\Application Data",
        "users\\me\\Local Settings\\Application Data",
    ] {
        let at = format!("drive_c/{}/Microsoft", folder.replace('\\', "/"));
        put(&dir, &format!("{at}/A Game/Saves/x"), 3);
        put(&dir, &format!("{at}/Windows/x"), 3);
        shown.push((format!("C:\\{folder}\\Microsoft\\A Game"), 3));
    }
    shown.sort();
    assert_eq!(items(&dir), shown);
}

#[test]
fn protons_own_files_arent_shown_and_its_games_are() {
    let f = Fixture::new();
    let dir = f.dir("old-game");
    make_prefix(&dir.join("pfx"));
    for path in [
        "version",
        "config_info",
        "tracked_files",
        "pfx.lock",
        "pfx/drive_c/openxr/x",
        "pfx/drive_c/vrclient/bin/x",
        "pfx/drive_c/Program Files (x86)/Steam/steam.exe",
        "pfx/drive_c/windows/x",
    ] {
        put(&dir, path, 10);
    }
    assert_eq!(items(&dir), []);
    put(
        &dir,
        "pfx/drive_c/Program Files (x86)/Steam/steamapps/common/G/x",
        2,
    );
    put(
        &dir,
        "pfx/drive_c/Program Files (x86)/Steam/userdata/1/2/remote/x",
        4,
    );
    put(&dir, "pfx/drive_c/users/steamuser/Saved Games/x", 3);
    assert_eq!(
        items(&dir),
        [
            ("C:\\Program Files (x86)\\Steam\\steamapps".to_owned(), 2),
            ("C:\\Program Files (x86)\\Steam\\userdata".to_owned(), 4),
            ("C:\\users\\steamuser\\Saved Games".to_owned(), 3),
        ]
    );
}

#[test]
fn other_drives_and_links_arent_measured() {
    let f = Fixture::new();
    let dir = f.prefix("old-game");
    let before = measure(&dir, &Token::new()).unwrap().size;
    let away = f.root.join("documents");
    put(&away, "big", 5000);
    fs::create_dir_all(dir.join("drive_c/users/me")).unwrap();
    symlink(&away, dir.join("drive_c/users/me/Documents")).unwrap();
    symlink(&away, dir.join("dosdevices/d:")).unwrap();
    let after = measure(&dir, &Token::new()).unwrap();
    assert!(after.size - before < 5000, "{}", after.size);
    assert_eq!(after.items, []);
    put(&dir, "drive_c/G/x", 5000);
    assert!(measure(&dir, &Token::new()).unwrap().size >= before + 5000);
}

#[test]
fn measuring_can_be_canceled() {
    let f = Fixture::new();
    let dir = f.prefix("old-game");
    let token = Token::new();
    token.cancel();
    let error = measure(&dir, &token).err().unwrap();
    assert!(matches!(
        error.downcast_ref::<Error>(),
        Some(Error::Canceled(_))
    ));
}

#[test]
fn a_name_cant_move_a_terminals_cursor() {
    let f = Fixture::new();
    let dir = f.prefix("old-game");
    put(&dir, "drive_c/a\x1b[2Jb\n/x", 1);
    assert_eq!(items(&dir), [("C:\\a?[2Jb?".to_owned(), 1)]);
}

#[test]
fn the_last_change_is_the_newest_registry_file_in_either_layout() {
    let f = Fixture::new();
    let dir = f.dir("old-game");
    make_prefix(&dir.join("pfx"));
    put(&dir, "pfx/user.reg", 1);
    put(&dir, "pfx/drive_c/new", 1);
    let at = |file: &str, second: i64| {
        let time = filetime::FileTime::from_unix_time(second, 0);
        filetime::set_file_mtime(dir.join(file), time).unwrap();
    };
    at("pfx/system.reg", 1000);
    at("pfx/user.reg", 2000);
    assert_eq!(last_change(&dir).unwrap().as_second(), 2000);
}
