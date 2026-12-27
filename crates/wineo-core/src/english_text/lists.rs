//! Sentences with lists in them, and the odd text a value can bring.

use std::path::Path;

use super::each;
use crate::config::{normalize_title, title_problem, validate_tags, validate_winetricks};
use crate::text::{Text, count, text};

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// A refusal's text, whatever type carries it.
fn refused<T, E: std::fmt::Display>(result: Result<T, E>) -> String {
    match result {
        Ok(_) => panic!("not refused"),
        Err(why) => why.to_string(),
    }
}

/// The singulars nothing else here reaches.
#[test]
fn one_of_anything_is_singular() {
    let (one, label) = (1_u64, "Game");
    for (text, english) in [
        (
            text!(
                "core-download-archive-short",
                expected = one,
                count = count(one),
                received = 0
            ),
            "incomplete archive: expected 1 byte, received 0",
        ),
        (
            text!(
                "core-gog-installer-pieces",
                count = count(one),
                label,
                files = one
            ),
            "Game's Linux installer comes in 1 file, which wineo can't unpack.",
        ),
        (
            text!(
                "core-gog-setup-programs",
                count = count(one),
                label,
                programs = one
            ),
            "Game's Windows installer has 1 setup program, so wineo can't tell which to run.",
        ),
        (
            text!("core-library-repair-all", count = count(one), entries = one),
            "Recovered all 1 recognized entry.",
        ),
    ] {
        assert_eq!(text.to_string(), english);
    }
}

/// One word for each thing: a staging folder, an ID, and canceled.
#[test]
fn the_same_words_are_used_everywhere() {
    let (path, id) = ("/a", "x");
    for (text, english) in [
        (text!("core-import-canceled"), "import canceled"),
        (
            text!("core-art-stage", path),
            "failed to create a staging folder in /a",
        ),
        (
            text!("core-files-stage", path),
            "failed to create a staging folder in /a",
        ),
        (
            text!("core-gog-package-operation", operation = id),
            "x isn't a valid operation ID",
        ),
        (
            text!("core-gog-folder-state-operation", operation = id),
            "invalid GOG operation ID x",
        ),
        (
            text!("core-gog-galaxy-record-operation"),
            "invalid operation ID",
        ),
        (
            text!("core-gog-galaxy-setup-build", build = id),
            "GOG's build ID x isn't one setup can be given",
        ),
    ] {
        assert_eq!(text.to_string(), english);
    }
}

#[test]
fn a_bad_name_lists_each_character_once_in_the_order_found() {
    let problem = |name| crate::name::problem(name).expect("a bad name").to_string();
    each([
        (problem(""), "can't be empty"),
        (problem("a b"), "spaces not allowed"),
        (problem("a/b c/d"), "`/` and spaces not allowed"),
        (
            problem("{x} `y`"),
            "`{` and `}` and spaces and ``` not allowed",
        ),
    ]);
}

#[test]
fn a_bad_tag_or_verb_is_quoted_as_rust_writes_it() {
    each([
        (
            refused(validate_tags(&strings(&["a \"b\""]))),
            "Invalid tag \"a \\\"b\\\"\": spaces and `\"` not allowed.",
        ),
        (
            refused(validate_tags(&strings(&[""]))),
            "Invalid tag \"\": can't be empty.",
        ),
        (
            refused(validate_tags(&strings(&["a", "b", "a"]))),
            "Duplicate tag \"a\".",
        ),
        (
            refused(validate_winetricks(&strings(&[""]))),
            "Invalid winetricks verb: can't be empty.",
        ),
        (
            refused(validate_winetricks(&strings(&["a\tb"]))),
            "Invalid winetricks verb \"a\\tb\": can't contain whitespace.",
        ),
        (
            refused(validate_winetricks(&strings(&["-q"]))),
            "Invalid winetricks verb \"-q\": can't start with '-'.",
        ),
        (
            refused(validate_winetricks(&strings(&["dotnet48", "dotnet48"]))),
            "Duplicate winetricks verb \"dotnet48\".",
        ),
    ]);
}

#[test]
fn a_bad_title_has_one_reason() {
    let problem = |title: &str| title_problem(title).expect("a bad title").to_string();
    each([
        (problem("  "), "Invalid title: can't be empty."),
        (
            problem("a\nb"),
            "Invalid title: can't contain control characters.",
        ),
        (
            problem(" a"),
            "Invalid title: can't start or end with whitespace.",
        ),
        (
            problem(&"a".repeat(121)),
            "Invalid title: can't be longer than 120 characters.",
        ),
        (
            refused(normalize_title(" ")),
            "Invalid title: can't be empty.",
        ),
    ]);
}

