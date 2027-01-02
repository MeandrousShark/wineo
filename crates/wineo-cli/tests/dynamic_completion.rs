use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use crate::common::{wineo_dirs, write_script};

fn write_environment(root: &Path, name: &str, contents: &str) {
    let dir = wineo_dirs::config_dir(root).join("environments");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{name}.toml")), contents).unwrap();
}

fn complete(root: &Path, shell: &str, words: &[&str]) -> Vec<String> {
    complete_with(root, None, shell, words)
}

fn complete_with(root: &Path, portable: Option<&Path>, shell: &str, words: &[&str]) -> Vec<String> {
    complete_in(root, portable, root, shell, words)
}

fn complete_in(
    root: &Path,
    portable: Option<&Path>,
    cwd: &Path,
    shell: &str,
    words: &[&str],
) -> Vec<String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wineo"));
    command
        .current_dir(cwd)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .envs(wineo_dirs::macos_home(root))
        .envs([wineo_dirs::no_crossover(root)])
        .envs([wineo_dirs::no_keyring()])
        .env_remove("WINEO_PORTABLE_DIR")
        .env("WINEO_LANGUAGE", "en-US")
        .env("COMPLETE", shell)
        .env("_CLAP_COMPLETE_INDEX", (words.len() - 1).to_string())
        .env("_CLAP_IFS", "\n")
        .arg("--")
        .args(words);
    if let Some(dir) = portable {
        command.env("WINEO_PORTABLE_DIR", dir);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{shell} {:?}: {}",
        words,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| line.split(['\t', ':']).next().unwrap().to_owned())
        .collect()
}

fn fixture(root: &Path) {
    write_environment(
        root,
        "hades",
        "prefix = '/p'\nrunner = 'wine'\narch = 'win64'\n[targets.game]\nexe = 'game.exe'\n[targets.launcher]\nexe = 'launcher.exe'\n",
    );
    write_environment(
        root,
        "halo",
        "prefix = '/p'\nrunner = 'wine'\narch = 'win64'\n[targets.coop]\nexe = 'coop.exe'\n",
    );
    write_environment(root, "broken", "not valid toml = [");
}

#[test]
fn list_search_words_complete_to_nothing() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    // Files a path completer would offer.
    fs::write(root.path().join("halo-notes.txt"), "").unwrap();
    fs::create_dir(root.path().join("hades-saves")).unwrap();
    for shell in ["bash", "fish", "zsh"] {
        for words in [
            &["wineo", "list", "ha"][..],
            &["wineo", "list", "halo", "ha"],
            &["wineo", "list", "--tag", "x", "ha"],
        ] {
            assert_eq!(
                complete(root.path(), shell, words),
                Vec::<String>::new(),
                "{shell} {words:?}"
            );
        }
    }
}

#[test]
fn list_tag_completion_is_sorted_deduplicated_and_skips_broken_configs() {
    let root = tempfile::tempdir().unwrap();
    write_environment(
        root.path(),
        "one",
        "kind = 'native'\ntags = ['work', 'game']\n",
    );
    write_environment(
        root.path(),
        "two",
        "kind = 'native'\ntags = ['game', 'co-op']\n",
    );
    write_environment(root.path(), "broken", "not valid toml");
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "list", "--tag", ""]),
        ["co-op", "game", "work"]
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "list", "--tag", "ga"]),
        ["game"]
    );
}

#[test]
fn removal_completes_only_installed_build_names() {
    let root = tempfile::tempdir().unwrap();
    let runner_bin = wineo_dirs::data_dir(root.path()).join("runners/wine-tkg/bin");
    fs::create_dir_all(&runner_bin).unwrap();
    for name in ["wine", "wineserver"] {
        let path = runner_bin.join(name);
        write_script(&path, "#!/bin/sh\nexit 0\n");
    }
    symlink(
        "wine-tkg",
        wineo_dirs::data_dir(root.path()).join("runners/wine-linked"),
    )
    .unwrap();
    for (component, name, dirs, marker) in [
        ("dxvk", "dxvk-2.7", ["x64", "x32"], "dxgi.dll"),
        ("vkd3d", "vkd3d-2.14", ["x64", "x86"], "d3d12.dll"),
    ] {
        for dir in dirs {
            let path = wineo_dirs::data_dir(root.path())
                .join(component)
                .join(name)
                .join(dir);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join(marker), b"build").unwrap();
        }
        symlink(
            name,
            wineo_dirs::data_dir(root.path())
                .join(component)
                .join(format!("{component}-linked")),
        )
        .unwrap();
    }

    assert_eq!(
        complete(root.path(), "fish", &["wineo", "runners", "remove", "wine"],),
        ["wine-tkg"]
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "dxvk", "remove", "dxvk-"]),
        ["dxvk-2.7"]
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "vkd3d", "remove", "vkd3d-"],),
        ["vkd3d-2.14"]
    );
    assert_eq!(
        complete(
            root.path(),
            "fish",
            &["wineo", "runners", "--all", "remove", "wine"],
        ),
        ["wine-tkg"]
    );
    assert_eq!(
        complete(
            root.path(),
            "fish",
            &["wineo", "dxvk", "--all", "remove", "dxvk-"],
        ),
        ["dxvk-2.7"]
    );
    assert_eq!(
        complete(
            root.path(),
            "fish",
            &["wineo", "vkd3d", "--all", "remove", "vkd3d-"],
        ),
        ["vkd3d-2.14"]
    );
}

