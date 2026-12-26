//! Prefixes no environment uses, as validate reports them, and what `--fix`
//! leaves alone for them.

use super::*;

/// What `--fix` does, once.
fn fix_all(f: &Fixture) {
    for fix in f.check().fixes() {
        apply(&f.paths, &fix, no_download).unwrap();
    }
}

fn shown(f: &Fixture, name: &str) -> String {
    f.paths.contract(&f.prefix_dir(name)).unwrap()
}

/// `shown` as the commands have it. On a Mac wineo's own folder has a space.
fn typed(f: &Fixture, name: &str) -> String {
    shown(f, name).replace(' ', "\\ ")
}

/// A setup with a config folder and nothing in it.
fn bare() -> Fixture {
    let f = Fixture::new();
    fs::create_dir_all(f.paths.environments_dir()).unwrap();
    f
}

#[test]
fn one_leftover_has_both_commands() {
    let f = bare();
    f.prefix("old-game");
    let (path, typed) = (shown(&f, "old-game"), typed(&f, "old-game"));
    let problem = f.only(Code::PrefixUnowned);
    assert_eq!(
        problem.message.to_string(),
        format!(
            "no environment here uses the prefix {path}\n\
             Use it again: wineo import prefix {typed} -n old-game --adopt\n\
             Move it to the trash: wineo rm --leftover old-game"
        )
    );
    assert_eq!(problem.fix, None);
    assert_eq!(problem.environment, None);
    fix_all(&f);
    assert!(f.prefix_dir("old-game").join("system.reg").exists());
}

#[test]
fn several_leftovers_are_one_warning() {
    let f = bare();
    f.prefix("a");
    f.prefix("b");
    fs::create_dir_all(f.art_dir("b")).unwrap();
    let (a, b) = (shown(&f, "a"), shown(&f, "b"));
    let (typed_a, typed_b) = (typed(&f, "a"), typed(&f, "b"));
    assert_eq!(
        f.only(Code::PrefixUnowned).message.to_string(),
        format!(
            "no environment here uses these 2 prefixes:\n\
             {a}\n\
             Use it again: wineo import prefix {typed_a} -n a --adopt\n\
             Move it to the trash: wineo rm --leftover a\n\
             {b}, whose config is missing\n\
             Use it again: wineo import prefix {typed_b} -n b --adopt"
        )
    );
}

#[test]
fn a_lost_config_offers_only_using_it_again() {
    let f = bare();
    f.prefix("old-game");
    fs::create_dir_all(f.paths.runtime_dir("old-game")).unwrap();
    let (path, typed) = (shown(&f, "old-game"), typed(&f, "old-game"));
    assert_eq!(
        f.only(Code::PrefixUnowned).message.to_string(),
        format!(
            "no environment here uses the prefix {path}, and its config is missing\n\
             Use it again: wineo import prefix {typed} -n old-game --adopt"
        )
    );
}

#[test]
fn a_name_that_wont_do_is_left_for_the_import_to_ask() {
    let f = bare();
    f.prefix("old game");
    f.prefix("taken");
    f.native("taken", "");
    let message = f.only(Code::PrefixUnowned).message.to_string();
    let (odd, taken) = (typed(&f, "old game"), typed(&f, "taken"));
    for line in [
        format!("Use it again: wineo import prefix {odd} --adopt"),
        "Move it to the trash: wineo rm --leftover old\\ game".to_owned(),
        format!("Use it again: wineo import prefix {taken} --adopt"),
    ] {
        assert!(message.lines().any(|found| found == line), "{message}");
    }
}

/// A command with a name like that couldn't be typed or copied.
#[test]
fn a_name_that_cant_be_printed_gets_no_command() {
    let f = bare();
    let odd = "old\x1b[2Jgame";
    f.prefix(odd);
    let path = shown(&f, odd).replace('\x1b', "?");
    let message = || f.only(Code::PrefixUnowned).message.to_string();
    assert_eq!(
        message(),
        format!("no environment here uses the prefix {path}")
    );
    fs::create_dir_all(f.paths.runtime_dir(odd)).unwrap();
    assert_eq!(
        message(),
        format!("no environment here uses the prefix {path}, and its config is missing")
    );
    f.prefix("a");
    let several = message();
    assert!(!several.contains('\x1b'), "{several:?}");
    assert!(
        several.ends_with(&format!("\n{path}, whose config is missing")),
        "{several:?}"
    );
    fs::remove_dir_all(f.paths.runtime_dir(odd)).unwrap();
    assert!(message().ends_with(&format!("\n{path}")));
}

