//! Guard checks over catalogs and the source that uses them, for each
//! crate's tests to run over its own. Each returns its problems, empty when
//! there are none. Behind the `check` feature, so only tests build them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_bundle::FluentArgs;
use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement, Resource};
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::{ParseStream, Parser};
use syn::visit::Visit;

use crate::bundles::Bundles;
use crate::languages::{EN_US, LANGUAGES, find};
use crate::{Catalog, SHARED};

/// One message as a catalog writes it.
struct Message {
    id: String,
    args: BTreeSet<String>,
    has_value: bool,
}

/// Every catalog parses with no errors and names a shipped language other
/// than the pseudo-locale; no message id appears twice in a language,
/// counting the shared catalogs; every message has a value and formats
/// without a Fluent error; and every shipped language has every `en-US`
/// message in `catalogs` and no others, with the same argument names.
pub fn catalogs(catalogs: &[Catalog]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut all: Vec<Catalog> = SHARED.to_vec();
    all.extend(catalogs.iter().filter(|catalog| !SHARED.contains(catalog)));
    let mut seen: BTreeMap<&str, BTreeMap<String, &str>> = BTreeMap::new();
    let mut to_format: Vec<(&str, String, BTreeSet<String>)> = Vec::new();
    for catalog in &all {
        match find(catalog.tag) {
            Some(language) if !language.is_pseudo() && language.tag == catalog.tag => {}
            _ => problems.push(format!(
                "{}: no shipped language {}",
                catalog.file, catalog.tag
            )),
        }
        let resource = match fluent_syntax::parser::parse(catalog.source) {
            Ok(resource) => resource,
            Err((resource, errors)) => {
                for error in errors {
                    problems.push(format!("{}: {error}", catalog.file));
                }
                resource
            }
        };
        let ids = seen.entry(catalog.tag).or_default();
        for message in messages(&resource) {
            if let Some(first) = ids.get(&message.id) {
                problems.push(format!(
                    "{}: {} is already in {first}",
                    catalog.file, message.id
                ));
                continue;
            }
            ids.insert(message.id.clone(), catalog.file);
            if message.has_value {
                to_format.push((catalog.tag, message.id, message.args));
            } else {
                problems.push(format!("{}: {} has no value", catalog.file, message.id));
            }
        }
    }
    let bundles = Bundles::new(&all);
    for (tag, id, args) in to_format {
        let Some(language) = find(tag).filter(|language| language.tag == tag) else {
            continue;
        };
        let mut values = FluentArgs::new();
        // A number fills in anywhere a string does, and picks a plural too.
        for arg in args {
            values.set(arg, 1);
        }
        if let Some(problem) = bundles.problem(language, &id, &values) {
            problems.push(format!("{tag}: {id} doesn't format: {problem}"));
        }
    }
    let reference = messages_of(catalogs, EN_US.tag);
    let others = LANGUAGES
        .iter()
        .filter(|language| *language != EN_US && !language.is_pseudo());
    for language in others {
        let tag = language.tag;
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

/// Every `tr!` in the non-test `.rs` files under `sources` names its message
/// with a string literal that `en-US` has, in `catalogs` or the shared ones,
/// and every `en-US` message in `catalogs` is used. Test code is skipped:
/// `#[cfg(test)]` items, `tests` directories, `tests.rs`, and `*_tests.rs`.
pub fn usage(sources: &[&Path], catalogs: &[Catalog]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut files = Vec::new();
    for source in sources {
        if source.exists() {
            rust_files(source, &mut files);
        } else {
            problems.push(format!("{}: doesn't exist", source.display()));
        }
    }
    let mut known = messages_of(SHARED, EN_US.tag);
    known.extend(messages_of(catalogs, EN_US.tag));
    let mut used = BTreeSet::new();
    for file in &files {
        let parsed = fs::read_to_string(file)
            .map_err(|error| error.to_string())
            .and_then(|text| syn::parse_file(&text).map_err(|error| error.to_string()));
        let syntax = match parsed {
            Ok(syntax) => syntax,
            Err(error) => {
                problems.push(format!("{}: can't be read: {error}", file.display()));
                continue;
            }
        };
        let mut calls = Calls::default();
        calls.visit_file(&syntax);
        for (line, id) in calls.found {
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
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if path.is_dir() {
        if name == "tests" {
            return;
        }
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            rust_files(&path, files);
        }
    } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
        files.push(path.to_owned());
    }
}

/// Each `tr!` call, by line, with its id when that's a string literal.
#[derive(Default)]
struct Calls {
    found: Vec<(usize, Option<String>)>,
}

impl<'ast> Visit<'ast> for Calls {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !is_test_only(item_attrs(item)) {
            syn::visit::visit_item(self, item);
        }
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        let attrs = match item {
            syn::ImplItem::Fn(item) => &item.attrs[..],
            syn::ImplItem::Const(item) => &item.attrs,
            _ => &[],
        };
        if !is_test_only(attrs) {
            syn::visit::visit_impl_item(self, item);
        }
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if mac
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "tr")
        {
            let line = mac
                .path
                .segments
                .first()
                .map_or(0, |segment| segment.ident.span().start().line);
            self.found.push((line, literal_id(mac.tokens.clone())));
        }
        // syn leaves a macro's arguments as tokens, so a `tr!` inside
        // `format!`, or inside another `tr!`'s arguments, is found in them.
        self.scan(mac.tokens.clone());
    }
}

