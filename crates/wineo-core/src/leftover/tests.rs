use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt, symlink};

use jiff::Timestamp;

use super::*;
use crate::gog::folder::{FolderLock, FolderState, Journal, JournalKind, Platform, Target, Track};
use crate::operation::Operation;
use crate::runner::Runner;
use crate::runners::Runners;
use crate::runtime::{OperationState, RunMode, RunState};
use crate::test_script::write_script;

mod contents;
mod naming;
mod removal;
mod running;

const NEVER: &dyn Fn() -> bool = &|| false;

struct Fixture {
    _root: tempfile::TempDir,
    root: PathBuf,
    paths: Paths,
}

impl Fixture {
    fn new() -> Self {
        Self::at(None)
    }

    fn at(portable: Option<&str>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let home = OsString::from(&root);
        let portable = portable.map(|name| root.join(name));
        let paths = Paths::select(
            move |key| (key == "HOME").then(|| home.clone()),
            portable.as_deref(),
        )
        .unwrap();
        fs::create_dir_all(paths.environments_dir()).unwrap();
        Self {
            _root: dir,
            root,
            paths,
        }
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.paths.default_prefix_root().join(name)
    }

    fn prefix(&self, name: &str) -> PathBuf {
        let dir = self.dir(name);
        make_prefix(&dir);
        dir
    }

    fn config(&self, name: &str, text: &str) {
        fs::write(self.paths.environment_config(name), text).unwrap();
    }

    fn native(&self, name: &str, rest: &str) {
        self.config(name, &format!("kind = 'native'\n{rest}"));
    }

    fn wine(&self, name: &str, prefix: &Path) {
        self.config(name, &wine_config(&prefix.display().to_string()));
    }

    /// The names found, which has to have worked.
    fn found(&self) -> Vec<String> {
        find(&self.paths, None)
            .unwrap()
            .iter()
            .map(|leftover| leftover.name().to_owned())
            .collect()
    }

    fn lost(&self) -> Vec<String> {
        find(&self.paths, None)
            .unwrap()
            .iter()
            .filter(|leftover| leftover.config_missing)
            .map(|leftover| leftover.name().to_owned())
            .collect()
    }

    fn skipped(&self) -> Skipped {
        find(&self.paths, None).unwrap_err()
    }

    fn unreadable(&self, path: &Path) {
        assert_eq!(
            self.skipped(),
            Skipped {
                path: path.to_owned(),
                why: Why::Unreadable
            }
        );
    }

    fn runner(&self) -> Runner {
        let bin = self.paths.default_runner_root().join("fake/bin");
        fs::create_dir_all(&bin).unwrap();
        for program in ["wine", "wineserver"] {
            write_script(bin.join(program), "#!/bin/sh\nexit 0\n");
        }
        Runners::at(self.paths.default_runner_root())
            .resolve("fake")
            .unwrap()
    }

    /// A run of `name` in `prefix`, still going as far as its state says.
    fn run(&self, name: &str, prefix: Option<&Path>, status: RunStatus) {
        let mut run = RunState::running(
            RunMode::Detached,
            "game".to_owned(),
            4242,
            None,
            &Default::default(),
        );
        run.prefix = prefix.map(Path::to_owned);
        run.status = status;
        Runtime::new(&self.paths, name).write_state(&run).unwrap();
    }
}