#[test]
fn removal_aliases_complete_and_hidden_spellings_stay_out() {
    let root = tempfile::tempdir().unwrap();
    for dir in ["x64", "x32"] {
        let path = wineo_dirs::data_dir(root.path())
            .join("dxvk/dxvk-2.7")
            .join(dir);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("dxgi.dll"), b"build").unwrap();
    }

    // Build names complete after the alias too.
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "dxvk", "rm", "dxvk-"]),
        ["dxvk-2.7"]
    );
    assert_eq!(complete(root.path(), "fish", &["wineo", "rm"]), ["rm"]);
    assert_eq!(complete(root.path(), "fish", &["wineo", "rem"]), ["remove"]);
    for words in [
        &["wineo", "snapshot", ""][..],
        &["wineo", "dxvk", ""],
        &["wineo", "runners", ""],
        &["wineo", "art", ""],
    ] {
        let offered = complete(root.path(), "fish", words);
        assert!(offered.iter().any(|name| name == "remove"), "{offered:?}");
        assert!(!offered.iter().any(|name| name == "delete"), "{offered:?}");
    }
    let flags = complete(root.path(), "fish", &["wineo", "rm", "--"]);
    assert!(flags.contains(&"--include-prefix".to_owned()), "{flags:?}");
    assert!(!flags.contains(&"--delete-prefix".to_owned()), "{flags:?}");
}

#[test]
fn leftover_prefixes_complete_only_after_their_flag() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "old-env", "kind = 'native'\n");
    let prefixes = wineo_dirs::data_dir(root.path()).join("prefixes");
    for name in [
        "old-game",
        "old-lost",
        "old-outer",
        "old-outer/inner",
        "-old",
    ] {
        fs::create_dir_all(prefixes.join(name)).unwrap();
        fs::write(prefixes.join(name).join("system.reg"), "").unwrap();
    }
    // These can only be used again, or not at once.
    fs::create_dir_all(wineo_dirs::state_dir(root.path()).join("old-lost")).unwrap();
    for command in ["rm", "remove"] {
        for words in [
            &["wineo", command, "--leftover", "old"][..],
            &["wineo", "-v", command, "--yes", "--leftover", "old"],
        ] {
            assert_eq!(complete(root.path(), "fish", words), ["old-game"]);
        }
        let words = ["wineo", command, "--leftover", "--", "-o"];
        assert_eq!(complete(root.path(), "fish", &words), ["-old"]);
        let words = ["wineo", command, "old"];
        assert_eq!(complete(root.path(), "fish", &words), ["old-env"]);
        let words = ["wineo", command, "--include-prefix", "old"];
        assert_eq!(complete(root.path(), "fish", &words), ["old-env"]);
    }
}

#[test]
fn trash_ids_complete_for_restore_and_prune() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "game", "kind = 'native'\n");
    let removed = Command::new(env!("CARGO_BIN_EXE_wineo"))
        .args(["rm", "game"])
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("XDG_DATA_HOME", root.path().join("data"))
        .env("XDG_STATE_HOME", root.path().join("state"))
        .envs(wineo_dirs::macos_home(root.path()))
        .envs([wineo_dirs::no_crossover(root.path())])
        .envs([wineo_dirs::no_keyring()])
        .env_remove("WINEO_PORTABLE_DIR")
        .env("WINEO_LANGUAGE", "en-US")
        .output()
        .unwrap();
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
    let text = String::from_utf8(removed.stdout).unwrap();
    let id = text
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap();
    for words in [
        vec!["wineo", "restore", &id[..4]],
        vec!["wineo", "prune", &id[..4]],
    ] {
        assert!(
            complete(root.path(), "fish", &words).contains(&id.to_owned()),
            "{words:?}"
        );
    }
    let suffix = id.split_once('-').unwrap().1;
    assert_eq!(suffix.len(), 8);
    assert!(suffix.bytes().all(|byte| byte.is_ascii_hexdigit()));
}

