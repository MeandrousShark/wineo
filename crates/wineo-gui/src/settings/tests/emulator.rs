//! An emulated game's own settings: what the section shows, what a save
//! writes, and that a hand-edited file is never changed or held up by it.

use iced::keyboard::{Modifiers, key::Named};
use iced::widget::Id;
use iced::{Rectangle, Size};
use wineo_core::capabilities::Capabilities;
use wineo_core::emulator::Key;

use super::buttons::{TALL, clicks, lands, walks};
use super::choice::{Window, environment_window};
use super::*;
use crate::settings::emulator::Edit;

const DOLPHIN: &str = "# my game
kind = 'native' # mine

[emulation]
emulator = 'dolphin' # by hand
system = 'gamecube'
rom = '/roms/prime.rvz'
";
const RETROARCH: &str = "kind = 'native'

[emulation]
emulator = 'retroarch'
rom = '/roms/metroid.sfc'
";
const NEW_NAME: &str = "settings-emulator-option-new-name";
const NEW_VALUE: &str = "settings-emulator-option-new-value";
const ADD: &str = "settings-emulator-option-add";

fn text(paths: &Paths) -> String {
    fs::read_to_string(paths.environment_config("game")).unwrap()
}

fn edit(page: &mut Page, paths: &Paths, edit: Edit) {
    let _ = page.update(paths, Event::Emulator(edit));
}

fn set(page: &mut Page, paths: &Paths, key: Key, typed: Option<&str>) {
    edit(page, paths, Edit::Key(key, typed.map(str::to_owned)));
}

fn add(page: &mut Page, paths: &Paths, name: &str, value: &str) {
    edit(page, paths, Edit::NewName(name.into()));
    edit(page, paths, Edit::NewValue(value.into()));
    edit(page, paths, Edit::Add);
}

fn open(text: &str) -> (tempfile::TempDir, Paths, Page) {
    let (root, paths) = setup();
    write(&paths, text);
    let page = page(&paths);
    (root, paths, page)
}

fn values(page: &Page) -> &form::EmulatorValues {
    editor(page).form.draft.emulation.as_ref().unwrap()
}

fn options(page: &Page) -> Vec<(&str, &str)> {
    values(page)
        .options
        .iter()
        .map(|row| (row.key.as_str(), row.value.as_str()))
        .collect()
}

/// The words of each text in the section titled `title`, up to Tags, and
/// what its fields and dropdowns hold.
fn section(page: &Page, paths: &Paths, title: &str) -> Vec<String> {
    let texts = page_texts(page, paths);
    let from = texts
        .iter()
        .position(|text| text == title)
        .unwrap_or_else(|| panic!("no {title} in {texts:?}"));
    texts[from..]
        .iter()
        .take_while(|text| *text != "Tags")
        .cloned()
        .collect()
}

fn shows_no_section(page: &Page, paths: &Paths) {
    assert!(editor(page).emulator_section().is_none());
    let texts = page_texts(page, paths);
    for absent in ["VSync", "Extra options", "Dolphin", "RetroArch", "Cemu"] {
        assert!(!texts.iter().any(|text| text == absent), "{texts:?}");
    }
}

/// Saves the draft and lands the reload, so the page reads what was written.
fn save_and_reload(page: &mut Page, paths: &Paths) {
    assert!(page.can_save(), "{:?}", page.problem());
    let applied = apply(page, paths);
    assert!(applied.failed.is_none(), "{:?}", applied.failed);
    saved(page, paths, &[], None);
    land(page, paths);
    assert!(!page.is_dirty(), "{:?}", editor(page).form.edits());
}

#[test]
fn the_section_is_named_for_its_emulator_and_offers_what_that_takes() {
    let (_root, paths, page) = open(DOLPHIN);
    let texts = page_texts(&page, &paths);
    let at = |wanted: &str| texts.iter().position(|text| text == wanted).unwrap();
    assert!(at("Launch") < at("Dolphin") && at("Dolphin") < at("Tags"));
    assert_eq!(
        section(&page, &paths, "Dolphin"),
        [
            "Dolphin",
            "Resolution",
            "Renderer",
            "Aspect ratio",
            "VSync",
            "Default uses Dolphin's own setting. If Dolphin has settings saved for this game, those win.",
            "Extra options",
            "Names are as in Dolphin.ini and GFX.ini, like Dolphin.Core.DSPHLE or Graphics.Settings.wideScreenHack.",
            "+",
        ]
    );
    let labels = |page: &Page, key| -> Vec<String> {
        values(page)
            .choices(key)
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(
        labels(&page, Key::Resolution),
        [
            "Default", "Native", "2x", "3x", "4x", "5x", "6x", "7x", "8x", "9x", "10x", "11x",
            "12x"
        ]
    );
    let (_root, paths, retroarch) = open(RETROARCH);
    assert_eq!(
        section(&retroarch, &paths, "RetroArch"),
        [
            "RetroArch",
            "Renderer",
            "Aspect ratio",
            "VSync",
            "Resolution is in RetroArch's core options.",
            "Default uses RetroArch's own setting. If RetroArch has settings saved for this game, those win.",
            "Extra options",
            "Names are as in retroarch.cfg, like video_smooth.",
            "+",
        ]
    );
    for page in [&page, &retroarch] {
        assert_eq!(labels(page, Key::Renderer), ["Default", "Vulkan", "OpenGL"]);
        assert_eq!(
            labels(page, Key::AspectRatio),
            ["Default", "Automatic", "4:3", "16:9", "Stretch"]
        );
        assert_eq!(labels(page, Key::Vsync), ["Default", "On", "Off"]);
    }
}

#[test]
fn the_options_note_keeps_the_emulators_own_names_in_every_language() {
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            let dolphin = tr!("settings-emulator-options-note-dolphin");
            for name in [
                "Dolphin.ini",
                "GFX.ini",
                "Dolphin.Core.DSPHLE",
                "Graphics.Settings.wideScreenHack",
            ] {
                assert!(dolphin.contains(name), "{}: {dolphin}", language.tag);
            }
            let retroarch = tr!("settings-emulator-options-note-retroarch");
            for name in ["retroarch.cfg", "video_smooth"] {
                assert!(retroarch.contains(name), "{}: {retroarch}", language.tag);
            }
        });
    }
}

