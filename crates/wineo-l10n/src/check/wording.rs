//! Checks over how a translation reads beside its English.

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast::{
    Entry, Expression, Identifier, InlineExpression, Message, Pattern, PatternElement, Resource,
    Variant, VariantKey,
};
use fluent_syntax::serializer::serialize;

use crate::arguments::is_plural;
use crate::languages::EN_US;
use crate::{Catalog, ends_in_a_face};

/// Every message `tag` leaves word for word as `en-US` is in `listed`, an id a
/// line with `#` for comments, and nothing else is. No more than `most` in a
/// thousand may be. A message with no words of its own, like
/// `{ $name }: { $error }`, counts on neither side.
///
/// So is each case that's the same in a message that isn't, as the id and
/// what picks it: `art-title[kind=icon]`. The limit is on whole messages.
pub fn same_as_english(catalogs: &[Catalog], tag: &str, listed: &str, most: usize) -> Vec<String> {
    let mut problems = Vec::new();
    let mut listed_ids = BTreeSet::new();
    for id in listed.lines().map(str::trim) {
        if !id.is_empty() && !id.starts_with('#') && !listed_ids.insert(id) {
            problems.push(format!("{id} is listed twice"));
        }
    }
    let translated = values_of(catalogs, tag);
    let (mut total, mut whole, mut same) = (0, 0, BTreeSet::new());
    for (id, (_, english)) in &values_of(catalogs, EN_US.tag) {
        if !has_words(english) {
            continue;
        }
        total += 1;
        let Some((_, value)) = translated.get(id) else {
            continue;
        };
        if value == english {
            whole += 1;
            same.insert((*id).to_owned());
        } else {
            let theirs = cases(value);
            for (case, words) in cases(english) {
                let alike = |(ours, theirs): (&&Pattern<_>, &&Pattern<_>)| {
                    ours == theirs && has_words(ours)
                };
                if let Some(theirs) = theirs.get(&case)
                    && words.iter().zip(theirs).any(alike)
                {
                    same.insert(format!("{id}{case}"));
                }
            }
        }
    }
    for id in &same {
        if !listed_ids.contains(id.as_str()) {
            problems.push(format!(
                "{tag}: {id} is the same as en-US; translate it, or list it"
            ));
        }
    }
    for id in listed_ids.iter().filter(|id| !same.contains(**id)) {
        problems.push(format!(
            "{id} is listed, but it's translated, gone, or has no words"
        ));
    }
    if whole * 1000 > total * most {
        problems.push(format!(
            "{whole} of {total} messages are the same as en-US, over {most} in a thousand"
        ));
    }
    problems
}

/// Every choice of words in a translation has the cases its English has, or one
/// that's left out would quietly use the default. A plural's can differ, by the
/// language's own rules.
pub(super) fn choices(catalogs: &[Catalog]) -> Vec<String> {
    let english = values_of(catalogs, EN_US.tag);
    let mut problems = Vec::new();
    for tag in translations(catalogs) {
        for (id, (_, value)) in values_of(catalogs, tag) {
            let Some((_, english)) = english.get(id) else {
                continue;
            };
            let (mut here, mut there) = (BTreeSet::new(), BTreeSet::new());
            choices_in(&value, &mut here);
            choices_in(english, &mut there);
            if here != there {
                problems.push(format!(
                    "{tag}: {id} picks its words by {here:?}, but en-US's by {there:?}"
                ));
            }
        }
    }
    problems
}

/// The starts of words British English spells another way, the American one
/// first, with or without `un` before them. A British one that begins another
/// comes after it.
const SPELLINGS: [(&str, &str); 34] = [
    ("analyz", "analys"),
    ("authoriz", "authoris"),
    ("behavior", "behaviour"),
    ("canceled", "cancelled"),
    ("canceling", "cancelling"),
    ("cataloged", "catalogued"),
    ("cataloger", "cataloguer"),
    ("cataloging", "cataloguing"),
    ("catalog", "catalogue"),
    ("centered", "centred"),
    ("centering", "centring"),
    ("center", "centre"),
    ("colorization", "colourisation"),
    ("colorize", "colourise"),
    ("colorizing", "colourising"),
    ("color", "colour"),
    ("customiz", "customis"),
    ("favor", "favour"),
    ("finaliz", "finalis"),
    ("flavor", "flavour"),
    ("gray", "grey"),
    ("humor", "humour"),
    ("initializ", "initialis"),
    ("labeled", "labelled"),
    ("labeling", "labelling"),
    ("license", "licence"),
    ("maximiz", "maximis"),
    ("minimiz", "minimis"),
    ("optimiz", "optimis"),
    ("organiz", "organis"),
    ("recogniz", "recognis"),
    ("reorganiz", "reorganis"),
    ("signaled", "signalled"),
    ("synchroniz", "synchronis"),
];

