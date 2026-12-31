//! `wineo rm --leftover`. Moving looks through `/proc`, so it's Linux only.
#![cfg(target_os = "linux")]

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use rustix::process::{Pid, Signal, kill_process};

use crate::common::pty::Pty;
use crate::common::{Fixture, assert_success, stderr, stdout, wait_for, write_script};

fn dir(f: &Fixture, name: &str) -> PathBuf {
    f.paths().default_prefix_root().join(name)
}

/// A prefix in the default folder that no environment uses.
fn leftover(f: &Fixture, name: &str) -> PathBuf {
    let prefix = dir(f, name);
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::create_dir_all(f.config_dir().join("environments")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    prefix
}

fn ask(f: &Fixture, name: &str) -> Pty {
    let mut command = f.wineo();
    command.args(["rm", "--leftover", name]);
    let mut pty = Pty::spawn(command);
    pty.expect("Move it to trash? [y/N]: ");
    pty
}

fn trash_is_empty(f: &Fixture) -> bool {
    stdout(&f.run(&["trash", "list"])).is_empty()
}

#[test]
fn the_question_shows_what_would_go_and_no_is_the_default() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    fs::create_dir_all(old.join("drive_c/Games/Demo")).unwrap();
    fs::write(old.join("drive_c/Games/Demo/demo.exe"), vec![0; 2048]).unwrap();
    for answer in ["", "n", "Ctrl+D", "Ctrl+C"] {
        let mut pty = ask(&f, "old-game");
        match answer {
            "Ctrl+D" => pty.send_eof(),
            "Ctrl+C" => pty.ctrl_c(),
            _ => pty.send(answer),
        }
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{answer}: {output}");
        for line in [
            format!("  prefix: {}", old.display()).as_str(),
            "  size: ",
            "  last changed by Windows: ",
            "  in it that isn't Windows' own:",
            "    C:\\Games  2",
            "  name in the trash: old-game",
            "wineo can't check whether other programs, other wineo folders, or your hooks and scripts use it.",
            "Canceled. Nothing was moved.",
        ] {
            assert!(output.contains(line), "{answer}: {line}\n{output}");
        }
        assert!(old.join("system.reg").exists());
        assert!(!f.config_dir().join("environments/old-game.toml").exists());
    }
    assert!(trash_is_empty(&f));
}

#[test]
fn yes_moves_it_and_restore_brings_it_back() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    let mut pty = ask(&f, "old-game");
    pty.send("y");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!old.exists());
    let listed = stdout(&f.run(&["trash", "list"]));
    let id = listed.split_whitespace().next().unwrap();
    for line in [
        format!("Moved {} to trash {id} as old-game", old.display()),
        format!("Restore with: wineo restore {id}"),
        format!("To permanently delete, run: wineo prune {id}"),
    ] {
        assert!(output.contains(&line), "{line}\n{output}");
    }
    assert_success(&f.run(&["restore", id]));
    assert!(old.join("system.reg").exists());
    assert_success(&f.run(&["validate", "old-game"]));
}

/// It's read whole first, so without a word it would look stuck.
#[test]
fn a_move_says_that_it_began() {
    let f = Fixture::new();
    leftover(&f, "old-game");
    let moved = f.run(&["rm", "--leftover", "--yes", "old-game"]);
    assert_success(&moved);
    assert_eq!(
        stderr(&moved),
        "Moving it to trash. A large prefix takes a while.\n"
    );
    // A plain `rm` says no such thing.
    f.environment("game", "");
    let removed = f.run(&["rm", "game"]);
    assert_success(&removed);
    assert!(!stderr(&removed).contains("Moving it"));
}

