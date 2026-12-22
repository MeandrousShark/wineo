//! The guided flows driven through a pseudo-terminal, the way someone at a
//! terminal would, against the fake wine scripts.

mod common;

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustix::fs::OFlags;
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

use common::*;

/// wineo on the far side of a pseudo-terminal.
struct Pty {
    master: File,
    child: KillOnDrop,
    seen: Arc<Mutex<String>>,
    /// How much of the output earlier expectations have used up.
    cursor: usize,
    reader: Option<JoinHandle<()>>,
}

impl Pty {
    fn spawn(mut command: Command) -> Self {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let name = ptsname(&master, Vec::new()).unwrap();
        let slave = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(OFlags::NOCTTY.bits() as i32)
            .open(name.to_str().unwrap())
            .unwrap();
        // Its own process group, so a test that gives up on it can end what
        // it started too.
        command
            .process_group(0)
            .stdin(slave.try_clone().unwrap())
            .stdout(slave.try_clone().unwrap())
            .stderr(slave);
        let child = KillOnDrop::group(command.spawn().unwrap());
        // The command holds the only other copies of the terminal's end, and
        // dropping them is what lets reading see the end once wineo exits.
        drop(command);

        let master = File::from(master);
        let mut output = master.try_clone().unwrap();
        let seen = Arc::new(Mutex::new(String::new()));
        let collected = seen.clone();
        let reader = thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(read) = output.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&buffer[..read]).replace('\r', "");
                collected.lock().unwrap().push_str(&text);
            }
        });
        Self {
            master,
            child,
            seen,
            cursor: 0,
            reader: Some(reader),
        }
    }

    /// Waits for `text` to show up after whatever was expected last.
    #[track_caller]
    fn expect(&mut self, text: &str) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            {
                let seen = strip_escapes(&self.seen.lock().unwrap());
                if let Some(at) = seen[self.cursor..].find(text) {
                    self.cursor += at + text.len();
                    return;
                }
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for {text:?} in:\n{}",
                    &seen[self.cursor..]
                );
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Types `line` and presses Enter, which a terminal sends as `\r`.
    fn send(&mut self, line: &str) {
        self.type_keys(&format!("{line}\r"));
    }

    fn type_keys(&mut self, keys: &str) {
        self.master.write_all(keys.as_bytes()).unwrap();
    }

    /// Ctrl+D at the start of a line, which the terminal turns into EOF.
    fn end_input(&mut self) {
        self.master.write_all(b"\x04").unwrap();
    }

    /// Ctrl+C typed at a question, which the line editor reads as a key.
    fn ctrl_c(&mut self) {
        self.type_keys("\x03");
    }

    /// Presses Esc by itself, letting the line editor's timeout finish it.
    fn esc(&mut self) {
        self.type_keys("\x1b");
    }

    /// SIGINT from outside, the way Ctrl+C reaches wineo while no question
    /// is being asked, like during an installer.
    fn interrupt(&self) {
        let sent = Command::new("kill")
            .args(["-INT", &self.child.id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
    }

    fn finish(mut self) -> (ExitStatus, String) {
        // A bounded wait, so a key lost to a race fails the test instead of
        // hanging the suite.
        let deadline = Instant::now() + Duration::from_secs(20);
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                panic!(
                    "wineo didn't exit; output so far:\n{}",
                    strip_escapes(&self.seen.lock().unwrap())
                );
            }
            thread::sleep(Duration::from_millis(20));
        };
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        let seen = strip_escapes(&self.seen.lock().unwrap());
        (status, seen)
    }
}

/// The output without the escape sequences a line editor redraws with.
fn strip_escapes(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        if char != '\x1b' {
            plain.push(char);
            continue;
        }
        if chars.next_if_eq(&'[').is_some() {
            // Parameters, then one final byte from `@` to `~`.
            for char in chars.by_ref() {
                if ('@'..='~').contains(&char) {
                    break;
                }
            }
        } else {
            chars.next();
        }
    }
    plain
}

impl Fixture {
    /// An environment whose prefix has a couple of games installed, with the
    /// `C:` drive linked the way wine links it.
    fn games(&self, name: &str, targets: &str) {
        self.environment(name, targets);
        let prefix = self.root.path().join("prefixes").join(name);
        fs::create_dir_all(prefix.join("dosdevices")).unwrap();
        symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
        for exe in ["Hades.exe", "Config.exe"] {
            let path = prefix.join("drive_c/Games/Hades").join(exe);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"").unwrap();
        }
    }

    fn setup(&self, name: &str) -> Pty {
        let mut command = self.wineo();
        command.args(["setup", name]);
        Pty::spawn(command)
    }

    fn config(&self, name: &str) -> String {
        fs::read_to_string(self.config_dir().join(format!("environments/{name}.toml"))).unwrap()
    }

    fn new_guided(&self, args: &[&str]) -> Pty {
        let mut command = self.wineo();
        command.arg("new").args(args);
        Pty::spawn(command)
    }

    fn registered(&self, name: &str) -> bool {
        self.config_dir()
            .join(format!("environments/{name}.toml"))
            .exists()
    }
}

/// Answers the kind question guided `new` starts with, picking Wine.
fn pick_wine(pty: &mut Pty) {
    pty.expect("What kind of environment?");
    pty.expect("Press Enter to pick 1, or pick a number. Esc or Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
}

/// Answers the questions up to the review for an environment called `name`
/// with no template, the suggested location and settings, and `how`.
fn plain_answers(pty: &mut Pty, name: &str, how: &str) {
    pick_wine(pty);
    plain_answers_prefilled(pty, name, how);
}

/// `plain_answers` when a flag only Wine has, like `--dir`, already answered
/// the kind question.
fn plain_answers_prefilled(pty: &mut Pty, name: &str, how: &str) {
    plain_answers_up_to_how(pty, name);
    pty.expect(&format!("How does {name} get its program?"));
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice [1]: ");
    pty.send(how);
}

/// The template, name, location, and settings questions with the suggested
/// answers, stopping right before "How does ... get its program?", whose
/// default choice a prefill can change.
fn plain_answers_up_to_how(pty: &mut Pty, name: &str) {
    pty.expect("Start from a template?");
    pty.expect("Ctrl+C to cancel.");
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    pty.send(name);
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect(&format!("Settings for {name}:"));
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice [1]: ");
    pty.send("1");
}

#[test]
fn setup_needs_a_terminal() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let output = f
        .wineo()
        .args(["setup", "app"])
        .stdin(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(text.contains("needs a terminal"), "{text}");
    assert!(
        text.contains("wineo set app targets.<target>.exe="),
        "{text}"
    );
    assert_eq!(f.config("app"), before);
}

#[test]
fn heroic_bulk_asks_once_for_desktop_entries_and_confirmation() {
    for accept in [false, true] {
        let f = Fixture::new();
        let prefix = f.root.path().join("heroic prefix");
        fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
        fs::write(
            prefix.join("system.reg"),
            "WINE REGISTRY Version 2\n#arch=win64\n",
        )
        .unwrap();
        fs::write(prefix.join("drive_c/Games/save.dat"), b"existing save").unwrap();
        let heroic = heroic_library(&f, &prefix);
        let mut command = f.wineo();
        command.args([
            "import",
            "heroic",
            "--config-dir",
            heroic.to_str().unwrap(),
            "--all",
            "--runner",
            "wine",
            "--adopt",
        ]);
        let mut pty = Pty::spawn(command);
        pty.expect("Create desktop entries for these games? [Y/n]: ");
        pty.send("");
        pty.expect("Import 2 games? [Y/n]: ");
        pty.send(if accept { "" } else { "n" });
        let (status, output) = pty.finish();
        if accept {
            assert!(status.success(), "{output}");
            assert!(output.contains("Imported 2 of 2 games."), "{output}");
        } else {
            assert_eq!(status.code(), Some(130), "{output}");
            assert!(output.contains("Import canceled"), "{output}");
        }
        for name in ["alpha", "beta"] {
            assert_eq!(f.registered(name), accept);
            assert_eq!(
                f.root
                    .path()
                    .join(format!("data/applications/wineo-{name}-{name}.desktop"))
                    .exists(),
                // Desktop entries are Linux-only.
                accept && cfg!(target_os = "linux")
            );
        }
        assert_eq!(
            output
                .matches("Create desktop entries for these games?")
                .count(),
            1
        );
        assert_eq!(output.matches("Import 2 games?").count(), 1);
        assert_eq!(
            fs::read(prefix.join("drive_c/Games/save.dat")).unwrap(),
            b"existing save"
        );
    }
}

#[test]
fn heroic_bulk_asks_about_one_game_in_the_singular() {
    let f = Fixture::new();
    let prefix = f.root.path().join("heroic prefix");
    fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    let heroic = heroic_library(&f, &prefix);
    // Leave Alpha alone in the library.
    let library = heroic.join("sideload_apps/library.json");
    let both = fs::read_to_string(&library).unwrap();
    let alpha = both.find(r#"{"app_name":"b""#).unwrap();
    let one = format!("{}]}}", both[..alpha].trim_end_matches(','));
    fs::write(&library, one).unwrap();
    let mut command = f.wineo();
    command.args([
        "import",
        "heroic",
        "--config-dir",
        heroic.to_str().unwrap(),
        "--all",
        "--runner",
        "wine",
        "--adopt",
    ]);
    let mut pty = Pty::spawn(command);
    pty.expect("Create desktop entries for these games? [Y/n]: ");
    pty.send("");
    pty.expect("Import 1 game? [Y/n]: ");
    pty.send("n");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("1 games"), "{output}");
}

#[test]
fn heroic_runner_copy_preserves_dependencies_and_survives_later_cancellation() {
    for cancel in [false, true] {
        let f = Fixture::new();
        let prefix = f.root.path().join("heroic prefix");
        fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
        fs::write(
            prefix.join("system.reg"),
            "WINE REGISTRY Version 2\n#arch=win64\n",
        )
        .unwrap();
        let heroic = heroic_library(&f, &prefix);
        let source = f.root.path().join("heroic runner");
        fs::create_dir_all(source.join("bin")).unwrap();
        for file in ["wine", "wineserver"] {
            write_script(
                source.join("bin").join(file),
                fs::read(f.root.path().join("bin").join(file)).unwrap(),
            );
        }
        fs::write(
            heroic.join("GamesConfig/a.json"),
            format!(
                r#"{{"a":{{"wineVersion":{{"type":"wine","name":"heroic-wine","bin":"{}"}}}}}}"#,
                source.join("bin/wine").display()
            ),
        )
        .unwrap();
        let external = f.root.path().join("external-library.so");
        fs::write(&external, b"external library bytes").unwrap();
        fs::create_dir(source.join("lib")).unwrap();
        symlink(&external, source.join("lib/external.so")).unwrap();
        symlink("wine", source.join("bin/wine64")).unwrap();
        let original = fs::read(source.join("bin/wine")).unwrap();
        let mut command = f.wineo();
        command.args([
            "-v",
            "import",
            "heroic",
            "--config-dir",
            heroic.to_str().unwrap(),
            "--game",
            "a",
            "--name",
            "alpha",
            "--adopt",
        ]);
        let mut pty = Pty::spawn(command);
        pty.expect("Environment name [alpha]: ");
        pty.send("");
        pty.expect("Runner [1]: ");
        pty.send("");
        pty.expect("This runner copy is retained if the prefix import is canceled.");
        pty.expect("Close Heroic and the game first.");
        pty.expect("Press Enter to import, or pick a number. Esc to go back, Ctrl+C to cancel.");
        pty.expect("Choice: ");
        if cancel {
            pty.ctrl_c();
        } else {
            pty.send("");
            pty.expect("Set up launch targets now? [Y/n]: ");
            pty.send("n");
        }
        let (status, output) = pty.finish();
        assert_eq!(
            status.code(),
            Some(if cancel { 130 } else { 0 }),
            "{output}"
        );
        assert!(output.contains(external.to_str().unwrap()), "{output}");
        assert!(output.contains("Beta"), "{output}");
        if !cancel {
            let log = fs::read_to_string(f.state_dir().join(".imports/alpha.log")).unwrap();
            assert!(log.contains(external.to_str().unwrap()), "{log}");
            assert!(log.contains("Beta"), "{log}");
        }
        assert!(
            output.contains("Copied Heroic runner heroic-wine"),
            "{output}"
        );
        assert_eq!(f.registered("alpha"), !cancel);
        let copy = f.data_dir().join("runners/heroic-wine");
        assert_eq!(fs::read(copy.join("bin/wine")).unwrap(), original);
        assert_eq!(fs::read(source.join("bin/wine")).unwrap(), original);
        assert!(copy.join("bin/wineserver").is_file());
        assert_eq!(
            fs::read_link(copy.join("lib/external.so")).unwrap(),
            external
        );
        assert_eq!(fs::read(copy.join("bin/wine64")).unwrap(), original);
        assert_eq!(fs::read(&external).unwrap(), b"external library bytes");
        assert_eq!(
            fs::read(prefix.join("drive_c/Games/Game.exe")).unwrap(),
            b"game executable"
        );
    }
}

#[test]
fn setup_adds_targets_from_what_is_installed() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("No targets yet.");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Add which, like 1 3: ");
    pty.send("1 2");
    pty.expect("Adding \"Config\":");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Adding \"Hades\":");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    pty.send("");
    pty.expect("Which target should `wineo start app` launch?");
    pty.send("2");
    pty.expect("Saved app.");
    pty.expect("Start it:        wineo start app");
    pty.expect("Start another:   wineo start app --target config");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");

    let config = f.config("app");
    assert!(config.contains("[targets.hades]"), "{config}");
    assert!(
        config.contains(r"exe = 'C:\Games\Hades\Hades.exe'"),
        "{config}"
    );
    assert!(config.contains("default = true"), "{config}");
    assert!(!output.contains("Save these changes?"), "{output}");
    assert!(!output.contains("Changes to app:"), "{output}");
    assert!(!output.contains("done adding"), "{output}");
    // Desktop entries are Linux-only.
    let entries = f.root.path().join("data/applications");
    let linux = cfg!(target_os = "linux");
    assert_eq!(entries.join("wineo-app-hades.desktop").exists(), linux);
    assert_eq!(entries.join("wineo-app-config.desktop").exists(), linux);
}