#[test]
fn games_without_settings_of_their_own_have_no_section() {
    for config in [
        GAME.to_owned(),
        NATIVE_GAME.to_owned(),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\n".to_owned(),
        DOLPHIN.replace("'dolphin'", "'cemu'"),
        DOLPHIN.replace("'dolphin'", "'someday-emu'"),
    ] {
        let (_root, paths, mut page) = open(&config);
        shows_no_section(&page, &paths);
        // Nor does an edit that comes anyway do anything.
        set(&mut page, &paths, Key::Vsync, Some("true"));
        add(&mut page, &paths, "Graphics.Settings.MSAA", "4");
        assert!(!page.is_dirty(), "{config}");
    }
}

#[test]
fn a_mac_shows_no_section_and_keeps_the_settings() {
    let (_root, paths) = setup();
    let config = format!("{DOLPHIN}resolution = 40\nvsync = true\n");
    write(&paths, &config);
    let mut page = Page::new_on("game".into(), 1, Capabilities::MACOS);
    let _ = page.reload(&paths, Mode::Replace);
    land(&mut page, &paths);
    shows_no_section(&page, &paths);
    set(&mut page, &paths, Key::Vsync, None);
    assert!(!page.is_dirty());
    let _ = page.update(&paths, Event::Title("Prime".into()));
    save_and_reload(&mut page, &paths);
    assert_eq!(
        text(&paths),
        config.replace(
            "kind = 'native' # mine\n",
            "kind = 'native' # mine\ntitle = \"Prime\"\nschema_version = 1\n"
        )
    );
}

#[test]
fn one_dropdown_saves_only_its_key_and_default_unsets_it() {
    for (key, typed, line) in [
        (Key::Resolution, "4", "resolution = 4\n"),
        (Key::Renderer, "opengl", "renderer = \"opengl\"\n"),
        (Key::AspectRatio, "16:9", "aspect_ratio = \"16:9\"\n"),
        (Key::Vsync, "false", "vsync = false\n"),
    ] {
        let (_root, paths, mut page) = open(DOLPHIN);
        set(&mut page, &paths, key, Some(typed));
        assert_eq!(page.changes(), 1);
        let config_key = format!("emulation.{}", key.name());
        let edits = editor(&page).form.edits();
        assert_eq!(edits.pairs, [(config_key.clone(), typed.to_owned())]);
        assert!(edits.unset.is_empty());
        save_and_reload(&mut page, &paths);
        let written = text(&paths);
        let expected = DOLPHIN.replace(
            "kind = 'native' # mine\n",
            "kind = 'native' # mine\nschema_version = 1\n",
        ) + line;
        assert_eq!(written, expected);
        // Picking it and going back again is no change.
        set(&mut page, &paths, key, None);
        assert!(page.is_dirty());
        set(&mut page, &paths, key, Some(typed));
        assert!(!page.is_dirty());
        set(&mut page, &paths, key, None);
        let edits = editor(&page).form.edits();
        assert!(edits.pairs.is_empty());
        assert_eq!(edits.unset, [config_key]);
        save_and_reload(&mut page, &paths);
        assert_eq!(text(&paths), expected.replace(line, ""));
    }
}

