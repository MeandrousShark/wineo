//! The process probes and fakes the other tests lean on, checked against
//! real children on every system, so a probe that can't see on one fails
//! here instead of letting a test there pass without looking.

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process, kill_process_group};

#[allow(dead_code)]
#[path = "common/runners.rs"]
mod runners;
#[path = "common/test_script.rs"]
mod test_script;
use test_script::{
    KillOnDrop, Look, group_running, has_word, inside, judge_cwd, judge_cwds, kill_fake_programs,
    kill_if, kill_owned, kill_recorded_with, process_arguments, process_command_line, process_cwd,
    process_exists, process_running, process_state, processes_in, ps, runs_program_under, tempdir,
    write_script,
};
#[cfg(target_os = "linux")]
use test_script::{processes_with_environment, write_executable};

#[track_caller]
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn signal(pid: u32, signal: Signal) {
    kill_process(Pid::from_raw(pid as i32).unwrap(), signal).unwrap();
}

fn sleeper() -> Command {
    let mut command = Command::new("sleep");
    command.arg("30").stdin(Stdio::null()).stdout(Stdio::null());
    command
}

/// Kills a group on drop while a test is failing, for members no guard
/// holds once their leader is reaped.
struct KillGroupOnPanic(u32);

impl Drop for KillGroupOnPanic {
    fn drop(&mut self) {
        if thread::panicking() {
            let _ = kill_process_group(Pid::from_raw(self.0 as i32).unwrap(), Signal::KILL);
        }
    }
}

#[test]
fn a_child_reads_as_live_then_stopped_then_a_zombie_then_gone() {
    let mut child = KillOnDrop::new(sleeper().spawn().unwrap());
    let pid = child.id();
    wait_for("the child to sleep", || {
        process_state(pid) == Some('S') && ps::state(pid) == Some('S')
    });
    assert!(process_exists(pid));
    assert!(process_running(pid));

    signal(pid, Signal::STOP);
    wait_for("the child to stop", || process_state(pid) == Some('T'));
    assert_eq!(ps::state(pid), Some('T'));
    assert!(process_running(pid));
    signal(pid, Signal::CONT);
    wait_for("the child to resume", || process_state(pid) != Some('T'));

    // Killed but not reaped.
    signal(pid, Signal::KILL);
    wait_for("the child to be a zombie", || {
        process_state(pid) == Some('Z')
    });
    assert_eq!(ps::state(pid), Some('Z'));
    assert!(process_exists(pid));
    assert!(!process_running(pid));

    child.wait().unwrap();
    assert_eq!(process_state(pid), None);
    assert_eq!(ps::state(pid), None);
    assert!(!process_exists(pid));
    assert!(!process_running(pid));
}

/// Linux only: macOS shows no process's environment while SIP is on, so its
/// fixtures never look for one.
#[cfg(target_os = "linux")]
#[test]
fn environment_entries_match_whole_even_with_spaces() {
    let root = tempdir();
    let state = root.path().join("with space").join("state");
    let entry = format!("WINEO_PROBE_STATE={}", state.display());
    let tag = format!("WINEO_PROBE_TAG={}", std::process::id());
    let mut child = KillOnDrop::new(
        sleeper()
            .env("WINEO_PROBE_STATE", &state)
            .env("WINEO_PROBE_TAG", std::process::id().to_string())
            .spawn()
            .unwrap(),
    );
    let pid = child.id();
    wait_for("the child's environment", || {
        processes_with_environment(&[&entry, &tag]) == [pid]
    });
    // A longer value or a different one is someone else's.
    for other in [
        format!("{entry}x"),
        format!("{entry}/more"),
        format!("{tag}0"),
    ] {
        assert!(
            !processes_with_environment(&[&other, &tag]).contains(&pid),
            "{other}"
        );
    }
    let cut = format!("WINEO_PROBE_STATE={}", root.path().join("with").display());
    assert!(!processes_with_environment(&[&cut, &tag]).contains(&pid));

    signal(pid, Signal::KILL);
    wait_for("the child to be a zombie", || {
        process_state(pid) == Some('Z')
    });
    assert!(!processes_with_environment(&[&entry, &tag]).contains(&pid));
    child.wait().unwrap();
    assert!(!processes_with_environment(&[&entry, &tag]).contains(&pid));
}

/// A recorded process is killed only when it's the fixture's: on Linux by
/// the prefix in its environment, on macOS by working under the fixture's
/// folder. The stranger outside has neither.
#[test]
fn recorded_fake_programs_are_killed_only_in_their_prefix() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix").join("app");
    let elsewhere = outside.path().join("other prefix");
    fs::create_dir_all(&prefix).unwrap();
    fs::create_dir_all(&elsewhere).unwrap();
    let mut ours = KillOnDrop::new(
        sleeper()
            .env("WINEPREFIX", &prefix)
            .current_dir(&prefix)
            .spawn()
            .unwrap(),
    );
    let mut stranger = KillOnDrop::new(
        sleeper()
            .env("WINEPREFIX", &elsewhere)
            .current_dir(&elsewhere)
            .spawn()
            .unwrap(),
    );
    wait_for("both to exec", || {
        [ours.id(), stranger.id()]
            .iter()
            .all(|&pid| process_command_line(pid).as_deref() == Some("sleep 30"))
    });
    fs::write(
        prefix.join("fake-pids"),
        format!("{} {}\n", ours.id(), stranger.id()),
    )
    .unwrap();

    kill_fake_programs(root.path());
    let status = finished_status(&mut ours);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    assert!(stranger.try_wait().unwrap().is_none());
}

/// On Linux a recorded process is the prefix's own only, so one running for
/// another prefix of the same fixture, even from this prefix's folder, is
/// left alone. macOS can only tell the fixture's from a stranger's.
#[cfg(target_os = "linux")]
#[test]
fn a_recorded_process_of_another_prefix_in_the_same_fixture_is_left_alone() {
    let root = tempdir();
    let prefix = root.path().join("pre fix").join("app");
    let other = root.path().join("pre fix").join("other");
    fs::create_dir_all(&prefix).unwrap();
    fs::create_dir_all(&other).unwrap();
    let mut neighbour = KillOnDrop::new(
        sleeper()
            .env("WINEPREFIX", &other)
            .current_dir(&prefix)
            .spawn()
            .unwrap(),
    );
    let entry = format!("WINEPREFIX={}", other.display());
    wait_for("the environment", || {
        processes_with_environment(&[&entry]) == [neighbour.id()]
    });
    fs::write(prefix.join("fake-pids"), format!("{}\n", neighbour.id())).unwrap();
    kill_fake_programs(&prefix);
    kill_fake_programs(root.path());
    thread::sleep(Duration::from_millis(200));
    assert!(neighbour.try_wait().unwrap().is_none());
}

/// A fake's own shell works wherever wineo started it, but runs its script
/// from the fixture's folder.
#[test]
fn a_recorded_fake_shell_is_found_by_its_script() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let script = root.path().join("bin").join("fake wine");
    fs::create_dir(script.parent().unwrap()).unwrap();
    write_script(
        &script,
        "#!/bin/sh\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    let mut child = KillOnDrop::group(
        Command::new(&script)
            .env("WINEPREFIX", &prefix)
            .current_dir(outside.path())
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    wait_for("the script to start", || {
        process_command_line(child.id()).is_some_and(|line| line.contains("fake wine"))
    });
    fs::write(prefix.join("fake-pids"), format!("{}\n", child.id())).unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut child);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

