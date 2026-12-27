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

fn dolphin(line: &str) -> Option<String> {
    dolphin_in("script", line)
}

/// `line` with a resolution and a renderer for Dolphin, whose game is ROM.
fn dolphin_in(exe: &str, line: &str) -> Option<String> {
    let args = words(line);
    let place = Place::find(Emulator::Dolphin, exe, &args, |arg| arg == "ROM")?;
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
            Place::find(emulator, "script", &every, |arg| arg == "ROM").is_some(),
            emulator.takes_settings(),
            "{emulator:?}"
        );
    }
}

fn retroarch(line: &str) -> Option<String> {
    retroarch_in("script", line)
}

fn retroarch_in(exe: &str, line: &str) -> Option<String> {
    let args = words(line);
    let place = Place::find(Emulator::RetroArch, exe, &args, |arg| arg == "ROM")?;
    let Place::RetroArch { core, append, .. } = place else {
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
    ] {
        let args = words(&line);
        let place = Place::find(Emulator::RetroArch, exe, &args, |arg| arg == "ROM");
        let Some(Place::RetroArch { share, .. }) = place else {
            panic!("{exe} {line}: {place:?}");
        };
        assert_eq!(share, expected, "{exe} {line}");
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

/// `front` is only what's before Dolphin's own arguments: nothing in it is
/// read as Dolphin's, and it comes out as it was.
#[test]
fn what_is_in_front_of_dolphin_keeps_its_own_options() {
    let app = "org.DolphinEmu.dolphin-emu";
    for (exe, front) in [
        ("flatpak", format!("-v run {app}")),
        ("flatpak", format!("run -v {app}")),
        ("flatpak", format!("-vv run {app}")),
        ("flatpak", format!("run -v -- {app}")),
        ("flatpak", format!("run --env -C --cwd A.B.C=1 {app}")),
        ("gamemoderun", format!("-v x -C a=b flatpak -v run {app}")),
        ("env", "-v dolphin-emu".to_owned()),
        ("env", "-C dir=1 dolphin-emu".to_owned()),
        ("env", "-C dir=1 /opt/bin/dolphin-emu".to_owned()),
        ("env", "-v -C dir=1 /opt/Dolphin-2609.AppImage".to_owned()),
        ("wrapper", "--config=a=b -- dolphin-emu".to_owned()),
        ("wrapper", "--config=a=b -v x -- mine.sh".to_owned()),
        ("wrapper", "-- -v x -C a=b -- mine.sh".to_owned()),
        ("wrapper", "-e ROM -- dolphin-emu".to_owned()),
    ] {
        for (own, expected) in [
            ("-b -e ROM", format!("-b {BOTH} -e ROM")),
            (
                "-v Vulkan -C A.B.C=1 -e ROM",
                format!("-v Vulkan {ONE} -C A.B.C=1 -e ROM"),
            ),
        ] {
            assert_eq!(
                dolphin_in(exe, &format!("{front} {own}")),
                Some(format!("{front} {expected}")),
                "{exe} {front} {own}"
            );
        }
    }
    // The program is the target's own.
    for exe in [
        "dolphin-emu",
        "/usr/bin/dolphin-emu",
        "/opt/Dolphin.AppImage",
        "script",
    ] {
        assert_eq!(
            dolphin_in(exe, "-b -e ROM"),
            Some(format!("-b {BOTH} -e ROM"))
        );
    }
    // A folder is never one of Dolphin's options, even with no `--`.
    assert_eq!(
        dolphin_in("env", "-C /srv mine.sh -b -e ROM"),
        Some(format!("-C /srv mine.sh -b {BOTH} -e ROM"))
    );
    // Past its `--`, Dolphin reads no options.
    assert_eq!(
        dolphin_in("dolphin-emu", "-e ROM -- -v Vulkan"),
        Some(format!("{BOTH} -e ROM -- -v Vulkan"))
    );
}

#[test]
fn a_value_named_like_the_emulator_is_not_the_emulator() {
    assert_eq!(
        dolphin_in(
            "dolphin-emu",
            "-v Vulkan -C A.B.C=1 -u /x/dolphin-emu -b -e ROM"
        ),
        Some(format!(
            "-v Vulkan {ONE} -C A.B.C=1 -u /x/dolphin-emu -b -e ROM"
        ))
    );
    let args = words("--appendconfig /quit.cfg -s /saves/retroarch -L /c.so ROM");
    assert_eq!(
        Place::find(Emulator::RetroArch, "retroarch", &args, |arg| arg == "ROM"),
        Some(Place::RetroArch {
            core: 4,
            append: Some(0),
            share: None
        })
    );
    // A game can end like a program too.
    let rom = "/roms/x.AppImage";
    for (exe, line, at, renderer) in [
        ("env", format!("-v dolphin-emu -b -e {rom}"), 3, false),
        ("dolphin-emu", format!("-v OGL -b -e {rom}"), 3, true),
    ] {
        assert_eq!(
            Place::find(Emulator::Dolphin, exe, &words(&line), |arg| arg == rom),
            Some(Place::Dolphin { at, renderer }),
            "{exe} {line}"
        );
    }
}

#[test]
fn what_is_in_front_of_retroarch_keeps_its_own_options() {
    let app = "org.libretro.RetroArch";
    for (exe, front) in [
        ("wrapper", "-L /tmp/w.log -- retroarch".to_owned()),
        ("wrapper", "--appendconfig w.cfg -- retroarch".to_owned()),
        (
            "wrapper",
            "-L /tmp/w.log --appendconfig w.cfg -- mine.sh".to_owned(),
        ),
        ("wrapper", "-- inner -L x -- mine.sh".to_owned()),
        ("wrapper", "retroarch -L x /opt/bin/retroarch".to_owned()),
        ("setarch", "-L retroarch".to_owned()),
        ("setarch", "-L /opt/RetroArch.AppImage".to_owned()),
        ("flatpak", format!("run --filesystem ROM {app}")),
        ("flatpak", format!("run --env --appendconfig=x {app}")),
        (
            "wrapper",
            format!("-L x --appendconfig y flatpak run {app}"),
        ),
    ] {
        for (own, expected) in [
            ("-L core ROM", "--appendconfig FILE -L core ROM"),
            ("-L core -- ROM", "--appendconfig FILE -L core -- ROM"),
            (
                "--appendconfig q -L core ROM",
                "--appendconfig q|FILE -L core ROM",
            ),
        ] {
            assert_eq!(
                retroarch_in(exe, &format!("{front} {own}")),
                Some(format!("{front} {expected}")),
                "{exe} {front} {own}"
            );
        }
    }
    for exe in ["retroarch", "/usr/bin/retroarch", "/opt/RetroArch.AppImage"] {
        assert_eq!(
            retroarch_in(exe, "-L core -- ROM --appendconfig x").as_deref(),
            Some("--appendconfig FILE -L core -- ROM --appendconfig x")
        );
    }
}

/// What a Flatpak is given for itself never makes up for what its app isn't.
#[test]
fn a_flatpak_that_does_not_run_the_game_has_no_place() {
    assert_eq!(
        retroarch_in(
            "flatpak",
            "run --filesystem ROM org.libretro.RetroArch -L core.so"
        ),
        None
    );
    assert_eq!(
        dolphin_in(
            "flatpak",
            "run --env -e --cwd ROM org.DolphinEmu.dolphin-emu -b"
        ),
        None
    );
    // Nor does what's in front of it.
    assert_eq!(
        retroarch_in(
            "retroarch",
            "-L core ROM flatpak run org.libretro.RetroArch"
        ),
        None
    );
}
