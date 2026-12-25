use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use super::*;
use crate::cancel::Token;
use crate::emulator::{Core, Install, build_target, quit_file, retroarch_target};
use crate::error::Error;
use crate::hooks::Output;
use crate::launch::prepare;
use crate::runtime::{RunMode, RunState};
use crate::test_script::write_script;

/// A home folder with a ROM and a program that stands for any emulator.
struct Game {
    _root: tempfile::TempDir,
    home: PathBuf,
    paths: Paths,
    rom: PathBuf,
}

/// What a prepared launch runs, after its program, and what it warned of.
type Prepared = (Vec<String>, Vec<String>);

impl Game {
    fn new() -> Self {
        Self::with(|_, _| None)
    }

    /// `state` can name another state folder, inside the home folder.
    fn with(state: impl Fn(&Path, &str) -> Option<PathBuf>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().canonicalize().unwrap();
        let paths = Paths::from_lookup(|key| match key {
            "HOME" => Some(OsString::from(&home)),
            key => state(&home, key).map(Into::into),
        })
        .unwrap();
        let rom = home.join("roms/It's a: \"Game\".rvz");
        fs::create_dir_all(rom.parent().unwrap()).unwrap();
        fs::write(&rom, "").unwrap();
        for name in ["emulator", "flatpak"] {
            write_script(home.join(name), "#!/bin/sh\n");
        }
        Self {
            _root: root,
            home,
            paths,
            rom,
        }
    }

    fn rom(&self) -> &str {
        self.rom.to_str().unwrap()
    }

    /// Writes the config with `args` in its default target. `settings` can
    /// end in a table of its own.
    fn write(&self, emulator: &str, settings: &str, exe: &str, args: &[&str]) {
        let args: Vec<String> = args.iter().map(|arg| toml(arg)).collect();
        self.write_text(&format!(
            "kind = 'native'\n[emulation]\nemulator = '{emulator}'\nrom = {}\n{settings}\n\
             [targets.game]\nexe = '{}'\nargs = [{}]\ndefault = true\n",
            toml(self.rom()),
            self.home.join(exe).display(),
            args.join(", ")
        ));
    }