#[test]
fn options_are_added_renamed_changed_and_removed() {
    let (_root, paths, mut page) = open(DOLPHIN);
    add(
        &mut page,
        &paths,
        "Graphics.Settings.wideScreenHack",
        "True",
    );
    add(&mut page, &paths, "Graphics.Settings.MSAA", "a # b");
    assert_eq!(editor(&page).new_option, EnvRow::default());
    assert_eq!(page.changes(), 2);
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert!(
        written.ends_with(
            "\n[emulation.options]\n\"Graphics.Settings.MSAA\" = \"a # b\"\n\"Graphics.Settings.wideScreenHack\" = \"True\"\n"
        ),
        "{written}"
    );

    edit(
        &mut page,
        &paths,
        Edit::OptionName(0, "Graphics.Settings.SSAA".into()),
    );
    edit(&mut page, &paths, Edit::OptionValue(1, "False".into()));
    let edits = editor(&page).form.edits();
    assert_eq!(
        edits.pairs,
        [
            (
                "emulation.options.Graphics.Settings.SSAA".to_owned(),
                "a # b".to_owned()
            ),
            (
                "emulation.options.Graphics.Settings.wideScreenHack".to_owned(),
                "False".to_owned()
            ),
        ]
    );
    assert_eq!(edits.unset, ["emulation.options.Graphics.Settings.MSAA"]);
    save_and_reload(&mut page, &paths);

    edit(&mut page, &paths, Edit::OptionRemove(1));
    edit(&mut page, &paths, Edit::OptionRemove(0));
    // A press that comes late has nothing to remove.
    edit(&mut page, &paths, Edit::OptionRemove(0));
    assert_eq!(page.changes(), 2);
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert!(!written.contains("options"), "{written}");
    assert!(written.contains("[emulation]"), "{written}");
}

#[test]
fn a_new_option_waits_for_a_name_and_value_that_would_work() {
    let (_root, paths, mut page) = open(&format!(
        "{DOLPHIN}vsync = true\n[emulation.options]\n'Graphics.Settings.MSAA' = '4'\n"
    ));
    for (name, value, says) in [
        ("", "True", None),
        // A value that isn't typed yet is no mistake.
        ("Graphics.Settings.SSAA", "", None),
        (
            "SYSCONF.IPL.LNG",
            "1",
            Some(
                "SYSCONF.IPL.LNG would be ignored: a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`.",
            ),
        ),
        (
            "Graphics.Settings.SSAA",
            "a=b",
            Some(
                "Graphics.Settings.SSAA would be ignored: its value can't have `=` or control characters.",
            ),
        ),
        (
            "graphics.hardware.vsync",
            "True",
            Some(
                "graphics.hardware.vsync would be ignored: a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`.",
            ),
        ),
        (
            "Graphics.Hardware.Vsync",
            "True",
            Some(
                "Graphics.Hardware.Vsync would be ignored: `emulation.vsync` is set, and is the same setting.",
            ),
        ),
        (
            "Graphics.Settings.MSAA",
            "8",
            Some("Duplicate option \"Graphics.Settings.MSAA\"."),
        ),
    ] {
        add(&mut page, &paths, name, value);
        assert_eq!(options(&page).len(), 1, "{name}");
        assert_eq!(editor(&page).new_option.key, name);
        let texts = section(&page, &paths, "Dolphin");
        assert_eq!(texts.last().map(String::as_str), says.or(Some("+")));
        // Nothing half typed holds up another change.
        assert!(!page.is_dirty() && page.problem().is_none());
    }
    // RetroArch has its own rules.
    let (_root, paths, mut page) = open(RETROARCH);
    for (name, value) in [
        ("video_smooth", "a\"b"),
        ("Graphics.Settings.MSAA", "4"),
        ("config_save_on_exit", "true"),
    ] {
        add(&mut page, &paths, name, value);
        assert!(options(&page).is_empty(), "{name}");
    }
    add(&mut page, &paths, "video_smooth", "a=b");
    assert_eq!(options(&page), [("video_smooth", "a=b")]);
}

/// One of everything a hand edit can leave ignored in Dolphin.
fn hand_edited() -> String {
    format!(
        "{DOLPHIN}resolution = 40 # big
renderer = 'metal'
aspect_ratio = '21:9'
vsync = true

[emulation.options]
'Graphics.Hardware.VSync' = 'False'
'Graphics.Settings.MSAA' = '' # none
\"Graphics.Settings.SSAA\" = \"a\\nb\"
'bad name' = 'x'
"
    )
}

#[test]
fn a_hand_edited_file_shows_as_written_and_never_holds_up_a_save() {
    let config = hand_edited();
    let (_root, paths, mut page) = open(&config);
    assert_eq!(
        Key::ALL.map(|key| values(&page).value(key).to_string()),
        ["40", "metal", "21:9", "On"]
    );
    let texts = section(&page, &paths, "Dolphin");
    let ignored: Vec<_> = texts
        .iter()
        .filter(|text| text.starts_with("Ignored: "))
        .collect();
    assert_eq!(
        ignored,
        [
            "Ignored: Dolphin takes 1 to 12, not `40`.",
            "Ignored: Dolphin takes vulkan or opengl, not `metal`.",
            "Ignored: Dolphin takes auto, 4:3, 16:9, or stretch, not `21:9`.",
            "Ignored: `emulation.vsync` is set, and is the same setting.",
            "Ignored: its value is empty.",
            "Ignored: its value can't have `=` or control characters.",
            "Ignored: a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`.",
        ]
    );
    assert!(!page.is_dirty());
    let _ = page.update(&paths, Event::Title("Prime".into()));
    save_and_reload(&mut page, &paths);
    let rest = config.split_once("[emulation]").unwrap().1;
    assert!(text(&paths).ends_with(rest), "{}", text(&paths));

    // Each can be cleared.
    for key in [Key::Resolution, Key::Renderer, Key::AspectRatio] {
        set(&mut page, &paths, key, None);
        save_and_reload(&mut page, &paths);
        assert!(!text(&paths).contains(&format!("{} =", key.name())));
    }
    for _ in 0..4 {
        edit(&mut page, &paths, Edit::OptionRemove(0));
        save_and_reload(&mut page, &paths);
    }
    let written = text(&paths);
    assert!(written.ends_with("vsync = true\n"), "{written}");
    assert!(!written.contains("options"), "{written}");
}