/// A program that merely names a fixture file, as a viewer would, isn't the
/// fixture's.
#[test]
fn a_recorded_viewer_of_a_fixture_file_is_left_alone() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let log = root.path().join("log");
    fs::write(&log, "").unwrap();
    let mut viewer = KillOnDrop::new(
        Command::new("tail")
            .arg("-f")
            .arg(&log)
            .current_dir(outside.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_for("the viewer to start", || {
        process_command_line(viewer.id()).is_some_and(|line| line.starts_with("tail"))
    });
    fs::write(prefix.join("fake-pids"), format!("{}\n", viewer.id())).unwrap();
    kill_fake_programs(root.path());
    thread::sleep(Duration::from_millis(200));
    assert!(viewer.try_wait().unwrap().is_none());
}

/// What a fake `exec`s loses the script's name but keeps the folder it
/// moved to in the prefix.
#[test]
fn a_recorded_fake_that_execs_away_its_name_is_found_by_its_folder() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let script = root.path().join("execs");
    write_script(&script, "#!/bin/sh\ncd \"$1\" || exit 1\nexec sleep 30\n");
    let mut child = KillOnDrop::group(
        Command::new(&script)
            .arg(&prefix)
            .env("WINEPREFIX", &prefix)
            .current_dir(outside.path())
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    wait_for("the script to exec", || {
        process_command_line(child.id()).as_deref() == Some("sleep 30")
    });
    fs::write(prefix.join("fake-pids"), format!("{}\n", child.id())).unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut child);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

/// A recorded child that leaves the fixture's folder and execs away its
/// name is still found through the group of the fake that started it.
#[test]
fn a_recorded_child_that_moves_out_and_execs_is_found_by_its_group() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let script = root.path().join("bin").join("fake");
    fs::create_dir(script.parent().unwrap()).unwrap();
    write_script(
        &script,
        "#!/bin/sh\n(cd \"$1\" && exec sleep 30) &\necho \"$$ $!\" >\"$WINEPREFIX/fake-pids.new\"\nmv \"$WINEPREFIX/fake-pids.new\" \"$WINEPREFIX/fake-pids\"\nwait\n",
    );
    let mut fake = KillOnDrop::group(
        Command::new(&script)
            .arg(outside.path())
            .env("WINEPREFIX", &prefix)
            .current_dir(outside.path())
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let pids = prefix.join("fake-pids");
    wait_for("the fake to record", || pids.exists());
    let child: u32 = fs::read_to_string(&pids)
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let _group = KillGroupOnPanic(fake.id());
    wait_for("the child to exec", || {
        process_command_line(child).as_deref() == Some("sleep 30")
    });
    kill_fake_programs(root.path());
    wait_for("the child to be killed", || !process_running(child));
    let status = finished_status(&mut fake);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

/// Another user's process, like pid 1, is never a test's, and saying so
/// needs nothing `lsof` can't see.
#[test]
fn a_recorded_process_of_another_user_is_left_alone() {
    let root = tempdir();
    fs::write(root.path().join("fake-pids"), "1\n").unwrap();
    kill_fake_programs(root.path());
    assert!(process_running(1));
}

/// Runs `kill_recorded_with` with the test's own group as 99, and gives
/// what it signalled: each kill makes its check first, as `kill_if` does.
fn decide(pids: &[u32], look: &dyn Fn(u32) -> Look) -> Vec<u32> {
    let mut killed = Vec::new();
    kill_recorded_with(pids, 99, look, |pid, still| {
        if still() {
            killed.push(pid);
        }
    });
    killed
}

fn seen(group: u32, ours: bool) -> Look {
    Look::Seen {
        group,
        start: "Tue Dec 15 13:18:30 2026".into(),
        ours,
    }
}

#[test]
fn recorded_processes_are_killed_on_evidence_or_their_groups() {
    use Look::*;
    let looks = |pid| match pid {
        1 => seen(10, true),
        2 => seen(10, false),
        3 => seen(30, false),
        4 => Gone,
        5 => OtherUser,
        _ => unreachable!(),
    };
    assert_eq!(decide(&[1, 2, 3, 4, 5], &looks), [1, 2]);
    // A group's proof has to be there: a member alone proves nothing.
    assert_eq!(decide(&[2], &looks), [0u32; 0]);
    // A process that moved to another group by its last look is left.
    let calls = std::cell::Cell::new(0);
    let moved = |pid| match pid {
        1 => seen(10, true),
        _ => {
            calls.set(calls.get() + 1);
            seen(if calls.get() == 1 { 10 } else { 11 }, false)
        }
    };
    assert_eq!(decide(&[2, 1], &moved), [1]);
    // Killing the member that proves a group first can't strand the rest.
    let killed = std::cell::RefCell::new(Vec::new());
    let after_kills = |pid: u32| match pid {
        _ if killed.borrow().contains(&pid) => Gone,
        1 => seen(10, true),
        _ => seen(10, false),
    };
    kill_recorded_with(&[1, 2], 99, after_kills, |pid, still| {
        if still() {
            killed.borrow_mut().push(pid);
        }
    });
    assert_eq!(*killed.borrow(), [1, 2]);
    // What can't be told panics, and so does a group whose proof can't be.
    assert!(panics(|| decide(&[6], &|_| Unknown("x".into()))));
    assert!(panics(|| decide(&[2, 6], &|pid| if pid == 2 {
        seen(10, false)
    } else {
        Unknown("x".into())
    })));
}

/// Every test's children share the test's own group, so a fake in it proves
/// nothing about the rest.
#[test]
fn the_tests_own_group_proves_nothing() {
    let looks = |pid| match pid {
        1 => seen(99, true),
        _ => seen(99, false),
    };
    assert_eq!(decide(&[1, 2], &looks), [1]);
}

/// A number handed to another process between the looks keeps its group
/// only by chance, and never its start.
#[test]
fn a_process_that_started_again_by_its_last_look_is_left_alone() {
    let calls = std::cell::Cell::new(0);
    let restarted = |_| {
        calls.set(calls.get() + 1);
        Look::Seen {
            group: 10,
            start: format!("Tue Dec 15 13:18:{:02} 2026", calls.get()),
            ours: true,
        }
    };
    assert_eq!(decide(&[1], &restarted), [0u32; 0]);
}

/// A process that was the fixture's by its own evidence has to still be at
/// the last look, even with the same group and start.
#[test]
fn a_process_no_longer_the_fixtures_by_its_last_look_is_left_alone() {
    let calls = std::cell::Cell::new(0);
    let moved_out = |_| {
        calls.set(calls.get() + 1);
        seen(10, calls.get() == 1)
    };
    assert_eq!(decide(&[1], &moved_out), [0u32; 0]);
}

/// A fixture cleaning up after a failed assertion leaves what it can't tell
/// alone and says so, since a second panic would abort the whole binary.
#[test]
fn cleanup_while_failing_leaves_what_it_cant_tell() {
    struct Cleanup(std::sync::Arc<std::sync::Mutex<Vec<u32>>>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let killed = self.0.clone();
            kill_recorded_with(
                &[7],
                99,
                |_| Look::Unknown("no answer".into()),
                |pid, _| killed.lock().unwrap().push(pid),
            );
        }
    }
    let killed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let guard = Cleanup(killed.clone());
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _guard = guard;
        panic!("a failed assertion");
    }));
    assert!(failed.is_err());
    assert!(killed.lock().unwrap().is_empty());
}

