//! What's said about `library.toml`, put together again in another language
//! with what it holds, and the English of the forms no other test shows.

use super::check::inspect;
use super::repair::back_up;
use super::{
    Problem, RepairReport, ViewRecovery, load, normalize_preset_name, repair, set_favorite,
};
use crate::error::Error;
use crate::paths::Paths;
use crate::text::{Message, Text, said_in};

fn fixture(text: impl AsRef<[u8]>) -> (tempfile::TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| home.clone().into_os_string()))
            .unwrap();
    let file = paths.library_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
    (root, paths)
}

/// Every finding in `text`, worded by `catalog`.
fn findings(catalog: &'static str, text: &str) -> Vec<String> {
    let (_root, paths) = fixture(text);
    inspect(&paths)
        .findings
        .into_iter()
        .map(|finding| said_in(catalog, finding.message))
        .collect()
}

#[test]
fn an_unreadable_file_is_worded_with_why() {
    const OWN: &str = r#"
core-library-unreadable = NO: { $reason }
core-library-unreadable-line = NO AT { $line }: { $reason }
core-library-schema-version = VERSION { $version }
core-error-library-newer = NEWER
"#;
    let said = |text: &[u8]| {
        let (_root, paths) = fixture(text);
        let problem = load(&paths).problem.unwrap();
        said_in(OWN, problem.message())
    };
    assert_eq!(said(b"schema_version = 0\n"), "NO: VERSION 0");
    assert_eq!(said(b"schema_version = 2\n"), "NEWER");
    // The parser's and the standard library's own words stay as they are.
    assert_eq!(
        said(b"schema_version = 1\n[view\n"),
        "NO AT 2: unclosed table, expected `]`"
    );
    assert_eq!(said(b"\xff"), "NO: stream did not contain valid UTF-8");
    let spaced = Problem {
        reason: Text::plain(" why\n"),
        line: Some(3),
        newer_version: false,
    };
    assert_eq!(said_in(OWN, spaced.message()), "NO AT 3: why");
}

#[test]
fn a_finding_is_worded_with_what_was_expected_and_found() {
    const OWN: &str = r#"
core-library-field-invalid = { $path } WANTS { $expected }, HAS { $found }
core-library-key-unknown = WHAT'S { $path }
core-library-expected-bool = YES OR NO
core-library-expected-table = TABLE
core-library-expected-text = TEXT
core-library-expected-date = DATE
core-library-expected-id = ID
core-library-expected-number = { $least } TO { $most }
core-library-expected-one-of = ONE OF { $keys }
core-library-expected-stores = STORES { $ids }
core-library-expected-platforms = PLATFORMS { $ids }
core-library-expected-tags = TAGS
core-library-expected-progress = PROGRESS { $keys }
core-library-expected-folders = FOLDERS
core-library-expected-app-id = APP ID
core-library-expected-font = FONT
core-library-expected-language = LANGUAGE
core-library-found-table = A TABLE
core-library-found-tables = TABLES
core-list-comma = { "/" }
"#;
    let said = |text| findings(OWN, text).join("\n");
    for (text, expected) in [
        ("future = 1\n", "WHAT'S future"),
        ("view = 1\n", "view WANTS TABLE, HAS 1"),
        ("[[view]]\n", "view WANTS TABLE, HAS TABLES"),
        (
            "[view]\ndescending = \"no\"\n",
            "view.descending WANTS YES OR NO, HAS \"no\"",
        ),
        ("[view.zoom]\n", "view.zoom WANTS 60 TO 200, HAS A TABLE"),
        (
            "[steam.games]\n1 = \"x\"\n",
            "steam.games.1 WANTS ONE OF baseline/dismissed/imported/claimed, HAS \"x\"",
        ),
        (
            "[steam.games]\nx = \"baseline\"\n",
            "steam.games.x WANTS APP ID, HAS \"baseline\"",
        ),
        (
            "[steam]\nbaselined = [1]\n",
            "steam.baselined WANTS FOLDERS, HAS 1",
        ),
        (
            "[presets.a]\ntags = 1\n",
            "presets.a.tags WANTS TAGS, HAS 1",
        ),
        (
            "[appearance]\nfont = 1\nlanguage = 2\n",
            "appearance.font WANTS FONT, HAS 1\nappearance.language WANTS LANGUAGE, HAS 2",
        ),
        (
            "[environments.a]\nadded = 1\nid = 2\nnotes = 3\n",
            "environments.a.added WANTS DATE, HAS 1\nenvironments.a.id WANTS ID, HAS 2\nenvironments.a.notes WANTS TEXT, HAS 3",
        ),
    ] {
        assert_eq!(said(text), expected, "{text}");
    }
    let lists = said("[presets.a]\nstores = 1\nplatforms = 2\nprogress = 3\n");
    let lists: Vec<&str> = lists.lines().collect();
    for (line, starts) in lists.iter().zip([
        "presets.a.stores WANTS STORES steam/",
        "presets.a.platforms WANTS PLATFORMS ",
        "presets.a.progress WANTS PROGRESS none/playing/on-hold/",
    ]) {
        assert!(line.starts_with(starts), "{line}");
        assert!(!line.contains("expected"), "{line}");
    }
    assert_eq!(lists.len(), 3);
}

