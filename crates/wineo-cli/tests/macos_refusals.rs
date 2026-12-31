//! What the macOS capability list refuses, and what it still lets a Linux
//! environment from a portable root do. Linux injects the list with
//! `WINEO_TEST_PLATFORM`; macOS runs on its own list, with the switch that
//! lets the fake Wine suite run there taken away.

use crate::common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

#[cfg(target_os = "linux")]
use common::steam::SteamFixture;
use common::*;

const NOT_ON_MACOS: &str = "Not available on macOS.";
const ONLY_CROSSOVER: &str = "Only CrossOver runs Windows programs on macOS.";

/// `wineo` on the macOS list, whatever OS runs the test. Every release,
/// store, and Legendary download points at a closed port or a missing file,
/// so a refusal that's dropped fails here offline.
fn on_macos(mut command: Command) -> Command {
    no_proxy(&mut command);
    command
        .env_remove("WINEO_TEST_LINUX_RUNNERS")
        .env("WINEO_TEST_RELEASES_API", DEAD)
        .env("WINEO_TEST_GOG_API", DEAD)
        .env("WINEO_TEST_STEAM_API", DEAD)
        .env("WINEO_TEST_LEGENDARY_FILE", "/nonexistent/legendary");
    if !cfg!(target_os = "macos") {
        command.env("WINEO_TEST_PLATFORM", "macos");
    }
    command
}

/// `wineo` on the Linux list, for comparing, whatever OS runs the test.
fn on_linux(mut command: Command) -> Command {
    no_proxy(&mut command);
    command.env("WINEO_TEST_PLATFORM", "linux");
    command
}

/// Keeps the closed loopback ports from going through a proxy the harness
/// may have exported.
fn no_proxy(command: &mut Command) {
    for key in ["http_proxy", "https_proxy", "all_proxy"] {
        command.env_remove(key).env_remove(key.to_uppercase());
    }
    command.env("no_proxy", "*").env("NO_PROXY", "*");
}

const DEAD: &str = "http://127.0.0.1:9";

