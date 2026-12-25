//! What the front ends' pseudo sweeps share: telling wineo's own English
//! from what a message may be handed.

use fluent_syntax::ast::{Entry, Expression, Pattern, PatternElement};

use crate::Catalog;
use crate::bundles::parse;
use crate::languages::EN_US;

/// Whether `item` reads as one of the en-US messages of `catalogs`, whatever
/// it was filled in with, so a sweep's test can't let wineo's own English
/// through as its data. Only a message with two words in a row counts, since
/// a single word may be anything's name.
pub fn is_message(item: &str, catalogs: &[Catalog]) -> bool {
    let item = item.trim();
    catalogs
        .iter()
        .filter(|catalog| catalog.tag == EN_US.tag)
        .any(|catalog| {
            parse(catalog.source).entries().any(|entry| {
                let Entry::Message(message) = entry else {
                    return false;
                };
                message.value.as_ref().is_some_and(|value| {
                    forms(value)
                        .iter()
                        .filter(|form| form.iter().any(|part| part.trim().contains(' ')))
                        .any(|form| fits(item, form))
                })
            })
        })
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
        return parts.first().is_some_and(|only| only.trim() == item);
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
    rest.ends_with(last.trim_end())
}

/// `text` without what no language changes, told by its form: paths,
/// addresses, a size's unit, and placeholders like `{rom}`. The brackets
/// around one stay.
pub fn without_kinds(text: &str) -> String {
    let around = |c: char| "[](){}\"'`,.:;~".contains(c);
    let mut after_number = false;
    let mut kept = Vec::new();
    for word in text.split(' ') {
        let start = word.trim_start_matches(['[', '(', '"', '\'', '`']);
        let bare = start.trim_matches(around);
        let kind = ["/", "~/", "http://", "https://"]
            .iter()
            .any(|scheme| start.starts_with(scheme))
            || (after_number && ["KiB", "MiB", "GiB", "TiB"].contains(&bare))
            || placeholder(start);
        after_number = bare.contains(|c: char| c.is_ascii_digit())
            && bare.chars().all(|c| c.is_ascii_digit() || c == '.');
        if kind {
            kept.push(word.replace(|c| !"[]".contains(c), ""));
        } else {
            kept.push(word.to_owned());
        }
    }
    kept.join(" ")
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
        ] {
            assert!(is_message(item, &[CATALOG]), "{item}");
        }
        for item in [
            "Quit",
            "Half-Life: Episode Two",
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
            ("[{rom}]", "[]"),
            ("MiB", "MiB"),
            ("and/or {rom}s {Rom}", "and/or {rom}s {Rom}"),
        ] {
            assert_eq!(without_kinds(text), left, "{text}");
        }
    }
}
