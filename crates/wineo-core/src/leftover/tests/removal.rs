//! Moving a leftover to the trash. It looks through the real `/proc`.
#![cfg(target_os = "linux")]

use std::cell::{Cell, RefCell};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::rc::Rc;

use super::super::removal::STEP;
use super::*;
use crate::cancel::Token;
use crate::config::Arch;
use crate::error::Error;
use crate::files::fake_disk::{FakeDisk, Format, replug};
use crate::operation::Locks;
use crate::operation::lock_wait_hooks::on_config_wait;
use crate::snapshot;
use crate::test_script::KillOnDrop;
use crate::trash::{self, RemoveEvent, set_fake_mounts, set_trash_failpoint};
use crate::validate;

/// Every place the move can be stopped, and whether its config is written by
/// then.
const STEPS: [(&str, bool); 7] = [
    ("leftover.after_locks", false),
    ("leftover.before_config", false),
    ("leftover.after_config", true),
    ("leftover.before_check", true),
    ("leftover.before_move", true),
    ("leftover.before_last", true),
    ("leftover.at_last", true),
];

impl Fixture {
    /// One whose default runner is a fake, so none of this reaches a real
    /// Wine.
    fn with_runner() -> Self {
        let f = Self::new();
        f.use_fake();
        f
    }

    fn use_fake(&self) {
        self.runner();
        fs::write(self.paths.global_config(), "[defaults]\nrunner = 'fake'\n").unwrap();
    }

    fn review(&self, name: &str) -> anyhow::Result<Review> {
        review(&self.paths, name, &Token::new())
    }

    fn refused(&self, name: &str) -> String {
        self.review(name).unwrap_err().to_string()
    }

    fn move_it(&self, review: &Review) -> anyhow::Result<trash::Entry> {
        move_to_trash(&self.paths, review, &Token::new(), |_| {})
    }

    /// Moves the leftover in `name` and checks that it's gone.
    fn moved(&self, name: &str) -> trash::Entry {
        let review = self.review(name).unwrap();
        let entry = self.move_it(&review).unwrap();
        assert!(!self.dir(name).exists());
        assert_eq!(entry.name, review.name());
        assert_eq!(entry.phase, trash::Phase::Trashed);
        assert!(entry.include_prefix && entry.prefix_present == Some(true));
        entry
    }

    fn configs(&self) -> Vec<String> {
        crate::environment::names(&self.paths).unwrap()
    }

    /// That nothing was moved, written, or left behind.
    #[track_caller]
    fn untouched(&self, name: &str) {
        assert!(self.dir(name).join("system.reg").exists() || self.dir(name).join("pfx").exists());
        assert_eq!(self.configs(), Vec::<String>::new());
        assert_eq!(trash::list(&self.paths).unwrap(), []);
        assert_eq!(trash::pending_entries(&self.paths).unwrap().len(), 0);
    }

    fn config_of(&self, name: &str) -> EnvironmentConfig {
        let file = self.paths.environment_config(name);
        EnvironmentConfig::parse(&file, &fs::read_to_string(&file).unwrap()).unwrap()
    }

    /// The runner and arch the leftover in `name` got, by way of the trash.
    fn given(&self, name: &str) -> (String, Arch) {
        let entry = self.moved(name);
        trash::restore(&self.paths, &entry.id).unwrap();
        let config = self.config_of(&entry.name);
        let wine = config.wine().unwrap();
        (wine.runner.clone(), wine.arch)
    }
}

fn at(step: &'static str, hook: impl FnOnce() + 'static) {
    STEP.set(Some((step, Box::new(hook))));
}

fn game(prefix: &Path) -> KillOnDrop {
    let script = prefix.join("drive_c/game.sh");
    write_script(&script, "#!/bin/sh\necho up\nread line\n");
    started(&script, prefix)
}

fn started(script: &Path, prefix: &Path) -> KillOnDrop {
    let mut child = Command::new(script)
        .env("WINEPREFIX", prefix)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let child = KillOnDrop::group(child);
    out.read_exact(&mut [0; 3]).unwrap();
    child
}

fn is_canceled(error: &anyhow::Error) -> bool {
    matches!(error.downcast_ref::<Error>(), Some(Error::Canceled(_)))
}

#[test]
fn a_leftover_is_shown_moved_and_brought_back_whole() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    fs::create_dir_all(old.join("drive_c/Games")).unwrap();
    fs::write(old.join("drive_c/Games/a.sav"), "saved").unwrap();
    f.prefix("another");
    let shown = f.review("old-game").unwrap();
    assert_eq!(shown.path, old);
    assert_eq!(shown.name(), "old-game");
    assert_eq!(shown.snapshots(), None);
    assert!(shown.snapshots_staying().is_empty());
    assert!(shown.changed.is_some());
    assert!(shown.size > 5);
    let item = Item {
        path: "C:\\Games".to_owned(),
        size: 5,
    };
    assert_eq!(shown.items, [item]);
    f.untouched("old-game");

    let entry = f.moved("old-game");
    assert_eq!(f.configs(), Vec::<String>::new());
    assert_eq!(f.found(), ["another"]);

    let warnings = trash::restore(&f.paths, &entry.id).unwrap();
    assert_eq!(warnings.len(), 0);
    assert_eq!(fs::read(old.join("drive_c/Games/a.sav")).unwrap(), b"saved");
    assert_eq!(f.configs(), ["old-game"]);
    assert_eq!(f.found(), ["another"]);
    // Then it's an environment like any other.
    trash::remove(&f.paths, "old-game", true).unwrap();
}