/// `on_macos` with HOME inside the fixture.
fn mac(f: &Fixture, args: &[&str]) -> Output {
    on_macos(f.wineo_at_home()).args(args).output().unwrap()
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
    let mut missed = Vec::new();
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
        // Every command is tried, so a dropped refusal shows what it reached.
        let output = mac(&f, args);
        if output.status.success() || !stderr(&output).contains(NOT_ON_MACOS) {
            missed.push(format!("{}: {}", args.join(" "), stderr(&output)));
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
    // Saved snapshots can still be listed.
    assert_success(&mac(&f, &["snapshot", "list", "game"]));
    // The Linux list never says it, whatever else goes wrong. Only commands
    // that stay off the network are tried there.
    for args in [
        &["desktop"][..],
        &["import", "roms"],
        &["new", "-n", "other", "--native", "--exe", "sh", "--desktop"],
    ] {
        let linux = on_linux(f.wineo_at_home()).args(args).output().unwrap();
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
    let linux = on_linux(f.wineo_at_home())
        .args(["run", "dusk"])
        .output()
        .unwrap();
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
        "[emulation]\nemulator = \"dolphin\"\nrom = \"/roms/a.rvz\"\nvsync = true\n[emulation.options]\n\"Graphics.Settings.MSAA\" = \"4\"\n",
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

/// A Steam, GOG, or Epic game, or a Wine prefix, in a portable root made on
/// Linux loads, and can be tagged, noted, set, removed and restored, but not
/// started.
#[test]
fn a_linux_environment_from_a_portable_root_loads_but_doesnt_start() {
    let f = Fixture::new();
    let game = script(&f, "game.sh", MARKS);
    let usb = f.root.path().join("usb");
    let dir = usb.join("config/environments");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("civ.toml"),
        "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"289070\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("rim.toml"),
        format!(
            "kind = \"native\"\ngog_id = \"1094900106\"\n\n[targets.game]\nexe = \"{}\"\n",
            game.display()
        ),
    )
    .unwrap();
    let prefix = usb.join("prefixes/game");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(
        prefix.join("system.reg"),
        "WINE REGISTRY Version 2\n\n#arch=win64\n",
    )
    .unwrap();
    let text = "# mine\nprefix = \"prefixes/game\"\nrunner = \"wine\"\narch = \"win64\"\ngamemode = true\nwinetricks = [\"corefonts\"]\n";
    let path = dir.join("game.toml");
    fs::write(&path, text).unwrap();
    let portable = |args: &[&str]| {
        on_macos(f.wineo_at_home())
            .arg("--portable")
            .arg(&usb)
            .args(args)
            .output()
            .unwrap()
    };

    refused(&portable(&["start", "game"]), ONLY_CROSSOVER, "game");
    for name in ["civ", "rim"] {
        refused(&portable(&["start", name]), NOT_ON_MACOS, name);
    }
    for name in ["civ", "rim", "game"] {
        assert_success(&portable(&["tag", "add", "old", name]));
        assert_success(&portable(&["notes", "set", name, "from Linux"]));
        let listed = portable(&["list", "--tag", "old"]);
        assert_success(&listed);
        assert!(stdout(&listed).contains(name), "{}", stdout(&listed));
        let notes = portable(&["notes", "show", name]);
        assert!(stdout(&notes).contains("from Linux"), "{}", stdout(&notes));
    }
    assert!(!PathBuf::from(format!("{}.ran", game.display())).exists());
    // Nothing landed outside the portable root.
    assert!(!f.config_dir().join("environments").exists());

    // Saving another key leaves the ones macOS can't use as they were.
    assert_success(&portable(&["set", "game", "title=Old game"]));
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("gamemode = true\nwinetricks = [\"corefonts\"]\n"),
        "{text}"
    );
    assert!(text.starts_with("# mine\n"), "{text}");
    assert!(text.contains("title = \"Old game\""), "{text}");
    // Turning on what macOS can't do is refused; turning it off isn't.
    for setting in [
        "gamemode=true",
        "targets.game.mangohud=true",
        "gamescope.width=1280",
        "dxvk=latest",
        "winetricks=[\"d3dx9\"]",
    ] {
        refused(&portable(&["set", "game", setting]), NOT_ON_MACOS, setting);
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_success(&portable(&["set", "game", "gamemode=false"]));
    assert_success(&portable(&["set", "game", "--unset", "winetricks"]));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("gamemode = false\n"), "{text}");
    assert!(!text.contains("winetricks"), "{text}");

    // Removed to the portable root's trash, listed there, and restored.
    let removed = portable(&["rm", "game", "--include-prefix"]);
    assert_success(&removed);
    let id = trash_id(&removed);
    assert!(!path.exists() && !prefix.exists());
    let trash = portable(&["trash", "list"]);
    assert_success(&trash);
    assert!(stdout(&trash).contains(&id), "{}", stdout(&trash));
    assert_success(&portable(&["restore", &id]));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert!(prefix.join("system.reg").exists());
    for name in ["civ", "rim"] {
        assert_success(&portable(&["rm", name]));
        assert!(!dir.join(format!("{name}.toml")).exists());
    }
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
    let output = on_macos(f.wineo_at_home())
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
    let linux = on_linux(f.wineo_at_home())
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
        on_macos(f.wineo_at_home())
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
    for setting in [
        "emulation.resolution=4",
        "emulation.renderer=vulkan",
        "emulation.aspect_ratio=4:3",
        "emulation.vsync=true",
        "emulation.options.video_smooth=true",
    ] {
        refused(&set(&["game", setting]), NOT_ON_MACOS, setting);
    }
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
    let output = on_macos(f.wineo_at_home())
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
    let output = on_macos(f.wineo_at_home())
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
        let exec = on_macos(f.wineo_at_home())
            .env(CROSSOVER_SWITCH, &app)
            .args(["exec", "game", "--"])
            .arg(&game)
            .output()
            .unwrap();
        refused(&exec, NOT_ON_MACOS, id);
        assert!(!PathBuf::from(format!("{}.ran", game.display())).exists());
        // The bottle alone runs it.
        fs::write(&path, fs::read_to_string(&path).unwrap().replace(id, "")).unwrap();
        let exec = on_macos(f.wineo_at_home())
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

/// `wineo runners` shows a Linux runner as refused without running it to ask
/// its version, as it shows any runner it can't use.
#[test]
fn runners_list_shows_linux_runners_refused_without_running_them() {
    let f = Fixture::new();
    f.install_runner("old");
    let listed = mac(&f, &["runners"]);
    assert_success(&listed);
    let out = stdout(&listed);
    assert!(!out.contains("wine-fake"), "{out}");
    for name in ["wine", "old"] {
        let row = out
            .lines()
            .find(|line| line.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("{name}: {out}"));
        assert!(row.contains(ONLY_CROSSOVER), "{row}");
    }
    // The Linux list asks each one.
    let linux = on_linux(f.wineo_at_home())
        .args(["runners"])
        .output()
        .unwrap();
    assert!(stdout(&linux).contains("wine-fake"), "{}", stdout(&linux));
}

/// A store game from a portable root made on Linux says what it is before
/// `exec` looks at its Linux runner or missing prefix. guided.rs has `setup`.
#[test]
fn exec_refuses_a_store_game_before_its_runner_or_prefix() {
    let f = Fixture::new();
    let game = script(&f, "game.sh", MARKS);
    let dir = f.config_dir().join("environments");
    fs::create_dir_all(&dir).unwrap();
    let missing = f.root.path().join("missing");
    let wine = |kind: &str, runner: &str| {
        format!(
            "{kind}\nprefix = \"{}\"\nrunner = \"{runner}\"\narch = \"win64\"\n",
            missing.display()
        )
    };
    let configs = [
        ("gog", wine("gog_id = \"1094900106\"", "wine")),
        ("epic", wine("epic_id = \"Fortnite\"", "GE-Proton9-1")),
        (
            "civ",
            "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"289070\"\n".to_owned(),
        ),
        (
            "rim",
            format!(
                "kind = \"native\"\ngog_id = \"1\"\n\n[targets.game]\nexe = \"{}\"\n",
                game.display()
            ),
        ),
    ];
    for (name, text) in &configs {
        fs::write(dir.join(format!("{name}.toml")), text).unwrap();
        refused(
            &mac(&f, &["exec", name, "--", "winecfg"]),
            NOT_ON_MACOS,
            &format!("exec {name}"),
        );
    }
    assert!(!missing.exists());
}

/// Every folder and file under `dir`, with what's in the files.
fn everything(dir: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.push((path.clone(), Vec::new()));
            found.extend(everything(&path));
        } else {
            found.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    found.sort();
    found
}

/// Prefixes there are CrossOver's, so one in wineo's folder isn't wineo's to
/// offer or move.
#[test]
fn a_prefix_no_environment_uses_is_never_offered_or_moved() {
    let f = Fixture::new();
    f.environment("game", "");
    let prefix = f.paths().default_prefix_root().join("old-game");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    let before = everything(f.root.path());
    let checked = mac(&f, &["validate"]);
    let said = stdout(&checked) + &stderr(&checked);
    assert!(!said.contains("old-game"), "{said}");
    refused(
        &mac(&f, &["rm", "--leftover", "--yes", "old-game"]),
        ONLY_CROSSOVER,
        "rm --leftover",
    );
    assert_eq!(everything(f.root.path()), before);
    let listed = on_linux(f.wineo_at_home())
        .arg("validate")
        .output()
        .unwrap();
    let said = stdout(&listed) + &stderr(&listed);
    assert!(said.contains("old-game"), "{said}");
}
