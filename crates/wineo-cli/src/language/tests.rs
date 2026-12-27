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
fn every_message_the_terminal_names_exists_and_every_one_is_used() {
    // Help messages are named at runtime from the command tree, which
    // help's own tests check them against instead.
    let named: Vec<_> = CATALOGS
        .iter()
        .filter(|catalog| !catalog.file.ends_with("/help.ftl"))
        .copied()
        .collect();
    assert_eq!(check::usage(&[source()], &named), Vec::<String>::new());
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

#[test]
fn every_catalog_file_is_registered() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    for language in wineo_l10n::listed() {
        let tag = language.tag;
        for file in std::fs::read_dir(root.join(tag)).unwrap() {
            let name = format!("{tag}/{}", file.unwrap().file_name().to_string_lossy());
            assert!(
                CATALOGS.iter().any(|catalog| catalog.file == name),
                "{name} isn't in CATALOGS"
            );
        }
    }
}

#[test]
fn the_wrapper_registers_the_terminal_catalogs_before_its_first_message() {
    assert_eq!(tr!("error-line", message = "x"), "error: x");
    register();
    assert_eq!(tr!("error-line", message = "x"), "error: x");
}

#[test]
fn pirate_english_is_one_with_language_away() {
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(tr!("warning-line", message = "x"), "avast: x");
    });
    assert_eq!(tr!("warning-line", message = "x"), "warning: x");
}

#[test]
fn the_gog_product_fallback_and_finish_hint_say_what_english_does() {
    assert_eq!(
        tr!("gog-product-fallback", id = "1207658924"),
        "GOG product 1207658924"
    );
    assert_eq!(
        tr!(
            "gog-finish-hint",
            message = "It stopped.",
            command = "wineo x"
        ),
        "It stopped. Finish it with: wineo x"
    );
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(
            tr!("gog-product-fallback", id = "1207658924"),
            "GOG wares 1207658924"
        );
        // Shown for interrupted updates and repairs too, so no loading.
        let hint = tr!(
            "gog-finish-hint",
            message = "It stopped.",
            command = "wineo x"
        );
        assert!(!hint.contains("loadin"), "{hint}");
        assert_eq!(tr!("update-builds-default-branch"), "standard");
    });
}

#[test]
fn a_stalled_download_counts_its_minutes() {
    for tag in ["en-US", "en-x-pirate", "en-x-bard", "en-x-engwish"] {
        wineo_l10n::with_language(tag, || {
            let said = |minutes: u64| tr!("epic-stalled", minutes = minutes);
            assert!(said(1).contains(" 1 minute. "), "{tag}: {}", said(1));
            assert!(said(5).contains(" 5 minutes. "), "{tag}: {}", said(5));
        });
    }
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

/// The most messages, in a thousand, Engwish may leave as en-US has them. The
/// list is the real check, and this only catches it growing.
const MOST_SAME_ENGWISH: usize = 205;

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
