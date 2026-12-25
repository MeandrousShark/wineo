//! The pseudo slice's check: under `en-x-pseudo` every message comes out
//! accented, stretched, and in brackets, so a line with words outside
//! brackets never went through a catalog. The rules follow the desktop
//! app's pseudo sweep (`wineo-gui/src/language/sweep.rs`).

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Once;

use super::Fixture;

/// `wineo` without the harness's en-US pin, in the pseudo-locale.
pub fn pseudo(f: &Fixture) -> Command {
    let mut command = f.wineo();
    command
        .env("WINEO_LANGUAGE", "en-x-pseudo")
        .env_remove("LANGUAGE")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env("LC_ALL", "C");
    command
}

/// The terminal's catalogs, read from its `locales` folder, so a test can
/// say what a prompt reads under the pseudo-locale with `wineo_l10n::tr!`.
pub fn register() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        let catalogs: Vec<wineo_l10n::Catalog> = catalog_files()
            .into_iter()
            .map(|(tag, file, source)| wineo_l10n::Catalog {
                tag,
                file: Box::leak(file.into_boxed_str()),
                source: Box::leak(source.into_boxed_str()),
            })
            .collect();
        wineo_l10n::register(&catalogs);
    });
}

/// `text()` in the pseudo-locale, for a `wineo_l10n::tr!` inside it.
pub fn shown(text: impl FnOnce() -> String) -> String {
    register();
    wineo_l10n::with_language("en-x-pseudo", text)
}

/// `text()` in en-US, for a `wineo_l10n::tr!` inside it.
pub fn english(text: impl FnOnce() -> String) -> String {
    register();
    wineo_l10n::with_language("en-US", text)
}

/// Each catalog file the terminal ships: its tag, its name, and its text.
fn catalog_files() -> Vec<(&'static str, String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let mut found = Vec::new();
    for language in wineo_l10n::listed() {
        let tag = language.tag;
        let mut files: Vec<_> = fs::read_dir(root.join(tag))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        for path in files {
            let name = path.file_name().unwrap().to_string_lossy();
            found.push((
                tag,
                format!("{tag}/{name}"),
                fs::read_to_string(&path).unwrap(),
            ));
        }
    }
    found
}

/// Names that stay as they are wherever they show: wineo's own, and those
/// of stores, runners, and other programs.
const PRODUCTS: &[&str] = &[
    "wineo",
    "Wine",
    "Proton",
    "Steam",
    "GOG",
    "Galaxy",
    "Epic",
    "Heroic",
    "SteamGridDB",
];

/// The English clap prints itself in `--help`, which stays English in
/// every language.
const CLAP: &[&str] = &[
    "Usage:",
    "Options:",
    "Arguments:",
    "Commands:",
    "Print help (see more with '--help')",
    "Print help (see a summary with '-h')",
    "Print help",
    "Print version",
    "Possible values:",
    "Print this message or the help of the given subcommand(s)",
];

/// Collects the lines that show words outside brackets, so one run names
/// every miss at once.
#[derive(Default)]
pub struct Sweep {
    misses: Vec<String>,
}

/// Core-composed values, which core words in English this plan, for the
/// one `look_with_core` call whose output they appear in. Each passes only
/// as a whole cell, ending its line, never inside other text, so one can't
/// excuse a label beside it. Take them from the core call that makes them,
/// never write them out. A value that reads as one of the terminal's own
/// en-US messages is refused, so a leaked label can't pass as core's.
#[track_caller]
pub fn core_composed(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let messages = plain_messages();
    values
        .into_iter()
        .map(|value| {
            assert!(
                !messages.iter().any(|message| message == value.trim()),
                "{value:?} is the terminal's own en-US message, not a core-composed value"
            );
            value.trim().to_owned()
        })
        .collect()
}

impl Sweep {
    /// Notes each line of `output` that shows words outside brackets,
    /// besides `data`: what the fixture supplied, like environment names,
    /// targets, and paths, which show as typed in every language.
    pub fn look(&mut self, place: &str, output: &str, data: &[&str]) {
        self.look_with_core(place, output, data, &[]);
    }