fn make_prefix(dir: &Path) {
    fs::create_dir_all(dir.join("drive_c")).unwrap();
    fs::create_dir_all(dir.join("dosdevices")).unwrap();
    fs::write(dir.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    symlink("../drive_c", dir.join("dosdevices/c:")).unwrap();
    symlink("/", dir.join("dosdevices/z:")).unwrap();
}

fn wine_config(prefix: &str) -> String {
    format!("prefix = '{prefix}'\nrunner = 'fake'\narch = 'win64'\n")
}

/// What's needed for permissions to stop this user, which they don't for
/// root.
fn locked(path: &Path) -> bool {
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    fs::File::open(path).is_err()
}

#[cfg(target_os = "linux")]
fn pipe(at: &Path) {
    make_node(at, rustix::fs::FileType::Fifo);
}

#[cfg(target_os = "linux")]
fn make_node(at: &Path, kind: rustix::fs::FileType) {
    let mode = rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR;
    rustix::fs::mknodat(rustix::fs::CWD, at, kind, mode, 0).unwrap();
}

fn unlock(path: &Path) {
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_prefix_nothing_names_is_found_with_its_identity() {
    let f = Fixture::new();
    let used = f.prefix("game");
    f.wine("game", &used);
    let old = f.prefix("old-game");
    f.prefix("another");
    let found = find(&f.paths, None).unwrap();
    assert_eq!(f.found(), ["another", "old-game"]);
    assert_eq!(found[1].path, old);
    assert_eq!(found[1].identity, Identity::of(&old).unwrap().unwrap());
    assert!(!found[1].config_missing);
    // One of them, for asking again under its locks.
    let one = find(&f.paths, Some("old-game")).unwrap();
    assert_eq!(one, found[1..]);
    assert_eq!(find(&f.paths, Some("game")).unwrap(), []);
}

#[test]
fn only_real_prefixes_directly_in_the_folder_count() {
    let f = Fixture::new();
    fs::create_dir_all(f.dir("empty")).unwrap();
    fs::create_dir_all(f.dir("folder/inner")).unwrap();
    make_prefix(&f.dir("folder/inner/deep"));
    make_prefix(&f.dir(".wineo-stage-x"));
    make_prefix(&f.root.join("elsewhere"));
    symlink(f.root.join("elsewhere"), f.dir("linked")).unwrap();
    fs::write(f.dir("file"), "").unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    make_prefix(&f.dir("proton/pfx"));
    assert_eq!(f.found(), ["proton"]);
}

#[test]
fn a_crossover_bottle_never_counts() {
    let f = Fixture::new();
    // win64 ones too, which Linux's Wine takes for a plain prefix.
    for (name, inner, arch) in [
        ("arm", "", "arm64"),
        ("intel", "", "win64"),
        ("nested", "pfx", "win64"),
    ] {
        let dir = f.dir(name).join(inner);
        make_prefix(&dir);
        fs::write(
            dir.join(bottle::CONF),
            format!("[Bottle]\n\"WineArch\" = \"{arch}\"\n"),
        )
        .unwrap();
    }
    assert_eq!(f.found(), Vec::<String>::new());
}

/// One value that's a whole path is compared by where it leads.
#[test]
fn a_whole_path_counts_by_where_it_leads() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    fs::write(old.join("drive_c/x.exe"), "").unwrap();
    let full = old.display().to_string();
    let rest = full.strip_prefix(f.root.to_str().unwrap()).unwrap();
    let windows = |path: &str| path.replace('/', "\\");
    symlink(&old, f.root.join("link")).unwrap();
    // The same names somewhere else.
    let other = f.root.join("other/prefixes/old-game");
    fs::create_dir_all(&other).unwrap();
    let other = other.display().to_string();
    for text in [
        full.clone(),
        format!("{full}/drive_c/x.exe"),
        format!("~{rest}"),
        format!("$HOME{rest}"),
        format!("${{HOME}}{rest}/drive_c"),
        format!("Z:{}", windows(&full)),
        format!("z:{full}"),
        format!("Z:{}\\DRIVE_C\\X.EXE", windows(&full).to_uppercase()),
        "~/link".to_owned(),
        // Missing, and still inside.
        "~/link/drive_c/gone".to_owned(),
        "$HOME/link/gone".to_owned(),
    ] {
        says(&f, &text);
        assert_eq!(f.found(), Vec::<String>::new(), "{text}");
    }
    for text in [
        other.clone(),
        "~/other/prefixes/old-game".to_owned(),
        "$HOME/other/prefixes/old-game".to_owned(),
        "${HOME}/other/prefixes/old-game".to_owned(),
        format!("Z:{}", windows(&other)),
        format!("z:{}", windows(&other).to_uppercase()),
        f.paths.default_prefix_root().display().to_string(),
        "~".to_owned(),
        "$HOME".to_owned(),
        "/".to_owned(),
    ] {
        says(&f, &text);
        assert_eq!(f.found(), ["old-game"], "{text}");
    }
}

/// A folder that only looks like where the text leads must not stop the
/// search for a name.
#[test]
fn a_path_from_somewhere_unknown_counts_by_its_name() {
    let f = Fixture::at(Some("usb"));
    let old = f.prefix("old-game");
    fs::create_dir_all(f.root.join("S/old-game")).unwrap();
    says(&f, "$HOMES/old-game");
    assert_eq!(f.found(), Vec::<String>::new());
    // Only some values are relative to a portable folder.
    fs::create_dir_all(f.root.join("usb/x/old-game")).unwrap();
    says(&f, "x/old-game");
    assert_eq!(f.found(), Vec::<String>::new());
    f.native("game", "[targets.game]\nexe = 'x/old-game'\n");
    assert_eq!(f.found(), ["old-game"]);
    // The global config's folders are.
    symlink(&old, f.root.join("usb/link")).unwrap();
    let text = "[defaults]\ngames_root = 'link/drive_c'\n";
    fs::write(f.paths.global_config(), text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_windows_path_that_is_there_names_no_other_prefix() {
    let f = Fixture::new();
    f.prefix("steam");
    let used = f.prefix("game");
    let steam = used.join("drive_c/Program Files (x86)/Steam");
    fs::create_dir_all(&steam).unwrap();
    fs::write(steam.join("steam.exe"), "").unwrap();
    let config = wine_config(&used.display().to_string());
    let target = |exe: &str| {
        let exe = toml_edit::Value::from(exe);
        f.config("game", &format!("{config}[targets.game]\nexe = {exe}\n"));
    };
    target("C:\\Program Files (x86)\\Steam\\steam.exe");
    assert_eq!(f.found(), ["steam"]);
    // What isn't there can't be told from a command.
    target("C:\\Program Files (x86)\\Steam\\steam.exe -x");
    assert_eq!(f.found(), Vec::<String>::new());
}

/// Anything else names it by its folder's name, whatever is around that.
#[test]
fn a_name_anywhere_in_other_text_counts() {
    let f = Fixture::new();
    f.prefix("old-game");
    for text in [
        "old-game",
        "OLD-GAME",
        "ls /gone/old-game",
        "/gone/old-game/x",
        "ls $BASE/old-game; true",
        "x.exe %BASE%\\old-game\\x",
        "ls $(cat place)/old-game",
        "ls /mnt/*/{other,old-game}/x",
        "cd /somewhere && ls old-game.",
        "--prefix=old-game,other",
        "--x=D:\\Old-Game",
        "WINEPREFIX=~/x/old-game wine x.exe",
        "file:///home/x/old%2Dgame/y",
        "https://x.example/?a=%6Fld-game",
        "https://x.example/?a=%4Fld-game",
        "ls old\\-game",
        "ls \"old\"-'game'",
        "ls 'x'\"/old-game\"",
        "line\nold-game\nline",
        "old-game...",
        "(old-game)",
    ] {
        says(&f, text);
        assert_eq!(f.found(), Vec::<String>::new(), "{text}");
    }
    for text in [
        "ls old-game-2",
        "ls my-old-game",
        "ls old-game.bak",
        "ls old-game2 old_game old-gam",
        "ls old-game_x",
        "ls x.old-game",
        "ls old%20game %zz %",
        "old game",
    ] {
        says(&f, text);
        assert_eq!(f.found(), ["old-game"], "{text}");
    }
}

#[test]
fn an_escape_right_before_a_name_doesnt_hide_it() {
    // Names that start like more of the escape would.
    for (name, written) in [
        ("old-game", "old-game"),
        ("7th game", "7th game"),
        ("face", "face"),
        ("bob's game", "bob\\'s game"),
        ("bob's game", "bob\"'\"s game"),
        ("old-game", "Old-Game"),
    ] {
        let f = Fixture::new();
        f.prefix(name);
        f.prefix("other");
        let aside = f.paths.environments_dir().join("old.json");
        for escape in [
            "\\n",
            "\\t",
            "\\r",
            "\\x0a",
            "\\u000a",
            "\\u000A",
            "\\U0000000a",
            "\\012",
        ] {
            let hook = format!("printf 'x{escape}{written}'");
            says(&f, &hook);
            assert_eq!(f.found(), ["other"], "{hook}");
            says(&f, "true");
            // As it is, and as JSON has the hook.
            for text in [
                format!("{{\"a\": \"x{escape}{written}\"}}"),
                serde_json::json!({ "a": hook }).to_string(),
            ] {
                fs::write(&aside, &text).unwrap();
                assert_eq!(f.found(), ["other"], "{text}");
            }
            fs::remove_file(&aside).unwrap();
        }
        // The rest of a longer name is no mention.
        says(&f, &format!("printf 'x\\n{written}-2'"));
        assert_eq!(f.found().len(), 2, "{name}");
    }
    let f = Fixture::new();
    f.prefix("old-game");
    says(&f, "ls C:\\new\\old-game");
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_folder_and_a_name_in_different_places_count() {
    let f = Fixture::new();
    f.prefix("old-game");
    let root = f.paths.default_prefix_root();
    let root = root.display();
    f.native(
        "game",
        &format!("[env]\nBASE = '{root}'\n[hooks]\nbefore = 'cd $BASE; ls old-game'\n"),
    );
    assert_eq!(f.found(), Vec::<String>::new());
    f.native(
        "game",
        &format!("[targets.game]\nexe = '/x'\nargs = ['-C', '{root}', 'old-game']\n"),
    );
    assert_eq!(f.found(), Vec::<String>::new());
    // The folder alone is no use of any one in it.
    says(&f, &format!("ls {root}/other"));
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_name_with_more_than_letters_is_found_as_a_shell_writes_it() {
    for (name, texts) in [
        (
            "Old Game",
            &[
                "ls old\\ game",
                "ls 'old game'/x",
                "ls old%20game",
                "old game",
            ][..],
        ),
        (
            "bob's game",
            &[
                "ls 'bob'\\''s game'/x",
                "ls bob\\'s\\ game",
                "ls \"bob's game\"",
                "ls 'bob'\"'\"'s game'",
                "echo it's; ls bob\\'s\\ game",
                "x\\bob's game",
            ],
        ),
        ("(old) game", &["ls '(old) game'", "ls \\(old\\)\\ game"]),
        (
            "game (1)",
            &[
                "ls 'game (1)'x",
                "ls game\\ \\(1\\)/x",
                "ls game\\ \\(1\\)x",
            ],
        ),
        ("v1. game", &["ls 'v1. game'"]),
        ("end.", &["ls end.", "ls end./x"]),
        ("\u{e9}t\u{e9}", &["ls \u{c9}T\u{c9}", "ls %C3%A9t%c3%a9"]),
        ("!!", &["ls '!!'"]),
    ] {
        let f = Fixture::new();
        f.prefix(name);
        f.prefix("other");
        for text in texts {
            says(&f, text);
            assert_eq!(f.found(), ["other"], "{name}: {text}");
        }
        for text in [
            "ls game",
            "ls old",
            "ls bob",
            "ls gamer (1)",
            "ls (old) games",
            "ls old) game",
            "ls '(old) game.bak'",
            "ls 'old game.bak'",
        ] {
            says(&f, text);
            assert_eq!(f.found().len(), 2, "{name}: {text}");
        }
    }
}

/// A folder in two paths with the prefix folder's own name once made the
/// search read past the end of what it had.
#[test]
fn a_portable_folder_inside_one_called_prefixes_is_searched_whole() {
    let f = Fixture::at(Some("prefixes/usb"));
    f.prefix("old-game");
    f.prefix("prefixes");
    f.prefix("usb");
    let root = f.paths.default_prefix_root().display().to_string();
    says(&f, &root);
    assert_eq!(f.found(), ["old-game", "prefixes", "usb"]);
    // What follows still counts.
    says(&f, &format!("cd {root}; cd {root}/; ls old-game"));
    assert_eq!(f.found(), Vec::<String>::new());
    says(&f, "ls /prefixes/prefixes/prefixes old-game");
    assert_eq!(f.found(), ["usb"]);
}

#[test]
fn many_names_in_a_long_text_are_found_in_one_pass() {
    let names: Vec<String> = (0..2000).map(|index| format!("game-{index}")).collect();
    let words = Names::new(names.iter().map(String::as_str));
    let text = format!("{} game-7", "a/prefixes/b 'c' %20 ".repeat(40_000));
    let start = std::time::Instant::now();
    let mut found = words.find(&text);
    found.dedup();
    assert_eq!(found, [7]);
    // Looking for each on its own takes minutes in a debug build.
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn every_field_of_a_config_counts() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let old = old.display();
    for text in [
        format!("[targets.game]\nexe = '{old}/drive_c/x'\n"),
        format!("[targets.game]\nexe = '/x'\ncwd = '{old}'\n"),
        format!("[targets.game]\nexe = '/x'\nargs = ['-d', '{old}']\n"),
        format!("[env]\nWINEPREFIX = '{old}'\n"),
        format!("[hooks]\nbefore = 'ls {old}'\n"),
        format!("[hooks]\nstarted = 'ls {old}'\n"),
        format!("[hooks]\nafter = 'ls {old}'\n"),
        format!("[targets.game]\nexe = '/x'\n[targets.game.hooks]\nafter = 'ls {old}'\n"),
        format!("notes_from_me = '{old}'\n"),
    ] {
        f.native("game", &text);
        let found = find(&f.paths, None);
        if text.starts_with("notes") {
            // A key wineo refuses still names it, so nothing's left to find.
            assert_eq!(found, Ok(Vec::new()));
        } else {
            EnvironmentConfig::parse(
                &f.paths.environment_config("game"),
                &fs::read_to_string(f.paths.environment_config("game")).unwrap(),
            )
            .unwrap();
            assert_eq!(found, Ok(Vec::new()), "{text}");
        }
    }
    f.native(
        "game",
        &format!(
            "[emulation]\nsystem = 'snes'\nemulator = 'retroarch'\nrom = '{old}/drive_c/x.sfc'\n[targets.game]\nexe = '/x'\nargs = ['{{rom}}']\n"
        ),
    );
    assert_eq!(f.found(), Vec::<String>::new());
}

/// `game` was made again as a native game, and its old prefix stayed. What's
/// kept under the name is the new one's.
#[test]
fn a_prefix_named_like_a_native_environment_is_found() {
    let f = Fixture::new();
    let old = f.prefix("game");
    f.native("game", "");
    assert_eq!(f.found(), ["game"]);
    f.run("game", None, RunStatus::Exited);
    fs::create_dir_all(f.paths.art_dir("game")).unwrap();
    let log = f.paths.stats_log("game");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(log, "").unwrap();
    let text = "schema_version = 1\n[environments.game]\nfavorite = true\n";
    fs::write(f.paths.library_file(), text).unwrap();
    assert_eq!(f.found(), ["game"]);
    assert_eq!(f.lost(), Vec::<String>::new());
    // A real sign is another name's run in this very prefix.
    f.run("renamed", Some(&old), RunStatus::Exited);
    assert_eq!(f.lost(), ["game"]);
}

#[test]
fn a_prefix_around_or_inside_it_or_linked_to_it_is_used() {
    let f = Fixture::new();
    f.prefix("old-game");
    let link = f.root.join("link");
    symlink(f.dir("old-game"), &link).unwrap();
    for prefix in [
        f.dir("old-game"),
        f.dir("old-game/drive_c/inner"),
        f.paths.default_prefix_root(),
        link.clone(),
        link.join("drive_c/missing"),
    ] {
        f.wine("game", &prefix);
        assert_eq!(f.found(), Vec::<String>::new(), "{}", prefix.display());
    }
    f.wine("game", &f.root.join("other"));
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_windows_path_is_read_in_its_own_prefix() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.prefix("game");
    // Deeper than the links that are looked at anyway.
    fs::create_dir_all(used.join("drive_c/a/b")).unwrap();
    symlink(f.dir("old-game/drive_c"), used.join("drive_c/a/b/games")).unwrap();
    f.wine("game", &used);
    assert_eq!(f.found(), ["old-game"]);
    let config = wine_config(&used.display().to_string());
    f.config(
        "game",
        &format!("{config}[targets.game]\nexe = 'C:\\A\\b\\Games\\x.exe'\n"),
    );
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn links_in_a_used_prefixes_drives_and_user_folders_count() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let used = f.prefix("game");
    f.wine("game", &used);
    make_prefix(&f.dir("proton/pfx"));
    f.wine("proton", &f.dir("proton"));
    assert_eq!(f.found(), ["old-game"]);
    for link in [
        used.join("dosdevices/d:"),
        used.join("drive_c/users/me/Documents"),
        used.join("drive_c/users/me/AppData/Local/Game"),
        used.join("drive_c/users/me/AppData/Local/Maker/Game"),
        f.dir("proton/pfx/dosdevices/d:"),
    ] {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        for target in [old.join("drive_c"), old.join("drive_c/gone")] {
            symlink(target, &link).unwrap();
            assert_eq!(f.found(), Vec::<String>::new(), "{}", link.display());
            fs::remove_file(&link).unwrap();
        }
    }
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_template_and_the_global_config_count() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let template = f.paths.templates_dir().join("mine.toml");
    fs::create_dir_all(template.parent().unwrap()).unwrap();
    let text = format!("[env]\nSAVES = '{}'\n", old.display());
    fs::write(&template, &text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    fs::remove_file(&template).unwrap();
    fs::write(f.paths.global_config(), &text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    // Naming the folder they're all in is no use of any one.
    let root = f.paths.default_prefix_root();
    let text = format!("[defaults]\nprefix_root = '{}'\n", root.display());
    fs::write(f.paths.global_config(), text).unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_prefix_folder_of_the_persons_own_is_not_looked_in() {
    let f = Fixture::new();
    let own = f.root.join("shared");
    make_prefix(&own.join("steam-game"));
    let text = format!("[defaults]\nprefix_root = '{}'\n", own.display());
    fs::write(f.paths.global_config(), text).unwrap();
    f.prefix("old-game");
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_file_beside_the_configs_blocks_only_what_it_names() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.prefix("other");
    let dir = f.paths.environments_dir();
    fs::create_dir_all(dir.join("set-aside")).unwrap();
    let toml = wine_config(&old.display().to_string());
    let link = f.root.join("link");
    symlink(&old, &link).unwrap();
    for (name, text) in [
        ("game.toml.bak", toml.clone()),
        ("game.toml.bak", format!("not toml [\n{toml}")),
        ("not valid.toml", toml.clone()),
        ("set-aside/game.toml", toml.clone()),
        // By where its own prefix leads, which has no name in it.
        (
            "game.toml~",
            wine_config(&link.join("inner").display().to_string()),
        ),
    ] {
        fs::write(dir.join(name), text).unwrap();
        assert_eq!(f.found(), ["other"], "{name}");
        fs::remove_file(dir.join(name)).unwrap();
    }
    // Another of its paths, by where that leads.
    let inside = link.join("drive_c").display().to_string();
    let text = format!("kind = 'native'\n[env]\nX = '{inside}'\n");
    fs::write(dir.join("game.toml.bak"), text).unwrap();
    assert_eq!(f.found(), ["other"]);
    fs::remove_file(dir.join("game.toml.bak")).unwrap();
    // One that names nothing is no matter, however broken.
    fs::write(dir.join("not valid.toml"), "kind = [\n").unwrap();
    assert_eq!(f.found(), ["old-game", "other"]);
    // A prefix around them both is a use of both.
    let around = f.paths.default_prefix_root();
    let text = wine_config(&around.parent().unwrap().display().to_string());
    fs::write(dir.join("game.toml.bak"), text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    // Any mention will do, also in a comment.
    fs::write(dir.join("notes.txt"), "# was old-game's\n").unwrap();
    fs::remove_file(dir.join("game.toml.bak")).unwrap();
    assert_eq!(f.found(), ["other"]);
}

#[test]
fn a_trash_entry_names_its_prefix_until_its_gone() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.wine("game", &old);
    let entry = trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    // The last environment removed and the trash emptied.
    fs::remove_dir_all(f.paths.trash_dir().join(entry.id)).unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_trashed_native_game_counts_only_for_what_it_points_into() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.native("tool", "[targets.tool]\nexe = '/x'\n");
    trash::remove(&f.paths, "tool", false).unwrap();
    f.config(
        "steam",
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '7'\n",
    );
    trash::remove(&f.paths, "steam", false).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    let exe = old.join("drive_c/x.sh");
    f.native(
        "tool",
        &format!("[targets.tool]\nexe = '{}'\n", exe.display()),
    );
    trash::remove(&f.paths, "tool", false).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_gog_folder_a_trash_entry_would_claim_again_counts() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.native("game", "");
    let entry = trash::remove(&f.paths, "game", false).unwrap();
    let manifest = f.paths.trash_dir().join(entry.id).join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let folder = old.join("drive_c/x");
    let text = format!("gog_folders = ['{}']\n{text}", folder.display());
    fs::write(manifest, text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());

    let f = Fixture::at(Some("usb"));
    f.prefix("old-game");
    f.native("game", "");
    let entry = trash::remove(&f.paths, "game", false).unwrap();
    let manifest = f.paths.trash_dir().join(entry.id).join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = format!("gog_folders = ['prefixes/old-game/drive_c/x']\n{text}");
    fs::write(manifest, text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_trash_entrys_own_name_is_no_use_of_a_prefix() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.root.join("elsewhere");
    make_prefix(&used);
    f.wine("old-game", &used);
    trash::remove(&f.paths, "old-game", false).unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn links_in_a_trashed_prefix_count() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let used = f.prefix("game");
    symlink(old.join("drive_c"), used.join("dosdevices/d:")).unwrap();
    f.wine("game", &used);
    trash::remove(&f.paths, "game", true).unwrap();
    assert!(!used.exists());
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_trashed_prefixes_link_to_where_it_was_is_no_matter() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.prefix("game");
    symlink(&used, used.join("pfx")).unwrap();
    // Its own links still count.
    let linked = f.prefix("linked");
    symlink(linked.join("drive_c"), used.join("dosdevices/d:")).unwrap();
    f.wine("game", &used);
    let entry = trash::remove(&f.paths, "game", true).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    // A new prefix in the old one's place is what the link leads to again.
    f.prefix("game");
    assert_eq!(f.found(), ["old-game"]);
    fs::remove_dir_all(&used).unwrap();
    trash::restore(&f.paths, &entry.id).unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_trashed_prefixes_link_to_anything_else_missing_leaves_nothing_to_list() {
    // The relative ones lead to where the prefix was only from the trash.
    for target in [
        "/gone/game",
        "../other",
        "../../../game",
        "../../../game/../game",
    ] {
        let f = Fixture::new();
        f.prefix("old-game");
        let used = f.prefix("game");
        symlink(target, used.join("pfx")).unwrap();
        f.wine("game", &used);
        trash::remove(&f.paths, "game", true).unwrap();
        let kept = trash::references(&f.paths).unwrap().remove(0).prefixes;
        f.unreadable(&kept[0].join("pfx"));
    }
}

#[test]
fn a_link_put_where_a_trashed_prefix_was_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.prefix("game");
    symlink(&used, used.join("pfx")).unwrap();
    f.wine("game", &used);
    trash::remove(&f.paths, "game", true).unwrap();
    let kept = trash::references(&f.paths).unwrap().remove(0).prefixes;
    symlink(f.root.join("gone"), &used).unwrap();
    f.unreadable(&kept[0].join("pfx"));
}

/// A trashed `game` whose `pfx` led to itself, with a link into `old-game`
/// deeper than the ones that are looked for.
fn looped(links: &[(&str, &str)], exe: &str) -> Fixture {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    fs::write(old.join("drive_c/run.exe"), "").unwrap();
    let used = f.prefix("game");
    symlink(&used, used.join("pfx")).unwrap();
    fs::create_dir_all(used.join("drive_c/Games/Mod")).unwrap();
    symlink(old.join("drive_c"), used.join("drive_c/Games/Mod/data")).unwrap();
    for (link, target) in links {
        let _ = fs::remove_file(used.join(link));
        symlink(target, used.join(link)).unwrap();
    }
    let config = wine_config(&used.display().to_string());
    let exe = exe.replace("GAME", &used.display().to_string());
    f.config("game", &format!("{config}[targets.game]\nexe = '{exe}'\n"));
    trash::remove(&f.paths, "game", true).unwrap();
    f
}

#[test]
fn a_trashed_prefix_that_uses_its_own_link_leaves_nothing_to_list() {
    let x = "C:\\x.exe";
    let nothing: &[(&str, &str)] = &[];
    assert_eq!(looped(nothing, x).found(), ["old-game"]);
    let deep = "drive_c/Games/Mod/data";
    for exe in [
        &format!("GAME/{deep}/run.exe"),
        "C:\\Games\\Mod\\data\\run.exe",
    ] {
        assert_eq!(looped(nothing, exe).found(), Vec::<String>::new(), "{exe}");
    }

    let stopped = |f: Fixture| {
        let kept = trash::references(&f.paths).unwrap().remove(0).prefixes;
        f.unreadable(&kept[0].join("pfx"));
    };
    for exe in ["GAME/pfx/drive_c/x.exe", "Z:\\gone\\PFX\\x.exe"] {
        stopped(looped(nothing, exe));
    }
    for (link, target) in [
        ("dosdevices/c:", "../pfx/drive_c"),
        ("dosdevices/d:", "../pfx/../other"),
        ("drive_c/link", "../pfx/drive_c/Games"),
        ("drive_c/Games/Mod/deep", "../../../pfx/drive_c"),
    ] {
        stopped(looped(&[(link, target)], x));
    }
}

#[test]
fn a_trashed_prefix_that_links_to_where_it_was_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.prefix("game");
    symlink(&used, used.join("pfx")).unwrap();
    let alias = f.root.join("alias");
    symlink(used.join("drive_c"), &alias).unwrap();
    fs::create_dir(used.join("drive_c/Games")).unwrap();
    symlink(&alias, used.join("drive_c/Games/link")).unwrap();
    f.wine("game", &used);
    trash::remove(&f.paths, "game", true).unwrap();
    let kept = trash::references(&f.paths).unwrap().remove(0).prefixes;
    f.unreadable(&kept[0].join("pfx"));
}

#[test]
fn a_trashed_prefix_that_cant_be_read_whole_leaves_nothing_to_list() {
    let f = looped(&[], "C:\\x.exe");
    let kept = trash::references(&f.paths).unwrap().remove(0).prefixes;
    let deep = kept[0].join("drive_c/Games/Mod");
    if locked(&deep) {
        f.unreadable(&kept[0].join("pfx"));
    }
    unlock(&deep);
}

#[test]
fn a_broken_config_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let configs = [
        f.paths.environment_config("game"),
        f.paths.templates_dir().join("mine.toml"),
        f.paths.global_config(),
    ];
    fs::create_dir_all(f.paths.templates_dir()).unwrap();
    for path in configs {
        for text in ["kind = [\n".as_bytes(), b"no_such_key = 1\n", b"# \xff\n"] {
            fs::write(&path, text).unwrap();
            f.unreadable(&path);
        }
        fs::remove_file(&path).unwrap();
        symlink(f.root.join("gone"), &path).unwrap();
        f.unreadable(&path);
        fs::remove_file(&path).unwrap();
    }
    assert_eq!(f.found(), ["old-game"]);
    // Outside a portable folder nothing says where this is.
    f.config("game", &wine_config("somewhere/old"));
    f.unreadable(&f.paths.environment_config("game"));
}

#[test]
fn a_broken_config_is_no_matter_when_every_prefix_is_used() {
    let f = Fixture::new();
    let used = f.prefix("game");
    f.wine("game", &used);
    f.config("broken", "kind = [\n");
    assert_eq!(f.found(), Vec::<String>::new());
    // It can still say which prefix is its own.
    let own = f.prefix("broken");
    f.config(
        "broken",
        &format!("kind = [\nprefix = '{}'\n", own.display()),
    );
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn unreadable_trash_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let dir = f.paths.trash_dir().join("20260926T183000Z-a1b2c3d4");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("manifest.toml"), "not a manifest").unwrap();
    f.unreadable(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let odd = f.paths.trash_dir().join("odd");
    fs::write(&odd, "").unwrap();
    f.unreadable(&f.paths.trash_dir());
    fs::remove_file(&odd).unwrap();

    // A broken config names no prefix in the record, like a native game.
    f.config("game", "kind = [\n");
    let entry = trash::remove(&f.paths, "game", false).unwrap();
    f.unreadable(&f.paths.trash_dir().join(entry.id).join("config.toml"));
}

#[test]
fn unfinished_trash_work_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    f.native("game", "");
    let entry = trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    let dir = f.paths.trash_dir().join(entry.id);
    let manifest = dir.join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = text.replace("phase = \"trashed\"", "phase = \"removing\"");
    fs::write(&manifest, text).unwrap();
    assert_eq!(
        f.skipped(),
        Skipped {
            path: dir,
            why: Why::Unfinished
        }
    );
}

#[test]
fn no_config_folder_leaves_nothing_to_list() {
    let f = Fixture::new();
    fs::remove_dir(f.paths.environments_dir()).unwrap();
    // Nothing to say when there's no prefix either.
    assert_eq!(f.found(), Vec::<String>::new());
    f.prefix("old-game");
    assert_eq!(
        f.skipped(),
        Skipped {
            path: f.paths.environments_dir(),
            why: Why::Missing
        }
    );
}

#[test]
fn a_prefix_folder_that_is_a_link_leaves_nothing_to_list() {
    let f = Fixture::new();
    let real = f.root.join("disk");
    make_prefix(&real.join("old-game"));
    let root = f.paths.default_prefix_root();
    fs::create_dir_all(root.parent().unwrap()).unwrap();
    symlink(&real, &root).unwrap();
    assert_eq!(
        f.skipped(),
        Skipped {
            path: root.clone(),
            why: Why::Linked
        }
    );
    assert!(scan(&f.paths, None, None).keeps("old-game"));
    f.wine("game", &root.join("old-game"));
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn folders_that_cant_be_read_leave_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.prefix("game");
    f.wine("game", &used);
    let users = used.join("drive_c/users");
    fs::create_dir_all(&users).unwrap();
    let state = Runtime::new(&f.paths, "x")
        .dir()
        .parent()
        .unwrap()
        .to_owned();
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(f.paths.templates_dir()).unwrap();
    for dir in [
        f.paths.environments_dir(),
        f.paths.templates_dir(),
        users,
        f.dir("old-game"),
        state,
    ] {
        let denied = locked(&dir);
        let found = find(&f.paths, None);
        unlock(&dir);
        if denied {
            let path = found.unwrap_err().path;
            assert!(path.starts_with(&dir), "{}", path.display());
        }
    }
    let root = f.paths.default_prefix_root();
    let denied = locked(&root);
    let scan = scan(&f.paths, None, None);
    unlock(&root);
    if denied {
        assert_eq!(scan.found.as_ref().unwrap_err().path, root);
        assert!(scan.keeps("anything"));
    }
}

#[test]
fn an_unfinished_snapshot_restore_uses_its_prefix() {
    for portable in [None, Some("usb")] {
        let f = Fixture::at(portable);
        let old = f.prefix("old-game");
        let marker = f.paths.restore_marker("game");
        fs::create_dir_all(marker.parent().unwrap()).unwrap();
        let prefix = f.paths.store(&old).unwrap();
        let prefix = f.paths.expand(&prefix);
        for value in [
            serde_json::json!({ "prefix": prefix }),
            serde_json::json!({ "old_config": wine_config(&old.display().to_string()) }),
        ] {
            fs::write(&marker, value.to_string()).unwrap();
            assert_eq!(f.found(), Vec::<String>::new());
        }
        fs::write(&marker, "{").unwrap();
        f.unreadable(&marker);
        fs::write(&marker, "{}").unwrap();
        assert_eq!(f.found(), ["old-game"]);
        // Its own name is enough.
        let own = f.paths.restore_marker("old-game");
        fs::create_dir_all(own.parent().unwrap()).unwrap();
        fs::write(own, "{}").unwrap();
        assert_eq!(f.found(), Vec::<String>::new());
    }
}

fn gog_state(folder: PathBuf, owner: Option<&str>, journal: bool) -> FolderState {
    FolderState {
        journal: journal.then(|| Journal {
            operation: "op".to_owned(),
            kind: JournalKind::Install,
            target: Target {
                gog_id: 7,
                platform: Platform::Windows,
                language: "en-US".to_owned(),
                track: Track::Installer,
                products: Vec::new(),
            },
            packages: Vec::new(),
            attempted: Vec::new(),
        }),
        ..FolderState::new(folder, owner.map(str::to_owned))
    }
}

fn save_gog(f: &Fixture, state: &FolderState) {
    FolderLock::exclusive(&f.paths, &state.folder, NEVER)
        .unwrap()
        .write(state)
        .unwrap();
}

#[test]
fn a_gog_record_uses_the_prefix_its_folder_is_in() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    save_gog(&f, &gog_state(f.root.join("Games/x"), None, false));
    assert_eq!(f.found(), ["old-game"]);
    save_gog(&f, &gog_state(old.join("drive_c/x"), None, false));
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_gog_owner_with_no_config_is_unfinished_or_lost() {
    let f = Fixture::new();
    f.prefix("old-game");
    let folder = f.root.join("Games/x");
    save_gog(&f, &gog_state(folder.clone(), Some("old-game"), true));
    assert_eq!(f.found(), Vec::<String>::new());
    save_gog(&f, &gog_state(folder, Some("old-game"), false));
    assert_eq!(f.lost(), ["old-game"]);
    f.native("old-game", "");
    assert_eq!(f.found(), ["old-game"]);
    assert_eq!(f.lost(), Vec::<String>::new());
}

#[test]
fn an_epic_record_uses_the_prefix_its_folder_is_in() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let record = epic::game::Record::new("App", old.join("drive_c/x"));
    let lock = epic::game::RecordLock::exclusive(&f.paths, "App", NEVER).unwrap();
    lock.write(&f.paths, &record).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    lock.remove(&f.paths).unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_store_record_that_cant_be_read_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    for dir in [f.paths.gog_folders_dir(), f.paths.epic_games_dir()] {
        fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.toml");
        fs::write(&bad, "version = 9\n").unwrap();
        f.unreadable(&bad);
        fs::remove_file(bad).unwrap();
    }
}

#[test]
fn a_run_thats_going_or_lost_uses_its_prefix() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.native("game", "");
    f.run("game", Some(&old), RunStatus::Running);
    assert_eq!(f.found(), Vec::<String>::new());
    // A finished one doesn't, with a config.
    f.run("game", Some(&old), RunStatus::Exited);
    assert_eq!(f.found(), ["old-game"]);
    assert_eq!(f.lost(), Vec::<String>::new());

    let mut run = Runtime::new(&f.paths, "game")
        .read_state()
        .unwrap()
        .unwrap();
    run.prefix = None;
    run.status = RunStatus::Running;
    run.env = [("SAVES".to_owned(), old.display().to_string())].into();
    Runtime::new(&f.paths, "game").write_state(&run).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    fs::remove_dir_all(f.paths.runtime_dir("game")).unwrap();

    // One under the prefix's own name, from before runs recorded theirs.
    f.run("old-game", None, RunStatus::Running);
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn an_installer_that_never_finished_uses_its_prefix() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.native("game", "");
    let state = |prefix: PathBuf| OperationState {
        operation: Operation::Install,
        program: "setup.exe".to_owned(),
        runner: f.runner(),
        prefix,
        pid: None,
        group: None,
        boot_id: None,
        leader_start: None,
        started_at: Timestamp::now(),
    };
    let runtime = Runtime::new(&f.paths, "game");
    runtime.write_operation(&state(f.root.join("x"))).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    runtime.write_operation(&state(old)).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn saved_state_that_cant_be_read_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let dir = f.paths.runtime_dir("game");
    fs::create_dir_all(&dir).unwrap();
    for file in ["state.toml", "operation.toml"] {
        fs::write(dir.join(file), "status = [").unwrap();
        f.unreadable(&dir);
        fs::remove_file(dir.join(file)).unwrap();
    }
}

#[test]
fn a_finished_run_with_no_config_says_the_config_was_lost() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.run("renamed", Some(&old), RunStatus::Exited);
    assert_eq!(f.lost(), ["old-game"]);
    let scan = scan(&f.paths, None, None);
    assert!(scan.keeps("renamed") && scan.keeps("old-game"));
    assert!(!scan.keeps("other"));
}

#[test]
fn everything_rm_clears_is_a_sign_when_its_still_there() {
    type Leave = fn(&Fixture);
    let signs: [(&str, Leave); 4] = [
        ("state", |f| {
            fs::create_dir_all(f.paths.runtime_dir("old-game")).unwrap();
        }),
        ("history", |f| {
            let log = f.paths.stats_log("old-game");
            fs::create_dir_all(log.parent().unwrap()).unwrap();
            fs::write(log, "").unwrap();
        }),
        ("art", |f| {
            fs::create_dir_all(f.paths.art_dir("old-game")).unwrap();
        }),
        ("library", |f| {
            let text = "schema_version = 1\n[environments.old-game]\nfavorite = true\n";
            fs::write(f.paths.library_file(), text).unwrap();
        }),
    ];
    for (what, leave) in signs {
        let f = Fixture::new();
        f.prefix("old-game");
        f.prefix("old-game-2");
        assert_eq!(f.lost(), Vec::<String>::new());
        leave(&f);
        assert_eq!(f.lost(), ["old-game"], "{what}");
        assert_eq!(f.found(), ["old-game", "old-game-2"]);
        // They're the environment's own while there is one.
        f.native("old-game", "");
        assert_eq!(f.lost(), Vec::<String>::new(), "{what}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_menu_entry_is_a_sign_too() {
    let f = Fixture::new();
    if desktop::supported(&f.paths).is_err() {
        return;
    }
    f.prefix("old-game");
    let entry = f
        .paths
        .applications_dir()
        .join("wineo-old-game-old-game.desktop");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(
        entry,
        "[Desktop Entry]\nName=x\nX-Wineo-Environment=old-game\nX-Wineo-Target=old-game\n",
    )
    .unwrap();
    assert_eq!(f.lost(), ["old-game"]);
}

#[test]
fn a_library_that_cant_be_read_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    fs::write(f.paths.library_file(), "[").unwrap();
    f.unreadable(&f.paths.library_file());
}

#[test]
fn a_removal_on_its_way_to_the_trash_is_seen_in_one_place_or_the_other() {
    thread_local! {
        static FIXTURE: std::cell::RefCell<Option<Fixture>> = const { std::cell::RefCell::new(None) };
    }
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.wine("game", &old);
    let paths = f.paths.clone();
    FIXTURE.with(|fixture| *fixture.borrow_mut() = Some(f));
    BEFORE_CONFIGS.set(Some(|| {
        FIXTURE.with(|fixture| {
            let fixture = fixture.borrow();
            trash::remove(&fixture.as_ref().unwrap().paths, "game", false).unwrap();
        });
    }));
    assert_eq!(find(&paths, None), Ok(Vec::new()));
    assert!(!paths.environment_config("game").exists());
}

#[test]
fn a_portable_folder_is_looked_in_by_its_own_configs() {
    let f = Fixture::at(Some("usb"));
    f.prefix("old-game");
    f.prefix("game");
    assert_eq!(f.found(), ["game", "old-game"]);
    f.config("game", &wine_config("prefixes/game"));
    assert_eq!(f.found(), ["old-game"]);
    // A link in the folder, by a path relative to it.
    symlink(f.dir("old-game"), f.root.join("usb/link")).unwrap();
    f.native("tool", "[targets.tool]\nexe = 'link/drive_c/x'\n");
    assert_eq!(f.found(), Vec::<String>::new());
}

/// A hook or argument, in a native game's config.
fn says(f: &Fixture, text: &str) {
    let quoted = toml_edit::Value::from(text);
    f.native("game", &format!("[hooks]\nbefore = {quoted}\n"));
}

#[test]
fn a_windows_path_in_a_proton_prefix_is_read_in_its_pfx() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let pfx = f.dir("game/pfx");
    make_prefix(&pfx);
    fs::create_dir_all(pfx.join("drive_c/a/b")).unwrap();
    symlink(old.join("drive_c"), pfx.join("drive_c/a/b/games")).unwrap();
    f.wine("game", &f.dir("game"));
    assert_eq!(f.found(), ["old-game"]);
    let config = wine_config(&f.dir("game").display().to_string());
    f.config(
        "game",
        &format!("{config}[targets.game]\nexe = 'C:\\a\\b\\games\\x.exe'\n"),
    );
    assert_eq!(f.found(), Vec::<String>::new());
}

/// Bind mounts and folders that ignore case give one folder two paths. A test
/// can't make either without a mount of its own, so this gives the two the
/// same identity. The CLI has an ignored test with a real bind mount.
#[test]
fn the_same_folder_by_another_path_is_the_same_place() {
    let f = Fixture::new();
    let old = Place::of(&f.prefix("old-game"));
    let other = f.root.join("other");
    fs::create_dir_all(other.join("inner")).unwrap();
    let mut mounted = Place::of(&other);
    let mut inside = Place::of(&other.join("inner/missing"));
    assert!(!mounted.is(&old) && !inside.is_in(&old) && !old.is_in(&mounted));
    let at = inside
        .ids
        .iter()
        .position(|id| *id == mounted.ids[0])
        .unwrap();
    inside.ids[at] = old.ids[0];
    mounted.ids[0] = old.ids[0];
    assert!(mounted.is(&old) && inside.is_in(&old));
    assert!(!inside.is(&old));
    // What's missing has the identity of the folder it would be in.
    let missing = Place::of(&f.dir("old-game/missing"));
    assert!(missing.is_in(&old) && !old.is_in(&missing));
}

#[test]
fn a_path_that_cant_be_looked_at_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let shut = f.root.join("shut");
    fs::create_dir_all(shut.join("inner")).unwrap();
    says(&f, &format!("{}/inner", shut.display()));
    let denied = locked(&shut);
    let found = find(&f.paths, None);
    unlock(&shut);
    if denied {
        assert_eq!(found.unwrap_err().path, shut.join("inner"));
    }
    assert_eq!(f.found(), ["old-game"]);
    // A name too long to be one is nowhere.
    says(&f, &format!("/{}", "x".repeat(300)));
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_used_prefix_on_a_disk_that_isnt_there_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let missing = |path: &Path| {
        let environment = "game".to_owned();
        assert_eq!(
            f.skipped(),
            Skipped {
                path: path.to_owned(),
                why: Why::Unplugged { environment }
            }
        );
    };
    // Its folder's own folder is gone too.
    let away = f.root.join("disk/games");
    f.wine("game", &away);
    missing(&away);
    // Only the prefix is, and it was never started.
    let near = f.root.join("games");
    f.wine("game", &near);
    assert_eq!(f.found(), ["old-game"]);
    // It was: by its saved state, or its history.
    let state = f.paths.runtime_dir("game");
    fs::create_dir_all(&state).unwrap();
    missing(&near);
    fs::remove_dir(&state).unwrap();
    let log = f.paths.stats_log("game");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "").unwrap();
    missing(&near);
    // An empty mount point is no prefix either.
    fs::create_dir(&near).unwrap();
    missing(&near);
    make_prefix(&near);
    assert_eq!(f.found(), ["old-game"]);
    fs::remove_dir_all(&near).unwrap();
    make_prefix(&near.join("pfx"));
    assert_eq!(f.found(), ["old-game"]);
    fs::remove_file(&log).unwrap();
    // A link to where the disk was.
    fs::remove_dir_all(&near).unwrap();
    symlink(&away, &near).unwrap();
    f.unreadable(&near);
    // A config set aside only counts for what it names.
    fs::remove_file(f.paths.environment_config("game")).unwrap();
    let aside = f.paths.environments_dir().join("game.toml.bak");
    fs::write(aside, wine_config(&away.display().to_string())).unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_trashed_prefix_on_a_disk_that_isnt_there_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let disk = f.root.join("disk");
    let away = f.root.join("unplugged");
    let empty = |f: &Fixture| fs::remove_dir_all(f.paths.trash_dir()).unwrap();
    // Left where it was, with its folder's own folder gone.
    make_prefix(&disk.join("game"));
    f.wine("game", &disk.join("game"));
    trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    fs::rename(&disk, &away).unwrap();
    let id = trash::list(&f.paths).unwrap().remove(0).id;
    let environment = "game".to_owned();
    assert_eq!(
        f.skipped(),
        Skipped {
            path: disk.join("game"),
            why: Why::UnpluggedTrash { environment, id }
        }
    );
    empty(&f);

    // Never built, and never started.
    f.wine("game", &f.root.join("near"));
    trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    empty(&f);
    // The same with history.
    f.wine("game", &f.root.join("near"));
    let log = f.paths.stats_log("game");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "").unwrap();
    trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(f.skipped().path, f.root.join("near"));
    empty(&f);

    // Moved into the trash on its own disk.
    fs::rename(&away, &disk).unwrap();
    f.wine("game", &disk.join("game"));
    let id = trash::remove(&f.paths, "game", true).unwrap().id;
    assert_eq!(f.found(), ["old-game"]);
    fs::rename(disk.join(".wineo-trash"), disk.join("gone")).unwrap();
    let kept = disk.join(".wineo-trash");
    let skipped = f.skipped();
    assert!(skipped.path.starts_with(&kept));
    let environment = "game".to_owned();
    assert_eq!(skipped.why, Why::UnpluggedTrash { environment, id });
    // Also with another prefix where it was.
    make_prefix(&disk.join("game"));
    assert!(f.skipped().path.starts_with(&kept));
}

