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

// The code finds no entries off Linux, whatever the capability list says.
#[cfg(target_os = "linux")]
#[test]
fn outdated_desktop_entries_are_listed_in_order_once() {
    if !Capabilities::current().has(Feature::DesktopEntries) {
        return;
    }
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

#[test]
fn missing_winetricks_verbs_are_listed_in_the_configs_order() {
    let f = Fixture::new();
    f.wine("game", "winetricks = ['gdiplus', 'corefonts']\n");
    assert_eq!(
        messages(&f, Code::WinetricksMissing),
        ["winetricks verbs missing: gdiplus, corefonts"]
    );
    fs::write(f.prefix_dir("game").join("winetricks.log"), "gdiplus\n").unwrap();
    assert_eq!(
        messages(&f, Code::WinetricksMissing),
        ["winetricks verbs missing: corefonts"]
    );
}

/// What the fix and `wineo stop` say, with the state folder and the file it
/// logs sessions in under fixed names.
fn lost(f: &Fixture, fixing: bool) -> Vec<String> {
    let texts = if fixing {
        let fix = Fix::CleanUpLostRun {
            environment: "tool".to_owned(),
        };
        match apply(&f.paths, &fix, no_download) {
            Ok(notes) => notes.iter().map(|note| note.to_string()).collect(),
            Err(error) => vec![format!("{error:#}")],
        }
    } else {
        let stopped = crate::launch::stop(&f.paths, "tool", false).unwrap();
        stopped
            .messages()
            .iter()
            .map(|text| text.to_string())
            .collect::<Vec<_>>()
    };
    texts
        .into_iter()
        .map(|text| {
            text.replace(f.paths.stats_log("tool").to_str().unwrap(), "/STATS")
                .replace(f.paths.runtime_dir("tool").to_str().unwrap(), "/RUN")
        })
        .collect()
}

#[test]
fn a_lost_run_that_cant_be_confirmed_gives_every_reason_in_order() {
    use crate::runtime::HookRecord;
    // No group was recorded, and the hook's can't be verified either.
    let f = Fixture::new();
    f.native("tool", "");
    let mut run = RunState::running(
        RunMode::Detached,
        "game".to_owned(),
        4242,
        None,
        &Default::default(),
    );
    run.native = true;
    let runtime = Runtime::new(&f.paths, "tool");
    runtime.write_state(&run).unwrap();
    assert_eq!(
        lost(&f, true),
        [
            "wineo could not confirm ownership of tool's last run. Verify its processes have stopped, then remove /RUN/state.toml to clear this block"
        ]
    );
    run.started = Some(HookRecord {
        group: 1_234_567,
        leader_start: 1,
    });
    runtime.write_state(&run).unwrap();
    assert_eq!(
        lost(&f, true),
        [
            "the started hook of the lost run (process group 1234567) could not be confirmed as wineo's, so it was left alone. wineo could not confirm ownership of tool's last run. Verify its processes have stopped, then remove /RUN/state.toml to clear this block"
        ]
    );
    assert_eq!(
        lost(&f, false),
        [
            "warning: the started hook of the lost run (process group 1234567) could not be confirmed as wineo's, so it was left alone",
            "wineo could not confirm ownership of tool's last run. Verify its processes have stopped, then remove /RUN/state.toml to clear this block"
        ]
    );
    // A state nobody can read says why first.
    fs::write(runtime.dir().join("state.toml"), "status = [\n").unwrap();
    assert_eq!(
        lost(&f, true),
        [
            "invalid state file /RUN/state.toml: TOML parse error at line 1, column 11\n  |\n1 | status = [\n  |           ^\nunclosed array, expected `]`\n. wineo could not confirm ownership of tool's last run. Verify its processes have stopped, then remove /RUN/state.toml to clear this block"
        ]
    );
}

#[test]
fn a_lost_run_that_had_ended_says_what_couldnt_be_logged() {
    let f = Fixture::new();
    f.native("tool", "");
    f.lost_run("tool");
    assert_eq!(
        lost(&f, false),
        ["wineo lost track of tool's last run, and what it started had already exited"]
    );
    fs::remove_file(f.paths.stats_log("tool")).ok();
    fs::create_dir_all(f.paths.stats_log("tool")).unwrap();
    f.lost_run("tool");
    assert_eq!(
        lost(&f, true),
        ["failed to open /STATS: Is a directory (os error 21)"]
    );
    f.lost_run("tool");
    assert_eq!(
        lost(&f, false),
        [
            "warning: failed to open /STATS: Is a directory (os error 21)",
            "wineo lost track of tool's last run, and what it started had already exited"
        ]
    );
}

#[test]
fn a_removal_a_last_run_stops_says_how_to_clean_it_up() {
    let f = Fixture::new();
    f.native("tool", "");
    f.lost_run("tool");
    let refused = || {
        format!(
            "{:#}",
            crate::trash::remove(&f.paths, "tool", true).unwrap_err()
        )
        .replace(f.paths.runtime_dir("tool").to_str().unwrap(), "/RUN")
    };
    assert_eq!(
        refused(),
        "tool's last run was lost; clean it up with `wineo stop tool` first"
    );
    fs::write(
        f.paths.runtime_dir("tool").join("state.toml"),
        "status = [\n",
    )
    .unwrap();
    assert_eq!(
        refused(),
        "tool's run state cannot be read; clean it up with `wineo stop tool` first: invalid state file /RUN/state.toml"
    );
}

#[test]
fn an_installer_that_had_already_exited_is_said_by_stop() {
    let f = Fixture::new();
    f.wine("tool", "");
    f.unresolved_installer("tool", Some(4242));
    assert_eq!(
        lost(&f, false),
        [
            "wineo could not confirm that tool's last installer had finished, and what it started had already exited"
        ]
    );
}