    /// `look` that also lets `core` through, the values `core_composed`
    /// took from the core call that makes what this output shows. They
    /// excuse nothing in any other call.
    pub fn look_with_core(&mut self, place: &str, output: &str, data: &[&str], core: &[String]) {
        let mut lines = unwrapped(output, &wrappers());
        for value in core {
            without_core(&mut lines, value);
        }
        for line in lines {
            if unbracketed(&line, data) {
                self.misses.push(format!("{place}: {line:?}"));
            }
        }
    }

    /// `look` for `--help`, whose clap words stay English, as do the
    /// command names its Commands list starts each row with and the command
    /// path on the Usage line.
    pub fn help(&mut self, place: &str, output: &str) {
        let mut in_commands = false;
        let mut lines = Vec::new();
        for line in output.lines() {
            if line.trim().is_empty() {
                in_commands = false;
            }
            let row = line.trim_start();
            let shown = if let Some(usage) = line.strip_prefix("Usage: ") {
                // Lowercase words there are the command path, as typed.
                let rest: Vec<&str> = usage
                    .split_whitespace()
                    .filter(|word| !word.chars().all(|c| c.is_ascii_lowercase()))
                    .collect();
                format!("Usage: {}", rest.join(" "))
            } else if in_commands && line.starts_with("  ") && !line.starts_with("   ") {
                // The name, then at least two spaces before its help; a
                // wrapped row's further lines, indented deeper, are all help.
                row.split_once("  ")
                    .map_or(line, |(_, help)| help)
                    .to_owned()
            } else {
                line.to_owned()
            };
            lines.push(shown);
            in_commands |= line == "Commands:";
        }
        self.look(place, &lines.join("\n"), CLAP);
    }

    /// What's been noted so far, for the check's own tests.
    pub fn misses(&self) -> &[String] {
        &self.misses
    }

    #[track_caller]
    pub fn done(self) {
        assert!(
            self.misses.is_empty(),
            "lines that aren't from a catalog:\n{}",
            self.misses.join("\n")
        );
    }
}

/// The start of each pseudo-locale wrapper whose argument is a whole
/// message, often core's English, like `error: { $message }`.
fn wrappers() -> Vec<String> {
    const SPLIT: &str = "\u{1}";
    [
        shown(|| wineo_l10n::tr!("error-line", message = SPLIT)),
        shown(|| wineo_l10n::tr!("warning-line", message = SPLIT)),
        shown(|| wineo_l10n::tr!("note-line", message = SPLIT)),
    ]
    .into_iter()
    .map(|text| text.split(SPLIT).next().unwrap().to_owned())
    .collect()
}

/// The lines of `output` without a wrapper's own brackets around what it
/// wraps, so that's checked like any other line: a message from the
/// terminal shows its own brackets, and core's English must be a
/// core-composed value. A wrapped message may run over several lines, and
/// the pseudo-locale's closing, tildes then a bracket, ends its last.
fn unwrapped(output: &str, wrappers: &[String]) -> Vec<String> {
    let closing = |line: &str| {
        line.strip_suffix(']')
            .filter(|rest| rest.ends_with('~'))
            .map(|rest| rest.trim_end_matches('~').to_owned())
    };
    let mut open = false;
    let mut lines = Vec::new();
    for line in output.lines() {
        let wrapper = wrappers
            .iter()
            .find_map(|wrapper| Some((wrapper, line.strip_prefix(wrapper.as_str())?)));
        if let Some((wrapper, inner)) = wrapper {
            let shut = closing(inner);
            open = shut.is_none();
            lines.push(format!("{wrapper}] {}", shut.as_deref().unwrap_or(inner)));
        } else if open && let Some(inner) = closing(line) {
            open = false;
            lines.push(inner);
        } else {
            lines.push(line.to_owned());
        }
    }
    lines
}

/// Takes `value` out of `lines` where it stands as a whole cell: at the
/// end of a line, after the start or a space, with any further lines of it
/// matching the next lines however they're indented.
fn without_core(lines: &mut [String], value: &str) {
    let parts: Vec<&str> = value.lines().collect();
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    for at in 0..lines.len() {
        let Some(before) = lines[at].strip_suffix(first) else {
            continue;
        };
        let whole = before.is_empty() || before.ends_with(' ');
        let follows = rest.iter().enumerate().all(|(offset, part)| {
            lines
                .get(at + 1 + offset)
                .is_some_and(|line| line.trim() == part.trim())
        });
        if whole && follows {
            lines[at] = before.to_owned();
            for line in &mut lines[at + 1..at + 1 + rest.len()] {
                line.clear();
            }
        }
    }
}