#[test]
fn a_bad_row_holds_up_save_only_once_its_changed() {
    let (_root, paths, mut page) = open(&hand_edited());
    let changed = |page: &mut Page, change: Edit, says: &str| {
        edit(page, &paths, change);
        assert!(page.is_dirty() && !page.can_save());
        assert_eq!(page.problem().as_deref(), Some(says));
        assert!(section(page, &paths, "Dolphin").iter().any(|t| t == says));
        let _ = page.update(&paths, Event::Revert);
        assert!(!page.is_dirty() && page.problem().is_none());
    };
    changed(
        &mut page,
        Edit::OptionValue(3, "y".into()),
        "bad name would be ignored: a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`.",
    );
    changed(
        &mut page,
        Edit::OptionValue(0, "True".into()),
        "Graphics.Hardware.VSync would be ignored: `emulation.vsync` is set, and is the same setting.",
    );
    changed(
        &mut page,
        Edit::OptionName(3, String::new()),
        "Name can't be empty.",
    );
    changed(
        &mut page,
        Edit::OptionName(3, "Graphics.Settings.MSAA".into()),
        "Duplicate option \"Graphics.Settings.MSAA\".",
    );
    // Clearing the key makes its option count again.
    set(&mut page, &paths, Key::Vsync, None);
    edit(&mut page, &paths, Edit::OptionValue(0, "True".into()));
    save_and_reload(&mut page, &paths);
    // Setting it back leaves the option in the file ignored, as `set` does.
    set(&mut page, &paths, Key::Vsync, Some("true"));
    save_and_reload(&mut page, &paths);
}

#[test]
fn two_options_with_one_name_hold_up_save_whichever_was_edited() {
    for (index, name) in [(0, "Graphics.Settings.SSAA"), (1, "Graphics.Settings.MSAA")] {
        let (_root, paths, mut page) = open(FULL);
        edit(&mut page, &paths, Edit::OptionName(index, name.into()));
        assert!(!page.can_save());
        assert_eq!(page.problem(), Some(format!("Duplicate option {name:?}.")));
        // Under the second of them.
        assert_eq!(
            section(&page, &paths, "Dolphin")
                .iter()
                .filter(|text| text.starts_with("Duplicate"))
                .count(),
            1
        );
    }
}

#[test]
fn another_emulators_leftovers_show_only_to_be_cleared() {
    let config = DOLPHIN.replace("'dolphin'", "'cemu'")
        + "resolution = 4\nvsync = true\n[emulation.options]\n'Graphics.Settings.MSAA' = '4'\n";
    let (_root, paths, mut page) = open(&config);
    assert_eq!(
        section(&page, &paths, "Cemu"),
        [
            "Cemu",
            "Ignored: only Dolphin and RetroArch games take settings.",
            "Resolution",
            "4",
            "Remove",
            "VSync",
            "true",
            "Remove",
            "Extra options",
            "x",
        ]
    );
    assert!(!page.is_dirty() && page.problem().is_none());
    // There's nothing to set here, only to clear.
    set(&mut page, &paths, Key::Resolution, Some("5"));
    edit(&mut page, &paths, Edit::OptionValue(0, "8".into()));
    add(&mut page, &paths, "Graphics.Settings.SSAA", "True");
    assert!(!page.is_dirty());
    set(&mut page, &paths, Key::Resolution, None);
    set(&mut page, &paths, Key::Vsync, None);
    assert!(editor(&page).emulator_section().is_some());
    edit(&mut page, &paths, Edit::OptionRemove(0));
    shows_no_section(&page, &paths);
    assert_eq!(page.changes(), 3);
    let _ = page.update(&paths, Event::Revert);
    assert!(editor(&page).emulator_section().is_some());
    set(&mut page, &paths, Key::Resolution, None);
    set(&mut page, &paths, Key::Vsync, None);
    edit(&mut page, &paths, Edit::OptionRemove(0));
    save_and_reload(&mut page, &paths);
    shows_no_section(&page, &paths);
    assert!(text(&paths).ends_with("rom = '/roms/prime.rvz'\n"));

    // An emulator this wineo doesn't know has the app's own name for one.
    let (_root, paths, page) = open(&config.replace("'cemu'", "'someday-emu'"));
    assert_eq!(section(&page, &paths, "Emulated")[0], "Emulated");
}