#[test]
fn fish_completes_environment_positions_and_filters_prefix() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    for command in [
        "setup",
        "clone",
        "config",
        "start",
        "stop",
        "restart",
        "programs",
        "rm",
        "status",
        "logs",
        "run",
        "exec",
        "set",
        "winetricks",
        "validate",
        "install",
        "uninstall",
    ] {
        let names = complete(root.path(), "fish", &["wineo", command, "ha"]);
        assert!(names.contains(&"hades".to_owned()), "{command}: {names:?}");
        assert!(names.contains(&"halo".to_owned()), "{command}: {names:?}");
        assert!(
            !names.contains(&"broken".to_owned()),
            "{command}: {names:?}"
        );
    }
    let names = complete(root.path(), "fish", &["wineo", "stop", "br"]);
    assert!(names.contains(&"broken".to_owned()), "{names:?}");
}

#[test]
fn fish_omits_environment_names_in_other_positions() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    for words in [
        vec!["wineo", "new", "ha"],
        vec!["wineo", "clone", "hades", "ha"],
        vec!["wineo", "set", "--global", "ha"],
        vec!["wineo", "set", "hades", "ha"],
        vec!["wineo", "run", "hades", "--", "ha"],
        vec!["wineo", "exec", "hades", "winecfg", "ha"],
        vec!["wineo", "winetricks", "hades", "ha"],
        vec!["wineo", "winetricks", "--", "--env", "ha"],
    ] {
        let names = complete(root.path(), "fish", &words);
        assert!(!names.contains(&"halo".to_owned()), "{words:?}: {names:?}");
    }
}

#[test]
fn set_global_completes_the_shipped_languages_after_language_equals() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    let shipped = [
        "language=en-US",
        "language=en-GB",
        "language=en-x-pirate",
        "language=en-x-bard",
        "language=en-x-engwish",
    ];
    for words in [
        vec!["wineo", "set", "--global", "language="],
        vec!["wineo", "set", "--global", "steam=native", "language="],
        vec!["wineo", "set", "steam=native", "--global", "language="],
    ] {
        let names = complete(root.path(), "fish", &words);
        assert_eq!(names, shipped, "{words:?}");
    }
    let names = complete(
        root.path(),
        "fish",
        &["wineo", "set", "--global", "language=en-x"],
    );
    // The joke ones, wherever they are among the rest.
    let jokes: Vec<_> = shipped
        .into_iter()
        .filter(|setting| setting.starts_with("language=en-x"))
        .collect();
    assert_eq!(names, jokes);
    for words in [
        vec!["wineo", "set", "--global", "lang"],
        vec!["wineo", "set", "hades", "language="],
    ] {
        let names = complete(root.path(), "fish", &words);
        assert!(names.is_empty(), "{words:?}: {names:?}");
    }
}

#[test]
fn list_completes_its_sort_keys_and_sources_and_set_the_saved_sort() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    let complete = |words: &[&str]| complete(root.path(), "fish", words);
    let keys = ["name", "last-played", "playtime", "added", "source", "tags"];
    assert_eq!(complete(&["wineo", "list", "--sort", ""]), keys);
    assert_eq!(complete(&["wineo", "list", "--sort", "pl"]), ["playtime"]);
    let sources = complete(&["wineo", "list", "--source", ""]);
    assert_eq!(sources.len(), 18, "{sources:?}");
    assert_eq!(sources[0], "steam");
    assert_eq!(complete(&["wineo", "list", "--source", "nat"]), ["native"]);
    assert_eq!(
        complete(&["wineo", "set", "--global", "list.sort="]),
        keys.map(|key| format!("list.sort={key}"))
    );
    assert_eq!(
        complete(&["wineo", "set", "--global", "list.sort=so"]),
        ["list.sort=source"]
    );
    assert!(complete(&["wineo", "set", "hades", "list.sort="]).is_empty());
}

#[test]
fn targets_use_only_the_selected_environment() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    for command in ["start", "run", "restart"] {
        let names = complete(
            root.path(),
            "fish",
            &["wineo", command, "hades", "--target", ""],
        );
        assert!(names.contains(&"game".to_owned()), "{command}: {names:?}");
        assert!(
            names.contains(&"launcher".to_owned()),
            "{command}: {names:?}"
        );
        assert!(!names.contains(&"coop".to_owned()), "{command}: {names:?}");

        let names = complete(root.path(), "fish", &["wineo", command, "halo", "-t", "co"]);
        assert!(names.contains(&"coop".to_owned()), "{command}: {names:?}");
        assert!(!names.contains(&"game".to_owned()), "{command}: {names:?}");

        let names = complete(
            root.path(),
            "fish",
            &[
                "wineo",
                "-v",
                command,
                "--env",
                "KEY=VALUE",
                "hades",
                "--target",
                "la",
            ],
        );
        assert!(
            names.contains(&"launcher".to_owned()),
            "{command}: {names:?}"
        );
        assert!(!names.contains(&"game".to_owned()), "{command}: {names:?}");

        for words in [
            vec!["wineo", command, "--target", ""],
            vec!["wineo", command, "broken", "--target", ""],
            vec![
                "wineo",
                command,
                "--env",
                "KEY=VALUE",
                "hades",
                "--",
                "--target",
                "",
            ],
        ] {
            let names = complete(root.path(), "fish", &words);
            assert!(!names.contains(&"game".to_owned()), "{words:?}: {names:?}");
        }
    }
}