/// The prefix folder was just listed, so a prefix that isn't in it is gone.
#[test]
fn a_used_prefix_deleted_by_hand_is_no_matter() {
    let play = |f: &Fixture| {
        let used = f.prefix("game");
        f.wine("game", &used);
        f.run("game", Some(&used), RunStatus::Exited);
        let log = f.paths.stats_log("game");
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(log, "").unwrap();
        used
    };
    for portable in [None, Some("usb")] {
        let f = Fixture::at(portable);
        f.prefix("old-game");
        // Deleted, then removed.
        fs::remove_dir_all(play(&f)).unwrap();
        assert_eq!(f.found(), ["old-game"]);
        trash::remove(&f.paths, "game", false).unwrap();
        assert_eq!(f.found(), ["old-game"]);
        fs::remove_dir_all(f.paths.trash_dir()).unwrap();
        // Removed, then deleted.
        let used = play(&f);
        trash::remove(&f.paths, "game", false).unwrap();
        fs::remove_dir_all(&used).unwrap();
        assert_eq!(f.found(), ["old-game"]);
        fs::remove_dir_all(f.paths.trash_dir()).unwrap();

        // A mount point is still there, and so is a link to one.
        let used = play(&f);
        fs::remove_dir_all(&used).unwrap();
        fs::create_dir(&used).unwrap();
        assert_eq!(f.skipped().path, used);
        fs::remove_dir(&used).unwrap();
        symlink(f.root.join("unplugged"), &used).unwrap();
        f.unreadable(&used);
    }
}