#[test]
fn a_resolution_left_in_retroarch_has_a_row_of_its_own() {
    let (_root, paths, mut page) = open(&format!("{RETROARCH}resolution = 4\n"));
    assert_eq!(
        section(&page, &paths, "RetroArch")[..5],
        [
            "RetroArch",
            "Resolution",
            "4",
            "Remove",
            "Ignored: RetroArch games take only renderer, aspect_ratio, vsync, and options.",
        ]
    );
    set(&mut page, &paths, Key::Resolution, None);
    assert_eq!(section(&page, &paths, "RetroArch")[1], "Renderer");
    save_and_reload(&mut page, &paths);
    assert!(!text(&paths).contains("resolution"));
}

#[test]
fn leaving_and_outside_changes_treat_it_like_the_other_sections() {
    let (_root, paths, mut page) = open(DOLPHIN);
    // Typed but not added isn't an edit, and a quiet reload keeps it.
    edit(&mut page, &paths, Edit::NewName("Graphics.".into()));
    assert!(!page.is_dirty());
    write(&paths, &format!("{DOLPHIN}resolution = 2\n"));
    check(&mut page, &paths);
    land(&mut page, &paths);
    assert_eq!(values(&page).value(Key::Resolution).to_string(), "2x");
    assert_eq!(editor(&page).new_option.key, "Graphics.");

    set(&mut page, &paths, Key::Resolution, Some("3"));
    let step = page.update(&paths, Event::Back);
    assert!(!step.close && page.leave_prompt);
    let _ = page.update(&paths, Event::KeepEditing);
    write(&paths, &RETROARCH.replace("sfc'", "sfc'\nvsync = true"));
    check(&mut page, &paths);
    assert!(page.changed_on_disk && !page.can_save());
    assert_eq!(values(&page).value(Key::Resolution).to_string(), "3x");
    let _ = page.update(&paths, Event::Reload);
    land(&mut page, &paths);
    assert!(!page.is_dirty());
    assert_eq!(values(&page).value(Key::Vsync).to_string(), "On");
    assert_eq!(section(&page, &paths, "RetroArch")[0], "RetroArch");
    assert_eq!(editor(&page).new_option, EnvRow::default());

    edit(&mut page, &paths, Edit::NewName("video_".into()));
    set(&mut page, &paths, Key::Vsync, None);
    let _ = page.update(&paths, Event::Revert);
    assert!(!page.is_dirty());
    assert_eq!(values(&page).value(Key::Vsync).to_string(), "On");
    assert_eq!(editor(&page).new_option, EnvRow::default());
}

#[test]
fn edits_kept_over_a_new_emulator_follow_its_rules() {
    // A save that failed partway reads the file back under the edits.
    let failed = |page: &mut Page, paths: &Paths| {
        saved(page, paths, &[], Some("it broke"));
        land(page, paths);
    };
    let (_root, paths, mut page) = open(DOLPHIN);
    set(&mut page, &paths, Key::Resolution, Some("3"));
    write(&paths, RETROARCH);
    failed(&mut page, &paths);
    assert_eq!(page.changes(), 1);
    assert_eq!(
        page.problem().as_deref(),
        Some(
            "Resolution would be ignored: RetroArch games take only renderer, aspect_ratio, vsync, and options."
        )
    );
    assert_eq!(section(&page, &paths, "RetroArch")[2], "3");
    // The table going takes the edits with it.
    write(&paths, NATIVE_GAME);
    failed(&mut page, &paths);
    assert!(!page.is_dirty());
    shows_no_section(&page, &paths);
}

#[test]
fn a_page_thats_saving_takes_no_edits() {
    let (_root, paths, mut page) = open(DOLPHIN);
    page.saving = true;
    set(&mut page, &paths, Key::Vsync, Some("true"));
    add(&mut page, &paths, "Graphics.Settings.MSAA", "4");
    assert!(!page.is_dirty());
    assert_eq!(editor(&page).new_option, EnvRow::default());
}

const FULL: &str = "kind = 'native'
[emulation]
emulator = 'dolphin'
rom = '/roms/prime.rvz'
[emulation.options]
'Graphics.Settings.MSAA' = '4'
'Graphics.Settings.SSAA' = 'True'
\"Graphics.Settings.Tab\" = \"a\\tb\"
";

#[test]
fn tab_walks_the_section() {
    let before = [
        view::BACK_ID,
        "field",
        "settings-gamemode",
        "settings-mangohud",
        "settings-gamescope",
    ];
    let after = [
        "settings-tags-input",
        "settings-env-new-name",
        "field",
        "field",
        "field",
        "field",
        "settings-add-target",
    ];
    let walk = |config: &str, new: &[Edit], section: &[&str], footer: &[&str]| {
        let (_root, _paths, mut window) = environment_window(config, TALL);
        for edit in new {
            window.update(Message::Settings(Event::Emulator(edit.clone())));
        }
        walks(
            &mut window,
            &[&before[..], section, &after, footer].concat(),
        );
    };
    walk(
        FULL,
        &[
            Edit::NewName("Graphics.Settings.New".into()),
            Edit::NewValue("1".into()),
        ],
        &[
            "settings-emulator-resolution",
            "settings-emulator-renderer",
            "settings-emulator-aspect_ratio",
            "settings-emulator-vsync",
            "settings-emulator-option-0-name",
            "settings-emulator-option-0-value",
            "settings-emulator-option-0-remove",
            "settings-emulator-option-1-name",
            "settings-emulator-option-1-value",
            "settings-emulator-option-1-remove",
            // Its fields can't hold the tab in it.
            "settings-emulator-option-2-remove",
            NEW_NAME,
            NEW_VALUE,
            ADD,
        ],
        &[],
    );
    walk(
        &format!("{RETROARCH}resolution = 4\n"),
        &[],
        &[
            "settings-emulator-resolution-remove",
            "settings-emulator-renderer",
            "settings-emulator-aspect_ratio",
            "settings-emulator-vsync",
            NEW_NAME,
            NEW_VALUE,
        ],
        &[],
    );
    walk(
        &FULL.replace("'dolphin'", "'cemu'\nvsync = true"),
        &[],
        &[
            "settings-emulator-vsync-remove",
            "settings-emulator-option-0-remove",
            "settings-emulator-option-1-remove",
            "settings-emulator-option-2-remove",
        ],
        &[],
    );
}

