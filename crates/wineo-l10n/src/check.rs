//! Guard checks over catalogs and the source that uses them, for each
//! crate's tests to run over its own. Each returns its problems, empty when
//! there are none. Behind the `check` feature, so only tests build them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_bundle::{FluentArgs, FluentValue};
use fluent_syntax::ast::{Entry, Resource};
use proc_macro2::{Spacing, TokenStream, TokenTree};
use syn::parse::{ParseStream, Parser};
use syn::visit::Visit;

use crate::arguments::{self, Uses};
use crate::bundles::Bundles;
use crate::languages::{EN_US, LANGUAGES, find};
use crate::{Catalog, SHARED};

mod sweep;
mod wording;

pub use sweep::{is_message, without_kinds};
pub use wording::{faces, same_as_english};

/// One message as a catalog writes it.
struct Message {
    id: String,
    args: BTreeSet<String>,
    has_value: bool,
}

/// Every catalog parses with no errors and names a shipped language other
/// than the pseudo-locale and the tests' own; no message id appears twice in a language,
/// counting the shared catalogs; every message has a value and formats
/// without a Fluent error; and every shipped language has every `en-US`
/// message in `catalogs` and no others, with the same argument names and the
/// same cases to pick from, but for plurals. A language built on `en-US` may
/// leave out what reads the same in it, and no more.
///
/// Formatting runs once with every argument set to each of 0, 1, 2, and 5,
/// which reaches each plural branch English and its relatives have, and once
/// with every argument a word. A select on a string argument only runs its
/// default variant, so its other variants aren't fully exercised.
pub fn catalogs(catalogs: &[Catalog]) -> Vec<String> {
    checked(catalogs, false)
}

/// `catalogs` for core's, which a language can leave out as the table says.
/// One that does has none at all. An argument that picks a plural form is
/// never shown too, since Fluent would write its digits its own way.
pub fn core_catalogs(catalogs: &[Catalog]) -> Vec<String> {
    let mut problems = checked(catalogs, true);
    let plural = plural_arguments(catalogs);
    for (tag, id, uses) in uses_of(catalogs) {
        for arg in plural.get(&id).into_iter().flatten() {
            if uses.shown.contains(arg) {
                problems.push(format!(
                    "{tag}: {id} shows ${arg}, which only picks a plural form"
                ));
            }
        }
    }
    problems
}

/// What each message in `catalogs` does with its arguments, by tag and id.
fn uses_of(catalogs: &[Catalog]) -> Vec<(&'static str, String, Uses)> {
    let mut found = Vec::new();
    for catalog in catalogs {
        let resource =
            fluent_syntax::parser::parse(catalog.source).unwrap_or_else(|(resource, _)| resource);
        for entry in &resource.body {
            if let Entry::Message(message) = entry
                && let Some(value) = &message.value
            {
                let mut uses = Uses::default();
                uses.of_pattern(value);
                found.push((catalog.tag, message.id.name.to_owned(), uses));
            }
        }
    }
    found
}

/// The arguments that pick a plural form in any language, by message id.
fn plural_arguments(catalogs: &[Catalog]) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (_, id, uses) in uses_of(catalogs) {
        found.entry(id).or_default().extend(uses.plural);
    }
    found
}