/// An older wineo reads both: they have nothing one written before didn't.
#[test]
fn its_config_and_trash_entry_are_like_any_other() {
    let keys = |file: &Path| {
        let text = fs::read_to_string(file).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let mut keys: Vec<String> = table.keys().cloned().collect();
        for payload in table
            .get("payloads")
            .and_then(|value| value.as_array())
            .into_iter()
            .flatten()
        {
            keys.extend(
                payload
                    .as_table()
                    .unwrap()
                    .keys()
                    .map(|key| format!("payloads.{key}")),
            );
        }
        (keys, table)
    };
    let f = Fixture::with_runner();
    f.wine("game", &f.prefix("game"));
    let ordinary = trash::remove(&f.paths, "game", true).unwrap();
    f.prefix("old-game");
    let entry = f.moved("old-game");
    let entries = [ordinary, entry].map(|entry| f.paths.trash_dir().join(entry.id));
    let [usual, ours] = entries
        .each_ref()
        .map(|dir| keys(&dir.join("manifest.toml")));
    assert_eq!(ours.0, usual.0);
    assert_eq!(ours.1["version"].as_integer(), Some(1));
    let (config, table) = keys(&entries[1].join("config.toml"));
    assert_eq!(config, ["arch", "prefix", "runner", "schema_version"]);
    assert_eq!(table["schema_version"].as_integer(), Some(1));
}

#[test]
fn a_name_is_only_ever_a_folders_own() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    for name in [
        old.to_str().unwrap(),
        "./old-game",
        "old-game/",
        "../prefixes/old-game",
        "x/y",
    ] {
        let said = f.refused(name);
        assert!(said.contains("is a path"), "{said}");
    }
    for name in ["", ".", "..", "gone"] {
        let said = f.refused(name);
        assert!(said.starts_with("there's no folder"), "{name}: {said}");
    }
    f.untouched("old-game");
}

#[test]
fn what_isnt_a_leftover_is_refused_with_why() {
    let f = Fixture::with_runner();
    let used = f.prefix("game");
    f.wine("other", &used);
    f.prefix("old-game");
    fs::create_dir_all(f.dir("folder")).unwrap();
    make_prefix(&f.dir(".hidden"));
    let elsewhere = f.root.join("elsewhere");
    make_prefix(&elsewhere);
    symlink(&elsewhere, f.dir("linked")).unwrap();
    let said = f.refused("game");
    assert!(said.starts_with("something still uses"), "{said}");
    for name in ["folder", ".hidden", "linked"] {
        let said = f.refused(name);
        assert!(said.contains("isn't a Wine or Proton prefix"), "{said}");
    }
    // Something that can't be read could use any.
    f.config("broken", "x = [");
    let said = f.refused("old-game");
    assert!(said.contains("broken.toml can't be read"), "{said}");
}

#[test]
fn a_lost_config_leaves_only_using_it_again() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    fs::write(old.join("system.reg"), "#arch=win64\n").unwrap();
    fs::create_dir_all(f.paths.runtime_dir("old-game")).unwrap();
    let said = f.refused("old-game");
    assert!(said.contains("Use it again: wineo import prefix"), "{said}");
    assert!(!said.contains("--leftover"), "{said}");
}

#[test]
fn a_mount_or_another_prefix_inside_keeps_it_where_it_is() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let games = old.join("drive_c/Games");
    fs::create_dir_all(&games).unwrap();
    let shown = f.review("old-game").unwrap();
    set_fake_mounts(vec![games.clone()]);
    let refused = f.review("old-game").map(|_| ()).unwrap_err();
    let moved = f.move_it(&shown).unwrap_err();
    set_fake_mounts(Vec::new());
    for error in [refused, moved] {
        let said = error.to_string();
        assert!(said.starts_with("something is mounted at"), "{said}");
    }
    f.untouched("old-game");
    // However deep it is.
    make_prefix(&games.join("deeper/inner"));
    let refused = f.refused("old-game");
    let moved = f.move_it(&shown).unwrap_err().to_string();
    for said in [refused, moved] {
        assert!(said.starts_with("another prefix is inside"), "{said}");
    }
    f.untouched("old-game");
}

#[test]
fn a_program_using_it_stops_the_question_and_the_move() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let running = game(&old);
    let said = f.refused("old-game");
    assert!(said.contains("is using"), "{said}");
    let said = f.move_it(&shown).unwrap_err().to_string();
    assert!(said.contains("is using"), "{said}");
    f.untouched("old-game");
    drop(running);
    f.moved("old-game");
}

/// One started after the first look is found by the second, and then there's
/// an environment.
#[test]
fn a_program_started_after_the_config_was_written_stops_the_move() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let running = Rc::new(RefCell::new(None));
    let (slot, prefix) = (running.clone(), old.clone());
    at("leftover.before_check", move || {
        slot.replace(Some(game(&prefix)));
    });
    // Seen before everything is read, not after.
    let error = move_to_trash(&f.paths, &shown, &Token::new(), |event| {
        panic!("{event:?}");
    })
    .unwrap_err();
    let said = format!("{error:#}");
    assert!(said.starts_with("nothing is lost."), "{said}");
    assert!(said.contains("is using"), "{said}");
    assert!(running.take().is_some());
    assert!(old.join("system.reg").exists());
    assert_eq!(f.configs(), ["old-game"]);
    assert_eq!(trash::list(&f.paths).unwrap(), []);
}