#[test]
fn unreadable_config_location_returns_no_candidates() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("config"), "not a directory").unwrap();
    let names = complete(root.path(), "fish", &["wineo", "start", ""]);
    assert!(!names.contains(&"hades".to_owned()), "{names:?}");
    assert!(!names.contains(&"broken".to_owned()), "{names:?}");
}

#[test]
fn bash_and_zsh_callbacks_use_the_same_live_config() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    for shell in ["bash", "zsh"] {
        let names = complete(root.path(), shell, &["wineo", "start", "ha"]);
        assert!(names.contains(&"hades".to_owned()), "{shell}: {names:?}");
        let names = complete(
            root.path(),
            shell,
            &["wineo", "start", "hades", "--target", "ga"],
        );
        assert!(names.contains(&"game".to_owned()), "{shell}: {names:?}");
    }
}

#[test]
fn zsh_wrapper_completes_on_first_autoload() {
    let root = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_wineo"))
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .envs(wineo_dirs::macos_home(root.path()))
        .envs([wineo_dirs::no_crossover(root.path())])
        .envs([wineo_dirs::no_keyring()])
        .env("WINEO_LANGUAGE", "en-US")
        .args(["completions", "zsh"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let script = String::from_utf8(output.stdout).unwrap();
    assert!(script.starts_with("#compdef wineo\n"));
    assert!(script.contains("source <(COMPLETE=zsh wineo)"));
    assert!(script.contains("if [[ -n ${CURRENT-} ]]; then"));
    assert!(script.contains("_clap_dynamic_completer_wineo \"$@\""));
}

#[test]
fn fish_shell_sources_live_environment_and_target_completion() {
    if Command::new("fish").arg("--version").output().is_err() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    let binary_dir = Path::new(env!("CARGO_BIN_EXE_wineo")).parent().unwrap();
    let path = std::env::join_paths(std::iter::once(binary_dir.to_owned()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let output = Command::new("fish")
        .args([
            "--no-config",
            "-c",
            "wineo completions fish | source; complete -C 'wineo start ha'; complete -C 'wineo start hades --target ga'",
        ])
        .env("PATH", path)
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("XDG_DATA_HOME", root.path().join("data"))
        .env("XDG_STATE_HOME", root.path().join("state"))
        .envs(wineo_dirs::macos_home(root.path()))
        .envs([wineo_dirs::no_crossover(root.path())])
        .envs([wineo_dirs::no_keyring()])
        .env_remove("WINEO_PORTABLE_DIR")
        .env("WINEO_LANGUAGE", "en-US")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines = String::from_utf8(output.stdout).unwrap();
    assert!(lines.lines().any(|line| line == "hades"), "{lines}");
    assert!(lines.lines().any(|line| line == "game"), "{lines}");
}

fn write_portable(dir: &Path, name: &str, contents: &str) {
    let dir = dir.join("config/environments");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{name}.toml")), contents).unwrap();
}

#[test]
fn completion_reads_the_selected_portable_folder() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    let one = root.path().join("one");
    let two = root.path().join("two");
    write_portable(
        &one,
        "hermes",
        "prefix = 'prefixes/hermes'\nrunner = 'wine'\narch = 'win64'\n[targets.boat]\nexe = 'boat.exe'\n",
    );
    write_portable(
        &two,
        "helios",
        "prefix = 'prefixes/helios'\nrunner = 'wine'\narch = 'win64'\n",
    );
    let one_arg = one.to_str().unwrap();
    let two_arg = format!("--portable={}", two.display());

    let names = complete(
        root.path(),
        "fish",
        &["wineo", "--portable", one_arg, "start", "he"],
    );
    assert_eq!(names, ["hermes"]);
    let names = complete(root.path(), "fish", &["wineo", "start", &two_arg, "he"]);
    assert_eq!(names, ["helios"]);
    let names = complete_with(root.path(), Some(&two), "fish", &["wineo", "start", "he"]);
    assert_eq!(names, ["helios"]);
    let names = complete_with(
        root.path(),
        Some(&two),
        "fish",
        &["wineo", "--portable", one_arg, "start", "he"],
    );
    assert_eq!(names, ["hermes"]);
    let names = complete(
        root.path(),
        "fish",
        &[
            "wineo",
            "--portable",
            one_arg,
            "run",
            "hermes",
            "--target",
            "",
        ],
    );
    assert_eq!(names, ["boat"]);
    let names = complete(root.path(), "fish", &["wineo", "start", "h"]);
    assert!(names.contains(&"hades".to_owned()), "{names:?}");
    assert!(!names.contains(&"hermes".to_owned()), "{names:?}");
    assert!(!one.join("config/templates").exists());
    assert!(!root.path().join("missing").exists());
    complete(
        root.path(),
        "fish",
        &[
            "wineo",
            "--portable",
            root.path().join("missing").to_str().unwrap(),
            "start",
            "h",
        ],
    );
    assert!(!root.path().join("missing").exists());
}

#[test]
fn art_completes_environments_targets_and_kinds() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    let names = complete(root.path(), "fish", &["wineo", "art", "list", "ha"]);
    assert_eq!(names, ["hades", "halo"]);
    let names = complete(root.path(), "fish", &["wineo", "art", "fetch", "hades.g"]);
    assert_eq!(names, ["hades.game"]);
    let kinds = complete(
        root.path(),
        "fish",
        &["wineo", "art", "fetch", "hades", "--only", ""],
    );
    assert_eq!(kinds, ["icon", "grid", "hero", "logo"]);
    for action in ["set", "rm"] {
        let names = complete(root.path(), "fish", &["wineo", "art", action, "ha"]);
        assert_eq!(names, ["hades", "halo"], "{action}");
        let names = complete(root.path(), "fish", &["wineo", "art", action, "hades."]);
        assert_eq!(names, ["hades.game", "hades.launcher"], "{action}");
        let names = complete(root.path(), "fish", &["wineo", "art", action, "hades.l"]);
        assert_eq!(names, ["hades.launcher"], "{action}");
        let kinds: Vec<String> =
            complete(root.path(), "fish", &["wineo", "art", action, "hades", ""])
                .into_iter()
                .filter(|word| !word.starts_with('-'))
                .collect();
        assert_eq!(kinds, ["icon", "grid", "hero", "logo"], "{action}");
    }
}

#[test]
fn path_arguments_complete_paths_of_their_kind() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    let games = root.path().join("games");
    fs::create_dir_all(games.join("sub")).unwrap();
    fs::write(games.join("readme.txt"), "").unwrap();
    write_script(games.join("run.sh"), "#!/bin/sh\n");

    let complete = |words: &[&str]| {
        let mut found = complete_in(root.path(), None, root.path(), "fish", words);
        found.sort();
        found
    };
    let dirs = ["games/sub/"];
    let files = ["games/readme.txt", "games/run.sh", "games/sub/"];

    assert_eq!(complete(&["wineo", "new", "--exe", "games/"]), files);
    assert_eq!(
        complete(&["wineo", "new", "--install-exe", "games/"]),
        files
    );
    assert_eq!(complete(&["wineo", "exec", "hades", "games/"]), files);
    for words in [
        &["wineo", "new", "--dir", "games/"][..],
        &["wineo", "clone", "hades", "copy", "--dir", "games/"],
        &["wineo", "import", "prefix", "games/"],
        &["wineo", "import", "prefix", "--dir", "games/"],
        &["wineo", "import", "heroic", "--config-dir", "games/"],
        &["wineo", "import", "heroic", "--dir", "games/"],
    ] {
        assert_eq!(complete(words), dirs, "{words:?}");
    }
}

#[test]
fn tag_completes_tags_then_names_with_or_without_the_tag() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "hades", "kind = 'native'\ntags = ['co-op']\n");
    write_environment(
        root.path(),
        "halo",
        "kind = 'native'\ntags = ['co-op', 'fps']\n",
    );
    write_environment(root.path(), "hollow", "kind = 'native'\n");
    write_environment(root.path(), "hbroken", "not valid toml");

    let values = |found: Vec<String>| -> Vec<String> {
        found
            .into_iter()
            .filter(|word| !word.starts_with('-'))
            .collect()
    };
    for action in ["add", "remove"] {
        let tags = values(complete(root.path(), "fish", &["wineo", "tag", action, ""]));
        assert_eq!(tags, ["co-op", "fps"], "{action}");
    }
    // Several names, each one offered after the last.
    for words in [
        &["wineo", "tag", "remove", "co-op", "h"][..],
        &["wineo", "tag", "remove", "co-op", "hades", "h"],
        &["wineo", "tag", "remove", "--json", "co-op", "hades", "h"],
    ] {
        let mut names = complete(root.path(), "fish", words);
        names.sort();
        assert_eq!(names, ["hades", "halo"], "{words:?}");
    }
    let mut names = complete(
        root.path(),
        "fish",
        &["wineo", "tag", "add", "fps", "hades", "h"],
    );
    names.sort();
    assert_eq!(names, ["hades", "hbroken", "hollow"]);

    let dir = root.path().join("portable");
    write_portable(&dir, "hermes", "kind = 'native'\ntags = ['co-op']\n");
    let dir_arg = dir.to_str().unwrap();
    let names = complete(
        root.path(),
        "fish",
        &[
            "wineo",
            "--portable",
            dir_arg,
            "tag",
            "remove",
            "co-op",
            "h",
        ],
    );
    assert_eq!(names, ["hermes"]);
    let names = values(complete_with(
        root.path(),
        Some(&dir),
        "fish",
        &["wineo", "tag", "add", ""],
    ));
    assert_eq!(names, ["co-op"]);
}