fn checked(catalogs: &[Catalog], core: bool) -> Vec<String> {
    let mut problems = Vec::new();
    for catalog in catalogs.iter().filter(|_| core) {
        if find(catalog.tag).is_some_and(|language| !language.core) {
            problems.push(format!(
                "{}: {} leaves core's messages out",
                catalog.file, catalog.tag
            ));
        }
    }
    let mut all: Vec<Catalog> = SHARED.to_vec();
    all.extend(catalogs.iter().filter(|catalog| !SHARED.contains(catalog)));
    let mut seen: BTreeMap<&str, BTreeMap<String, &str>> = BTreeMap::new();
    let mut to_format: Vec<(&str, String, BTreeSet<String>)> = Vec::new();
    for catalog in &all {
        match find(catalog.tag) {
            Some(language) if language.has_catalogs() && language.tag == catalog.tag => {}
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
        .filter(|language| *language != EN_US && language.has_catalogs())
        .filter(|language| !core || language.core);
    for language in others {
        let tag = language.tag;
        let translated = messages_of(catalogs, tag);
        for (id, args) in &reference {
            match translated.get(id) {
                // `wording::partial`, below, says which it may leave out.
                None if language.partial => {}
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
        if language.partial {
            problems.extend(wording::partial(catalogs, tag));
        }
    }
    problems.extend(wording::choices(catalogs));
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
    let (mut problems, scanned) = live_scans(sources);
    let mut known = messages_of(SHARED, EN_US.tag);
    known.extend(messages_of(catalogs, EN_US.tag));
    let mut used = BTreeSet::new();
    for (file, scan) in &scanned {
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

/// Every core `text!` and `fail!` in the non-test `.rs` files under `sources`
/// names its message with a string literal that `en-US` has in `catalogs`,
/// with exactly the arguments the message takes, each once, and as
/// `count(..)` just those that pick a plural form; every message there is
/// used, and is named `core-` something. Only the definitions of `text!` and
/// `fail!` themselves are passed over.
pub fn texts(sources: &[&Path], catalogs: &[Catalog]) -> Vec<String> {
    let (mut problems, scanned) = live_scans(sources);
    let known = messages_of(catalogs, EN_US.tag);
    let plural = plural_arguments(catalogs);
    let mut used = BTreeSet::new();
    for (file, scan) in &scanned {
        for (line, call) in &scan.texts {
            let place = format!("{}:{line}", file.display());
            let Some(TextCall {
                id,
                given,
                counts,
                twice,
            }) = call
            else {
                problems.push(format!("{place}: needs a literal message id"));
                continue;
            };
            used.insert(id.as_str());
            for name in twice {
                problems.push(format!("{place}: {id} is given {name} twice"));
            }
            let picks = plural.get(id);
            for name in given {
                let picks = picks.is_some_and(|picks| picks.contains(name));
                match (picks, counts.contains(name)) {
                    (true, false) => problems.push(format!(
                        "{place}: {id} picks a plural form by {name}, so it takes count(..)"
                    )),
                    (false, true) => problems.push(format!(
                        "{place}: {id} picks no plural form by {name}, so it takes no count(..)"
                    )),
                    _ => {}
                }
            }
            match known.get(id) {
                None => problems.push(format!("{place}: en-US has no message {id}")),
                Some(takes) if takes != given => problems.push(format!(
                    "{place}: {id} takes {takes:?}, but is given {given:?}"
                )),
                Some(_) => {}
            }
        }
    }
    for id in known.keys() {
        if !used.contains(id.as_str()) {
            problems.push(format!("en-US: {id} is never used"));
        }
        if !id.starts_with("core-") {
            problems.push(format!("en-US: {id} doesn't start with core-"));
        }
    }
    problems
}

/// No message id is in two of `sets`, which are registered together.
pub fn distinct(sets: &[&[Catalog]]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for set in sets {
        let ids = messages_of(set, EN_US.tag);
        for id in ids.keys().filter(|id| seen.contains(*id)) {
            problems.push(format!("en-US: {id} is in two crates' catalogs"));
        }
        seen.extend(ids.into_keys());
    }
    problems
}

/// The path of every type in the non-test `.rs` files under `source`, a
/// crate's, that's an error, by a derive or an `impl`, in no particular
/// order: the modules from the crate's root down, like `steam::api::ApiError`.
///
/// # Panics
///
/// When a file can't be read, which would leave its types out.
pub fn error_types(source: &Path) -> Vec<String> {
    let (problems, scanned) = live_scans(&[source]);
    assert!(problems.is_empty(), "{problems:?}");
    let mut found = Vec::new();
    for (file, scan) in scanned {
        let file = file.strip_prefix(source).unwrap().with_extension("");
        let mut modules: Vec<&str> = file.iter().filter_map(|part| part.to_str()).collect();
        if matches!(modules.last(), Some(&("mod" | "lib" | "main"))) {
            modules.pop();
        }
        for name in &scan.errors {
            found.push([&modules[..], &[name]].concat().join("::"));
        }
    }
    found
}

/// Every comparison in the non-test `.rs` files under `sources` that holds
/// text against a string literal with two or more letters, which is how
/// code branches on display text, unless `allowed` lists it. Comparisons
/// are:
///
/// - `==` and `!=`, with the literal on either side;
/// - the `starts_with`, `ends_with`, `strip_prefix`, `strip_suffix`,
///   `contains`, `eq`, `ne`, and `eq_ignore_ascii_case` methods, with the
///   literal as their argument or as their receiver (`"Saved".eq(text)`);
/// - an array or slice of literals as `contains`' receiver
///   (`["a", "b"].contains(&text)`), or as the argument of `starts_with`,
///   `ends_with`, `strip_prefix`, or `strip_suffix`
///   (`text.starts_with(["a", "b"])`), each wordy literal in it a site;
/// - a literal pattern, in a `match` arm, `if let`, `while let`,
///   `let ... else`, or `matches!`, listed as `match`.
///
/// They're found inside macro arguments that parse as expressions too.
///
/// `allowed` has one site per line, `file: method "literal": why`, with the
/// file relative to the source it's under, `==` or `!=` for an operator,
/// `match` for a pattern, and the literal written as Rust writes it, so
/// `flow/new.rs: starts_with "no compatible stable release": core's English`.
/// A line covers every such comparison in that file, and needs a reason.
/// Blank lines and lines starting with `#` are skipped. A listed site no
/// longer found is a problem too, so the list can't go stale.
pub fn comparisons(sources: &[&Path], allowed: &str) -> Vec<String> {
    let (mut problems, scanned) = live_scans(sources);
    let mut listed = BTreeMap::new();
    for line in allowed.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match allowed_site(line) {
            Some((site, why)) if !why.trim().is_empty() => {
                listed.insert(site.to_owned(), false);
            }
            _ => problems.push(format!("allowlist: {line} needs a site and a reason")),
        }
    }
    for (file, scan) in &scanned {
        let shown = sources
            .iter()
            .find_map(|source| file.strip_prefix(source).ok())
            .unwrap_or(file);
        for (line, method, literal) in &scan.comparisons {
            let site = format!("{}: {method} {literal:?}", shown.display());
            match listed.get_mut(&site) {
                Some(found) => *found = true,
                None => problems.push(format!(
                    "{}:{line}: {method} {literal:?} compares against English; compare a value, or list the site with why",
                    file.display()
                )),
            }
        }
    }
    for (site, found) in listed {
        if !found {
            problems.push(format!("allowlist: {site} isn't in the source any more"));
        }
    }
    problems
}

/// An allowlist line's site, through the literal's closing quote, and its
/// reason, so a reason may hold quotes and colons of its own.
fn allowed_site(line: &str) -> Option<(&str, &str)> {
    let close = closing_quote(line)?;
    let why = line[close + 1..].strip_prefix(": ")?;
    Some((&line[..=close], why))
}

/// Where the first string literal in `line` ends.
fn closing_quote(line: &str) -> Option<usize> {
    let open = line.find('"')?;
    let mut escaped = false;
    line[open + 1..].char_indices().find_map(|(at, c)| {
        let end = !escaped && c == '"';
        escaped = !escaped && c == '\\';
        end.then_some(open + 1 + at)
    })
}

/// No non-test `.rs` file under `sources` makes a plain string of an error
/// or a core message, which would stay English in every language, except
/// where `allowed` lists it. That's a `.to_string()`, a `{}` or `{:#}` in any
/// macro, `error::chain`, and `one_line`, inside `tr!`'s arguments too.
///
/// Source has no types to go by, so an error is told by how it's written: a
/// name like `error` or `warning`, a function or method named like one, or an
/// error type's own variant. One under any other name isn't seen, nor is a
/// function or a type imported under another name. `line` isn't one of them,
/// since it's what both front ends call a line of output they've worded.
///
/// `allowed` has one site a line, the code in backticks, like
/// ``commands/list.rs: `error.to_string()`: for JSON``, with the rules
/// `comparisons` has for its list. Code the file has more than once says how
/// often, as in `` `error.to_string()` x2: for JSON``, so a new copy of it
/// needs a look too.
pub fn flattened(sources: &[&Path], allowed: &str) -> Vec<String> {
    let (problems, scanned) = live_scans(sources);
    let sites = scanned.iter().flat_map(|(file, scan)| {
        scan.flattened
            .iter()
            .map(move |(line, code)| (file.as_path(), *line, format!("`{code}`")))
    });
    unlisted(
        problems,
        sources,
        sites,
        allowed,
        counted_site,
        "makes English of an error; word it with the crate's `language`",
    )
}

/// No non-test `.rs` file under `sources` makes an error or a shown value
/// from an English string, which no other language could word, except where
/// `allowed` lists it. The strings are those given to:
///
/// - `bail!`, `anyhow!`, `format_err!`, and `ensure!`, which makes one of its
///   own when it's given none;
/// - `.context(..)` and `.with_context(..)`;
/// - `Err(..)`, `.map_err(..)`, `.ok_or(..)`, and `.ok_or_else(..)`;
/// - `Error::other`, `Error::new`, and `Error::msg`, of any type whose name
///   ends in `Error`, and serde's `custom`, of those or a generic `E`;
/// - `Text::plain`, and a bare `plain(..)` that wraps it;
/// - `#[error("..")]`.
///
/// A string counts when it has two or more letters outside its `{..}`, as a
/// literal, a constant by its name in capitals, or a `format!`, and through
/// a conversion, a closure, a branch, a default, or the variant or struct it's
/// put in. Comments aren't code, and neither is what a string holds.
///
/// It's for how people write errors, not every spelling Rust allows. It
/// doesn't follow a string through:
///
/// - a variable, a function's result, or another type's constant;
/// - `write!` in a `Display`;
/// - `concat()` or `join` on an array, or a `concat!` cut into letters;
/// - a `return` in a closure, `and_then`, `Box::new`, or `map(Text::plain)`;
/// - a macro whose arguments don't read as expressions.
///
/// A constant in capitals counts even when it isn't text.
///
/// `allowed` has one site a line, the words as Rust writes them, like
/// `runner.rs: bail! "no {name}": why`, with a count as `flattened`'s has,
/// after the closing quote. A constant is listed by its name in quotes.
pub fn plain_english(sources: &[&Path], allowed: &str) -> Vec<String> {
    let (problems, scanned) = live_scans(sources);
    let sites = scanned.iter().flat_map(|(file, scan)| {
        scan.english
            .iter()
            .map(move |(line, form, words)| (file.as_path(), *line, format!("{form} {words:?}")))
    });
    unlisted(
        problems,
        sources,
        sites,
        allowed,
        quoted_site,
        "is English no other language can word; use text!",
    )
}

/// No message of core's holds a size or a grouped count that's written out
/// already, since each language writes them its own way: core passes the
/// number on with `text::size` or `text::grouped`, and `but`, the one file
/// that words those, is left out. Looks in the non-test `.rs` files under
/// `sources`, and in what `catalogs` say.
///
/// Found are uses and imports of `size`, `size_in`, `count`, and `count_in`
/// from `units` or `shared`, and a number or an argument with a unit after
/// it, like `32 MiB` or `{size} MB`, in a string or a message. A size put
/// together some other way isn't, and neither is a count grouped by a helper
/// written by hand.
///
/// `allowed` has one site a line, as `plain_english`'s has, like
/// `log.rs: string "{limit} MB": why` or `en-US/epic.ftl: message "id": why`.
pub fn finished_sizes(
    sources: &[&Path],
    but: &str,
    catalogs: &[Catalog],
    allowed: &str,
) -> Vec<String> {
    let (problems, scanned) = live_scans(sources);
    let in_code = scanned
        .iter()
        .filter(|(file, _)| !sources.iter().any(|source| **file == source.join(but)))
        .flat_map(|(file, scan)| {
            scan.sizes
                .iter()
                .map(move |(line, what)| (file.as_path(), *line, what.clone()))
        });
    let in_messages = catalogs.iter().flat_map(|catalog| {
        let lines = catalog.source.lines().enumerate();
        let mut id = "";
        lines.filter_map(move |(index, line)| {
            if line.starts_with('#') {
                return None;
            }
            if let Some((name, _)) = line.split_once(" =")
                && !line.starts_with([' ', '['])
            {
                id = name;
            }
            has_size(line).then(|| {
                let what = format!("message {id:?}");
                (Path::new(catalog.file), index + 1, what)
            })
        })
    });
    unlisted(
        problems,
        sources,
        in_code.chain(in_messages),
        allowed,
        quoted_site,
        "is a finished size or count; use text::size or text::grouped",
    )
}

/// Whether `text` has a number, or the end of an argument, with a unit of
/// size after it.
fn has_size(text: &str) -> bool {
    const UNITS: [&str; 12] = [
        "B", "KiB", "MiB", "GiB", "TiB", "PiB", "kB", "KB", "MB", "GB", "TB", "PB",
    ];
    UNITS.iter().any(|unit| {
        text.match_indices(unit).any(|(at, _)| {
            let before = text[..at].trim_end();
            let after = &text[at + unit.len()..];
            before.ends_with(|c: char| c.is_ascii_digit() || c == '}')
                && !after.starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
    })
}

/// Whether `name` from the module `from` writes out a size or a count.
fn writes_numbers(from: &str, name: &str) -> bool {
    ["units", "shared"].contains(&from)
        && ["size", "size_in", "count", "count_in", "*"].contains(&name)
}

fn number_imports(tree: &syn::UseTree, from: &str, found: &mut Vec<(usize, String)>) {
    match tree {
        syn::UseTree::Path(path) => number_imports(&path.tree, &path.ident.to_string(), found),
        syn::UseTree::Group(group) => {
            for tree in &group.items {
                number_imports(tree, from, found);
            }
        }
        syn::UseTree::Name(syn::UseName { ident })
        | syn::UseTree::Rename(syn::UseRename { ident, .. })
            if writes_numbers(from, &ident.to_string()) =>
        {
            let line = ident.span().start().line;
            found.push((line, format!("import {:?}", format!("{from}::{ident}"))));
        }
        syn::UseTree::Glob(glob) if writes_numbers(from, "*") => {
            let line = glob.star_token.spans[0].start().line;
            found.push((line, format!("import {:?}", format!("{from}::*"))));
        }
        _ => {}
    }
}

/// `problems` with each of `sites`, a file, a line, and what's there, that
/// `allowed` doesn't list as often as it's found, and each it lists that
/// isn't there. `parse` reads a line of the list, and `wrong` says why a site
/// is a problem.
fn unlisted<'a>(
    mut problems: Vec<String>,
    sources: &[&Path],
    sites: impl Iterator<Item = (&'a Path, usize, String)>,
    allowed: &str,
    parse: fn(&str) -> Option<(String, usize)>,
    wrong: &str,
) -> Vec<String> {
    let mut listed = BTreeMap::new();
    for line in allowed.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse(line) {
            Some((site, _)) if listed.contains_key(&site) => {
                problems.push(format!("allowlist: {site} is listed twice"));
            }
            Some((site, times)) => {
                listed.insert(site, (times, 0));
            }
            None => problems.push(format!("allowlist: {line} needs a site and a reason")),
        }
    }
    for (file, line, what) in sites {
        let shown = sources
            .iter()
            .find_map(|source| file.strip_prefix(source).ok())
            .unwrap_or(file);
        match listed.get_mut(&format!("{}: {what}", shown.display())) {
            Some((_, found)) => *found += 1,
            None => problems.push(format!(
                "{}:{line}: {what} {wrong}, or list the site with why",
                file.display()
            )),
        }
    }
    for (site, (times, found)) in listed {
        if found == 0 {
            problems.push(format!("allowlist: {site} isn't in the source any more"));
        } else if found != times {
            problems.push(format!(
                "allowlist: {site} is listed for {times} and the source has {found}; look at each one"
            ));
        }
    }
    problems
}

/// ``file: `code` x2: why`` as its site and how often the code is there.
fn counted_site(line: &str) -> Option<(String, usize)> {
    let open = line.find(": `")? + 3;
    let close = open + line[open..].find('`')?;
    Some((line[..=close].to_owned(), times(&line[close + 1..])?))
}

/// `file: form "words" x2: why` as its site and how often it's there.
fn quoted_site(line: &str) -> Option<(String, usize)> {
    let close = closing_quote(line)?;
    Some((line[..=close].to_owned(), times(&line[close + 1..])?))
}

/// ` x2: why` as a count, or `: why` as one.
fn times(rest: &str) -> Option<usize> {
    let (times, why) = rest.split_once(": ")?;
    let times = match times {
        "" => 1,
        times => times
            .strip_prefix(" x")?
            .parse()
            .ok()
            .filter(|times| *times > 1)?,
    };
    (!why.trim().is_empty()).then_some(times)
}

/// Every message core makes in the non-test `.rs` files under `sources` is
/// made by `text!` or `fail!`, which `texts` checks: nothing outside their
/// definitions calls `Text::new`.
pub fn untold_texts(sources: &[&Path]) -> Vec<String> {
    let (mut problems, scanned) = live_scans(sources);
    for (file, scan) in &scanned {
        for line in &scan.made {
            problems.push(format!(
                "{}:{line}: calls Text::new; use text!, which the checks read",
                file.display()
            ));
        }
    }
    problems
}

/// Every non-test view under `sources` builds tooltips, text inputs, and
/// pick lists through the wrappers in `wrappers` (a file relative to its
/// source), which note their text for the pseudo sweep: none imports or
/// names iced's own, and none sets a pick list's placeholder but through
/// `noted_placeholder`.
pub fn direct_widgets(sources: &[&Path], wrappers: &str) -> Vec<String> {
    let (mut problems, scanned) = live_scans(sources);
    for (file, scan) in &scanned {
        let shown = sources
            .iter()
            .find_map(|source| file.strip_prefix(source).ok())
            .unwrap_or(file);
        if shown == Path::new(wrappers) {
            continue;
        }
        for (line, what) in &scan.widgets {
            problems.push(format!(
                "{}:{line}: {what}; use the wrapper in {wrappers}, which the pseudo sweep sees",
                file.display()
            ));
        }
    }
    problems
}

/// Each non-test `.rs` file under `sources`, scanned, with problems for a
/// source that's missing or a file that doesn't parse. Files that are test
/// code as a whole are left out.
fn live_scans(sources: &[&Path]) -> (Vec<String>, BTreeMap<PathBuf, Scan>) {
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
    scanned.retain(|file, _| !skipped.contains(file));
    (problems, scanned)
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

/// A `text!` or `fail!` call as it's written.
struct TextCall {
    id: String,
    given: BTreeSet<String>,
    /// The arguments given as `count(..)`.
    counts: BTreeSet<String>,
    /// The arguments given more than once.
    twice: BTreeSet<String>,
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
    /// Live `text!` and `fail!` calls, by line, read when the id is a string
    /// literal.
    texts: Vec<(usize, Option<TextCall>)>,
    /// Whether the tokens being scanned define `text!` or `fail!`.
    defining: bool,
    /// The live types that are errors, each after its inline modules.
    errors: Vec<String>,
    mods: Vec<(PathBuf, bool)>,
    /// Comparisons against a wordy literal: line, method or operator, and
    /// the literal.
    comparisons: Vec<(usize, &'static str, String)>,
    /// Uses of iced's tooltip, text input, or pick list, or a pick list's
    /// placeholder, that skip the noting wrappers: line and what.
    widgets: Vec<(usize, String)>,
    /// Errors made into plain strings: line and the code that does it.
    flattened: Vec<(usize, String)>,
    /// Errors and shown values made from an English string: line, what makes
    /// it, and the words.
    english: Vec<(usize, String, String)>,
    /// Lines that name `Text::new` outside the macros that check it.
    made: Vec<usize>,
    /// Sizes and counts written out, or what writes them: line and what.
    sizes: Vec<(usize, String)>,
    /// Whether an attribute is being visited, like a doc comment.
    attribute: bool,
}

impl Scan {
    fn new(file: &Path) -> Self {
        Self {
            file: file.to_owned(),
            test: false,
            inline: Vec::new(),
            calls: Vec::new(),
            texts: Vec::new(),
            defining: false,
            errors: Vec::new(),
            mods: Vec::new(),
            comparisons: Vec::new(),
            widgets: Vec::new(),
            flattened: Vec::new(),
            english: Vec::new(),
            made: Vec::new(),
            sizes: Vec::new(),
            attribute: false,
        }
    }

    /// Notes the English in `values`, which `form` makes an error or a shown
    /// value of.
    fn english<'a>(&mut self, form: &str, values: impl IntoIterator<Item = &'a syn::Expr>) {
        let mut found = Vec::new();
        for value in values {
            english_in(value, &mut found);
        }
        self.tell(form, found);
    }

    fn tell(&mut self, form: &str, found: Vec<(usize, String)>) {
        if !self.test {
            self.english.extend(
                found
                    .into_iter()
                    .map(|(line, words)| (line, form.to_owned(), words)),
            );
        }
    }

    /// Notes what `bail!`, `ensure!`, or one like them is given as its message.
    fn raises(&mut self, name: &syn::Ident, arguments: &[syn::Expr]) {
        let form = format!("{name}!");
        let given = if name == "ensure" {
            arguments.get(1..).unwrap_or_default()
        } else {
            arguments
        };
        let mut found = Vec::new();
        if name == "ensure" && given.is_empty() {
            let line = name.span().start().line;
            found.push((line, "Condition failed".to_owned()));
        }
        formatted(given, &mut found);
        self.tell(&form, found);
    }

    fn flatten(&mut self, line: usize, code: String) {
        if !self.test {
            self.flattened.push((line, code));
        }
    }

    /// Notes each error a macro formats: `arguments` are all of its own, with
    /// the format string among them.
    fn formats(&mut self, arguments: &[syn::Expr]) {
        let Some((at, format)) = arguments.iter().enumerate().find_map(|(at, argument)| {
            let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(format),
                ..
            }) = argument
            else {
                return None;
            };
            Some((at, format))
        }) else {
            return;
        };
        let given = &arguments[at + 1..];
        let line = format.span().start().line;
        for (named, whole) in placeholders(&format.value()) {
            let value = match &named {
                Placed::Name(name) => given.iter().find_map(|argument| match argument {
                    syn::Expr::Assign(pair) if code_of(&pair.left) == *name => Some(&*pair.right),
                    _ => None,
                }),
                Placed::At(at) => given.get(*at),
            };
            let told = match (&named, value) {
                (_, Some(value)) => whole || says_an_error(value),
                (Placed::Name(name), None) => whole || is_error_name(name),
                (Placed::At(_), None) => false,
            };
            if told {
                let name = match (value, &named) {
                    (Some(value), _) => code_of(value),
                    (None, Placed::Name(name)) => name.clone(),
                    (None, Placed::At(_)) => continue,
                };
                self.flatten(line, format!("{{{name}{}}}", if whole { ":#" } else { "" }));
            }
        }
    }

    fn widget(&mut self, line: usize, what: String) {
        if !self.test {
            self.widgets.push((line, what));
        }
    }

    /// Visits what `visit` reaches as test code when `attrs` say so.
    fn within(&mut self, attrs: &[syn::Attribute], visit: impl FnOnce(&mut Self)) {
        let was = self.test;
        self.test |= is_test_only(attrs);
        visit(self);
        self.test = was;
    }

    fn compare(&mut self, line: usize, method: &'static str, literal: String) {
        if !self.test {
            self.comparisons.push((line, method, literal));
        }
    }

    fn call(&mut self, line: usize, id: Option<String>) {
        if !self.test {
            self.calls.push((line, id));
        }
    }

    fn text(&mut self, line: usize, tokens: TokenStream) {
        let call = text_call.parse2(without_dollars(tokens)).ok();
        if !self.test && !(self.defining && call.is_none()) {
            self.texts.push((line, call));
        }
    }

    /// Notes a type that derives `Error`.
    fn derived(&mut self, attrs: &[syn::Attribute], name: &syn::Ident) {
        for attr in attrs.iter().filter(|attr| attr.path().is_ident("derive")) {
            let paths = attr.parse_args_with(
                syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
            );
            if !self.test && paths.is_ok_and(|paths| paths.iter().any(is_error)) {
                self.error(name);
            }
        }
    }

    fn error(&mut self, name: &syn::Ident) {
        let mut path = self.inline.clone();
        path.push(name.to_string());
        self.errors.push(path.join("::"));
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
                TokenTree::Ident(ident) if ident == "text" || ident == "fail" => {
                    if let (Some(TokenTree::Punct(bang)), Some(TokenTree::Group(group))) =
                        (tokens.get(at + 1), tokens.get(at + 2))
                        && bang.as_char() == '!'
                    {
                        self.text(ident.span().start().line, group.stream());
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

    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        let was = self.defining;
        self.defining |= item
            .ident
            .as_ref()
            .is_some_and(|name| name == "text" || name == "fail");
        syn::visit::visit_item_macro(self, item);
        self.defining = was;
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.derived(&item.attrs, &item.ident);
        syn::visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        self.derived(&item.attrs, &item.ident);
        syn::visit::visit_item_enum(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if !self.test
            && let Some((_, of, _)) = &item.trait_
            && is_error(of)
            && let syn::Type::Path(name) = &*item.self_ty
            && let Some(name) = name.path.segments.last()
        {
            self.error(&name.ident);
        }
        syn::visit::visit_item_impl(self, item);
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

    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        self.within(&variant.attrs, |scan| {
            syn::visit::visit_variant(scan, variant);
        });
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
        if let Some(name) = mac.path.segments.last()
            && (name.ident == "text" || name.ident == "fail")
        {
            self.text(name.ident.span().start().line, mac.tokens.clone());
        }
        // syn leaves a macro's arguments as tokens, so a `tr!` inside
        // `format!`, or inside another `tr!`'s arguments, is found in them.
        self.scan(mac.tokens.clone());
        // Comparisons in arguments that parse as expressions, like `column!`
        // or `assert!`, are found by visiting them apart, so their `tr!`s
        // aren't counted twice.
        let parser = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated;
        // `matches!`'s pattern also parses as an expression, `"a" | "b"`
        // as a bitwise or, so it's read as a pattern first.
        let is_matches = mac
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "matches");
        let as_matches = || matches_arguments.parse2(mac.tokens.clone());
        let as_exprs = || {
            parser
                .parse2(mac.tokens.clone())
                .map(|arguments| (arguments.into_iter().collect(), None))
        };
        let arguments = if is_matches {
            as_matches().or_else(|_| as_exprs())
        } else {
            as_exprs()
                .or_else(|_| as_matches())
                .or_else(|_| syn::Result::Ok((pieces(mac.tokens.clone()), None)))
        };
        if let Ok((arguments, pattern)) = arguments {
            let mut inner = Scan::new(&self.file);
            inner.test = self.test;
            if !mac.path.segments.last().is_some_and(|name| {
                name.ident == "tr" || name.ident == "text" || name.ident == "fail"
            }) {
                inner.formats(&arguments);
            }
            if let Some(name) = mac.path.segments.last()
                && ["bail", "anyhow", "format_err", "ensure"]
                    .iter()
                    .any(|raises| name.ident == raises)
            {
                inner.raises(&name.ident, &arguments);
            }
            for argument in &arguments {
                inner.visit_expr(argument);
            }
            if let Some(pattern) = &pattern {
                inner.visit_pat(pattern);
            }
            self.comparisons.append(&mut inner.comparisons);
            self.widgets.append(&mut inner.widgets);
            self.flattened.append(&mut inner.flattened);
            self.made.append(&mut inner.made);
            self.sizes.append(&mut inner.sizes);
            self.english.append(&mut inner.english);
        }
    }

    fn visit_expr_binary(&mut self, binary: &'ast syn::ExprBinary) {
        let method = match binary.op {
            syn::BinOp::Eq(_) => Some("=="),
            syn::BinOp::Ne(_) => Some("!="),
            _ => None,
        };
        if let Some(method) = method
            && let Some(literal) = wordy(&binary.left).or_else(|| wordy(&binary.right))
        {
            self.compare(line_of(&binary.left), method, literal);
        }
        syn::visit::visit_expr_binary(self, binary);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        const METHODS: [&str; 8] = [
            "starts_with",
            "ends_with",
            "strip_prefix",
            "strip_suffix",
            "contains",
            "eq",
            "ne",
            "eq_ignore_ascii_case",
        ];
        let name = call.method.to_string();
        if name == "to_string" && says_an_error(&call.receiver) {
            self.flatten(
                call.method.span().start().line,
                format!("{}.to_string()", code_of(&call.receiver)),
            );
        }
        if ["context", "with_context", "map_err", "ok_or", "ok_or_else"].contains(&name.as_str()) {
            self.english(&name, &call.args);
        }
        // Either side: `text.eq("Saved")` or `"Saved".eq(text)`.
        if let Some(method) = METHODS.iter().find(|method| **method == name)
            && let Some(literal) = call
                .args
                .first()
                .and_then(wordy)
                .or_else(|| wordy(&call.receiver))
        {
            self.compare(call.method.span().start().line, method, literal);
        }
        // An array of literals: `["a", "b"].contains(&text)` or
        // `text.starts_with(["a", "b"])`.
        let listed = match name.as_str() {
            "contains" => Some(&*call.receiver),
            "starts_with" | "ends_with" | "strip_prefix" | "strip_suffix" => call.args.first(),
            _ => None,
        };
        if let Some(method) = METHODS.iter().find(|method| **method == name) {
            for literal in listed.map(wordy_items).unwrap_or_default() {
                self.compare(call.method.span().start().line, method, literal);
            }
        }
        if name == "placeholder" && !call.args.is_empty() {
            self.widget(
                call.method.span().start().line,
                "a pick list's placeholder set directly".to_owned(),
            );
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    /// A literal pattern, in a `match` arm, `if let`, `while let`,
    /// `let ... else`, or `matches!`, compares as much as `==` does.
    fn visit_pat(&mut self, pat: &'ast syn::Pat) {
        if let syn::Pat::Lit(literal) = pat
            && let Some(value) = wordy(&syn::Expr::Lit(literal.clone()))
        {
            self.compare(literal.lit.span().start().line, "match", value);
        }
        syn::visit::visit_pat(self, pat);
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let mut found = Vec::new();
        iced_widgets(&item.tree, &mut Vec::new(), &mut found);
        for (line, path) in found {
            self.widget(line, format!("imports {path}"));
        }
        let mut found = Vec::new();
        flattening_imports(&item.tree, "", &mut found);
        for (line, path) in found {
            self.flatten(line, path);
        }
        if !self.test {
            number_imports(&item.tree, "", &mut self.sizes);
        }
        syn::visit::visit_item_use(self, item);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let syn::Expr::Path(path) = &*call.func {
            // `<io::Error>::other` has its type apart from its path.
            let typed = match path.qself.as_ref().map(|of| &*of.ty) {
                Some(syn::Type::Path(of)) => of.path.segments.last(),
                _ => None,
            };
            let mut names = path.path.segments.iter().rev();
            let name = names.next();
            let of = names.next().or(typed);
            if let Some(name) = name.map(|name| &name.ident)
                && (name == "Err" || (name == "plain" && of.is_none()))
            {
                self.english(&name.to_string(), &call.args);
            }
            if let (Some(name), Some(of)) = (name, of) {
                let name = &name.ident;
                let of = of.ident.to_string();
                let error = of.ends_with("Error");
                let makes = if of == "Text" {
                    name == "plain"
                } else {
                    (name == "custom" && (error || of == "E"))
                        || (error && (name == "new" || name == "other" || name == "msg"))
                };
                if makes {
                    self.english(&format!("{of}::{name}"), &call.args);
                }
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        if attr.path().is_ident("error")
            && let syn::Meta::List(list) = &attr.meta
            && let Some(literal) = leading_literal(list.tokens.clone())
        {
            let mut found = Vec::new();
            words_of(&literal, &mut found);
            // `pieces`, since one can be `.0`, which isn't an expression.
            for value in pieces(list.tokens.clone()).iter().skip(1) {
                english_in(value, &mut found);
            }
            self.tell("#[error]", found);
        }
        let was = std::mem::replace(&mut self.attribute, true);
        syn::visit::visit_attribute(self, attr);
        self.attribute = was;
    }

    fn visit_lit_str(&mut self, literal: &'ast syn::LitStr) {
        if !self.test && !self.attribute && has_size(&literal.value()) {
            let line = literal.span().start().line;
            self.sizes
                .push((line, format!("string {:?}", literal.value())));
        }
    }

    fn visit_expr_path(&mut self, path: &'ast syn::ExprPath) {
        let names: Vec<String> = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        let named = |at: usize| names[names.len() - at].as_str();
        if !self.test && names.len() >= 2 && writes_numbers(named(2), named(1)) {
            let what = format!("call {:?}", format!("{}::{}", named(2), named(1)));
            self.sizes.push((line_of_path(&path.path), what));
        }
        // Called or handed to `map`, on whatever it's given.
        let flattens = match names.last().map(String::as_str) {
            Some("one_line" | "chain") => names.len() >= 2 && named(2) == "error",
            // Not `serde_json::to_string` and its like.
            Some("to_string") => {
                names.len() >= 2
                    && (["ToString", "Display", "Message", "CoreMessage", "Text"]
                        .contains(&named(2))
                        || named(2).ends_with("Error"))
            }
            _ => false,
        };
        if flattens {
            self.flatten(line_of_path(&path.path), names.join("::"));
        }
        if names.len() >= 2 && named(2) == "Text" && named(1) == "new" && !self.test {
            self.made.push(line_of_path(&path.path));
        }
        // `widget::tooltip(..)`, or the widget's own `Tooltip::new(..)`.
        if names.len() >= 2
            && ((named(2) == "widget" && is_wrapped(named(1)))
                || (matches!(named(2), "Tooltip" | "TextInput" | "PickList") && named(1) == "new"))
        {
            let line = line_of_path(&path.path);
            self.widget(line, format!("calls {}", names.join("::")));
        }
        syn::visit::visit_expr_path(self, path);
    }
}

/// The English strings `value` can be, with their lines.
fn english_in(value: &syn::Expr, found: &mut Vec<(usize, String)>) {
    // What a method gives back from what it's called on or given.
    const KEEPS: [&str; 8] = [
        "as_ref",
        "as_str",
        "clone",
        "into",
        "to_owned",
        "to_string",
        "trim",
        "trim_end",
    ];
    const CHOOSES: [&str; 9] = [
        "map",
        "map_or",
        "map_or_else",
        "or",
        "or_else",
        "then",
        "then_some",
        "unwrap_or",
        "unwrap_or_else",
    ];
    match value {
        syn::Expr::Lit(literal) => {
            if let Some(words) = wordy(value) {
                found.push((literal.lit.span().start().line, words));
            }
        }
        syn::Expr::Path(path) => {
            let mut names = path.path.segments.iter().rev();
            let name = names.next();
            // A type's own, like `Errno::INVAL`, is hardly ever words.
            let of_a_type = names.next().is_some_and(|of| {
                of.ident != "Self" && of.ident.to_string().starts_with(char::is_uppercase)
            });
            if let Some(name) = name.filter(|_| !of_a_type) {
                let line = name.ident.span().start().line;
                let name = name.ident.to_string();
                if is_constant(&name) {
                    found.push((line, name));
                }
            }
        }
        syn::Expr::Macro(mac) => {
            let made = mac.mac.path.segments.last().is_some_and(|name| {
                name.ident == "format" || name.ident == "format_args" || name.ident == "concat"
            });
            let parser = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated;
            if made && let Ok(arguments) = parser.parse2(mac.mac.tokens.clone()) {
                formatted(&arguments.into_iter().collect::<Vec<_>>(), found);
            }
        }
        syn::Expr::MethodCall(call) => {
            let name = call.method.to_string();
            let replaces = name == "replace";
            if replaces || KEEPS.contains(&name.as_str()) || CHOOSES.contains(&name.as_str()) {
                english_in(&call.receiver, found);
            }
            // What's put in, not what's taken out.
            if replaces && let Some(put_in) = call.args.iter().nth(1) {
                english_in(put_in, found);
            }
            if CHOOSES.contains(&name.as_str()) {
                call.args.iter().for_each(|value| english_in(value, found));
            }
        }
        syn::Expr::Call(call) => {
            // A capital starts a variant or a tuple struct, like `Some`. An
            // `Err` in here is noted as its own form.
            let passes = matches!(&*call.func, syn::Expr::Path(path)
            if path.path.segments.last().is_some_and(|name| {
                name.ident == "from"
                    || (name.ident != "Err"
                        && name.ident.to_string().starts_with(char::is_uppercase))
            }));
            if passes {
                call.args.iter().for_each(|value| english_in(value, found));
            }
        }
        syn::Expr::Struct(made) => {
            for field in &made.fields {
                english_in(&field.expr, found);
            }
        }
        syn::Expr::If(choice) => {
            english_at_the_end(&choice.then_branch, found);
            if let Some((_, other)) = &choice.else_branch {
                english_in(other, found);
            }
        }
        syn::Expr::Match(choice) => {
            for arm in &choice.arms {
                english_in(&arm.body, found);
            }
        }
        syn::Expr::Binary(sum) if matches!(sum.op, syn::BinOp::Add(_)) => {
            english_in(&sum.left, found);
            english_in(&sum.right, found);
        }
        syn::Expr::Block(block) => english_at_the_end(&block.block, found),
        syn::Expr::Closure(closure) => english_in(&closure.body, found),
        // `format!`'s `name = value`.
        syn::Expr::Assign(pair) => english_in(&pair.right, found),
        syn::Expr::Paren(inner) => english_in(&inner.expr, found),
        syn::Expr::Group(inner) => english_in(&inner.expr, found),
        syn::Expr::Reference(inner) => english_in(&inner.expr, found),
        syn::Expr::Unary(inner) => english_in(&inner.expr, found),
        syn::Expr::Try(inner) => english_in(&inner.expr, found),
        _ => {}
    }
}

fn english_at_the_end(block: &syn::Block, found: &mut Vec<(usize, String)>) {
    match block.stmts.last() {
        Some(syn::Stmt::Expr(last, None)) => english_in(last, found),
        // A macro in braces at the end reads as a statement.
        Some(syn::Stmt::Macro(last)) if last.semi_token.is_none() => english_in(
            &syn::Expr::Macro(syn::ExprMacro {
                attrs: Vec::new(),
                mac: last.mac.clone(),
            }),
            found,
        ),
        _ => {}
    }
}

/// The English in `format!`'s arguments: the format string's words, and
/// whatever fills it in.
fn formatted(arguments: &[syn::Expr], found: &mut Vec<(usize, String)>) {
    let mut arguments = arguments.iter();
    match arguments.next() {
        Some(syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(format),
            ..
        })) => words_of(format, found),
        Some(value) => english_in(value, found),
        None => {}
    }
    arguments.for_each(|value| english_in(value, found));
}

/// `format`, when it has words outside its `{..}`, and the constants named
/// inside them.
fn words_of(format: &syn::LitStr, found: &mut Vec<(usize, String)>) {
    let value = format.value();
    let line = format.span().start().line;
    let bare = value.replace("{{", "").replace("}}", "");
    let mut letters = 0;
    let mut constants = Vec::new();
    for (at, part) in bare.split('{').enumerate() {
        // Every part but the first starts inside.
        let (inside, outside) = match at {
            0 => ("", part),
            _ => part.split_once('}').unwrap_or((part, "")),
        };
        letters += outside.chars().filter(|c| c.is_alphabetic()).count();
        let name = inside.split(':').next().unwrap_or_default().trim();
        if is_constant(name) {
            constants.push((line, name.to_owned()));
        }
    }
    if letters >= 2 {
        found.push((line, value));
    }
    found.extend(constants);
}

/// Whether `name` is in capitals. A number, like `{10}`'s, isn't a name.
fn is_constant(name: &str) -> bool {
    let capital = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    name.len() > 1 && name.chars().all(capital) && name.contains(|c: char| c.is_ascii_uppercase())
}

/// `error::one_line` and `error::chain` among what `tree` imports from `from`,
/// with their lines, since a call by the bare name could be anything's.
fn flattening_imports(tree: &syn::UseTree, from: &str, found: &mut Vec<(usize, String)>) {
    match tree {
        syn::UseTree::Path(path) => {
            flattening_imports(&path.tree, &path.ident.to_string(), found);
        }
        syn::UseTree::Group(group) => {
            for tree in &group.items {
                flattening_imports(tree, from, found);
            }
        }
        syn::UseTree::Name(syn::UseName { ident })
        | syn::UseTree::Rename(syn::UseRename { ident, .. })
            if from == "error" && (ident == "one_line" || ident == "chain") =>
        {
            found.push((ident.span().start().line, format!("error::{ident}")));
        }
        _ => {}
    }
}

fn line_of_path(path: &syn::Path) -> usize {
    path.segments
        .first()
        .map_or(0, |segment| segment.ident.span().start().line)
}

/// `expr` as code on one line.
fn code_of(expr: &syn::Expr) -> String {
    use syn::spanned::Spanned;
    let mut code = String::new();
    for word in expr
        .span()
        .source_text()
        .unwrap_or_default()
        .split_whitespace()
    {
        let wordy = |c: char| c.is_alphanumeric() || c == '_';
        if code.ends_with([',', '=']) || (code.ends_with(wordy) && word.starts_with(wordy)) {
            code.push(' ');
        }
        code.push_str(word);
    }
    code
}

/// What a format string's `{..}` stands for.
enum Placed {
    Name(String),
    At(usize),
}

/// Each `{..}` in `format` that isn't for debugging, and whether it's `{:#}`.
fn placeholders(format: &str) -> Vec<(Placed, bool)> {
    let mut found = Vec::new();
    let mut next = 0;
    let format = format.replace("{{", "").replace("}}", "");
    for rest in format.split('{').skip(1) {
        let Some((inside, _)) = rest.split_once('}') else {
            continue;
        };
        let (name, spec) = inside.split_once(':').unwrap_or((inside, ""));
        let name = name.trim();
        let placed = if name.is_empty() {
            next += 1;
            Placed::At(next - 1)
        } else if let Ok(at) = name.parse() {
            Placed::At(at)
        } else {
            Placed::Name(name.to_owned())
        };
        if !spec.contains('?') {
            found.push((placed, spec.contains('#')));
        }
    }
    found
}

/// Whether a value called `name` is an error or a message by how code here
/// names them.
fn is_error_name(name: &str) -> bool {
    const NAMES: [&str; 15] = [
        "cause", "detail", "error", "failure", "issue", "message", "msg", "note", "notice",
        "outcome", "problem", "reason", "refused", "warning", "why",
    ];
    matches!(name, "e" | "err" | "m" | "s")
        || NAMES
            .iter()
            .any(|part| name == *part || name.ends_with(&format!("_{part}")))
}

/// Whether `expr` reads as an error or a message: named like one, got from a
/// method that gives one, or an error type's own variant.
fn says_an_error(expr: &syn::Expr) -> bool {
    match expr {
        syn::Expr::Path(path) => match path.path.segments.last() {
            Some(last) if path.path.segments.len() == 1 => is_error_name(&last.ident.to_string()),
            _ => is_variant(&path.path),
        },
        syn::Expr::Field(field) => {
            matches!(&field.member, syn::Member::Named(name) if is_error_name(&name.to_string()))
        }
        syn::Expr::Reference(inner) => says_an_error(&inner.expr),
        syn::Expr::Paren(inner) => says_an_error(&inner.expr),
        syn::Expr::Unary(inner) => says_an_error(&inner.expr),
        syn::Expr::Try(inner) => says_an_error(&inner.expr),
        // One of `warnings`, or of what a table keeps under a name.
        syn::Expr::Index(index) => says_errors(&index.expr) || says_an_error(&index.expr),
        syn::Expr::If(choice) => {
            ends_in_an_error(&choice.then_branch)
                || choice
                    .else_branch
                    .as_ref()
                    .is_some_and(|(_, other)| says_an_error(other))
        }
        syn::Expr::Match(choice) => choice.arms.iter().any(|arm| says_an_error(&arm.body)),
        syn::Expr::Block(block) => ends_in_an_error(&block.block),
        syn::Expr::Struct(made) => is_variant(&made.path),
        syn::Expr::Call(call) => matches!(&*call.func, syn::Expr::Path(path)
        if is_variant(&path.path) || path.path.segments.last().is_some_and(|name| {
            is_error_name(&name.ident.to_string())
        })),
        syn::Expr::MethodCall(call) => {
            let name = call.method.to_string();
            match name.as_str() {
                "clone" | "as_ref" | "into_inner" => says_an_error(&call.receiver),
                "describe" | "note_for" | "root_cause" | "summary" | "text" | "unwrap_err" => true,
                name => is_error_name(name),
            }
        }
        _ => false,
    }
}

/// Whether `expr` is a list named for errors, like `errors` or
/// `report.warnings`.
fn says_errors(expr: &syn::Expr) -> bool {
    let name = match expr {
        syn::Expr::Path(path) => path.path.segments.last().map(|last| last.ident.to_string()),
        syn::Expr::Field(field) => match &field.member {
            syn::Member::Named(name) => Some(name.to_string()),
            syn::Member::Unnamed(_) => None,
        },
        syn::Expr::MethodCall(call) => Some(call.method.to_string()),
        _ => None,
    };
    name.is_some_and(|name| name.strip_suffix('s').is_some_and(is_error_name))
}

fn ends_in_an_error(block: &syn::Block) -> bool {
    matches!(block.stmts.last(), Some(syn::Stmt::Expr(last, None)) if says_an_error(last))
}

/// `Error::Busy`, `GalaxyError::NoBuild`.
fn is_variant(path: &syn::Path) -> bool {
    let mut names = path
        .segments
        .iter()
        .rev()
        .map(|name| name.ident.to_string());
    names.next().is_some() && names.next().is_some_and(|of| of.ends_with("Error"))
}

/// The expressions in a macro's own syntax, like the values in `json!`'s
/// objects and both halves of `vec![x; n]`: each part between its
/// separators that reads as one, and those inside a part that doesn't.
fn pieces(tokens: TokenStream) -> Vec<syn::Expr> {
    let mut parts = vec![Vec::new()];
    let mut joined = false;
    for token in tokens {
        // The colons of a path come in pairs, the first joined to the next.
        let separates = matches!(&token, TokenTree::Punct(mark)
            if matches!(mark.as_char(), ',' | ';')
                || (mark.as_char() == ':' && !joined && mark.spacing() == Spacing::Alone));
        joined = matches!(&token, TokenTree::Punct(mark) if mark.spacing() == Spacing::Joint);
        if separates {
            parts.push(Vec::new());
        } else if let Some(part) = parts.last_mut() {
            part.push(token);
        }
    }
    let mut found = Vec::new();
    for part in parts {
        let part: TokenStream = part.into_iter().collect();
        match syn::parse2(part.clone()) {
            Ok(expr) => found.push(expr),
            Err(_) => {
                for token in part {
                    if let TokenTree::Group(group) = token {
                        found.extend(pieces(group.stream()));
                    }
                }
            }
        }
    }
    found
}

/// The expressions in `matches!`'s arguments: what's matched and the
/// guard, if there is one.
fn matches_arguments(input: ParseStream) -> syn::Result<(Vec<syn::Expr>, Option<syn::Pat>)> {
    let mut found = vec![input.parse::<syn::Expr>()?];
    input.parse::<syn::Token![,]>()?;
    let pattern = syn::Pat::parse_multi_with_leading_vert(input)?;
    if input.parse::<Option<syn::Token![if]>>()?.is_some() {
        found.push(input.parse()?);
    }
    input.parse::<Option<syn::Token![,]>>()?;
    Ok((found, Some(pattern)))
}

/// The widgets the app builds through its noting wrappers.
fn is_wrapped(name: &str) -> bool {
    matches!(name, "tooltip" | "text_input" | "pick_list")
}

/// The names `tree` imports from `iced::widget` that the wrappers stand in
/// for, with their lines. A module path through one, like
/// `tooltip::Position`, is fine.
fn iced_widgets(tree: &syn::UseTree, path: &mut Vec<String>, found: &mut Vec<(usize, String)>) {
    match tree {
        syn::UseTree::Path(inner) => {
            path.push(inner.ident.to_string());
            iced_widgets(&inner.tree, path, found);
            path.pop();
        }
        syn::UseTree::Name(syn::UseName { ident })
        | syn::UseTree::Rename(syn::UseRename { ident, .. }) => {
            if path.first().is_some_and(|first| first == "iced")
                && path.last().is_some_and(|last| last == "widget")
                && is_wrapped(&ident.to_string())
            {
                found.push((
                    ident.span().start().line,
                    format!("{}::{ident}", path.join("::")),
                ));
            }
        }
        syn::UseTree::Group(group) => {
            for item in &group.items {
                iced_widgets(item, path, found);
            }
        }
        syn::UseTree::Glob(_) => {}
    }
}

/// A string literal with two or more letters, the shape of an English word,
/// directly or through parentheses, a reference, or `Some(..)`.
fn wordy(expr: &syn::Expr) -> Option<String> {
    match expr {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(literal),
            ..
        }) => {
            let value = literal.value();
            (value.chars().filter(|c| c.is_alphabetic()).count() >= 2).then_some(value)
        }
        syn::Expr::Paren(inner) => wordy(&inner.expr),
        syn::Expr::Group(inner) => wordy(&inner.expr),
        syn::Expr::Reference(inner) => wordy(&inner.expr),
        syn::Expr::Call(call)
            if call.args.len() == 1
                && matches!(&*call.func, syn::Expr::Path(path) if path.path.is_ident("Some")) =>
        {
            call.args.first().and_then(wordy)
        }
        _ => None,
    }
}

/// The wordy literals of an array, or a reference to one.
fn wordy_items(expr: &syn::Expr) -> Vec<String> {
    match expr {
        syn::Expr::Array(array) => array.elems.iter().filter_map(wordy).collect(),
        syn::Expr::Paren(inner) => wordy_items(&inner.expr),
        syn::Expr::Group(inner) => wordy_items(&inner.expr),
        syn::Expr::Reference(inner) => wordy_items(&inner.expr),
        _ => Vec::new(),
    }
}

fn line_of(expr: &syn::Expr) -> usize {
    use syn::spanned::Spanned;
    expr.span().start().line
}

/// `std::error::Error`, or `thiserror`'s derive.
fn is_error(path: &syn::Path) -> bool {
    path.segments
        .last()
        .is_some_and(|last| last.ident == "Error" || last.ident == "StdError")
}

/// A `text!`'s id and its arguments, each `name = value` or a name alone.
fn text_call(input: ParseStream) -> syn::Result<TextCall> {
    let id: syn::LitStr = input.parse()?;
    let mut call = TextCall {
        id: id.value(),
        given: BTreeSet::new(),
        counts: BTreeSet::new(),
        twice: BTreeSet::new(),
    };
    while input.parse::<Option<syn::Token![,]>>()?.is_some() && !input.is_empty() {
        let name = input.parse::<syn::Ident>()?.to_string();
        if input.parse::<Option<syn::Token![=]>>()?.is_some()
            && is_count(&input.parse::<syn::Expr>()?)
        {
            call.counts.insert(name.clone());
        }
        if !call.given.insert(name.clone()) {
            call.twice.insert(name);
        }
    }
    Ok(call)
}

/// Whether `value` is a `count(..)` call.
fn is_count(value: &syn::Expr) -> bool {
    let syn::Expr::Call(call) = value else {
        return false;
    };
    matches!(&*call.func, syn::Expr::Path(path)
        if path.path.segments.last().is_some_and(|name| name.ident == "count"))
}

/// `tokens` with a macro's `$name` as `name`, so a call in its definition
/// reads as one, and an id it only passes along isn't a literal.
fn without_dollars(tokens: TokenStream) -> TokenStream {
    tokens
        .into_iter()
        .filter(|token| !matches!(token, TokenTree::Punct(mark) if mark.as_char() == '$'))
        .map(|token| match token {
            TokenTree::Group(group) => {
                let inside = without_dollars(group.stream());
                proc_macro2::Group::new(group.delimiter(), inside).into()
            }
            token => token,
        })
        .collect()
}

/// The id when a `tr!`'s first argument is a string literal.
fn literal_id(tokens: TokenStream) -> Option<String> {
    leading_literal(tokens).map(|literal| literal.value())
}

fn leading_literal(tokens: TokenStream) -> Option<syn::LitStr> {
    let first = |input: ParseStream| {
        let id: syn::LitStr = input.parse()?;
        let _: TokenStream = input.parse()?;
        Ok(id)
    };
    first.parse2(tokens).ok()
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
                    arguments::of_pattern(value, &mut args);
                }
                for attribute in &message.attributes {
                    arguments::of_pattern(&attribute.value, &mut args);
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
