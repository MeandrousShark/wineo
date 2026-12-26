//! `--fix` deletes nothing when what it decides by can't be read: a dead
//! link, a loop, or what this user may not look at.

use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::gog::folder::{self, FolderLock, FolderState};

const NEVER: &dyn Fn() -> bool = &|| false;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    DeadLink,
    Loop,
    Denied,
}

const BLOCKS: [Block; 3] = [Block::DeadLink, Block::Loop, Block::Denied];

/// Runs `check` while `path` can't be read, and puts it back.
fn blocked(path: &Path, block: Block, check: impl FnOnce()) {
    let away = path.with_extension("away");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let was_there = path.exists();
    let mode = |mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    if block == Block::Denied {
        if !was_there {
            fs::create_dir(path).unwrap();
        }
        mode(0o000);
        // Nothing stops root.
        if fs::read_dir(path).is_err() {
            check();
        }
        mode(0o700);
        return;
    }
    if was_there {
        fs::rename(path, &away).unwrap();
    }
    let target = if block == Block::Loop {
        path.to_owned()
    } else {
        path.with_extension("unplugged")
    };
    symlink(target, path).unwrap();
    check();
    fs::remove_file(path).unwrap();
    if was_there {
        fs::rename(&away, path).unwrap();
    }
}

fn bare() -> Fixture {
    let f = Fixture::new();
    fs::create_dir_all(f.paths.environments_dir()).unwrap();
    f
}

fn save(f: &Fixture, state: &FolderState) {
    FolderLock::exclusive(&f.paths, &state.folder, NEVER)
        .unwrap()
        .write(state)
        .unwrap();
}

/// A GOG folder's record, which knows the folder's disk.
fn game(f: &Fixture, name: &str, owner: Option<&str>) -> PathBuf {
    let folder = f.root.join("Games").join(name);
    fs::create_dir_all(&folder).unwrap();
    let mut state = FolderState::new(folder.clone(), owner.map(str::to_owned));
    state.stamp_filesystem(&folder).unwrap();
    save(f, &state);
    folder
}

fn record(f: &Fixture, folder: &Path) -> String {
    fs::read_to_string(folder::state_path(&f.paths, folder)).unwrap()
}

fn support(f: &Fixture, folder: &Path) -> PathBuf {
    let support = f.paths.gog_support_dir(&folder::key(folder));
    fs::create_dir_all(support.join("1")).unwrap();
    support
}

/// No fix is offered, or the whole check stops.
fn no_fix(f: &Fixture, what: &str) {
    if let Ok(report) = check_all(&f.paths) {
        assert_eq!(report.fixes(), [], "{what}");
    }
}

/// No fix is offered, and each of `fixes` is refused all the same.
fn nothing_to_fix(f: &Fixture, fixes: &[Fix]) {
    assert_eq!(f.check().fixes(), []);
    for fix in fixes {
        assert!(apply(&f.paths, fix, no_download).is_err(), "{fix:?}");
    }
}

/// What's left of an environment, and every fix that clears it.
fn left_behind(f: &Fixture, name: &str) -> Vec<Fix> {
    fs::create_dir_all(f.paths.runtime_dir(name)).unwrap();
    let log = f.stats_log(name);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(log, "").unwrap();
    #[cfg(target_os = "linux")]
    f.stray_entry(name, name);
    write_library(
        f,
        &format!("schema_version = 1\n[environments.{name}]\nhidden = true\n"),
    );
    f.check()
        .fixes()
        .into_iter()
        .filter(|fix| {
            matches!(
                fix,
                Fix::RemoveStateDir { .. }
                    | Fix::RemoveStatsLog { .. }
                    | Fix::RemoveDesktopEntry(_)
                    | Fix::RemoveStrayLibraryEntries
            )
        })
        .collect()
}

#[test]
fn galaxy_files_stay_when_the_records_cant_be_read() {
    for block in BLOCKS {
        let f = bare();
        let folder = game(&f, "rimworld", None);
        let support = support(&f, &folder);
        assert_eq!(f.codes(), []);
        let fix = Fix::RemoveGogFiles {
            key: folder::key(&folder),
            path: support.clone(),
        };
        blocked(&f.paths.gog_folders_dir(), block, || {
            nothing_to_fix(&f, std::slice::from_ref(&fix));
            assert!(f.codes().contains(&Code::GogStateInvalid));
        });
        assert!(support.join("1").exists(), "{block:?}");
        assert_eq!(f.codes(), []);
    }
}

