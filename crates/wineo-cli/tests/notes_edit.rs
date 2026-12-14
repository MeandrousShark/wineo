//! `wineo notes edit`, with fake editors on the far side of a terminal.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use common::pty::{Pty, Seen};
use common::*;

const NATIVE: &str = "kind = 'native'\n\n[targets.game]\nexe = '/bin/true'\n";

fn write(f: &Fixture, name: &str) {
    let path = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, NATIVE).unwrap();
}

fn library(f: &Fixture) -> String {
    fs::read_to_string(f.config_dir().join("library.toml")).unwrap_or_default()
}

fn edit_dir(f: &Fixture) -> PathBuf {
    f.root.path().join("state/wineo/.notes-edit")
}

/// The files left in the edit folder.
fn left(f: &Fixture) -> Vec<PathBuf> {
    match fs::read_dir(edit_dir(f)) {
        Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
        Err(_) => Vec::new(),
    }
}

/// A fake editor that records the file it was given in `opened`, then runs
/// `body`, with `$1` still the file.
fn editor(f: &Fixture, name: &str, body: &str) -> String {
    let dir = f.root.path().join("editors");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let opened = dir.join("opened");
    write_script(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n{body}\n",
            opened.display()
        ),
    );
    format!("'{}'", path.display())
}

/// Each run's arguments, as the editors saw them.
fn opened(f: &Fixture) -> Vec<String> {
    fs::read_to_string(f.root.path().join("editors/opened"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

struct Run<'a> {
    f: &'a Fixture,
    visual: Option<String>,
    editor: Option<String>,
    args: Vec<&'a str>,
}

impl<'a> Run<'a> {
    fn new(f: &'a Fixture, name: &'a str) -> Self {
        Self {
            f,
            visual: None,
            editor: None,
            args: vec!["notes", "edit", name],
        }
    }

    fn editor(mut self, editor: &str) -> Self {
        self.editor = Some(editor.to_owned());
        self
    }

    fn visual(mut self, visual: &str) -> Self {
        self.visual = Some(visual.to_owned());
        self
    }

    fn before(mut self, args: &[&'a str]) -> Self {
        let mut all = args.to_vec();
        all.append(&mut self.args);
        self.args = all;
        self
    }

    /// Bounded, and the terminal's whole process group is killed after.
    fn finish(self) -> (ExitStatus, Seen) {
        let mut command = self.f.wineo();
        command
            .env_remove("VISUAL")
            .env_remove("EDITOR")
            .env("TEST_WINEO", env!("CARGO_BIN_EXE_wineo"))
            .args(&self.args);
        if let Some(visual) = &self.visual {
            command.env("VISUAL", visual);
        }
        if let Some(editor) = &self.editor {
            command.env("EDITOR", editor);
        }
        Pty::spawn(command).finish()
    }
}

/// The path after "The text is kept in ".
fn kept(seen: &Seen) -> PathBuf {
    let line = seen
        .raw()
        .lines()
        .find_map(|line| line.strip_prefix("The text is kept in "))
        .unwrap_or_else(|| panic!("no kept file in: {seen}"));
    PathBuf::from(line.trim_end())
}

fn notes(f: &Fixture, name: &str) -> serde_json::Value {
    let out = f.run(&["notes", "show", name, "--json"]);
    assert_success(&out);
    serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()["notes"].clone()
}

fn assert_failed(status: ExitStatus, seen: &Seen) {
    assert_eq!(status.code(), Some(1), "{seen}");
}

#[test]
fn an_editor_that_changes_the_text_saves_it() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old line"]);
    let editor = editor(
        &f,
        "append",
        "cp \"$1\" \"$1.was\" && printf 'new line\\n' >> \"$1\"",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert!(seen.contains("Saved notes for hades"), "{seen}");
    assert_eq!(notes(&f, "hades"), "old line\nnew line");
    // It started from the stored notes, in a file only the user can read.
    let file = PathBuf::from(&opened(&f)[0]);
    assert!(file.starts_with(edit_dir(&f)), "{}", file.display());
    let name = file.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("hades-") && name.ends_with(".txt") && name.len() == 18,
        "{name}"
    );
    let was = PathBuf::from(format!("{}.was", file.display()));
    assert_eq!(fs::read_to_string(&was).unwrap(), "old line\n");
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&was), 0o600);
    assert_eq!(mode(&edit_dir(&f)), 0o700);
    fs::remove_file(was).unwrap();
    assert_eq!(left(&f), Vec::<PathBuf>::new());

    // What's stored, never the editor's blank lines.
    let editor = self::editor(&f, "replace", "printf '\\n\\nthird\\n\\n' > \"$1\"");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert!(seen.contains("Saved notes for hades"), "{seen}");
    assert_eq!(notes(&f, "hades"), "third");
}