#[test]
fn a_long_value_is_cut_only_where_it_can_be_long() {
    const OWN: &str = "core-library-field-invalid = { $found }\ncore-library-expected-one-of = O\ncore-library-expected-bool = B\ncore-list-comma = C\n";
    let long = "é".repeat(80);
    let quoted = format!("\"{long}\"");
    let cut = format!("\"{}...", "é".repeat(59));
    assert_eq!(
        findings(
            OWN,
            &format!("[environments.a]\nprogress = {quoted}\nhidden = {quoted}\n")
        ),
        [cut, quoted]
    );
}

#[test]
fn a_theme_that_cant_be_used_is_worded_with_its_id() {
    const OWN: &str = r#"
core-library-field-invalid = { $expected }
core-library-expected-theme-id = ID
core-library-expected-theme = BUILT IN OR { $prefix }
core-library-expected-theme-file = NO { $id }
core-library-expected-theme-readable = BAD { $id }
core-library-expected-theme-kind = { $kind ->
    [dark] DARK
   *[light] LIGHT
}
"#;
    let (_root, paths) = fixture(
        "[appearance]\ndark = \"daylight\"\nlight = \"midnight\"\ntheme = \"custom:gone\"\n",
    );
    let said = |catalog| -> Vec<String> {
        inspect(&paths)
            .findings
            .into_iter()
            .map(|finding| said_in(catalog, finding.message))
            .collect()
    };
    assert_eq!(said(OWN), ["DARK", "LIGHT", "NO gone"]);
    let english: Vec<String> = inspect(&paths)
        .findings
        .iter()
        .map(|finding| finding.message.to_string())
        .collect();
    assert_eq!(
        english,
        [
            "library.toml: appearance.dark: expected a dark theme, found \"daylight\"",
            "library.toml: appearance.light: expected a light theme, found \"midnight\"",
            "library.toml: appearance.theme: expected a theme file in themes/ (gone.toml is missing), found \"custom:gone\"",
        ]
    );

    std::fs::create_dir_all(paths.themes_dir()).unwrap();
    std::fs::write(paths.themes_dir().join("bad.toml"), "[").unwrap();
    std::fs::write(
        paths.library_file(),
        "[appearance]\ndark = \"custom:bad\"\nlight = \"what\"\ntheme = 1\n",
    )
    .unwrap();
    assert_eq!(said(OWN), ["BAD bad", "BUILT IN OR custom:", "ID"]);
}