/// Makes `path` a link to something missing.
fn dead_links(f: &Fixture, path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(f.root.join("unplugged"), path).unwrap();
}

#[test]
fn a_dead_link_where_something_is_kept_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    f.native("game", "");
    let art = f.paths.art_dir("x");
    let stats = f.paths.stats_log("x");
    let state = f.paths.runtime_dir("game");
    let mut links = vec![
        f.paths.templates_dir(),
        f.paths.library_file(),
        f.paths.gog_folders_dir(),
        f.paths.epic_games_dir(),
        f.paths.trash_dir(),
        crate::trash::pending_dir(&f.paths),
        art.parent().unwrap().to_owned(),
        stats.parent().unwrap().to_owned(),
        f.paths.runtime_dir("old-game"),
        f.paths.stats_log("old-game"),
        f.paths.art_dir("old-game"),
        state.clone(),
        state.join("state.toml"),
        state.join("operation.toml"),
        f.paths.environments_dir().join("set-aside"),
        f.paths.restore_marker("x"),
        // Of the store's folder, not its records'.
        f.paths.epic_games_dir().parent().unwrap().to_owned(),
    ];
    if let Some(dir) = desktop::applications_dir(&f.paths) {
        links.extend([dir.clone(), dir.join("wineo-game-game.desktop")]);
    }
    for link in links {
        // What the last one made on the way is in the way of a folder's link.
        if link.is_dir() {
            fs::remove_dir_all(&link).unwrap();
        }
        dead_links(&f, &link);
        let skipped = f.skipped();
        assert_eq!(skipped.why, Why::Unreadable, "{}", link.display());
        assert!(
            skipped.path.starts_with(&link) || link.starts_with(&skipped.path),
            "{} for {}",
            skipped.path.display(),
            link.display()
        );
        fs::remove_file(&link).unwrap();
        assert_eq!(f.found(), ["old-game"], "{}", link.display());
    }
}