#[test]
fn tag_completion_takes_hyphen_words_after_the_separator() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "hades", "kind = 'native'\ntags = ['-co-op']\n");
    write_environment(root.path(), "-halo", "kind = 'native'\ntags = ['-co-op']\n");
    write_environment(root.path(), "hollow", "kind = 'native'\n");

    let tags = complete(root.path(), "fish", &["wineo", "tag", "remove", "--", "-c"]);
    assert_eq!(tags, ["-co-op"]);
    let names = complete(
        root.path(),
        "fish",
        &["wineo", "tag", "remove", "--", "-co-op", "h"],
    );
    assert_eq!(names, ["hades"]);
    let names = complete(
        root.path(),
        "fish",
        &[
            "wineo", "tag", "remove", "--json", "--", "-co-op", "hades", "-h",
        ],
    );
    assert_eq!(names, ["-halo"]);
    let names = complete(
        root.path(),
        "fish",
        &["wineo", "tag", "add", "--", "-co-op", "h"],
    );
    assert_eq!(names, ["hollow"]);
}

#[test]
fn tag_rm_completes_like_remove() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "hades", "kind = 'native'\ntags = ['co-op']\n");
    write_environment(root.path(), "halo", "kind = 'native'\ntags = ['fps']\n");
    for action in ["remove", "rm"] {
        let tags: Vec<String> = complete(root.path(), "fish", &["wineo", "tag", action, ""])
            .into_iter()
            .filter(|word| !word.starts_with('-'))
            .collect();
        assert_eq!(tags, ["co-op", "fps"], "{action}");
        let names = complete(root.path(), "fish", &["wineo", "tag", action, "co-op", "h"]);
        assert_eq!(names, ["hades"], "{action}");
    }
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "tag", "rm"]),
        ["rm"]
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "tag", "rem"]),
        ["remove"]
    );
}