#[test]
fn a_dropdown_picks_from_the_keyboard_and_keeps_focus() {
    let (_root, _paths, mut window) = environment_window(DOLPHIN, TALL);
    window.focus("settings-emulator-vsync");
    window.key(Named::Enter);
    assert_eq!(window.highlighted(), Some("Default"));
    window.letter("o", Modifiers::empty());
    assert_eq!(window.highlighted(), Some("On"));
    window.key(Named::Enter);
    assert_eq!(values(window.page()).value(Key::Vsync).to_string(), "On");
    assert_eq!(window.focused(), Some(Id::new("settings-emulator-vsync")));
}

#[test]
fn adding_and_clearing_moves_focus_along_the_section() {
    let (_root, _paths, mut window) = environment_window(FULL, TALL);
    let new = |window: &mut Window| {
        for edit in [
            Edit::NewName("Graphics.Settings.New".into()),
            Edit::NewValue("1".into()),
        ] {
            window.update(Message::Settings(Event::Emulator(edit)));
        }
    };
    let first = "settings-emulator-option-0-remove";
    new(&mut window);
    lands(&mut window, ADD, Some("settings-emulator-option-3-name"));
    lands(&mut window, first, Some(first));
    lands(
        &mut window,
        "settings-emulator-option-2-remove",
        Some(NEW_NAME),
    );
    assert_eq!(options(window.page()).len(), 2);
    new(&mut window);
    clicks(&mut window, ADD);
    clicks(&mut window, first);
    assert_eq!(options(window.page()).len(), 2);
    // Enter in either field adds it too, and typing goes on in its row.
    new(&mut window);
    window.focus(NEW_VALUE);
    window.update(Message::Settings(Event::Emulator(Edit::NewName(
        "Graphics.Settings.Newer".into(),
    ))));
    window.key(Named::Enter);
    assert_eq!(options(window.page()).len(), 3);
    assert_eq!(
        window.focused(),
        Some(Id::new("settings-emulator-option-2-value"))
    );

    let (_root, _paths, mut window) =
        environment_window(&format!("{RETROARCH}resolution = 4\n"), TALL);
    lands(
        &mut window,
        "settings-emulator-resolution-remove",
        Some("settings-emulator-renderer"),
    );
    let config = FULL.replace("'dolphin'", "'cemu'\nresolution = 4\nvsync = true");
    let (_root, _paths, mut window) = environment_window(&config, TALL);
    for (id, next) in [
        (
            "settings-emulator-resolution-remove",
            "settings-emulator-vsync-remove",
        ),
        ("settings-emulator-vsync-remove", first),
        (first, first),
        (first, first),
        (first, "settings-tags-input"),
    ] {
        lands(&mut window, id, Some(next));
    }
    assert!(editor(window.page()).emulator_section().is_none());
}

#[test]
fn clearing_the_last_row_goes_to_the_next_stop() {
    let cemu = DOLPHIN.replace("'dolphin'", "'cemu'");
    for (rows, last) in [
        ("vsync = true\n", "settings-emulator-vsync-remove"),
        (
            "[emulation.options]\n'a' = 'b'\n",
            "settings-emulator-option-0-remove",
        ),
    ] {
        for (tags, next) in [
            ("", "settings-tags-input"),
            ("tags = ['rpg', 'wii']\n", "settings-tags-remove-0"),
        ] {
            let config = format!("{tags}{cemu}{rows}");
            let (_root, _paths, mut window) = environment_window(&config, TALL);
            // What Tab goes to from there is what follows once it's gone.
            window.focus(last);
            window.key(Named::Tab);
            assert_eq!(window.focused(), Some(Id::new(next)));
            lands(&mut window, last, Some(next));
            assert!(editor(window.page()).emulator_section().is_none());
        }
    }
}