#[test]
fn a_dead_drive_c_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let used = f.prefix("game");
    f.wine("game", &used);
    fs::remove_dir(used.join("drive_c")).unwrap();
    dead_links(&f, &used.join("drive_c"));
    f.unreadable(&used.join("drive_c"));
}

#[test]
fn a_dead_link_that_leads_into_a_prefix_counts() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let link = f.root.join("link");
    symlink(old.join("drive_c/gone"), &link).unwrap();
    let second = f.root.join("second");
    symlink(&link, &second).unwrap();
    for link in [link.clone(), second, link.join("more")] {
        says(&f, &link.display().to_string());
        assert_eq!(f.found(), Vec::<String>::new());
    }
    let around = f.root.join("around");
    symlink(&around, &around).unwrap();
    says(&f, &around.display().to_string());
    // It leads nowhere, and can't be looked at.
    f.unreadable(&around);
}

#[test]
fn only_files_that_can_be_read_are_searched_beside_the_configs() {
    let f = Fixture::new();
    f.prefix("old-game");
    let dir = f.paths.environments_dir();
    fs::create_dir_all(&dir).unwrap();
    // Reading this would wait for someone to write to it.
    let status = std::process::Command::new("mkfifo")
        .arg(dir.join("pipe"))
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(f.found(), ["old-game"]);
    let shut = dir.join("game.toml.bak");
    fs::write(&shut, "").unwrap();
    if locked(&shut) {
        f.unreadable(&shut);
    }
    unlock(&shut);
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_linked_folder_beside_the_configs_is_read_like_a_real_one() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.prefix("other");
    let aside = f.root.join("aside");
    fs::create_dir_all(aside.join("deeper")).unwrap();
    // Around in circles, to itself and to the configs.
    symlink(&aside, aside.join("deeper/again")).unwrap();
    symlink(f.paths.environments_dir(), aside.join("configs")).unwrap();
    let link = f.paths.environments_dir().join("aside");
    symlink(&aside, &link).unwrap();
    // The configs aren't read again as text, where a comment would count.
    f.native("tool", "# not old-game\n");
    assert_eq!(f.found(), ["old-game", "other"]);
    let text = wine_config(&old.display().to_string());
    fs::write(aside.join("deeper/game.toml"), text).unwrap();
    // A broken one there names nothing, and isn't in the way.
    fs::write(aside.join("broken.toml"), "kind = [\n").unwrap();
    assert_eq!(f.found(), ["other"]);
}