/// Starts of words that begin like an American one and are British already,
/// each with why.
const BRITISH_TOO: [(&str, &str); 7] = [
    ("catalogu", "it's how British spells catalogue"),
    ("coloration", "British drops the u here too"),
    ("colorimet", "British drops the u here too"),
    ("humorist", "British drops the u here too"),
    ("humorous", "British drops the u here too"),
    ("licensed", "only the noun is licence, not the verb"),
    ("licensee", "British keeps the s"),
];

/// Starts of words that come of respelling too much, which no English writes.
const MISSPELLED: [&str; 6] = [
    "centreing",
    "colouration",
    "humourous",
    "licenced",
    "licencee",
    "licencing",
];

/// Names, typed words, and other phrases that keep their spelling, each with
/// why. They're taken out of both texts before any spelling is looked at. "To
/// license" keeps its s in British too, so a message with that verb needs its
/// phrase here.
const EXCUSED: [(&str, &str); 3] = [
    ("Game Boy Color", "a console's name"),
    ("Neo Geo Pocket Color", "a console's name"),
    (
        "authorizationCode",
        "what Epic's page calls the code to paste",
    ),
];

/// Messages a language built on `en-US` words for itself though no spelling in
/// them differs. These put the day before the month.
const MUST_DIFFER: [&str; 2] = ["day-date", "day-date-year"];

/// `tag`, a language built on `en-US`, leaves out only what reads the same in
/// it, so a message with an American spelling, or in `MUST_DIFFER`, needs its
/// own. One it has isn't the same as `en-US`'s, and has no American or
/// misspelled word in any of its forms. It differs by spelling alone, unless
/// it's in `MUST_DIFFER`, so one whose `en-US` is reworded fails until it
/// follows.
pub(super) fn partial(catalogs: &[Catalog], tag: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let own = values_of(catalogs, tag);
    for (id, (_, english)) in &values_of(catalogs, EN_US.tag) {
        let Some((file, value)) = own.get(id) else {
            if MUST_DIFFER.contains(id) {
                problems.push(format!("{tag}: {id} is missing, and has to differ"));
            } else if let Some(word) = american(english) {
                problems.push(format!("{tag}: {id} is missing, and en-US has {word}"));
            }
            continue;
        };
        if value == english {
            problems.push(format!("{file}: {id} is the same as en-US; leave it out"));
        }
        if let Some(word) = american(value) {
            problems.push(format!("{file}: {id} still has {word}"));
        }
        if let Some(word) = shown_word(value, |word| {
            MISSPELLED.iter().any(|start| word.starts_with(start))
        }) {
            problems.push(format!("{file}: {id} misspells {word}"));
        }
        // `en-US`'s is turned back too, for any British word it has.
        let plain = |pattern| turned_back(&unexcused(&written(pattern)));
        if !MUST_DIFFER.contains(id) && plain(value) != plain(english) {
            problems.push(format!(
                "{file}: {id} differs from en-US by more than spelling"
            ));
        }
    }
    problems
}

/// `text` with a mark of its own for each phrase in `EXCUSED`, so one can't
/// pass for another.
fn unexcused(text: &str) -> String {
    EXCUSED
        .iter()
        .enumerate()
        .fold(text.to_owned(), |text, (at, (phrase, _))| {
            text.replace(phrase, &format!("#{at}#"))
        })
}

/// The first word `pattern` shows, in any form, that's spelled the American
/// way.
fn american(pattern: &Pattern<&str>) -> Option<String> {
    shown_word(pattern, |word| {
        SPELLINGS.iter().any(|(start, _)| word.starts_with(start))
            && !BRITISH_TOO.iter().any(|(start, _)| word.starts_with(start))
    })
}

/// The first word `pattern` shows, in any form, that `wanted` picks, with or
/// without `un` before it. What's in backticks is typed, so it isn't read,
/// and nor is what's in `EXCUSED`.
fn shown_word(pattern: &Pattern<&str>, wanted: impl Fn(&str) -> bool) -> Option<String> {
    // Joined first, since an argument inside backticks splits the text.
    let shown = unexcused(&texts(pattern).join(" "));
    shown
        .split('`')
        .step_by(2)
        .flat_map(|part| part.split(|c: char| !c.is_alphabetic()))
        .map(str::to_lowercase)
        .find(|word| wanted(word) || word.strip_prefix("un").is_some_and(&wanted))
}

/// `pattern` written out one way, however its source is spaced, with all its
/// words and forms.
fn written(pattern: &Pattern<&str>) -> String {
    let message = Message {
        id: Identifier { name: "written" },
        value: Some(pattern.clone()),
        attributes: Vec::new(),
        comment: None,
    };
    serialize(&Resource {
        body: vec![Entry::Message(message)],
    })
}

