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
#[cfg(target_os = "linux")]
use test_script::processes_with_environment;
use test_script::{
    KillOnDrop, group_running, has_word, judge_cwd, judge_cwds, kill_fake_programs, names_folder,
    process_arguments, process_command_line, process_cwd, process_exists, process_running,
    process_state, processes_in, ps, tempdir, write_script,
};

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
/// folder. The stranger has neither.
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

/// A fake's own shell works wherever wineo started it, but its command line
/// names its script in the fixture's folder.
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

#[test]
fn a_command_line_names_a_folder_only_with_a_word_inside_it() {
    let folder = std::path::Path::new("/t/a b");
    assert!(names_folder("/bin/sh /t/a b/bin/wine x", folder));
    assert!(names_folder("/t/a b/wine", folder));
    assert!(!names_folder("/bin/sh /t/a b", folder));
    assert!(!names_folder("/bin/sh /t/a bc/wine", folder));
    assert!(!names_folder("/bin/sh x/t/a b/wine", folder));
}

#[test]
fn processes_are_found_by_their_working_folder() {
    let root = tempdir();
    let folder = root.path().join("work folder");
    let other = root.path().join("other");
    fs::create_dir(&folder).unwrap();
    fs::create_dir(&other).unwrap();
    let mut ours = KillOnDrop::new(sleeper().current_dir(&folder).spawn().unwrap());
    let _stranger = KillOnDrop::new(sleeper().current_dir(&other).spawn().unwrap());
    let pid = ours.id();
    wait_for("the child in its folder", || processes_in(&folder) == [pid]);
    signal(pid, Signal::KILL);
    wait_for("the child to be a zombie", || {
        process_state(pid) == Some('Z')
    });
    assert_eq!(processes_in(&folder), [0u32; 0]);
    ours.wait().unwrap();
    assert_eq!(processes_in(&folder), [0u32; 0]);
}

#[test]
fn lsof_lists_every_folder_or_says_why_not() {
    let own = std::process::id();
    let listing = format!("p1\nfcwd\nn/\np{own}\nfcwd\nn/a b/c\n");
    assert_eq!(
        judge_cwds(&output(0, &listing, "")),
        [(1, "/".into()), (own, "/a b/c".into())]
    );
    for unclear in [
        output(0, &listing, "lsof: WARNING: something\n"),
        output(1, &listing, ""),
        output(0, "", ""),
        output(0, "p1\nfcwd\nn/\n", ""),
        output(0, &format!("p{own}\nfcwd\nnrelative\n"), ""),
        output(0, &format!("p{own}\nftxt\nn/a\n"), ""),
        output(0, &format!("p{own}\nfcwd\n"), ""),
        output(0, &format!("p{own}\nfcwd\nn/a"), ""),
    ] {
        assert!(panics(|| judge_cwds(&unclear)), "{unclear:?}");
    }
}

/// macOS shows no process's environment while SIP is on, so no fixture may
/// ask `ps` for one: GitHub's runners have SIP off, where it would pass.
#[test]
fn no_fixture_reads_environments_through_ps() {
    let flag = concat!("\"-", "E\"");
    let command = concat!("ps -", "E");
    for (file, text) in [
        ("test_script.rs", include_str!("common/test_script.rs")),
        ("runners.rs", include_str!("common/runners.rs")),
        ("fixture_probes.rs", include_str!("fixture_probes.rs")),
    ] {
        assert!(!text.contains(flag), "{file} passes {flag}");
        assert!(!text.contains(command), "{file} runs {command}");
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
