//! What the macOS capability list refuses, and what it still lets a Linux
//! environment from a portable root do. Linux injects the list with
//! `WINEO_TEST_PLATFORM`; macOS runs on its own list, with the switch that
//! lets the fake Wine suite run there taken away.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

#[cfg(target_os = "linux")]
use common::steam::SteamFixture;
use common::*;

const NOT_ON_MACOS: &str = "Not available on macOS.";
const ONLY_CROSSOVER: &str = "Only CrossOver runs Windows programs on macOS.";

/// `wineo` on the macOS list, whatever OS runs the test.
fn on_macos(mut command: Command) -> Command {
    command.env_remove("WINEO_TEST_LINUX_RUNNERS");
    if !cfg!(target_os = "macos") {
        command.env("WINEO_TEST_PLATFORM", "macos");
    }
    command
}

/// `wineo` on the Linux list, for comparing, whatever OS runs the test.
fn on_linux(mut command: Command) -> Command {
    command.env("WINEO_TEST_PLATFORM", "linux");
    command
}

fn mac(f: &Fixture, args: &[&str]) -> Output {
    on_macos(f.wineo()).args(args).output().unwrap()
}

fn refused(output: &Output, message: &str, what: &str) {
    assert!(!output.status.success(), "{what}: {}", stdout(output));
    assert!(
        stderr(output).contains(message),
        "{what}: {}",
        stderr(output)
    );
}

fn script(f: &Fixture, name: &str, body: &str) -> PathBuf {
    let dir = f.root.path().join("games");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    write_script(&path, body);
    path
}

fn native(f: &Fixture, name: &str, text: &str) {
    let config = f.config_dir().join(format!("environments/{name}.toml"));
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, format!("kind = \"native\"\n{text}")).unwrap();
}

const MARKS: &str = "#!/bin/sh\necho \"ran $*\" >> \"$0.ran\"\n";

#[test]
fn linux_only_commands_are_refused_on_the_macos_list() {
    let f = Fixture::new();
    f.environment("game", "");
    for args in [
        &["winetricks", "game", "corefonts"][..],
        &["install", "game"],
        &["uninstall", "game"],
        &["update"],
        &["desktop"],
        &["runners", "download", "ge-proton"],
        &["runners", "update"],
        &["dxvk", "download"],
        &["vkd3d", "update"],
        &["download", "dxvk"],
        &["import", "steam"],
        &["import", "gog"],
        &["import", "epic"],
        &["import", "heroic"],
        &["import", "roms"],
        &["new", "-n", "other", "--native", "--exe", "sh", "--desktop"],
        &[
            "new",
            "-n",
            "other",
            "--native",
            "--exe",
            "sh",
            "-d",
            "--dry-run",
        ],
        &["snapshot", "create", "game", "before"],
        &["snapshot", "restore", "game", "before", "--yes"],
    ] {
        refused(&mac(&f, args), NOT_ON_MACOS, &args.join(" "));
    }
    // Saved snapshots can still be listed.
    assert_success(&mac(&f, &["snapshot", "list", "game"]));
    // The Linux list never says it, whatever else goes wrong. Only commands
    // that stay off the network are tried there.
    for args in [
        &["desktop"][..],
        &["import", "roms"],
        &["new", "-n", "other", "--native", "--exe", "sh", "--desktop"],
    ] {
        let linux = on_linux(f.wineo()).args(args).output().unwrap();
        assert!(
            !stderr(&linux).contains(NOT_ON_MACOS),
            "{args:?}: {}",
            stderr(&linux)
        );
    }
    fs::remove_file(f.config_dir().join("environments/other.toml")).ok();
    assert!(!f.config_dir().join("environments/other.toml").exists());
}