    fn write_text(&self, text: &str) {
        let path = self.paths.environment_config("game");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn prepare(&self, overrides: &Overrides) -> anyhow::Result<Prepared> {
        let before = fs::read(self.paths.environment_config("game")).unwrap();
        let mut warnings = Vec::new();
        let prepared = prepare(
            &self.paths,
            "game",
            overrides,
            &Token::new(),
            Output::Inherit,
            |event| match event {
                LaunchEvent::Warning(warning) => warnings.push(warning.to_string()),
                event => panic!("{event:?}"),
            },
        )?;
        // The config is never rewritten.
        let after = fs::read(self.paths.environment_config("game")).unwrap();
        assert_eq!(before, after);
        Ok((prepared.launch.args.clone(), warnings))
    }

    fn launch(&self) -> Prepared {
        self.prepare(&Overrides::default()).unwrap()
    }

    /// The args a clean launch runs.
    fn args(&self) -> Vec<String> {
        let (args, warnings) = self.launch();
        assert_eq!(warnings, Vec::<String>::new());
        args
    }

    fn file(&self) -> PathBuf {
        self.paths
            .runtime_dir("game")
            .join("retroarch/settings.cfg")
    }

    fn contents(&self) -> String {
        fs::read_to_string(self.file()).unwrap()
    }
}

fn toml(text: &str) -> String {
    toml_edit::Value::from(text).to_string()
}

fn target_only(target: &str) -> Overrides {
    Overrides {
        target: Some(target.to_owned()),
        ..Overrides::default()
    }
}

const OPTIONS: &str =
    "[emulation.options]\n\"Graphics.Settings.MSAA\" = ' 4 #x '\nvideo_font = 'a #b; c'\n";
const EVERY: &str = "resolution = 4\nrenderer = 'opengl'\naspect_ratio = '16:9'\nvsync = false\n";

#[test]
fn dolphin_is_given_each_setting_before_the_game() {
    let game = Game::new();
    game.write(
        "dolphin",
        &format!("{EVERY}[emulation.options]\n\"Graphics.Settings.MSAA\" = ' 4 #x '\n"),
        "emulator",
        &["-b", "-e", game.rom()],
    );
    assert_eq!(
        game.args(),
        [
            "-b",
            "-C",
            "Graphics.Settings.InternalResolution=4",
            "-C",
            "Dolphin.Core.GFXBackend=OGL",
            "-C",
            "Graphics.Settings.AspectRatio=1",
            "-C",
            "Graphics.Hardware.VSync=False",
            "-C",
            "Graphics.Settings.MSAA= 4 #x ",
            "-e",
            game.rom(),
        ]
    );
    assert!(!game.file().exists());
}

#[test]
fn dolphin_in_a_flatpak_is_given_them_inside_it() {
    let game = Game::new();
    let app = "org.DolphinEmu.dolphin-emu";
    game.write(
        "dolphin",
        "resolution = 2",
        "flatpak",
        &["run", "--filesystem=/roms", app, "-b", "-e", game.rom()],
    );
    assert_eq!(
        game.args(),
        [
            "run",
            "--filesystem=/roms",
            app,
            "-b",
            "-C",
            "Graphics.Settings.InternalResolution=2",
            "-e",
            game.rom(),
        ]
    );
}

#[test]
fn retroarch_is_given_a_file_after_the_quit_file() {
    let game = Game::new();
    game.write(
        "retroarch",
        "renderer = 'opengl'\naspect_ratio = 'stretch'\nvsync = true\n\
         [emulation.options]\nvideo_font = 'a #b; c'\n",
        "emulator",
        &["--appendconfig", "/q.cfg", "-L", "/c.so", game.rom()],
    );
    let file = game.file();
    assert_eq!(
        game.args(),
        [
            "--appendconfig",
            &format!("/q.cfg|{}", file.display()),
            "-L",
            "/c.so",
            game.rom(),
        ]
    );
    assert_eq!(
        game.contents(),
        "video_driver = \"gl\"\naspect_ratio_index = \"24\"\nvideo_vsync = \"true\"\n\
         video_font = \"a #b; c\"\nconfig_save_on_exit = \"false\"\n"
    );

    // Written in full at every start, whatever was there.
    fs::write(&file, "config_save_on_exit = \"true\"\n").unwrap();
    game.write(
        "retroarch",
        "vsync = false",
        "emulator",
        &["-L", "/c.so", game.rom()],
    );
    assert_eq!(
        game.args(),
        [
            "--appendconfig",
            file.to_str().unwrap(),
            "-L",
            "/c.so",
            game.rom()
        ]
    );
    assert_eq!(
        game.contents(),
        "video_vsync = \"false\"\nconfig_save_on_exit = \"false\"\n"
    );
}

#[test]
fn saving_stays_off_with_quit_with_game_off() {
    let game = Game::new();
    fs::create_dir_all(game.paths.global_config().parent().unwrap()).unwrap();
    fs::write(
        game.paths.global_config(),
        "[retroarch]\nquit_with_game = false\n",
    )
    .unwrap();
    game.write(
        "retroarch",
        "vsync = false",
        "emulator",
        &["--appendconfig=/mine.cfg", "-L", "/c.so", game.rom()],
    );
    assert_eq!(
        game.args()[0],
        format!("--appendconfig=/mine.cfg|{}", game.file().display())
    );
    assert_eq!(fs::read_to_string(quit_file(&game.paths)).unwrap(), "");
    assert_eq!(
        game.contents()
            .matches("config_save_on_exit = \"false\"")
            .count(),
        1
    );
}

/// With no settings, or only ones that are ignored, every emulator runs what
/// its import wrote, and no file appears.
#[test]
fn a_launch_with_nothing_to_apply_is_what_the_import_wrote() {
    let game = Game::new();
    let core = Core {
        path: PathBuf::from("/cores/mgba_libretro.so"),
        info: None,
    };
    let install = Install::File(game.home.join("emulator"));
    let built_in = Emulator::BUILT_IN.map(|emulator| (emulator.id(), emulator));
    // The other two run what Dolphin's import would write.
    let other = [("custom", Emulator::Dolphin), ("eden", Emulator::Dolphin)];
    for (id, emulator) in built_in.into_iter().chain(other) {
        let args = if emulator == Emulator::RetroArch {
            retroarch_target(&install, &core, &game.rom, true, &quit_file(&game.paths))
        } else {
            build_target(emulator, &install, &game.rom, true)
        }
        .unwrap()
        .args;
        let given: Vec<&str> = args.iter().map(String::as_str).collect();
        for settings in [
            "",
            "resolution = 40\nrenderer = 'metal'\naspect_ratio = '1'\n[emulation.options]\n'a b' = 'c'\nconfig_save_on_exit = 'true'\n",
        ] {
            game.write(id, settings, "emulator", &given);
            let (launched, warnings) = game.launch();
            assert_eq!(launched, args, "{id}: {settings}");
            assert_eq!(
                warnings.len(),
                if settings.is_empty() { 0 } else { 5 },
                "{warnings:?}"
            );
            assert!(!game.file().parent().unwrap().exists(), "{id}");
        }
        if !Emulator::from_config(id).takes_settings() {
            game.write(id, &format!("{EVERY}{OPTIONS}"), "emulator", &given);
            let (launched, warnings) = game.launch();
            assert_eq!(launched, args, "{id}");
            assert_eq!(warnings.len(), 6, "{warnings:?}");
        }
    }
}

#[test]
fn what_is_ignored_is_warned_of_and_the_rest_applies() {
    let game = Game::new();
    game.write(
        "retroarch",
        "resolution = 4\nvsync = true\n[emulation.options]\nconfig_save_on_exit = 'true'\n\
         video_vsync = 'false'\nvideo_a = \"x\\ny\"\n\"b = \\\"1\\\"\\nc\" = 'd'\nvideo_z = 'z'\n",
        "emulator",
        &["-L", "/c.so", game.rom()],
    );
    let (_, warnings) = game.launch();
    assert_eq!(
        warnings,
        [
            "emulation.resolution is ignored: RetroArch games take only renderer, aspect_ratio, vsync, and options.",
            "emulation.options.b = \"1\"\\nc is ignored: a RetroArch option has only lowercase letters, digits, and `_`.",
            "emulation.options.config_save_on_exit is ignored: wineo manages it.",
            "emulation.options.video_a is ignored: its value can't have `\"` or control characters.",
            "emulation.options.video_vsync is ignored: `emulation.vsync` is set, and is the same setting.",
        ]
    );
    assert_eq!(
        game.contents(),
        "video_vsync = \"true\"\nvideo_z = \"z\"\nconfig_save_on_exit = \"false\"\n"
    );
}

#[test]
fn only_the_default_target_warns_that_it_has_no_place() {
    let game = Game::new();
    let exe = game.home.join("emulator");
    let text = |emulator: &str| {
        format!(
            "kind = 'native'\n[emulation]\nemulator = '{emulator}'\nrom = {}\nvsync = true\nrenderer = 'x'\n\
             [targets.game]\nexe = '{exe}'\nargs = ['--menu']\ndefault = true\n\
             [targets.other]\nexe = '{exe}'\nargs = ['-e', {}]\n\
             [targets.tool]\nexe = '{exe}'\nargs = ['--settings']\n",
            toml(game.rom()),
            toml(game.rom()),
            exe = exe.display()
        )
    };
    for (emulator, reason) in [
        ("dolphin", "it has no `-e` with the game's ROM"),
        ("retroarch", "it has no `-L` with a core and the game's ROM"),
    ] {
        game.write_text(&text(emulator));
        let (args, warnings) = game.launch();
        assert_eq!(args, ["--menu"]);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert_eq!(
            warnings[1],
            format!("Target game can't take game's emulator settings: {reason}.")
        );
        assert_eq!(
            game.prepare(&target_only("tool")).unwrap(),
            (vec!["--settings".to_owned()], vec![])
        );
    }
    // Another target that runs the game gets them.
    game.write_text(&text("dolphin"));
    let (args, warnings) = game.prepare(&target_only("other")).unwrap();
    assert_eq!(
        args,
        ["-C", "Graphics.Hardware.VSync=True", "-e", game.rom()]
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn arguments_given_to_the_start_count() {
    let game = Game::new();
    let more = |args: &[&str]| Overrides {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        ..Overrides::default()
    };
    game.write(
        "retroarch",
        "vsync = true",
        "emulator",
        &["--appendconfig", "/q.cfg", "-L", "/c.so", game.rom()],
    );
    let (args, _) = game.prepare(&more(&["--appendconfig=/cli.cfg"])).unwrap();
    assert_eq!(args[1], "/q.cfg");
    assert_eq!(
        args[5],
        format!("--appendconfig=/cli.cfg|{}", game.file().display())
    );
    game.write(
        "dolphin",
        "vsync = true\nrenderer = 'opengl'",
        "emulator",
        &["-e", game.rom()],
    );
    let (args, _) = game.prepare(&more(&["-v", "Vulkan"])).unwrap();
    assert_eq!(
        args,
        [
            "-C",
            "Graphics.Hardware.VSync=True",
            "-e",
            game.rom(),
            "-v",
            "Vulkan"
        ]
    );
}

#[test]
fn the_rom_is_known_by_where_it_leads() {
    let game = Game::new();
    let link = game.home.join("link.rvz");
    symlink(&game.rom, &link).unwrap();
    let expected = |rom: &str| ["-C", "Graphics.Hardware.VSync=True", "-e", rom].map(str::to_owned);
    let exe = game.home.join("emulator");
    let text = |rom: &str, arg: &str| {
        format!(
            "kind = 'native'\n[emulation]\nemulator = 'dolphin'\nrom = {}\nvsync = true\n\
             [targets.game]\nexe = '{}'\nargs = ['-e', {}]\n",
            toml(rom),
            exe.display(),
            toml(arg)
        )
    };
    let link = link.to_str().unwrap();
    // Relative to the emulator's folder, where it runs.
    for (rom, arg) in [
        (link, game.rom()),
        (game.rom(), link),
        ("~/link.rvz", game.rom()),
        (
            "~/roms/gone.rvz",
            game.home.join("roms/gone.rvz").to_str().unwrap(),
        ),
        (game.rom(), "link.rvz"),
        // Gone, but named from the folder it runs in.
        ("~/roms/gone.rvz", "roms/gone.rvz"),
    ] {
        game.write_text(&text(rom, arg));
        assert_eq!(game.args(), expected(arg), "{rom} {arg}");
    }
    let other = game.home.join("other.rvz");
    fs::write(&other, "").unwrap();
    let other = other.to_str().unwrap();
    // Two that are both gone aren't the same game.
    for (rom, arg) in [
        (game.rom(), other),
        ("~/roms/gone.rvz", other),
        ("~/roms/gone.rvz", "/gone.rvz"),
        ("~/roms/gone.rvz", "gone.rvz"),
    ] {
        game.write_text(&text(rom, arg));
        let (args, warnings) = game.launch();
        assert_eq!(args, ["-e", arg]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }
}

const APP: &str = "org.libretro.RetroArch";

fn flatpak_game(game: &Game, before: &[&str]) {
    let args: Vec<&str> = before
        .iter()
        .copied()
        .chain([APP, "-L", "c.so", game.rom()])
        .collect();
    game.write("retroarch", "vsync = true", "flatpak", &args);
}

#[test]
fn a_flatpak_retroarch_can_read_the_file() {
    let game = Game::new();
    let folder = game.file().parent().unwrap().display().to_string();
    for (before, at) in [
        (vec!["run", "--filesystem=/roms"], 2),
        (vec!["--user", "run"], 2),
        (vec!["run", "--branch", "stable"], 3),
    ] {
        flatpak_game(&game, &before);
        let args = game.args();
        assert_eq!(args[..at], before[..]);
        assert_eq!(args[at], format!("--filesystem={folder}:ro"));
        assert_eq!(args[at + 1..at + 3], [APP, "--appendconfig"]);
        assert_eq!(args[at + 3], game.file().display().to_string());
        assert_eq!(args.len(), before.len() + 7);
    }
}

#[test]
fn a_flatpaks_share_is_escaped_and_follows_a_link() {
    let game = Game::with(|home, key| {
        (key == "XDG_STATE_HOME").then(|| {
            let real = home.join("re:al\\state");
            fs::create_dir_all(&real).unwrap();
            let link = home.join("state");
            if !link.exists() {
                symlink(&real, &link).unwrap();
            }
            link
        })
    });
    flatpak_game(&game, &["run"]);
    let args = game.args();
    let folder = game.file().parent().unwrap().to_owned();
    let real = folder.canonicalize().unwrap().display().to_string();
    assert!(real.contains("re:al\\state"), "{real}");
    let escaped = real.replace("re:al\\state", "re\\:al\\\\state");
    assert_eq!(
        args[..4],
        [
            "run".to_owned(),
            format!("--filesystem={}:ro", folder.display()),
            format!("--filesystem={escaped}:ro"),
            APP.to_owned(),
        ]
    );
}

#[test]
fn a_path_retroarch_would_split_starts_the_game_without() {
    let game = Game::with(|home, key| (key == "XDG_STATE_HOME").then(|| home.join("a|b")));
    let given = ["-L", "/c.so", game.rom()];
    game.write("retroarch", "vsync = true", "emulator", &given);
    let (args, warnings) = game.launch();
    assert_eq!(args, given);
    assert_eq!(
        warnings,
        [format!(
            "game starts without its emulator settings: RetroArch can't be given {}.",
            game.file().display()
        )]
    );
    assert!(!game.file().exists());
}

#[test]
fn a_file_that_cannot_be_written_starts_the_game_without() {
    let game = Game::new();
    let folder = game.file().parent().unwrap().to_owned();
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(&folder, "in the way").unwrap();
    let given = ["-L", "/c.so", game.rom()];
    game.write("retroarch", "vsync = true", "emulator", &given);
    let (args, warnings) = game.launch();
    assert_eq!(args, given);
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0].starts_with("game starts without its emulator settings: failed to create"),
        "{warnings:?}"
    );
}

#[test]
fn a_running_games_file_is_left_alone() {
    let game = Game::new();
    game.write(
        "retroarch",
        "vsync = true",
        "emulator",
        &["-L", "/c.so", game.rom()],
    );
    game.args();
    let before = game.contents();
    game.write(
        "retroarch",
        "vsync = false",
        "emulator",
        &["-L", "/c.so", game.rom()],
    );
    let lock = Runtime::new(&game.paths, "game")
        .try_lock()
        .unwrap()
        .unwrap();
    let err = game.prepare(&Overrides::default()).unwrap_err();
    assert!(
        matches!(err.downcast_ref(), Some(Error::AlreadyRunning(_))),
        "{err}"
    );
    assert_eq!(game.contents(), before);

    // The same with another target running, which is what's said then.
    let state = RunState::running(
        RunMode::Detached,
        "tool".to_owned(),
        std::process::id(),
        None,
        &Overrides::default(),
    );
    Runtime::new(&game.paths, "game")
        .write_state(&state)
        .unwrap();
    let err = game.prepare(&Overrides::default()).unwrap_err();
    let Some(Error::DifferentTargetRunning {
        running, requested, ..
    }) = err.downcast_ref()
    else {
        panic!("{err}");
    };
    assert_eq!((running.as_str(), requested.as_str()), ("tool", "game"));
    assert_eq!(game.contents(), before);
    // Left there without its lock, it would be a lost run.
    fs::remove_file(game.paths.runtime_dir("game").join("state.toml")).unwrap();
    drop(lock);
    game.args();
    assert_ne!(game.contents(), before);
}

#[test]
fn a_flatpaks_own_options_never_reach_the_emulator() {
    let game = Game::new();
    let app = "org.DolphinEmu.dolphin-emu";
    let front = ["-v", "run", app, "-b"];
    let given: Vec<&str> = front.into_iter().chain(["-e", game.rom()]).collect();
    game.write("dolphin", "renderer = 'opengl'", "flatpak", &given);
    let args = game.args();
    assert_eq!(args[..4], front);
    assert_eq!(args[4..6], ["-C", "Dolphin.Core.GFXBackend=OGL"]);
}