#[test]
fn a_prefix_that_cant_be_used_again_says_why() {
    let f = bare();
    let old = f.prefix("old-game");
    let path = shown(&f, "old-game");
    let lines = || {
        let message = f.only(Code::PrefixUnowned).message.to_string();
        message
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let trash = "Move it to the trash: wineo rm --leftover old-game";
    fs::rename(old.join("drive_c"), old.join("c")).unwrap();
    assert_eq!(
        lines(),
        [
            &format!("It can't be used again: prefix {path} is missing drive_c"),
            trash
        ]
    );
    fs::rename(old.join("c"), old.join("drive_c")).unwrap();
    fs::write(old.join("system.reg"), "x\n#arch=arm\n").unwrap();
    let odd = lines();
    assert!(odd[0].starts_with("It can't be used again: "), "{odd:?}");
    assert_eq!(odd[1..], [trash]);

    // Neither way works with another prefix inside.
    fs::write(old.join("system.reg"), "x\n").unwrap();
    fs::create_dir_all(old.join("inner")).unwrap();
    fs::write(old.join("inner/system.reg"), "").unwrap();
    assert_eq!(
        lines(),
        [format!(
            "It can't be used again: {path} holds other prefixes; choose the game's own prefix"
        )]
    );

    fs::remove_dir_all(&old).unwrap();
    fs::create_dir_all(old.join("pfx/drive_c")).unwrap();
    fs::write(old.join("pfx/system.reg"), "x\n#arch=win32\n").unwrap();
    let win32 = lines();
    assert!(
        win32[0].starts_with("It can't be used again: "),
        "{win32:?}"
    );
    fs::write(old.join("pfx/system.reg"), "x\n#arch=win64\n").unwrap();
    assert!(lines()[0].starts_with("Use it again: "));
}

#[test]
fn a_skipped_look_names_what_is_in_the_way() {
    let f = Fixture::new();
    f.prefix("old-game");
    let said = |f: &Fixture| {
        let report = f.check();
        assert!(!codes(&report).contains(&Code::PrefixUnowned));
        let found: Vec<_> = report
            .problems
            .iter()
            .filter(|problem| problem.code == Code::PrefixScanSkipped)
            .map(|problem| (problem.message.to_string(), problem.fix.clone()))
            .collect();
        assert_eq!(found.len(), 1);
        found[0].clone()
    };
    let start = "didn't look for prefixes no environment uses: ";
    assert_eq!(
        said(&f),
        (
            format!(
                "{start}{} doesn't exist",
                f.paths.contract(&f.paths.environments_dir()).unwrap()
            ),
            None
        )
    );
    f.write_config("game", "kind = [\n");
    assert_eq!(
        said(&f).0,
        format!(
            "{start}{} can't be read, and it could name one",
            f.paths
                .contract(&f.paths.environment_config("game"))
                .unwrap()
        )
    );
    f.native("game", "");
    let entry = crate::trash::remove(&f.paths, "game", false).unwrap();
    let dir = f.paths.trash_dir().join(entry.id);
    let manifest = dir.join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replace("\"trashed\"", "\"removing\"")).unwrap();
    assert_eq!(
        said(&f).0,
        format!(
            "{start}work on {} isn't finished, and it could name one",
            f.paths.contract(&dir).unwrap()
        )
    );
    fs::remove_dir_all(&dir).unwrap();
    let (root, disk) = (f.paths.default_prefix_root(), f.root.join("disk"));
    fs::rename(&root, &disk).unwrap();
    symlink(&disk, &root).unwrap();
    assert_eq!(
        said(&f).0,
        format!(
            "{start}{} is a link to somewhere else",
            f.paths.contract(&root).unwrap()
        )
    );
}