#[test]
fn edit_has_no_json_flag() {
    let f = Fixture::new();
    write(&f, "hades");
    // Refused by the parser, ahead of the terminal check, so no pty is needed.
    let out = f.run(&["notes", "edit", "hades", "--json"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("unexpected argument '--json'"), "{err}");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
}

#[test]
fn quitting_without_changes_leaves_nothing_behind() {
    let f = Fixture::new();
    write(&f, "hades");
    let before = library(&f);
    let editor = editor(&f, "noop", "true");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert!(seen.contains("hades has no notes"), "{seen}");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
    assert_eq!(library(&f), before);

    f.run(&["notes", "set", "hades", "kept"]);
    let before = library(&f);
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert!(seen.contains("The notes for hades are unchanged"), "{seen}");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
    assert_eq!(library(&f), before);

    // Nothing typed is nothing to keep, even when the notes changed
    // elsewhere meanwhile.
    let editor = self::editor(
        &f,
        "elsewhere",
        "\"$TEST_WINEO\" notes set hades theirs > /dev/null 2>&1 || exit 7",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert!(seen.contains("The notes for hades are unchanged"), "{seen}");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
    assert_eq!(notes(&f, "hades"), "theirs");
}

#[test]
fn a_trailing_blank_line_is_not_a_change() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "kept"]);
    let before = library(&f);
    let editor = editor(&f, "blank", "printf '\\n\\n' >> \"$1\"");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert!(seen.contains("The notes for hades are unchanged"), "{seen}");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
    assert_eq!(library(&f), before);
}

#[test]
fn an_editor_that_replaces_the_file_is_read_by_path() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let editor = editor(
        &f,
        "swap",
        "printf 'swapped\\n' > \"$1.tmp\" && mv \"$1.tmp\" \"$1\"",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert_eq!(notes(&f, "hades"), "swapped");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
}

#[test]
fn an_editor_that_fails_keeps_the_file() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let editor = editor(&f, "fail", "printf 'typed\\n' > \"$1\"\nexit 1");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains("error: the editor exited with code 1, so nothing was saved"),
        "{seen}"
    );
    let file = kept(&seen);
    assert_eq!(fs::read_to_string(&file).unwrap(), "typed\n");
    assert_eq!(left(&f), [file]);
    assert_eq!(notes(&f, "hades"), "old");
}

/// Ctrl+C at a terminal signals its whole foreground group. The editor
/// stops, and wineo, which ignores it while the editor runs, keeps the file.
#[test]
fn an_editor_that_fails_without_typing_leaves_nothing_behind() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "mine"]);
    let before = library(&f);
    // A command that doesn't exist: `sh` exits 127 and nothing was typed.
    let (status, seen) = Run::new(&f, "hades")
        .editor("wineo-test-no-such-editor")
        .finish();
    assert_failed(status, &seen);
    assert!(seen.contains("exited with code 127"), "{seen}");
    assert!(!seen.contains("The text is kept in"), "{seen}");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
    assert_eq!(library(&f), before);
}

