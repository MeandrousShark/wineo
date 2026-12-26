//! Moving a leftover to the trash. It looks through the real `/proc`.
#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::super::removal::STEP;
use super::*;
use crate::cancel::Token;
use crate::config::Arch;
use crate::error::Error;
use crate::operation::Locks;
use crate::snapshot;
use crate::test_script::KillOnDrop;
use crate::trash::{self, RemoveEvent, set_fake_mounts, set_trash_failpoint};
use crate::validate;

/// Every place the move can be stopped, and whether its config is written by
/// then.
const STEPS: [(&str, bool); 5] = [
    ("leftover.after_locks", false),
    ("leftover.before_config", false),
    ("leftover.after_config", true),
    ("leftover.before_check", true),
    ("leftover.before_move", true),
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
    let running = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (slot, prefix) = (running.clone(), old.clone());
    at("leftover.before_check", move || {
        slot.replace(Some(game(&prefix)));
    });
    let error = f.move_it(&shown).unwrap_err();
    let said = format!("{error:#}");
    assert!(said.starts_with("nothing is lost."), "{said}");
    assert!(said.contains("is using"), "{said}");
    assert!(running.take().is_some());
    assert!(old.join("system.reg").exists());
    assert_eq!(f.configs(), ["old-game"]);
    assert_eq!(trash::list(&f.paths).unwrap(), []);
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
            let f = std::rc::Rc::new(Fixture::with_runner());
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
        let mut moving = false;
        let error = move_to_trash(&f.paths, &shown, &Token::new(), |event| {
            moving |= event == RemoveEvent::Moving;
        })
        .unwrap_err();
        let said = format!("{error:#}");
        assert!(said.contains("identity changed"), "{step}: {said}");
        assert_eq!(moving, started, "{step}");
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
    let events = std::cell::RefCell::new(Vec::new());
    let error = move_to_trash(&f.paths, &shown, &token, |event| {
        events.borrow_mut().push(event);
    })
    .unwrap_err();
    assert!(is_canceled(&error));
    assert!(error.to_string().starts_with("nothing is lost."), "{error}");
    assert!(!events.borrow().contains(&RemoveEvent::Moving));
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
    assert_eq!(trash::list(&f.paths).unwrap().len(), count);
}
