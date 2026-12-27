use std::path::Path;

use wineo_l10n::check;

use super::*;

fn source() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
}

#[test]
fn every_catalog_parses_and_has_every_english_message() {
    assert_eq!(check::catalogs(CATALOGS), Vec::<String>::new());
}

#[test]
fn every_message_the_app_names_exists_and_every_one_is_used() {
    assert_eq!(check::usage(&[source()], CATALOGS), Vec::<String>::new());
}

#[test]
fn no_code_branches_on_display_text() {
    let problems = check::comparisons(&[source()], include_str!("compared_text.txt"));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Errors are worded where they're shown, so one made into a plain string is
/// English in every language.
#[test]
fn no_code_flattens_an_error() {
    let problems = check::flattened(&[source()], include_str!("plain_errors.txt"));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Files that pass `Saying::plain` as a function, how often, and why what it's
/// given isn't kept.
const DRAWN: &[(&str, usize, &str)] = &[
    (
        "flow/emulated/view.rs",
        2,
        "a tile's words, made for each draw",
    ),
    ("flow/epic.rs", 2, "a tile's words, made for each draw"),
    ("flow/gog.rs", 2, "a tile's words, made for each draw"),
    ("flow/steam.rs", 1, "a tile's words, made for each draw"),
    (
        "settings/view.rs",
        1,
        "a list's problem, made for each draw",
    ),
];

/// Each line of `source` that hands `Saying::plain` words made then and
/// there, which would stay in the language they were made in, or passes it as
/// a function.
fn kept_words(source: &str) -> Vec<usize> {
    const MADE: &[&str] = &["tr!(", ".whole()", ".within(", "language::", "words::"];
    source
        .match_indices("Saying::plain")
        .filter(|(at, name)| {
            // Passed as a function, it takes what no one can see here.
            let Some(inside) = source[at + name.len()..].strip_prefix('(') else {
                return true;
            };
            let mut depth = 1;
            let end = inside.find(|c| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                depth == 0
            });
            let inside = &inside[..end.unwrap_or(inside.len())];
            MADE.iter().any(|made| inside.contains(made))
        })
        .map(|(at, _)| source[..at].lines().count())
        .collect()
}

/// A `Saying` has no `From<String>` outside tests, so `plain` is the only way
/// to keep text as it is. This reads what's written inside its call: words
/// put in a variable first, or in a plain `String` a page keeps, aren't seen.
#[test]
fn no_code_keeps_words_it_already_made() {
    assert_eq!(
        kept_words(
            "a(Saying::plain(name));\n\
             b(Saying::plain(\n    tr!(\"tray-quit\"),\n));\n\
             c(Saying::plain(error.whole()));\n\
             d(Saying::plain(name.to_owned()), tr!(\"tray-quit\"));\n\
             e(reason.map(Saying::plain));\n\
             f(Saying::plain(words::platform(platform)));\n"
        ),
        [2, 5, 7, 8]
    );
    let mut folders = vec![source().to_owned()];
    let mut problems = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|kind| kind == "rs")
                && path != source().join("language/tests.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                let found = kept_words(&text);
                let listed = DRAWN.iter().find(|(file, ..)| path == source().join(file));
                if found.len() != listed.map_or(0, |(_, count, _)| *count) {
                    problems.push(format!("{}: lines {found:?}", path.display()));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "make these with `said` or `framed`, or list them in `DRAWN` with why:\n{}",
        problems.join("\n")
    );
}

#[test]
fn a_hint_is_added_to_a_failure_once() {
    let hint = || "Finish it from the library.".to_owned();
    let shown = |saying: Saying| saying.with_hint(hint()).whole();
    let missing = || Saying::top(&wineo_core::Error::ExeNotFound("game.exe".into()));
    let plain = missing().whole();
    assert_eq!(
        shown("It stopped".into()),
        "It stopped. Finish it from the library."
    );
    assert_eq!(
        shown("It stopped.".into()),
        "It stopped. Finish it from the library."
    );
    // One it has already is known by how it was made, not by its words.
    let already = Saying::from("It stopped").with_hint(hint());
    assert_eq!(shown(already.clone()), already.whole());
    assert_eq!(shown(missing()), format!("{plain}. {}", hint()));
    // Core's part is in the language it's drawn in, not the one the hint
    // was added in, and the hint is still there once.
    let hinted = missing().with_hint(hint());
    wineo_l10n::with_language("en-x-pseudo", || {
        let pseudo = hinted.whole();
        assert!(!pseudo.contains(&plain), "{pseudo}");
        assert_eq!(pseudo.matches(&hint()).count(), 1, "{pseudo}");
        assert_eq!(hinted.clone().with_hint(hint()).whole(), pseudo);
    });
}

/// A hint made in one language is drawn in another, once.
#[test]
fn a_hint_follows_a_change_of_language() {
    let hinted = wineo_l10n::with_language("en-x-pirate", || {
        Saying::top(&wineo_core::Error::ExeNotFound("game.exe".into()))
            .with_hint(Saying::said(|| tr!("store-finish-install-again")))
    });
    let hint = || tr!("store-finish-install-again");
    let pirate = wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(hinted.whole().matches(&hint()).count(), 1);
        hint()
    });
    let english = hinted.whole();
    assert!(english.ends_with(&format!(". {}", hint())), "{english}");
    assert!(!english.contains(&pirate), "{english}");
    assert_eq!(english, hinted.english());
}