/// Then there's an environment, and saying that nothing happened would hide it.
#[test]
fn ctrl_c_after_the_config_was_written_says_what_it_left() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    write_script(
        f.root.path().join("bin/wineserver"),
        "#!/bin/sh\ni=0\nwhile [ $i -lt 100 ]; do sleep 0.2; i=$((i + 1)); done\n",
    );
    let mut pty = ask(&f, "old-game");
    pty.send("y");
    pty.expect("Waiting for wine to exit in old-game");
    kill_process(Pid::from_raw(pty.id() as i32).unwrap(), Signal::INT).unwrap();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(
        output.contains("nothing is lost. old-game is an ordinary environment now"),
        "{output}"
    );
    assert!(!output.contains("Nothing was moved."), "{output}");
    assert!(old.join("system.reg").exists());
    assert!(f.config_dir().join("environments/old-game.toml").exists());
    assert!(trash_is_empty(&f));
}

#[test]
fn names_cant_move_the_terminals_cursor() {
    let f = Fixture::new();
    let old = leftover(&f, "old\x1b[2Jgame");
    let snapshot = |name: &str, label: &str| {
        let dir = dir(&f, ".wineo-snapshots").join(name).join(label);
        fs::create_dir_all(dir.join("prefix")).unwrap();
        fs::write(dir.join("config.toml"), "").unwrap();
        let manifest = serde_json::json!({
            "version": 1, "environment": name, "label": label, "prefix": old,
            "layout": "Wine", "created_at": "2026-01-01T00:00:00Z",
        });
        fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    };
    snapshot("witcher", "one\x1b[2J");
    let args = ["rm", "--leftover", "old\x1b[2Jgame"];
    let along = stdout(&f.run(&args));
    assert!(along.contains("/old?[2Jgame\n"), "{along:?}");
    assert!(along.contains("go along: one?[2J in "), "{along:?}");
    assert!(!along.contains('\x1b'), "{along:?}");
    snapshot("odd\x1b[2J", "a");
    let stays = stdout(&f.run(&args));
    assert!(stays.contains("/odd?[2J\n"), "{stays:?}");
    assert!(!stays.contains('\x1b'), "{stays:?}");
    let moved = f.run(&["rm", "--leftover", "--yes", "old\x1b[2Jgame"]);
    assert_success(&moved);
    assert!(!stdout(&moved).contains('\x1b'), "{:?}", stdout(&moved));
}

#[test]
fn finding_nothing_isnt_said_to_mean_theres_nothing() {
    let f = Fixture::new();
    leftover(&f, "old-game");
    let asked = stdout(&f.run(&["rm", "--leftover", "old-game"]));
    let line = "  in it that isn't Windows' own: didn't find anything\n";
    assert!(asked.contains(line), "{asked}");
}

#[test]
fn without_a_terminal_it_takes_yes() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    let refused = f.run(&["rm", "--leftover", "old-game"]);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(
        stderr(&refused),
        "error: rm --leftover requires a terminal or --yes; nothing was moved\n"
    );
    assert!(old.exists() && trash_is_empty(&f));
    let moved = f.run(&["rm", "--leftover", "old-game", "--yes"]);
    assert_success(&moved);
    // What's moved is still said.
    assert!(stdout(&moved).contains("  name in the trash: old-game\n"));
    assert!(!old.exists() && !trash_is_empty(&f));
}

#[test]
fn it_takes_one_name_and_nothing_that_changes_what_it_means() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    leftover(&f, "another");
    for args in [
        &["rm", "--leftover", "--yes"][..],
        &["rm", "--leftover", "--yes", "old-game", "another"],
        &["rm", "--leftover", "--yes", "--include-prefix", "old-game"],
        &["rm", "--leftover", "--yes", "--force", "old-game"],
        &["rm", "--yes", "old-game"],
    ] {
        assert_eq!(f.run(args).status.code(), Some(2), "{args:?}");
    }
    let path = f.run(&["rm", "--leftover", "--yes", old.to_str().unwrap()]);
    assert_eq!(path.status.code(), Some(1));
    assert!(stderr(&path).contains("is a path"), "{}", stderr(&path));
    // A plain `rm` still means only environments.
    assert_eq!(f.run(&["rm", "old-game"]).status.code(), Some(1));
    assert!(old.exists() && dir(&f, "another").exists());
}