#[test]
fn nothing_an_environment_left_is_cleared_when_its_config_cant_be_looked_for() {
    for block in BLOCKS {
        for one in [false, true] {
            let f = bare();
            let folder = game(&f, "rimworld", Some("rimworld"));
            let gone = game(&f, "gone", Some("rimworld"));
            fs::remove_dir(&gone).unwrap();
            let before = [record(&f, &folder), record(&f, &gone)];
            let mut fixes = left_behind(&f, "rimworld");
            assert_eq!(fixes.len(), if cfg!(target_os = "linux") { 4 } else { 3 });
            fixes.extend([
                Fix::ReleaseGogFolder {
                    folder: folder.clone(),
                    owner: "rimworld".to_owned(),
                },
                Fix::ForgetGogFolder {
                    folder: gone.clone(),
                },
            ]);
            assert_eq!(f.check().fixes().len(), fixes.len());
            f.native("rimworld", "");
            let config = f.paths.environment_config("rimworld");
            let path = if one {
                config
            } else {
                f.paths.environments_dir()
            };
            if one && block == Block::Denied {
                continue;
            }
            blocked(&path, block, || {
                no_fix(&f, &format!("{block:?} {one}"));
                for fix in &fixes {
                    // The library's one fix is for every entry there is.
                    let done = apply(&f.paths, fix, no_download);
                    assert!(
                        done.is_err() || *fix == Fix::RemoveStrayLibraryEntries,
                        "{fix:?}"
                    );
                }
            });
            assert_eq!([record(&f, &folder), record(&f, &gone)], before);
            assert!(f.paths.runtime_dir("rimworld").exists());
            assert!(f.stats_log("rimworld").exists());
            let library = fs::read_to_string(f.paths.library_file()).unwrap();
            assert!(library.contains("[environments.rimworld]"));
        }
    }
}

#[test]
fn nothing_an_environment_left_is_cleared_when_the_trash_cant_be_read() {
    for block in BLOCKS {
        for pending in [false, true] {
            let f = bare();
            let folder = game(&f, "rimworld", Some("rimworld"));
            let before = record(&f, &folder);
            let fixes = left_behind(&f, "rimworld");
            assert_eq!(fixes.len(), if cfg!(target_os = "linux") { 4 } else { 3 });
            let dir = if pending {
                crate::trash::pending_dir(&f.paths)
            } else {
                f.paths.trash_dir()
            };
            blocked(&dir, block, || {
                let report = f.check();
                assert_eq!(report.fixes(), [], "{block:?} {pending}");
                let said = |problem: &&Problem| problem.code == Code::TrashInvalid;
                let said = report.problems.iter().filter(said).count();
                assert!(said == 1 || said > 1 && block != Block::DeadLink);
                nothing_to_fix(&f, &fixes);
            });
            assert_eq!(record(&f, &folder), before);
            assert!(!f.check().fixes().is_empty());
        }
    }
}

/// Its folders are apart, so what's saved under a name can still be read when
/// the prefixes and the trash can't.
#[test]
fn nothing_an_environment_left_is_cleared_when_the_data_folder_cant_be_read() {
    for block in BLOCKS {
        let f = bare();
        let fixes = left_behind(&f, "gone");
        f.prefix("gone");
        let state = f.paths.runtime_dir("gone");
        fs::create_dir_all(&state).unwrap();
        assert_eq!(f.check().fixes(), []);
        let data = f.paths.trash_dir().parent().unwrap().to_owned();
        assert!(!state.starts_with(&data));
        blocked(&data, block, || {
            no_fix(&f, &format!("{block:?}"));
            let kept = crate::leftover::scan(&f.paths, None, None);
            assert!(kept.keeps("gone") && kept.found.is_err());
            for fix in &fixes {
                assert!(apply(&f.paths, fix, no_download).is_err(), "{fix:?}");
            }
            if block == Block::DeadLink {
                f.only(Code::TrashInvalid);
            }
        });
    }
}

#[test]
fn saved_state_that_is_broken_is_not_cleared() {
    let f = bare();
    f.prefix("old-game");
    left_behind(&f, "renamed");
    assert!(!f.check().fixes().is_empty());
    let state = f.paths.runtime_dir("renamed").join("state.toml");
    fs::write(state, "not a state").unwrap();
    assert_eq!(f.check().fixes(), []);
}

#[test]
fn saved_state_that_cant_be_read_is_not_cleared() {
    for block in [Block::DeadLink, Block::Loop] {
        for file in ["state.toml", "operation.toml"] {
            let f = bare();
            let dir = f.paths.runtime_dir("gone");
            fs::create_dir_all(&dir).unwrap();
            let fix = Fix::RemoveStateDir {
                environment: "gone".to_owned(),
            };
            assert_eq!(f.check().fixes(), std::slice::from_ref(&fix));
            blocked(&dir.join(file), block, || {
                nothing_to_fix(&f, std::slice::from_ref(&fix));
            });
            assert!(dir.exists());
        }
    }
}

