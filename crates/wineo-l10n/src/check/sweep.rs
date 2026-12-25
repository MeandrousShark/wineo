//! What the front ends' pseudo sweeps share: telling wineo's own English
//! from what a message may be handed.
//!
//! What they can't see: English that has the form of a path, an address, or a
//! flag, like `/gone` or `--gone`; a word that's also in the test's data or a
//! product's name; an error of wineo's inside a longer text a test names as
//! its data; and a message that's only a couple of words between two values,
//! like `{ $name } is busy { $doing }`, named the same way.

use fluent_syntax::ast::{Entry, Expression, Pattern, PatternElement};

use crate::bundles::parse;
use crate::languages::EN_US;
use crate::{Catalog, SHARED};

/// Whether `item` reads as one of the en-US messages of `catalogs` or the
/// shared ones, whatever it was filled in with, so a sweep's test can't let
/// wineo's own English through as its data. Line breaks and a last full stop
/// make no difference.
pub fn is_message(item: &str, catalogs: &[Catalog]) -> bool {
    let item = flat(item);
    let item = item.trim().trim_end_matches('.');
    catalogs
        .iter()
        .chain(SHARED)
        .filter(|catalog| catalog.tag == EN_US.tag)
        .any(|catalog| {
            parse(catalog.source).entries().any(|entry| {
                let Entry::Message(message) = entry else {
                    return false;
                };
                message.value.as_ref().is_some_and(|value| {
                    forms(value)
                        .iter()
                        .map(|form| form.iter().map(|part| flat(part)).collect::<Vec<_>>())
                        .filter(|form| says_something(form))
                        .any(|form| fits(item, &form))
                })
            })
        })
}

/// `text` with each run of spaces and line breaks as one space.
fn flat(text: &str) -> String {
    let mut kept = String::new();
    for c in text.chars() {
        if !c.is_whitespace() {
            kept.push(c);
        } else if !kept.ends_with(' ') {
            kept.push(' ');
        }
    }
    kept
}

/// Whether a message of these parts has words of its own to know it by: all
/// of it when it takes no value, a word before the first value or after the
/// last, or a few between two. Less than that, like `, and `, only joins
/// values, and is in anyone's text.
fn says_something(parts: &[String]) -> bool {
    const A_FEW: usize = 3;
    let words = |part: &String| {
        part.split(|c: char| !c.is_alphabetic())
            .filter(|word| word.chars().count() > 1)
            .count()
    };
    match parts {
        [only] => words(only) > 0,
        [first, middle @ .., last] => {
            words(first) + words(last) > 0 || middle.iter().any(|part| words(part) >= A_FEW)
        }
        [] => false,
    }
}

/// Every form `pattern` can take, each as the text between its placeables.
fn forms(pattern: &Pattern<&str>) -> Vec<Vec<String>> {
    let mut found = vec![vec![String::new()]];
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => {
                for form in &mut found {
                    form.last_mut().expect("it starts with one").push_str(value);
                }
            }
            PatternElement::Placeable {
                expression: Expression::Select { variants, .. },
            } => {
                let picked: Vec<_> = variants
                    .iter()
                    .flat_map(|variant| forms(&variant.value))
                    .collect();
                found = found
                    .iter()
                    .flat_map(|before| picked.iter().map(|after| glued(before, after)))
                    .collect();
            }
            PatternElement::Placeable { .. } => {
                for form in &mut found {
                    form.push(String::new());
                }
            }
        }
    }
    found
}

/// `after` right behind `before`.
fn glued(before: &[String], after: &[String]) -> Vec<String> {
    let mut whole = before.to_vec();
    if let Some((first, rest)) = after.split_first() {
        whole.last_mut().expect("a form has a part").push_str(first);
        whole.extend_from_slice(rest);
    }
    whole
}

/// Whether `item` is `parts` in order with anything between them.
fn fits(item: &str, parts: &[String]) -> bool {
    let [first, middle @ .., last] = parts else {
        return parts
            .first()
            .is_some_and(|only| only.trim().trim_end_matches('.') == item);
    };
    let Some(mut rest) = item.strip_prefix(first.trim_start()) else {
        return false;
    };
    for part in middle {
        let Some(at) = rest.find(part.as_str()) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last.trim_end().trim_end_matches('.'))
}