#[test]
fn an_editor_stopped_by_ctrl_c_keeps_the_file_and_wineo_lives() {
    let f = Fixture::new();
    write(&f, "hades");
    let editor = editor(
        &f,
        "interrupted",
        "printf 'typed\\n' > \"$1\"\nkill -INT 0\nsleep 5",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(seen.contains("so nothing was saved"), "{seen}");
    assert!(
        seen.contains("stopped by signal 2") || seen.contains("exited with code 130"),
        "{seen}"
    );
    let file = kept(&seen);
    assert_eq!(fs::read_to_string(file).unwrap(), "typed\n");
    assert_eq!(notes(&f, "hades"), serde_json::Value::Null);
}

#[test]
fn an_editor_killed_by_a_signal_keeps_the_file() {
    let f = Fixture::new();
    write(&f, "hades");
    let editor = editor(
        &f,
        "killed",
        "printf 'typed\\n' > \"$1\"\nkill -KILL $$\nsleep 5",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(seen.contains("so nothing was saved"), "{seen}");
    assert_eq!(fs::read_to_string(kept(&seen)).unwrap(), "typed\n");
    assert_eq!(notes(&f, "hades"), serde_json::Value::Null);
}

#[test]
fn too_much_text_keeps_the_file() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let editor = editor(
        &f,
        "long",
        "i=0\nwhile [ $i -lt 4001 ]; do printf x; i=$((i + 1)); done > \"$1\"",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains("Notes can be at most 4,000 characters long, and these are 4,001."),
        "{seen}"
    );
    let file = kept(&seen);
    assert_eq!(fs::read_to_string(&file).unwrap(), "x".repeat(4001));
    assert_eq!(notes(&f, "hades"), "old");
}

#[test]
fn notes_changed_while_the_editor_is_open_are_never_overwritten() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "mine before"]);
    let editor = editor(
        &f,
        "racing",
        "\"$TEST_WINEO\" notes set hades theirs > /dev/null 2>&1 || exit 7\nprintf 'mine after\\n' > \"$1\"",
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains(
            "error: the notes for hades were changed while the editor was open, so nothing was saved"
        ),
        "{seen}"
    );
    assert_eq!(notes(&f, "hades"), "theirs");
    assert_eq!(fs::read_to_string(kept(&seen)).unwrap(), "mine after\n");
}

#[test]
fn an_environment_named_notes_edit_is_its_own() {
    let f = Fixture::new();
    write(&f, "notes-edit");
    let editor = editor(&f, "write", "printf 'hello\\n' > \"$1\"");
    let (status, seen) = Run::new(&f, "notes-edit").editor(&editor).finish();
    assert!(status.success(), "{seen}");
    assert_eq!(notes(&f, "notes-edit"), "hello");
    let file = PathBuf::from(&opened(&f)[0]);
    assert_eq!(file.parent().unwrap(), edit_dir(&f));
    assert!(!f.root.path().join("state/wineo/notes-edit").exists());
}

#[test]
fn an_editor_with_arguments_and_visual_ahead_of_editor() {
    let f = Fixture::new();
    write(&f, "hades");
    // The file comes after the flags, so it's the last argument.
    let good = editor(
        &f,
        "good",
        "for last; do :; done\nprintf 'from visual\\n' > \"$last\"",
    );
    let bad = editor(&f, "bad", "exit 3");
    let (status, seen) = Run::new(&f, "hades")
        .visual(&format!("{good} --wait -n"))
        .editor(&bad)
        .finish();
    assert!(status.success(), "{seen}");
    assert_eq!(notes(&f, "hades"), "from visual");
    let args = &opened(&f)[0];
    let (flags, file) = args.split_at("--wait -n ".len());
    assert_eq!(flags, "--wait -n ");
    assert!(Path::new(file).starts_with(edit_dir(&f)), "{args}");

    // An empty VISUAL is passed over.
    let (status, seen) = Run::new(&f, "hades")
        .visual("")
        .editor(&format!("{good} --other"))
        .finish();
    assert!(status.success(), "{seen}");
    assert!(opened(&f)[1].starts_with("--other "), "{:?}", opened(&f));
}