#[test]
fn a_wrong_answer_is_explained_and_the_question_asked_again() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.send("9");
    pty.expect("`9` is not one of the choices");
    pty.expect("Choice [1]: ");
    pty.send("5");
    pty.expect("Add a target later with: wineo setup app");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
}

#[test]
fn ctrl_c_at_a_question_cancels_without_saving() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Add which, like 1 3: ");
    pty.send("2");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    pty.ctrl_c();
    pty.expect("Canceled. Unsaved changes were dropped.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert_eq!(f.config("app"), before);
}

#[test]
fn ctrl_d_cancels_too() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.end_input();
    pty.expect("Canceled");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn a_change_made_while_a_question_waits_refreshes_the_review() {
    let f = Fixture::new();
    f.games(
        "app",
        "[targets.app]\nexe = 'C:\\Games\\Hades\\Hades.exe'\n\n[targets.config]\nexe = 'C:\\Games\\Hades\\Config.exe'\n",
    );
    let mut pty = f.setup("app");
    pty.expect("Choice [5]: ");
    pty.send("2");
    pty.expect("Target: ");
    pty.send("1");
    pty.expect(
        "Press Enter to finish editing, or pick a number. Esc to go back, Ctrl+C to cancel.",
    );
    pty.expect("Choice: ");
    // The working directory, which is all this setup changes.
    pty.send("3");
    pty.expect("Working directory, or empty for the executable's folder: ");
    pty.send(r"C:\Games");
    pty.expect(
        "Press Enter to finish editing, or pick a number. Esc to go back, Ctrl+C to cancel.",
    );
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Choice [5]: ");
    pty.send("5");
    pty.expect("Which target should `wineo start app` launch?");

    // Meanwhile, someone changes the same target's arguments.
    assert_success(&f.run(&["set", "app", r#"targets.app.args=["-safe"]"#]));
    pty.send("1");
    pty.expect("The config changed meanwhile. Review again:");
    pty.expect(r"  ~ app  working dir: the executable's folder -> C:\Games");
    pty.expect("Press Enter to save them, or pick a number. Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Saved app.");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");

    let config = f.config("app");
    assert!(config.contains(r#"args = ["-safe"]"#), "{config}");
    assert!(config.contains(r"cwd = 'C:\Games'"), "{config}");
}

#[test]
fn setup_runs_an_installer_then_picks_from_what_it_left() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.send("4");
    pty.expect("Installer or updater, as a Unix path or a Windows one: ");
    pty.send("handoff");
    pty.expect("Run handoff in app? Its output goes to ");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("The installer exited. Waiting for anything it started to finish");
    pty.expect("The installer finished and the prefix is idle.");
    pty.expect("Programs in app:");
    pty.expect("Add which, like 1 3: ");
    pty.send("s");
    pty.expect("Choice [1]: ");
    pty.send("5");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.root.path().join("prefixes/app/handoff-done").exists());
    let log = fs::read_to_string(f.runtime("app").install_log_path()).unwrap();
    assert!(log.contains("fake wine: handoff"), "{log}");
}

#[test]
fn a_failed_installer_ends_setup_with_its_code() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.send("4");
    pty.expect("Installer or updater, as a Unix path or a Windows one: ");
    pty.send("exit-3");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("The installer exited with code 3.");
    pty.expect("Continue with `wineo setup app`");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(3), "{output}");
}

#[test]
fn setup_keeps_saved_targets_when_the_installer_disappears_during_prepare() {
    let f = Fixture::new();
    f.environment("app", "[targets.app]\nexe = \"app\"\n");
    let before = f.config("app");
    let installer = f.root.path().join("installer.exe");
    fs::write(&installer, b"").unwrap();

    let mut pty = f.setup("app");
    pty.expect("Choice [5]: ");
    pty.send("4");
    pty.expect("Installer or updater, as a Unix path or a Windows one: ");
    pty.send(installer.to_str().unwrap());
    pty.expect("Run installer.exe in app?");
    fs::remove_file(&installer).unwrap();
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Continue with `wineo setup app`.");
    pty.expect("Choice [5]: ");
    pty.send("5");
    let (status, output) = pty.finish();

    assert!(status.success(), "{output}");
    assert!(
        output.contains("failed to prepare")
            || output.contains("not found")
            || output.contains("does not exist"),
        "{output}"
    );
    assert_eq!(f.config("app"), before);
    assert!(f.root.path().join("prefixes/app/system.reg").is_file());
}

#[test]
fn staged_changes_are_saved_before_an_installer_runs() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Add which, like 1 3: ");
    pty.send("2");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    pty.send("4");
    pty.expect("You have unsaved changes:");
    pty.expect("They are saved before the installer runs.");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Save and run the installer? [Y/n]: ");
    pty.send("");
    pty.expect("Saved app.");
    pty.expect("Installer or updater, as a Unix path or a Windows one: ");
    // Going back from the installer keeps what was saved.
    pty.send("<");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    pty.send("");
    pty.expect("Start it:        wineo start app");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.config("app").contains("[targets.hades]"));
    assert!(!output.contains("Save these changes?"), "{output}");
}

/// Stages a target in `setup` and asks to run an installer, which stops at
/// the question before saving.
fn up_to_save_and_run(pty: &mut Pty) {
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Add which, like 1 3: ");
    pty.send("2");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    pty.send("4");
    pty.expect("Save and run the installer? [Y/n]: ");
}

#[test]
fn y_saves_and_runs_the_installer() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    up_to_save_and_run(&mut pty);
    pty.send("y");
    pty.expect("Saved app.");
    pty.expect("Installer or updater, as a Unix path or a Windows one: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(f.config("app").contains("[targets.hades]"));
}

#[test]
fn n_declines_saving_and_running_the_installer_and_so_does_q() {
    for answer in ["n", "No", "q"] {
        let f = Fixture::new();
        f.games("app", "");
        let before = f.config("app");
        let mut pty = f.setup("app");
        up_to_save_and_run(&mut pty);
        pty.send(answer);
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{answer}: {output}");
        assert!(!output.contains("Saved app."), "{answer}: {output}");
        assert!(
            !output.contains("Installer or updater"),
            "{answer}: {output}"
        );
        assert_eq!(f.config("app"), before, "{answer}");
    }
}

#[test]
fn b_goes_back_from_saving_and_running_the_installer_and_keeps_the_changes() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let mut pty = f.setup("app");
    up_to_save_and_run(&mut pty);
    pty.send("b");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    assert_eq!(f.config("app"), before);
    pty.send("");
    pty.expect("Saved app.");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.config("app").contains("[targets.hades]"));
}

#[test]
fn an_unrecognized_answer_to_saving_and_running_the_installer_asks_again() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let mut pty = f.setup("app");
    up_to_save_and_run(&mut pty);
    pty.send("maybe");
    pty.expect("Answer y or n");
    pty.expect("Save and run the installer? [Y/n]: ");
    assert_eq!(f.config("app"), before);
    pty.send("n");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn ctrl_c_during_an_installer_cancels_it_and_ends_setup() {
    let f = Fixture::new();
    f.games("app", "");
    let mut pty = f.setup("app");
    pty.expect("Choice [1]: ");
    pty.send("4");
    pty.expect("Installer or updater, as a Unix path or a Windows one: ");
    pty.send("setup");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Running it now. Ctrl+C asks it to close.");
    wait_for("the installer to start", || f.fake_program_running("app"));
    pty.interrupt();
    pty.expect("Canceling the installer, press Ctrl+C again to force it");
    pty.expect("The installer was canceled.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!f.fake_program_running("app"));
    assert!(!f.runtime("app").dir().join("operation.toml").exists());
}

#[test]
fn setup_offers_to_clean_up_after_an_unresolved_installer() {
    let f = Fixture::new();
    f.games("app", "");
    f.environment("other", "");
    let record = f.runtime("app").dir().join("operation.toml");
    fs::create_dir_all(record.parent().unwrap()).unwrap();
    fs::write(
        &record,
        format!(
            "operation = \"install\"\nprogram = \"setup\"\nprefix = \"{}\"\nstarted_at = \"2026-09-22T00:00:00Z\"\n\n[runner]\nname = \"GE-Proton9-20\"\n\n[runner.kind.proton]\nroot = \"/unused\"\n",
            f.root.path().join("prefixes/app").display()
        ),
    )
    .unwrap();
    let mut pty = f.setup("app");
    pty.expect("app's last installer didn't finish cleanly.");
    pty.expect("  1) Stop what it left running");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Cleanup is unresolved");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(record.exists());
    assert!(!output.contains("No targets yet."), "{output}");
    assert!(!output.contains("What next?"), "{output}");
    assert_success(&f.run(&["exec", "other", "exit-0"]));
}

#[test]
fn setup_does_not_scan_a_prefix_when_cleanup_is_deferred() {
    let f = Fixture::new();
    f.games("app", "");
    let record = f.runtime("app").dir().join("operation.toml");
    fs::create_dir_all(record.parent().unwrap()).unwrap();
    fs::write(
        &record,
        format!(
            "operation = \"install\"\nprogram = \"setup\"\nprefix = \"{}\"\nstarted_at = \"2026-09-22T00:00:00Z\"\n\n[runner]\nname = \"GE-Proton9-20\"\n\n[runner.kind.proton]\nroot = \"/unused\"\n",
            f.root.path().join("prefixes/app").display()
        ),
    )
    .unwrap();
    let mut pty = f.setup("app");
    pty.expect("app's last installer didn't finish cleanly.");
    pty.expect("Choice [1]: ");
    pty.send("2");
    pty.expect("Cleanup remains unresolved.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(record.exists());
    assert!(!output.contains("No targets yet."), "{output}");
    assert!(!output.contains("What next?"), "{output}");
}

#[test]
fn guided_new_needs_a_terminal() {
    let f = Fixture::new();
    let output = f.wineo().arg("new").stdin(Stdio::piped()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("wineo new -n <name>"),
        "{}",
        stderr(&output)
    );
    assert!(!f.config_dir().join("environments").exists());
}

#[test]
fn guided_new_makes_an_empty_environment_with_nothing_switched_on() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "3");
    pty.expect("note: run `wineo art key` to fetch art from SteamGridDB");
    pty.expect("Ready to create game:");
    pty.expect("  template  none");
    pty.expect("  program   none for now");
    pty.expect("  art       none");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    pty.expect("Add a target later with: wineo setup game");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!output.contains("Fetch art"), "{output}");
    let config = f.config("game");
    assert!(config.contains("runner = \"wine\""), "{config}");
    for key in ["dxvk", "vkd3d", "gamemode", "gameid", "[targets"] {
        assert!(!config.contains(key), "{key} in {config}");
    }
    assert!(f.data_dir().join("prefixes/game/system.reg").exists());
}

