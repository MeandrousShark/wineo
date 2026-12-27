use super::*;

fn emulation(emulator: &str, settings: &str) -> Emulation {
    toml::from_str(&format!(
        "emulator = '{emulator}'\nrom = '/roms/a'\n{settings}"
    ))
    .unwrap()
}

/// What applies, as `NAME=VALUE`, and what's ignored, by key.
fn both(emulator: &str, settings: &str) -> (Vec<String>, Vec<String>) {
    let settings = Settings::of(&emulation(emulator, settings));
    (
        settings
            .applied
            .iter()
            .map(|setting| format!("{}={}", setting.name, setting.value))
            .collect(),
        settings
            .ignored
            .iter()
            .map(|ignored| ignored.setting.config_key())
            .collect(),
    )
}

fn applies(emulator: &str, settings: &str, expected: &str) {
    assert_eq!(
        both(emulator, settings),
        (vec![expected.to_owned()], vec![]),
        "{emulator}: {settings}"
    );
}

/// The one reason `settings` is ignored.
fn reason(emulator: &str, settings: &str) -> Reason {
    let settings = Settings::of(&emulation(emulator, settings));
    let [ignored] = settings.ignored.as_slice() else {
        panic!("{settings:?}");
    };
    ignored.reason.clone()
}

#[test]
fn dolphin_gets_every_key_and_value_in_its_own_words() {
    for times in 1..=12 {
        applies(
            "dolphin",
            &format!("resolution = {times}"),
            &format!("Graphics.Settings.InternalResolution={times}"),
        );
    }
    for (setting, expected) in [
        ("renderer = 'vulkan'", "Dolphin.Core.GFXBackend=Vulkan"),
        ("renderer = 'opengl'", "Dolphin.Core.GFXBackend=OGL"),
        ("aspect_ratio = 'auto'", "Graphics.Settings.AspectRatio=0"),
        ("aspect_ratio = '16:9'", "Graphics.Settings.AspectRatio=1"),
        ("aspect_ratio = '4:3'", "Graphics.Settings.AspectRatio=2"),
        (
            "aspect_ratio = 'stretch'",
            "Graphics.Settings.AspectRatio=3",
        ),
        ("vsync = true", "Graphics.Hardware.VSync=True"),
        ("vsync = false", "Graphics.Hardware.VSync=False"),
    ] {
        applies("dolphin", setting, expected);
    }
}

#[test]
fn retroarch_gets_every_key_and_value_in_its_own_words() {
    for (setting, expected) in [
        ("renderer = 'vulkan'", "video_driver=vulkan"),
        ("renderer = 'opengl'", "video_driver=gl"),
        ("aspect_ratio = '4:3'", "aspect_ratio_index=0"),
        ("aspect_ratio = '16:9'", "aspect_ratio_index=1"),
        ("aspect_ratio = 'auto'", "aspect_ratio_index=22"),
        ("aspect_ratio = 'stretch'", "aspect_ratio_index=24"),
        ("vsync = true", "video_vsync=true"),
        ("vsync = false", "video_vsync=false"),
    ] {
        applies("retroarch", setting, expected);
    }
    assert_eq!(
        reason("retroarch", "resolution = 4"),
        Reason::Lacks(Emulator::RetroArch)
    );
}

#[test]
fn the_keys_come_before_the_options_in_one_order() {
    assert_eq!(
        both(
            "dolphin",
            "vsync = true\naspect_ratio = '4:3'\nrenderer = 'vulkan'\nresolution = 2\n\
             [options]\n\"Graphics.Settings.MSAA\" = '4'\n\"Dolphin.Core.CPUThread\" = 'False'\n"
        ),
        (
            [
                "Graphics.Settings.InternalResolution=2",
                "Dolphin.Core.GFXBackend=Vulkan",
                "Graphics.Settings.AspectRatio=2",
                "Graphics.Hardware.VSync=True",
                "Dolphin.Core.CPUThread=False",
                "Graphics.Settings.MSAA=4",
            ]
            .map(str::to_owned)
            .to_vec(),
            vec![]
        )
    );
}

#[test]
fn every_other_emulator_ignores_every_setting() {
    for emulator in [
        "cemu",
        "pcsx2",
        "duckstation",
        "ppsspp",
        "rpcs3",
        "melonds",
        "mgba",
        "xemu",
        "azahar",
        "custom",
        "eden",
    ] {
        assert_eq!(
            both(
                emulator,
                "resolution = 4\nrenderer = 'vulkan'\naspect_ratio = '4:3'\nvsync = true\n\
                 [options]\nvideo_smooth = 'true'\n"
            ),
            (
                vec![],
                [
                    "emulation.resolution",
                    "emulation.renderer",
                    "emulation.aspect_ratio",
                    "emulation.vsync",
                    "emulation.options.video_smooth",
                ]
                .map(str::to_owned)
                .to_vec()
            ),
            "{emulator}"
        );
    }
}