/// iced drops control characters from a paste, but not from what an input
/// method hands over.
#[test]
fn a_control_character_put_in_a_field_can_be_taken_out_again() {
    use iced::advanced::input_method;
    for part in ["name", "value"] {
        let (_root, _paths, mut window) = environment_window(FULL, TALL);
        let field = format!("settings-emulator-option-0-{part}");
        let read = |window: &Window| {
            let row = &values(window.page()).options[0];
            if part == "name" { &row.key } else { &row.value }.clone()
        };
        let before = read(&window);
        window.focus(field.clone());
        window.event(iced::Event::InputMethod(input_method::Event::Commit(
            "\t".into(),
        )));
        assert!(read(&window).contains('\t'), "{:?}", read(&window));
        let says = window.page().problem().unwrap();
        assert!(says.contains("would be ignored"), "{says}");
        assert!(!window.page().can_save());
        // Both of the row's fields are still stops, and typing keeps the tab.
        let stops: Vec<_> = window
            .stops()
            .into_iter()
            .filter_map(|(id, _)| id)
            .collect();
        for part in ["name", "value"] {
            let id = Id::from(format!("settings-emulator-option-0-{part}"));
            assert!(stops.contains(&id), "{part}");
        }
        assert_eq!(window.focused(), Some(Id::from(field)));
        window.letter("z", Modifiers::empty());
        assert!(read(&window).contains("\tz"), "{:?}", read(&window));
        window.key(Named::Backspace);
        window.key(Named::Backspace);
        assert_eq!(read(&window), before);
        assert!(!window.page().is_dirty() && window.page().problem().is_none());
    }
}

#[test]
fn a_problem_coming_or_going_leaves_the_focus_below_it_alone() {
    let (_root, _paths, mut window) = environment_window(FULL, TALL);
    let below = "settings-emulator-option-1-value";
    window.focus(below);
    for edit in [
        Edit::OptionName(0, "bad".into()),
        Edit::OptionName(0, "Graphics.Settings.MSAA".into()),
        Edit::Key(Key::Vsync, Some("true".into())),
        Edit::Key(Key::Vsync, None),
    ] {
        window.update(Message::Settings(Event::Emulator(edit.clone())));
        assert_eq!(window.focused(), Some(Id::new(below)), "{edit:?}");
    }
    // Nor does a dropdown lose it when its own problem goes.
    let (_root, _paths, mut window) = environment_window(&hand_edited(), TALL);
    window.focus("settings-emulator-resolution");
    window.update(Message::Settings(Event::Emulator(Edit::Key(
        Key::Resolution,
        None,
    ))));
    assert_eq!(
        window.focused(),
        Some(Id::new("settings-emulator-resolution"))
    );
    // Or a field when a row above it is cleared.
    let (_root, _paths, mut window) =
        environment_window(&format!("{RETROARCH}resolution = 4\n"), TALL);
    window.focus("settings-emulator-option-new-name");
    window.update(Message::Settings(Event::Emulator(Edit::Key(
        Key::Resolution,
        None,
    ))));
    assert_eq!(
        window.focused(),
        Some(Id::new("settings-emulator-option-new-name"))
    );
}

/// The section's texts at `width`, checked to be inside the page, whole, and
/// clear of each other.
fn texts_fit(page: &Page, paths: &Paths, width: f32, place: &str) {
    let shown = crate::layout_probe::shown(
        page.view(paths, crate::theme::Palette::DARK),
        Size::new(width, 6000.0),
    );
    let title = crate::settings::emulator::title(values(page));
    let at = |title: &str| shown.iter().position(|shown| shown.text == title).unwrap();
    let section = &shown[at(&title)..at(&tr!("settings-section-tags"))];
    assert!(section.len() > 8, "{place}: {section:?}");
    for (index, one) in section.iter().enumerate() {
        let Rectangle { x, width: wide, .. } = one.bounds;
        assert!(x >= 0.0 && x + wide <= width, "{place}: {one:?}");
        // The pseudo-locale pads with one long word that no language has.
        assert!(
            place == "en-x-pseudo" || one.line <= wide + 0.5,
            "{place}: {one:?}"
        );
        for other in &section[..index] {
            assert!(
                one.bounds.intersection(&other.bounds).is_none(),
                "{place}: {one:?} over {other:?}"
            );
        }
    }
}

/// Every control of the section, each with its id's name, at `width`.
fn controls(config: &str, width: f32) -> Vec<(String, Rectangle)> {
    let (_root, _paths, mut window) = environment_window(config, Size::new(width, 6000.0));
    let page = window.bounds(view::SCROLL_ID);
    let stops = window.stops();
    let found: Vec<_> = stops
        .into_iter()
        .filter_map(|(id, bounds)| {
            let id = format!("{:?}", id?);
            let id = id.split('"').nth(1)?.to_owned();
            id.starts_with("settings-emulator-").then_some((id, bounds))
        })
        .collect();
    for (id, bounds) in &found {
        assert!(
            bounds.x >= page.x && bounds.x + bounds.width <= page.x + page.width,
            "{id} at {width}: {bounds:?} in {page:?}"
        );
    }
    found
}