/// Writes the files `snapshot::list` reads for one label. The manifest records
/// `manifest_prefix` the way the config does, relative for a portable folder.
fn write_snapshot(prefix: &Path, manifest_prefix: &str, name: &str, label: &str) {
    let dir = prefix
        .parent()
        .unwrap()
        .join(".wineo-snapshots")
        .join(name)
        .join(label);
    fs::create_dir_all(dir.join("prefix")).unwrap();
    fs::write(dir.join("config.toml"), "").unwrap();
    let manifest = serde_json::json!({
        "version": 1,
        "environment": name,
        "label": label,
        "prefix": manifest_prefix,
        "layout": "Wine",
        "created_at": "2026-11-03T00:00:00Z",
    });
    fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

/// An environment with its prefix under `root/prefixes`, and one snapshot per label.
fn write_environment_with_snapshots(root: &Path, name: &str, labels: &[&str]) {
    let prefix = root.join("prefixes").join(name);
    fs::create_dir_all(&prefix).unwrap();
    // The manifest has to name the resolved path, which a symlinked temp dir changes.
    let prefix = fs::canonicalize(&prefix).unwrap();
    write_environment(
        root,
        name,
        &format!(
            "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
            prefix.display()
        ),
    );
    for label in labels {
        write_snapshot(&prefix, prefix.to_str().unwrap(), name, label);
    }
}

#[test]
fn snapshot_labels_skip_flags_and_read_names_after_the_separator() {
    let root = tempfile::tempdir().unwrap();
    write_environment_with_snapshots(root.path(), "hades", &["before", "clean"]);
    write_environment_with_snapshots(root.path(), "-x", &["fresh"]);
    let labels = |words: &[&str]| -> Vec<String> {
        complete(root.path(), "fish", words)
            .into_iter()
            .filter(|word| !word.starts_with('-'))
            .collect()
    };

    // A flag before the name doesn't stand in for it.
    for words in [
        &["wineo", "snapshot", "restore", "--yes", "hades", ""][..],
        &["wineo", "snapshot", "restore", "hades", "--yes", ""],
        &["wineo", "-v", "snapshot", "restore", "--yes", "hades", ""],
        &["wineo", "snapshot", "rm", "-v", "hades", ""],
    ] {
        assert_eq!(labels(words), ["before", "clean"], "{words:?}");
    }
    assert_eq!(
        labels(&["wineo", "snapshot", "restore", "--yes", "hades", "c"]),
        ["clean"]
    );

    // After the separator a hyphen starts a name, not a flag.
    assert_eq!(
        labels(&["wineo", "snapshot", "restore", "--", "-x", ""]),
        ["fresh"]
    );
    assert_eq!(
        labels(&["wineo", "snapshot", "restore", "--yes", "--", "-x", ""]),
        ["fresh"]
    );
    assert_eq!(
        labels(&["wineo", "snapshot", "restore", "--", "hades", ""]),
        ["before", "clean"]
    );

    // The folder's value is taken out before the name is read, wherever it sits.
    let dir = root.path().join("portable");
    write_portable(
        &dir,
        "hermes",
        "prefix = 'prefixes/hermes'\nrunner = 'wine'\narch = 'win64'\n",
    );
    write_snapshot(
        &dir.join("prefixes/hermes"),
        "prefixes/hermes",
        "hermes",
        "boat",
    );
    let dir_arg = dir.to_str().unwrap();
    assert_eq!(
        labels(&[
            "wineo",
            "snapshot",
            "restore",
            "--portable",
            dir_arg,
            "--yes",
            "hermes",
            "",
        ]),
        ["boat"]
    );
    assert_eq!(
        labels(&[
            "wineo",
            "snapshot",
            "restore",
            "--yes",
            "--portable",
            dir_arg,
            "hermes",
            "",
        ]),
        ["boat"]
    );
}

#[test]
fn runners_update_completes_family_names() {
    let root = tempfile::tempdir().unwrap();
    let mut offered = complete(root.path(), "fish", &["wineo", "runners", "update", ""]);
    offered.retain(|name| !name.starts_with('-'));
    offered.sort();
    assert_eq!(offered, ["dxvk", "ge-proton", "proton-cachyos", "vkd3d"]);
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "runners", "update", "pro"]),
        ["proton-cachyos"]
    );
    // The command itself is offered after `runners`.
    let actions = complete(root.path(), "fish", &["wineo", "runners", ""]);
    assert!(actions.iter().any(|name| name == "update"), "{actions:?}");
}