/// `text` without what no language changes, told by its form: paths,
/// addresses, a size's unit, and placeholders like `{rom}`. The brackets
/// around one stay. A path ends at any space or line break.
pub fn without_kinds(text: &str) -> String {
    let around = |c: char| "[](){}\"'`,.:;~".contains(c);
    let mut after_number = false;
    let mut kept = String::new();
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let start = word.trim_start_matches(['[', '(', '"', '\'', '`']);
        let bare = start.trim_matches(around);
        let kind = ["/", "~/", "http://", "https://"]
            .iter()
            .any(|scheme| start.starts_with(scheme))
            || (after_number && ["KiB", "MiB", "GiB", "TiB"].contains(&bare))
            || placeholder(start);
        after_number = bare.contains(|c: char| c.is_ascii_digit())
            && bare
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == ',');
        if kind {
            kept.push_str(&word.replace(|c| !"[]".contains(c), ""));
        } else {
            kept.push_str(word);
        }
        kept.push_str(&piece[word.len()..]);
    }
    kept
}

/// Whether `word` is a placeholder a person types, like `{rom}`.
fn placeholder(word: &str) -> bool {
    word.strip_prefix('{')
        .and_then(|rest| rest.split_once('}'))
        .is_some_and(|(name, rest)| {
            name.chars().all(|c| c.is_ascii_lowercase()) && !rest.contains(char::is_alphabetic)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: Catalog = Catalog {
        tag: "en-US",
        file: "en-US/test.ftl",
        source: "\
one = Can't read it
two = { $name } is still busy
three = { $a }: { $b }
four = Quit
six = { $rest }, and { $last }
seven = { $name } is busy { $doing }
eight = Remove { $name }?
nine = { $name } settings
ten = { $name } couldn't be moved to { $path }
eleven =
    This removes { $name }
    from the library.
five =
    { $count ->
        [one] It left { $count } old file behind
       *[other] It left { $count } old files behind
    } in { $path }.
",
    };

    #[test]
    fn a_message_is_known_whatever_fills_it_in() {
        for item in [
            "Can't read it",
            "hades is still busy",
            "It left 1 old file behind in /tmp.",
            "It left 3 old files behind in /tmp/a b.",
            "Quit",
            "Quit.",
            "Remove hades?",
            "hades settings",
            "hades couldn't be moved to /tmp/a",
            "This removes hades from the library",
            "This removes hades\nfrom the library.",
            // The shared ones too.
            "yesterday",
            "7 MiB",
        ] {
            assert!(is_message(item, &[CATALOG]), "{item}");
        }
        for item in [
            "Quitter",
            "Half-Life: Episode Two",
            "Rock, Paper, and Scissors",
            "expected a, b, and c",
            "the device is busy right now",
            "hades is busy",
            "It left 3 old files behind",
            "still busy",
        ] {
            assert!(!is_message(item, &[CATALOG]), "{item}");
        }
        let pirate = Catalog {
            tag: "en-x-pirate",
            ..CATALOG
        };
        assert!(!is_message("Can't read it", &[pirate]));
    }

    #[test]
    fn a_kind_goes_by_its_form_and_its_brackets_stay() {
        for (text, left) in [
            ("[ķéþţ /tmp/a~~]", "[ķéþţ ]"),
            ("[(~/Games)~]", "[]"),
            ("[ĝö ţö https://a.b/c.~]", "[ĝö ţö ]"),
            ("[7 MiB / 1.5 GiB]", "[7   1.5 ]"),
            ("[1,024 MiB]", "[1,024 ]"),
            ("/tmp/a\nFailed", "\nFailed"),
            ("/tmp/a\tFailed", "\tFailed"),
            ("[ķéþţ /tmp/a\nFailed~~]", "[ķéþţ \nFailed~~]"),
            ("[{rom}]", "[]"),
            ("MiB", "MiB"),
            ("and/or {rom}s {Rom}", "and/or {rom}s {Rom}"),
        ] {
            assert_eq!(without_kinds(text), left, "{text}");
        }
    }
}