#[test]
fn an_options_value_folds_under_its_name_in_a_narrow_window() {
    let find = |found: &[(String, Rectangle)], id: &str| {
        found
            .iter()
            .find(|(name, _)| name == id)
            .unwrap_or_else(|| panic!("{id}"))
            .1
    };
    for row in ["0", "new"] {
        let (name, value) = (
            format!("settings-emulator-option-{row}-name"),
            format!("settings-emulator-option-{row}-value"),
        );
        let wide = controls(FULL, 1200.0);
        let (n, v) = (find(&wide, &name), find(&wide, &value));
        assert_eq!(n.width, 300.0);
        assert!(
            v.x > n.x + n.width && (v.y - n.y).abs() < 1.0,
            "{n:?} {v:?}"
        );
        let narrow = controls(FULL, 400.0);
        let (n, v) = (find(&narrow, &name), find(&narrow, &value));
        assert_eq!(v.x, n.x);
        assert!(v.y >= n.y + n.height, "{n:?} {v:?}");
        assert!(n.width >= 160.0 && v.width >= 120.0, "{n:?} {v:?}");
        // Both would fit on a line here, but with a sliver for the value.
        let middle = controls(FULL, 600.0);
        let (n, v) = (find(&middle, &name), find(&middle, &value));
        assert!(v.y >= n.y + n.height && v.width >= 120.0, "{n:?} {v:?}");
    }
    let narrow = controls(FULL, 400.0);
    let (value, remove) = (
        find(&narrow, "settings-emulator-option-0-value"),
        find(&narrow, "settings-emulator-option-0-remove"),
    );
    assert!(
        remove.x >= value.x + value.width && (remove.y - value.y).abs() < 4.0,
        "{value:?} {remove:?}"
    );
}

#[test]
fn the_section_fits_a_narrow_window_in_every_language() {
    let configs = [
        hand_edited(),
        format!("{RETROARCH}resolution = 4\n"),
        hand_edited().replace("'dolphin'", "'cemu'"),
    ];
    let languages = wineo_l10n::listed().map(|language| language.tag);
    // The pseudo-locale is longer than any of them.
    for tag in languages.into_iter().chain(["en-x-pseudo"]) {
        wineo_l10n::with_language(tag, || {
            for config in &configs {
                let (_root, paths, mut page) = open(config);
                let (_window_root, _paths, mut window) =
                    environment_window(config, Size::new(400.0, 6000.0));
                let width = window.bounds(view::SCROLL_ID).width;
                texts_fit(&page, &paths, width, tag);
                // Errors from edits are longer than what the file's say.
                if values(&page).emulator().takes_settings() {
                    add(&mut page, &paths, "bad", "x");
                    if options(&page).len() > 3 {
                        edit(&mut page, &paths, Edit::OptionValue(3, "y".into()));
                        edit(&mut page, &paths, Edit::OptionName(2, "bad name".into()));
                    }
                    texts_fit(&page, &paths, width, tag);
                }
                // Each control is checked to be inside the page.
                let (narrow, wide) = (controls(config, 400.0), controls(config, 1200.0));
                assert_eq!(narrow.len(), wide.len(), "{tag}");
                for ((id, narrow), (_, wide)) in narrow.iter().zip(&wide) {
                    if id.ends_with("-remove") || id.ends_with("-add") {
                        assert_eq!(narrow.size(), wide.size(), "{tag} {id}");
                    }
                }
            }
        });
    }
}

#[test]
fn the_section_in_each_state_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        for (place, config) in [
            ("Dolphin's settings", DOLPHIN.to_owned()),
            ("RetroArch's settings", RETROARCH.to_owned()),
            (
                "every setting set",
                format!(
                    "{DOLPHIN}resolution = 1\nrenderer = 'opengl'\naspect_ratio = 'auto'\nvsync = false\n"
                ),
            ),
            ("ignored settings", hand_edited()),
            (
                "a leftover resolution",
                format!("{RETROARCH}resolution = 4\n"),
            ),
            (
                "Cemu's leftovers",
                hand_edited().replace("'dolphin'", "'cemu'"),
            ),
        ] {
            let (_root, paths, mut page) = open(&config);
            let data = [
                "game",
                "Dolphin",
                "Cemu",
                // The config's own words, which core lists as they're typed,
                // and what joins them, which the pseudo-locale can't accent.
                "and",
                "or",
                "renderer",
                "aspect_ratio",
                "options",
                "vulkan",
                "opengl",
                "auto",
                "stretch",
                "vsync",
                "metal",
                "21:9",
                "true",
                "bad name",
                "Graphics.Hardware.VSync",
                "Graphics.Settings.MSAA",
                "Graphics.Settings.SSAA",
                "False",
                "a\\nb",
                "x",
            ];
            let mut look = |page: &Page, place: &str| {
                sweep.look(
                    place,
                    page.view(&paths, crate::theme::Palette::DARK),
                    Size::new(900.0, 3000.0),
                    &data,
                );
            };
            look(&page, place);
            if place == "ignored settings" {
                edit(&mut page, &paths, Edit::OptionValue(3, "metal".into()));
                edit(&mut page, &paths, Edit::NewName("bad name".into()));
                look(&page, "a changed row and a new one");
                edit(
                    &mut page,
                    &paths,
                    Edit::NewName("Graphics.Settings.MSAA".into()),
                );
                look(&page, "a new option that's there already");
                page.saving = true;
                look(&page, "saving");
            }
        }
        sweep.done();
    });
}