#[test]
fn a_prefix_that_isnt_there_says_who_wants_it_and_what_to_do() {
    let f = bare();
    f.prefix("old-game");
    let away = f.root.join("disk/game");
    f.wine_at("game", &away, HEALTHY);
    let said = || {
        let report = f.check();
        let found = report
            .problems
            .iter()
            .find(|problem| problem.code == Code::PrefixScanSkipped);
        found.unwrap().message.clone()
    };
    let start = "didn't look for prefixes no environment uses: game";
    assert_eq!(
        said().to_string(),
        format!(
            "{start} uses one at ~/disk/game, and it isn't there\n\
             Plug in the disk it's on, or remove the environment: wineo rm game"
        )
    );
    let entry = crate::trash::remove(&f.paths, "game", false).unwrap();
    assert_eq!(
        said().to_string(),
        format!(
            "{start} in the trash uses one at ~/disk/game, and it isn't there\n\
             Plug in the disk it's on, or empty that trash entry: wineo prune {}",
            entry.id
        )
    );
    let own = "core-validate-prefix-unplugged-trash = { $name } { $path } { $id }\n";
    assert_eq!(
        crate::text::said_in(own, said()),
        format!("game ~/disk/game {}", entry.id)
    );
}

/// Everything `wineo rm` clears, left under `name`.
fn leave_signs(f: &Fixture, name: &str) {
    fs::create_dir_all(f.paths.runtime_dir(name)).unwrap();
    let log = f.stats_log(name);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(log, "").unwrap();
    #[cfg(target_os = "linux")]
    f.stray_entry(name, name);
}

fn signs_left(f: &Fixture, name: &str) -> bool {
    let library = fs::read_to_string(f.paths.library_file()).unwrap();
    let left = [
        f.paths.runtime_dir(name).exists(),
        f.stats_log(name).exists(),
        library.contains(&format!("[environments.{name}]")),
        #[cfg(target_os = "linux")]
        f.paths
            .applications_dir()
            .join(format!("wineo-{name}-{name}.desktop"))
            .exists(),
    ];
    assert!(left.iter().all(|sign| *sign == left[0]), "{left:?}");
    left[0]
}

#[test]
fn fix_keeps_the_signs_of_a_lost_config_while_its_prefix_is_there() {
    // Also in a run that couldn't look for leftovers.
    for skipped in [false, true] {
        let f = bare();
        f.prefix("lost");
        leave_signs(&f, "lost");
        leave_signs(&f, "gone");
        write_library(
            &f,
            "schema_version = 1\n[environments.lost]\nhidden = true\n[environments.gone]\nhidden = true\n",
        );
        if skipped {
            f.write_config("broken", "kind = [\n");
        }
        fix_all(&f);
        assert!(signs_left(&f, "lost"));
        assert!(!signs_left(&f, "gone"));
        // Still reported, with no fix to pick.
        let report = f.check();
        assert!(codes(&report).contains(&Code::StateDirStray));
        assert_eq!(report.fixes(), []);

        fs::remove_file(f.paths.environment_config("broken")).ok();
        let message = f.only(Code::PrefixUnowned).message.to_string();
        assert!(message.contains("its config is missing"), "{message}");
        // They go once the prefix has.
        fs::remove_dir_all(f.prefix_dir("lost")).unwrap();
        fix_all(&f);
        assert!(!signs_left(&f, "lost"));
    }
}

#[test]
fn fix_keeps_the_signs_of_a_lost_config_that_is_only_mentioned() {
    for hook in [false, true] {
        let f = bare();
        let prefix = f.prefix("old-game");
        f.wine_at("old-game", &prefix, HEALTHY);
        leave_signs(&f, "old-game");
        let library = "schema_version = 1\n[environments.old-game]\nhidden = true\n";
        write_library(&f, library);
        let config = f.paths.environment_config("old-game");
        let mention = if hook {
            fs::remove_file(&config).unwrap();
            let text = format!("[hooks]\nafter = 'ls {}'\n", prefix.display());
            f.native("other", &text);
            f.paths.environment_config("other")
        } else {
            let aside = config.with_extension("toml.bak");
            fs::rename(&config, &aside).unwrap();
            aside
        };
        // Named, so it isn't listed, and nothing's cleared either.
        assert!(!f.codes().contains(&Code::PrefixUnowned));
        fix_all(&f);
        assert!(signs_left(&f, "old-game"));
        fs::remove_file(mention).unwrap();
        let message = f.only(Code::PrefixUnowned).message.to_string();
        assert!(message.contains("its config is missing"), "{message}");
    }
}

