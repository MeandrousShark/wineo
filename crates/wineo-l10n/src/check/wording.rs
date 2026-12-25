//! Checks over how a translation reads beside its English.

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};

use crate::languages::EN_US;
use crate::{Catalog, ends_in_a_face};

/// Every message `tag` leaves word for word as `en-US` is in `listed`, an id a
/// line with `#` for comments, and nothing else is. No more than `most` in a
/// thousand may be. A message with no words of its own, like
/// `{ $name }: { $error }`, counts on neither side.
pub fn same_as_english(catalogs: &[Catalog], tag: &str, listed: &str, most: usize) -> Vec<String> {
    let mut problems = Vec::new();
    let mut listed_ids = BTreeSet::new();
    for id in listed.lines().map(str::trim) {
        if !id.is_empty() && !id.starts_with('#') && !listed_ids.insert(id) {
            problems.push(format!("{id} is listed twice"));
        }
    }
    let translated = values_of(catalogs, tag);
    let (mut total, mut same) = (0, BTreeSet::new());
    for (id, (_, english)) in &values_of(catalogs, EN_US.tag) {
        if !has_words(english) {
            continue;
        }
        total += 1;
        if let Some((file, value)) = translated.get(id)
            && value == english
        {
            same.insert(*id);
            if !listed_ids.contains(id) {
                problems.push(format!(
                    "{file}: {id} is the same as en-US; translate it, or list it"
                ));
            }
        }
    }
    for id in listed_ids.difference(&same) {
        problems.push(format!(
            "{id} is listed, but it's translated, gone, or has no words"
        ));
    }
    if same.len() * 1000 > total * most {
        problems.push(format!(
            "{} of {total} messages are the same as en-US, over {most} in a thousand",
            same.len()
        ));
    }
    problems
}

/// No translation puts a face, like `>w<`, in a message whose English is about
/// deleting, overwriting, or losing something, or about a secret. A face at
/// the end of any other is one `stopped` knows, or a full stop would follow it.
pub fn faces(catalogs: &[Catalog]) -> Vec<String> {
    let english = values_of(catalogs, EN_US.tag);
    let tags: BTreeSet<_> = catalogs.iter().map(|catalog| catalog.tag).collect();
    let mut problems = Vec::new();
    for tag in tags.into_iter().filter(|tag| *tag != EN_US.tag) {
        for (id, (file, value)) in values_of(catalogs, tag) {
            let grave = english
                .get(id)
                .is_some_and(|(_, english)| texts(english).iter().any(|text| is_grave(text)));
            if grave && let Some(face) = texts(&value).iter().find_map(|text| face_in(text)) {
                problems.push(format!(
                    "{file}: {id} has {face}, but it's about losing something or a secret"
                ));
            }
            for end in ends(&value) {
                if let Some(word) = end.split_whitespace().next_back()
                    && looks_like_a_face(word)
                    && !ends_in_a_face(word)
                {
                    problems.push(format!(
                        "{file}: {id} ends in {word}, which `stopped` doesn't know"
                    ));
                }
            }
        }
    }
    problems
}

type Values<'a> = BTreeMap<&'a str, (&'a str, Pattern<&'a str>)>;

/// Each message of `tag`'s, with its file.
fn values_of(catalogs: &[Catalog], tag: &str) -> Values<'static> {
    let mut found = BTreeMap::new();
    for catalog in catalogs.iter().filter(|catalog| catalog.tag == tag) {
        let resource =
            fluent_syntax::parser::parse(catalog.source).unwrap_or_else(|(resource, _)| resource);
        for entry in resource.body {
            if let Entry::Message(message) = entry
                && let Some(value) = message.value
            {
                found.insert(message.id.name, (catalog.file, value));
            }
        }
    }
    found
}

/// The text `pattern` writes itself, in every variant.
fn texts<'a>(pattern: &Pattern<&'a str>) -> Vec<&'a str> {
    let mut found = Vec::new();
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => found.push(*value),
            PatternElement::Placeable { expression } => match innermost(expression) {
                Expression::Select { variants, .. } => {
                    for variant in variants {
                        found.extend(texts(&variant.value));
                    }
                }
                Expression::Inline(InlineExpression::StringLiteral { value }) => found.push(value),
                Expression::Inline(_) => {}
            },
        }
    }
    found
}

/// The text `pattern` can end in. One that ends in an argument has none.
fn ends<'a>(pattern: &Pattern<&'a str>) -> Vec<&'a str> {
    let last = pattern.elements.iter().rfind(
        |element| !matches!(element, PatternElement::TextElement { value } if value.trim().is_empty()),
    );
    match last {
        Some(PatternElement::TextElement { value }) => vec![value],
        Some(PatternElement::Placeable { expression }) => match innermost(expression) {
            Expression::Select { variants, .. } => variants
                .iter()
                .flat_map(|variant| ends(&variant.value))
                .collect(),
            Expression::Inline(InlineExpression::StringLiteral { value }) => vec![value],
            Expression::Inline(_) => Vec::new(),
        },
        None => Vec::new(),
    }
}

/// `expression` without the braces around it, as in `{{ $name }}`.
fn innermost<'e, 'a>(expression: &'e Expression<&'a str>) -> &'e Expression<&'a str> {
    match expression {
        Expression::Inline(InlineExpression::Placeable { expression }) => innermost(expression),
        _ => expression,
    }
}

fn has_words(pattern: &Pattern<&str>) -> bool {
    texts(pattern)
        .iter()
        .any(|text| text.contains(char::is_alphanumeric))
}

/// Whether English `text` is about deleting, overwriting, or losing something,
/// or about a secret.
fn is_grave(text: &str) -> bool {
    const STARTS: [&str; 5] = ["delet", "eras", "overwrit", "permanent", "discard"];
    const WORDS: [&str; 16] = [
        "forever",
        "undone",
        "lost",
        "lose",
        "loses",
        "losing",
        "password",
        "passwords",
        "secret",
        "secrets",
        "token",
        "tokens",
        "wipe",
        "wipes",
        "wiped",
        "wiping",
    ];
    text.split(|c: char| !c.is_alphanumeric()).any(|word| {
        let word = word.to_lowercase();
        WORDS.contains(&word.as_str()) || STARTS.iter().any(|start| word.starts_with(start))
    })
}

fn face_in(text: &str) -> Option<&str> {
    text.split_whitespace().find(|word| {
        let bare = word.trim_end_matches(['.', ',', '!', '?']);
        [*word, bare]
            .iter()
            .any(|word| ends_in_a_face(word) || looks_like_a_face(word))
    })
}

/// Whether `word` is shaped like a face, known or not: two eyes around a mouth
/// like `o.o`, eyes and a mouth on their side like `:D`, or a sound.
fn looks_like_a_face(word: &str) -> bool {
    const EYES: &str = "<>^;-oOuUtTqQ0";
    const SIDEWAYS_EYES: &str = ":;=xX";
    const SIDEWAYS_MOUTHS: &str = "()DPpOo3";
    let marks: Vec<char> = word.chars().collect();
    match marks[..] {
        [left, mouth, right] => {
            EYES.contains(left) && "wW_.-".contains(mouth) && EYES.contains(right)
        }
        [eyes, mouth] => SIDEWAYS_EYES.contains(eyes) && SIDEWAYS_MOUTHS.contains(mouth),
        _ => {
            let word = word.to_lowercase();
            word == "rawr"
                || word
                    .strip_prefix("ny")
                    .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c == 'a'))
        }
    }
}