#[test]
fn a_link_to_more_than_configs_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    let many = f.root.join("many");
    for index in 0..=MOST_FOLDERS {
        fs::create_dir_all(many.join(index.to_string())).unwrap();
    }
    let link = f.paths.environments_dir().join("many");
    symlink(&many, &link).unwrap();
    assert!(f.skipped().path.starts_with(&link));
    fs::remove_file(&link).unwrap();
    fs::remove_dir(many.join("0")).unwrap();
    symlink(&many, &link).unwrap();
    // The link itself is one.
    fs::remove_dir(many.join("1")).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    fs::remove_file(&link).unwrap();

    let aside = |name: &str, length: u64| {
        let path = f.paths.environments_dir().join(name);
        fs::write(&path, " ".repeat(length as usize)).unwrap();
        path
    };
    let huge = aside("huge.bak", MOST_IN_FILE);
    assert_eq!(f.found(), ["old-game"]);
    aside("huge.bak", MOST_IN_FILE + 1);
    f.unreadable(&huge);
    // Together, over folders as well.
    for index in 0..MOST_IN_ALL / MOST_IN_FILE {
        aside(&format!("{index}.bak"), MOST_IN_FILE);
    }
    fs::remove_file(huge).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    fs::create_dir_all(f.paths.templates_dir()).unwrap();
    fs::write(f.paths.templates_dir().join("one.bak"), "x").unwrap();
    assert_eq!(f.skipped().why, Why::Unreadable);
}