/// A fake and a viewer both in the test's own group: the fake is found by
/// its script, and the viewer, sharing only that group, is left alone.
#[test]
fn a_recorded_stranger_in_the_tests_own_group_is_left_alone() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let script = root.path().join("bin").join("fake wine");
    fs::create_dir(script.parent().unwrap()).unwrap();
    write_script(
        &script,
        "#!/bin/sh\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    let log = root.path().join("log");
    fs::write(&log, "").unwrap();
    let mut fake = KillOnDrop::new(
        Command::new(&script)
            .env("WINEPREFIX", &prefix)
            .current_dir(outside.path())
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut viewer = KillOnDrop::new(
        Command::new("tail")
            .arg("-f")
            .arg(&log)
            .current_dir(outside.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_for("both to start", || {
        process_command_line(fake.id()).is_some_and(|line| line.contains("fake wine"))
            && process_command_line(viewer.id()).is_some_and(|line| line.starts_with("tail"))
    });
    fs::write(
        prefix.join("fake-pids"),
        format!("{} {}\n", fake.id(), viewer.id()),
    )
    .unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut fake);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    thread::sleep(Duration::from_millis(200));
    assert!(viewer.try_wait().unwrap().is_none());
}

/// Cleanup holding a pid a test read from a file kills it only while it's
/// still the fixture's.
#[test]
fn an_owned_pid_is_killed_only_while_it_works_in_the_fixture() {
    let root = tempdir();
    let outside = tempdir();
    let mut stranger = KillOnDrop::new(sleeper().current_dir(outside.path()).spawn().unwrap());
    let mut ours = KillOnDrop::new(sleeper().current_dir(root.path()).spawn().unwrap());
    wait_for("both to exec", || {
        [ours.id(), stranger.id()]
            .iter()
            .all(|&pid| process_command_line(pid).as_deref() == Some("sleep 30"))
    });
    kill_owned(root.path(), stranger.id());
    kill_owned(root.path(), ours.id());
    let status = finished_status(&mut ours);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    assert!(stranger.try_wait().unwrap().is_none());
}

/// Another user's process has no folder a test can know, and isn't asked
/// about.
#[test]
fn another_users_process_has_no_folder_to_tell() {
    assert_eq!(process_cwd(1), None);
}

#[test]
fn a_kill_waits_on_its_last_check() {
    let mut child = KillOnDrop::new(sleeper().spawn().unwrap());
    let pid = child.id();
    kill_if(pid, || false);
    thread::sleep(Duration::from_millis(200));
    assert!(child.try_wait().unwrap().is_none());
    kill_if(pid, || true);
    let status = finished_status(&mut child);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

#[test]
fn a_program_runs_from_a_folder_only_as_itself_or_a_shells_script() {
    let folder = std::path::Path::new("/t/a b");
    assert!(runs_program_under("/t/a b/bin/wine x", folder));
    assert!(runs_program_under("/bin/sh /t/a b/bin/wine x", folder));
    assert!(runs_program_under("bash /t/a b/x", folder));
    assert!(!runs_program_under("tail -f /t/a b/log", folder));
    assert!(!runs_program_under("less /t/a b/log", folder));
    assert!(!runs_program_under("/bin/sh -c /t/a b/x", folder));
    assert!(!runs_program_under("/bin/sh /t/a bc/wine", folder));
    assert!(!runs_program_under("/t/a bc/wine", folder));
    assert!(!runs_program_under("x/t/a b/wine", folder));
}

/// A `..` could climb back out of the fixture's folder, so a path with one
/// is never inside it.
#[test]
fn a_path_through_dot_dot_is_never_inside_the_folder() {
    let folder = std::path::Path::new("/t/a b");
    assert!(!runs_program_under("/t/a b/../viewer", folder));
    assert!(!runs_program_under("/bin/sh /t/a b/x/../../viewer", folder));
    assert!(!runs_program_under("/t/a b/.. x", folder));
    assert!(runs_program_under("/t/a b/..x/wine", folder));
    assert!(inside(std::path::Path::new("/t/a b/c"), folder));
    assert!(!inside(std::path::Path::new("/t/a b/../c"), folder));
}

#[test]
fn processes_are_found_by_their_working_folder_or_group() {
    let root = tempdir();
    let outside = tempdir();
    let folder = root.path().join("work folder");
    let other = root.path().join("other");
    fs::create_dir_all(folder.join("deeper")).unwrap();
    fs::create_dir(&other).unwrap();
    let mut ours = KillOnDrop::new(sleeper().current_dir(&folder).spawn().unwrap());
    let deeper = KillOnDrop::new(
        sleeper()
            .current_dir(folder.join("deeper"))
            .spawn()
            .unwrap(),
    );
    let _stranger = KillOnDrop::new(sleeper().current_dir(&other).spawn().unwrap());
    let pid = ours.id();
    let mut found = Vec::new();
    wait_for("both children in the folder", || {
        found = processes_in(&folder);
        found.len() == 2
    });
    found.sort_unstable();
    let mut expected = vec![pid, deeper.id()];
    expected.sort_unstable();
    assert_eq!(found, expected);
    signal(pid, Signal::KILL);
    wait_for("the child to be a zombie", || {
        process_state(pid) == Some('Z')
    });
    assert_eq!(processes_in(&folder), [deeper.id()]);
    ours.wait().unwrap();
    drop(deeper);

    // A member that moved out and exec'd is found through its group while
    // a member still works in the folder.
    let script = root.path().join("leader");
    write_script(
        &script,
        "#!/bin/sh\n(cd \"$1\" && exec sleep 30) &\necho $! >child\nwait\n",
    );
    let leader = KillOnDrop::group(
        Command::new(&script)
            .arg(outside.path())
            .current_dir(&folder)
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let note = folder.join("child");
    wait_for("the child", || {
        fs::read_to_string(&note).is_ok_and(|text| text.ends_with('\n'))
    });
    let child: u32 = fs::read_to_string(&note).unwrap().trim().parse().unwrap();
    wait_for("the child to exec", || {
        process_command_line(child).as_deref() == Some("sleep 30")
    });
    let found = processes_in(&folder);
    assert!(
        found.contains(&leader.id()) && found.contains(&child),
        "{found:?}"
    );
}

#[test]
fn lsof_lists_every_folder_or_says_why_not() {
    let own = std::process::id();
    let listing = format!("p1\nfcwd\nn/\np{own}\nfcwd\nn/a b/c\n");
    assert_eq!(
        judge_cwds(&output(0, &listing, "")),
        [(1, Some("/".into())), (own, Some("/a b/c".into()))]
    );
    // A folder since deleted can leave a process without a name; the rest
    // still read right.
    let unlinked = format!("p1\nfcwd\np{own}\nfcwd\nn/a\np3\nfcwd\nn/b\n");
    assert_eq!(
        judge_cwds(&output(0, &unlinked, "")),
        [(1, None), (own, Some("/a".into())), (3, Some("/b".into()))]
    );
    for unclear in [
        output(0, &listing, "lsof: WARNING: something\n"),
        output(1, &listing, ""),
        output(0, "", ""),
        output(0, "p1\nfcwd\nn/\n", ""),
        output(0, &format!("p{own}\nfcwd\nnrelative\n"), ""),
        output(0, &format!("p{own}\nfcwd\n"), ""),
        output(0, &format!("p{own}\nn/a\n"), ""),
        output(0, &format!("p{own}\nf1\nn/a\n"), ""),
        output(0, &format!("fcwd\np{own}\nfcwd\nn/a\n"), ""),
        output(0, &format!("px\np{own}\nfcwd\nn/a\n"), ""),
        output(0, &format!("p{own}\nfcwd\nn/a\nzodd\n"), ""),
    ] {
        assert!(panics(|| judge_cwds(&unclear)), "{unclear:?}");
    }
}

/// Every place a `ps` asks for environments, in any spelling: `-E` alone or
/// joined with other flags, anywhere after `ps`, BSD's dashless `e`, and a
/// Rust literal passed to `ps`. None when there's none.
fn ps_environment_request(text: &str) -> Option<String> {
    let flag = |word: &str| {
        word.strip_prefix('-').is_some_and(|letters| {
            letters.contains('E') && letters.chars().all(|c| c.is_ascii_alphabetic())
        })
    };
    let dashless =
        |word: &str| word.contains('e') && word.chars().all(|c| "aejlSTuvwx".contains(c));
    let runs_ps = text.contains("Command::new(\"ps\")");
    for (number, line) in text.lines().enumerate() {
        let found = || Some(format!("line {}: {}", number + 1, line.trim()));
        // A shell `ps`, up to the end of its command.
        let mut from = 0;
        while let Some(at) = line[from..].find("ps ") {
            let at = from + at;
            from = at + 3;
            let before = line[..at].chars().next_back();
            if before.is_some_and(|c| !" \t(`|;&\"'$".contains(c)) {
                continue;
            }
            let command = line[at + 3..]
                .split([';', '|', '&', ')', '`'])
                .next()
                .unwrap_or("");
            let words: Vec<&str> = command
                .split_whitespace()
                .map(|word| word.trim_matches(|c| c == '"' || c == '\''))
                .collect();
            if words.iter().any(|word| flag(word))
                || words.first().is_some_and(|word| dashless(word))
            {
                return found();
            }
        }
        // A Rust literal in a file that runs `ps`.
        if runs_ps
            && line
                .split('"')
                .skip(1)
                .step_by(2)
                .any(|literal| flag(literal) || dashless(literal))
        {
            return found();
        }
    }
    None
}

/// Every test source under `dir`.
fn test_sources(dir: &std::path::Path, in_tests: bool, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" {
                test_sources(&path, in_tests || name == "tests", found);
            }
        } else if name.ends_with(".rs") && (in_tests || name.starts_with("tests")) {
            found.push(path);
        }
    }
}

/// macOS shows no process's environment while SIP is on, so no test may ask
/// `ps` for one: GitHub's runners have SIP off, where it would pass.
#[test]
fn no_test_asks_ps_for_environments() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let mut sources = Vec::new();
    test_sources(crates, false, &mut sources);
    assert!(
        sources
            .iter()
            .any(|path| path.ends_with("common/test_script.rs"))
    );
    assert!(sources.iter().any(|path| path.ends_with("hooks/tests.rs")));
    assert!(sources.iter().any(|path| path.ends_with("started_hook.rs")));
    for path in sources {
        let text = fs::read_to_string(&path).unwrap();
        if let Some(found) = ps_environment_request(&text) {
            panic!("{} asks ps for environments, at {found}", path.display());
        }
    }
}