/// Wine's own wait would only end once the game did, and then move the prefix
/// that was just played in.
#[test]
fn a_program_started_before_the_wait_for_wine_isnt_waited_for() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let waited = f.root.join("waited");
    write_script(
        f.paths.default_runner_root().join("fake/bin/wineserver"),
        format!("#!/bin/sh\ntouch '{}'\n", waited.display()),
    );
    let shown = f.review("old-game").unwrap();
    let running = Rc::new(RefCell::new(None));
    let (slot, prefix) = (running.clone(), old.clone());
    at("leftover.after_config", move || {
        slot.replace(Some(game(&prefix)));
    });
    let said = format!("{:#}", f.move_it(&shown).unwrap_err());
    assert!(said.contains("is using"), "{said}");
    assert!(!waited.exists());
    assert!(running.take().is_some());
    trash::remove(&f.paths, "old-game", true).unwrap();
    assert!(waited.exists());
}

/// Every file is read first, which can take minutes.
#[test]
fn what_happens_while_its_read_stops_the_move() {
    type Change = fn(&Fixture, &Path) -> Option<KillOnDrop>;
    let changes: [(&str, Change); 6] = [
        ("is using", |f, old| {
            let script = f.root.join("game.sh");
            write_script(&script, "#!/bin/sh\necho up\nread line\n");
            Some(started(&script, old))
        }),
        ("something still uses", |f, old| {
            f.wine("game", old);
            None
        }),
        ("changed in", |_, old| {
            fs::write(old.join("drive_c/save"), "new").unwrap();
            None
        }),
        ("changed in", |_, old| {
            fs::write(old.join("drive_c/old-save"), "odd").unwrap();
            None
        }),
        // As a program that unpacks or syncs files does.
        ("changed in", |_, old| {
            let save = old.join("drive_c/old-save");
            let before = fs::metadata(&save).unwrap();
            let time = filetime::FileTime::from_last_modification_time(&before);
            fs::write(&save, "odd").unwrap();
            filetime::set_file_mtime(&save, time).unwrap();
            None
        }),
        ("changed in", |_, old| {
            fs::remove_file(old.join("drive_c/old-save")).unwrap();
            None
        }),
    ];
    for (why, change) in changes {
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        fs::write(old.join("drive_c/old-save"), "old").unwrap();
        let shown = f.review("old-game").unwrap();
        let mut running = None;
        let error = move_to_trash(&f.paths, &shown, &Token::new(), |event| {
            assert_eq!(event, RemoveEvent::Reading);
            running = change(&f, &old);
        })
        .unwrap_err();
        let said = format!("{error:#}");
        assert!(said.starts_with("nothing is lost."), "{why}: {said}");
        assert!(said.contains(why), "{why}: {said}");
        assert!(old.join("system.reg").exists(), "{why}");
        assert_eq!(trash::list(&f.paths).unwrap(), [], "{why}");
        assert_eq!(trash::pending_entries(&f.paths).unwrap().len(), 0);
    }
}

#[test]
fn a_folder_swapped_in_after_it_was_read_isnt_moved() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let (from, away) = (old.clone(), f.root.join("away"));
    at("leftover.before_last", move || {
        fs::rename(&from, away).unwrap();
        make_prefix(&from);
    });
    let said = format!("{:#}", f.move_it(&shown).unwrap_err());
    assert!(said.contains("isn't the folder that was shown"), "{said}");
    assert!(old.join("system.reg").exists());
    assert_eq!(trash::pending_entries(&f.paths).unwrap().len(), 0);
}

/// It's the same folder by its inode and birth time. A record in the trash
/// gets by with those on APFS, but what was shown a moment ago doesn't.
#[test]
fn a_disk_replugged_since_it_was_shown_stops_the_move() {
    let (shown, identity) = ("isn't the folder that was shown", "identity changed");
    for (step, why, reading) in [
        // Before anything is written.
        (None, shown, false),
        // Before the removal's first look, its last one, and ours.
        (Some("leftover.after_config"), identity, false),
        (Some("leftover.before_move"), identity, true),
        (Some("leftover.before_last"), shown, true),
    ] {
        let _disk = FakeDisk::new(Format::Apfs);
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        let review = f.review("old-game").unwrap();
        match step {
            Some(step) => at(step, replug),
            None => replug(),
        }
        let mut read = false;
        let error = move_to_trash(&f.paths, &review, &Token::new(), |event| {
            read |= event == RemoveEvent::Reading;
        })
        .unwrap_err();
        let said = format!("{error:#}");
        assert!(said.contains(why), "{step:?}: {said}");
        assert_eq!(read, reading, "{step:?}");
        assert!(old.join("system.reg").exists(), "{step:?}");
        assert_eq!(trash::list(&f.paths).unwrap(), [], "{step:?}");
        assert_eq!(trash::pending_entries(&f.paths).unwrap().len(), 0);
    }
}