#[test]
fn the_new_review_asks_yes_or_no_and_enter_and_y_accept() {
    for answer in ["", "y"] {
        let f = Fixture::new();
        let mut pty = f.new_guided(&[]);
        plain_answers(&mut pty, "game", "3");
        pty.expect("Ready to create game:");
        pty.expect("Esc to go back, Ctrl+C to cancel.");
        pty.expect("Create it? [Y/n]: ");
        pty.send(answer);
        pty.expect("Created game.");
        let (status, output) = pty.finish();
        assert!(status.success(), "{answer:?}: {output}");
        assert!(f.registered("game"), "{answer:?}");
    }
}

#[test]
fn n_declines_the_new_review_and_so_does_q() {
    for answer in ["n", "No", "q"] {
        let f = Fixture::new();
        let mut pty = f.new_guided(&[]);
        plain_answers(&mut pty, "game", "3");
        pty.expect("Create it? [Y/n]: ");
        pty.send(answer);
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{answer}: {output}");
        assert!(!output.contains("Created game."), "{answer}: {output}");
        assert!(!f.registered("game"), "{answer}");
    }
}

#[test]
fn b_goes_back_from_the_new_review() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "3");
    pty.expect("Create it? [Y/n]: ");
    pty.send("b");
    pty.expect("How does game get its program?");
    pty.expect("Choice [3]: ");
    pty.send("");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.registered("game"));
}

#[test]
fn an_unrecognized_answer_to_the_new_review_asks_again() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "3");
    pty.expect("Create it? [Y/n]: ");
    pty.send("maybe");
    pty.expect("Answer y or n");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
}

#[test]
fn esc_goes_back_in_guided_new_and_q_and_b_remain_text() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    pick_wine(&mut pty);
    pty.expect("Start from a template?");
    pty.expect("Ctrl+C to cancel.");
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    pty.send("q");
    pty.expect("Prefix location [");
    pty.esc();
    pty.expect("Install name [q]: ");
    pty.send("b");
    pty.expect("Prefix location [");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Ctrl+C to cancel."), "{output}");
    assert!(!f.registered("b"));
    assert!(!f.registered("q"));
}