#[test]
fn a_value_wineo_does_not_know_is_ignored() {
    for value in [0, 13, 40, -1] {
        assert_eq!(
            reason("dolphin", &format!("resolution = {value}")),
            Reason::Value(Emulator::Dolphin, Key::Resolution, value.to_string())
        );
    }
    for emulator in [Emulator::Dolphin, Emulator::RetroArch] {
        for value in ["metal", "Vulkan", "OGL", "gl", ""] {
            assert_eq!(
                reason(emulator.id(), &format!("renderer = '{value}'")),
                Reason::Value(emulator, Key::Renderer, value.to_owned())
            );
        }
        for value in ["21:9", "Auto", "1", "4:3 "] {
            assert_eq!(
                reason(emulator.id(), &format!("aspect_ratio = '{value}'")),
                Reason::Value(emulator, Key::AspectRatio, value.to_owned())
            );
        }
    }
}

/// An option's reason, or None when it applies whole.
fn option(emulator: Emulator, name: &str, value: &str) -> Option<Reason> {
    let mut emulation = emulation(emulator.id(), "");
    emulation.options.insert(name.to_owned(), value.to_owned());
    let settings = Settings::of(&emulation);
    if let [applied] = settings.applied.as_slice() {
        assert_eq!(
            (applied.name.as_str(), applied.value.as_str()),
            (name, value)
        );
        assert!(settings.ignored.is_empty());
        return None;
    }
    Some(settings.ignored[0].reason.clone())
}

#[test]
fn an_option_name_has_the_emulators_own_shape() {
    use Emulator::{Dolphin, RetroArch};
    for name in [
        "Graphics.Settings.wideScreenHack",
        "Dolphin.Core.CPUThread",
        "Graphics.Enhancements.Post_2",
    ] {
        assert_eq!(option(Dolphin, name, "x"), None, "{name}");
    }
    for name in [
        "",
        "Settings.wideScreenHack",
        "SYSCONF.IPL.LNG",
        "graphics.Settings.MSAA",
        "Graphics.Settings",
        "Graphics..MSAA",
        "Graphics.Settings.",
        "Graphics.Settings.MSAA.x",
        "Graphics.Settings.MS AA",
        "Graphics.Settings.MSAA=4",
        "Graphics.Settings.MSAA#",
        "Graphics.[Settings].MSAA",
        "Graphics.Settings.MSAA;",
        "Graphics.Settings.\"MSAA\"",
        "Graphics.Settings.MSAA\n",
        "Graphics.Settings.M\u{e9}",
    ] {
        assert_eq!(
            option(Dolphin, name, "x"),
            Some(Reason::OptionName(Dolphin)),
            "{name:?}"
        );
    }
    for name in ["video_smooth", "input_player1_a", "0"] {
        assert_eq!(option(RetroArch, name, "x"), None, "{name}");
    }
    for name in [
        "",
        "Video_smooth",
        "video.smooth",
        "video-smooth",
        "video smooth",
        "video_smooth ",
        "video_smooth=",
        "video_smooth\nconfig_save_on_exit",
        "#include",
        "[video]",
        "video;",
        "\"video\"",
    ] {
        assert_eq!(
            option(RetroArch, name, "x"),
            Some(Reason::OptionName(RetroArch)),
            "{name:?}"
        );
    }
}

#[test]
fn an_option_value_arrives_whole_or_not_at_all() {
    use Emulator::{Dolphin, RetroArch};
    let (dolphin, retroarch) = ("Graphics.Settings.X", "video_x");
    for value in [" a b ", "#1", "a;b", "[x]", "'q'", "C:\\x", "a|b", "\u{e9}"] {
        assert_eq!(option(Dolphin, dolphin, value), None, "{value}");
        assert_eq!(option(RetroArch, retroarch, value), None, "{value}");
    }
    // What ends a value in one is plain text in the other.
    assert_eq!(option(Dolphin, dolphin, "\"q\""), None);
    assert_eq!(option(RetroArch, retroarch, "a=b"), None);
    assert_eq!(
        option(Dolphin, dolphin, "a=b"),
        Some(Reason::OptionValue(Dolphin))
    );
    assert_eq!(
        option(RetroArch, retroarch, "a\"b"),
        Some(Reason::OptionValue(RetroArch))
    );
    for (emulator, name) in [(Dolphin, dolphin), (RetroArch, retroarch)] {
        assert_eq!(option(emulator, name, ""), Some(Reason::OptionEmpty));
        for value in ["a\nb", "a\rb", "\t", "a\0", "\u{7f}"] {
            assert_eq!(
                option(emulator, name, value),
                Some(Reason::OptionValue(emulator)),
                "{value:?}"
            );
        }
    }
}