/// Right away while it's read, and at the last moment too.
#[test]
fn canceling_while_its_read_leaves_an_ordinary_environment() {
    for last in [false, true] {
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        let shown = f.review("old-game").unwrap();
        let token = Token::new();
        let read = Rc::new(Cell::new(false));
        let (seen, cancel) = (read.clone(), token.clone());
        at("leftover.at_last", move || {
            seen.set(true);
            cancel.cancel();
        });
        let error = move_to_trash(&f.paths, &shown, &token, |_| {
            if !last {
                token.cancel();
            }
        })
        .unwrap_err();
        assert!(is_canceled(&error), "{error:#}");
        assert!(error.to_string().starts_with("nothing is lost."), "{error}");
        assert_eq!(read.get(), last);
        assert_eq!(f.configs(), ["old-game"]);
        assert!(old.join("system.reg").exists());
        assert_eq!(trash::pending_entries(&f.paths).unwrap().len(), 0);
        trash::remove(&f.paths, "old-game", true).unwrap();
    }
}

/// The trash can't take these, and would only say so once there's a config.
#[test]
fn what_the_trash_cant_take_is_refused_before_theres_a_config() {
    type Put = fn(&Path) -> bool;
    let puts: [(&str, &str, Put); 4] = [
        ("pipe", "isn't a file, a folder, or a link", |at| {
            pipe(at);
            true
        }),
        ("socket", "isn't a file, a folder, or a link", |at| {
            // Binding one fails where the path is long.
            make_node(at, rustix::fs::FileType::Socket);
            true
        }),
        ("file", "failed to read", |at| {
            fs::write(at, "").unwrap();
            locked(at)
        }),
        ("folder", "failed to read", |at| {
            fs::create_dir(at).unwrap();
            locked(at)
        }),
    ];
    for (name, why, put) in puts {
        for inside in ["old-game/drive_c", ".wineo-snapshots/witcher/a/prefix"] {
            let f = Fixture::with_runner();
            let old = f.prefix("old-game");
            f.snapshot("witcher", "a", &old);
            let shown = f.review("old-game").unwrap();
            assert!(shown.snapshots().is_some());
            let at = f.dir(inside).join(name);
            // Root can read anything.
            if !put(&at) {
                continue;
            }
            let refused = f.review("old-game").map(|_| ()).unwrap_err();
            let moved = f.move_it(&shown).unwrap_err();
            for error in [refused, moved] {
                let said = error.to_string();
                assert!(said.contains(why), "{name}: {said}");
                assert!(said.contains(at.to_str().unwrap()), "{name}: {said}");
            }
            f.untouched("old-game");
            if name == "folder" {
                unlock(&at);
            }
        }
    }
}

/// Moving a folder elsewhere takes write access to the folder itself.
#[test]
fn a_folder_that_cant_be_changed_is_refused_before_theres_a_config() {
    let folders = [
        "old-game",
        ".wineo-snapshots/witcher",
        ".wineo-snapshots",
        ".wineo-trash",
        "",
    ];
    for folder in folders {
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        f.snapshot("witcher", "a", &old);
        fs::create_dir(f.dir(".wineo-trash")).unwrap();
        let shown = f.review("old-game").unwrap();
        let at = match folder {
            "" => f.paths.default_prefix_root(),
            folder => f.dir(folder),
        };
        fs::set_permissions(&at, fs::Permissions::from_mode(0o555)).unwrap();
        // Root can change anything.
        if fs::write(at.join("x"), "").is_ok() {
            return;
        }
        let refused = f.review("old-game").map(|_| ());
        let moved = f.move_it(&shown).map(|_| ());
        unlock(&at);
        for result in [refused, moved] {
            let said = result.unwrap_err().to_string();
            let start = format!("you can't change the folder {},", at.display());
            assert!(said.starts_with(&start), "{folder}: {said}");
        }
        f.untouched("old-game");
        f.moved("old-game");
    }
}

/// Its marker's path would say nothing to anyone.
#[test]
fn another_removal_still_going_at_the_last_moment_is_said_plainly() {
    let f = Rc::new(Fixture::with_runner());
    let old = f.prefix("old-game");
    f.native("tool", "");
    let shown = f.review("old-game").unwrap();
    let other = f.clone();
    at("leftover.before_last", move || {
        set_trash_failpoint(Some("marker.after_publish"));
        trash::remove(&other.paths, "tool", false).unwrap_err();
    });
    let said = format!("{:#}", f.move_it(&shown).unwrap_err());
    assert!(said.starts_with("nothing is lost."), "{said}");
    assert!(
        said.contains("another removal or restore isn't finished"),
        "{said}"
    );
    assert!(!said.contains(".toml"), "{said}");
    assert!(old.join("system.reg").exists());
}

#[test]
fn a_mount_in_its_snapshots_is_refused_before_theres_a_config() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let snapshot = f.snapshot("witcher", "a", &old);
    let shown = f.review("old-game").unwrap();
    set_fake_mounts(vec![snapshot.join("prefix")]);
    let refused = f.review("old-game").map(|_| ()).unwrap_err();
    let moved = f.move_it(&shown).unwrap_err();
    set_fake_mounts(Vec::new());
    for error in [refused, moved] {
        let said = error.to_string();
        assert!(said.starts_with("something is mounted at"), "{said}");
    }
    f.untouched("old-game");
}