#[test]
fn a_config_with_several_defaults_names_them_a_to_z() {
    let path = Path::new("/c/game.toml");
    let text = "kind = 'native'\n[targets.b]\nexe = '/b'\ndefault = true\n[targets.a]\nexe = '/a'\ndefault = true\n[targets.c]\nexe = '/c'\ndefault = true\n";
    let error = crate::config::EnvironmentConfig::parse(path, text).unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid config /c/game.toml: only one target can be the default, found a, b, c"
    );
}

#[test]
fn a_new_emulation_table_says_what_else_it_needs() {
    let refused = |set: &[(&str, &str)]| {
        crate::edit::check_new_emulation(&toml_edit::DocumentMut::new(), set)
            .unwrap_err()
            .to_string()
    };
    each([
        (
            refused(&[("emulation.system", "snes")]),
            "emulation.system needs emulation.emulator and emulation.rom in the same set.",
        ),
        (
            refused(&[("emulation.rom", "/r"), ("emulation.system", "snes")]),
            "emulation.rom needs emulation.emulator in the same set.",
        ),
    ]);
}

#[test]
fn art_formats_end_with_or() {
    use crate::art::{Kind, accepted};
    each([
        (accepted(Kind::Grid).to_string(), "PNG, SVG, JPEG, or WebP"),
        (accepted(Kind::Icon).to_string(), "PNG, SVG, ICO, or JPEG"),
    ]);
}

#[test]
fn a_path_is_contracted_only_when_all_of_it_is_under_home() {
    let paths = super::paths_at(Path::new("/home/ann"));
    let contract = |text: &str| paths.contract_text(text);
    each([
        (
            contract("failed to read /home/ann/g/a.toml: why"),
            "failed to read ~/g/a.toml: why",
        ),
        (
            contract("/home/ann2/g and /home/ann/g, /mnt/home/ann/g, /home/ann."),
            "/home/ann2/g and ~/g, /mnt/home/ann/g, ~.",
        ),
        (
            contract("prefix /home/ann is shared\nwith (/home/ann/b) `/home/ann/c`\n"),
            "prefix ~ is shared\nwith (~/b) `~/c`\n",
        ),
        (
            contract("/home/ann.old /home/ann-2 /home/ann_3 /home/ann/"),
            "/home/ann.old /home/ann-2 /home/ann_3 ~/",
        ),
    ]);
}

#[test]
fn one_line_joins_any_run_of_whitespace() {
    each([(
        crate::error::one_line(" invalid config /c:\n  |\n1 |  nope = 1 \n\n"),
        "invalid config /c: | 1 | nope = 1",
    )]);
}

#[test]
fn other_heroic_games_on_a_prefix_are_counted_and_named() {
    use crate::heroic::HeroicSharedPrefix;
    use crate::heroic_import::shared_prefix_lines;
    let games = |count: usize| {
        (0..count)
            .map(|n| HeroicSharedPrefix {
                id: format!("id{n}"),
                title: format!("Game {n}"),
            })
            .collect::<Vec<_>>()
    };
    let line = |count, adopt, verbose| {
        let lines = shared_prefix_lines(&games(count), adopt, verbose);
        assert_eq!(lines.len(), 1);
        lines[0].to_string()
    };
    assert!(shared_prefix_lines(&[], false, true).is_empty());
    each([
        (
            line(1, false, false),
            "1 other Heroic game uses this prefix: Game 0. Copying includes the whole prefix.",
        ),
        (
            line(1, true, true),
            "1 other Heroic game uses this prefix: Game 0 (id0). Adoption shares mutable state.",
        ),
        (
            line(2, true, false),
            "2 other Heroic games use this prefix: Game 0, Game 1. Adoption shares mutable state.",
        ),
        (
            line(2, false, true),
            "2 other Heroic games use this prefix: Game 0 (id0), Game 1 (id1). Copying includes the whole prefix.",
        ),
    ]);
    let titles: Vec<String> = (0..1000).map(|n| format!("Game {n}")).collect();
    assert_eq!(
        line(1000, false, false),
        format!(
            "1000 other Heroic games use this prefix: {}. Copying includes the whole prefix.",
            titles.join(", ")
        )
    );
}