#[test]
fn a_tools_own_folder_beside_the_configs_is_not_read() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let git = f.paths.environments_dir().join(".git");
    fs::create_dir(&git).unwrap();
    fs::write(
        git.join("game.toml"),
        wine_config(&old.display().to_string()),
    )
    .unwrap();
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_restore_on_its_way_out_of_the_trash_is_seen_in_one_place_or_the_other() {
    thread_local! {
        static FIXTURE: std::cell::RefCell<Option<(Fixture, String)>> =
            const { std::cell::RefCell::new(None) };
    }
    let f = Fixture::new();
    let old = f.prefix("old-game");
    f.wine("game", &old);
    let entry = trash::remove(&f.paths, "game", false).unwrap();
    let paths = f.paths.clone();
    FIXTURE.with(|fixture| *fixture.borrow_mut() = Some((f, entry.id)));
    AFTER_CONFIGS.set(Some(|| {
        FIXTURE.with(|fixture| {
            let fixture = fixture.borrow();
            let (f, id) = fixture.as_ref().unwrap();
            trash::restore(&f.paths, id).unwrap();
        });
    }));
    // A second one, so the trash is read again.
    make_prefix(&paths.default_prefix_root().join("other"));
    let found = find(&paths, None).unwrap();
    assert_eq!(
        found.iter().map(Leftover::name).collect::<Vec<_>>(),
        ["other"]
    );
    assert!(paths.environment_config("game").exists());
}

#[test]
fn work_that_only_left_its_marker_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    f.native("game", "");
    trash::set_trash_failpoint(Some("remove.after_manifest"));
    trash::remove(&f.paths, "game", false).unwrap_err();
    fs::remove_dir_all(f.paths.trash_dir()).unwrap();
    fs::create_dir(f.paths.trash_dir()).unwrap();
    let skipped = f.skipped();
    assert_eq!(skipped.why, Why::Unfinished);
    assert!(
        skipped
            .path
            .starts_with(crate::trash::pending_dir(&f.paths))
    );
}

#[test]
fn work_begun_in_another_root_uses_its_prefix() {
    for include in [false, true] {
        let host = Fixture::new();
        fs::create_dir_all(host.root.join("usb/environments")).unwrap();
        let home = OsString::from(&host.root);
        let portable = Paths::select(
            move |key| (key == "HOME").then(|| home.clone()),
            Some(&host.root.join("usb")),
        )
        .unwrap();
        fs::create_dir_all(portable.environments_dir()).unwrap();
        let old = portable.default_prefix_root().join("old-game");
        make_prefix(&old);
        make_prefix(&portable.default_prefix_root().join("other"));
        host.wine("game", &old);
        trash::set_trash_failpoint(Some("remove.after_manifest"));
        trash::remove(&host.paths, "game", include).unwrap_err();
        let found = find(&portable, None).unwrap();
        let names: Vec<_> = found.iter().map(Leftover::name).collect();
        assert_eq!(names, ["other"], "{include}");
        if include {
            // Moved, but not said to be yet.
            let id = fs::read_dir(host.paths.trash_dir())
                .unwrap()
                .next()
                .unwrap();
            let kept = portable.default_prefix_root().join(".wineo-trash");
            let kept = kept.join(id.unwrap().file_name()).join("prefix");
            fs::create_dir_all(kept.parent().unwrap()).unwrap();
            fs::rename(&old, &kept).unwrap();
            let found = find(&portable, None).unwrap();
            assert_eq!(found.len(), 1);
            fs::rename(&kept, &old).unwrap();
        }
        // Both places it could be in are in the folder that was listed.
        fs::remove_dir_all(&old).unwrap();
        assert_eq!(find(&portable, None).unwrap().len(), 1);
    }
}

#[test]
fn work_begun_in_another_root_on_a_disk_that_isnt_there_leaves_nothing_to_list() {
    let host = Fixture::new();
    let home = OsString::from(&host.root);
    let portable = Paths::select(
        move |key| (key == "HOME").then(|| home.clone()),
        Some(&host.root.join("usb")),
    )
    .unwrap();
    fs::create_dir_all(portable.environments_dir()).unwrap();
    make_prefix(&portable.default_prefix_root().join("other"));
    let used = host.root.join("disk/game");
    make_prefix(&used);
    host.wine("game", &used);
    trash::set_trash_failpoint(Some("remove.after_manifest"));
    trash::remove(&host.paths, "game", false).unwrap_err();
    assert_eq!(find(&portable, None).unwrap().len(), 1);
    fs::remove_dir_all(host.root.join("disk")).unwrap();
    assert_eq!(
        find(&portable, None),
        Err(Skipped {
            path: used,
            why: Why::Unfinished
        })
    );
}

#[test]
fn links_in_a_prefix_that_work_in_another_root_left_alone_count() {
    let host = Fixture::new();
    let home = OsString::from(&host.root);
    let portable = Paths::select(
        move |key| (key == "HOME").then(|| home.clone()),
        Some(&host.root.join("usb")),
    )
    .unwrap();
    fs::create_dir_all(portable.environments_dir()).unwrap();
    let old = portable.default_prefix_root().join("old-game");
    make_prefix(&old);
    let used = host.prefix("game");
    symlink(old.join("drive_c"), used.join("dosdevices/d:")).unwrap();
    host.wine("game", &used);
    assert_eq!(find(&portable, None).unwrap().len(), 1);
    trash::set_trash_failpoint(Some("remove.after_manifest"));
    trash::remove(&host.paths, "game", false).unwrap_err();
    assert_eq!(find(&portable, None), Ok(Vec::new()));
}