#[test]
fn a_name_in_a_message_cant_move_a_terminals_cursor() {
    let f = Fixture::with_runner();
    let odd = "old\x1b[2Jgame";
    let old = f.prefix(odd);
    let clean = |said: String| {
        assert!(!said.contains('\x1b'), "{said:?}");
        assert!(said.contains("?[2J"), "{said:?}");
    };
    let shown = f.review(odd).unwrap();
    clean(f.refused("gone\x1b[2J"));
    clean(f.refused("a/\x1b[2J"));
    let running = game(&old);
    clean(f.refused(odd));
    drop(running);
    fs::set_permissions(&old, fs::Permissions::from_mode(0o555)).unwrap();
    // Root can change anything.
    let refused = f.review(odd).map(|_| ());
    unlock(&old);
    if let Err(error) = refused {
        clean(error.to_string());
    }
    let at = old.join("drive_c/pipe");
    pipe(&at);
    clean(f.refused(odd));
    fs::remove_file(at).unwrap();
    set_fake_mounts(vec![old.join("drive_c")]);
    let said = f.refused(odd);
    set_fake_mounts(Vec::new());
    clean(said);
    make_prefix(&old.join("drive_c/inner"));
    clean(f.refused(odd));
    fs::remove_dir_all(old.join("drive_c/inner")).unwrap();
    f.wine("game", &old);
    clean(f.refused(odd));
    clean(f.move_it(&shown).unwrap_err().to_string());
    fs::remove_file(f.paths.environment_config("game")).unwrap();
    f.config("x", "x = [");
    fs::create_dir(f.paths.environments_dir().join("a\x1b[2J.toml")).unwrap();
    fs::remove_file(f.paths.environment_config("x")).unwrap();
    symlink("gone", f.paths.environments_dir().join("b\x1b[2J")).unwrap();
    clean(f.refused(odd));
}

/// Everything that can change while someone reads the question.
#[test]
fn what_changed_since_it_was_shown_stops_the_move() {
    type Change = fn(&Fixture, &Path);
    let changes: [(&str, Change); 6] = [
        ("something still uses", |f, old| f.wine("game", old)),
        ("something still uses", |f, old| {
            f.native("tool", &format!("[env]\nX = '{}'\n", old.display()));
        }),
        ("isn't the folder that was shown", |f, old| {
            fs::rename(old, f.root.join("away")).unwrap();
            make_prefix(old);
        }),
        ("there's no folder", |f, old| {
            fs::rename(old, f.root.join("away")).unwrap();
        }),
        ("changed since it was shown", |f, old| {
            f.snapshot("witcher", "a", old);
        }),
        ("changed since it was shown", |f, _| {
            f.native("old-game", "");
        }),
    ];
    for (why, change) in changes {
        // The locks only keep other wineo commands out, so it's looked at
        // once they're held.
        for held in [false, true] {
            let f = Rc::new(Fixture::with_runner());
            let old = f.prefix("old-game");
            let shown = f.review("old-game").unwrap();
            if held {
                let f = f.clone();
                at("leftover.after_locks", move || change(&f, &old));
            } else {
                change(&f, &old);
            }
            let said = format!("{:#}", f.move_it(&shown).unwrap_err());
            assert!(said.contains(why), "{why}: {said}");
            assert!(!said.contains("ordinary environment"), "{why}: {said}");
            assert_eq!(trash::list(&f.paths).unwrap(), [], "{why}");
        }
    }
}

/// Another snapshot of it goes along unseen otherwise.
#[test]
fn a_snapshot_added_since_it_was_shown_stops_the_move() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    f.snapshot("witcher", "a", &old);
    let shown = f.review("old-game").unwrap();
    f.snapshot("witcher", "b", &old);
    let said = f.move_it(&shown).unwrap_err().to_string();
    assert!(said.contains("changed since it was shown"), "{said}");
    f.untouched("old-game");
}

/// `new` and `import` hold the path's lock while they make a prefix, before
/// there's a config that names it.
#[test]
fn a_prefix_being_made_or_a_name_being_used_is_busy() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let locks = Locks::new(&f.paths);
    for (name, prefix) in [("new-one", &old), ("old-game", &f.dir("elsewhere"))] {
        let held = locks
            .acquire(Operation::Create, name, &[prefix.as_path()])
            .unwrap();
        let error = f.move_it(&shown).unwrap_err();
        assert!(
            matches!(error.downcast_ref::<Error>(), Some(Error::Busy { .. })),
            "{error}"
        );
        drop(held);
        f.untouched("old-game");
    }
    // And while it's moved, nothing else can take either.
    for step in ["leftover.before_config", "leftover.before_check"] {
        let review = f.review("old-game").unwrap();
        let (paths, old) = (f.paths.clone(), old.clone());
        at(step, move || {
            let locks = Locks::new(&paths);
            for (name, prefix) in [("new-one", old.as_path()), ("old-game", Path::new("/x"))] {
                assert!(locks.acquire(Operation::Create, name, &[prefix]).is_err());
            }
        });
        if step == "leftover.before_config" {
            set_trash_failpoint(Some(step));
            f.move_it(&review).unwrap_err();
        } else {
            f.move_it(&review).unwrap();
        }
    }
}

#[test]
fn a_folder_swapped_in_after_the_config_was_written_isnt_moved() {
    // Seen before anything starts moving, or at the last moment.
    for (step, started) in [
        ("leftover.after_config", false),
        ("leftover.before_move", true),
    ] {
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        let shown = f.review("old-game").unwrap();
        let (from, away) = (old.clone(), f.root.join("away"));
        at(step, move || {
            fs::rename(&from, away).unwrap();
            make_prefix(&from);
        });
        let mut events = Vec::new();
        let error = move_to_trash(&f.paths, &shown, &Token::new(), |event| {
            events.push(event);
        })
        .unwrap_err();
        let said = format!("{error:#}");
        assert!(said.contains("identity changed"), "{step}: {said}");
        let expected: &[_] = if started {
            &[RemoveEvent::Reading]
        } else {
            &[]
        };
        assert_eq!(events, expected, "{step}");
        assert!(old.join("system.reg").exists(), "{step}");
        assert_eq!(trash::list(&f.paths).unwrap(), [], "{step}");
    }
}