#[test]
fn two_actions_on_one_button_are_worded_with_what_happened() {
    const OWN: &str = r#"
core-library-button-taken = { $action } NOT { $wanted } OF { $taken_by } BUT { $button }
core-library-button-taken-none = { $action } NOT { $wanted } OF { $taken_by }
"#;
    assert_eq!(
        findings(OWN, "[input.buttons]\nback = \"a\"\n"),
        ["back NOT a OF confirm BUT b"]
    );
    assert_eq!(
        findings(OWN, "[input.buttons]\nconfirm = \"y\"\n"),
        ["favorite NOT y OF confirm"]
    );
}

#[test]
fn a_preset_name_is_refused_and_found_by_the_same_rule() {
    const OWN: &str = r#"
core-library-preset-name = { $rule } { $most }
core-library-field-invalid = { $expected }
core-library-found-table = TABLE
core-library-expected-preset-name = WANTS { $rule } { $most }
"#;
    let long = "y".repeat(61);
    for (name, key, rule) in [
        ("a\\tb", "control", "can't contain control characters"),
        (" a", "space", "can't start or end with whitespace"),
        (&long, "long", "can't be longer than 60 characters"),
    ] {
        let text = format!("[presets.\"{name}\"]\n");
        assert_eq!(findings(OWN, &text), [format!("WANTS {key} 60")]);
        let (_root, paths) = fixture(&text);
        let english = inspect(&paths).findings[0].message.to_string();
        assert!(
            english.ends_with(&format!(
                ": expected a preset name that {rule}, found a table"
            )),
            "{english}"
        );
    }
    let refused = normalize_preset_name(" ").unwrap_err();
    assert_eq!(said_in(OWN, refused), "empty 60");
}

#[test]
fn a_repair_is_worded_a_sentence_for_each_part() {
    const OWN: &str = r#"
core-library-repair = { $sentences }|{ $backup }
core-list-sentences = { "/" }
core-library-repair-none = NONE
core-library-repair-one = ONE
core-library-repair-all = ALL { $entries }
core-library-repair-some = { $full } OF { $entries }
core-library-repair-some-partly = { $full } OF { $entries }, { $partly } PARTLY
core-library-repair-incomplete = SOME LOST
core-library-repair-sort = SORT { $recovery }
core-library-repair-appearance = LOOK { $recovery }
core-library-repair-desktop = DESKTOP { $recovery }
core-library-repair-controller = PAD { $recovery }
core-library-repair-presets = PRESETS { $recovery }
core-library-repair-steam = STEAM { $recovery }
core-library-repair-steam-partly = STEAM LOST { $dropped }
"#;
    let report = |entries, full, partly| RepairReport {
        entries,
        full,
        partly,
        view: ViewRecovery::Absent,
        appearance: ViewRecovery::Absent,
        desktop: ViewRecovery::Absent,
        details: ViewRecovery::Absent,
        list: ViewRecovery::Absent,
        input: ViewRecovery::Absent,
        presets: ViewRecovery::Absent,
        steam: ViewRecovery::Absent,
        steam_dropped: 0,
        dropped_text: false,
        backup: "/c/kept".into(),
    };
    let said = |report: RepairReport| said_in(OWN, report.text());
    assert_eq!(said(report(0, 0, 0)), "NONE|kept");
    assert_eq!(said(report(1, 1, 0)), "ONE|kept");
    assert_eq!(said(report(2, 2, 0)), "ALL 2|kept");
    assert_eq!(said(report(3, 1, 0)), "1 OF 3/SOME LOST|kept");
    assert_eq!(said(report(4, 1, 2)), "1 OF 4, 2 PARTLY/SOME LOST|kept");
    assert_eq!(
        said(RepairReport {
            view: ViewRecovery::Recovered,
            appearance: ViewRecovery::Partly,
            desktop: ViewRecovery::Lost,
            input: ViewRecovery::Recovered,
            presets: ViewRecovery::Partly,
            steam: ViewRecovery::Partly,
            steam_dropped: 5,
            ..report(0, 0, 0)
        }),
        "NONE/SOME LOST/SORT recovered/LOOK partly/DESKTOP lost/PAD recovered/PRESETS partly/STEAM LOST 5|kept"
    );
    assert_eq!(
        said(RepairReport {
            steam: ViewRecovery::Lost,
            ..report(1, 1, 0)
        }),
        "ONE/SOME LOST/STEAM lost|kept"
    );
}