#[test]
fn a_windows_program_on_wine_or_proton_is_refused_and_nothing_runs() {
    let f = Fixture::new();
    let exe = script(&f, "game.exe", MARKS);
    let target = format!("[targets.game]\nexe = \"{}\"\n", exe.display());
    f.environment("wine", &target);
    f.install_proton("GE-Proton9-1");
    f.proton_environment("proton", "GE-Proton9-1", &target);
    for name in ["wine", "proton"] {
        for args in [
            &["start", name][..],
            &["run", name],
            &["exec", name, "--", "game.exe"],
        ] {
            refused(&mac(&f, args), ONLY_CROSSOVER, &args.join(" "));
        }
    }
    assert!(!exe.with_extension("exe.ran").exists());
    // Naming a Linux runner for a new environment is refused the same way.
    refused(
        &mac(&f, &["new", "-n", "fresh", "--runner", "wine"]),
        ONLY_CROSSOVER,
        "new --runner wine",
    );
    assert!(!f.config_dir().join("environments/fresh.toml").exists());
}

#[test]
fn a_native_environment_runs_and_ignores_global_defaults_on_macos() {
    let f = Fixture::new();
    let game = script(&f, "game.sh", MARKS);
    f.global_config("gamemode = true\nwayland = true\n");
    native(
        &f,
        "dusk",
        &format!("[targets.game]\nexe = \"{}\"\n", game.display()),
    );
    let ran = mac(&f, &["run", "dusk"]);
    assert_success(&ran);
    let marks = fs::read_to_string(format!("{}.ran", game.display())).unwrap();
    assert_eq!(marks, "ran \n");
    // gamemode came from the global default, and macOS left it out, while
    // the Linux list wraps the same launch in it.
    assert!(
        !stdout(&ran).contains("gamemoderun wrapped"),
        "{}",
        stdout(&ran)
    );
    let linux = on_linux(f.wineo()).args(["run", "dusk"]).output().unwrap();
    assert_success(&linux);
    assert!(
        stdout(&linux).contains("gamemoderun wrapped"),
        "{}",
        stdout(&linux)
    );
}

#[test]
fn what_an_environment_or_target_sets_is_refused_before_any_hook() {
    for setting in [
        "gamemode = true\n",
        "mangohud = true\n",
        "[gamescope]\nwidth = 1280\n",
        "[emulation]\nemulator = \"custom\"\nrom = \"/roms/a.sfc\"\n",
    ] {
        let f = Fixture::new();
        let game = script(&f, "game.sh", MARKS);
        let mark = f.root.path().join("before-ran");
        native(
            &f,
            "dusk",
            &format!(
                "{setting}\n[hooks]\nbefore = 'touch \"{}\"'\n\n[targets.game]\nexe = \"{}\"\n",
                mark.display(),
                game.display()
            ),
        );
        refused(&mac(&f, &["run", "dusk"]), NOT_ON_MACOS, setting);
        assert!(!mark.exists(), "{setting}: the before hook ran");
        assert!(!PathBuf::from(format!("{}.ran", game.display())).exists());
    }
    // A target's own setting too, while the environment's is off.
    let f = Fixture::new();
    let game = script(&f, "game.sh", MARKS);
    native(
        &f,
        "dusk",
        &format!(
            "gamemode = false\n\n[targets.game]\nexe = \"{}\"\ngamemode = true\n",
            game.display()
        ),
    );
    refused(&mac(&f, &["run", "dusk"]), NOT_ON_MACOS, "target gamemode");
}