/// Stopped anywhere, it's an ordinary environment or nothing at all, and
/// doing what the message says finishes it.
#[test]
fn a_stop_at_every_step_loses_nothing() {
    for (step, written) in STEPS {
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        let shown = f.review("old-game").unwrap();
        set_trash_failpoint(Some(step));
        let said = format!("{:#}", f.move_it(&shown).unwrap_err());
        assert!(said.contains(step), "{said}");
        assert!(old.join("system.reg").exists(), "{step}");
        if !written {
            f.untouched("old-game");
            f.moved("old-game");
            continue;
        }
        assert!(
            said.starts_with(
                "nothing is lost. old-game is an ordinary environment now, and \
                 `wineo rm --include-prefix old-game` moves it to the trash. This stopped it: "
            ),
            "{said}"
        );
        assert_eq!(f.configs(), ["old-game"], "{step}");
        assert_eq!(trash::pending_entries(&f.paths).unwrap().len(), 0, "{step}");
        trash::remove(&f.paths, "old-game", true).unwrap();
        assert!(!old.exists(), "{step}");
    }
}

#[test]
fn a_stop_in_the_trashs_own_steps_is_finished_by_fix() {
    for step in [
        "gog.after_release",
        "marker.before_publish",
        "marker.after_publish",
        "remove.after_manifest",
        "out.after_rename",
        "marker.before_finish",
        "marker.after_finish",
        "marker.before_retire",
        "marker.after_retire",
    ] {
        let f = Fixture::with_runner();
        let old = f.prefix("old-game");
        f.snapshot("old-game", "a", &old);
        let shown = f.review("old-game").unwrap();
        set_trash_failpoint(Some(step));
        let result = f.move_it(&shown);
        set_trash_failpoint(None);
        let said = format!("{:#}", result.expect_err(step));
        let pending = trash::check_pending(&f.paths, "old-game", &[]).is_err();
        let environment = f.paths.environment_config("old-game").exists();
        if pending {
            assert!(
                said.contains("Run `wineo validate --fix`, and if"),
                "{step}: {said}"
            );
        } else if environment {
            assert!(
                said.contains("is an ordinary environment now"),
                "{step}: {said}"
            );
        }
        assert!(
            pending || environment || step.starts_with("marker.after_retire"),
            "{step}"
        );
        for problem in validate::check_all(&f.paths).unwrap().fixes() {
            trash_fix(&f, &problem);
        }
        trash::check_pending(&f.paths, "old-game", &[]).unwrap();
        if f.configs() == ["old-game"] {
            assert!(old.join("system.reg").exists(), "{step}");
            trash::remove(&f.paths, "old-game", true).unwrap();
        }
        assert!(!old.exists(), "{step}");
        let entries = trash::list(&f.paths).unwrap();
        assert_eq!(entries.len(), 1, "{step}");
        trash::restore(&f.paths, &entries[0].id).unwrap();
        assert!(old.join("system.reg").exists(), "{step}");
        assert!(f.dir(SNAPSHOTS).join("old-game/a").exists(), "{step}");
    }
}

fn trash_fix(f: &Fixture, fix: &validate::Fix) {
    validate::apply(
        &f.paths,
        fix,
        &Token::new(),
        crate::winetricks::EnsureOutput::Stderr,
        |_| {},
        |_, _| panic!("nothing to download"),
    )
    .unwrap();
}

#[test]
fn a_config_that_turned_up_is_never_taken_for_its_own() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let file = f.paths.environment_config("old-game");
    let there = file.clone();
    at("leftover.before_config", move || {
        fs::write(there, "kind = 'native'\n").unwrap();
    });
    let said = format!("{:#}", f.move_it(&shown).unwrap_err());
    assert!(said.contains("exists"), "{said}");
    assert!(!said.contains("ordinary environment"), "{said}");
    assert_eq!(fs::read_to_string(file).unwrap(), "kind = 'native'\n");
    assert!(old.join("system.reg").exists());
    assert_eq!(trash::list(&f.paths).unwrap(), []);
}

/// Another command writing the same file holds its lock meanwhile.
#[test]
fn the_config_is_only_written_under_its_lock() {
    let f = Fixture::with_runner();
    f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let file = f.paths.environment_config("old-game");
    let locks = Locks::new(&f.paths);
    let held = locks.config(&file).unwrap();
    let waited = Rc::new(Cell::new(false));
    let (seen, there) = (waited.clone(), file.clone());
    on_config_wait(&locks, &file, move || {
        assert!(!there.exists());
        seen.set(true);
        drop(held);
    });
    f.move_it(&shown).unwrap();
    assert!(waited.get());
}