#[test]
fn fix_clears_whats_left_under_a_name_whose_prefix_another_game_uses() {
    let f = Fixture::new();
    let prefix = f.prefix("old");
    f.wine_at("new", &prefix, HEALTHY);
    fs::create_dir_all(f.paths.runtime_dir("old")).unwrap();
    fix_all(&f);
    assert!(!f.paths.runtime_dir("old").exists());
}

#[test]
fn fix_keeps_saved_state_under_another_name_that_points_to_a_lost_prefix() {
    let f = bare();
    let prefix = f.prefix("old-game");
    f.lost_run("renamed");
    let runtime = Runtime::new(&f.paths, "renamed");
    let mut run = runtime.read_state().unwrap().unwrap();
    run.native = false;
    run.prefix = Some(prefix);
    run.finish(RunStatus::Exited);
    runtime.write_state(&run).unwrap();
    assert_eq!(f.only(Code::StateDirStray).fix, None);
    // Also while something mentions it.
    let hook = format!(
        "[hooks]\nafter = 'ls {}'\n",
        f.prefix_dir("old-game").display()
    );
    f.native("other", &hook);
    assert_eq!(f.only(Code::StateDirStray).fix, None);
    fs::remove_file(f.paths.environment_config("other")).unwrap();
    fix_all(&f);
    let message = f.only(Code::PrefixUnowned).message.to_string();
    assert!(message.contains("its config is missing"), "{message}");
}

#[test]
fn fix_keeps_a_lost_configs_gog_owner() {
    use crate::gog::folder::{FolderLock, FolderState};
    let f = bare();
    f.prefix("old-game");
    let folder = f.root.join("Games/x");
    fs::create_dir_all(&folder).unwrap();
    FolderLock::exclusive(&f.paths, &folder, &|| false)
        .unwrap()
        .write(&FolderState::new(
            folder.clone(),
            Some("old-game".to_owned()),
        ))
        .unwrap();
    assert_eq!(f.only(Code::GogOwnerMissing).fix, None);
    fs::remove_dir_all(f.prefix_dir("old-game")).unwrap();
    assert!(f.only(Code::GogOwnerMissing).fix.is_some());
}

#[test]
fn checking_one_environment_says_nothing_of_leftovers() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    f.prefix("old-game");
    assert_eq!(check_environment(&f.paths, "game").unwrap().problems, []);
}

#[test]
fn every_leftover_message_is_worded_with_what_it_holds() {
    const OWN: &str = r#"
core-validate-unowned = ONE { $path }{ $ways }
core-validate-unowned-lost = LOST { $path }{ $ways }
core-validate-unowned-several = { $number }:{ $prefixes }
core-validate-unowned-item = ITEM { $path }{ $ways }
core-validate-unowned-item-lost = ITEM LOST { $path }{ $ways }
core-validate-unowned-again = AGAIN { $path } AS { $name }
core-validate-unowned-again-unnamed = AGAIN { $path }
core-validate-unowned-trash = TRASH { $name }
core-validate-unowned-unusable = NOT { $error }
core-import-no-drive = NO C { $path }
"#;
    let f = bare();
    let said = || crate::text::said_in(OWN, f.only(Code::PrefixUnowned).message);
    let (a, b) = (shown(&f, "a"), shown(&f, "b c"));
    let (typed_a, typed_b) = (typed(&f, "a"), typed(&f, "b c"));
    f.prefix("a");
    assert_eq!(said(), format!("ONE {a}\nAGAIN {typed_a} AS -n a\nTRASH a"));
    fs::create_dir_all(f.art_dir("a")).unwrap();
    assert_eq!(said(), format!("LOST {a}\nAGAIN {typed_a} AS -n a"));
    let odd = f.prefix("b c");
    assert_eq!(
        said(),
        format!(
            "2:\nITEM LOST {a}\nAGAIN {typed_a} AS -n a\nITEM {b}\nAGAIN {typed_b}\nTRASH b\\ c"
        )
    );
    fs::remove_dir_all(odd.join("drive_c")).unwrap();
    assert!(said().contains(&format!("\nNOT NO C {b}\n")));
}