#[test]
fn the_ps_environment_guard_catches_every_spelling() {
    // Built up, so this file doesn't trip the guard itself.
    let (e, d, ps) = ("E", "e", "ps");
    let runs = format!("Command::new(\"{ps}\")");
    for caught in [
        format!("{ps} -{e} -p 1"),
        format!("{ps} -ww{e} -o pid="),
        format!("{ps} -A{e}"),
        format!("{ps} -{e}ww"),
        format!("x=$({ps} -ww -{e})"),
        format!("{ps} -p \"$1\" -{e}"),
        format!("{ps} {d}ww"),
        format!("{ps} a{d}ww -p 1"),
        format!("{ps} {d} -p 1"),
        format!("{runs}.args([\"-ww{e}\"])"),
        format!("{runs}\nlet args = [\"-{e}\", \"-o\"];"),
        format!("{runs}\nlet args = [\"{d}ww\"];"),
    ] {
        assert!(ps_environment_request(&caught).is_some(), "{caught}");
    }
    for fine in [
        "ps -o stat= -p 1",
        "ps -A -o pid=,stat=",
        "grep -Eq x /proc/self/limits",
        "sed -E s/a/b/",
        "the ps output; -E elsewhere",
        "kill -TERM 1",
        "let x = [\"-TERM\"];",
        "maps -E",
    ] {
        assert!(ps_environment_request(fine).is_none(), "{fine}");
    }
}