#[test]
fn esc_goes_back_from_the_guided_import_name_to_the_prefix() {
    let f = Fixture::new();
    let source = f.root.path().join("prefix");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(
        source.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    let mut command = f.wineo();
    command
        .args(["import", "prefix"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.esc();
    pty.expect("Existing prefix [");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
    assert!(!f.registered("prefix"));
}

#[test]
fn guided_import_prefix_walks_forward_and_back_through_every_question() {
    let f = Fixture::new();
    let source = f.root.path().join("prefix");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(
        source.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    let mut command = f.wineo();
    command
        .args(["import", "prefix"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Copy the prefix, or use its original files?");
    pty.expect("Mode [1]: ");
    // Adopting skips the destination, in both directions.
    pty.send("2");
    pty.expect("Which runner?");
    pty.esc();
    pty.expect("Mode [2]: ");
    pty.send("1");
    pty.expect("Copy destination [");
    pty.esc();
    pty.expect("Mode [1]: ");
    pty.esc();
    pty.expect("Game or software [1]: ");
    pty.esc();
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Mode [1]: ");
    pty.send("");
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.esc();
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.send("");
    pty.expect("Ready to import?");
    pty.expect("Choice [1]: ");
    pty.esc();
    pty.expect("Which runner?");
    pty.send("");
    pty.expect("Ready to import?");
    // The review's changes land on the question they name.
    pty.send("3");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Mode [1]: ");
    pty.send("");
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.send("");
    pty.expect("Ready to import?");
    pty.send("5");
    pty.expect("Mode [1]: ");
    pty.send("");
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.send("");
    pty.expect("Ready to import?");
    pty.send("2");
    pty.expect("Existing prefix [");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
    assert!(!f.registered("prefix"));
}

/// A bottle is offered only CrossOver's runners, and no Proton download.
#[test]
fn guided_import_of_a_bottle_offers_only_crossover() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("bottle");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(
        source.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    write_bottle_conf(&source, "bottle");
    let mut command = f.wineo();
    command
        .env(CROSSOVER_SWITCH, &app)
        .args(["import", "prefix"])
        .arg(&source);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [bottle]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Mode [1]: ");
    pty.send("");
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.expect("Runner");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    let offered = &output[output.rfind("Which runner?").unwrap()..];
    assert!(offered.contains("crossover-preview"), "{offered}");
    assert!(!offered.contains(") wine"), "{offered}");
    assert!(!offered.contains("Download a Proton runner"), "{offered}");
    assert!(!f.registered("bottle"));
}

/// The bottle marker comes first, so a bottle whose registry says no
/// architecture still offers only CrossOver.
#[test]
fn guided_import_of_a_bottle_without_an_arch_offers_only_crossover() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let source = f.root.path().join("bottle");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(source.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    write_bottle_conf(&source, "bottle");
    let mut command = f.wineo();
    command
        .env(CROSSOVER_SWITCH, &app)
        .args(["import", "prefix"])
        .arg(&source);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [bottle]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Mode [1]: ");
    pty.send("");
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.expect("Runner");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    let offered = &output[output.rfind("Which runner?").unwrap()..];
    assert!(offered.contains("crossover-preview"), "{offered}");
    assert!(!offered.contains(") wine"), "{offered}");
    assert!(!offered.contains("Download a Proton runner"), "{offered}");
    assert!(!f.registered("bottle"));
}

/// Where nothing can run a bottle, an arm64 one is refused at the first
/// question, in the words the command with every flag uses, and another
/// folder can be given instead.
#[cfg(target_os = "linux")]
#[test]
fn guided_import_refuses_an_arm64_bottle_at_the_source_on_linux() {
    let f = Fixture::new();
    let plain = guided_prefix_source(&f);
    let source = f.root.path().join("bottle");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::copy(plain.join("system.reg"), source.join("system.reg")).unwrap();
    let conf = |arch: &str| {
        let text = format!("[Bottle]\n\"WineArch\" = \"{arch}\"\n");
        fs::write(source.join("cxbottle.conf"), text).unwrap();
    };
    conf("arm64");
    let import = |args: &[&str]| {
        let mut command = f.wineo();
        command
            .env_remove(CROSSOVER_SWITCH)
            .args(["import", "prefix"])
            .arg(&source)
            .args(args);
        command
    };
    let flags = import(&["-n", "bottle", "--runner", "wine"])
        .output()
        .unwrap();
    assert!(!flags.status.success());
    let flags = stderr(&flags);
    let refusal = flags.trim().strip_prefix("error: ").unwrap();
    assert!(refusal.contains("holds a CrossOver bottle"), "{refusal}");

    let missing = "holds a CrossOver bottle, but runner gone needs a Wine or Proton prefix";
    for (args, refusal) in [
        (&[][..], refusal),
        (&["--runner", "wine"], refusal),
        (&["--runner", "gone"], missing),
    ] {
        let mut pty = Pty::spawn(import(args));
        pty.expect("Existing prefix [");
        pty.send("");
        pty.expect(refusal);
        pty.expect("Existing prefix [");
        pty.send(plain.to_str().unwrap());
        pty.expect("Install name [prefix]: ");
        pty.ctrl_c();
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{output}");
    }

    // Any other bottle is a plain prefix, with Wine to pick.
    conf("win64");
    let mut pty = Pty::spawn(import(&[]));
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [bottle]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Mode [1]: ");
    pty.send("2");
    pty.expect("Which runner?");
    pty.expect(") wine");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!f.registered("bottle"));
}

/// A wine prefix for the guided import tests to point at.
fn guided_prefix_source(f: &Fixture) -> PathBuf {
    let source = f.root.path().join("prefix");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(
        source.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    source
}

/// Adopts, so there's no destination, takes the suggested runner, and stops
/// at the review, which has to show the answer.
fn guided_prefix_to_review(pty: &mut Pty, answer: &str) {
    pty.expect("Mode [");
    pty.send("2");
    pty.expect("Which runner?");
    pty.send("");
    pty.expect(&format!("game or software: {answer}"));
    pty.expect("Ready to import?");
}

#[test]
fn guided_import_prefix_asks_game_or_software_after_the_name_and_starts_on_game() {
    let f = Fixture::new();
    let source = guided_prefix_source(&f);
    let mut command = f.wineo();
    command
        .args(["import", "prefix"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Is it a game or software?");
    pty.expect("1) Game");
    pty.expect("2) Software");
    pty.expect("Game or software [1]: ");
    pty.send("");
    guided_prefix_to_review(&mut pty, "Game");
    pty.expect("Choice [1]: ");
    pty.send("");
    pty.expect("Set up launch targets now? [Y/n]: ");
    pty.send("n");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.config("prefix").contains("tags = [\"game\"]"));
}

#[test]
fn guided_import_prefix_software_writes_no_tag() {
    let f = Fixture::new();
    let source = guided_prefix_source(&f);
    let mut command = f.wineo();
    command
        .args(["import", "prefix"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("2");
    guided_prefix_to_review(&mut pty, "Software");
    pty.expect("Choice [1]: ");
    pty.send("");
    pty.expect("Set up launch targets now? [Y/n]: ");
    pty.send("n");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!f.config("prefix").contains("tags"));
}

#[test]
fn guided_import_prefix_as_preselects_the_answer_without_skipping_the_question() {
    let f = Fixture::new();
    let source = guided_prefix_source(&f);
    let mut command = f.wineo();
    command
        .args(["import", "prefix", "--as", "software"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Is it a game or software?");
    pty.expect("Game or software [2]: ");
    pty.send("");
    guided_prefix_to_review(&mut pty, "Software");
    pty.expect("Choice [1]: ");
    pty.send("");
    pty.expect("Set up launch targets now? [Y/n]: ");
    pty.send("n");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!f.config("prefix").contains("tags"));
}

#[test]
fn guided_import_prefix_change_game_or_software_returns_to_that_question() {
    let f = Fixture::new();
    let source = guided_prefix_source(&f);
    let mut command = f.wineo();
    command
        .args(["import", "prefix"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    guided_prefix_to_review(&mut pty, "Game");
    pty.expect("4) Change game or software");
    pty.expect("Choice [1]: ");
    pty.send("4");
    pty.expect("Game or software [1]: ");
    pty.send("2");
    guided_prefix_to_review(&mut pty, "Software");
    pty.expect("Choice [1]: ");
    pty.send("");
    pty.expect("Set up launch targets now? [Y/n]: ");
    pty.send("n");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!f.config("prefix").contains("tags"));
}

#[test]
fn guided_import_prefix_esc_at_the_architecture_question_returns_to_the_runner() {
    let f = Fixture::new();
    let source = f.root.path().join("prefix");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(source.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let mut command = f.wineo();
    command
        .args(["import", "prefix"])
        .arg(&source)
        .args(["--runner", "wine"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Existing prefix [");
    pty.send("");
    pty.expect("Install name [prefix]: ");
    pty.send("");
    pty.expect("Game or software [1]: ");
    pty.send("");
    pty.expect("Mode [1]: ");
    pty.send("");
    pty.expect("Copy destination [");
    pty.send("");
    pty.expect("Which runner?");
    pty.send("");
    pty.expect("Which architecture is it?");
    // Keys go in only once the line editor shows its prompt: before that the
    // terminal is still cooked and turns Ctrl+C into a signal.
    pty.expect("Architecture: ");
    pty.esc();
    pty.expect("Which runner?");
    pty.send("");
    pty.expect("Which architecture is it?");
    pty.expect("Architecture: ");
    pty.send("1");
    pty.expect("Ready to import?");
    pty.expect("Choice [1]: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!f.registered("prefix"));
}

#[test]
fn esc_at_the_first_import_source_question_cancels() {
    let f = Fixture::new();
    let mut command = f.wineo();
    command.arg("import");
    let mut pty = Pty::spawn(command);
    pty.expect("Import from where?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
}

#[test]
fn esc_at_the_first_guided_prefix_question_cancels() {
    let f = Fixture::new();
    let mut command = f.wineo();
    command.args(["import", "prefix"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Existing prefix");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
}

#[test]
fn esc_backs_out_of_the_heroic_game_selection() {
    let f = Fixture::new();
    let prefix = f.root.path().join("heroic prefix");
    fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    let heroic = heroic_library(&f, &prefix);
    let mut command = f.wineo();
    command.args(["import", "heroic", "--config-dir", heroic.to_str().unwrap()]);
    let mut pty = Pty::spawn(command);
    pty.expect("Which Heroic game?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
    assert!(!f.registered("alpha"));
    assert!(!f.registered("beta"));
}

#[test]
fn esc_at_the_first_heroic_windows_question_cancels() {
    let f = Fixture::new();
    let prefix = f.root.path().join("heroic prefix");
    fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    let heroic = heroic_library(&f, &prefix);
    let mut command = f.wineo();
    command.args([
        "import",
        "heroic",
        "--config-dir",
        heroic.to_str().unwrap(),
        "--game",
        "a",
    ]);
    let mut pty = Pty::spawn(command);
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Environment name [alpha]: ");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
    assert!(!f.registered("alpha"));
}

#[test]
fn guided_adoption_preserves_content_and_detects_the_existing_architecture() {
    let f = Fixture::new();
    let prefix = f.root.path().join("existing prefix");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    let registry = b"WINE REGISTRY Version 2\n#arch=win32\n# existing registry\n";
    fs::write(prefix.join("system.reg"), registry).unwrap();
    fs::write(prefix.join("drive_c/save.dat"), b"saved progress").unwrap();
    let mut pty = f.new_guided(&["--dir", prefix.to_str().unwrap()]);
    plain_answers_prefilled(&mut pty, "adopted", "3");
    pty.expect("Ready to create adopted:");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created adopted, using the prefix already at");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(
        output.contains("win32, as the existing prefix is"),
        "{output}"
    );
    assert!(f.config("adopted").contains("arch = \"win32\""));
    assert_eq!(fs::read(prefix.join("system.reg")).unwrap(), registry);
    assert_eq!(
        fs::read(prefix.join("drive_c/save.dat")).unwrap(),
        b"saved progress"
    );
    assert!(!f.runtime("adopted").install_log_path().exists());
}

#[test]
fn guided_existing_executable_keeps_external_paths_and_argument_boundaries() {
    let f = Fixture::new();
    let directory = f.root.path().join("external game files");
    fs::create_dir(&directory).unwrap();
    let exe = directory.join("My Game.exe");
    fs::write(&exe, b"existing executable").unwrap();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "external", "2");
    pty.expect("Executable: ");
    pty.send(&format!("'{}'", exe.display()));
    pty.expect("Ready to create external:");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Adding \"My Game\":");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("2");
    pty.expect("One argument per line");
    pty.expect("argument 1: ");
    pty.send("--profile");
    pty.expect("argument 2: ");
    pty.send("two words");
    pty.expect("argument 3: ");
    pty.send("");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("3");
    pty.expect("Working directory, or empty for the executable's folder");
    pty.send(directory.to_str().unwrap());
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Save these changes?");
    pty.expect("Press Enter to save them, or pick a number. Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    let config_path = f.config_dir().join("environments/external.toml");
    let config =
        wineo_core::config::EnvironmentConfig::parse(&config_path, &f.config("external")).unwrap();
    let target = config.targets.get("my-game").unwrap();
    assert_eq!(target.exe, f.shown(&exe));
    assert_eq!(target.args, ["--profile", "two words"]);
    assert_eq!(target.cwd.as_deref(), Some(f.shown(&directory).as_str()));
    assert_eq!(fs::read(&exe).unwrap(), b"existing executable");
    #[cfg(target_os = "linux")]
    let desktop = f
        .root
        .path()
        .join("data/applications/wineo-external-my-game.desktop");
    #[cfg(target_os = "linux")]
    let desktop_before = fs::read(&desktop).unwrap();
    // Desktop entries are Linux-only, so on macOS none appears anywhere.
    #[cfg(not(target_os = "linux"))]
    assert_no_desktop_entries(f.root.path());
    let before = f.config("external");
    for _ in 0..2 {
        let mut pty = f.setup("external");
        pty.expect("Choice [5]: ");
        pty.send("5");
        let (status, output) = pty.finish();
        assert!(status.success(), "{output}");
        assert_eq!(f.config("external"), before);
        #[cfg(target_os = "linux")]
        assert_eq!(fs::read(&desktop).unwrap(), desktop_before);
        #[cfg(not(target_os = "linux"))]
        assert_no_desktop_entries(f.root.path());
    }
}

/// Fails on any `.desktop` file under `dir`.
#[cfg(not(target_os = "linux"))]
fn assert_no_desktop_entries(dir: &std::path::Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            assert_no_desktop_entries(&path);
        } else {
            assert!(
                path.extension()
                    .is_none_or(|extension| extension != "desktop"),
                "{}",
                path.display()
            );
        }
    }
}

#[test]
fn a_template_from_either_flag_is_prefilled_and_shown() {
    let f = Fixture::new();
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("vkd3d", "vkd3d-2.14", &["x64", "x86"]);
    for (flag, name) in [("-t", "short"), ("--template", "long")] {
        let mut pty = f.new_guided(&[flag, "gaming"]);
        // The template came from the command line, so it isn't asked about.
        pty.expect("Install name: ");
        pty.send(name);
        pty.expect("Prefix location [");
        pty.send("");
        pty.expect("  template  gaming (DXVK latest, vkd3d-proton latest, gamemode on)");
        pty.expect("Choice [1]: ");
        pty.send("1");
        pty.expect("Choice [1]: ");
        pty.send("3");
        pty.expect("Ready to create");
        pty.expect("Esc to go back, Ctrl+C to cancel.");
        pty.expect("Create it? [Y/n]: ");
        pty.send("");
        pty.expect("Add a target later with");
        let (status, output) = pty.finish();
        assert!(status.success(), "{output}");
        let config = f.config(name);
        assert!(config.contains("dxvk = \"latest\""), "{config}");
        assert!(config.contains("vkd3d = \"latest\""), "{config}");
        assert!(config.contains("gamemode = true"), "{config}");
    }
}

#[test]
fn a_missing_build_is_explained_with_a_way_back() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&["-t", "gaming"]);
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("No matching DXVK build is installed. Download the latest release? [Y/n]: ");
    pty.send("n");
    pty.expect("Can't use the gaming template: no dxvk builds are installed");
    // Nothing that can't work is offered, but going back is.
    pty.expect("  1) Change the runner");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice [1]: ");
    pty.send("b");
    pty.expect("Start from a template?");
    pty.expect("Ctrl+C to cancel.");
    pty.expect("Template [2]: ");
    pty.send("q");
    pty.expect("Canceled. Nothing was created.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!f.registered("game"));
    assert!(!f.data_dir().join("prefixes/game").exists());
}

#[test]
fn explicit_flags_win_over_the_template() {
    let f = Fixture::new();
    f.install_runner("custom");
    f.write_template("mine", "runner = \"custom\"\n");
    let mut pty = f.new_guided(&[
        "--interactive",
        "-n",
        "game",
        "-t",
        "mine",
        "--runner",
        "wine",
    ]);
    pty.expect("Install name [game]: ");
    pty.send("");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("  runner    wine (wine-fake)");
    pty.expect("Choice [1]: ");
    pty.send("q");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn enter_takes_the_global_suggestions() {
    let f = Fixture::new();
    f.install_runner("custom");
    f.global_config("[defaults]\nrunner = \"custom\"\n");
    let mut pty = f.new_guided(&[]);
    pick_wine(&mut pty);
    pty.expect("Template [1]: ");
    pty.send("");
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("  runner    custom (wine-fake)");
    pty.expect("  arch      win64");
    pty.expect("Choice [1]: ");
    pty.send("");
    pty.expect("Choice [1]: ");
    pty.send("3");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Add a target later with");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.config("game").contains("runner = \"custom\""));
}

#[test]
fn guided_new_runs_the_installer_then_picks_what_it_installed() {
    let f = Fixture::new();
    let installer = f.root.path().join("Downloads/My Games/install-game.exe");
    fs::create_dir_all(installer.parent().unwrap()).unwrap();
    fs::write(&installer, b"").unwrap();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "1");
    pty.expect("Installer: ");
    pty.send(installer.to_str().unwrap());
    pty.expect("  program   run the installer ");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    pty.expect("The installer finished and the prefix is idle.");
    pty.expect("  1) Game");
    pty.expect("Add which, like 1 3: ");
    pty.send("1");
    pty.expect("Adding \"Game\":");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("  + game  C:\\Games\\Game\\Game.exe, desktop entry \"Game\"");
    pty.expect("Save these changes?");
    pty.expect("Press Enter to save them, or pick a number. Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Saved game.");
    pty.expect("Start it:        wineo start game");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(f.config("game").contains(r"exe = 'C:\Games\Game\Game.exe'"));
    let log = fs::read_to_string(f.runtime("game").install_log_path()).unwrap();
    assert!(log.contains("install-game.exe"), "{log}");
}

#[test]
fn guided_new_offers_what_a_failed_installer_left() {
    let f = Fixture::new();
    let installer = f.root.path().join("fail-game.exe");
    fs::write(&installer, b"").unwrap();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "1");
    pty.expect("Installer: ");
    pty.send(installer.to_str().unwrap());
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    pty.expect("The installer exited with code 3.");
    pty.expect("Its output is in ");
    pty.expect("  1) Game");
    pty.expect("Add which, like 1 3: ");
    pty.send("1");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Save these changes?");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Saved game.");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(
        !output.contains("Continue with `wineo setup game`"),
        "{output}"
    );
    assert!(f.config("game").contains(r"exe = 'C:\Games\Game\Game.exe'"));
}

#[test]
fn guided_new_skips_the_programs_after_a_canceled_installer() {
    let f = Fixture::new();
    let installer = f.root.path().join("slow-setup.exe");
    fs::write(&installer, b"").unwrap();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "1");
    pty.expect("Installer: ");
    pty.send(installer.to_str().unwrap());
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Running it now. Ctrl+C asks it to close.");
    let pids = f.data_dir().join("prefixes/game/fake-pids");
    wait_for("the installer to start", || pids.exists());
    pty.interrupt();
    pty.expect("The installer was canceled.");
    pty.expect("Kept game. Continue with `wineo setup game`.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("Add which"), "{output}");
    assert!(f.registered("game"));
}

#[test]
fn guided_new_reports_recovery_when_the_installer_disappears_after_creation() {
    let f = Fixture::new();
    let installer = f.root.path().join("installer.exe");
    fs::write(&installer, b"").unwrap();
    let mut command = f.wineo();
    command
        .args(["new", "--install-exe"])
        .arg(&installer)
        .env("WINEO_TEST_REMOVE_INSTALLER", &installer);
    let mut pty = Pty::spawn(command);
    plain_answers_prefilled(&mut pty, "game", "1");
    pty.expect("Installer [");
    pty.send("");
    pty.expect("  program   run the installer");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    pty.expect("error:");
    pty.expect("Kept game. Continue with `wineo setup game`.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(f.registered("game"));
    assert!(f.data_dir().join("prefixes/game/system.reg").is_file());
    assert!(!f.runtime("game").operation_path().exists());
}

#[test]
fn guided_new_reports_recovery_when_the_installer_cannot_spawn_after_creation() {
    let f = Fixture::new();
    let installer = f.root.path().join("installer.exe");
    fs::write(&installer, b"").unwrap();
    let mut command = f.wineo();
    command
        .args(["new", "--install-exe"])
        .arg(&installer)
        .env("PATH", f.path_with_spare_wine())
        .env("WINEO_TEST_REMOVE_WINE", f.root.path().join("bin/wine"));
    let mut pty = Pty::spawn(command);
    plain_answers_prefilled(&mut pty, "game", "1");
    pty.expect("Installer [");
    pty.send("");
    pty.expect("  program   run the installer");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created game.");
    assert!(!f.root.path().join("bin/wine").exists());
    pty.expect("error: failed to start wine");
    pty.expect("Kept game. Continue with `wineo setup game`.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(f.registered("game"));
    assert!(f.data_dir().join("prefixes/game/system.reg").is_file());
    assert!(!f.runtime("game").operation_path().exists());
}

#[test]
fn canceling_after_creation_keeps_the_environment() {
    let f = Fixture::new();
    f.games("unrelated", "gamemode = true\n");
    let unrelated = f.config("unrelated");
    let installer = f.root.path().join("install-game.exe");
    fs::write(&installer, b"").unwrap();
    let mut pty = f.new_guided(&[]);
    plain_answers(&mut pty, "game", "1");
    pty.expect("Installer: ");
    pty.send(installer.to_str().unwrap());
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Add which, like 1 3: ");
    pty.send("q");
    pty.expect("Canceled. Kept game, continue with `wineo setup game`.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(f.registered("game"));
    let installer_log = fs::read(f.runtime("game").install_log_path()).unwrap();
    let prefix = f.data_dir().join("prefixes/game");
    fs::create_dir_all(prefix.join("dosdevices")).unwrap();
    symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    let mut pty = f.setup("game");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Add which, like 1 3: ");
    pty.send("1");
    pty.expect("Adding \"Game\":");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("What next?");
    pty.expect("Choice [5]: ");
    pty.send("");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!output.contains("Save these changes?"), "{output}");
    assert!(f.config("game").contains("[targets.game]"));
    assert_eq!(
        fs::read(f.runtime("game").install_log_path()).unwrap(),
        installer_log
    );
    assert_eq!(f.config("unrelated"), unrelated);
    // Desktop entries are Linux-only.
    assert_eq!(
        f.root
            .path()
            .join("data/applications/wineo-game-game.desktop")
            .exists(),
        cfg!(target_os = "linux")
    );
}

#[test]
fn a_registered_name_offers_setup_instead() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let mut pty = f.new_guided(&[]);
    pick_wine(&mut pty);
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    pty.send("app");
    pty.expect("app already exists.");
    pty.expect("  1) Set up app instead");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("What next?");
    pty.expect("Choice [1]: ");
    pty.send("5");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert_eq!(f.config("app"), before);
}

#[test]
fn a_failed_creation_says_nothing_was_registered() {
    let f = Fixture::new();
    let bin = f.data_dir().join("runners/broken/bin");
    fs::create_dir_all(&bin).unwrap();
    for (file, script) in [
        (
            "wine",
            "#!/bin/sh\necho 'wine: could not load kernel32.dll' >&2\nexit 1\n",
        ),
        ("wineserver", "#!/bin/sh\nexit 0\n"),
    ] {
        write_script(bin.join(file), script);
    }
    let mut pty = f.new_guided(&["--runner", "broken"]);
    plain_answers_prefilled(&mut pty, "game", "3");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("error: wine failed to create the prefix: could not load kernel32.dll");
    pty.expect("game wasn't created.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(!output.contains("Kept game"), "{output}");
    assert!(!output.contains("wineo setup game"), "{output}");
    assert!(!f.registered("game"));
    assert!(!f.data_dir().join("prefixes/game").exists());
}

#[test]
fn a_name_that_cant_be_used_reports_the_problem_concisely() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    pick_wine(&mut pty);
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Used in commands like `wineo start <name>`");
    pty.expect("Install name: ");
    pty.send("Stellar Blade");
    pty.expect("Invalid input: spaces not allowed.");
    pty.expect("Install name: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn a_proton_runner_leaves_the_templates_dxvk_and_vkd3d_out() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    // No DXVK or vkd3d builds are installed, and none are needed.
    let mut pty = f.new_guided(&["-t", "gaming", "--runner", "GE-Proton9-20"]);
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("  template  gaming (gamemode on; no DXVK or vkd3d-proton, Proton has its own)");
    pty.expect("  1) Use these");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Choice [1]: ");
    pty.send("3");
    pty.expect("no DXVK or vkd3d-proton, Proton has its own");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Add a target later with");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    let config = f.config("game");
    assert!(config.contains("gamemode = true"), "{config}");
    assert!(!config.contains("dxvk"), "{config}");
    assert!(!config.contains("vkd3d"), "{config}");
}

#[test]
fn the_arrow_keys_and_word_deletion_edit_an_answer() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    pick_wine(&mut pty);
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    // `game Xx`, then Ctrl+W deletes `Xx`, and Left twice lands before the
    // `e` for an insert.
    pty.type_keys("game Xx");
    pty.type_keys("\x17");
    pty.type_keys("\x1b[D\x1b[D-2\r");
    pty.expect("Prefix location [");
    pty.expect("/prefixes/gam-2e]: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

/// A config written by hand for `app`, pointing at `prefix` whatever is there.
fn hand_written(f: &Fixture, prefix: &std::path::Path) -> String {
    let text = format!(
        "# written by hand\nprefix = \"{}\"\nrunner = \"wine\"\narch = \"win64\"\n",
        prefix.display()
    );
    let path = f.config_dir().join("environments/app.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, &text).unwrap();
    text
}

#[test]
fn setup_builds_a_missing_prefix_and_picks_from_it() {
    let f = Fixture::new();
    let prefix = f.data_dir().join("prefixes/app");
    let text = hand_written(&f, &prefix);
    let mut pty = f.setup("app");
    pty.expect("Its prefix doesn't exist yet.\n  1) Skip for now\n\nPress Enter to create it, or pick a number. Esc or Ctrl+C to cancel.\nChoice: ");
    pty.send("");
    pty.expect(&format!(
        "Creating a wine prefix for app in {}, this takes a few seconds",
        f.shown(&prefix)
    ));
    pty.expect("No targets yet.");
    pty.expect("Choice [1]: ");
    assert!(prefix.join("system.reg").is_file());
    assert_eq!(f.config("app"), text);

    // Installed after the build, so only a rescan of the new prefix finds it.
    fs::create_dir_all(prefix.join("dosdevices")).unwrap();
    symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    let game = prefix.join("drive_c/Games/Hades/Hades.exe");
    fs::create_dir_all(game.parent().unwrap()).unwrap();
    fs::write(&game, b"").unwrap();
    pty.send("1");
    pty.expect("Programs in app:");
    pty.expect("Hades");
    pty.expect("Add which, like 1 3: ");
    pty.send("s");
    pty.expect("Choice [1]: ");
    pty.send("5");
    pty.expect("Add a target later with: wineo setup app");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(
        !output.contains("nothing installed to pick from"),
        "{output}"
    );
    assert_eq!(f.config("app"), text);
}

#[test]
fn setup_can_skip_building_a_missing_prefix() {
    let f = Fixture::new();
    let prefix = f.data_dir().join("prefixes/app");
    let text = hand_written(&f, &prefix);
    let mut pty = f.setup("app");
    pty.expect("Its prefix doesn't exist yet.");
    pty.expect("Choice: ");
    pty.send("1");
    pty.expect("Its prefix is missing, so there is nothing installed to pick from.");
    pty.expect("No targets yet.");
    pty.expect("Choice [1]: ");
    pty.send("5");
    pty.expect("Add a target later with: wineo setup app");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!output.contains("Creating a wine prefix"), "{output}");
    assert!(!prefix.exists());
    assert_eq!(f.config("app"), text);
}

#[test]
fn setup_builds_in_an_empty_dir_outside_the_prefix_root_once_asked() {
    let f = Fixture::new();
    let prefix = f.root.path().join("mnt/game-ssd");
    fs::create_dir_all(&prefix).unwrap();
    hand_written(&f, &prefix);
    let mut pty = f.setup("app");
    pty.expect("Its prefix doesn't exist yet.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Creating a wine prefix for app in");
    pty.expect("Choice [1]: ");
    pty.send("5");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(prefix.join("system.reg").is_file());
}

#[test]
fn setup_explains_a_prefix_it_cant_build_without_offering() {
    let f = Fixture::new();
    let prefix = f.root.path().join("mnt/games/prefixes/app");
    hand_written(&f, &prefix);
    let mut pty = f.setup("app");
    pty.expect(&format!(
        "prefix {} is missing, and so is {}",
        prefix.display(),
        prefix.parent().unwrap().display()
    ));
    pty.expect("No targets yet.");
    pty.expect("Choice [1]: ");
    pty.send("5");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!output.contains("doesn't exist yet"), "{output}");
    assert!(!f.root.path().join("mnt").exists());
}

/// A native game script in the fixture, executable.
fn native_game(f: &Fixture) -> std::path::PathBuf {
    let exe = f.root.path().join("games/Dusklight/dusklight.sh");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    write_script(&exe, "#!/bin/sh\nexit 0\n");
    exe
}

#[test]
fn guided_new_makes_a_native_environment_asking_only_what_it_needs() {
    let f = Fixture::new();
    let exe = native_game(&f);
    let mut pty = f.new_guided(&[]);
    pty.expect(
        "What kind of environment?\n  1) Windows program (Wine or Proton)\n  2) Native Linux program\n\nPress Enter to pick 1, or pick a number. Esc or Ctrl+C to cancel.\nChoice: ",
    );
    pty.send("2");
    pty.expect("Used in commands like `wineo start <name>`.\n");
    pty.expect("Install name: ");
    pty.send("dusk");
    pty.expect("Executable, as a path or a name on PATH: ");
    // Refused the way a launch would refuse it, then asked again.
    pty.send("setup.exe");
    pty.expect("dusk is native, so its target can't be a Windows program");
    pty.expect("Executable, as a path or a name on PATH: ");
    pty.send(&format!("'{}'", exe.display()));
    pty.expect("note: run `wineo art key` to fetch art from SteamGridDB");
    pty.expect("Ready to create dusk:");
    pty.expect("  kind      native");
    pty.expect(&format!("  program   use {}", f.shown(&exe)));
    pty.expect("  art       none");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created dusk.");
    pty.expect("Adding \"dusklight\":");
    pty.expect("  desktop      yes, named \"dusklight\"");
    pty.expect("Press Enter to add it, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Save these changes?");
    pty.expect("Choice: ");
    pty.send("");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    for asked in ["template", "Prefix location", "Settings for", "How does"] {
        assert!(!output.contains(asked), "{asked}: {output}");
    }
    let config = f.config("dusk");
    assert!(config.contains("kind = \"native\""), "{config}");
    assert!(!config.contains("prefix"), "{config}");
    assert!(
        config.contains(&format!("exe = \"{}\"", f.shown(&exe))),
        "{config}"
    );
    // Desktop entries are Linux-only.
    #[cfg(target_os = "linux")]
    {
        let entry = f
            .root
            .path()
            .join("data/applications/wineo-dusk-dusklight.desktop");
        let text = fs::read_to_string(entry).unwrap();
        assert!(
            text.contains("Exec=wineo start dusk --target dusklight"),
            "{text}"
        );
    }
    assert!(!f.data_dir().join("prefixes/dusk").exists());
}

#[test]
fn esc_goes_back_from_the_native_exe_to_the_name_and_the_kind() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    pty.expect("What kind of environment?");
    pty.expect("Choice: ");
    pty.send("2");
    pty.expect("Install name: ");
    pty.send("dusk");
    pty.expect("Executable, as a path or a name on PATH: ");
    pty.esc();
    pty.expect("Install name [dusk]: ");
    pty.esc();
    pty.expect("What kind of environment?");
    pty.expect("Choice: ");
    pty.send("1");
    pty.expect("Start from a template?");
    pty.expect("Template [1]: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!f.registered("dusk"));
}

#[test]
fn guided_new_with_native_skips_the_kind_question() {
    let f = Fixture::new();
    let exe = native_game(&f);
    let mut pty = f.new_guided(&["--native", "--exe", exe.to_str().unwrap()]);
    pty.expect("Install name: ");
    pty.send("dusk");
    pty.expect(&format!(
        "Executable, as a path or a name on PATH [{}]: ",
        exe.display()
    ));
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("What kind of environment?"), "{output}");
}

#[test]
fn guided_new_with_exe_alone_still_asks_the_kind_but_prefills_the_native_exe() {
    let f = Fixture::new();
    let exe = native_game(&f);
    let mut pty = f.new_guided(&["--exe", exe.to_str().unwrap()]);
    pty.expect("What kind of environment?");
    pty.expect("Choice: ");
    pty.send("2");
    pty.expect("Install name: ");
    pty.send("dusk");
    pty.expect(&format!(
        "Executable, as a path or a name on PATH [{}]: ",
        exe.display()
    ));
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("What kind of environment?"), "{output}");
    assert!(!f.registered("dusk"));
}

#[test]
fn guided_new_with_exe_prefills_and_picks_the_wine_existing_target() {
    let f = Fixture::new();
    let exe = f.root.path().join("games/Palworld/start.sh");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    write_script(&exe, "#!/bin/sh\nexit 0\n");

    let mut pty = f.new_guided(&["--exe", exe.to_str().unwrap()]);
    pick_wine(&mut pty);
    plain_answers_up_to_how(&mut pty, "palworld");
    pty.expect("How does palworld get its program?");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice [2]: ");
    pty.send("");
    pty.expect(&format!("Executable [{}]: ", exe.display()));
    pty.send("");
    pty.expect("Ready to create palworld:");
    pty.expect(&format!("program   use {}", f.shown(&exe)));
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Created palworld.");
    pty.expect("Adding \"start\":");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Save these changes?");
    pty.expect("Choice: ");
    pty.send("");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(
        f.config("palworld")
            .contains(&format!("exe = \"{}\"", f.shown(&exe))),
        "{}",
        f.config("palworld")
    );
}

#[test]
fn setup_of_a_native_environment_adds_targets_by_path() {
    let f = Fixture::new();
    let exe = native_game(&f);
    let config = f.config_dir().join("environments/dusk.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "kind = \"native\"\n").unwrap();

    let mut pty = f.setup("dusk");
    pty.expect("No targets yet.");
    pty.expect("  3) Remove a target\n  4) Finish\n");
    pty.expect("Choice [1]: ");
    pty.send("");
    pty.expect("Executable, as a path or a name on PATH: ");
    pty.send(exe.to_str().unwrap());
    pty.expect("Adding \"dusklight\":");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Choice [4]: ");
    pty.send("");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    for wine in ["prefix", "Programs in", "installer"] {
        assert!(!output.contains(wine), "{wine}: {output}");
    }
    assert!(
        f.config("dusk").contains("[targets.dusklight]"),
        "{}",
        f.config("dusk")
    );
}

#[test]
fn guided_heroic_import_of_a_native_game_asks_no_prefix_questions() {
    let f = Fixture::new();
    let heroic = f.root.path().join("heroic");
    fs::create_dir_all(heroic.join("sideload_apps")).unwrap();
    fs::create_dir_all(heroic.join("GamesConfig")).unwrap();
    let exe = native_game(&f);
    fs::write(
        heroic.join("GamesConfig/dusk.json"),
        r#"{"dusk":{"useGameMode":false}}"#,
    )
    .unwrap();
    fs::write(
        heroic.join("sideload_apps/library.json"),
        format!(
            r#"{{"games":[{{"app_name":"dusk","title":"Dusklight","runner":"sideload","install":{{"platform":"linux","executable":"{}"}}}}]}}"#,
            exe.display()
        ),
    )
    .unwrap();
    let mut command = f.wineo();
    command.args(["import", "heroic", "--config-dir", heroic.to_str().unwrap()]);
    let mut pty = Pty::spawn(command);
    pty.expect("Which Heroic game?");
    pty.expect("Dusklight (dusk)");
    pty.expect("Game: ");
    pty.send("1");
    pty.expect("Environment name [dusklight]: ");
    pty.send("dusk");
    pty.expect("Import Dusklight as dusk");
    pty.expect("native");
    pty.expect("Press Enter to import, or pick a number. Esc to go back, Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Set up launch targets now? [Y/n]: ");
    pty.send("n");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    for wine in ["Runner", "prefix be imported", "Copy it into wineo"] {
        assert!(!output.contains(wine), "{wine}: {output}");
    }
    let config = f.config("dusk");
    assert!(config.contains("kind = \"native\""), "{config}");
    assert!(config.contains("heroic_id = \"dusk\""), "{config}");
    assert!(config.contains("gamemode = false"), "{config}");
}

#[test]
fn esc_at_the_first_heroic_native_question_cancels() {
    let f = Fixture::new();
    let heroic = f.root.path().join("heroic");
    fs::create_dir_all(heroic.join("sideload_apps")).unwrap();
    fs::create_dir_all(heroic.join("GamesConfig")).unwrap();
    let exe = native_game(&f);
    fs::write(
        heroic.join("GamesConfig/dusk.json"),
        r#"{"dusk":{"useGameMode":false}}"#,
    )
    .unwrap();
    fs::write(
        heroic.join("sideload_apps/library.json"),
        format!(
            r#"{{"games":[{{"app_name":"dusk","title":"Dusklight","runner":"sideload","install":{{"platform":"linux","executable":"{}"}}}}]}}"#,
            exe.display()
        ),
    )
    .unwrap();
    let mut command = f.wineo();
    command.args([
        "import",
        "heroic",
        "--config-dir",
        heroic.to_str().unwrap(),
        "--game",
        "dusk",
    ]);
    let mut pty = Pty::spawn(command);
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Environment name [dusklight]: ");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(output.contains("Import canceled"), "{output}");
    assert!(!f.registered("dusklight"));
}

#[test]
fn esc_at_the_template_goes_back_to_the_kind_question() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    pick_wine(&mut pty);
    pty.expect("Start from a template?");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Template [1]: ");
    pty.esc();
    pty.expect("What kind of environment?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Choice: ");
    pty.esc();
    pty.expect("Canceled. Nothing was created.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn esc_cancels_at_the_template_when_a_flag_skips_the_kind() {
    let f = Fixture::new();
    let dir = f.root.path().join("elsewhere");
    let mut pty = f.new_guided(&["--dir", dir.to_str().unwrap()]);
    pty.expect("Start from a template?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Template [1]: ");
    pty.esc();
    pty.expect("Canceled. Nothing was created.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("What kind of environment?"), "{output}");
    assert!(!output.contains("Esc to go back"), "{output}");
}

fn validate(f: &Fixture, args: &[&str]) -> Pty {
    let mut command = f.wineo();
    command.arg("validate").args(args);
    Pty::spawn(command)
}

/// Waits for the review of the fixes two stray state dirs offer.
fn validate_review(pty: &mut Pty) {
    pty.expect("2 warnings.\n");
    pty.expect("  1) Remove oldgame's leftover state\n");
    pty.expect("  2) Remove retired's leftover state\n");
    pty.expect("Numbers skip those fixes, like 1 3 4.\n");
    pty.expect("Press Enter to fix them, or pick numbers. Ctrl+C to cancel.");
    pty.expect("Choice: ");
}

#[test]
fn validate_fixes_everything_on_enter() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let other = f.stray_state("retired");
    let mut pty = validate(&f, &[]);
    validate_review(&mut pty);
    pty.send("");
    pty.expect("Fixed 2 problems.");
    let (status, _) = pty.finish();
    assert_eq!(status.code(), Some(0));
    assert!(!state.exists());
    assert!(!other.exists());
}

#[test]
fn validate_skips_a_fix_picked_by_number() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let other = f.stray_state("retired");
    let mut pty = validate(&f, &[]);
    validate_review(&mut pty);
    pty.send("1");
    pty.expect("  1) Remove retired's leftover state\n");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Fixed 1 problem. 1 warning left.");
    let (status, _) = pty.finish();
    assert_eq!(status.code(), Some(0));
    assert!(state.exists());
    assert!(!other.exists());
}

#[test]
fn ctrl_c_at_the_validate_review_fixes_nothing() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let other = f.stray_state("retired");
    let mut pty = validate(&f, &[]);
    validate_review(&mut pty);
    pty.ctrl_c();
    pty.expect("Canceled. Nothing was fixed.");
    let (status, _) = pty.finish();
    assert_eq!(status.code(), Some(130));
    assert!(state.exists());
    assert!(other.exists());
}

#[test]
fn validate_json_never_asks_even_at_a_terminal() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let pty = validate(&f, &["--json"]);
    let (status, seen) = pty.finish();
    assert_eq!(status.code(), Some(0));
    assert!(seen.starts_with("{\"problems\":[{"), "{seen}");
    assert!(!seen.contains("Choice"), "{seen}");
    assert!(state.exists());
}

#[test]
fn validate_skips_every_fix_numbered_on_one_line() {
    let f = Fixture::new();
    let states = ["a", "b", "c", "d"].map(|name| f.stray_state(name));
    let mut pty = validate(&f, &[]);
    pty.expect("4 warnings.\n");
    pty.expect("  4) Remove d's leftover state\n");
    pty.expect("Choice: ");
    pty.send("1 3 4");
    pty.expect("  1) Remove b's leftover state\n");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Fixed 1 problem. 3 warnings left.");
    let (status, _) = pty.finish();
    assert_eq!(status.code(), Some(0));
    let left: Vec<bool> = states.iter().map(|state| state.exists()).collect();
    assert_eq!(left, [true, false, true, true]);
}

#[test]
fn a_bad_token_at_the_validate_review_asks_again_without_skipping() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let other = f.stray_state("retired");
    let mut pty = validate(&f, &[]);
    validate_review(&mut pty);
    pty.send("1 x");
    pty.expect("`1 x` is not one of the choices");
    pty.expect("Choice: ");
    pty.send("1 3");
    pty.expect("Pick numbers between 1 and 2");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Fixed 2 problems.");
    let (status, _) = pty.finish();
    assert_eq!(status.code(), Some(0));
    assert!(!state.exists());
    assert!(!other.exists());
}

const OFFER: &str = "Use Proton and Wine builds from Steam, Heroic, and Lutris too? [Y/n]: ";

impl Fixture {
    /// Guided `new` with HOME inside the fixture, where Steam's folder is.
    fn new_guided_at_home(&self, args: &[&str]) -> Pty {
        let mut command = self.wineo_at_home();
        command.arg("new").args(args);
        Pty::spawn(command)
    }

    /// The global config as written, or nothing when it was never written.
    fn global_text(&self) -> String {
        fs::read_to_string(self.config_dir().join("config.toml")).unwrap_or_default()
    }
}

/// Picks the gaming template from the menu, the way the guided flow offers it.
fn pick_gaming(pty: &mut Pty) {
    pick_wine(pty);
    pty.expect("Template [1]: ");
    pty.send("2");
}

// External-runner discovery is Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn picking_the_gaming_template_asks_once_and_the_runner_choice_sees_a_yes() {
    let f = Fixture::new();
    f.install_external_proton("steam", "GE-Proton11-3", "GE-Proton11-3");
    let mut pty = f.new_guided_at_home(&[]);
    pick_gaming(&mut pty);
    pty.expect(OFFER);
    pty.send("");
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    // Saved already, and the newest Proton is Steam's.
    assert!(f.global_text().contains("external_runners = true"));
    pty.expect("  runner    GE-Proton11-3 (Proton, Steam)");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Choice [1]: ");
    pty.send("3");
    pty.expect("Ready to create game:");
    pty.expect("  runner    GE-Proton11-3 (Proton, Steam)");
    pty.expect("Create it? [Y/n]: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert_eq!(output.matches("Use Proton and Wine builds").count(), 1);
}

#[test]
fn a_no_is_saved_and_leaves_other_launchers_builds_out() {
    let f = Fixture::new();
    f.install_external_proton("steam", "GE-Proton11-3", "GE-Proton11-3");
    // The template's DXVK and vkd3d-proton are there, so a plain wine works.
    f.install_build("dxvk", "dxvk-2.7", &["x64", "x32"]);
    f.install_build("vkd3d", "vkd3d-2.14", &["x64", "x86"]);
    let mut pty = f.new_guided_at_home(&[]);
    pick_gaming(&mut pty);
    pty.expect(OFFER);
    pty.send("n");
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("Settings for game:");
    pty.expect("Choice [1]: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(f.global_text().contains("external_runners = false"));
    assert!(!output.contains("GE-Proton11-3"), "{output}");
}

#[test]
fn the_question_is_not_asked_when_the_setting_is_already_there() {
    for setting in ["true", "false"] {
        let f = Fixture::new();
        let text = format!("external_runners = {setting}\n");
        f.global_config(&text);
        let mut pty = f.new_guided_at_home(&[]);
        pick_gaming(&mut pty);
        pty.expect("Install name: ");
        pty.ctrl_c();
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{output}");
        assert!(!output.contains("Use Proton and Wine builds"), "{output}");
        assert_eq!(f.global_text(), text);
    }
}

#[test]
fn a_template_tagged_game_asks_whatever_it_is_called() {
    let f = Fixture::new();
    f.write_template("arcade", "schema_version = 1\ntags = [\"game\"]\n");
    let mut pty = f.new_guided_at_home(&[]);
    pick_wine(&mut pty);
    // It sorts ahead of the built-in gaming template.
    pty.expect("  2) arcade");
    pty.expect("Template [1]: ");
    pty.send("2");
    pty.expect(OFFER);
    pty.send("n");
    pty.expect("Install name: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(f.global_text().contains("external_runners = false"));
}

#[test]
fn gaming_without_the_game_tag_does_not_ask() {
    let f = Fixture::new();
    f.write_template("gaming", "schema_version = 1\ngamemode = true\n");
    let mut pty = f.new_guided_at_home(&[]);
    pick_gaming(&mut pty);
    pty.expect("Install name: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");
    assert_eq!(f.global_text(), "");
}

#[test]
fn no_template_means_no_question() {
    let f = Fixture::new();
    let mut pty = f.new_guided_at_home(&[]);
    pick_wine(&mut pty);
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");
    assert_eq!(f.global_text(), "");
}

#[test]
fn a_flag_or_a_portable_folder_means_no_question() {
    let f = Fixture::new();
    let mut pty = f.new_guided_at_home(&["-t", "gaming"]);
    pty.expect("Install name: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");

    let portable = f.root.path().join("portable");
    let mut command = f.wineo_at_home();
    command.args(["--portable", portable.to_str().unwrap(), "new"]);
    let mut pty = Pty::spawn(command);
    pick_gaming(&mut pty);
    pty.expect("Install name: ");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");
    assert_eq!(f.global_text(), "");
    assert!(!portable.join("config/config.toml").exists());
}

#[test]
fn a_terminalless_run_never_asks_and_leaves_the_key_unset() {
    let f = Fixture::new();
    f.install_proton("GE-Proton9-20");
    let created = f.run_at_home(&["new", "-n", "app", "-t", "gaming"]);
    assert_success(&created);
    assert!(!stdout(&created).contains("Use Proton and Wine builds"));
    assert_eq!(f.global_text(), "");
}

#[test]
fn esc_at_the_question_goes_back_to_the_template_and_saves_nothing() {
    let f = Fixture::new();
    let mut pty = f.new_guided_at_home(&[]);
    pick_gaming(&mut pty);
    pty.expect(OFFER);
    pty.esc();
    pty.expect("Template [");
    assert_eq!(f.global_text(), "");
    // Picking it again asks again, since nothing was answered.
    pty.send("2");
    pty.expect(OFFER);
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(
        output.contains("Canceled. Nothing was created."),
        "{output}"
    );
    assert_eq!(f.global_text(), "");
}

/// A Heroic library whose game `a` runs on a build in Heroic's own folder,
/// where wineo's scan finds it too.
fn heroic_game_on_heroics_build(f: &Fixture) -> std::path::PathBuf {
    let prefix = f.root.path().join("heroic prefix");
    fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    f.install_external_wine("heroic-wine", "heroic-wine");
    let heroic = heroic_library(f, &prefix);
    let wine = f.external_dir("heroic-wine").join("heroic-wine/bin/wine");
    fs::write(
        heroic.join("GamesConfig/a.json"),
        format!(
            r#"{{"a":{{"wineVersion":{{"type":"wine","name":"heroic-wine","bin":"{}"}}}}}}"#,
            wine.display()
        ),
    )
    .unwrap();
    heroic
}

/// Guided Heroic import with no flag that answers a question, so the one-time
/// runner question is due.
fn heroic_import_at_home(f: &Fixture, heroic: &std::path::Path) -> Pty {
    let mut command = f.wineo_at_home();
    command.args(["import", "heroic", "--config-dir", heroic.to_str().unwrap()]);
    Pty::spawn(command)
}

fn pick_heroic_game_and_name(pty: &mut Pty) {
    pty.expect("Game: ");
    pty.send("1");
    pty.expect("Environment name [alpha]: ");
    pty.send("");
}

// External-runner discovery is Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn heroic_import_asks_before_the_runner_and_a_yes_uses_heroics_build_in_place() {
    let f = Fixture::new();
    let heroic = heroic_game_on_heroics_build(&f);
    let mut pty = heroic_import_at_home(&f, &heroic);
    pick_heroic_game_and_name(&mut pty);
    pty.expect(OFFER);
    pty.send("y");
    pty.expect("Mode [1]: ");
    pty.send("2");
    // No runner question, and the review says whose build it is.
    pty.expect("heroic-wine (Heroic)");
    pty.expect("Choice: ");
    assert!(f.global_text().contains("external_runners = true"));
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!output.contains("Runner ["), "{output}");
    assert!(!f.data_dir().join("runners/heroic-wine").exists());
}

#[test]
fn heroic_import_with_a_no_still_copies_the_runner() {
    let f = Fixture::new();
    let heroic = heroic_game_on_heroics_build(&f);
    let mut pty = heroic_import_at_home(&f, &heroic);
    pick_heroic_game_and_name(&mut pty);
    pty.expect(OFFER);
    pty.send("n");
    pty.expect("Runner [1]: ");
    assert!(f.global_text().contains("external_runners = false"));
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(
        output.contains("Copy Heroic runner heroic-wine"),
        "{output}"
    );
}

// External-runner discovery is Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn heroic_import_skips_the_question_when_answered_flagged_or_all() {
    // Already answered.
    let f = Fixture::new();
    f.global_config("external_runners = true\n");
    let heroic = heroic_game_on_heroics_build(&f);
    let mut pty = heroic_import_at_home(&f, &heroic);
    pick_heroic_game_and_name(&mut pty);
    pty.expect("Mode [1]: ");
    pty.send("2");
    pty.expect("heroic-wine (Heroic)");
    pty.expect("Choice: ");
    pty.ctrl_c();
    let (_, output) = pty.finish();
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");

    // Any flag that answers a question, not just the game or the name.
    for flag in [&["--adopt"][..], &["--arch", "win64"], &["--desktop"]] {
        let f = Fixture::new();
        let heroic = heroic_game_on_heroics_build(&f);
        let mut command = f.wineo_at_home();
        command.args(["import", "heroic", "--config-dir", heroic.to_str().unwrap()]);
        command.args(flag);
        let mut pty = Pty::spawn(command);
        pick_heroic_game_and_name(&mut pty);
        pty.expect("Runner [1]: ");
        pty.ctrl_c();
        let (_, output) = pty.finish();
        assert!(
            !output.contains("Use Proton and Wine builds"),
            "{flag:?}: {output}"
        );
        assert_eq!(f.global_text(), "", "{flag:?}");
    }

    // A flag that picks the game or the name.
    let f = Fixture::new();
    let heroic = heroic_game_on_heroics_build(&f);
    let mut command = f.wineo_at_home();
    command.args([
        "import",
        "heroic",
        "--config-dir",
        heroic.to_str().unwrap(),
        "--game",
        "a",
        "--name",
        "alpha",
    ]);
    let mut pty = Pty::spawn(command);
    pty.expect("Environment name [alpha]: ");
    pty.send("");
    pty.expect("Runner [1]: ");
    pty.ctrl_c();
    let (_, output) = pty.finish();
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");
    assert_eq!(f.global_text(), "");

    // Importing everything has nobody to ask.
    let f = Fixture::new();
    let heroic = heroic_game_on_heroics_build(&f);
    let mut command = f.wineo_at_home();
    command.args([
        "import",
        "heroic",
        "--config-dir",
        heroic.to_str().unwrap(),
        "--all",
        "--runner",
        "wine",
        "--adopt",
    ]);
    let mut pty = Pty::spawn(command);
    pty.expect("Create desktop entries for these games? [Y/n]: ");
    pty.send("");
    pty.expect("Import 2 games? [Y/n]: ");
    pty.send("n");
    let (_, output) = pty.finish();
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");
    assert_eq!(f.global_text(), "");
}

// External-runner discovery is Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn removing_a_launchers_build_at_a_terminal_refuses_before_any_prompt() {
    let f = Fixture::new();
    f.global_config("external_runners = true\n");
    f.install_external_proton("steam", "GE-Proton11-3", "GE-Proton11-3");
    let mut command = f.wineo_at_home();
    command.args(["runners", "remove", "GE-Proton11-3"]);
    let mut pty = Pty::spawn(command);
    pty.expect("error: GE-Proton11-3 belongs to Steam.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(!output.contains("[y/N]"), "{output}");
    assert!(
        f.external_dir("steam")
            .join("GE-Proton11-3/proton")
            .is_file()
    );
}

#[test]
fn esc_and_ctrl_c_at_the_heroic_question_cancel_the_import_and_save_nothing() {
    for esc in [true, false] {
        let f = Fixture::new();
        let heroic = heroic_game_on_heroics_build(&f);
        let mut pty = heroic_import_at_home(&f, &heroic);
        pick_heroic_game_and_name(&mut pty);
        pty.expect(OFFER);
        if esc {
            pty.esc();
        } else {
            pty.ctrl_c();
        }
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{output}");
        assert!(output.contains("Import canceled"), "{output}");
        assert_eq!(f.global_text(), "");
    }
}

#[test]
fn esc_at_the_first_new_question_cancels() {
    let f = Fixture::new();
    let mut pty = f.new_guided(&[]);
    pty.expect("What kind of environment?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(
        output.contains("Canceled. Nothing was created."),
        "{output}"
    );
}

#[test]
fn esc_at_the_first_setup_question_cancels_without_saving() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let mut pty = f.setup("app");
    pty.expect("What next?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(
        output.contains("Canceled. Unsaved changes were dropped."),
        "{output}"
    );
    assert_eq!(f.config("app"), before);
}

#[test]
fn setup_esc_after_add_back_to_the_menu_restores_first_question_cancel() {
    let f = Fixture::new();
    f.games("app", "");
    let before = f.config("app");
    let mut pty = f.setup("app");
    pty.expect("No targets yet.");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Add which, like 1 3: ");
    pty.esc();
    pty.expect("What next?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Choice [1]: ");
    pty.esc();
    pty.expect("Canceled. Unsaved changes were dropped.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert_eq!(f.config("app"), before);
}

#[test]
fn plain_import_prefix_escape_returns_to_the_source_menu() {
    let f = Fixture::new();
    let mut command = f.wineo();
    command.arg("import");
    let mut pty = Pty::spawn(command);
    pty.expect("Import from where?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Source [1]: ");
    pty.send("1");
    pty.expect("Existing prefix");
    pty.esc();
    pty.expect("Import from where?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Source [1]: ");
    pty.esc();
    pty.expect("Import canceled");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn plain_import_heroic_escape_returns_to_the_source_menu() {
    let f = Fixture::new();
    let prefix = f.root.path().join("heroic prefix");
    fs::create_dir_all(prefix.join("drive_c/Games")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n#arch=win64\n",
    )
    .unwrap();
    let heroic = heroic_library(&f, &prefix);
    let discoverable = f.root.path().join("config/heroic");
    fs::create_dir_all(discoverable.parent().unwrap()).unwrap();
    fs::rename(heroic, &discoverable).unwrap();

    let mut command = f.wineo_at_home();
    command.arg("import");
    let mut pty = Pty::spawn(command);
    pty.expect("Import from where?");
    pty.expect("Source [1]: ");
    pty.send("2");
    pty.expect("Which Heroic game?");
    pty.esc();
    pty.expect("Import from where?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.expect("Source [1]: ");
    pty.esc();
    pty.expect("Import canceled");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

fn steam_import_fixture(f: &Fixture) {
    let apps = f.root.path().join(".local/share/Steam/steamapps");
    fs::create_dir_all(&apps).unwrap();
    fs::write(
        apps.join("appmanifest_7.acf"),
        r#""AppState" { "appid" "7" "name" "Alpha" "StateFlags" "4" "SizeOnDisk" "1024" }"#,
    )
    .unwrap();
}

fn steam_import_guided(f: &Fixture) -> Pty {
    let mut command = f.wineo_at_home();
    command.args(["import", "steam"]);
    Pty::spawn(command)
}

#[test]
fn guided_steam_import_reviews_and_writes_the_chosen_name() {
    let f = Fixture::new();
    steam_import_fixture(&f);
    let mut pty = steam_import_guided(&f);
    pty.expect("Which Steam game?");
    pty.expect("Game: ");
    pty.send("1");
    pty.expect("Environment name [alpha]: ");
    pty.send("custom");
    pty.expect("Ready to import custom:");
    pty.expect("Esc to go back, Ctrl+C to cancel.");
    pty.expect("Import it? [Y/n]: ");
    pty.send("");
    pty.expect("Imported custom.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(0), "{output}");
    assert!(f.config("custom").contains("app_id = \"7\""));
}

#[test]
fn guided_steam_import_lists_owned_games_after_installed_ones() {
    let f = Fixture::new();
    steam_import_fixture(&f);
    let config = f.root.path().join(".local/share/Steam/config");
    fs::create_dir_all(&config).unwrap();
    fs::write(
        config.join("loginusers.vdf"),
        r#""users" { "76561197960265729" { "MostRecent" "1" } }"#,
    )
    .unwrap();
    let api = common::steam_api::SteamApi::start(vec![common::steam_api::owned(&[
        (9, "Zeta Game"),
        (7, "Alpha"),
    ])]);
    let mut command = f.wineo_at_home();
    command
        .env("WINEO_TEST_STEAM_API", &api.base)
        .env("WINEO_STEAM_KEY", "guided-key")
        .args(["import", "steam"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Which Steam game?");
    pty.expect("1) Alpha (7)");
    pty.expect("2) Zeta Game (9, not installed)");
    pty.expect("Game: ");
    pty.send("2");
    pty.expect("Environment name [zeta-game]: ");
    pty.send("");
    pty.expect("Ready to import zeta-game:");
    pty.expect("state     not installed");
    pty.expect("Import it? [Y/n]: ");
    pty.send("");
    pty.expect("Imported zeta-game.");
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(0), "{output}");
    assert!(!output.contains("guided-key"), "{output}");
    assert!(f.config("zeta-game").contains("title = \"Zeta Game\""));
}

#[test]
fn guided_steam_import_esc_walks_back_through_review_name_and_game() {
    let f = Fixture::new();
    steam_import_fixture(&f);
    let mut pty = steam_import_guided(&f);
    pty.expect("Game: ");
    pty.send("1");
    pty.expect("Environment name [alpha]: ");
    pty.send("");
    pty.expect("Import it? [Y/n]: ");
    pty.esc();
    pty.expect("Environment name [alpha]: ");
    pty.esc();
    pty.expect("Which Steam game?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    assert!(!f.config_dir().join("environments/alpha.toml").exists());
}

#[test]
fn plain_import_steam_escape_returns_to_the_source_menu() {
    let f = Fixture::new();
    steam_import_fixture(&f);
    let mut command = f.wineo_at_home();
    command.arg("import");
    let mut pty = Pty::spawn(command);
    pty.expect("  3) A Steam game");
    pty.expect("Source [1]: ");
    pty.send("3");
    pty.expect("Which Steam game?");
    pty.esc();
    pty.expect("Import from where?");
    pty.expect("Esc or Ctrl+C to cancel.");
    pty.esc();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
}

#[test]
fn guided_steam_import_no_or_ctrl_c_cancels_without_writing() {
    for ctrl_c in [false, true] {
        let f = Fixture::new();
        steam_import_fixture(&f);
        let mut pty = steam_import_guided(&f);
        pty.expect("Game: ");
        pty.send("1");
        pty.expect("Environment name [alpha]: ");
        pty.send("");
        pty.expect("Import it? [Y/n]: ");
        if ctrl_c {
            pty.ctrl_c();
        } else {
            pty.send("n");
        }
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(130), "{output}");
        assert!(!f.config_dir().join("environments/alpha.toml").exists());
    }
}

#[test]
fn bulk_steam_import_no_cancels_and_yes_imports() {
    for yes in [false, true] {
        let f = Fixture::new();
        steam_import_fixture(&f);
        let mut command = f.wineo_at_home();
        command.args(["import", "steam", "--all"]);
        let mut pty = Pty::spawn(command);
        pty.expect("Import 1 game? [Y/n]: ");
        pty.send(if yes { "y" } else { "n" });
        let (status, output) = pty.finish();
        assert_eq!(status.code(), Some(if yes { 0 } else { 130 }), "{output}");
        assert_eq!(f.config_dir().join("environments/alpha.toml").exists(), yes);
    }
}

/// On the macOS list, guided `new` asks for a CrossOver program or a Mac one,
/// offers only CrossOver's runners, no arch to change and no downloads, and
/// a folder that's already there is explained rather than adopted.
#[test]
fn guided_new_on_macos_offers_only_what_crossover_can_do() {
    let f = Fixture::new();
    let app = f.crossover_app();
    let taken = f.root.path().join("taken");
    fs::create_dir_all(&taken).unwrap();
    let mut command = f.wineo();
    command
        .env(CROSSOVER_SWITCH, &app)
        .env_remove("WINEO_TEST_LINUX_RUNNERS")
        .arg("new");
    if !cfg!(target_os = "macos") {
        command.env("WINEO_TEST_PLATFORM", "macos");
    }
    let mut pty = Pty::spawn(command);
    pty.expect("What kind of environment?");
    pty.expect("Windows program (CrossOver)");
    pty.expect("Native Mac program");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send(&taken.display().to_string());
    pty.expect("Settings for game:");
    pty.expect("already exists, and CrossOver makes each bottle in a new folder");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Which runner?");
    pty.expect("Runner");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    let card = &output[output.find("Settings for game:").unwrap()..];
    let card = &card[..card.find("Which runner?").unwrap()];
    assert!(card.contains("crossover"), "{card}");
    assert!(!card.contains("Use these"), "{card}");
    assert!(!card.contains("Change the arch"), "{card}");
    assert!(!card.contains("Download a runner"), "{card}");
    let offered = &output[output.rfind("Which runner?").unwrap()..];
    assert!(offered.contains("crossover-preview"), "{offered}");
    assert!(!offered.contains("the system wine"), "{offered}");
    assert!(!f.registered("game"));
}

/// On the macOS list the gaming template asks nothing about other
/// launchers' builds, lands on CrossOver instead of Proton, and makes a
/// bottle with nothing CrossOver can't use, so the game can start.
#[test]
fn guided_gaming_on_macos_makes_a_bottle_without_what_crossover_cant_use() {
    let f = Fixture::new();
    let app = f.crossover_app();
    // A Proton build a portable root brought along isn't the newest Proton
    // the template asks for here.
    f.install_proton("GE-Proton9-1");
    let mut command = f.wineo_at_home();
    command
        .env(CROSSOVER_SWITCH, &app)
        .env_remove("WINEO_TEST_LINUX_RUNNERS")
        .arg("new");
    if !cfg!(target_os = "macos") {
        command.env("WINEO_TEST_PLATFORM", "macos");
    }
    let mut pty = Pty::spawn(command);
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Template [1]: ");
    pty.send("2");
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("  template  gaming (");
    pty.expect("; without what CrossOver can't use)");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Choice [1]: ");
    pty.send("3");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Creating a CrossOver bottle in");
    pty.expect("Add a target later with");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    assert!(!output.contains("Use Proton and Wine builds"), "{output}");
    let config = f.config("game");
    assert!(config.contains("runner = \"crossover\""), "{config}");
    for key in ["gamemode", "dxvk", "vkd3d"] {
        assert!(!config.contains(key), "{key}: {config}");
    }
    assert!(config.contains("tags = [\"game\"]"), "{config}");
    assert!(!f.global_text().contains("external_runners"));
}

/// `wineo` on the macOS list, whatever OS runs the test.
fn on_macos(mut command: Command) -> Command {
    // Keeps the closed loopback ports from going through a proxy.
    for key in ["http_proxy", "https_proxy", "all_proxy"] {
        command.env_remove(key).env_remove(key.to_uppercase());
    }
    command.env("no_proxy", "*").env("NO_PROXY", "*");
    command.env_remove("WINEO_TEST_LINUX_RUNNERS");
    if !cfg!(target_os = "macos") {
        command.env("WINEO_TEST_PLATFORM", "macos");
    }
    command
}

/// Desktop entries are Linux-only, so on the macOS list a target added by
/// guided `new` or `setup` starts without one and isn't offered one, and the
/// new environment passes `validate`.
#[test]
fn guided_targets_on_macos_get_no_desktop_entry() {
    let f = Fixture::new();
    let exe = native_game(&f);
    let mut command = on_macos(f.wineo());
    command.arg("new");
    let mut pty = Pty::spawn(command);
    pty.expect("Choice: ");
    pty.send("2");
    pty.expect("Install name: ");
    pty.send("dusk");
    pty.expect("Executable, as a path or a name on PATH: ");
    pty.send(&format!("'{}'", exe.display()));
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Adding \"dusklight\":");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Save these changes?");
    pty.expect("Choice: ");
    pty.send("");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    let card = &output[output.find("Adding \"dusklight\":").unwrap()..];
    assert!(card.contains("  desktop      no"), "{card}");
    assert!(!card.contains("desktop entry"), "{card}");
    assert!(
        !f.config("dusk").contains("desktop"),
        "{}",
        f.config("dusk")
    );

    let other = f.root.path().join("games/other.sh");
    write_script(&other, "#!/bin/sh\nexit 0\n");
    let mut command = on_macos(f.wineo());
    command.args(["setup", "dusk"]);
    let mut pty = Pty::spawn(command);
    pty.expect("Choice [");
    pty.send("1");
    pty.expect("Executable, as a path or a name on PATH: ");
    pty.send(other.to_str().unwrap());
    pty.expect("Adding \"other\":");
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Choice [4]: ");
    pty.send("");
    pty.expect("Default: ");
    pty.send("1");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    let config = f.config("dusk");
    assert!(config.contains("[targets.other]"), "{config}");
    assert!(!config.contains("desktop"), "{config}");

    let validate = on_macos(f.wineo()).arg("validate").output().unwrap();
    assert!(
        validate.status.success(),
        "{}{}",
        stdout(&validate),
        stderr(&validate)
    );
}

/// On the macOS list a Wine prefix has no runner it can use, and a folder
/// wineo can't tell is offered only CrossOver, with no Proton download.
#[test]
fn guided_import_on_macos_offers_only_crossover_and_no_download() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.install_proton("GE-Proton9-1");
    let source = f.root.path().join("prefix");
    fs::create_dir_all(source.join("drive_c")).unwrap();
    fs::write(
        source.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    let walk = |source: &std::path::Path| {
        let mut command = on_macos(f.wineo_at_home());
        command
            .env(CROSSOVER_SWITCH, &app)
            .args(["import", "prefix"])
            .arg(source);
        let mut pty = Pty::spawn(command);
        pty.expect("Existing prefix [");
        pty.send("");
        pty.expect("Install name [");
        pty.send("");
        pty.expect("Game or software [1]: ");
        pty.send("");
        pty.expect("Mode [1]: ");
        pty.send("");
        pty.expect("Copy destination [");
        pty.send("");
        pty
    };
    let pty = walk(&source);
    let (status, output) = pty.finish();
    assert!(!status.success(), "{output}");
    assert!(
        output.contains("Only CrossOver runs Windows programs on macOS."),
        "{output}"
    );
    assert!(!output.contains("Which runner?"), "{output}");

    let unknown = f.root.path().join("unknown");
    fs::create_dir_all(unknown.join("drive_c")).unwrap();
    let mut pty = walk(&unknown);
    pty.expect("Which runner?");
    pty.expect("Runner");
    pty.ctrl_c();
    let (status, output) = pty.finish();
    assert_eq!(status.code(), Some(130), "{output}");
    let offered = &output[output.rfind("Which runner?").unwrap()..];
    assert!(offered.contains("crossover"), "{offered}");
    assert!(!offered.contains("GE-Proton"), "{offered}");
    assert!(!offered.contains(") wine"), "{offered}");
    assert!(!offered.contains("Download a Proton runner"), "{offered}");
    assert!(!f.registered("prefix") && !f.registered("unknown"));
}

/// A shared win32 default isn't something asked for in this run, so on
/// CrossOver it neither blocks the settings nor makes a win32 bottle.
#[test]
fn guided_new_on_crossover_ignores_a_shared_win32_default() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.global_config("[defaults]\narch = \"win32\"\n");
    let mut command = on_macos(f.wineo_at_home());
    command.env(CROSSOVER_SWITCH, &app).arg("new");
    let mut pty = Pty::spawn(command);
    pty.expect("Choice: ");
    pty.send("");
    pty.expect("Template [1]: ");
    pty.send("1");
    pty.expect("Install name: ");
    pty.send("game");
    pty.expect("Prefix location [");
    pty.send("");
    pty.expect("Settings for game:");
    pty.expect("Use these");
    pty.expect("Choice [1]: ");
    pty.send("1");
    pty.expect("Choice [1]: ");
    pty.send("3");
    pty.expect("Create it? [Y/n]: ");
    pty.send("");
    pty.expect("Add a target later with");
    let (status, output) = pty.finish();
    assert!(status.success(), "{output}");
    let config = f.config("game");
    assert!(config.contains("runner = \"crossover\""), "{config}");
    assert!(config.contains("arch = \"win64\""), "{config}");
}

/// A GOG or Epic game from a portable root made on Linux says what it is
/// before `setup` looks at its missing prefix or offers to build it.
#[test]
fn setup_on_macos_refuses_a_store_game_before_its_prefix() {
    let f = Fixture::new();
    let missing = f.root.path().join("missing");
    let dir = f.config_dir().join("environments");
    fs::create_dir_all(&dir).unwrap();
    for (name, id, runner) in [
        ("gog", "gog_id = \"1094900106\"", "wine"),
        ("epic", "epic_id = \"Fortnite\"", "GE-Proton9-1"),
    ] {
        fs::write(
            dir.join(format!("{name}.toml")),
            format!(
                "{id}\nprefix = \"{}\"\nrunner = \"{runner}\"\narch = \"win64\"\n",
                missing.display()
            ),
        )
        .unwrap();
        let mut command = on_macos(f.wineo_at_home());
        command.args(["setup", name]);
        let (status, output) = Pty::spawn(command).finish();
        assert!(!status.success(), "{output}");
        assert!(
            output.contains("Not available on macOS."),
            "{name}: {output}"
        );
        assert!(!output.contains("Build"), "{name}: {output}");
    }
    assert!(!missing.exists());
    // A Steam game says what it is before setup says it has no targets.
    fs::write(
        dir.join("civ.toml"),
        "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"289070\"\n",
    )
    .unwrap();
    let mut command = on_macos(f.wineo_at_home());
    command.args(["setup", "civ"]);
    let (status, output) = Pty::spawn(command).finish();
    assert!(!status.success(), "{output}");
    assert!(output.contains("Not available on macOS."), "civ: {output}");
}