/// A Steam, GOG, or Epic game from a portable root loads, and can be tagged,
/// noted, and removed, but not started.
#[test]
fn a_linux_environment_from_a_portable_root_loads_but_doesnt_start() {
    let f = Fixture::new();
    let game = script(&f, "game.sh", MARKS);
    let dir = f.config_dir().join("environments");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("civ.toml"),
        "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"289070\"\n",
    )
    .unwrap();
    native(
        &f,
        "rim",
        &format!(
            "gog_id = \"1094900106\"\n\n[targets.game]\nexe = \"{}\"\n",
            game.display()
        ),
    );
    for name in ["civ", "rim"] {
        refused(&mac(&f, &["start", name]), NOT_ON_MACOS, name);
        assert_success(&mac(&f, &["tag", "add", "old", name]));
        assert_success(&mac(&f, &["notes", "set", name, "from Linux"]));
        let listed = mac(&f, &["list"]);
        assert_success(&listed);
        assert!(stdout(&listed).contains(name), "{}", stdout(&listed));
    }
    // Saving another key leaves the ones macOS can't use as they were.
    let wine = Fixture::new();
    wine.environment(
        "game",
        "# mine\ngamemode = true\nwinetricks = [\"corefonts\"]\n",
    );
    let path = wine.config_dir().join("environments/game.toml");
    assert_success(&mac(&wine, &["set", "game", "title=Old game"]));
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# mine\ngamemode = true\nwinetricks = [\"corefonts\"]\n"),
        "{text}"
    );
    assert!(text.contains("title = \"Old game\""), "{text}");
    // Turning on what macOS can't do is refused; turning it off isn't.
    for setting in [
        "gamemode=true",
        "targets.game.mangohud=true",
        "gamescope.width=1280",
        "dxvk=latest",
        "winetricks=[\"d3dx9\"]",
    ] {
        refused(
            &mac(&wine, &["set", "game", setting]),
            NOT_ON_MACOS,
            setting,
        );
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_success(&mac(&wine, &["set", "game", "gamemode=false"]));
    assert_success(&mac(&wine, &["set", "game", "--unset", "winetricks"]));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("# mine\ngamemode = false\n"), "{text}");
    assert!(!text.contains("winetricks"), "{text}");
    let removed = mac(&wine, &["rm", "game"]);
    assert_success(&removed);
    assert!(!path.exists());
    let removed = mac(&f, &["rm", "civ"]);
    assert_success(&removed);
}

/// A lost Steam run is released on the macOS list without Steam being
/// looked for, by `status` and by `validate --fix`.
#[cfg(target_os = "linux")]
#[test]
fn a_lost_steam_run_is_released_on_the_macos_list() {
    for cleaner in [
        &["status", "civ"][..],
        &["validate", "civ", "--fix"],
        &["stop", "civ"],
    ] {
        let s = SteamFixture::new();
        s.config("");
        assert_success(&s.run(&["start", "civ"]));
        wait_for("the claim", || {
            let state = s.f.state("civ");
            state.contains("running_at = ") && !state.contains("phase = \"starting\"")
        });
        let supervisor = s.f.runtime("civ").holder_pid().unwrap().unwrap();
        let _ = rustix::process::kill_process(
            rustix::process::Pid::from_raw(supervisor as i32).unwrap(),
            rustix::process::Signal::KILL,
        );
        wait_for("the run lock to go", || {
            !s.f.runtime("civ").is_running().unwrap()
        });
        let cleaned = on_macos(s.wineo()).args(cleaner).output().unwrap();
        if cleaner[0] == "validate" {
            // Fixed, and the refusal is still reported, so it exits 1.
            assert_eq!(cleaned.status.code(), Some(1), "{}", stderr(&cleaned));
            assert!(
                stdout(&cleaned).contains("Steam: Not available on macOS."),
                "{}",
                stdout(&cleaned)
            );
        } else {
            assert_success(&cleaned);
        }
        if cleaner[0] == "stop" {
            assert!(
                stderr(&cleaned).contains("wineo lost track of civ's last run"),
                "{}",
                stderr(&cleaned)
            );
        }
        let state = s.f.state("civ");
        assert!(state.contains("status = \"stopped\""), "{state}");
        assert!(state.contains("lost = true"), "{state}");
        // Steam's game still runs, but macOS never looks for it.
        let shown = on_macos(s.wineo())
            .args(["status", "civ"])
            .output()
            .unwrap();
        assert_success(&shown);
        assert!(
            !stdout(&shown).contains("started from Steam"),
            "{}",
            stdout(&shown)
        );
        let linux = s.run(&["status", "civ"]);
        assert!(
            stdout(&linux).contains("started from Steam"),
            "{}",
            stdout(&linux)
        );
        assert_success(&s.run(&["stop", "civ"]));
    }
}

