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

#[test]
fn a_config_names_it_however_it_is_written() {
    let f = Fixture::new();
    f.prefix("old-game");
    let full = f.dir("old-game").display().to_string();
    let rest = full
        .strip_prefix(&f.root.display().to_string())
        .unwrap()
        .to_owned();
    let windows = |path: &str| path.replace('/', "\\");
    let link = f.root.join("link");
    symlink(f.dir("old-game"), &link).unwrap();
    for text in [
        full.clone(),
        format!("{full}/drive_c/x.exe"),
        format!("~{rest}"),
        format!("$HOME{rest}"),
        format!("${{HOME}}{rest}"),
        "prefixes/old-game".to_owned(),
        "./prefixes/old-game/drive_c".to_owned(),
        "ls prefixes//old-game".to_owned(),
        "~/link/x".to_owned(),
        "ls $HOME/link".to_owned(),
        "ls ${HOME}/link".to_owned(),
        // Where these lead can't be known.
        "/mnt/$DISK/prefixes/old-game".to_owned(),
        "$HOMES/prefixes/old-game".to_owned(),
        "D:\\wineo\\prefixes\\old-game".to_owned(),
        format!("Z:{}", windows(&full)),
        format!("z:{full}"),
        format!("Z:{}", windows(&full).to_uppercase()),
        format!("z:{}\\drive_c", windows(&full).to_uppercase()),
        format!("--prefix={full}"),
        format!("WINEPREFIX=~{rest} wine x.exe; true"),
        format!("rm -r \"$HOME\"{rest}"),
        format!(
            "{}//prefixes//old-game",
            f.root.join(".local/share/wineo").display()
        ),
        format!("cp {full}. Then"),
        "$XDG_DATA_HOME/wineo/prefixes/old-game".to_owned(),
        link.display().to_string(),
        format!("--dir={}/drive_c", link.display()),
        format!("{}/../old-game", full),
    ] {
        let quoted = toml_edit::Value::from(text.as_str());
        f.native(
            "game",
            &format!("[targets.game]\nexe = '/x'\nargs = [{quoted}]\n"),
        );
        assert_eq!(f.found(), Vec::<String>::new(), "{text}");
    }
    for text in [
        format!("{full}-2"),
        format!("{full}.bak"),
        format!("{full}2"),
        format!("{full}_x/y"),
        "/mnt/prefixes/old-game".to_owned(),
        "myprefixes/old-game".to_owned(),
        "~/other/prefixes/old-game".to_owned(),
        "$HOME/other/prefixes/old-game".to_owned(),
        "${HOME}/other/prefixes/old-game".to_owned(),
        "old-game".to_owned(),
        full.to_uppercase(),
        "Z:\\mnt\\prefixes\\old-game".to_owned(),
        f.paths.default_prefix_root().display().to_string(),
        "~".to_owned(),
        "/".to_owned(),
    ] {
        let quoted = toml_edit::Value::from(text.as_str());
        f.native(
            "game",
            &format!("[targets.game]\nexe = '/x'\nargs = [{quoted}]\n"),
        );
        assert_eq!(f.found(), ["old-game"], "{text}");
    }
}

#[test]
fn a_name_with_a_space_is_found_as_a_shell_writes_it() {
    let f = Fixture::new();
    f.prefix("old game");
    for command in [
        "ls ~/.local/share/wineo/prefixes/old\\ game",
        "ls ~/.local/share/wineo/prefixes/'old game'/x",
        "ls \"$HOME/.local/share/wineo/prefixes/old game\"",
    ] {
        let command = command.replace(
            ".local/share/wineo/prefixes",
            f.paths
                .default_prefix_root()
                .strip_prefix(&f.root)
                .unwrap()
                .to_str()
                .unwrap(),
        );
        f.native(
            "game",
            &format!(
                "[hooks]\nbefore = {}\n",
                toml_edit::Value::from(command.as_str())
            ),
        );
        assert_eq!(f.found(), Vec::<String>::new(), "{command}");
    }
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
        // Around it, by its real path.
        (
            "game.toml~",
            wine_config(&link.join("inner").display().to_string()),
        ),
    ] {
        fs::write(dir.join(name), text).unwrap();
        assert_eq!(f.found(), ["other"], "{name}");
        fs::remove_file(dir.join(name)).unwrap();
    }
    // One that names nothing is no matter, however broken.
    fs::write(dir.join("not valid.toml"), "kind = [\n").unwrap();
    assert_eq!(f.found(), ["old-game", "other"]);
    // A prefix around them both is a use of both.
    let around = f.paths.default_prefix_root();
    let text = wine_config(&around.parent().unwrap().display().to_string());
    fs::write(dir.join("game.toml.bak"), text).unwrap();
    assert_eq!(f.found(), Vec::<String>::new());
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
    before_configs(|| {
        FIXTURE.with(|fixture| {
            let fixture = fixture.borrow();
            trash::remove(&fixture.as_ref().unwrap().paths, "game", false).unwrap();
        });
    });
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

/// The library every acceptance checkpoint starts from. It has one prefix
/// with no environment, for New to take over.
#[test]
fn the_acceptance_library_has_only_the_one_made_for_new() {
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
    let names: Vec<&str> = found.iter().map(Leftover::name).collect();
    assert_eq!(names, ["adopt-me"]);
    assert!(!found[0].config_missing);
    fs::remove_dir_all(paths.default_prefix_root().join("adopt-me")).unwrap();
    assert_eq!(find(&paths, None), Ok(Vec::new()));
}