#[test]
fn sayings_on_lines_of_their_own_and_on_one() {
    let core = Saying::top(&wineo_core::Error::AlreadyRunning("game".into()));
    let lines = Saying::lines(vec!["one\n two".into(), core.clone()]);
    assert_eq!(lines.whole(), format!("one\n two\n{}", core.whole()));
    assert_eq!(
        lines.one_line().whole(),
        format!("one two {}", core.whole())
    );
    assert_eq!(Saying::lines(vec![core.clone()]), core);
}

/// Tooltips, placeholders, and pick lists go through `ui`'s wrappers, which
/// note their text for the pseudo sweep, since no layout reaches it.
#[test]
fn every_view_builds_its_unlaid_text_through_the_noting_wrappers() {
    let problems = check::direct_widgets(&[source()], "ui.rs");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Call sites name the app's wrapper as `tr!`, so the usage check reads them
/// as it reads the library's.
#[test]
fn the_usage_check_sees_a_misspelled_id_through_the_wrapper() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("main.rs"),
        "use crate::language::tr;\nfn shown() -> String { tr!(\"tray-opne\") }\n",
    )
    .unwrap();
    let problems = check::usage(&[root.path()], CATALOGS);
    assert!(
        problems
            .iter()
            .any(|problem| problem.ends_with("main.rs:2: en-US has no message tray-opne")),
        "{problems:?}"
    );
}

#[test]
fn the_wrapper_registers_the_app_catalogs_before_its_first_message() {
    // Whichever test runs first, the app's own message comes back, not
    // its id.
    assert_eq!(tr!("tray-quit"), "Quit");
    register();
    assert_eq!(tr!("tray-quit"), "Quit");
}

#[test]
fn pirate_english_is_one_with_language_away() {
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(tr!("tray-quit"), "Abandon ship");
        assert_eq!(key(), "en-x-pirate");
    });
    assert_eq!(key(), "en-US");
}

#[test]
fn only_a_variable_naming_a_shipped_language_overrides_the_setting() {
    assert!(!Env::default().overrides());
    assert!(Env::of(&[(VARIABLE, "en-x-pirate")]).overrides());
    assert!(Env::of(&[(VARIABLE, "en-GB")]).overrides());
    assert!(!Env::of(&[(VARIABLE, "")]).overrides());
    assert!(!Env::of(&[(VARIABLE, "pirate_speak")]).overrides());
    assert!(!Env::of(&[(VARIABLE, "x-klingon")]).overrides());
    assert!(!Env::of(&[("LANG", "en_US.UTF-8")]).overrides());
}

#[test]
fn a_switch_in_a_test_only_records_it() {
    switch(wineo_l10n::find("en-x-pirate").unwrap());
    assert_eq!(live::take(), ["en-x-pirate"]);
    assert_eq!(key(), "en-US");
    assert_eq!(tr!("tray-quit"), "Quit");
}