/// A process caught before its environment shows is looked at again, so a
/// fake that only just started is still killed. Linux only, the one system
/// whose fixtures read environments.
#[cfg(target_os = "linux")]
#[test]
fn a_recorded_process_is_looked_at_again_until_its_environment_shows() {
    let root = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let script = root.path().join("delayed");
    // Absolute paths, since the shell starts with no PATH.
    write_script(
        &script,
        "#!/bin/sh\n/bin/sleep 0.5\nexec /usr/bin/env \"WINEPREFIX=$1\" /bin/sleep 30\n",
    );
    let mut child = KillOnDrop::group(
        Command::new(&script)
            .arg(&prefix)
            .env_clear()
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    fs::write(prefix.join("fake-pids"), format!("{}\n", child.id())).unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut child);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

/// An environment with entries but no `WINEPREFIX` yet is no stranger's
/// either, since the fake's shell may have exported something before an `env`
/// of its own added the prefix. Linux only, the one system whose fixtures read
/// environments.
#[cfg(target_os = "linux")]
#[test]
fn a_recorded_process_is_looked_at_again_while_its_environment_names_no_prefix() {
    let root = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let script = root.path().join("staged");
    // Half a second with only STAGE in its environment, then the prefix.
    write_script(
        &script,
        "#!/bin/sh\nexec /usr/bin/env -i STAGE=one /bin/sh -c \
         '/bin/sleep 0.5; exec /usr/bin/env \"WINEPREFIX=$0\" /bin/sleep 30' \"$1\"\n",
    );
    let mut child = KillOnDrop::group(
        Command::new(&script)
            .arg(&prefix)
            .env_clear()
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    wait_for("the first stage's environment", || {
        fs::read(format!("/proc/{}/environ", child.id())).is_ok_and(|env| env == b"STAGE=one\0")
    });
    fs::write(prefix.join("fake-pids"), format!("{}\n", child.id())).unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut child);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

/// A program the system can't read runs as one nobody may look into, even its
/// own user, so a fake running one reads as refused for as long as it does.
/// That's no stranger's either: the same fake is readable again once it execs
/// a program that is. Linux only, the one system whose fixtures read
/// environments.
#[cfg(target_os = "linux")]
#[test]
fn a_recorded_process_is_looked_at_again_while_its_environment_is_refused() {
    let root = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    // Execute-only, the way the kernel is told to treat a process as private.
    let private = root.path().join("private-sh");
    write_executable(&private, fs::read("/bin/sh").unwrap(), 0o111);
    let script = root.path().join("private");
    write_script(
        &script,
        "#!/bin/sh\nexec \"$2\" -c '/bin/sleep 2; exec /usr/bin/env \"WINEPREFIX=$0\" /bin/sleep 30' \"$1\"\n",
    );
    let mut child = KillOnDrop::group(
        Command::new(&script)
            .arg(&prefix)
            .arg(&private)
            .env_clear()
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    // Only a test that saw the refusal means anything; a user who may read
    // any process, as root may, has none to see.
    let deadline = Instant::now() + Duration::from_secs(1);
    while !fs::read(format!("/proc/{}/environ", child.id()))
        .is_err_and(|error| error.kind() == ErrorKind::PermissionDenied)
    {
        if Instant::now() > deadline {
            eprintln!("skipped: the private shell's environment was never refused");
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    fs::write(prefix.join("fake-pids"), format!("{}\n", child.id())).unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut child);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
}

/// A relative `WINEPREFIX` is the process's own folder's, not the test's: `.`
/// from the prefix is the prefix, and a path that would reach the prefix from
/// the test's folder reaches something else from the stranger's.
#[cfg(target_os = "linux")]
#[test]
fn a_relative_prefix_is_taken_from_the_processs_own_folder() {
    let root = tempdir();
    let outside = tempdir();
    let prefix = root.path().join("pre fix");
    fs::create_dir(&prefix).unwrap();
    let depth = std::env::current_dir().unwrap().components().count() - 1;
    let from_here = (0..depth)
        .map(|_| "..")
        .collect::<std::path::PathBuf>()
        .join(prefix.strip_prefix("/").unwrap());
    // Deep enough that the same `..`s don't all land on the root, where they
    // would reach the prefix from here too.
    let deep = (0..=depth).fold(outside.path().to_owned(), |path, _| path.join("d"));
    fs::create_dir_all(&deep).unwrap();
    let mut ours = KillOnDrop::new(
        sleeper()
            .env("WINEPREFIX", ".")
            .current_dir(&prefix)
            .spawn()
            .unwrap(),
    );
    let mut stranger = KillOnDrop::new(
        sleeper()
            .env("WINEPREFIX", &from_here)
            .current_dir(&deep)
            .spawn()
            .unwrap(),
    );
    wait_for("both to exec", || {
        [ours.id(), stranger.id()]
            .iter()
            .all(|&pid| process_command_line(pid).as_deref() == Some("sleep 30"))
    });
    fs::write(
        prefix.join("fake-pids"),
        format!("{} {}\n", ours.id(), stranger.id()),
    )
    .unwrap();
    kill_fake_programs(root.path());
    let status = finished_status(&mut ours);
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    assert!(stranger.try_wait().unwrap().is_none());
}

/// Once it has had the wait and still names no prefix, a whole environment
/// is a stranger's, so it's left alone without a panic.
#[cfg(target_os = "linux")]
#[test]
fn a_recorded_process_whose_environment_names_no_prefix_is_left_alone() {
    let root = tempdir();
    let mut stranger = KillOnDrop::new(sleeper().env_clear().env("STAGE", "one").spawn().unwrap());
    wait_for("the environment", || {
        fs::read(format!("/proc/{}/environ", stranger.id())).is_ok_and(|env| env == b"STAGE=one\0")
    });
    // Recorded three times, which is still one wait of about five seconds.
    let pid = stranger.id();
    fs::write(
        root.path().join("fake-pids"),
        format!("{pid} {pid}\n{pid}\n"),
    )
    .unwrap();
    let started = Instant::now();
    kill_fake_programs(root.path());
    assert!(started.elapsed() < Duration::from_secs(8));
    // A signal takes a moment to land.
    thread::sleep(Duration::from_millis(200));
    assert!(stranger.try_wait().unwrap().is_none());
}

/// One that never shows an environment can't be told from a stranger, and
/// skipping it could leave a fake running. Linux only, the one system whose
/// fixtures read environments.
#[cfg(target_os = "linux")]
#[test]
fn a_recorded_process_that_never_shows_an_environment_panics() {
    let root = tempdir();
    let mut child = KillOnDrop::new(
        Command::new("/bin/sleep")
            .arg("30")
            .env_clear()
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_for("the child to exec", || {
        process_command_line(child.id()).is_some_and(|line| line.contains("sleep"))
    });
    fs::write(root.path().join("fake-pids"), format!("{}\n", child.id())).unwrap();
    let path = root.path().to_owned();
    assert!(panics(move || kill_fake_programs(&path)));
    assert!(child.try_wait().unwrap().is_none());
}

#[test]
fn arguments_and_command_lines_read_back() {
    let mut child = KillOnDrop::new(sleeper().spawn().unwrap());
    let pid = child.id();
    wait_for("the child to exec", || {
        process_arguments(pid).is_some_and(|args| args.starts_with(&["sleep".into(), "30".into()]))
    });
    assert_eq!(process_command_line(pid).as_deref(), Some("sleep 30"));
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(process_arguments(pid), None);
    assert_eq!(process_command_line(pid), None);

    // A program whose path holds a space, as wineo's may.
    let root = tempdir();
    let program = root.path().join("dir with space").join("fake wineo");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    write_script(
        &program,
        "#!/bin/sh\ni=0\nwhile [ \"$i\" -lt 300 ]; do sleep 0.1; i=$((i + 1)); done\n",
    );
    let child = KillOnDrop::group(
        Command::new(&program)
            .args(["__supervise", "--portable"])
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let pid = child.id();
    wait_for("the script to start", || {
        process_command_line(pid).is_some_and(|line| line.contains("fake wineo"))
    });
    let line = process_command_line(pid).unwrap();
    assert!(has_word(&line, "__supervise"), "{line}");
    assert!(has_word(&line, &program.display().to_string()), "{line}");
    assert!(!has_word(&line, "__super"), "{line}");
}

#[test]
fn words_need_a_space_or_an_end_on_each_side() {
    assert!(has_word("a b c", "b"));
    assert!(has_word("a b c", "a"));
    assert!(has_word("a b c", "c"));
    assert!(has_word("K=x y z", "K=x y"));
    assert!(has_word("ab b", "b"));
    // A near miss before a match, overlapping it or not, can't hide it.
    assert!(has_word("aK=x K=x", "K=x"));
    assert!(has_word("aK=x K=x K=x", "K=x K=x"));
    assert!(has_word("é K=x", "K=x"));
    assert!(!has_word("ab c", "b"));
    assert!(!has_word("a bc", "b"));
    assert!(!has_word("abc", ""));
}

#[test]
fn a_working_folder_with_a_space_reads_back() {
    let root = tempdir();
    let folder = root.path().join("work folder");
    fs::create_dir(&folder).unwrap();
    let mut child = KillOnDrop::new(sleeper().current_dir(&folder).spawn().unwrap());
    let pid = child.id();
    wait_for("the child's folder", || {
        process_cwd(pid).as_deref() == Some(folder.as_path())
    });
    signal(pid, Signal::KILL);
    child.wait().unwrap();
    assert_eq!(process_cwd(pid), None);
}

#[test]
fn lsof_answers_only_with_the_folder_of_the_process_asked_about() {
    assert_eq!(
        judge_cwd(7, &output(0, "p7\nfcwd\nn/a b/c\n", "")),
        Some("/a b/c".into())
    );
    assert_eq!(judge_cwd(7, &output(1, "", "")), None);
    for unclear in [
        output(0, "n/some/path\n", ""),
        output(0, "p8\nfcwd\nn/x\n", ""),
        output(0, "p77\nfcwd\nn/x\n", ""),
        output(0, "p7\nf3\nn/x\n", ""),
        output(0, "p7\nfcwd\nnx\n", ""),
        output(0, "p7\nfcwd\nn\n", ""),
        output(0, "p7\nfcwd\nn/x\nn/y\n", ""),
        output(0, "p7\nfcwd\nn/x", ""),
        output(0, "p7\nfcwd\n", ""),
        output(0, "p7\nfcwd\nn/x\n", "lsof: WARNING: can't stat\n"),
        output(1, "", "lsof: WARNING: can't stat\n"),
        output(1, "p7\n", ""),
        output(0, "", ""),
        output(2, "", ""),
    ] {
        assert!(panics(|| judge_cwd(7, &unclear)), "{unclear:?}");
    }
}

#[test]
fn a_group_runs_while_any_member_does() {
    // The leader starts a member and exits, as a game's launcher may.
    let mut child = Command::new("sh")
        .args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!; exit 0"])
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut leader = KillOnDrop::group(child);
    let group = leader.id();
    let _cleanup = KillGroupOnPanic(group);
    let mut line = String::new();
    BufReader::new(stdout).read_line(&mut line).unwrap();
    let member: u32 = line.trim().parse().unwrap();
    leader.wait().unwrap();
    assert!(!process_exists(group));
    assert!(process_running(member));
    assert!(group_running(group));
    assert!(ps::group_running(group));

    signal(member, Signal::KILL);
    wait_for("the group to go", || !group_running(group));
    assert!(!ps::group_running(group));

    // A group whose only member is an unreaped zombie doesn't run.
    let mut zombie = KillOnDrop::group(
        Command::new("sh")
            .args(["-c", "exit 0"])
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    let group = zombie.id();
    wait_for("the zombie", || process_state(group) == Some('Z'));
    assert!(!group_running(group));
    assert!(!ps::group_running(group));
    zombie.wait().unwrap();

    let mut live = KillOnDrop::group(sleeper().process_group(0).spawn().unwrap());
    assert!(group_running(live.id()));
    assert!(ps::group_running(live.id()));
    live.kill().unwrap();
    live.wait().unwrap();
}

#[test]
fn a_group_that_cant_be_one_panics() {
    for group in [0, i32::MAX as u32 + 1, u32::MAX] {
        assert!(panics(|| group_running(group)), "{group}");
        assert!(panics(|| ps::group_running(group)), "{group}");
    }
}

/// The kernel cuts a process's name at 15 bytes, which can split a
/// character, and a name may hold parentheses. Neither may break a scan or
/// shift the state.
#[test]
fn odd_process_names_read_right() {
    let root = tempdir();
    let mut children = Vec::new();
    for name in ["aaaaaaaaaaaaaa\u{e9}", "x) Z (y"] {
        let script = root.path().join(name);
        // The exit keeps the shell from becoming the sleep.
        write_script(&script, "#!/bin/sh\n/bin/sleep 30\nexit 0\n");
        children.push(KillOnDrop::group(
            Command::new(&script)
                .stdin(Stdio::null())
                .process_group(0)
                .spawn()
                .unwrap(),
        ));
    }
    for child in &children {
        let pid = child.id();
        wait_for("the script to sleep", || process_state(pid) == Some('S'));
        assert!(group_running(pid));
        for with_ps in [false, true] {
            assert_eq!(
                shell_state(None, &pid.to_string(), with_ps),
                (0, "S\n".into())
            );
        }
    }
    // The scan reads every process, these included, to find another group.
    let mut other = KillOnDrop::group(sleeper().process_group(0).spawn().unwrap());
    assert!(group_running(other.id()));
    other.kill().unwrap();
    other.wait().unwrap();
    assert!(!group_running(other.id()));
}

/// Runs the shell `state_of` on `pid`, asking `ps` when `with_ps`, and with
/// `fake_ps` as `ps` when given. Its exit code and what it printed.
fn shell_state(fake_ps: Option<&str>, pid: &str, with_ps: bool) -> (i32, String) {
    let root = tempdir();
    let mut command = Command::new("sh");
    command.args([
        "-c",
        &format!("{}state_of \"$1\"", runners::STATE_OF),
        "sh",
        pid,
    ]);
    if with_ps || fake_ps.is_some() {
        command.env("FAKE_PROBE_WITH_PS", "1");
    } else {
        command.env_remove("FAKE_PROBE_WITH_PS");
    }
    if let Some(script) = fake_ps {
        write_script(root.path().join("ps"), script);
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(root.path().to_owned()).chain(std::env::split_paths(&path)),
        )
        .unwrap();
        command.env("PATH", path);
    }
    let output = command.stdin(Stdio::null()).output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// A process can go between the opening of its `stat` and the reading, which
/// then gives nothing. The `read` here makes that happen every time.
#[test]
#[cfg(target_os = "linux")]
fn the_shell_probe_takes_a_process_reaped_mid_read_for_gone() {
    for (read, expected) in [
        ("kill -9 $pid; wait $pid 2>/dev/null; return 1", 1),
        ("return 1", 2),
    ] {
        let script = format!(
            "{}sleep 60 & pid=$!\nread() {{ {read}; }}\nstate_of $pid\ncode=$?\n\
             kill -9 $pid 2>/dev/null\nexit $code",
            runners::STATE_OF
        );
        let output = Command::new("sh")
            .args(["-c", &script])
            .env_remove("FAKE_PROBE_WITH_PS")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{read}: {output:?}");
        assert!(output.stdout.is_empty(), "{read}: {output:?}");
    }
}

/// The shell probe's `ps` answers: gone only on exit 1 with both streams
/// empty, a state only on exit 0, a clean stderr, and one documented state.
#[test]
fn the_shell_probe_trusts_only_clear_ps_answers() {
    for (fake_ps, expected) in [
        ("exit 1", (1, "")),
        ("echo ' Ss+ '", (0, "S\n")),
        ("echo Z", (0, "Z\n")),
        ("echo 'T<'", (0, "T\n")),
        ("echo '?<'", (0, "?\n")),
    ] {
        let script = format!("#!/bin/sh\n{fake_ps}\n");
        assert_eq!(
            shell_state(Some(&script), "5", true),
            (expected.0, expected.1.to_owned()),
            "{fake_ps}"
        );
    }
    for fake_ps in [
        "printf '\\n'; exit 1",
        "printf '\\n' >&2; exit 1",
        "echo 'ps: no such process' >&2; exit 1",
        "echo Zombie",
        "echo 'Z garbage'",
        "echo Zombie >&2",
        "echo S; echo 'ps: warning' >&2",
        "printf S",
        "printf 'S\\nZ\\n'",
        "printf '\\n'",
        "echo Q",
        "echo S.",
        "exit 2",
        "echo S; exit 1",
    ] {
        let script = format!("#!/bin/sh\n{fake_ps}\n");
        assert_eq!(shell_state(Some(&script), "5", true).0, 2, "{fake_ps}");
    }
}

/// On Linux only a missing `/proc/PID` is gone; a read failure while it
/// exists can't tell.
#[cfg(target_os = "linux")]
#[test]
fn the_shell_probe_on_proc_is_gone_only_without_the_folder() {
    assert_eq!(shell_state(None, "999999999", false), (1, String::new()));
    // A /proc folder with no stat in it.
    assert_eq!(shell_state(None, "sys", false), (2, String::new()));
    assert_eq!(
        shell_state(None, &std::process::id().to_string(), false),
        (0, "S\n".into())
    );
}

/// A name can hold `)` and a newline; the state still comes after the last
/// `)` of the whole stat, not of its first line.
#[cfg(target_os = "linux")]
#[test]
fn the_shell_probe_on_proc_reads_past_a_newline_in_the_name() {
    let root = tempdir();
    // A script keeps its own file name as its process name.
    let script = root.path().join("x y) Z\nz");
    write_script(&script, "#!/bin/sh\nsleep 30\n");
    let child = KillOnDrop::group(Command::new(&script).process_group(0).spawn().unwrap());
    let pid = child.id();
    wait_for("the script to run under its own name", || {
        fs::read(format!("/proc/{pid}/comm")).is_ok_and(|comm| comm.starts_with(b"x y) Z\n"))
    });
    wait_for("the script to sleep", || process_state(pid) == Some('S'));
    assert_eq!(
        shell_state(None, &pid.to_string(), false),
        (0, "S\n".into())
    );
}

/// A fake wineserver beside `bin`, its prefix, and a program and sleeper it
/// thinks run in that prefix.
struct Wineserver {
    root: test_script::TempRoot,
    program: KillOnDrop,
    sleeper: KillOnDrop,
}

impl Wineserver {
    fn new() -> Self {
        let root = tempdir();
        write_script(root.path().join("wineserver"), runners::FAKE_WINESERVER);
        let program = KillOnDrop::new(sleeper().spawn().unwrap());
        let sleeper = KillOnDrop::new(sleeper().spawn().unwrap());
        fs::write(
            root.path().join("fake-pids"),
            format!("{} {}\n", program.id(), sleeper.id()),
        )
        .unwrap();
        Self {
            root,
            program,
            sleeper,
        }
    }

    /// Starts `wineserver -w`, asking `ps` when `with_ps`, and with a fake
    /// `ps` first on the PATH when `fake_ps` is given.
    fn wait(&self, with_ps: bool, fake_ps: Option<&str>) -> KillOnDrop {
        KillOnDrop::new(self.command(with_ps, fake_ps).spawn().unwrap())
    }

    fn command(&self, with_ps: bool, fake_ps: Option<&str>) -> Command {
        let mut command = Command::new(self.root.path().join("wineserver"));
        command.arg("-w").env("WINEPREFIX", self.root.path());
        if with_ps {
            command.env("FAKE_PROBE_WITH_PS", "1");
        } else {
            command.env_remove("FAKE_PROBE_WITH_PS");
        }
        if let Some(script) = fake_ps {
            let bin = self.root.path().join("fake-ps");
            fs::create_dir(&bin).unwrap();
            write_script(bin.join("ps"), script);
            let path = std::env::var_os("PATH").unwrap_or_default();
            let path =
                std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&path)))
                    .unwrap();
            command.env("PATH", path);
        }
        command.stderr(Stdio::piped());
        command
    }
}

fn finished(mut child: KillOnDrop) -> Output {
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        assert!(
            Instant::now() < deadline,
            "wineserver -w didn't finish in time"
        );
        thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn the_fake_wineserver_waits_until_the_program_is_reaped() {
    for with_ps in [false, true] {
        let mut server = Wineserver::new();
        let mut waiting = server.wait(with_ps, None);
        thread::sleep(Duration::from_millis(300));
        assert!(waiting.try_wait().unwrap().is_none(), "with ps: {with_ps}");
        server.program.kill().unwrap();
        server.program.wait().unwrap();
        let output = finished(waiting);
        assert!(output.status.success(), "with ps: {with_ps}: {output:?}");
    }
}

#[test]
fn the_fake_wineserver_takes_a_zombie_program_for_gone() {
    for with_ps in [false, true] {
        let mut server = Wineserver::new();
        let waiting = server.wait(with_ps, None);
        // Killed but not reaped, as wineo leaves it until `-w` returns.
        server.program.kill().unwrap();
        let output = finished(waiting);
        assert!(output.status.success(), "with ps: {with_ps}: {output:?}");
        let status = finished_status(&mut server.sleeper);
        assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
        assert!(!server.root.path().join("fake-pids").exists());
    }
}

fn finished_status(child: &mut KillOnDrop) -> ExitStatus {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline, "the sleeper wasn't killed");
        thread::sleep(Duration::from_millis(10));
    }
}

/// `Runner::wait_idle` takes any exit of `wineserver -w` as settled, so not
/// knowing has to end it with a signal.
#[test]
fn the_fake_wineserver_dies_by_a_signal_when_ps_cant_tell() {
    for fake_ps in [
        "#!/bin/sh\necho 'ps: something broke' >&2\nexit 1\n",
        "#!/bin/sh\necho '!'\n",
        "#!/bin/sh\necho 'Q'\n",
        "#!/bin/sh\nprintf 'S\\nZ\\n'\n",
        "#!/bin/sh\nexit 2\n",
        "#!/bin/sh\necho Zombie\n",
        "#!/bin/sh\nprintf '\\n'\nexit 1\n",
    ] {
        let server = Wineserver::new();
        let output = finished(server.wait(true, Some(fake_ps)));
        assert_eq!(
            output.status.signal(),
            Some(Signal::KILL.as_raw()),
            "{fake_ps}: {output:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("can't tell"), "{fake_ps}: {stderr}");
    }
}

/// Giving up with the program still running is no answer either.
#[test]
fn the_fake_wineserver_dies_by_a_signal_at_its_loop_cap() {
    for with_ps in [false, true] {
        let server = Wineserver::new();
        let mut command = server.command(with_ps, None);
        command.env("FAKE_WINESERVER_CAP", "3");
        let output = finished(KillOnDrop::new(command.spawn().unwrap()));
        assert_eq!(
            output.status.signal(),
            Some(Signal::KILL.as_raw()),
            "with ps: {with_ps}: {output:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("loop cap"), "with ps: {with_ps}: {stderr}");
        assert!(process_running(server.program.id()));
    }
}

impl Wineserver {
    fn kill(&self) -> Output {
        self.kill_with(None, None)
    }

    /// `-k`, looking for `stat` and `date` only in `tools` when given, and
    /// with a fake `ps` first on the PATH when `fake_ps` is given.
    fn kill_with(&self, tools: Option<&std::path::Path>, fake_ps: Option<&str>) -> Output {
        let mut command = Command::new(self.root.path().join("wineserver"));
        command
            .arg("-k")
            .env("WINEPREFIX", self.root.path())
            .stderr(Stdio::piped());
        if let Some(tools) = tools {
            command.env("FAKE_WINESERVER_TOOLS", tools);
        }
        if let Some(script) = fake_ps {
            let bin = self.root.path().join("fake ps for kill");
            fs::create_dir_all(&bin).unwrap();
            write_script(bin.join("ps"), script);
            let path = std::env::var_os("PATH").unwrap_or_default();
            let path =
                std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&path)))
                    .unwrap();
            command.env("PATH", path);
        }
        finished(KillOnDrop::new(command.spawn().unwrap()))
    }

    /// Asserts `-k` failed saying why, kept the record, and signalled nothing.
    fn assert_kept(&mut self, output: &Output) {
        assert!(!output.status.success(), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("can't tell whether"), "{stderr}");
        assert!(self.root.path().join("fake-pids").exists());
        assert!(self.program.try_wait().unwrap().is_none());
        assert!(self.sleeper.try_wait().unwrap().is_none());
    }
}

/// A `ps` that says something about a process, rather than nothing at all,
/// hasn't said it's gone, so the record stays and the failure shows.
#[test]
fn the_fake_wineserver_keeps_its_record_when_ps_cant_tell() {
    for fake_ps in [
        "#!/bin/sh\necho 'ps: something went wrong' >&2\nexit 1\n",
        "#!/bin/sh\nexit 0\n",
        "#!/bin/sh\necho '   00:05'\necho 'ps: warning' >&2\n",
        "#!/bin/sh\nexit 2\n",
    ] {
        let mut server = Wineserver::new();
        let output = server.kill_with(None, Some(fake_ps));
        server.assert_kept(&output);
    }
}

/// The tools folder may hold a space, as the probe below relies on.
#[test]
fn the_fake_wineserver_finds_its_tools_in_a_folder_with_a_space() {
    let mut server = Wineserver::new();
    let tools = server.root.path().join("real tools");
    fs::create_dir(&tools).unwrap();
    for tool in ["stat", "date"] {
        let real = ["/usr/bin", "/bin"]
            .iter()
            .map(|dir| std::path::Path::new(dir).join(tool))
            .find(|path| path.exists())
            .unwrap();
        std::os::unix::fs::symlink(real, tools.join(tool)).unwrap();
    }
    assert!(server.kill_with(Some(&tools), None).status.success());
    for child in [&mut server.program, &mut server.sleeper] {
        let status = finished_status(child);
        assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    }
}

/// Without `stat` or `date` the record can't be checked, so nothing is
/// signalled, the record stays for the fixture's own cleanup, and the
/// failure shows.
#[test]
fn the_fake_wineserver_keeps_its_record_when_it_cant_check_it() {
    let mut server = Wineserver::new();
    let empty = server.root.path().join("no tools");
    fs::create_dir(&empty).unwrap();
    let output = server.kill_with(Some(&empty), None);
    server.assert_kept(&output);

    // Waiting on a program that's gone, it dies by a signal instead of
    // returning, as when it can't tell whether the program runs.
    let mut command = server.command(false, None);
    command.env("FAKE_WINESERVER_TOOLS", &empty);
    let waiting = KillOnDrop::new(command.spawn().unwrap());
    server.program.kill().unwrap();
    let output = finished(waiting);
    assert_eq!(
        output.status.signal(),
        Some(Signal::KILL.as_raw()),
        "{output:?}"
    );
    assert!(server.root.path().join("fake-pids").exists());
    assert!(server.sleeper.try_wait().unwrap().is_none());
}

/// `-k` kills what it recorded, and leaves a process younger than the
/// record, which took a recorded number after the record was made.
#[test]
fn the_fake_wineserver_kills_only_what_it_recorded() {
    let mut server = Wineserver::new();
    assert!(server.kill().status.success());
    for child in [&mut server.program, &mut server.sleeper] {
        let status = finished_status(child);
        assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    }

    let mut server = Wineserver::new();
    let an_hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(server.root.path().join("fake-pids"))
        .unwrap()
        .set_modified(an_hour_ago)
        .unwrap();
    assert!(server.kill().status.success());
    thread::sleep(Duration::from_millis(200));
    assert!(server.program.try_wait().unwrap().is_none());
    assert!(server.sleeper.try_wait().unwrap().is_none());
}

/// macOS shows a process still being created as `?`, which is alive, so
/// the wait goes on.
#[test]
fn the_fake_wineserver_waits_on_a_process_being_created() {
    let server = Wineserver::new();
    let mut waiting = server.wait(true, Some("#!/bin/sh\necho '?<'\n"));
    thread::sleep(Duration::from_millis(500));
    assert!(waiting.try_wait().unwrap().is_none());
}

fn output(code: i32, stdout: &str, stderr: &str) -> Output {
    Output {
        status: ExitStatus::from_raw(code << 8),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

/// Whether `check` panics.
fn panics<T>(check: impl FnOnce() -> T + std::panic::UnwindSafe) -> bool {
    std::panic::catch_unwind(check).is_err()
}

#[test]
fn ps_counts_as_gone_only_when_it_says_nothing_and_exits_1() {
    let args = ["-o", "stat=", "-p", "1"];
    assert_eq!(ps::judge_one(&args, &output(1, "", "")), None);
    assert_eq!(
        ps::judge_one(&args, &output(0, " Ss+ \n", "")).as_deref(),
        Some("Ss+")
    );
    for unclear in [
        output(1, "", "ps: kvm_getprocs: No such file\n"),
        output(1, "S\n", ""),
        output(0, "", ""),
        output(0, "S\n", "ps: warning\n"),
        output(0, "S\nS\n", ""),
        output(2, "", ""),
    ] {
        assert!(panics(|| ps::judge_one(&args, &unclear)), "{unclear:?}");
    }
}

#[test]
fn ps_states_must_be_documented_letters() {
    assert_eq!(ps::state_letter("S"), Some('S'));
    assert_eq!(ps::state_letter("Ss+"), Some('S'));
    assert_eq!(ps::state_letter("Z"), Some('Z'));
    assert_eq!(ps::state_letter("T<"), Some('T'));
    // macOS's SIDL, a process still being created.
    assert_eq!(ps::state_letter("?<"), Some('?'));
    for bad in [
        "",
        "Q",
        "!",
        "s",
        "S S",
        "1",
        "-",
        "Zombie",
        "Z garbage",
        "Z ",
        "\n",
        "S\n",
        "S.",
        "Sx",
    ] {
        assert_eq!(ps::state_letter(bad), None, "{bad:?}");
    }
}

#[test]
fn ps_listings_must_be_whole_and_well_formed() {
    let args = ["-A"];
    let rows = ps::judge_listing(
        &args,
        &output(
            0,
            "  12 Ss   /a b/wineo __supervise K=a b c\n345 Z    (sh)\n",
            "",
        ),
        None,
        0,
        true,
    );
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].pid, rows[0].state()), (12, 'S'));
    assert_eq!(rows[0].rest, "/a b/wineo __supervise K=a b c");
    assert!(has_word(&rows[0].rest, "K=a b c"));
    assert_eq!(
        (rows[1].pid, rows[1].state(), rows[1].rest.as_str()),
        (345, 'Z', "(sh)")
    );

    let rows = ps::judge_listing(&args, &output(0, " 7 S  7\n 8 Z+ 7\n", ""), None, 1, false);
    assert_eq!(rows[1].columns, ["7"]);
    assert!(ps::judge_listing(&args, &output(1, "", ""), Some(7), 0, true).is_empty());

    for (unclear, pid) in [
        (output(0, "", ""), None),
        (output(0, "", ""), Some(7)),
        (output(0, "\n", ""), Some(7)),
        (output(1, "", ""), None),
        (output(0, "1 S cmd\n", "ps: warning\n"), None),
        (output(1, "", "ps: bad pid\n"), Some(7)),
        (output(0, "x S cmd\n", ""), None),
        (output(0, "7 Q cmd\n", ""), Some(7)),
        (output(0, "1 S\n", ""), None),
        (output(0, "8 S cmd\n", ""), Some(7)),
    ] {
        assert!(
            panics(|| ps::judge_listing(&args, &unclear, pid, 0, true)),
            "{unclear:?}"
        );
    }
    // A listing of bare columns can't have more after them.
    assert!(panics(|| ps::judge_listing(
        &args,
        &output(0, "1 S 1 extra\n", ""),
        None,
        1,
        false
    )));
}

/// A listing of every process may catch an unrelated one in an odd state,
/// so only the rows a probe is about must have a known state letter. macOS
/// shows a process still being created as `?`, which is alive.
#[test]
fn only_the_rows_a_probe_is_about_need_a_known_state() {
    let args = ["-A"];
    let groups = ps::judge_listing(
        &args,
        &output(
            0,
            " 5 Q 4
 7 ?< 6
 8 Z 9
 9 ! 8
",
            "",
        ),
        None,
        1,
        false,
    );
    assert!(ps::group_in(&groups, 6));
    assert!(!ps::group_in(&groups, 9));
    assert!(!ps::group_in(&groups, 3));
    assert!(panics(|| ps::group_in(&groups, 4)));
    assert!(panics(|| ps::group_in(&groups, 8)));
    // A bad group is malformed whatever the group asked for.
    let bad_group = ps::judge_listing(
        &args,
        &output(
            0, " 5 S x
", "",
        ),
        None,
        1,
        false,
    );
    assert!(panics(|| ps::group_in(&bad_group, 6)));
}

/// The address a client is pointed at for "nothing listens here" has to be
/// refused at once, never left to time out.
#[test]
fn the_refused_fake_is_refused() {
    let refused = wineo_gog::fake::refused();
    let address: SocketAddr = refused.strip_prefix("http://").unwrap().parse().unwrap();
    let error = TcpStream::connect_timeout(&address, Duration::from_secs(5)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ConnectionRefused, "{error}");
}

/// Why the refused fake can't hold its port on macOS: there a socket bound
/// without listening drops a connection instead of refusing it.
#[test]
fn a_socket_bound_without_listening_is_refused_only_on_linux() {
    use rustix::net;
    let socket = net::socket(net::AddressFamily::INET, net::SocketType::STREAM, None).unwrap();
    net::bind(
        &socket,
        &std::net::SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
    )
    .unwrap();
    let address = std::net::SocketAddrV4::try_from(net::getsockname(&socket).unwrap()).unwrap();
    let error = TcpStream::connect_timeout(&address.into(), Duration::from_secs(2)).unwrap_err();
    let expected = if cfg!(target_os = "linux") {
        ErrorKind::ConnectionRefused
    } else {
        ErrorKind::TimedOut
    };
    assert_eq!(error.kind(), expected, "{error}");
}