#[test]
fn what_reaches_past_one_game_is_never_an_option() {
    for (name, reason) in [
        ("config_save_on_exit", Reason::Managed),
        ("quit_on_close_content", Reason::Managed),
        ("core_options_path", Reason::Shared),
        ("global_core_options", Reason::Shared),
    ] {
        assert_eq!(
            option(Emulator::RetroArch, name, "true"),
            Some(reason),
            "{name}"
        );
    }
}

#[test]
fn a_set_key_covers_its_own_name_in_any_case() {
    for (emulator, set, name, key) in [
        (
            "dolphin",
            "resolution = 2",
            "Graphics.Settings.InternalResolution",
            Key::Resolution,
        ),
        (
            "dolphin",
            "renderer = 'vulkan'",
            "Dolphin.core.gfxbackend",
            Key::Renderer,
        ),
        (
            "dolphin",
            "aspect_ratio = '4:3'",
            "Graphics.Settings.AspectRatio",
            Key::AspectRatio,
        ),
        (
            "dolphin",
            "vsync = true",
            "Graphics.HARDWARE.vsync",
            Key::Vsync,
        ),
        (
            "retroarch",
            "renderer = 'vulkan'",
            "video_driver",
            Key::Renderer,
        ),
        (
            "retroarch",
            "aspect_ratio = '4:3'",
            "aspect_ratio_index",
            Key::AspectRatio,
        ),
        ("retroarch", "vsync = true", "video_vsync", Key::Vsync),
    ] {
        let options = format!("[options]\n\"{name}\" = 'glcore'\n");
        assert_eq!(
            reason(emulator, &format!("{set}\n{options}")),
            Reason::Covered(key),
            "{name}"
        );
        applies(emulator, &options, &format!("{name}=glcore"));
    }
}

#[test]
fn each_reason_says_what_the_emulator_takes() {
    use Emulator::{Dolphin, Mgba, RetroArch};
    for (reason, expected) in [
        (
            Reason::Lacks(RetroArch),
            "RetroArch games take only renderer, aspect_ratio, vsync, and options",
        ),
        (
            Reason::Lacks(Mgba),
            "only Dolphin and RetroArch games take settings",
        ),
        (
            Reason::Value(Dolphin, Key::Resolution, "40".to_owned()),
            "Dolphin takes 1 to 12, not `40`",
        ),
        (
            Reason::Value(RetroArch, Key::Renderer, "metal".to_owned()),
            "RetroArch takes vulkan or opengl, not `metal`",
        ),
        (
            Reason::Value(Dolphin, Key::AspectRatio, "a\nb".to_owned()),
            "Dolphin takes auto, 4:3, 16:9, or stretch, not `a\\nb`",
        ),
        (
            Reason::OptionName(Dolphin),
            "a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`",
        ),
        (
            Reason::OptionName(RetroArch),
            "a RetroArch option has only lowercase letters, digits, and `_`",
        ),
        (Reason::OptionEmpty, "its value is empty"),
        (
            Reason::OptionValue(Dolphin),
            "its value can't have `=` or control characters",
        ),
        (
            Reason::OptionValue(RetroArch),
            "its value can't have `\"` or control characters",
        ),
        (Reason::Managed, "wineo manages it"),
        (Reason::Shared, "it would change other games' options too"),
        (
            Reason::Covered(Key::AspectRatio),
            "`emulation.aspect_ratio` is set, and is the same setting",
        ),
    ] {
        assert_eq!(reason.text().to_string(), expected);
    }
}

#[test]
fn each_emulator_offers_its_own_keys_and_values() {
    let numbers = [
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
    ];
    let shapes = ["auto", "4:3", "16:9", "stretch"];
    let offered = |emulator: Emulator| Key::ALL.map(|key| emulator.setting_values(key));
    assert_eq!(
        offered(Emulator::Dolphin),
        [
            Some(numbers.to_vec()),
            Some(vec!["vulkan", "opengl"]),
            Some(shapes.to_vec()),
            Some(vec!["true", "false"]),
        ]
    );
    assert_eq!(
        offered(Emulator::RetroArch),
        [
            None,
            Some(vec!["vulkan", "opengl"]),
            Some(shapes.to_vec()),
            Some(vec!["true", "false"]),
        ]
    );
    let taking: Vec<Emulator> = Emulator::BUILT_IN
        .into_iter()
        .chain([Emulator::Other])
        .filter(|emulator| {
            let takes = emulator.takes_settings();
            assert_eq!(takes, offered(*emulator) != [None, None, None, None]);
            takes
        })
        .collect();
    assert_eq!(taking, [Emulator::Dolphin, Emulator::RetroArch]);
}