/// As the warning and the messages print it.
#[test]
fn a_name_like_an_option_goes_after_the_separator() {
    let f = Fixture::new();
    let old = leftover(&f, "-foo");
    let warned = stdout(&f.run(&["validate"]));
    assert!(warned.contains("wineo rm --leftover -- -foo"), "{warned}");
    let moved = f.run(&["rm", "--yes", "--leftover", "--", "-foo"]);
    assert_success(&moved);
    assert!(!old.exists());
}

#[test]
fn it_needs_no_runner() {
    let f = Fixture::new();
    let old = dir(&f, "old-game");
    fs::create_dir_all(old.join("pfx")).unwrap();
    fs::create_dir_all(f.config_dir().join("environments")).unwrap();
    fs::write(old.join("pfx/system.reg"), "").unwrap();
    let moved = f.run_without_fakes(&["rm", "--leftover", "--yes", "old-game"]);
    assert_success(&moved);
    assert!(!old.exists());
}

#[test]
fn a_program_left_running_by_exec_keeps_it() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    let config = f.config_dir().join("environments/game.toml");
    let text = format!(
        "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
        old.display()
    );
    fs::write(config, text).unwrap();
    let exec = f
        .wineo()
        .args(["exec", "game", "handoff"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(exec.success());
    assert_success(&f.run(&["rm", "game"]));
    assert_success(&f.run(&["prune", "--all", "--yes"]));
    let refused = f.run(&["rm", "--leftover", "--yes", "old-game"]);
    let done = old.join("handoff-done").exists();
    assert!(
        !done,
        "the program ended too early for this to say anything"
    );
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        stderr(&refused).contains("is using"),
        "{}",
        stderr(&refused)
    );
    wait_for("the program to end", || {
        f.run(&["rm", "--leftover", "--yes", "old-game"])
            .status
            .success()
    });
    assert!(!old.exists());
}

#[test]
fn a_long_list_is_cut_unless_its_asked_for() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    for number in 0..13 {
        fs::write(old.join(format!("drive_c/{number:02}")), "x").unwrap();
    }
    let short = stdout(&f.run(&["rm", "--leftover", "old-game"]));
    assert!(short.contains("C:\\09"), "{short}");
    assert!(!short.contains("C:\\10"), "{short}");
    assert!(short.contains("    3 more (-v to list them)\n"), "{short}");
    let long = stdout(&f.run(&["-v", "rm", "--leftover", "old-game"]));
    assert!(long.contains("C:\\12"), "{long}");
    assert!(!long.contains("more (-v"), "{long}");
}

#[test]
fn snapshots_that_go_along_and_ones_that_stay_are_listed() {
    let f = Fixture::new();
    let old = leftover(&f, "old-game");
    let snapshot = |name: &str| {
        let dir = dir(&f, ".wineo-snapshots").join(name).join("before");
        fs::create_dir_all(dir.join("prefix")).unwrap();
        fs::write(dir.join("config.toml"), "").unwrap();
        let manifest = serde_json::json!({
            "version": 1, "environment": name, "label": "before", "prefix": old,
            "layout": "Wine", "created_at": "2026-01-01T00:00:00Z",
        });
        fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
        dir.parent().unwrap().display().to_string()
    };
    let first = snapshot("witcher");
    let one = stdout(&f.run(&["rm", "--leftover", "old-game"]));
    assert!(one.contains("  name in the trash: witcher\n"), "{one}");
    let along = format!("  snapshots that go along: before in {first}\n");
    assert!(one.contains(&along), "{one}");
    let second = snapshot("zelda");
    let two = stdout(&f.run(&["rm", "--leftover", "old-game"]));
    assert!(two.contains("  name in the trash: old-game\n"), "{two}");
    for path in [first, second] {
        let stays = format!("  snapshots that stay: {path}\n");
        assert!(two.contains(&stays), "{two}");
    }
}

#[test]
fn help_says_what_it_does() {
    let help = stdout(&Fixture::new().run(&["rm", "--help"]));
    assert!(help.contains("Move a prefix no environment uses to trash"));
    assert!(help.contains("Move it without asking for confirmation"));
}