#[test]
fn every_count_in_a_repair_can_pick_a_form() {
    const OWN: &str = r#"
core-library-repair = { $sentences }
core-library-repair-incomplete = -
core-list-sentences = { "" }
core-library-repair-some = { $count ->
    [one] A
   *[other] AA
}{ $full_count ->
    [one] B
   *[other] BB
}
core-library-repair-some-partly = { $count ->
    [one] A
   *[other] AA
}{ $full_count ->
    [one] B
   *[other] BB
}{ $partly_count ->
    [one] C
   *[other] CC
}
"#;
    for (entries, full, partly, own, english) in [
        (1, 0, 0, "ABB-", "Recovered 0 of 1 recognized entry fully."),
        (
            3,
            1,
            0,
            "AAB-",
            "Recovered 1 of 3 recognized entries fully.",
        ),
        (
            3,
            2,
            0,
            "AABB-",
            "Recovered 2 of 3 recognized entries fully.",
        ),
        (
            1,
            0,
            1,
            "ABBC-",
            "Recovered 0 of 1 recognized entry fully and 1 partly.",
        ),
        (
            4,
            1,
            1,
            "AABC-",
            "Recovered 1 of 4 recognized entries fully and 1 partly.",
        ),
        (
            4,
            1,
            2,
            "AABCC-",
            "Recovered 1 of 4 recognized entries fully and 2 partly.",
        ),
        (
            4,
            2,
            1,
            "AABBC-",
            "Recovered 2 of 4 recognized entries fully and 1 partly.",
        ),
        (
            5,
            2,
            2,
            "AABBCC-",
            "Recovered 2 of 5 recognized entries fully and 2 partly.",
        ),
    ] {
        let text = RepairReport {
            entries,
            full,
            partly,
            view: ViewRecovery::Absent,
            appearance: ViewRecovery::Absent,
            desktop: ViewRecovery::Absent,
            details: ViewRecovery::Absent,
            list: ViewRecovery::Absent,
            input: ViewRecovery::Absent,
            presets: ViewRecovery::Absent,
            steam: ViewRecovery::Absent,
            steam_dropped: 0,
            dropped_text: false,
            backup: "/c/kept".into(),
        }
        .text();
        assert_eq!(
            text.to_string(),
            format!("{english} Some data could not be recovered.\nOriginal saved as kept.")
        );
        assert_eq!(said_in(OWN, text), own);
    }
}

#[test]
fn a_file_that_cant_be_read_or_backed_up_is_worded_whole() {
    const OWN: &str = r#"
core-files-read = READ { $path }
core-library-back-up = { $path } TO { $copy }
"#;
    let (_root, paths) = fixture("[broken\n");
    let file = paths.library_file();
    let lost = file.with_file_name("gone").join("library.toml");
    let error = back_up(&lost, "now", b"").unwrap_err();
    let lost = lost.display();
    assert_eq!(
        said_in(OWN, Message::of_error(&error)),
        format!("{lost} TO {lost}.broken-now: No such file or directory (os error 2)")
    );

    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let read = format!("READ {}: Is a directory (os error 21)", file.display());
    let error = repair(&paths).unwrap_err();
    assert_eq!(said_in(OWN, Message::of_error(&error)), read);
    let error = set_favorite(&paths, "a", true).unwrap_err();
    assert!(matches!(error, Error::Io { .. }));
    assert_eq!(said_in(OWN, Message::of_error(&error)), read);
}