impl Calls {
    fn scan(&mut self, tokens: TokenStream) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        for (at, token) in tokens.iter().enumerate() {
            match token {
                TokenTree::Ident(ident) if ident == "tr" => {
                    if let (Some(TokenTree::Punct(bang)), Some(TokenTree::Group(group))) =
                        (tokens.get(at + 1), tokens.get(at + 2))
                        && bang.as_char() == '!'
                    {
                        let line = ident.span().start().line;
                        self.found.push((line, literal_id(group.stream())));
                    }
                }
                TokenTree::Group(group) => self.scan(group.stream()),
                _ => {}
            }
        }
    }
}

/// The id when a `tr!`'s first argument is a string literal.
fn literal_id(tokens: TokenStream) -> Option<String> {
    let first = |input: ParseStream| {
        let id: syn::LitStr = input.parse()?;
        let _: TokenStream = input.parse()?;
        Ok(id)
    };
    first.parse2(tokens).ok().map(|id| id.value())
}

fn item_attrs(item: &syn::Item) -> &[syn::Attribute] {
    match item {
        syn::Item::Const(item) => &item.attrs,
        syn::Item::Enum(item) => &item.attrs,
        syn::Item::Fn(item) => &item.attrs,
        syn::Item::Impl(item) => &item.attrs,
        syn::Item::Macro(item) => &item.attrs,
        syn::Item::Mod(item) => &item.attrs,
        syn::Item::Static(item) => &item.attrs,
        syn::Item::Struct(item) => &item.attrs,
        syn::Item::Trait(item) => &item.attrs,
        syn::Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

/// `#[cfg(test)]`, or `#[cfg(all(test, ...))]`, but not `#[cfg(not(test))]`.
fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr.parse_args::<syn::Meta>().is_ok_and(|meta| match meta {
                syn::Meta::Path(path) => path.is_ident("test"),
                syn::Meta::List(list) if list.path.is_ident("all") => list
                    .parse_args_with(
                        syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                    )
                    .is_ok_and(|all| all.iter().any(|meta| meta.path().is_ident("test"))),
                _ => false,
            })
    })
}

/// Each message id in the catalogs for `tag`, with its argument names. A
/// repeated id keeps its first, as the bundles do.
fn messages_of(catalogs: &[Catalog], tag: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut found = BTreeMap::new();
    for catalog in catalogs.iter().filter(|catalog| catalog.tag == tag) {
        let resource =
            fluent_syntax::parser::parse(catalog.source).unwrap_or_else(|(resource, _)| resource);
        for message in messages(&resource) {
            found.entry(message.id).or_insert(message.args);
        }
    }
    found
}

fn messages(resource: &Resource<&str>) -> Vec<Message> {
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
                Some(Message {
                    id: message.id.name.to_owned(),
                    args,
                    has_value: message.value.is_some(),
                })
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