#[test]
fn no_editor_or_no_terminal_points_at_notes_set() {
    let f = Fixture::new();
    write(&f, "hades");
    for (visual, editor) in [(None, None), (Some(""), Some(""))] {
        let mut run = Run::new(&f, "hades");
        if let Some(visual) = visual {
            run = run.visual(visual);
        }
        if let Some(editor) = editor {
            run = run.editor(editor);
        }
        let (status, seen) = run.finish();
        assert_failed(status, &seen);
        assert!(
            seen.contains("error: Neither VISUAL nor EDITOR is set, so there's no editor to open. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.")
                && seen.contains("wineo notes set NAME TEXT"),
            "{seen}"
        );
    }

    let editor = editor(&f, "never", "printf 'ran\\n' > \"$1\"");
    let out = f
        .wineo()
        .env("EDITOR", &editor)
        .args(["notes", "edit", "hades"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(
        err.contains("error: `wineo notes edit` needs a terminal. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.")
            && err.contains("wineo notes set NAME TEXT"),
        "{err}"
    );
    assert!(opened(&f).is_empty());
    assert_eq!(left(&f), Vec::<PathBuf>::new());
}

#[test]
fn the_name_and_the_library_are_checked_before_the_editor_starts() {
    let f = Fixture::new();
    write(&f, "hades");
    let editor = editor(&f, "never", "printf 'ran\\n' > \"$1\"");
    for (name, said) in [
        ("../config", "invalid name `../config`"),
        ("missing", "environment `missing` does not exist"),
    ] {
        let (status, seen) = Run::new(&f, name).editor(&editor).finish();
        assert_failed(status, &seen);
        assert!(seen.contains(said), "{seen}");
    }
    // A stray entry is for `show` and `clear` only.
    fs::create_dir_all(f.config_dir()).unwrap();
    fs::write(
        f.config_dir().join("library.toml"),
        "[environments.gone]\nnotes = 'x'\n",
    )
    .unwrap();
    let (status, seen) = Run::new(&f, "gone").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(seen.contains("environment `gone` does not exist"), "{seen}");

    fs::write(
        f.config_dir().join("library.toml"),
        "[environments.hades]\nnotes = \n",
    )
    .unwrap();
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains("error: library.toml can't be read (line 2: "),
        "{seen}"
    );
    assert!(opened(&f).is_empty());
    assert_eq!(left(&f), Vec::<PathBuf>::new());
}

#[test]
fn a_portable_folder_keeps_the_file_on_the_host() {
    let f = Fixture::new();
    let dir = f.root.path().join("portable");
    let config = dir.join("config/environments/hades.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, NATIVE).unwrap();
    let editor = editor(&f, "fail", "printf 'typed\\n' > \"$1\"\nexit 1");
    let dir_arg = dir.to_str().unwrap();
    let (status, seen) = Run::new(&f, "hades")
        .before(&["--portable", dir_arg])
        .editor(&editor)
        .finish();
    assert_failed(status, &seen);
    let file = kept(&seen);
    assert!(
        file.starts_with(f.root.path().join("state/wineo/.portable")),
        "{}",
        file.display()
    );
    assert_eq!(file.parent().unwrap().file_name().unwrap(), ".notes-edit");
    assert!(!file.starts_with(&dir));

    let editor = self::editor(&f, "write", "printf 'portable\\n' > \"$1\"");
    let (status, seen) = Run::new(&f, "hades")
        .before(&["--portable", dir_arg])
        .editor(&editor)
        .finish();
    assert!(status.success(), "{seen}");
    let text = fs::read_to_string(dir.join("config/library.toml")).unwrap();
    assert!(text.contains("notes = \"portable\""), "{text}");
}

/// Once the editor has exited, Ctrl+C works again: one during the save ends
/// wineo, and the text is kept. The test holds `library.toml`'s lock, so the
/// save waits on it for a few seconds, which is when the signal comes.
#[cfg(target_os = "linux")]
#[test]
fn ctrl_c_after_the_editor_exits_ends_the_save_and_keeps_the_file() {
    // This leans on the save waiting about 5 s for the held lock
    // (`CONFIG_ATTEMPTS` in core's operation.rs): the signal has to land
    // inside that wait.
    use std::os::unix::process::ExitStatusExt;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let exited = f.root.path().join("editors/exited");
    let editor = editor(
        &f,
        "slow-save",
        &format!("printf 'typed\\n' > \"$1\"\n: > '{}'", exited.display()),
    );
    let paths = f.paths();
    let lock = wineo_core::operation::Locks::new(&paths)
        .config(&paths.library_file())
        .unwrap();

    let mut command = f.wineo();
    command
        .env_remove("VISUAL")
        .env("EDITOR", &editor)
        .args(["notes", "edit", "hades"]);
    let pty = Pty::spawn(command);
    let pid = rustix::process::Pid::from_raw(pty.id() as i32).unwrap();
    // A pidfd, so the signal can never reach a process that took the id.
    let pidfd = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()).unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let sender = {
        let done = done.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !done.load(Ordering::SeqCst) && Instant::now() < deadline {
                if exited.exists() {
                    let _ =
                        rustix::process::pidfd_send_signal(&pidfd, rustix::process::Signal::INT);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    let (status, seen) = pty.finish();
    done.store(true, Ordering::SeqCst);
    sender.join().unwrap();
    drop(lock);

    assert_eq!(status.signal(), Some(2), "{status:?}: {seen}");
    let files = left(&f);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(fs::read_to_string(&files[0]).unwrap(), "typed\n");
    assert_eq!(notes(&f, "hades"), "old");
}

#[test]
fn an_unreadable_library_after_an_unchanged_edit_keeps_the_file() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let library_file = f.config_dir().join("library.toml");
    let editor = editor(
        &f,
        "breaks-library",
        &format!("printf 'nope = \\n' >> '{}'", library_file.display()),
    );
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains("error: library.toml can't be read (line "),
        "{seen}"
    );
    let file = kept(&seen);
    assert_eq!(fs::read_to_string(file).unwrap(), "old\n");
}

#[test]
fn an_editor_that_removes_the_file_has_nothing_kept() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let editor = editor(&f, "remover", "rm -f \"$1\"");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(seen.contains("error: failed to read "), "{seen}");
    assert!(!seen.contains("kept"), "{seen}");
    assert_eq!(notes(&f, "hades"), "old");
    assert_eq!(left(&f), Vec::<PathBuf>::new());
}

#[test]
fn text_that_isnt_utf8_keeps_the_file() {
    let f = Fixture::new();
    write(&f, "hades");
    f.run(&["notes", "set", "hades", "old"]);
    let editor = editor(&f, "latin1", "printf 'caf\\351\\n' > \"$1\"");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains("error: the notes aren't UTF-8 text"),
        "{seen}"
    );
    assert_eq!(fs::read(kept(&seen)).unwrap(), b"caf\xe9\n");
    assert_eq!(notes(&f, "hades"), "old");
}

#[test]
fn a_library_from_a_newer_wineo_is_refused_before_the_editor() {
    let f = Fixture::new();
    write(&f, "hades");
    fs::create_dir_all(f.config_dir()).unwrap();
    let newer = "schema_version = 2\n[environments.hades]\nnotes = 'x'\n";
    fs::write(f.config_dir().join("library.toml"), newer).unwrap();
    let editor = editor(&f, "never", "printf 'ran\\n' > \"$1\"");
    let (status, seen) = Run::new(&f, "hades").editor(&editor).finish();
    assert_failed(status, &seen);
    assert!(
        seen.contains("error: library.toml was written by a newer wineo; update wineo to use it."),
        "{seen}"
    );
    assert!(opened(&f).is_empty());
    assert_eq!(library(&f), newer);
}