fn problems(output: &Output) -> Vec<(String, String, String)> {
    let json: serde_json::Value = serde_json::from_str(&stdout(output)).unwrap();
    json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| {
            (
                problem["code"].as_str().unwrap().to_owned(),
                problem["environment"].as_str().unwrap_or("").to_owned(),
                problem["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// `validate` names each refusal once, notes each global default macOS
/// ignores, and skips the checks that would look for Linux programs.
#[test]
fn validate_reports_the_refusals_and_the_ignored_defaults() {
    let f = Fixture::new();
    let game = script(&f, "game.sh", MARKS);
    f.global_config(
        "gamemode = true\nmangohud = false\nexternal_runners = true\n\n[defaults]\nrunner = \"GE-Proton9-1\"\n",
    );
    f.environment(
        "wine",
        &format!(
            "[targets.game]\nexe = \"{}\"\ngamemode = true\n",
            game.display()
        ),
    );
    let dir = f.config_dir().join("environments");
    fs::write(
        dir.join("civ.toml"),
        "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"289070\"\n",
    )
    .unwrap();
    native(
        &f,
        "snes",
        &format!(
            "[emulation]\nemulator = \"custom\"\nrom = \"/missing/a.sfc\"\n\n[targets.game]\nexe = \"{}\"\ndesktop = true\n",
            game.display()
        ),
    );
    let output = on_macos(f.wineo())
        .args(["validate", "--json"])
        .env("PATH", &f.sandbox)
        .output()
        .unwrap();
    let mut found = problems(&output);
    found.sort();
    let expected = [
        (
            "default_ignored",
            "",
            "external_runners is ignored on macOS.",
        ),
        (
            "default_ignored",
            "",
            "defaults.runner is ignored on macOS.",
        ),
        ("default_ignored", "", "gamemode is ignored on macOS."),
        ("runner_refused", "wine", ONLY_CROSSOVER),
        (
            "unavailable_on_macos",
            "civ",
            "Steam: Not available on macOS.",
        ),
        (
            "unavailable_on_macos",
            "snes",
            "emulators: Not available on macOS.",
        ),
        (
            "unavailable_on_macos",
            "snes",
            "desktop entries: Not available on macOS.",
        ),
        (
            "unavailable_on_macos",
            "wine",
            "gamemode: Not available on macOS.",
        ),
    ];
    let mut expected: Vec<_> = expected
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
    expected.sort();
    assert_eq!(found, expected, "{}", stdout(&output));

    // The Linux list has none of these, and checks for Linux programs again.
    let linux = on_linux(f.wineo())
        .args(["validate", "--json"])
        .env("PATH", &f.sandbox)
        .output()
        .unwrap();
    let codes: Vec<String> = problems(&linux).into_iter().map(|(c, _, _)| c).collect();
    for code in ["default_ignored", "runner_refused", "unavailable_on_macos"] {
        assert!(!codes.contains(&code.to_owned()), "{codes:?}");
    }
    assert!(codes.contains(&"gamemode_missing".to_owned()), "{codes:?}");
    assert!(
        codes.contains(&"emulated_rom_missing".to_owned()),
        "{codes:?}"
    );
}

/// `set` refuses only what it turns on: emulation like the rest, while
/// clearing one build a bottle can't use works with another still set.
#[test]
fn set_refuses_only_what_it_turns_on() {
    let f = Fixture::new();
    let app = f.crossover_app();
    f.environment_with_runner("game", "crossover", "");
    let path = f.config_dir().join("environments/game.toml");
    let text = fs::read_to_string(&path).unwrap() + "dxvk = \"a\"\nvkd3d = \"b\"\n";
    fs::write(&path, &text).unwrap();
    let set = |args: &[&str]| {
        on_macos(f.wineo())
            .env(CROSSOVER_SWITCH, &app)
            .arg("set")
            .args(args)
            .output()
            .unwrap()
    };
    refused(
        &set(&[
            "game",
            "emulation.emulator=custom",
            "emulation.rom=/roms/a.sfc",
        ]),
        NOT_ON_MACOS,
        "emulation",
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_success(&set(&["game", "--unset", "dxvk"]));
    let after = fs::read_to_string(&path).unwrap();
    assert!(!after.contains("dxvk"), "{after}");
    assert!(after.contains("vkd3d = \"b\""), "{after}");
    assert_success(&set(&["game", "--unset", "vkd3d"]));
    assert!(!fs::read_to_string(&path).unwrap().contains("vkd3d"));
}

/// An explicit `runner = "wine"` is noted even when, with no CrossOver
/// installed, the fallback is the same name, and a missing CrossOver isn't
/// pointed at downloads macOS refuses.
#[test]
fn validate_notes_an_explicit_wine_default_without_crossover() {
    let f = Fixture::new();
    f.global_config("[defaults]\nrunner = \"wine\"\n");
    f.environment_with_runner("game", "crossover", "");
    let output = on_macos(f.wineo())
        .env(
            CROSSOVER_SWITCH,
            f.root.path().join("missing/CrossOver.app"),
        )
        .args(["validate", "--json"])
        .output()
        .unwrap();
    let found = problems(&output);
    assert!(
        found.contains(&(
            "default_ignored".to_owned(),
            String::new(),
            "defaults.runner is ignored on macOS.".to_owned()
        )),
        "{found:?}"
    );
    let missing: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "runner_missing")
        .collect();
    assert_eq!(missing.len(), 1, "{found:?}");
    assert!(!missing[0].2.contains("runners download"), "{found:?}");

    // Without a file naming one, the fallback is nothing to note.
    f.global_config("");
    let output = on_macos(f.wineo())
        .env(
            CROSSOVER_SWITCH,
            f.root.path().join("missing/CrossOver.app"),
        )
        .args(["validate", "--json"])
        .output()
        .unwrap();
    let found = problems(&output);
    assert!(
        !found.iter().any(|(code, _, _)| code == "default_ignored"),
        "{found:?}"
    );
}

/// A bottle carrying a GOG or Epic game is refused for what it is before
/// anything runs in it, by `exec` as by `start`.
#[test]
fn exec_in_a_bottle_with_a_store_game_is_refused_for_its_kind() {
    for id in ["gog_id = \"1094900106\"\n", "epic_id = \"Fortnite\"\n"] {
        let f = Fixture::new();
        let app = f.crossover_app();
        let game = script(&f, "game.sh", MARKS);
        f.environment_with_runner("game", "crossover", "");
        let path = f.config_dir().join("environments/game.toml");
        let text = format!("{id}{}", fs::read_to_string(&path).unwrap());
        fs::write(&path, text).unwrap();
        let exec = on_macos(f.wineo())
            .env(CROSSOVER_SWITCH, &app)
            .args(["exec", "game", "--"])
            .arg(&game)
            .output()
            .unwrap();
        refused(&exec, NOT_ON_MACOS, id);
        assert!(!PathBuf::from(format!("{}.ran", game.display())).exists());
        // The bottle alone runs it.
        fs::write(&path, fs::read_to_string(&path).unwrap().replace(id, "")).unwrap();
        let exec = on_macos(f.wineo())
            .env(CROSSOVER_SWITCH, &app)
            .args(["exec", "game", "--"])
            .arg(&game)
            .output()
            .unwrap();
        assert_success(&exec);
    }
}

/// `restart` refuses a target setting macOS lacks before it stops the
/// running game, even when a before hook would otherwise come first.
#[test]
fn restart_refuses_before_it_stops_the_running_game() {
    let f = Fixture::new();
    let game = script(&f, "game.sh", "#!/bin/sh\nexec sleep 30\n");
    let mark = f.root.path().join("before-ran");
    native(
        &f,
        "dusk",
        &format!(
            "[hooks]\nbefore = 'touch \"{}\"'\n\n[targets.game]\nexe = \"{}\"\n\n[targets.wrapped]\nexe = \"{}\"\ngamemode = true\n",
            mark.display(),
            game.display(),
            game.display()
        ),
    );
    assert_success(&mac(&f, &["start", "dusk", "--target", "game"]));
    wait_for("the run", || f.runtime("dusk").is_running().unwrap());
    fs::remove_file(&mark).unwrap();
    refused(
        &mac(&f, &["restart", "dusk", "--target", "wrapped"]),
        NOT_ON_MACOS,
        "restart",
    );
    assert!(f.runtime("dusk").is_running().unwrap());
    assert!(!mark.exists(), "the before hook ran");
    assert_success(&mac(&f, &["stop", "dusk"]));
}
