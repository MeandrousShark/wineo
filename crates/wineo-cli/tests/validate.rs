//! `wineo validate` without a terminal: the report, `--fix`, and `--json`.

use crate::common;

use std::fs;
use std::path::PathBuf;

use common::*;
use wineo_core::operation::{Locks, Operation};

fn art_toml(f: &Fixture, name: &str) -> PathBuf {
    f.data_dir().join("art").join(name).join("art.toml")
}

/// An `art.toml` recording an icon whose file is gone.
fn missing_icon(f: &Fixture, name: &str) {
    let path = art_toml(f, name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        "# picked by hand\nschema_version = 1\n\n[icon]\nfile = \"icon.png\"\nmanual = \"cover.png\"\n",
    )
    .unwrap();
}

fn user_configs(f: &Fixture) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    for dir in ["environments", "templates"] {
        for entry in fs::read_dir(f.config_dir().join(dir)).into_iter().flatten() {
            let path = entry.unwrap().path();
            files.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    let global = f.config_dir().join("config.toml");
    if let Ok(bytes) = fs::read(&global) {
        files.push((global, bytes));
    }
    files.sort();
    files
}

#[test]
fn a_clean_setup_prints_one_line() {
    let f = Fixture::new();
    f.environment("hades", "[targets.game]\nexe = \"notepad\"\n");
    f.environment("halo", "");
    let output = f.run(&["validate"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "No problems in 2 environments.\n");

    let output = f.run(&["validate", "hades"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "No problems in hades.\n");
}

#[test]
fn missing_launch_tools_and_unsupported_wayland_have_stable_error_codes() {
    let f = Fixture::new();
    f.install_runner("old-wine");
    f.environment_with_runner(
        "game",
        "old-wine",
        "wayland = true\nmangohud = true\n[gamescope]\n[targets.game]\nexe = 'game'\n",
    );
    let output = f.run_sandboxed(&["validate", "game", "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let problems = json["problems"].as_array().unwrap();
    for code in [
        "gamescope_missing",
        "mangohud_missing",
        "wayland_unsupported",
    ] {
        let problem = problems
            .iter()
            .find(|p| p["code"] == code)
            .unwrap_or_else(|| panic!("{code}: {json}"));
        assert_eq!(problem["level"], "error");
        assert_eq!(problem["area"], "target");
    }
    assert!(
        problems.iter().any(|p| p["code"] == "mangohud_missing"
            && p["message"].as_str().unwrap().contains("mangoapp"))
    );

    f.environment_with_runner(
        "game",
        "old-wine",
        "mangohud = true\n[targets.game]\nexe = 'game'\n",
    );
    let output = f.run_sandboxed(&["validate", "game", "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(json["problems"].as_array().unwrap().iter().any(|p| {
        p["code"] == "mangohud_missing"
            && p["message"]
                .as_str()
                .unwrap()
                .contains("mangohud was not found")
    }));
}

#[test]
fn nested_prefixes_have_a_stable_error_code() {
    let f = Fixture::new();
    f.environment("outer", "");
    f.environment("inner", "");
    let outer = f.root.path().join("prefixes/outer");
    let config = f.config_dir().join("environments/inner.toml");
    fs::write(
        config,
        format!(
            "prefix = \"{}\"\nrunner = \"wine\"\narch = \"win64\"\n",
            outer.join("drive_c/inner").display()
        ),
    )
    .unwrap();
    let before = user_configs(&f);
    let output = f.run(&["validate", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let found: Vec<&serde_json::Value> = json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["code"] == "prefix_nested")
        .collect();
    assert_eq!(found.len(), 1, "{json}");
    assert_eq!(found[0]["level"], "error");
    assert_eq!(found[0]["area"], "wine");
    assert_eq!(found[0]["environment"], "inner");
    assert_eq!(found[0]["fix"], serde_json::Value::Null);
    assert_eq!(
        found[0]["message"],
        "inner's prefix is inside outer's prefix. Move one of them first."
    );

    // Asking about the outer environment still files the pair under the inner.
    let output = f.run(&["validate", "outer", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let found: Vec<&serde_json::Value> = json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["code"] == "prefix_nested")
        .collect();
    assert_eq!(found.len(), 1, "{json}");
    assert_eq!(found[0]["environment"], "inner");

    let output = f.run(&["validate", "outer"]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert_eq!(text.lines().next(), Some("inner"), "{text}");
    assert!(
        text.contains("inner's prefix is inside outer's prefix. Move one of them first."),
        "{text}"
    );

    // Report-only, so --fix leaves the configs alone.
    f.run(&["validate", "--fix"]);
    assert_eq!(user_configs(&f), before);
}

#[test]
fn verbose_lists_what_was_checked() {
    let f = Fixture::new();
    f.environment("hades", "");
    f.write_template("mine", "gamemode = true\n");
    let output = f.run(&["validate", "-v"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("config.toml  ok\n"), "{text}");
    assert!(text.contains("templates/mine.toml  ok\n"), "{text}");
    assert!(
        text.ends_with("hades  ok\nNo problems in 1 environment.\n"),
        "{text}"
    );
}

#[test]
fn errors_exit_1() {
    let f = Fixture::new();
    f.environment("hades", "[targets.game]\nexe = \"/nonexistent/game\"\n");
    let output = f.run(&["validate"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "hades\n  error    target game: /nonexistent/game not found\n\n1 error.\n"
    );
}

#[test]
fn warnings_alone_exit_0_and_nothing_is_fixed_without_a_terminal() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let output = f.run(&["validate"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.starts_with("oldgame\n  warning  state dir "), "{text}");
    assert!(text.ends_with("\n\n1 warning.\n"), "{text}");
    assert!(state.exists());
}

#[test]
fn fix_applies_everything_without_a_terminal_and_leaves_user_configs_alone() {
    let f = Fixture::new();
    f.global_config("# mine\nstop_timeout = 5 # seconds\n");
    f.write_template("mine", "# notes\ngamemode = false\n");
    f.environment(
        "hades",
        "# by hand\n[targets.game]\nexe = \"notepad\"   # spacing\n",
    );
    missing_icon(&f, "hades");
    let state = f.stray_state("oldgame");
    let entry = f.stray_entry("oldgame");
    let before = user_configs(&f);

    let output = f.run(&["validate", "--fix"]);
    assert_success(&output);
    // Stray desktop entries are Linux-only.
    let ending = if cfg!(target_os = "linux") {
        "\n3 warnings.\nFixed 3 problems.\n"
    } else {
        "\n2 warnings.\nFixed 2 problems.\n"
    };
    assert!(stdout(&output).ends_with(ending), "{}", stdout(&output));
    assert!(!state.exists());
    assert_eq!(entry.exists(), !cfg!(target_os = "linux"));
    assert_eq!(
        fs::read_to_string(art_toml(&f, "hades")).unwrap(),
        "# picked by hand\nschema_version = 1\n"
    );
    assert_eq!(user_configs(&f), before);
    assert_eq!(
        stdout(&f.run(&["validate"])),
        "No problems in 1 environment.\n"
    );
}

#[test]
fn errors_left_after_fixing_still_exit_1() {
    let f = Fixture::new();
    f.environment("hades", "[targets.game]\nexe = \"/nonexistent/game\"\n");
    f.stray_state("oldgame");
    let output = f.run(&["validate", "--fix"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).ends_with("Fixed 1 problem. 1 error left.\n"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_fix_for_a_busy_environment_fails_the_rest_go_on_and_it_exits_1() {
    let f = Fixture::new();
    let state = f.stray_state("oldgame");
    let other = f.stray_state("retired");
    let _busy = Locks::new(&f.paths())
        .acquire(Operation::Snapshot, "oldgame", &[])
        .unwrap();

    let output = f.run(&["validate", "--fix"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(
            "error: Remove oldgame's leftover state failed: environment `oldgame` is busy: a snapshot operation is running"
        ),
        "{}",
        stderr(&output)
    );
    assert!(
        stdout(&output).ends_with("Fixed 1 problem. 1 warning left.\n"),
        "{}",
        stdout(&output)
    );
    assert!(state.exists());
    assert!(!other.exists());
}

#[test]
fn json_reports_without_asking_and_fix_lists_what_it_fixed() {
    let f = Fixture::new();
    f.environment("hades", "[targets.game]\nexe = \"/nonexistent/game\"\n");
    missing_icon(&f, "hades");
    let before = fs::read(art_toml(&f, "hades")).unwrap();

    let output = f.run(&["validate", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "problems": [
                {
                    "environment": "hades",
                    "area": "target",
                    "level": "error",
                    "code": "exe_missing",
                    "message": "target game: /nonexistent/game not found",
                    "fix": null,
                },
                {
                    "environment": "hades",
                    "area": "art",
                    "level": "warning",
                    "code": "art_file_missing",
                    "message": "art: icon.png is recorded but missing",
                    "fix": "Drop hades's missing icon record",
                },
            ],
            "fixed": [],
            "errors": [],
            "notes": [],
        })
    );
    assert_eq!(fs::read(art_toml(&f, "hades")).unwrap(), before);

    let output = f.run(&["validate", "--json", "--fix"]);
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json["fixed"],
        serde_json::json!(["Drop hades's missing icon record"])
    );
    assert_eq!(json["problems"].as_array().unwrap().len(), 1);
    assert_eq!(json["problems"][0]["code"], "exe_missing");
    assert_eq!(json["notes"], serde_json::json!([]));
}

#[test]
fn json_for_a_clean_setup_exits_0() {
    let f = Fixture::new();
    f.environment("hades", "");
    let output = f.run(&["validate", "--json"]);
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        "{\"problems\":[],\"fixed\":[],\"errors\":[],\"notes\":[]}\n"
    );
}

#[test]
fn a_name_checks_only_that_environment() {
    let f = Fixture::new();
    f.global_config("stop_timeuot = 3\n");
    f.environment("hades", "");
    f.environment("halo", "[targets.game]\nexe = \"/nonexistent/game\"\n");
    f.stray_state("oldgame");
    let output = f.run(&["validate", "hades"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "No problems in hades.\n");

    let output = f.run(&["validate", "nope"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("environment `nope` does not exist"));
}

#[test]
fn portable_mode_checks_only_the_portable_folder() {
    let f = Fixture::new();
    f.environment("hades", "[targets.game]\nexe = \"/nonexistent/game\"\n");
    let usb = f.root.path().join("usb");
    let config = usb.join("config/environments/game.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        "prefix = 'prefixes/game'\nrunner = 'wine'\narch = 'win64'\n[targets.game]\nexe = 'notepad'\ndesktop = true\n",
    )
    .unwrap();
    let output = f.run(&["--portable", usb.to_str().unwrap(), "validate"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.starts_with("game\n"), "{text}");
    assert!(!text.contains("hades"), "{text}");
    assert!(
        text.contains("portable environments never get desktop entries"),
        "{text}"
    );
}

#[test]
fn json_fix_lists_failed_fixes_under_errors_and_exits_1() {
    let f = Fixture::new();
    f.stray_state("oldgame");
    let other = f.stray_state("retired");
    let _busy = Locks::new(&f.paths())
        .acquire(Operation::Snapshot, "oldgame", &[])
        .unwrap();
    let output = f.run(&["validate", "--json", "--fix"]);
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json["fixed"],
        serde_json::json!(["Remove retired's leftover state"])
    );
    assert_eq!(
        json["errors"],
        serde_json::json!([{
            "fix": "Remove oldgame's leftover state",
            "message": "environment `oldgame` is busy: a snapshot operation is running",
        }])
    );
    assert_eq!(json["problems"][0]["code"], "state_dir_stray");
    assert!(!other.exists());
}

#[test]
fn a_stray_stats_log_is_reported_and_removed_by_fix() {
    let f = Fixture::new();
    f.write_stats_log(
        "oldgame",
        "{\"target\":\"x\",\"started_at\":\"2026-01-01T00:00:00Z\",\"ended_at\":\"2026-01-01T00:00:01Z\",\"seconds\":1,\"end\":\"exited\"}\n",
    );
    let output = f.run(&["validate", "--json"]);
    assert_success(&output);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["problems"][0]["code"], "stats_stray");
    assert_eq!(json["problems"][0]["area"], "runtime");
    assert_eq!(
        json["problems"][0]["fix"],
        "Remove oldgame's leftover play stats"
    );

    let fixed = f.run(&["validate", "--json", "--fix"]);
    assert_success(&fixed);
    assert!(!f.stats_log("oldgame").exists());
}

#[test]
fn batch_fix_leaves_a_well_formed_restore_marker_in_place() {
    use std::os::unix::fs::MetadataExt;

    let f = Fixture::new();
    f.environment("game", "");
    let paths = f.paths();
    let config = f.created_config("game");
    let environment = wineo_core::environment::Environment::load(&paths, "game").unwrap();
    let prefix = environment.prefix(&paths).unwrap();
    fs::create_dir_all(&prefix).unwrap();
    let metadata = fs::metadata(&prefix).unwrap();
    let staging = tempfile::Builder::new()
        .prefix(".wineo-restore-")
        .tempdir_in(prefix.parent().unwrap())
        .unwrap();
    let marker = paths.restore_marker("game");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    let contents = serde_json::to_vec(&serde_json::json!({
        "version": 1,
        "environment": "game",
        "prefix": prefix,
        "staging": staging.path(),
        "old_directory": { "device": metadata.dev(), "inode": metadata.ino() },
        "old_fingerprint": { "hash": 0, "entries": 1 },
        "old_config": config,
    }))
    .unwrap();
    fs::write(&marker, &contents).unwrap();
    for json in [false, true] {
        let args = if json {
            vec!["validate", "--fix", "--json"]
        } else {
            vec!["validate", "--fix"]
        };
        let output = f.run(&args);
        assert_eq!(output.status.code(), Some(1));
        if json {
            let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["fixed"], serde_json::json!([]));
            assert_eq!(result["errors"], serde_json::json!([]));
            assert_eq!(
                result["problems"][0]["code"],
                "snapshot_restore_interrupted"
            );
            assert_eq!(
                result["problems"][0]["fix"],
                "Roll back game's interrupted snapshot restore"
            );
        } else {
            assert!(stdout(&output).contains("wineo snapshot recover game"));
        }
        assert_eq!(fs::read(&marker).unwrap(), contents);
        assert_eq!(f.created_config("game"), config);
        assert!(prefix.exists());
        assert!(staging.path().exists());
    }
}

#[test]
fn fix_repairs_an_unreadable_library_and_prints_what_came_back() {
    let f = Fixture::new();
    f.environment("hades", "");
    let library = f.config_dir().join("library.toml");
    let broken = "[environments.hades]\nfavorite = true\n\n[environments.hades]\nfavorite true\n";
    fs::write(&library, broken).unwrap();

    let output = f.run(&["validate"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("error    library.toml can't be read (line 5: "),
        "{}",
        stdout(&output)
    );
    assert_eq!(fs::read_to_string(&library).unwrap(), broken);

    let output = f.run(&["validate", "--fix"]);
    assert_success(&output);
    let text = stdout(&output);
    let (_, repaired) = text
        .split_once("1 error.\n")
        .unwrap_or_else(|| panic!("{text}"));
    let backup = repaired
        .strip_prefix(
            "Recovered the one recognized entry. Some data could not be recovered.\nOriginal saved as ",
        )
        .and_then(|rest| rest.strip_suffix(".\nFixed 1 problem.\n"))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(backup.starts_with("library.toml.broken-"), "{backup}");
    assert_eq!(
        fs::read_to_string(f.config_dir().join(backup)).unwrap(),
        broken
    );
    assert_eq!(
        fs::read_to_string(&library).unwrap(),
        "schema_version = 1\n\n[environments.hades]\nfavorite = true\n"
    );
    assert_eq!(
        stdout(&f.run(&["validate"])),
        "No problems in 1 environment.\n"
    );
}

#[test]
fn json_fix_repairs_the_library_and_puts_the_report_in_notes() {
    let f = Fixture::new();
    f.environment("hades", "");
    fs::write(
        f.config_dir().join("library.toml"),
        "[environments.hades]\nfavorite true\n",
    )
    .unwrap();

    let output = f.run(&["validate", "--json", "--fix"]);
    assert_success(&output);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json["fixed"],
        serde_json::json!(["Repair library.toml, keeping a copy of the original"])
    );
    assert_eq!(json["problems"], serde_json::json!([]));
    let notes = json["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1, "{json}");
    let note = notes[0].as_str().unwrap();
    assert!(
        note.starts_with("Recovered the one recognized entry. Some data could not be recovered.\nOriginal saved as library.toml.broken-"),
        "{note}"
    );
    assert!(note.ends_with('.'), "{note}");
    assert!(
        stdout(&output).starts_with("{\"problems\""),
        "{}",
        stdout(&output)
    );
}

#[test]
fn library_wide_problems_are_listed_under_library_toml_after_the_global_config() {
    let f = Fixture::new();
    f.global_config("bogus_key = 1\n");
    f.environment("hades", "");
    let library = f.config_dir().join("library.toml");
    fs::write(&library, "[environments.hades]\nfavorite true\n").unwrap();

    let output = f.run(&["validate"]);
    let text = stdout(&output);
    let global = format!("{}\n  error", f.shown(&f.config_dir().join("config.toml")));
    let heading = format!(
        "{}\n  error    library.toml can't be read (line 2: key with no value, expected `=`)\n",
        f.shown(&library)
    );
    let global = text.find(&global).unwrap_or_else(|| panic!("{text}"));
    let heading = text.find(&heading).unwrap_or_else(|| panic!("{text}"));
    assert!(global < heading, "{text}");
    assert!(text.ends_with("\n\n2 errors.\n"), "{text}");
}

#[test]
fn a_view_warning_is_under_library_toml_and_an_entry_warning_under_its_environment() {
    let f = Fixture::new();
    f.environment("hades", "");
    let library = f.config_dir().join("library.toml");
    fs::write(
        &library,
        "schema_version = 1\n[view]\nfuture_view = \"grid\"\n[environments.hades]\nfavorite = \"yes\"\n",
    )
    .unwrap();

    let output = f.run(&["validate"]);
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        format!(
            "{}\n  warning  library.toml: view.future_view: unknown key, ignored\nhades\n  warning  library.toml: environments.hades.favorite: expected true or false, found \"yes\"\n\n2 warnings.\n",
            f.shown(&library)
        )
    );
}

/// A prefix in the default folder that no environment uses.
fn leftover(f: &Fixture, name: &str) -> PathBuf {
    let prefix = f.paths().default_prefix_root().join(name);
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    prefix
}

/// A path as a command has it. On a Mac wineo's own folder has a space.
fn typed(shown: &str) -> String {
    shown.replace(' ', "\\ ")
}

#[test]
fn a_prefix_no_environment_uses_is_listed_with_its_commands_and_never_fixed() {
    let f = Fixture::new();
    f.environment("hades", "");
    let prefix = leftover(&f, "old-game");
    let shown = f.shown(&prefix);
    let typed = typed(&shown);
    let output = f.run(&["validate", "--fix"]);
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        format!(
            "{}\n  warning  no environment here uses the prefix {shown}\n\
             \x20          Use it again: wineo import prefix {typed} -n old-game --adopt\n\
             \x20          Move it to the trash: wineo rm --leftover old-game\n\n\
             1 warning.\n",
            f.shown(prefix.parent().unwrap())
        )
    );
    assert!(prefix.join("system.reg").exists());
}

/// The forms validate prints for a name that looks like an option.
#[test]
fn a_name_that_starts_with_a_hyphen_is_taken_the_way_its_printed() {
    let f = Fixture::new();
    f.environment("hades", "");
    let prefix = leftover(&f, "-foo");
    let printed = stdout(&f.run(&["validate"]));
    assert!(printed.contains(" -n=-foo --adopt\n"), "{printed}");
    assert!(
        printed.contains("wineo rm --leftover -- -foo\n"),
        "{printed}"
    );
    assert_success(&f.run(&[
        "import",
        "prefix",
        prefix.to_str().unwrap(),
        "-n=-foo",
        "--adopt",
        "--arch",
        "win64",
        "--runner",
        "wine",
    ]));
    let config = f.paths().environment_config("-foo");
    assert!(config.exists());
    assert!(!f.run(&["rm", "-foo"]).status.success());
    assert!(config.exists());
    assert_success(&f.run(&["rm", "--", "-foo"]));
    assert!(!config.exists());
}

#[test]
fn json_has_a_prefix_no_environment_uses_and_a_skipped_look() {
    let f = Fixture::new();
    f.environment("hades", "");
    let shown = f.shown(&leftover(&f, "old-game"));
    let typed = typed(&shown);
    let problems = || -> Vec<serde_json::Value> {
        let output = f.run(&["validate", "--json"]);
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let problems = json["problems"].as_array().unwrap();
        let ours =
            |problem: &&serde_json::Value| problem["code"].as_str().unwrap().starts_with("prefix_");
        problems.iter().filter(ours).cloned().collect()
    };
    let found = problems();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["code"], "prefix_unowned");
    assert_eq!(found[0]["level"], "warning");
    assert_eq!(found[0]["area"], "wine");
    assert_eq!(
        found[0]["message"],
        format!(
            "no environment here uses the prefix {shown}\nUse it again: wineo import prefix {typed} -n old-game --adopt\nMove it to the trash: wineo rm --leftover old-game"
        )
    );

    let broken = f.config_dir().join("environments/bad.toml");
    fs::write(&broken, "[").unwrap();
    let found = problems();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["code"], "prefix_scan_skipped");
    assert_eq!(
        found[0]["message"],
        format!(
            "didn't look for prefixes no environment uses: {} can't be read, and it could name one",
            f.shown(&broken)
        )
    );
}

/// A real bind mount needs a mount namespace. Run with
/// `cargo test -p wineo-cli --test integration real_bind_mount -- --ignored`;
/// it needs `unshare` and unprivileged user namespaces, and skips without them.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn a_prefix_used_through_a_real_bind_mount_is_not_listed() {
    let Some(tools) = crate::snapshot::namespace_tools() else {
        return;
    };
    let f = Fixture::new();
    let prefix = leftover(&f, "old-game");
    let mounted = f.root.path().join("mounted");
    fs::create_dir(&mounted).unwrap();
    for (source, used) in [
        (prefix.as_path(), mounted.join("drive_c/x")),
        (prefix.parent().unwrap(), mounted.join("old-game/drive_c")),
    ] {
        let config = f.config_dir().join("environments/tool.toml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        let text = format!("kind = 'native'\n[env]\nX = '{}'\n", used.display());
        fs::write(config, text).unwrap();
        // With the prefix's name in it, a path that isn't there counts too.
        let unmounted = stdout(&f.run(&["validate"]));
        assert_eq!(
            unmounted.contains("no environment here uses"),
            source == prefix,
            "{unmounted}"
        );
        let output = crate::snapshot::wineo_with_bind_mount(
            &f,
            &tools,
            source,
            &mounted,
            &["validate", "--json"],
        );
        let text = stdout(&output);
        assert!(text.starts_with("{\"problems\""), "{text}");
        assert!(!text.contains("prefix_"), "{text}");
    }
}