#[test]
fn the_old_download_stays_out_of_completion_and_the_new_commands_complete() {
    let root = tempfile::tempdir().unwrap();
    for shell in ["bash", "fish", "zsh"] {
        let has = |offered: &[String], name: &str| offered.iter().any(|word| word == name);
        for words in [&["wineo", ""][..], &["wineo", "d"], &["wineo", "help", ""]] {
            let offered = complete(root.path(), shell, words);
            assert!(!has(&offered, "download"), "{shell} {words:?}: {offered:?}");
        }
        let top = complete(root.path(), shell, &["wineo", ""]);
        assert!(
            has(&top, "runners") && has(&top, "dxvk"),
            "{shell}: {top:?}"
        );

        for parent in ["runners", "dxvk", "vkd3d"] {
            let actions = complete(root.path(), shell, &["wineo", parent, ""]);
            assert!(has(&actions, "download"), "{shell} {parent}: {actions:?}");
            assert!(has(&actions, "update"), "{shell} {parent}: {actions:?}");
        }

        // The runners take a provider, and only the two runner families are
        // offered, though the command parses the other two to refuse them.
        let mut providers = complete(root.path(), shell, &["wineo", "runners", "download", ""]);
        providers.retain(|name| !name.starts_with('-'));
        providers.sort();
        assert_eq!(providers, ["ge-proton", "proton-cachyos"], "{shell}");

        // The components take none, and every download offers its flags.
        for words in [
            &["wineo", "runners", "download", "ge-proton", "--"][..],
            &["wineo", "dxvk", "download", "--"],
            &["wineo", "vkd3d", "download", "--"],
        ] {
            let flags = complete(root.path(), shell, words);
            for flag in ["--list", "--page", "--version"] {
                assert!(has(&flags, flag), "{shell} {words:?}: {flags:?}");
            }
        }
        for parent in ["dxvk", "vkd3d"] {
            let mut values = complete(root.path(), shell, &["wineo", parent, "download", ""]);
            values.retain(|name| !name.starts_with('-'));
            assert_eq!(values, Vec::<String>::new(), "{shell} {parent}");
        }

        // `dxvk update` and `vkd3d update` take no family, only the flags.
        for parent in ["dxvk", "vkd3d"] {
            let offered = complete(root.path(), shell, &["wineo", parent, "update", ""]);
            assert!(has(&offered, "--check"), "{shell} {parent}: {offered:?}");
            assert!(has(&offered, "--json"), "{shell} {parent}: {offered:?}");
            assert!(
                offered.iter().all(|name| name.starts_with('-')),
                "{shell} {parent}: {offered:?}"
            );
        }
    }
}