/// Whether `line` shows words outside brackets once `data`, product
/// names, flags, value names, and paths are taken out.
pub fn unbracketed(line: &str, data: &[&str]) -> bool {
    let mut data = data.to_vec();
    data.extend(PRODUCTS);
    let rest = outside(&without_value_names(&without(line, &data)));
    rest.split_whitespace()
        .filter(|word| !excused(word))
        .any(has_words)
}

/// `text` without clap's value names, like `<NAME>` or `<ENV[.TARGET]>`,
/// which may hold brackets of their own.
fn without_value_names(text: &str) -> String {
    let mut rest = text;
    let mut kept = String::new();
    while let Some(open) = rest.find('<') {
        let name = rest[open + 1..]
            .find('>')
            .map(|close| &rest[open + 1..open + 1 + close]);
        match name {
            Some(name)
                if !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || "0123456789_.-[]=".contains(c)) =>
            {
                kept.push_str(&rest[..open]);
                kept.push(' ');
                rest = &rest[open + name.len() + 2..];
            }
            _ => {
                kept.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    kept.push_str(rest);
    kept
}

/// Flags like `--include-prefix` or `-v,` and paths, which read the same in
/// every language. Clap's uppercase value names are taken out before this.
fn excused(word: &str) -> bool {
    let word = word.trim_end_matches([',', '.', ':', ';']);
    word.starts_with('-') || word.starts_with('/') || word.starts_with("~/")
}

/// The terminal's en-US messages that are plain text, with no placeable,
/// as one line each.
fn plain_messages() -> Vec<String> {
    let mut found = Vec::new();
    for (tag, _, source) in catalog_files() {
        if tag != "en-US" {
            continue;
        }
        let mut lines = source.lines().peekable();
        while let Some(line) = lines.next() {
            let Some((id, first)) = line.split_once('=') else {
                continue;
            };
            let id = id.trim_end();
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                continue;
            }
            let mut parts: Vec<&str> = [first.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect();
            let mut attribute = false;
            while let Some(next) = lines.next_if(|next| next.starts_with(' ')) {
                attribute |= next.trim_start().starts_with('.');
                parts.push(next.trim());
            }
            let value = parts.join("\n");
            if !attribute && !value.is_empty() && !value.contains('{') {
                found.push(value);
            }
        }
    }
    found
}

/// `text` with every bracketed run taken out, nested ones included.
fn outside(text: &str) -> String {
    let mut depth = 0_usize;
    let mut kept = String::new();
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => {
                depth -= 1;
                // Keeps the words on either side apart.
                kept.push(' ');
            }
            _ if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    kept
}

/// `text` with each of `data` taken out wherever it stands whole, longest
/// first, so a name inside another doesn't split it, and data holding
/// brackets of its own goes whole.
fn without(text: &str, data: &[&str]) -> String {
    let mut rest = text.to_owned();
    let mut data: Vec<&str> = data
        .iter()
        .copied()
        .filter(|item| !item.is_empty())
        .collect();
    data.sort_by_key(|item| std::cmp::Reverse(item.len()));
    for item in data {
        rest = whole(&rest, item);
    }
    rest
}

/// `text` with `item` taken out where it stands as a whole word, so the
/// data "tool" can't take a leaked "Tools" down to a lone letter.
fn whole(text: &str, item: &str) -> String {
    let starts = item.chars().next().is_some_and(char::is_alphabetic);
    let ends = item.chars().next_back().is_some_and(char::is_alphabetic);
    let mut kept = String::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(item) {
        let start = from + at;
        let end = start + item.len();
        let glued = (starts
            && text[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_alphabetic))
            || (ends && text[end..].chars().next().is_some_and(char::is_alphabetic));
        kept.push_str(&text[from..start]);
        kept.push_str(if glued { item } else { " " });
        from = end;
    }
    kept.push_str(&text[from..]);
    kept
}

/// Whether `text` has two letters in a row, the shape of a word.
fn has_words(text: &str) -> bool {
    let mut run = 0;
    for c in text.chars() {
        if c.is_alphabetic() {
            run += 1;
            if run >= 2 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}
