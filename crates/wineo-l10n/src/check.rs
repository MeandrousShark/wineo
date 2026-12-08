//! Guard checks over catalogs and the source that uses them, for each
//! crate's tests to run over its own. Each returns its problems, empty when
//! there are none. Behind the `check` feature, so only tests build them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_bundle::{FluentArgs, FluentValue};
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
///
/// Formatting runs once with every argument set to each of 0, 1, 2, and 5,
/// which reaches each plural branch English and its relatives have, and once
/// with every argument a word. A select on a string argument only runs its
/// default variant, so its other variants aren't fully exercised.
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
        let numbers = [0, 1, 2, 5].map(FluentValue::from);
        let mut found = BTreeSet::new();
        for value in numbers.into_iter().chain([FluentValue::from("word")]) {
            let mut values = FluentArgs::new();
            for arg in &args {
                values.set(arg.as_str(), value.clone());
            }
            if let Some(problem) = bundles.problem(language, &id, &values) {
                found.insert(problem);
            }
        }
        for problem in found {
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
/// and every `en-US` message in `catalogs` is used.
///
/// Test code doesn't count: items, statements, and expressions under
/// `#[cfg(test)]` (or `all(test, ..)`, or `any(test)` alone), `#[test]` and
/// `#[..::test]` functions, files with `#![cfg(test)]`, and files reached only
/// through such code's `mod name;`, found the way rustc finds them
/// (`name.rs`, `name/mod.rs`, or `#[path]`). So do `tests` directories,
/// `tests.rs`, and `*_tests.rs`, which are test code by this workspace's
/// naming.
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
    let mut scanned: BTreeMap<PathBuf, Scan> = BTreeMap::new();
    for file in &files {
        let parsed = fs::read_to_string(file)
            .map_err(|error| error.to_string())
            .and_then(|text| syn::parse_file(&text).map_err(|error| error.to_string()));
        match parsed {
            Ok(syntax) => {
                let mut scan = Scan::new(file);
                scan.test = is_test_only(&syntax.attrs);
                scan.visit_file(&syntax);
                scanned.insert(file.clone(), scan);
            }
            Err(error) => problems.push(format!("{}: can't be read: {error}", file.display())),
        }
    }
    let skipped = test_only_files(&scanned);
    let mut known = messages_of(SHARED, EN_US.tag);
    known.extend(messages_of(catalogs, EN_US.tag));
    let mut used = BTreeSet::new();
    for (file, scan) in &scanned {
        if skipped.contains(file) {
            continue;
        }
        for (line, id) in &scan.calls {
            let place = format!("{}:{line}", file.display());
            match id {
                Some(id) if known.contains_key(id) => {
                    used.insert(id.clone());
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

/// The files that are test code as a whole: marked so inside, or declared
/// only from test code or from files that are themselves test code.
fn test_only_files(scanned: &BTreeMap<PathBuf, Scan>) -> BTreeSet<PathBuf> {
    let mut skipped: BTreeSet<PathBuf> = scanned
        .iter()
        .filter(|(_, scan)| scan.test)
        .map(|(file, _)| file.clone())
        .collect();
    let mut declared: BTreeMap<&Path, Vec<(&Path, bool)>> = BTreeMap::new();
    for (file, scan) in scanned {
        for (target, test) in &scan.mods {
            declared
                .entry(target.as_path())
                .or_default()
                .push((file.as_path(), *test));
        }
    }
    loop {
        let newly: Vec<PathBuf> = declared
            .iter()
            .filter(|(target, _)| !skipped.contains(**target))
            .filter(|(_, from)| {
                from.iter()
                    .all(|(file, test)| *test || skipped.contains(*file))
            })
            .map(|(target, _)| target.to_path_buf())
            .collect();
        if newly.is_empty() {
            return skipped;
        }
        skipped.extend(newly);
    }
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

/// One file's live `tr!` calls, by line with the id when it's a string
/// literal, and the files its `mod name;` declarations point at.
struct Scan {
    file: PathBuf,
    /// Whether the code being visited is test code.
    test: bool,
    /// The inline modules around the code being visited, which nest the
    /// files their `mod name;` declare.
    inline: Vec<String>,
    calls: Vec<(usize, Option<String>)>,
    mods: Vec<(PathBuf, bool)>,
}

impl Scan {
    fn new(file: &Path) -> Self {
        Self {
            file: file.to_owned(),
            test: false,
            inline: Vec::new(),
            calls: Vec::new(),
            mods: Vec::new(),
        }
    }

    /// Visits what `visit` reaches as test code when `attrs` say so.
    fn within(&mut self, attrs: &[syn::Attribute], visit: impl FnOnce(&mut Self)) {
        let was = self.test;
        self.test |= is_test_only(attrs);
        visit(self);
        self.test = was;
    }

    fn call(&mut self, line: usize, id: Option<String>) {
        if !self.test {
            self.calls.push((line, id));
        }
    }

    /// Where `mod name;` here finds its file, as rustc looks.
    fn module_file(&self, module: &syn::ItemMod) -> Option<PathBuf> {
        let parent = self.file.parent()?;
        let path = module.attrs.iter().find_map(|attr| match &attr.meta {
            syn::Meta::NameValue(pair) if pair.path.is_ident("path") => match &pair.value {
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(path),
                    ..
                }) => Some(path.value()),
                _ => None,
            },
            _ => None,
        });
        let stem = self.file.file_stem()?.to_str()?;
        let mut dir = if matches!(stem, "mod" | "lib" | "main") {
            parent.to_owned()
        } else {
            parent.join(stem)
        };
        if let Some(path) = path {
            // Outside inline modules a `#[path]` is relative to the file's
            // own directory.
            if self.inline.is_empty() {
                return Some(parent.join(path));
            }
            dir.extend(&self.inline);
            return Some(dir.join(path));
        }
        dir.extend(&self.inline);
        let name = module.ident.to_string();
        let flat = dir.join(format!("{name}.rs"));
        let nested = dir.join(&name).join("mod.rs");
        Some(if !flat.exists() && nested.exists() {
            nested
        } else {
            flat
        })
    }

    fn scan(&mut self, tokens: TokenStream) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        for (at, token) in tokens.iter().enumerate() {
            match token {
                TokenTree::Ident(ident) if ident == "tr" => {
                    if let (Some(TokenTree::Punct(bang)), Some(TokenTree::Group(group))) =
                        (tokens.get(at + 1), tokens.get(at + 2))
                        && bang.as_char() == '!'
                    {
                        self.call(ident.span().start().line, literal_id(group.stream()));
                    }
                }
                TokenTree::Group(group) => self.scan(group.stream()),
                _ => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for Scan {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.within(item_attrs(item), |scan| syn::visit::visit_item(scan, item));
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if module.content.is_some() {
            self.inline.push(module.ident.to_string());
            syn::visit::visit_item_mod(self, module);
            self.inline.pop();
        } else if let Some(file) = self.module_file(module) {
            self.mods.push((file, self.test));
        }
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        let attrs = match item {
            syn::ImplItem::Fn(item) => &item.attrs[..],
            syn::ImplItem::Const(item) => &item.attrs,
            syn::ImplItem::Macro(item) => &item.attrs,
            _ => &[],
        };
        self.within(attrs, |scan| syn::visit::visit_impl_item(scan, item));
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        let attrs = match item {
            syn::TraitItem::Fn(item) => &item.attrs[..],
            syn::TraitItem::Const(item) => &item.attrs,
            syn::TraitItem::Macro(item) => &item.attrs,
            _ => &[],
        };
        self.within(attrs, |scan| syn::visit::visit_trait_item(scan, item));
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        self.within(&local.attrs, |scan| syn::visit::visit_local(scan, local));
    }

    fn visit_stmt_macro(&mut self, mac: &'ast syn::StmtMacro) {
        self.within(&mac.attrs, |scan| syn::visit::visit_stmt_macro(scan, mac));
    }

    fn visit_expr(&mut self, expr: &'ast syn::Expr) {
        self.within(expr_attrs(expr), |scan| syn::visit::visit_expr(scan, expr));
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.within(&arm.attrs, |scan| syn::visit::visit_arm(scan, arm));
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
            self.call(line, literal_id(mac.tokens.clone()));
        }
        // syn leaves a macro's arguments as tokens, so a `tr!` inside
        // `format!`, or inside another `tr!`'s arguments, is found in them.
        self.scan(mac.tokens.clone());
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

fn expr_attrs(expr: &syn::Expr) -> &[syn::Attribute] {
    macro_rules! attrs {
        ($($variant:ident),+) => {
            match expr {
                $(syn::Expr::$variant(expr) => &expr.attrs,)+
                _ => &[],
            }
        };
    }
    attrs!(
        Array, Assign, Async, Await, Binary, Block, Break, Call, Cast, Closure, Const, Continue,
        Field, ForLoop, Group, If, Index, Infer, Let, Lit, Loop, Macro, Match, MethodCall, Paren,
        Path, Range, RawAddr, Reference, Repeat, Return, Struct, Try, TryBlock, Tuple, Unary,
        Unsafe, While, Yield
    )
}

/// Code only tests build: `#[cfg(test)]`, `#[cfg(all(test, ..))]`,
/// `#[cfg(any(test))]`, `#[test]`, or `#[..::test]`, but not
/// `#[cfg(not(test))]`.
fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        let is_test = attr
            .path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "test");
        is_test
            || (attr.path().is_ident("cfg") && attr.parse_args().is_ok_and(|meta| cfg_test(&meta)))
    })
}

fn cfg_test(meta: &syn::Meta) -> bool {
    match meta {
        syn::Meta::Path(path) => path.is_ident("test"),
        syn::Meta::List(list) if list.path.is_ident("all") || list.path.is_ident("any") => {
            let arms = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            );
            arms.is_ok_and(|arms| {
                if list.path.is_ident("all") {
                    arms.iter().any(cfg_test)
                } else {
                    arms.len() == 1 && arms.iter().all(cfg_test)
                }
            })
        }
        _ => false,
    }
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