#[test]
fn canceling_leaves_nothing_or_an_ordinary_environment() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let token = Token::new();
    token.cancel();
    assert!(is_canceled(
        &review(&f.paths, "old-game", &token).unwrap_err()
    ));
    let shown = f.review("old-game").unwrap();
    let error = move_to_trash(&f.paths, &shown, &token, |_| {}).unwrap_err();
    assert!(is_canceled(&error));
    f.untouched("old-game");
    // After the measuring too.
    let token = Token::new();
    let cancel = token.clone();
    at("leftover.before_config", move || cancel.cancel());
    let error = move_to_trash(&f.paths, &shown, &token, |_| {}).unwrap_err();
    assert!(is_canceled(&error));
    f.untouched("old-game");
    let token = Token::new();
    let cancel = token.clone();
    at("leftover.after_config", move || cancel.cancel());
    let events = RefCell::new(Vec::new());
    let error = move_to_trash(&f.paths, &shown, &token, |event| {
        events.borrow_mut().push(event);
    })
    .unwrap_err();
    assert!(is_canceled(&error));
    assert!(error.to_string().starts_with("nothing is lost."), "{error}");
    assert_eq!(events.into_inner(), []);
    assert_eq!(f.configs(), ["old-game"]);
    assert!(old.exists());
}

/// One whose runner isn't there, only the other kind's is, with no arch line,
/// and without a `drive_c`: what `import --adopt` refuses.
#[test]
fn what_adopt_refuses_can_still_be_moved() {
    let f = Fixture::new();
    fs::write(f.paths.global_config(), "[defaults]\nrunner = 'missing'\n").unwrap();
    // No runner, so it's given Proton's usual name.
    make_prefix(&f.dir("proton/pfx"));
    assert_eq!(
        f.given("proton"),
        ("GE-Proton-Latest".to_owned(), Arch::Win32)
    );
    // Only Wine's is there, and it's no use to a Proton prefix.
    f.use_fake();
    make_prefix(&f.dir("proton-2/pfx"));
    let windows = f.dir("proton-2/pfx/drive_c/Windows/SysWOW64");
    fs::create_dir_all(windows).unwrap();
    assert_eq!(
        f.given("proton-2"),
        ("GE-Proton-Latest".to_owned(), Arch::Win64)
    );
    // The registry goes first.
    let old = f.prefix("old-game");
    fs::write(old.join("system.reg"), "#arch=win64\n").unwrap();
    assert_eq!(f.given("old-game"), ("fake".to_owned(), Arch::Win64));
    let old = f.prefix("old-game-32");
    fs::write(old.join("system.reg"), "#arch=win32\n").unwrap();
    fs::create_dir_all(old.join("drive_c/windows/syswow64")).unwrap();
    assert_eq!(f.given("old-game-32"), ("fake".to_owned(), Arch::Win32));
    let bare = f.dir("bare");
    fs::create_dir_all(&bare).unwrap();
    fs::write(bare.join("system.reg"), "").unwrap();
    assert_eq!(f.given("bare"), ("fake".to_owned(), Arch::Win32));
}

#[test]
fn an_installed_proton_is_given_to_a_proton_prefix() {
    let f = Fixture::with_runner();
    let dir = f.paths.default_runner_root().join("GE-Proton9-1");
    fs::create_dir_all(dir.join("files/bin")).unwrap();
    write_script(dir.join("proton"), "#!/bin/sh\nexit 0\n");
    write_script(dir.join("files/bin/wine"), "#!/bin/sh\nexit 0\n");
    make_prefix(&f.dir("old-game/pfx"));
    assert_eq!(f.given("old-game").0, "GE-Proton9-1");
    fs::write(
        f.paths.global_config(),
        "[defaults]\nrunner = 'GE-Proton9-1'\n",
    )
    .unwrap();
    make_prefix(&f.dir("newer/pfx"));
    assert_eq!(f.given("newer").0, "GE-Proton9-1");
}

/// As it happens: a plain `rm`, and later an emptied trash.
#[test]
fn its_own_snapshots_go_along_and_come_back() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    fs::write(old.join("system.reg"), "#arch=win64\n").unwrap();
    f.wine("witcher", &old);
    f.snapshot("witcher", "before", &old);
    trash::remove(&f.paths, "witcher", false).unwrap();
    let review = trash::review_prune(&f.paths, trash::Selector::All).unwrap();
    for (_, result) in trash::prune_reviewed(&f.paths, &review) {
        result.unwrap();
    }
    let kept = f.dir(SNAPSHOTS).join("witcher");
    let shown = f.review("old-game").unwrap();
    assert_eq!(shown.name(), "witcher");
    assert_eq!(shown.snapshots(), Some(kept.as_path()));
    assert_eq!(shown.snapshot_labels(), ["before"]);
    let entry = f.moved("old-game");
    assert!(!kept.exists());
    trash::restore(&f.paths, &entry.id).unwrap();
    let back = snapshot::list(&f.paths, "witcher").unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].label, "before");
}

/// A trashed game's snapshots under the folder's name, and another's state,
/// history, and art under the name of its own snapshots.
#[test]
fn what_belongs_to_another_game_stays() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let elsewhere = f.root.join("elsewhere");
    make_prefix(&elsewhere);
    f.wine("old-game", &elsewhere);
    trash::remove(&f.paths, "old-game", false).unwrap();
    let others = f.snapshot("old-game", "a", &elsewhere);
    let own = f.snapshot("witcher", "a", &old);
    let kept = [
        f.paths.stats_log("witcher"),
        f.paths.runtime_dir("witcher").join("game.log"),
        f.paths.art_dir("witcher").join("hero.png"),
    ];
    for file in &kept {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    let shown = f.review("old-game").unwrap();
    assert_eq!(shown.name(), "old-game-2");
    assert_eq!(shown.snapshots(), None);
    assert_eq!(shown.snapshots_staying(), [own.parent().unwrap()]);
    f.moved("old-game");
    for path in kept.iter().chain([&others, &own, &elsewhere]) {
        assert!(path.exists(), "{}", path.display());
    }
}

