//! Core's own sentences in the terminal: in the language in effect on the
//! screen, and always English in `--json` and a run's log.

use std::fs;

use wineo_core::operation::{Locks, Operation};

use crate::common::pseudo::{self, pseudo};
use crate::common::{Fixture, assert_success, stderr, stdout, trash_id, wait_for, write_script};

/// `game` in the trash with a manifest nothing can parse.
fn unreadable() -> (Fixture, String) {
    let f = Fixture::new();
    f.environment("game", "");
    let removed = f.run(&["rm", "game"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    let manifest = f.paths().trash_dir().join(&id).join("manifest.toml");
    fs::write(manifest, "version = [\n").unwrap();
    (f, id)
}

const ENGWISH: &str = "en-x-engwish";

/// What core's Engwish catalog says for `id`.
fn engwish(id: &str, args: &[(&'static str, &'static str)]) -> String {
    pseudo::register();
    wineo_l10n::register(wineo_core::text::CATALOGS);
    let mut given = wineo_l10n::FluentArgs::new();
    for (name, value) in args {
        given.set(*name, *value);
    }
    wineo_l10n::message_in(wineo_l10n::find(ENGWISH).unwrap(), id, &given).unwrap()
}

/// What `args` prints in English, and in Engwish.
fn in_engwish(f: &Fixture, args: &[&str]) -> [std::process::Output; 2] {
    ["en-US", ENGWISH].map(|tag| {
        let mut command = f.wineo();
        command.env("WINEO_LANGUAGE", tag).args(args);
        command.output().unwrap()
    })
}

fn both(f: &Fixture, args: &[&str]) -> [String; 2] {
    [f.wineo(), pseudo(f)].map(|mut command| {
        let output = command.args(args).output().unwrap();
        format!("{}{}", stdout(&output), stderr(&output))
    })
}

#[test]
fn the_trash_is_worded_in_the_language_in_effect() {
    let (f, id) = unreadable();
    for (args, english) in [
        (&["restore", "a/b"][..], "invalid trash ID `a/b`"),
        (&["trash"], "manifest.toml can't be parsed"),
        (&["prune", &id, "--yes"], "its manifest can't be parsed"),
        (
            &["prune", "--all", "--yes"],
            "manifest.toml can't be parsed",
        ),
    ] {
        let [plain, worded] = both(&f, args);
        assert!(plain.contains(english), "{args:?}: {plain}");
        assert!(!worded.contains(english), "{args:?}: {worded}");
        assert!(worded.contains('['), "{args:?}: {worded}");
    }
}

#[test]
fn json_keeps_cores_english() {
    let (f, _) = unreadable();
    let [plain, worded] = both(&f, &["validate", "--json"]);
    assert!(plain.contains("can't be parsed"), "{plain}");
    assert_eq!(worded, plain);
}

#[test]
fn an_error_of_cores_speaks_engwish_on_the_screen_and_english_in_json() {
    let f = Fixture::new();
    let [plain, worded] = in_engwish(&f, &["start", "missing"]).map(|output| stderr(&output));
    let said = engwish("core-error-environment-unknown", &[("name", "missing")]);
    assert!(
        plain.contains("environment `missing` does not exist"),
        "{plain}"
    );
    assert!(worded.contains(&said), "{worded}");
    assert!(!worded.contains("environment"), "{worded}");

    // One that a report carries too.
    let (f, _) = unreadable();
    let reason = "manifest.toml can't be parsed";
    let args = [("file", "manifest.toml"), ("error", "ERROR")];
    let said = engwish("core-trash-manifest-invalid", &args);
    let said = said.split("ERROR").next().unwrap();
    let [plain, worded] =
        in_engwish(&f, &["trash"]).map(|output| stdout(&output) + &stderr(&output));
    assert!(plain.contains(reason), "{plain}");
    assert!(worded.contains(said), "{worded}");
    assert!(!worded.contains(reason), "{worded}");
    let [plain, worded] = in_engwish(&f, &["validate", "--json"]);
    assert!(stdout(&plain).contains(reason), "{}", stdout(&plain));
    assert_eq!(stdout(&worded), stdout(&plain));
    assert_eq!(worded.status.code(), plain.status.code());
}

/// `--json` of a fix, with its exit code, in English and in Engwish. `retired`
/// can always be fixed, and `oldgame` is there, and busy, when `fails`.
fn fixed_json(fails: bool) -> [(String, Option<i32>); 2] {
    ["en-US", ENGWISH].map(|tag| {
        let f = Fixture::new();
        f.stray_state("retired");
        let _busy = fails.then(|| {
            f.stray_state("oldgame");
            Locks::new(&f.paths())
                .acquire(Operation::Snapshot, "oldgame", &[])
                .unwrap()
        });
        let mut command = f.wineo();
        command
            .env("WINEO_LANGUAGE", tag)
            .args(["validate", "--json", "--fix"]);
        let output = command.output().unwrap();
        assert_eq!(stderr(&output), "");
        let root = f.root.path().display().to_string();
        (stdout(&output).replace(&root, "ROOT"), output.status.code())
    })
}

#[test]
fn json_that_succeeds_or_partly_fails_is_english_in_engwish() {
    let [plain, worded] = fixed_json(false);
    assert!(
        plain.0.contains("Remove retired's leftover state"),
        "{plain:?}"
    );
    assert_eq!(plain.1, Some(0));
    assert_eq!(worded, plain);

    let [plain, worded] = fixed_json(true);
    for part in [
        "Remove retired's leftover state",
        "environment `oldgame` is busy: a snapshot operation is running",
    ] {
        assert!(plain.0.contains(part), "{plain:?}");
    }
    assert_eq!(plain.1, Some(1));
    assert_eq!(worded, plain);
}

#[test]
fn a_runs_log_is_english_in_engwish() {
    let logs = ["en-US", ENGWISH].map(|tag| {
        let f = Fixture::new();
        let config = f.config_dir().join("environments/dusk.toml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(
            config,
            r#"kind = "native"

[targets.game]
exe = "/bin/sh"
args = ["-c", "echo hi"]

[hooks]
after = "exit 3"
"#,
        )
        .unwrap();
        let mut command = f.wineo();
        command.env("WINEO_LANGUAGE", tag).args(["start", "dusk"]);
        assert_success(&command.output().unwrap());
        // It's written after the run ends.
        wait_for("the hook's warning in the log", || {
            let log = f.log("dusk");
            log.contains("wineo: warning: ") && log.ends_with('\n')
        });
        f.log("dusk")
            .replace(&f.root.path().display().to_string(), "ROOT")
    });
    assert_eq!(logs[1], logs[0]);
}

#[test]
fn a_failed_launchs_log_is_english_in_engwish() {
    let [plain, worded] = ["en-US", ENGWISH].map(|tag| {
        let f = Fixture::new();
        let program = f.root.path().join("game.sh");
        write_script(&program, "#!/nonexistent\n");
        let config = f.config_dir().join("environments/dusk.toml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        let exe = program.display();
        fs::write(
            config,
            format!("kind = \"native\"\n[targets.game]\nexe = \"{exe}\"\n"),
        )
        .unwrap();
        let mut command = f.wineo();
        command.env("WINEO_LANGUAGE", tag).args(["start", "dusk"]);
        let started = command.output().unwrap();
        assert_eq!(started.status.code(), Some(1), "{}", stderr(&started));
        wait_for("the failure in the log", || f.log("dusk").ends_with('\n'));
        let root = f.root.path().display().to_string();
        [stderr(&started), f.log("dusk")].map(|text| text.replace(&root, "ROOT"))
    });
    assert!(
        plain[1].contains("error: failed to start ROOT/game.sh: "),
        "{}",
        plain[1]
    );
    assert_eq!(worded[1], plain[1]);
    // Only the screen's is in Engwish.
    assert_ne!(worded[0], plain[0]);
}

/// English (UK) holds only what differs, so what core says on a British
/// computer is that and American English together, and `--json` stays
/// American.
#[test]
fn a_british_computer_reads_cores_words_in_british_spelling() {
    let f = Fixture::new();
    let library = f.config_dir().join("library.toml");
    let broken = "[environments.game]\nhidden = true\nbroken = [\n";
    let british = |args: &[&str]| {
        fs::write(&library, broken).unwrap();
        let mut command = f.wineo();
        command
            .env_remove("WINEO_LANGUAGE")
            .env_remove("LANGUAGE")
            .env_remove("LC_MESSAGES")
            .env("LC_ALL", "en_GB.UTF-8")
            .args(args);
        let output = command.output().unwrap();
        assert_success(&output);
        stdout(&output)
    };
    f.environment("game", "");
    let said = british(&["validate", "--fix"]);
    assert!(
        said.contains("recognised entry") && said.contains("Original saved as"),
        "{said}"
    );
    let json = british(&["validate", "--fix", "--json"]);
    assert!(json.contains("recognized entry"), "{json}");
}

#[test]
fn an_engwish_error_and_success_end_in_a_face_instead_of_a_full_stop() {
    let f = Fixture::new();
    let worded = stderr(&in_engwish(&f, &["start", "nope"])[1]);
    assert_eq!(worded, "ewwor: enviwonment `nope` does not exist >.<\n");

    f.environment("game", "");
    let mut command = f.wineo();
    command
        .env("WINEO_LANGUAGE", ENGWISH)
        .args(["notes", "set", "game", "hello"]);
    let output = command.output().unwrap();
    assert_success(&output);
    assert_eq!(stdout(&output), "Kept the notes for game safe ^w^\n");
}