#[test]
fn update_completes_gog_and_epic_games_only() {
    let root = tempfile::tempdir().unwrap();
    fixture(root.path());
    write_environment(
        root.path(),
        "rimworld",
        "gog_id = '1094900565'\nprefix = '/p'\nrunner = 'wine'\narch = 'win64'\n",
    );
    write_environment(
        root.path(),
        "rally",
        "epic_id = 'Kestrel'\nprefix = '/p'\nrunner = 'wine'\narch = 'win64'\n",
    );
    let mut offered = complete(root.path(), "fish", &["wineo", "update", ""]);
    offered.retain(|word| !word.starts_with('-'));
    offered.sort();
    assert_eq!(offered, ["rally", "rimworld"]);
}

fn write_library(root: &Path, text: &str) {
    let dir = wineo_dirs::config_dir(root);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("library.toml"), text).unwrap();
}

#[test]
fn progress_completes_its_values_and_only_what_clear_can_clear() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "hades", "kind = 'native'\n");
    write_environment(root.path(), "halo", "kind = 'native'\n");
    write_environment(root.path(), "hollow", "kind = 'native'\n");
    write_library(
        root.path(),
        "[environments.hades]\nprogress = 'playing'\n[environments.halo]\nprogress = 'later'\nnotes = 'n'\n[environments.hgone]\nprogress = 'beaten'\nnotes = 'stray'\n",
    );
    let six = [
        "playing",
        "on-hold",
        "plan-to-play",
        "beaten",
        "completed",
        "abandoned",
    ];
    let values = |found: Vec<String>| -> Vec<String> {
        found
            .into_iter()
            .filter(|word| !word.starts_with('-'))
            .collect()
    };
    assert_eq!(
        values(complete(
            root.path(),
            "fish",
            &["wineo", "progress", "set", ""]
        )),
        six
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "progress", "set", "p"]),
        ["playing", "plan-to-play"]
    );
    let mut with_none = six.to_vec();
    with_none.push("none");
    assert_eq!(
        values(complete(
            root.path(),
            "fish",
            &["wineo", "list", "--progress", ""]
        )),
        with_none
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "list", "--progress=n"]),
        ["--progress=none"]
    );

    let mut names = complete(
        root.path(),
        "fish",
        &["wineo", "progress", "set", "beaten", "h"],
    );
    names.sort();
    assert_eq!(names, ["hades", "halo", "hollow"]);
    // `clear` removes a value this wineo doesn't know too, but a stray
    // entry's progress is never cleared.
    for words in [
        &["wineo", "progress", "clear", "h"][..],
        &["wineo", "progress", "clear", "--json", "hades", "h"],
    ] {
        assert_eq!(
            complete(root.path(), "fish", words),
            ["hades", "halo"],
            "{words:?}"
        );
    }
}

#[test]
fn notes_complete_environments_and_for_clear_only_those_with_notes() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "hades", "kind = 'native'\n");
    write_environment(root.path(), "halo", "kind = 'native'\n");
    write_library(
        root.path(),
        "[environments.halo]\nnotes = 'n'\n[environments.hgone]\nnotes = 'stray'\n[environments.\"h/x\"]\nnotes = 'bad name'\n",
    );
    for action in ["show", "edit", "set"] {
        let mut names = complete(root.path(), "fish", &["wineo", "notes", action, "h"]);
        names.sort();
        assert_eq!(names, ["hades", "halo"], "{action}");
    }
    let names = complete(root.path(), "fish", &["wineo", "notes", "clear", "h"]);
    assert_eq!(names, ["halo", "hgone"]);
}

#[test]
fn import_prefix_as_completes_its_two_answers() {
    let root = tempfile::tempdir().unwrap();
    let words = |args: &[&str]| -> Vec<String> {
        complete(root.path(), "fish", args)
            .into_iter()
            .filter(|word| !word.starts_with('-'))
            .collect()
    };
    assert_eq!(
        words(&["wineo", "import", "prefix", "--as", ""]),
        ["game", "software"]
    );
    assert_eq!(
        words(&["wineo", "import", "prefix", "--as", "s"]),
        ["software"]
    );
}

#[test]
fn list_completes_genres_and_details_completes_names() {
    let root = tempfile::tempdir().unwrap();
    write_environment(root.path(), "hades", "kind = 'native'\n");
    let all = complete(root.path(), "fish", &["wineo", "list", "--genre", ""]);
    let keys = || all.iter().filter(|word| !word.starts_with('-'));
    let genres = wineo_core::details::Genre::ALL.map(|genre| genre.key());
    assert!(keys().eq(genres.iter().chain(&["none"])), "{all:?}");
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "list", "--genre=ho"]),
        ["--genre=horror"]
    );
    assert_eq!(
        complete(root.path(), "fish", &["wineo", "details", "h"]),
        ["hades"]
    );
}