/// `text` with its British spellings made American, but for what's in
/// backticks.
fn turned_back(text: &str) -> String {
    let parts = text.split('`').enumerate().map(|(at, part)| {
        if at % 2 == 1 {
            return part.to_owned();
        }
        part.split_inclusive(|c: char| !c.is_alphabetic())
            .map(|piece| {
                let end = piece.find(|c: char| !c.is_alphabetic());
                let (word, after) = piece.split_at(end.unwrap_or(piece.len()));
                american_word(word) + after
            })
            .collect()
    });
    parts.collect::<Vec<String>>().join("`")
}

/// `word` as American English spells it, with its capitals.
fn american_word(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    let spelled = |from: usize| {
        SPELLINGS
            .iter()
            .find(|(_, british)| lower[from..].starts_with(british))
            .map(|pair| (from, pair))
    };
    let un = || lower.starts_with("un").then(|| spelled(2)).flatten();
    let Some((from, (american, british))) = spelled(0).or_else(un) else {
        return word.to_owned();
    };
    let (before, rest) = word.split_at(from);
    let (found, after) = rest.split_at(british.len());
    let mut american = (*american).to_owned();
    if found.chars().all(|c| c.is_ascii_uppercase()) {
        american.make_ascii_uppercase();
    } else if found.starts_with(|c: char| c.is_ascii_uppercase()) {
        american[..1].make_ascii_uppercase();
    }
    format!("{before}{american}{after}")
}

/// No translation puts a face, like `>w<`, or a joke, like `yay`, in a message
/// whose English is about removing, overwriting, or losing something, or about
/// a secret. A face at the end of any other is one `stopped` knows, or a full
/// stop would follow it.
///
/// `fine` has the messages that only have such a word, one a line, like
/// `trash-empty: nothing is lost`. One that needs no line there has none.
pub fn faces(catalogs: &[Catalog], fine: &str) -> Vec<String> {
    let english = values_of(catalogs, EN_US.tag);
    let mut problems = Vec::new();
    let mut listed = BTreeMap::new();
    for line in fine.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_once(": ") {
            Some((id, _)) if listed.insert(id, false).is_none() => {}
            Some((id, _)) => problems.push(format!("{id} is listed twice")),
            None => problems.push(format!("{line} needs an id and a reason")),
        }
    }
    for tag in translations(catalogs) {
        for (id, (file, value)) in values_of(catalogs, tag) {
            let grave = english
                .get(id)
                .is_some_and(|(_, english)| is_grave(&texts(english).join(" ")));
            let text = texts(&value).join(" ");
            if grave && let Some(light) = face_in(&text).or_else(|| joke_in(&text)) {
                match listed.get_mut(id) {
                    Some(needed) => *needed = true,
                    None => problems.push(format!(
                        "{file}: {id} has {light}, but it's about losing something or a secret"
                    )),
                }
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
    for (id, _) in listed.into_iter().filter(|(_, needed)| !needed) {
        problems.push(format!("{id} is listed, but it doesn't need to be"));
    }
    problems
}

/// Every language but English in `catalogs`.
fn translations(catalogs: &[Catalog]) -> BTreeSet<&'static str> {
    let tags = catalogs.iter().map(|catalog| catalog.tag);
    tags.filter(|tag| *tag != EN_US.tag).collect()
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

/// What picks each choice of words in `pattern`, and its cases.
fn choices_in<'a>(pattern: &Pattern<&'a str>, found: &mut BTreeSet<(&'a str, BTreeSet<&'a str>)>) {
    for (picks, variants) in selects(pattern) {
        if !is_plural(variants) {
            found.insert((picks, variants.iter().map(key_of).collect()));
        }
        for variant in variants {
            choices_in(&variant.value, found);
        }
    }
}

/// The words of each case in `pattern`, by what picks it, like `[kind=icon]`.
/// One pick can come twice in a message.
fn cases<'e, 'a>(pattern: &'e Pattern<&'a str>) -> BTreeMap<String, Vec<&'e Pattern<&'a str>>> {
    fn add<'e, 'a>(
        pattern: &'e Pattern<&'a str>,
        path: &str,
        found: &mut BTreeMap<String, Vec<&'e Pattern<&'a str>>>,
    ) {
        for (picks, variants) in selects(pattern) {
            for variant in variants {
                let path = format!("{path}[{picks}={}]", key_of(variant));
                if selects(&variant.value).is_empty() {
                    found.entry(path).or_default().push(&variant.value);
                } else {
                    add(&variant.value, &path, found);
                }
            }
        }
    }
    let mut found = BTreeMap::new();
    add(pattern, "", &mut found);
    found
}

/// Each select of `pattern`'s own, as the argument that picks and its variants.
fn selects<'e, 'a>(pattern: &'e Pattern<&'a str>) -> Vec<(&'a str, &'e [Variant<&'a str>])> {
    let mut found = Vec::new();
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element
            && let Expression::Select { selector, variants } = innermost(expression)
        {
            let picks = match selector {
                InlineExpression::FunctionReference { arguments, .. } => {
                    arguments.positional.first()
                }
                _ => Some(selector),
            };
            let name = match picks {
                Some(InlineExpression::VariableReference { id }) => id.name,
                _ => "",
            };
            found.push((name, variants.as_slice()));
        }
    }
    found
}

fn key_of<'a>(variant: &Variant<&'a str>) -> &'a str {
    match variant.key {
        VariantKey::Identifier { name } => name,
        VariantKey::NumberLiteral { value } => value,
    }
}