#[test]
fn a_game_folder_on_a_disk_that_isnt_there_is_not_forgotten() {
    for block in BLOCKS {
        for parent in [false, true] {
            let f = bare();
            let folder = game(&f, "disk/rimworld", None);
            let before = record(&f, &folder);
            let path = if parent {
                folder.parent().unwrap()
            } else {
                &folder
            };
            let fix = Fix::ForgetGogFolder {
                folder: folder.clone(),
            };
            blocked(path, block, || {
                nothing_to_fix(&f, std::slice::from_ref(&fix));
            });
            assert_eq!(record(&f, &folder), before);
        }
    }
}

#[test]
fn an_art_record_stays_when_its_file_cant_be_looked_for() {
    let f = bare();
    f.wine("game", HEALTHY);
    let art = f.art_dir("game");
    fs::create_dir_all(&art).unwrap();
    let text = "schema_version = 1\n[icon]\nfile = \"icon.png\"\nmanual = \"a.png\"\n";
    fs::write(art.join("art.toml"), text).unwrap();
    let fix = f.only(Code::ArtFileMissing).fix.unwrap();
    for block in [Block::DeadLink, Block::Loop] {
        blocked(&art.join("icon.png"), block, || {
            assert_eq!(f.only(Code::ArtFileMissing).fix, None);
            apply(&f.paths, &fix, no_download).unwrap();
        });
        assert_eq!(fs::read_to_string(art.join("art.toml")).unwrap(), text);
    }
    apply(&f.paths, &fix, no_download).unwrap();
    assert_ne!(fs::read_to_string(art.join("art.toml")).unwrap(), text);
}

/// The scan is skipped, and what it couldn't read could be a lost config's.
#[test]
fn whats_under_a_name_whose_saved_state_cant_be_read_stays() {
    for block in BLOCKS {
        for place in ["root", "dir", "file", "prefix"] {
            let f = bare();
            let prefix = f.prefix("old-game");
            let link = f.root.join("link");
            symlink(&prefix, &link).unwrap();
            let folder = game(&f, "rimworld", Some("renamed"));
            let before = record(&f, &folder);
            f.lost_run("renamed");
            let runtime = Runtime::new(&f.paths, "renamed");
            let mut run = runtime.read_state().unwrap().unwrap();
            run.native = false;
            run.prefix = Some(link.clone());
            run.finish(RunStatus::Exited);
            runtime.write_state(&run).unwrap();
            left_behind(&f, "renamed");
            assert_eq!(f.check().fixes(), []);
            let dir = f.paths.runtime_dir("renamed");
            let path = match place {
                "root" => dir.parent().unwrap().to_owned(),
                "dir" => dir,
                "file" => dir.join("state.toml"),
                _ => link,
            };
            // Neither a file nor a link can be shut by itself.
            if block == Block::Denied && matches!(place, "file" | "prefix") {
                continue;
            }
            blocked(&path, block, || {
                no_fix(&f, &format!("{block:?} {place}"));
                let found = crate::leftover::find(&f.paths, None);
                assert!(found.is_err(), "{block:?} {place}");
            });
            assert_eq!(record(&f, &folder), before);
        }
    }
}

#[test]
fn a_refused_forget_writes_nothing() {
    use crate::gog::folder::{Journal, JournalKind, Platform, Target, Track};

    for back in [true, false] {
        let f = bare();
        let folder = game(&f, "rimworld", Some("nobody"));
        fs::remove_dir(&folder).unwrap();
        let fixes = f.check().fixes();
        assert_eq!(
            fixes,
            [Fix::ForgetGogFolder {
                folder: folder.clone()
            }]
        );
        // Since the report, it came back, or an update of it began.
        if back {
            fs::create_dir(&folder).unwrap();
        } else {
            let (_, state) = folder::list(&f.paths).unwrap().remove(0);
            let mut state = state.unwrap();
            state.journal = Some(Journal {
                operation: "op".to_owned(),
                kind: JournalKind::Update,
                target: Target {
                    gog_id: 1,
                    platform: Platform::Linux,
                    language: "en-US".to_owned(),
                    track: Track::Installer,
                    products: Vec::new(),
                },
                packages: Vec::new(),
                attempted: Vec::new(),
            });
            save(&f, &state);
        }
        let before = record(&f, &folder);
        let error = apply(&f.paths, &fixes[0], no_download).unwrap_err();
        assert!(error.to_string().contains("changed"), "{error}");
        assert_eq!(record(&f, &folder), before);
    }
}
