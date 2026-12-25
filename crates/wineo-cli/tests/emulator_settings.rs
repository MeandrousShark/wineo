//! One emulated game's own settings, from `set` to what the emulator is
//! given. The emulators are scripts that write down their arguments.

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use common::*;

/// Writes each argument on a line of its own beside itself, and a copy of
/// the settings file it was given, then runs until asked to close.
const EMULATOR: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$0.args.new"
file=
while [ $# -gt 0 ]; do
    if [ "$1" = --appendconfig ]; then file="${2##*|}"; fi
    shift
done
if [ -n "$file" ]; then cat "$file" > "$0.cfg"; fi
mv "$0.args.new" "$0.args"
trap 'exit 0' TERM
i=0
while [ "$i" -lt 600 ]; do sleep 0.1; i=$((i + 1)); done
"#;

struct Game {
    f: Fixture,
    exe: PathBuf,
}

impl Game {
    fn new(emulator: &str, settings: &str, args: &str) -> Self {
        let f = Fixture::new();
        let dir = f.root.path().join("games");
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("emulator");
        write_script(&exe, EMULATOR);
        let config = f.config_dir().join("environments/prime.toml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(
            config,
            format!(
                "kind = \"native\"\n[emulation]\nemulator = \"{emulator}\"\nrom = \"/roms/a.rvz\"\n{settings}\n[targets.game]\nexe = \"{}\"\nargs = [{args}]\n",
                exe.display()
            ),
        )
        .unwrap();
        Self { f, exe }
    }

    fn dolphin(settings: &str) -> Self {
        Self::new("dolphin", settings, r#""-b", "-e", "/roms/a.rvz""#)
    }

    fn retroarch(settings: &str) -> Self {
        Self::new("retroarch", settings, r#""-L", "/c.so", "/roms/a.rvz""#)
    }

    fn config(&self) -> String {
        fs::read_to_string(self.f.config_dir().join("environments/prime.toml")).unwrap()
    }

    fn beside(&self, ending: &str) -> PathBuf {
        PathBuf::from(format!("{}.{ending}", self.exe.display()))
    }

    /// What the emulator was given, once it has started. Forgotten after, so
    /// the next call waits for the next start.
    fn given(&self) -> Vec<String> {
        let args = self.beside("args");
        wait_for("the emulator to start", || args.exists());
        let given = fs::read_to_string(&args).unwrap();
        fs::remove_file(args).unwrap();
        given.lines().map(str::to_owned).collect()
    }

    fn settings_file(&self) -> PathBuf {
        self.f.runtime("prime").dir().join("retroarch/settings.cfg")
    }
}

fn refused(output: &Output, expected: &str) {
    assert!(!output.status.success());
    assert_eq!(stderr(output), format!("error: {expected}\n"));
}

const VSYNC: [&str; 5] = [
    "-b",
    "-C",
    "Graphics.Hardware.VSync=True",
    "-e",
    "/roms/a.rvz",
];

#[test]
fn every_way_to_start_passes_the_settings() {
    let game = Game::dolphin("");
    let run = |args: &[&str]| assert_success(&game.f.run(args));
    run(&["start", "prime"]);
    assert_eq!(game.given(), ["-b", "-e", "/roms/a.rvz"]);
    run(&["set", "prime", "emulation.vsync=true"]);
    run(&["restart", "prime"]);
    assert_eq!(game.given(), VSYNC);
    run(&["stop", "prime"]);

    // What a desktop entry runs.
    run(&["start", "prime", "--target", "game"]);
    assert_eq!(game.given(), VSYNC);
    run(&["stop", "prime"]);

    let mut child = KillOnDrop::new(game.f.wineo().args(["run", "prime"]).spawn().unwrap());
    assert_eq!(game.given(), VSYNC);
    run(&["stop", "prime"]);
    child.wait().unwrap();
    run(&["set", "prime", "--unset", "emulation.vsync"]);
    run(&["start", "prime"]);
    assert_eq!(game.given(), ["-b", "-e", "/roms/a.rvz"]);
    run(&["stop", "prime"]);
}

#[test]
fn a_second_start_leaves_a_running_retroarchs_file_alone() {
    let game = Game::retroarch("vsync = true");
    let file = game.settings_file();
    let expected = "video_vsync = \"true\"\nconfig_save_on_exit = \"false\"\n";
    assert_success(&game.f.run(&["start", "prime"]));
    assert_eq!(
        game.given(),
        [
            "--appendconfig",
            file.to_str().unwrap(),
            "-L",
            "/c.so",
            "/roms/a.rvz"
        ]
    );
    // It was there when the emulator looked.
    assert_eq!(fs::read_to_string(game.beside("cfg")).unwrap(), expected);

    assert_success(&game.f.run(&["set", "prime", "emulation.vsync=false"]));
    let again = game.f.run(&["start", "prime"]);
    assert_success(&again);
    assert_eq!(stderr(&again), "prime is already running\n");
    refused(&game.f.run(&["run", "prime"]), "prime is already running");
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);

    assert_success(&game.f.run(&["restart", "prime"]));
    game.given();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        expected.replace("true", "false")
    );
    assert_success(&game.f.run(&["stop", "prime"]));
}

#[test]
fn another_target_running_leaves_the_file_alone() {
    let game = Game::retroarch("vsync = true");
    let config = game.f.config_dir().join("environments/prime.toml");
    let tool = format!(
        "{}default = true\n[targets.tool]\nexe = \"{}\"\n",
        game.config(),
        game.exe.display()
    );
    fs::write(config, tool).unwrap();
    assert_success(&game.f.run(&["start", "prime"]));
    game.given();
    assert_success(&game.f.run(&["stop", "prime"]));
    let before = fs::read_to_string(game.settings_file()).unwrap();

    assert_success(&game.f.run(&["start", "prime", "--target", "tool"]));
    game.given();
    assert_success(&game.f.run(&["set", "prime", "emulation.vsync=false"]));
    for command in ["start", "run"] {
        let output = game.f.run(&[command, "prime"]);
        refused(
            &output,
            "prime is already running target `tool`, stop it before starting `game`",
        );
        assert_eq!(fs::read_to_string(game.settings_file()).unwrap(), before);
    }
    assert_success(&game.f.run(&["stop", "prime"]));
}

#[test]
fn a_retroarch_game_without_settings_starts_twice_as_it_always_did() {
    let game = Game::retroarch("");
    assert_success(&game.f.run(&["start", "prime"]));
    assert_eq!(game.given(), ["-L", "/c.so", "/roms/a.rvz"]);
    let again = game.f.run(&["start", "prime"]);
    assert_success(&again);
    assert_eq!(stderr(&again), "prime is already running\n");
    refused(&game.f.run(&["run", "prime"]), "prime is already running");
    assert!(!game.settings_file().exists());
    assert_success(&game.f.run(&["stop", "prime"]));
}

#[test]
fn a_start_warns_of_an_ignored_setting_and_goes_on() {
    let game = Game::dolphin("resolution = 40\nvsync = true");
    let started = game.f.run(&["start", "prime"]);
    assert_success(&started);
    assert_eq!(
        stderr(&started),
        "warning: emulation.resolution is ignored: Dolphin takes 1 to 12, not `40`.\n"
    );
    assert_eq!(game.given(), VSYNC);
    assert_success(&game.f.run(&["stop", "prime"]));
}

#[test]
fn set_writes_settings_and_options_and_status_lists_them() {
    let game = Game::dolphin("");
    let before = game.config();
    assert_success(&game.f.run(&[
        "set",
        "prime",
        "emulation.resolution=4",
        "emulation.vsync=false",
        "emulation.aspect_ratio=4:3",
        "emulation.options.Graphics.Settings.wideScreenHack=True",
    ]));
    let config = game.config();
    assert!(
        config.contains(
            "rom = \"/roms/a.rvz\"\nresolution = 4\nvsync = false\naspect_ratio = \"4:3\"\n\n[emulation.options]\n\"Graphics.Settings.wideScreenHack\" = \"True\"\n"
        ),
        "{config}"
    );
    let status = stdout(&game.f.run(&["status", "prime"]));
    let start = status.find("  resolution").expect("the settings");
    assert_eq!(
        status[start..],
        *"  resolution  4\n  aspect      4:3\n  vsync       false\n  options     Graphics.Settings.wideScreenHack=True\n"
    );
    for args in [&["status", "prime", "--json"][..], &["list", "--json"]] {
        let json: serde_json::Value = serde_json::from_str(&stdout(&game.f.run(args))).unwrap();
        let json = json.get("environments").map_or(&json, |list| &list[0]);
        assert_eq!(
            json["emulation"],
            serde_json::json!({
                "emulator": "dolphin",
                "system": null,
                "rom": "/roms/a.rvz",
                "resolution": 4,
                "renderer": null,
                "aspect_ratio": "4:3",
                "vsync": false,
                "options": { "Graphics.Settings.wideScreenHack": "True" },
            })
        );
    }

    let config = game.config();
    refused(
        &game.f.run(&["set", "prime", "emulation.emulator=mgba"]),
        "mgba would ignore some of this game's settings. Add --unset emulation.resolution --unset emulation.aspect_ratio --unset emulation.vsync --unset emulation.options.Graphics.Settings.wideScreenHack.",
    );
    refused(
        &game.f.run(&["set", "prime", "emulation.resolution=13"]),
        "emulation.resolution would be ignored: Dolphin takes 1 to 12, not `13`.",
    );
    assert_eq!(game.config(), config);

    assert_success(&game.f.run(&[
        "set",
        "prime",
        "--unset",
        "emulation.resolution",
        "--unset",
        "emulation.vsync",
        "--unset",
        "emulation.aspect_ratio",
        "--unset",
        "emulation.options.Graphics.Settings.wideScreenHack",
    ]));
    assert_eq!(game.config().replace("schema_version = 1\n", ""), before);
}

#[test]
fn clone_and_portable_copy_carry_the_settings() {
    let settings = "resolution = 4 # sharp\nrenderer = \"metal\"\n\n[emulation.options]\n\"Graphics.Settings.MSAA\" = '4'\n";
    let game = Game::dolphin(settings);
    assert_success(&game.f.run(&["clone", "prime", "twin"]));
    let twin = game.f.created_config("twin");
    assert!(twin.contains(settings), "{twin}");
    let folder = game.f.root.path().join("stick");
    assert_success(&game.f.run(&[
        "portable",
        "copy",
        "prime",
        "--to",
        folder.to_str().unwrap(),
    ]));
    let copy = find(&folder, "prime.toml").expect("the copy");
    let copy = fs::read_to_string(copy).unwrap();
    assert!(copy.contains(settings), "{copy}");
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir).unwrap().flatten().find_map(|entry| {
        let path = entry.path();
        if path.is_dir() {
            find(&path, name)
        } else {
            path.ends_with(name).then_some(path)
        }
    })
}