/// Reads `id = value` pairs from one catalog file, with a message's later
/// lines folded in, so a plural compares as a whole.
fn messages(path: &Path) -> std::collections::BTreeMap<String, String> {
    let mut found: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut current: Option<String> = None;
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let id = line.split_once(" =").filter(|(id, _)| {
            id.starts_with(|c: char| c.is_ascii_lowercase())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
        if let Some((id, rest)) = id {
            found.insert(id.to_owned(), vec![rest.trim().to_owned()]);
            current = Some(id.to_owned());
        } else if line.starts_with('#') {
            current = None;
        } else if let Some(id) = &current {
            found.get_mut(id).unwrap().push(line.to_owned());
        }
    }
    found
        .into_iter()
        .map(|(id, lines)| (id, lines.join("\n").trim().to_owned()))
        .collect()
}

/// `text` without the pirate suffixes at the end of each line, since tacking
/// one on leaves the words themselves untranslated.
fn without_suffixes(text: &str) -> String {
    const SUFFIXES: [&str; 5] = [", arr", " arr", ", matey", " matey", "!"];
    text.lines()
        .map(|line| {
            let mut line = line.trim();
            while let Some(shorter) = SUFFIXES.iter().find_map(|suffix| line.strip_suffix(suffix)) {
                line = shorter.trim_end();
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `text` is only placeables like `{ $name }` or `{ ", " }`,
/// punctuation, and whitespace, which leaves no words to translate.
fn nothing_to_translate(text: &str) -> bool {
    let mut rest = text;
    let mut outside = String::new();
    while let Some(open) = rest.find('{') {
        outside.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            return false;
        };
        let inner = rest[open + 1..open + close].trim();
        let variable = inner.strip_prefix('$').is_some_and(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
        // A quoted literal holds words of its own unless it's punctuation.
        let literal = inner.len() >= 2
            && inner.starts_with('"')
            && inner.ends_with('"')
            && !inner[1..inner.len() - 1].chars().any(char::is_alphanumeric);
        if !variable && !literal {
            // A select or a call, whose variants hold words.
            return false;
        }
        rest = &rest[open + close + 1..];
    }
    outside.push_str(rest);
    !outside.chars().any(char::is_alphanumeric)
}

/// Every message `tag`'s catalog leaves word for word as en-US, give or
/// take a pirate suffix, which is how a string nobody translated would look.
/// Messages with nothing to translate count on neither side.
fn same_as_english(tag: &str) -> (Vec<String>, usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let mut same = Vec::new();
    let mut total = 0;
    for file in std::fs::read_dir(root.join("en-US")).unwrap() {
        let name = file.unwrap().file_name();
        let english = messages(&root.join("en-US").join(&name));
        let translated = messages(&root.join(tag).join(&name));
        let english: Vec<_> = english
            .iter()
            .filter(|(_, text)| !nothing_to_translate(text))
            .collect();
        total += english.len();
        same.extend(
            english
                .into_iter()
                .filter(|(id, text)| {
                    translated.get(id.as_str()).is_some_and(|translated| {
                        without_suffixes(translated) == without_suffixes(text)
                    })
                })
                .map(|(id, _)| id.clone()),
        );
    }
    same.sort();
    (same, total)
}

const SAME: &str = include_str!("same_as_english.txt");
/// What Shakespearean English also leaves plain, beside `SAME`.
const SAME_BARD: &str = include_str!("same_as_english_bard.txt");

fn listed(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// The most messages, in tenths of a percent, the list may hold. The
/// glossary keeps names English, so the list is the real check: this only
/// catches it growing past what names explain.
const MOST_SAME_PER_MILLE: usize = 250;
/// Shakespearean English keeps field labels plain too, so it gets more room.
const MOST_SAME_BARD_PER_MILLE: usize = 350;

#[test]
fn a_pirate_suffix_alone_still_reads_as_english() {
    for pirate in [
        "Saved, arr",
        "Saved arr",
        "Saved, matey!",
        "Saved matey",
        "Saved!  ",
        "Saved, arr, matey!",
    ] {
        assert_eq!(without_suffixes(pirate), "Saved", "{pirate}");
    }
    assert_eq!(
        without_suffixes("{ $count ->\n    [one] One file, arr\n   *[other] Files!\n}"),
        "{ $count ->\n[one] One file\n*[other] Files\n}"
    );
    assert_eq!(without_suffixes("Saved it"), "Saved it");
    assert_eq!(without_suffixes("Ye starboard"), "Ye starboard");
}

#[test]
fn only_placeables_and_punctuation_leave_nothing_to_translate() {
    for text in [
        "{ $name } ({ $id })",
        "{ $id }: { $error }",
        "{ \", \" }",
        "{ $first }, { $second }",
    ] {
        assert!(nothing_to_translate(text), "{text}");
    }
    for text in [
        "Runners / { $name }: { $reason }",
        "installing { $percent }%",
        "{ $count ->\n    [one] { $count } game\n   *[other] { $count } games\n}",
        "Filters ({ $count })",
        "#rrggbb",
        "{ \"Saved\" }",
        "{ $name }{ \" (copy)\" }",
    ] {
        assert!(!nothing_to_translate(text), "{text}");
    }
}

#[test]
fn pirate_english_reads_differently_unless_the_message_is_a_listed_bare_name() {
    let (same, total) = same_as_english("en-x-pirate");
    let allowed = listed(SAME);
    let unlisted: Vec<_> = same.iter().filter(|id| !allowed.contains(id)).collect();
    assert!(
        unlisted.is_empty(),
        "these pirate messages match en-US word for word; flavor them, or list a bare name in same_as_english.txt: {unlisted:?}"
    );
    let stale: Vec<_> = allowed.iter().filter(|id| !same.contains(id)).collect();
    assert!(
        stale.is_empty(),
        "these listed messages now differ, are gone, or have nothing to translate; take them off the list: {stale:?}"
    );
    assert!(
        allowed.len() * 1000 <= total * MOST_SAME_PER_MILLE,
        "{} of {total} messages are listed as the same as en-US",
        allowed.len()
    );
}

#[test]
fn shakespearean_english_reads_differently_unless_the_message_is_listed() {
    let (same, total) = same_as_english("en-x-bard");
    let (shared, own) = (listed(SAME), listed(SAME_BARD));
    let unlisted: Vec<_> = same
        .iter()
        .filter(|id| !shared.contains(id) && !own.contains(id))
        .collect();
    assert!(
        unlisted.is_empty(),
        "these Shakespearean messages match en-US word for word; flavor them, or list a bare name in same_as_english_bard.txt: {unlisted:?}"
    );
    let stale: Vec<_> = own
        .iter()
        .filter(|id| !same.contains(id) || shared.contains(id))
        .collect();
    assert!(
        stale.is_empty(),
        "these listed messages now differ, are gone, have nothing to translate, or are in same_as_english.txt; take them off the list: {stale:?}"
    );
    assert!(
        same.len() * 1000 <= total * MOST_SAME_BARD_PER_MILLE,
        "{} of {total} messages are the same as en-US",
        same.len()
    );
}

/// Messages that say settings for what they are, config values, and not
/// the Settings page.
const SETTINGS_AS_VALUES: [&str; 6] = [
    "settings-emulator-options-note-dolphin",
    "portable-changed-settings",
    "settings-advanced-switch",
    "flow-heroic-launch-settings",
    "flow-heroic-settings-changed-plan",
    "flow-heroic-settings-changed-games",
];

/// The Settings page is "Settin's" in every sentence that names it. The
/// plain word survives only in the messages listed above, which are about
/// config values.
#[test]
fn no_pirate_message_spells_the_settings_page_the_plain_way() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales/en-x-pirate");
    let mut plain = Vec::new();
    let mut allowed_found = Vec::new();
    for file in std::fs::read_dir(&root).unwrap() {
        let path = file.unwrap().path();
        for (id, text) in messages(&path) {
            if !text.to_lowercase().contains("settings") {
                continue;
            }
            if SETTINGS_AS_VALUES.contains(&id.as_str()) {
                allowed_found.push(id);
            } else {
                plain.push(id);
            }
        }
    }
    assert!(
        plain.is_empty(),
        "these pirate messages say settings; the page is Settin's, or list the message in SETTINGS_AS_VALUES: {plain:?}"
    );
    allowed_found.sort();
    let mut listed: Vec<_> = SETTINGS_AS_VALUES.iter().map(|id| id.to_string()).collect();
    listed.sort();
    assert_eq!(
        allowed_found, listed,
        "every listed message should still say settings"
    );
}

/// The most messages, in a thousand, Engwish may leave as en-US has them. The
/// list is the real check, and this only catches it growing.
const MOST_SAME_ENGWISH: usize = 245;

#[test]
fn engwish_reads_differently_unless_the_message_is_listed() {
    let listed = include_str!("same_as_english_engwish.txt");
    let problems = check::same_as_english(CATALOGS, "en-x-engwish", listed, MOST_SAME_ENGWISH);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn no_message_about_a_loss_has_a_face_and_every_face_ends_a_sentence() {
    let problems = check::faces(CATALOGS, include_str!("light_messages.txt"));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
