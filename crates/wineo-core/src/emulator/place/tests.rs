use super::*;
use crate::emulator::{Key, Setting};

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

fn setting(name: &str, value: &str) -> Applied {
    Applied {
        setting: Setting::Key(Key::Vsync),
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

/// `line` with a resolution and a renderer for Dolphin, whose game is ROM.
fn dolphin(line: &str) -> Option<String> {
    let args = words(line);
    let place = Place::find(Emulator::Dolphin, &args, |arg| arg == "ROM")?;
    let Place::Dolphin { at, renderer } = place else {
        panic!("{place:?}");
    };
    let applied = [
        setting("Graphics.Settings.R", "4"),
        setting("Dolphin.Core.GFXBackend", "OGL"),
    ];
    Some(dolphin_args(&args, at, renderer, &applied).join(" "))
}

const BOTH: &str = "-C Graphics.Settings.R=4 -C Dolphin.Core.GFXBackend=OGL";
const ONE: &str = "-C Graphics.Settings.R=4";

#[test]
fn dolphins_settings_go_before_the_game_and_any_of_the_targets_own() {
    for (line, expected) in [
        ("-b -e ROM", format!("-b {BOTH} -e ROM")),
        ("-b -eROM", format!("-b {BOTH} -eROM")),
        ("--exec ROM", format!("{BOTH} --exec ROM")),
        ("--exec=ROM -b", format!("{BOTH} --exec=ROM -b")),
        (
            "-C A.B.C=1 -b -e ROM",
            format!("{BOTH} -C A.B.C=1 -b -e ROM"),
        ),
        ("-b -CA.B.C=1 -e ROM", format!("-b {BOTH} -CA.B.C=1 -e ROM")),
        (
            "--config A.B.C=1 --config=A.B.D=1 -e ROM",
            format!("{BOTH} --config A.B.C=1 --config=A.B.D=1 -e ROM"),
        ),
        (
            "--config=A.B.C=1 -e ROM",
            format!("{BOTH} --config=A.B.C=1 -e ROM"),
        ),
        // Later options win where they are.
        ("-e ROM -C A.B.C=1", format!("{BOTH} -e ROM -C A.B.C=1")),
        // Dolphin doesn't read this one.
        ("-C=A.B.C=1 -e ROM", format!("-C=A.B.C=1 {BOTH} -e ROM")),
        // A script in front, with options of its own.
        (
            "dolphin-emu -b -e ROM",
            format!("dolphin-emu -b {BOTH} -e ROM"),
        ),
        (
            "-C /games dolphin-emu -e ROM",
            format!("-C /games dolphin-emu {BOTH} -e ROM"),
        ),
        (
            "-C /a=b dolphin-emu -e ROM",
            format!("-C /a=b dolphin-emu {BOTH} -e ROM"),
        ),
        (
            "-e dolphin-emu -e ROM",
            format!("-e dolphin-emu {BOTH} -e ROM"),
        ),
        (
            "-- dolphin-emu -e ROM",
            format!("-- dolphin-emu {BOTH} -e ROM"),
        ),
        (
            "run --filesystem=/roms org.DolphinEmu.dolphin-emu -b -e ROM",
            format!("run --filesystem=/roms org.DolphinEmu.dolphin-emu -b {BOTH} -e ROM"),
        ),
    ] {
        assert_eq!(dolphin(line), Some(expected), "{line}");
    }
}

#[test]
fn a_renderer_in_dolphins_target_leaves_out_wineos() {
    for own in [
        "-v Vulkan",
        "-vVulkan",
        "--video_backend Vulkan",
        "--video_backend=Vulkan",
    ] {
        assert_eq!(
            dolphin(&format!("{own} -e ROM")),
            Some(format!("{own} {ONE} -e ROM"))
        );
        assert_eq!(
            dolphin(&format!("-e ROM {own}")),
            Some(format!("{ONE} -e ROM {own}"))
        );
    }
    assert_eq!(
        dolphin("-v=Vulkan -e ROM"),
        Some(format!("-v=Vulkan {BOTH} -e ROM"))
    );
    // An extra option for the renderer goes too, in any case.
    let args = words("-v Vulkan -e ROM");
    assert_eq!(
        dolphin_args(&args, 2, true, &[setting("Dolphin.core.gfxbackend", "OGL")]),
        args
    );
}

#[test]
fn a_target_that_does_not_run_the_game_has_no_place() {
    for line in [
        "-b",
        "ROM",
        "-b ROM",
        "-e OTHER",
        "-e",
        "-e=ROM",
        "-b -- ROM",
    ] {
        assert_eq!(dolphin(line), None, "{line}");
    }
    for line in [
        "",
        "ROM",
        "-L core",
        "-L",
        "-L ROM",
        "-L=core ROM",
        "--appendconfig a ROM",
        "-L core OTHER",
    ] {
        assert_eq!(retroarch(line), None, "{line}");
    }
    let every: Vec<String> = words("-L core -e ROM ROM");
    for emulator in Emulator::BUILT_IN.into_iter().chain([Emulator::Other]) {
        assert_eq!(
            Place::find(emulator, &every, |arg| arg == "ROM").is_some(),
            emulator.takes_settings(),
            "{emulator:?}"
        );
    }
}

fn retroarch(line: &str) -> Option<String> {
    let args = words(line);
    let place = Place::find(Emulator::RetroArch, &args, |arg| arg == "ROM")?;
    let Place::RetroArch { core, append } = place else {
        panic!("{place:?}");
    };
    Some(retroarch_args(&args, core, append, "FILE").join(" "))
}

#[test]
fn retroarchs_file_is_the_last_one_it_reads() {
    for (line, expected) in [
        ("-L core ROM", "--appendconfig FILE -L core ROM"),
        ("-f -Lcore ROM", "-f --appendconfig FILE -Lcore ROM"),
        (
            "--libretro core ROM",
            "--appendconfig FILE --libretro core ROM",
        ),
        (
            "--libretro=core ROM",
            "--appendconfig FILE --libretro=core ROM",
        ),
        ("ROM -L core", "ROM --appendconfig FILE -L core"),
        ("-L core -- ROM", "--appendconfig FILE -L core -- ROM"),
        (
            "--appendconfig q.cfg -f -L core ROM",
            "--appendconfig q.cfg|FILE -f -L core ROM",
        ),
        (
            "--appendconfig=q.cfg -L core ROM",
            "--appendconfig=q.cfg|FILE -L core ROM",
        ),
        (
            "--appendconfig= -L core ROM",
            "--appendconfig=FILE -L core ROM",
        ),
        (
            "--appendconfig a=b= -L core ROM",
            "--appendconfig a=b=|FILE -L core ROM",
        ),
        (
            "--appendconfig a|b -L core ROM",
            "--appendconfig a|b|FILE -L core ROM",
        ),
        // Only the last one counts, wherever it is.
        (
            "--appendconfig a -L core ROM --appendconfig=b",
            "--appendconfig a -L core ROM --appendconfig=b|FILE",
        ),
        // After `--`, it's a file to play.
        (
            "--appendconfig a -L core -- ROM --appendconfig b",
            "--appendconfig a|FILE -L core -- ROM --appendconfig b",
        ),
        (
            "-- retroarch -L core ROM",
            "-- retroarch --appendconfig FILE -L core ROM",
        ),
    ] {
        assert_eq!(retroarch(line).as_deref(), Some(expected), "{line}");
    }
}

#[test]
fn a_flatpaks_folder_is_shared_before_its_app() {
    let app = "org.libretro.RetroArch";
    for (exe, line, expected) in [
        ("flatpak", format!("run {app} -L core ROM"), Some(1)),
        (
            "/usr/bin/flatpak",
            format!("run --filesystem=/r {app} -L core ROM"),
            Some(2),
        ),
        (
            "flatpak",
            format!("--user run --arch x86_64 {app} -L core ROM"),
            Some(4),
        ),
        ("flatpak", format!("run -- {app} -L core ROM"), Some(1)),
        (
            "gamemoderun",
            format!("flatpak run {app} -L core ROM"),
            Some(2),
        ),
        (
            "env",
            format!("A=1 /usr/bin/flatpak --user run {app} -L core ROM"),
            Some(4),
        ),
        ("retroarch", "-L core ROM".to_owned(), None),
        ("flatpak", format!("info {app} -L core ROM"), None),
        // Only what comes before the core can be the sandbox it runs in.
        ("retroarch", format!("-L core ROM flatpak run {app}"), None),
    ] {
        let args = words(&line);
        let core = args.iter().position(|arg| arg == "-L").unwrap();
        assert_eq!(flatpak_share_at(exe, &args, core), expected, "{exe} {line}");
    }
}

#[test]
fn retroarchs_file_has_each_setting_once_and_never_saves() {
    assert_eq!(
        retroarch_file(&[
            setting("video_driver", "gl"),
            setting("video_font", " a #b ")
        ]),
        "video_driver = \"gl\"\nvideo_font = \" a #b \"\nconfig_save_on_exit = \"false\"\n"
    );
}
