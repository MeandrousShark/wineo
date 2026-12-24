//! What validate finds, in its forms with lists, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

/// Each message, with the config folder as `/CONFIG`, since macOS has its own.
fn messages(f: &Fixture, code: Code) -> Vec<String> {
    f.check()
        .problems
        .iter()
        .filter(|problem| problem.code == code)
        .map(|problem| {
            problem
                .message
                .to_string()
                .replace(&tilde_config(), "/CONFIG")
        })
        .collect()
}

#[test]
fn ignored_art_is_counted_and_a_targets_art_says_whose() {
    let f = Fixture::new();
    let tool = f.root.join("tool");
    executable(&tool, "#!/bin/sh\n");
    let exe = tool.display();
    f.native(
        "game",
        &format!("[targets.game]\nexe = '{exe}'\ndefault = true\n[targets.alt]\nexe = '{exe}'\n"),
    );
    let art = f.art_dir("game");
    fs::create_dir_all(art.join("alt")).unwrap();
    for file in [
        "icon.png",
        "icon.svg",
        "icon.ico",
        "alt/icon.png",
        "alt/icon.ico",
    ] {
        fs::write(art.join(file), b"art").unwrap();
    }
    assert_eq!(
        messages(&f, Code::ArtDuplicates),
        [
            "art: icon.png is used, so icon.svg, icon.ico are ignored",
            "art for alt: icon.png is used, so icon.ico is ignored"
        ]
    );
}

// Desktop entries are Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn outdated_desktop_entries_are_listed_in_order_once() {
    let f = Fixture::new();
    let tool = f.root.join("tool");
    executable(&tool, "#!/bin/sh\n");
    let exe = tool.display();
    f.native(
        "game",
        &format!(
            "[targets.zed]\nexe = '{exe}'\ndesktop = true\n[targets.abe]\nexe = '{exe}'\ndesktop = true\n[targets.mid]\nexe = '{exe}'\ndesktop = true\ndefault = true\n"
        ),
    );
    assert_eq!(
        messages(&f, Code::DesktopOutdated),
        ["desktop entries for abe, mid, zed are out of date with the config"]
    );
}

#[test]
fn a_librarys_bad_fields_say_what_was_expected() {
    let f = Fixture::new();
    f.wine("game", HEALTHY);
    write_library(
        &f,
        "schema_version = 1\n[environments.game]\nfavorite = \"yes {really}\"\nadded = 5\n[presets.mine]\nsort = 'size'\ngroup = 'none at all'\nlayout = 'wall'\nshow_hidden = 1\nstores = ['gog', 'itch']\nplatforms = 'mac'\ntags = [1]\nprogress = ['done']\n",
    );
    assert_eq!(
        messages(&f, Code::LibraryFieldInvalid),
        [
            "library.toml: environments.game.favorite: expected true or false, found \"yes {really}\"",
            "library.toml: environments.game.added: expected a date and time with an offset, like 2026-10-17T18:00:00Z, found 5",
            "library.toml: presets.mine.sort: expected one of name, last-played, playtime, added, source, tags, found 'size'",
            "library.toml: presets.mine.group: expected one of none, recent, tag, source, state, progress, found 'none at all'",
            "library.toml: presets.mine.layout: expected one of grid, list, coverflow, found 'wall'",
            "library.toml: presets.mine.show_hidden: expected true or false, found 1",
            "library.toml: presets.mine.stores: expected a list of store ids: steam, gog, epic, amazon, found 'itch'",
            "library.toml: presets.mine.platforms: expected a list of platform ids: native, windows, dolphin, retroarch, cemu, pcsx2, duckstation, ppsspp, rpcs3, melonds, mgba, xemu, azahar, emulated, found 'mac'",
            "library.toml: presets.mine.tags: expected a list of tag names, found 1",
            "library.toml: presets.mine.progress: expected a list of progress keys: none, playing, on-hold, plan-to-play, beaten, completed, abandoned, found 'done'"
        ]
    );
}

#[test]
fn configs_that_cant_be_read_each_say_why() {
    let f = Fixture::new();
    f.write_config("broken", "runner = [\n");
    f.write_config(
        "twice",
        "kind = 'native'\n[targets.b]\nexe = '/b'\ndefault = true\n[targets.a]\nexe = '/a'\ndefault = true\n",
    );
    assert_eq!(
        messages(&f, Code::EnvironmentConfigInvalid),
        [
            "invalid config /CONFIG/environments/broken.toml: TOML parse error at line 1, column 11\n  |\n1 | runner = [\n  |           ^\nunclosed array, expected `]`\n",
            "invalid config /CONFIG/environments/twice.toml: only one target can be the default, found a, b"
        ]
    );
}