#[test]
fn an_installer_under_a_prefixes_own_name_uses_it() {
    let f = Fixture::new();
    f.prefix("old-game");
    let state = OperationState {
        operation: Operation::Install,
        program: "setup.exe".to_owned(),
        runner: f.runner(),
        prefix: f.root.join("elsewhere"),
        pid: None,
        group: None,
        boot_id: None,
        leader_start: None,
        started_at: Timestamp::now(),
    };
    let runtime = Runtime::new(&f.paths, "old-game");
    runtime.write_operation(&state).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn a_store_that_cant_be_listed_leaves_nothing_to_list() {
    let f = Fixture::new();
    f.prefix("old-game");
    for dir in [f.paths.gog_folders_dir(), f.paths.epic_games_dir()] {
        fs::create_dir_all(dir.parent().unwrap()).unwrap();
        fs::write(&dir, "").unwrap();
        f.unreadable(&dir);
        fs::remove_file(dir).unwrap();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn menu_entries_that_cant_be_read_leave_nothing_to_list() {
    let f = Fixture::new();
    if desktop::supported(&f.paths).is_err() {
        return;
    }
    f.prefix("old-game");
    let dir = f.paths.applications_dir();
    let ours = dir.join("wineo-old-game-old-game.desktop");
    fs::create_dir_all(&dir).unwrap();
    // Someone else's is no matter.
    symlink(f.root.join("gone"), dir.join("other.desktop")).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    fs::write(&ours, "").unwrap();
    for path in [ours, dir] {
        let denied = locked(&path);
        let read = desktop::list(&f.paths).unwrap();
        let alone = find(&f.paths, None);
        let given = scan(&f.paths, None, Some(&read)).found;
        unlock(&path);
        if denied {
            assert_eq!(alone.unwrap_err().path, path);
            assert_eq!(given.unwrap_err().path, path);
        }
    }
}

/// The library every acceptance checkpoint starts from. It has one prefix
/// with no environment for New to take over, and three for Checkup.
#[test]
fn the_acceptance_library_has_only_the_ones_made_for_it() {
    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("library");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/acceptance-library.sh");
    let output = std::process::Command::new(script)
        .arg(&library)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let home = OsString::from(root.path());
    let paths = Paths::select(|key| (key == "HOME").then(|| home.clone()), Some(&library)).unwrap();
    let found = find(&paths, None).unwrap();
    let listed: Vec<_> = found
        .iter()
        .map(|leftover| (leftover.name(), leftover.config_missing))
        .collect();
    assert_eq!(
        listed,
        [
            ("adopt-me", false),
            ("leftover-lost", true),
            ("leftover-plain", false),
            ("leftover-snapshots", false),
        ]
    );
    let old = paths.default_prefix_root().join("leftover-snapshots");
    let naming = super::naming::choose(&paths, &old).unwrap();
    assert_eq!(naming.name, "leftover-saga");
    assert_eq!(naming.labels, ["before-the-patch", "first-boss"]);
    for (name, _) in listed {
        fs::remove_dir_all(paths.default_prefix_root().join(name)).unwrap();
    }
    assert_eq!(find(&paths, None), Ok(Vec::new()));
}

#[test]
fn a_trashed_prefixs_drives_are_followed_where_it_is_now() {
    for inner in ["", "pfx"] {
        for exe in [
            r"C:\Games\Mod\data\run.exe",
            "drive_c/Games/Mod/data/run.exe",
        ] {
            let f = Fixture::new();
            let old = f.prefix("old-game");
            fs::create_dir_all(old.join("drive_c/data")).unwrap();
            fs::write(old.join("drive_c/data/run.exe"), "").unwrap();
            f.prefix("other");
            let used = f.dir("game");
            make_prefix(&used.join(inner));
            let deep = used.join(inner).join("drive_c/Games/Mod");
            fs::create_dir_all(&deep).unwrap();
            symlink(old.join("drive_c/data"), deep.join("data")).unwrap();
            let exe = if exe.starts_with('C') {
                exe.to_owned()
            } else {
                used.join(inner).join(exe).display().to_string()
            };
            let config = wine_config(&used.display().to_string());
            f.config("game", &format!("{config}[targets.game]\nexe = '{exe}'\n"));
            assert_eq!(f.found(), ["other"], "{exe}");
            trash::remove(&f.paths, "game", true).unwrap();
            assert!(!used.exists());
            assert_eq!(f.found(), ["other"], "{exe}");
        }
    }
}

/// An empty folder can be where a disk goes, as it is for `prefix::build_plan`.
#[test]
fn an_empty_folder_around_a_missing_prefix_is_a_disk_that_isnt_there() {
    let f = Fixture::new();
    f.prefix("old-game");
    let disk = f.root.join("disk");
    fs::create_dir(&disk).unwrap();
    f.wine("game", &disk.join("game"));
    assert_eq!(
        f.skipped(),
        Skipped {
            path: disk.join("game"),
            why: Why::Unplugged {
                environment: "game".to_owned()
            }
        }
    );
    // One that holds other things is mounted, and the prefix was never built.
    fs::write(disk.join("other"), "").unwrap();
    assert_eq!(f.found(), ["old-game"]);
    // Unless what it holds can't be listed.
    fs::set_permissions(&disk, fs::Permissions::from_mode(0o300)).unwrap();
    let shut = fs::read_dir(&disk).is_err();
    let found = find(&f.paths, None);
    unlock(&disk);
    assert_eq!(found.is_err(), shut);
    // wineo's own prefix folder is no mount point's stand-in, however deep.
    fs::create_dir_all(f.dir("group")).unwrap();
    f.wine("game", &f.dir("group/game"));
    assert_eq!(f.found(), ["old-game"]);
}

/// The disk can be mounted right where the prefix is, too.
#[test]
fn an_empty_prefix_that_was_never_started_is_a_disk_that_isnt_there() {
    let f = Fixture::new();
    f.prefix("old-game");
    let disk = f.root.join("disk");
    let used = disk.join("game");
    fs::create_dir_all(&used).unwrap();
    fs::write(disk.join("other"), "").unwrap();
    f.wine("game", &used);
    let environment = "game".to_owned();
    let why = Why::Unplugged { environment };
    assert_eq!(
        f.skipped(),
        Skipped {
            path: used.clone(),
            why
        }
    );
    // Something in it was put there without a disk.
    fs::write(used.join("notes"), "").unwrap();
    assert_eq!(f.found(), ["old-game"]);
    // In wineo's own prefix folder it's only a prefix that isn't built yet.
    fs::create_dir_all(f.dir("game")).unwrap();
    f.wine("game", &f.dir("game"));
    assert_eq!(f.found(), ["old-game"]);
}

#[test]
fn a_trashed_prefix_that_was_there_has_to_be_found() {
    let f = Fixture::new();
    f.prefix("old-game");
    let disk = f.root.join("disk");
    let used = disk.join("game");
    make_prefix(&used);
    f.wine("game", &used);
    trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(f.found(), ["old-game"]);
    fs::remove_dir_all(&used).unwrap();
    assert_eq!(f.skipped().path, used);
    // Whatever else is where it was.
    fs::write(disk.join("other"), "").unwrap();
    assert_eq!(f.skipped().path, used);
}

#[test]
fn a_link_in_a_used_prefix_that_cant_be_followed_leaves_nothing_to_list() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let used = f.prefix("game");
    f.wine("game", &used);
    let users = used.join("drive_c/users/me");
    fs::create_dir_all(&users).unwrap();
    let saves = users.join("Saves");
    symlink(&saves, &saves).unwrap();
    f.unreadable(&saves);
    fs::remove_file(&saves).unwrap();

    let shut = f.root.join("shut");
    fs::create_dir(&shut).unwrap();
    symlink(&old, shut.join("link")).unwrap();
    symlink(shut.join("link"), &saves).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
    let denied = locked(&shut);
    let found = find(&f.paths, None);
    unlock(&shut);
    if denied {
        assert_eq!(found.unwrap_err().path, saves);
    }
}

#[test]
fn a_folder_made_while_its_looked_at_is_not_taken_for_its_parent() {
    let f = Fixture::new();
    let dir = f.root.join("flickers");
    let parent = f.root.metadata().unwrap();
    let parent = (parent.dev(), parent.ino());
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                fs::create_dir(&dir).unwrap();
                fs::remove_dir(&dir).unwrap();
            }
        });
        let wrong = (0..30_000)
            .map(|_| Place::of(&dir))
            .filter(|place| place.exists && place.ids[0] == parent)
            .count();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(wrong, 0);
    });
}

#[test]
fn a_path_inside_other_text_counts_by_where_it_leads() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let link = f.root.join("link");
    symlink(&old, &link).unwrap();
    // A name with a colon of its own.
    symlink(old.join("drive_c"), f.root.join("odd:link")).unwrap();
    let link = link.display();
    let windows = link.to_string().replace('/', "\\");
    for text in [
        format!("--prefix={link}"),
        format!("--prefix={link}/drive_c/gone"),
        "X=~/link/a=b".to_owned(),
        format!("/usr/lib:{link}:/lib"),
        format!("{link}:/lib"),
        format!("PATH=/lib:{link}"),
        format!("PATH={link}:/lib"),
        format!("--prefix={link}:odd"),
        format!("--exe=Z:{windows}\\x.exe"),
        format!("Z:/lib:Z:{link}"),
        format!("z:{windows}:/lib"),
        format!("a:{link}"),
        format!("Z:\\lib;Z:{windows}"),
        "$HOME/link:/lib".to_owned(),
        "--exe=~/odd:link/x".to_owned(),
    ] {
        says(&f, &text);
        assert_eq!(f.found(), Vec::<String>::new(), "{text}");
    }
    for text in [
        "--prefix=~/other",
        "/lib:~/other:",
        "=",
        ":",
        "x=:=",
        "Z:",
        "Z:/lib;:",
    ] {
        says(&f, text);
        assert_eq!(f.found(), ["old-game"], "{text}");
    }
}

#[test]
fn a_drive_inside_other_text_is_the_environments_own() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let used = f.prefix("game");
    let deep = used.join("drive_c/a/b");
    fs::create_dir_all(&deep).unwrap();
    symlink(&old, deep.join("link")).unwrap();
    let config = wine_config(&used.display().to_string());
    for text in [r"C:\x;C:\a\b\link", r"-d=C:\a\b\link\x"] {
        f.config("game", &format!("{config}[env]\nX = '{text}'\n"));
        assert_eq!(f.found(), Vec::<String>::new(), "{text}");
    }
}

/// A file that's there says where its path leads, so its names aren't searched.
#[test]
fn a_trashed_prefixs_own_files_name_no_other_prefix() {
    let f = Fixture::new();
    f.prefix("steam");
    let used = f.prefix("game");
    fs::create_dir_all(used.join("drive_c/steam")).unwrap();
    let exe = used.join("drive_c/steam/x.exe");
    fs::write(&exe, "").unwrap();
    let config = wine_config(&used.display().to_string());
    let target = format!("[targets.game]\nexe = '{}'\n", exe.display());
    f.config("game", &format!("{config}{target}"));
    assert_eq!(f.found(), ["steam"]);
    trash::remove(&f.paths, "game", true).unwrap();
    assert_eq!(f.found(), ["steam"]);
    // Only the trashed config's paths lead there.
    f.native("tool", &target);
    assert_eq!(f.found(), Vec::<String>::new());
}

#[test]
fn saved_state_that_could_point_anywhere_keeps_its_name() {
    let f = Fixture::new();
    f.prefix("old-game");
    let keeps = |name: &str| scan(&f.paths, None, None).keeps(name);
    let link = f.root.join("link");
    Runtime::new(&f.paths, "renamed")
        .write_operation(&OperationState {
            operation: Operation::Install,
            program: "setup.exe".to_owned(),
            runner: f.runner(),
            prefix: link.clone(),
            pid: None,
            group: None,
            boot_id: None,
            leader_start: None,
            started_at: Timestamp::now(),
        })
        .unwrap();
    assert!(!keeps("renamed"));
    symlink(f.root.join("unplugged"), &link).unwrap();
    assert!(keeps("renamed"));
    f.unreadable(&link);
    assert!(!keeps("another"));

    let state = f.paths.runtime_dir("renamed");
    let state = state.parent().unwrap();
    fs::remove_dir_all(state).unwrap();
    assert!(!keeps("another"));
    symlink(f.root.join("unplugged"), state).unwrap();
    assert!(keeps("another"));
}

#[test]
fn a_piece_can_be_relative_to_a_portable_folder() {
    let f = Fixture::at(Some("usb"));
    let old = f.prefix("old-game");
    symlink(&old, f.root.join("usb/link")).unwrap();
    f.native("game", "[targets.game]\nexe = 'x:link/drive_c'\n");
    assert_eq!(f.found(), Vec::<String>::new());
}