#[test]
fn a_name_that_looks_like_an_option_is_kept_apart_from_them() {
    let f = bare();
    f.prefix("-foo");
    let path = typed(&f, "-foo");
    let message = || f.only(Code::PrefixUnowned).message.to_string();
    assert_eq!(
        message().lines().skip(1).collect::<Vec<_>>(),
        [
            format!("Use it again: wineo import prefix {path} -n=-foo --adopt"),
            "Move it to the trash: wineo rm --leftover -- -foo".to_owned(),
        ]
    );
    let away = f.root.join("disk/game");
    f.wine_at("-bar", &away, HEALTHY);
    let skipped = f.only(Code::PrefixScanSkipped).message.to_string();
    assert!(skipped.contains(": -bar uses one at "), "{skipped}");
    assert!(skipped.ends_with(": wineo rm -- -bar"), "{skipped}");
}

#[test]
fn a_path_outside_the_home_folder_is_escaped_whole() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    let paths = Fixture::xdg(&root.join("home"), Some(&root.join("my usb")));
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let dir = paths.default_prefix_root().join("old-game");
    fs::create_dir_all(dir.join("drive_c")).unwrap();
    fs::write(dir.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let message = check_all(&paths).unwrap().problems[0].message.to_string();
    let typed = dir.display().to_string().replace(' ', "\\ ");
    let command = format!("wineo import prefix {typed} -n old-game --adopt");
    assert!(message.contains(&command), "{message}");
}

#[test]
fn a_home_folder_with_a_space_is_still_a_tilde_in_commands() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().canonicalize().unwrap().join("my ~home");
    let paths = Fixture::xdg(&home, None);
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let dir = paths.default_prefix_root().join("old game~");
    fs::create_dir_all(dir.join("drive_c")).unwrap();
    fs::write(dir.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let path = paths.contract(&dir).unwrap();
    let typed = path.replace(' ', "\\ ").replace("game~", "game\\~");
    let report = check_all(&paths).unwrap();
    let message = report.problems[0].message.to_string();
    let lines: Vec<_> = message.lines().collect();
    assert!(path.starts_with("~/"));
    assert_eq!(
        lines[0],
        format!("no environment here uses the prefix {path}")
    );
    assert_eq!(
        lines[1],
        format!("Use it again: wineo import prefix {typed} --adopt")
    );
}

/// What the app's buttons go by. `--json` has only the message.
#[test]
fn the_app_gets_each_leftover_as_data() {
    let f = bare();
    let a = f.prefix("a");
    let b = f.prefix("b");
    fs::remove_dir_all(b.join("drive_c")).unwrap();
    fs::create_dir_all(f.art_dir("b")).unwrap();
    let c = f.prefix("c");
    f.native("c", "");
    let problem = f.only(Code::PrefixUnowned);
    let unowned = |name: &str, path: &Path| Unowned {
        name: name.into(),
        path: path.to_owned(),
        config_missing: false,
        can_move: true,
        unusable: None,
        name_free: true,
    };
    let why = problem.unowned[1].unusable.clone();
    // Under `~`, as the message has it.
    assert_eq!(
        why.as_ref().unwrap().to_string(),
        format!("prefix {} is missing drive_c", shown(&f, "b"))
    );
    assert_eq!(
        problem.unowned,
        [
            unowned("a", &a),
            Unowned {
                config_missing: true,
                can_move: false,
                unusable: why,
                ..unowned("b", &b)
            },
            Unowned {
                name_free: false,
                ..unowned("c", &c)
            },
        ]
    );
    let json = serde_json::to_value(&problem).unwrap();
    assert!(json.get("message").is_some() && json.get("unowned").is_none());
}