/// `text` as lowercase words with a space on either side of each.
fn plain_words(text: &str) -> String {
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    format!(" {} ", words.join(" "))
}

/// Whether English `text` is about removing, overwriting, or losing something,
/// or about a secret.
fn is_grave(text: &str) -> bool {
    const STARTS: [&str; 32] = [
        "abandon",
        "clear",
        "corrupt",
        "damag",
        "delet",
        "destroy",
        "discard",
        "drop",
        "eras",
        "forget",
        "forgot",
        "keychain",
        "keyring",
        "kill",
        "overwrit",
        "overwrote",
        "permanent",
        "prun",
        "recover",
        "remov",
        "replac",
        "reset",
        "restor",
        "revert",
        "rollback",
        "trash",
        "undo",
        "uninstall",
        "unregister",
        "unsaved",
        "wipe",
        "wiping",
    ];
    const WORDS: [&str; 19] = [
        "aside",
        "forever",
        "gone",
        "key",
        "keys",
        "lose",
        "loses",
        "losing",
        "lost",
        "password",
        "passwords",
        "plain text",
        "roll back",
        "rolled back",
        "rolling back",
        "secret",
        "secrets",
        "token",
        "tokens",
    ];
    let text = plain_words(text);
    STARTS
        .iter()
        .any(|start| text.contains(&format!(" {start}")))
        || WORDS.iter().any(|word| text.contains(&format!(" {word} ")))
}

/// Engwish's own light words. The other languages have none to look for.
fn joke_in(text: &str) -> Option<&'static str> {
    const JOKES: [&str; 7] = [
        "oh noes", "oopsie", "pwease", "smol", "sowwy", "teeny", "yay",
    ];
    let text = plain_words(text);
    let has = |joke: &&str| text.contains(&format!(" {joke} "));
    JOKES.into_iter().find(has)
}

fn face_in(text: &str) -> Option<&str> {
    text.split_whitespace().find(|word| {
        let bare = word.trim_end_matches(['.', ',', '!', '?']);
        // Before a closing bracket, like `(nothing lost :3)`.
        let last = word.trim_end_matches(['.', ',', '!', '?', ')']);
        [*word, bare, last]
            .iter()
            .any(|word| ends_in_a_face(word) || looks_like_a_face(word))
    })
}

/// Whether `word` is shaped like a face, known or not: two eyes around a mouth
/// like `o.o`, eyes on their side with a mouth like `:D` or a nose too, shut
/// eyes like `^^`, a heart, or a sound. It can be in brackets, or trail off
/// like `owo~`.
fn looks_like_a_face(word: &str) -> bool {
    let bare = word.trim_matches('~');
    let inside = bare
        .strip_prefix('(')
        .and_then(|word| word.strip_suffix(')'));
    [Some(bare), inside].into_iter().flatten().any(is_face)
}

fn is_face(word: &str) -> bool {
    const EYES: &str = "<>^;-outq";
    let lower = word.to_lowercase();
    let sideways = |eyes, mouth| match eyes {
        ':' | ';' | '=' => "()dpo3".contains(mouth),
        // Not `XP`, which is Windows.
        'x' => "d3".contains(mouth),
        _ => false,
    };
    let marks: Vec<char> = lower.chars().collect();
    match marks[..] {
        ['^', '^'] | ['<', '3'] => true,
        [eyes, mouth] => sideways(eyes, mouth),
        [eyes @ (':' | ';' | '='), '-', mouth] if sideways(eyes, mouth) => true,
        // A pair, so not `two`, and not a rule like `---` or a version's `0.0`.
        [left, mouth, right] => {
            (left == right || (left, right) == ('>', '<'))
                && left != mouth
                && ((EYES.contains(left) && "w_.-".contains(mouth))
                    || (left == '0' && "w_".contains(mouth)))
        }
        _ => {
            lower == "rawr"
                || lower
                    .strip_prefix("ny")
                    .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c == 'a'))
        }
    }
}