#[test]
fn links_a_copied_runner_needs_are_counted() {
    use crate::heroic_import::runner_dependency_lines;
    use crate::import::ExternalDependency;
    let links = |count: usize| {
        (0..count)
            .map(|n| ExternalDependency {
                source: format!("/r/{n}").into(),
                target: format!("/t/{n}").into(),
            })
            .collect::<Vec<_>>()
    };
    let lines = |count, verbose| {
        runner_dependency_lines(&links(count), verbose)
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
    };
    assert!(lines(0, true).is_empty());
    assert_eq!(
        lines(1, false),
        ["1 external link remains required by the copied runner"]
    );
    assert_eq!(
        lines(2, true),
        [
            "2 external links remain required by the copied runner",
            "/r/0 -> /t/0",
            "/r/1 -> /t/1"
        ]
    );
    assert_eq!(
        lines(1000, false),
        ["1000 external links remain required by the copied runner"]
    );
}

#[test]
fn an_emulation_key_set_alone_says_what_else_it_needs() {
    use crate::edit::check_new_emulation;
    let needs = |set: &[(&str, &str)]| {
        check_new_emulation(&toml_edit::DocumentMut::new(), set)
            .unwrap_err()
            .to_string()
    };
    each([
        (
            needs(&[("emulation.fullscreen", "true")]),
            "emulation.fullscreen needs emulation.emulator and emulation.rom in the same set.",
        ),
        (
            needs(&[("emulation.rom", "/r"), ("emulation.fullscreen", "true")]),
            "emulation.rom needs emulation.emulator in the same set.",
        ),
    ]);
}

#[test]
fn a_steam_games_install_state_reads_in_words() {
    use crate::report::InstallReport;
    use crate::steam::AppState;
    let shown = |state| {
        let report = InstallReport::from(state);
        let label = report.label().to_string();
        match report.problem {
            Some(problem) => format!("{label}: {problem}"),
            None => label,
        }
    };
    each([
        (shown(AppState::Installed), "installed"),
        (shown(AppState::Updating), "updating"),
        (shown(AppState::NotInstalled), "not installed"),
        (shown(AppState::Installing(None)), "installing"),
        (shown(AppState::Installing(Some(0))), "installing 0%"),
        (shown(AppState::Installing(Some(42))), "installing 42%"),
        (shown(AppState::InstallQueued), "install queued"),
        (shown(AppState::Uninstalling), "uninstalling"),
        (
            shown(AppState::Unavailable("/s {1}".into())),
            "unavailable: Steam's library at /s {1} isn't available",
        ),
        (
            shown(AppState::Unknown(Text::plain("Steam isn't found"))),
            "unknown: Steam isn't found",
        ),
    ]);
}

#[test]
fn an_art_record_with_the_wrong_file_lists_the_ones_it_can_have() {
    let path = std::path::Path::new("/art/art.toml");
    let refused =
        |text: &str| crate::error::chain(&crate::art::ArtConfig::parse(path, text).unwrap_err());
    each([
        (
            refused("[icon]\nfile = 'icon.gif'\nmanual = '/a'\n"),
            "invalid config /art/art.toml: `icon.file` must be one of icon.png, icon.svg, icon.ico, icon.jpg",
        ),
        (
            refused("[targets.alt.hero]\nfile = 'icon.png'\nmanual = '/a'\n"),
            "invalid config /art/art.toml: `targets.alt.hero.file` must be one of hero.png, hero.svg, hero.jpg, hero.webp",
        ),
    ]);
}

#[test]
fn a_bad_verb_keeps_the_sentence_it_was_refused_with() {
    use crate::text::text;
    let refused = |verb: &str| validate_winetricks(&strings(&["corefonts", verb])).unwrap_err();
    assert_eq!(refused(""), text!("core-runners-winetricks-verb-empty"));
    assert_eq!(
        refused("a b"),
        text!("core-runners-winetricks-verb-whitespace", verb = "\"a b\"")
    );
    assert_eq!(
        refused("-q"),
        text!("core-runners-winetricks-verb-dash", verb = "\"-q\"")
    );
}

#[test]
fn a_bad_names_problem_is_a_sentence_of_wineos() {
    use crate::text::{list, text};
    let problem = |name| crate::name::problem(name).unwrap();
    assert_eq!(problem(""), text!("core-config-name-empty"));
    let found = [Text::plain("`/`"), text!("core-config-name-spaces")];
    assert_eq!(
        problem("a/b c"),
        text!(
            "core-config-name-characters",
            characters = list(&found, text!("core-list-and"))
        )
    );
}

#[test]
fn a_process_that_cant_be_signalled_is_named_by_its_number() {
    let failed = crate::text::text!("core-process-signal", pid = 42_u32);
    assert_eq!(failed.to_string(), "failed to signal process 42");
}