#[test]
fn a_name_like_an_option_works_and_is_said_as_its_typed() {
    let f = Fixture::with_runner();
    f.prefix("-old");
    let shown = f.review("-old").unwrap();
    set_trash_failpoint(Some("leftover.after_config"));
    let said = f.move_it(&shown).unwrap_err().to_string();
    assert!(
        said.contains("`wineo rm --include-prefix -- -old`"),
        "{said}"
    );
    fs::remove_file(f.paths.environment_config("-old")).unwrap();
    f.moved("-old");
}

#[test]
fn a_portable_folders_leftover_stays_in_it() {
    let f = Fixture::at(Some("portable"));
    f.use_fake();
    let old = f.prefix("old-game");
    let entry = f.moved("old-game");
    trash::restore(&f.paths, &entry.id).unwrap();
    assert!(old.join("system.reg").exists());
    let config = f.config_of("old-game");
    assert!(Path::new(&config.wine().unwrap().prefix).is_relative());
}

/// Two at once end, and one that finds the other in the way loses nothing.
#[test]
fn two_moves_at_once_both_end() {
    let f = Fixture::with_runner();
    let (one, two) = (f.prefix("one"), f.prefix("two"));
    f.snapshot("two", "a", &one);
    f.snapshot("one", "a", &two);
    let shown = [f.review("one").unwrap(), f.review("two").unwrap()];
    assert_eq!([shown[0].name(), shown[1].name()], ["two", "one"]);
    let moved = std::thread::scope(|scope| {
        let paths = &f.paths;
        let moves = shown.each_ref().map(|review| {
            scope.spawn(|| move_to_trash(paths, review, &Token::new(), |_| {}).is_ok())
        });
        moves.map(|thread| thread.join().unwrap())
    });
    assert_eq!([!one.exists(), !two.exists()], moved);
    let count = moved.iter().filter(|moved| **moved).count();
    assert!(count > 0);
    assert_eq!(trash::list(&f.paths).unwrap().len(), count);
}

/// What a frontend turns its Cancel off by.
#[test]
fn its_said_to_be_moving_only_once_it_cant_be_canceled() {
    let f = Fixture::with_runner();
    let old = f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let reading = Rc::new(Cell::new(false));
    let last = reading.clone();
    at("leftover.at_last", move || assert!(last.get()));
    let token = Token::new();
    let mut events = Vec::new();
    move_to_trash(&f.paths, &shown, &token, |event| {
        if event == RemoveEvent::Moving {
            assert_eq!(trash::pending_entries(&f.paths).unwrap().len(), 0);
            token.cancel();
        }
        reading.set(true);
        events.push(event);
    })
    .unwrap();
    assert_eq!(events, [RemoveEvent::Reading, RemoveEvent::Moving]);
    assert!(!old.exists());

    let f = Fixture::with_runner();
    f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let token = Token::new();
    let mut events = Vec::new();
    let error = move_to_trash(&f.paths, &shown, &token, |event| {
        token.cancel();
        events.push(event);
    })
    .unwrap_err();
    assert!(is_canceled(&error));
    assert_eq!(events, [RemoveEvent::Reading]);
}

/// What a frontend offers next goes by this.
#[test]
fn a_stop_says_what_it_left() {
    let steps = STEPS
        .iter()
        .map(|(step, written)| {
            let left = if *written {
                Left::Environment
            } else {
                Left::Nothing
            };
            (*step, left)
        })
        .chain([
            ("gog.after_release", Left::Environment),
            ("marker.before_publish", Left::Environment),
            ("marker.after_publish", Left::Unfinished),
            ("out.after_rename", Left::Unfinished),
        ]);
    for (step, left) in steps {
        let f = Fixture::with_runner();
        f.prefix("old-game");
        let shown = f.review("old-game").unwrap();
        set_trash_failpoint(Some(step));
        let stopped = move_or_stop(&f.paths, &shown, &Token::new(), |_| {});
        set_trash_failpoint(None);
        assert_eq!(stopped.unwrap_err().left, left, "{step}");
    }
}

/// An entry that can't be read turns up before anything moves.
#[test]
fn an_unreadable_entry_isnt_taken_for_its_own() {
    let f = Fixture::with_runner();
    f.prefix("old-game");
    let shown = f.review("old-game").unwrap();
    let entry = f.paths.trash_dir().join("20260926T183000Z-a1b2c3d4");
    at("leftover.before_last", move || {
        fs::create_dir_all(&entry).unwrap();
        fs::write(entry.join("manifest.toml"), "[").unwrap();
    });
    let stopped = move_or_stop(&f.paths, &shown, &Token::new(), |_| {}).unwrap_err();
    assert!(trash::check_pending(&f.paths, "old-game", &[]).is_err());
    assert_eq!(stopped.left, Left::Environment, "{:#}", stopped.error);
}

#[test]
fn a_moved_leftovers_link_to_where_it_was_hides_no_other() {
    let f = Fixture::with_runner();
    f.prefix("other");
    let old = f.prefix("old-game");
    symlink(&old, old.join("pfx")).unwrap();
    f.moved("old-game");
    assert_eq!(f.found(), ["other"]);
}
