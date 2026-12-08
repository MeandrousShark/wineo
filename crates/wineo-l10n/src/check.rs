//! Guard checks over catalogs and the source that uses them, for each
//! crate's tests to run over its own. Each returns its problems, empty when
//! there are none.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement, Resource};

use crate::languages::{EN_US, find};
use crate::{Catalog, SHARED};

/// Every catalog parses with no errors and names a shipped language other
/// than the pseudo-locale; no message id appears twice in a language,
/// counting the shared catalogs; and every other language has every
/// `en-US` message in `catalogs` and no others, with the same argument
/// names.
pub fn catalogs(catalogs: &[Catalog]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen: BTreeMap<&str, BTreeMap<String, &str>> = BTreeMap::new();
    let mut all: Vec<Catalog> = SHARED.to_vec();
    all.extend(catalogs.iter().filter(|catalog| !SHARED.contains(catalog)));
    for catalog in &all {
        match find(catalog.tag) {
            Some(language) if !language.is_pseudo() && language.tag == catalog.tag => {}
            _ => problems.push(format!(
                "{}: no shipped language {}",
                catalog.file, catalog.tag
            )),
        }
        let messages = match fluent_syntax::parser::parse(catalog.source) {
            Ok(resource) => messages(&resource),
            Err((resource, errors)) => {
                for error in errors {
                    problems.push(format!("{}: {error}", catalog.file));
                }
                messages(&resource)
            }
        };
        let ids = seen.entry(catalog.tag).or_default();
        for id in messages.into_keys() {
            if let Some(first) = ids.insert(id.clone(), catalog.file) {
                problems.push(format!("{}: {id} is already in {first}", catalog.file));
            }
        }
    }
    let reference = messages_of(catalogs, EN_US.tag);
    let others: BTreeSet<&str> = catalogs
        .iter()
        .map(|catalog| catalog.tag)
        .filter(|tag| *tag != EN_US.tag && find(tag).is_some_and(|language| !language.is_pseudo()))
        .collect();
    for tag in others {
        let translated = messages_of(catalogs, tag);
        for (id, args) in &reference {
            match translated.get(id) {
                None => problems.push(format!("{tag}: {id} is missing")),
                Some(found) if found != args => problems.push(format!(
                    "{tag}: {id} takes {found:?}, but en-US's takes {args:?}"
                )),
                Some(_) => {}
            }
        }
        for id in translated.keys().filter(|id| !reference.contains_key(*id)) {
            problems.push(format!("{tag}: {id} isn't in en-US"));
        }
    }
    problems
}

/// Every `tr!` in the `.rs` files under `sources` names its message with a
/// literal that `en-US` has, in `catalogs` or the shared ones, and every
/// `en-US` message in `catalogs` is used.
pub fn usage(sources: &[&Path], catalogs: &[Catalog]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut files = Vec::new();
    for source in sources {
        rust_files(source, &mut files);
    }
    let mut known = messages_of(SHARED, EN_US.tag);
    known.extend(messages_of(catalogs, EN_US.tag));
    let mut used = BTreeSet::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else {
            problems.push(format!("{}: can't be read", file.display()));
            continue;
        };
        for (line, id) in tr_ids(&text) {
            let place = format!("{}:{line}", file.display());
            match id {
                Some(id) if known.contains_key(&id) => {
                    used.insert(id);
                }
                Some(id) => problems.push(format!("{place}: en-US has no message {id}")),
                None => problems.push(format!("{place}: tr! needs a literal message id")),
            }
        }
    }
    for id in messages_of(catalogs, EN_US.tag).into_keys() {
        if !used.contains(&id) {
            problems.push(format!("en-US: {id} is never used"));
        }
    }
    problems
}

fn rust_files(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            rust_files(&path, files);
        }
    } else if path.extension().is_some_and(|extension| extension == "rs") {
        files.push(path.to_owned());
    }
}

/// Each `tr!(` outside a line comment, by line, with its id when that's a
/// string literal.
fn tr_ids(text: &str) -> Vec<(usize, Option<String>)> {
    // Blanking comment lines keeps byte offsets, and so line numbers, right.
    let code: String = text
        .split_inclusive('\n')
        .map(|line| {
            if line.trim_start().starts_with("//") {
                line.chars()
                    .map(|c| if c == '\n' { c } else { ' ' })
                    .collect()
            } else {
                line.to_owned()
            }
        })
        .collect();
    let mut found = Vec::new();
    for (at, _) in code.match_indices("tr!(") {
        let before = code[..at].chars().next_back();
        // After a quote it's text about the macro, like this check's own.
        if before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '"' | '\'')) {
            continue;
        }
        let line = code[..at].matches('\n').count() + 1;
        let rest = code[at + 4..].trim_start();
        let id = rest
            .strip_prefix('"')
            .and_then(|rest| rest.split_once('"'))
            .map(|(id, _)| id.to_owned());
        found.push((line, id));
    }
    found
}

/// Each message id in the catalogs for `tag`, with its argument names.
fn messages_of(catalogs: &[Catalog], tag: &str) -> BTreeMap<String, BTreeSet<String>> {
    catalogs
        .iter()
        .filter(|catalog| catalog.tag == tag)
        .flat_map(|catalog| {
            let resource = fluent_syntax::parser::parse(catalog.source)
                .unwrap_or_else(|(resource, _)| resource);
            messages(&resource)
        })
        .collect()
}

fn messages(resource: &Resource<&str>) -> BTreeMap<String, BTreeSet<String>> {
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            Entry::Message(message) => {
                let mut args = BTreeSet::new();
                if let Some(value) = &message.value {
                    pattern_args(value, &mut args);
                }
                for attribute in &message.attributes {
                    pattern_args(&attribute.value, &mut args);
                }
                Some((message.id.name.to_owned(), args))
            }
            _ => None,
        })
        .collect()
}

fn pattern_args(pattern: &Pattern<&str>, args: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            expression_args(expression, args);
        }
    }
}

fn expression_args(expression: &Expression<&str>, args: &mut BTreeSet<String>) {
    match expression {
        Expression::Select { selector, variants } => {
            inline_args(selector, args);
            for variant in variants {
                pattern_args(&variant.value, args);
            }
        }
        Expression::Inline(inline) => inline_args(inline, args),
    }
}

fn inline_args(inline: &InlineExpression<&str>, args: &mut BTreeSet<String>) {
    match inline {
        InlineExpression::VariableReference { id } => {
            args.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            for positional in &arguments.positional {
                inline_args(positional, args);
            }
            for named in &arguments.named {
                inline_args(&named.value, args);
            }
        }
        InlineExpression::Placeable { expression } => expression_args(expression, args),
        _ => {}
    }
}
